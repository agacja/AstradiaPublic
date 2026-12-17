//! The global stop and the marks on positions opened by hand, kept in
//! PostgreSQL as well as in Redis.
//!
//! Both hold trading back, and Redis alone kept them: a Redis that came back
//! empty, or behind after a crash, had lost them and nothing failed. The
//! database is now the record, and Redis the copy the worker reads. The
//! worker is unchanged: it reads Redis only and has no database.
//!
//! One rule: what holds trading back is only ever added, never taken away by
//! itself. A stop that one of the two holds and the other lacks is copied
//! into the other (`settle`); only a reset removes a stop, from both. The
//! marks the database holds reach the worker with its account list. Nothing
//! else is copied.
use super::{Database, Error, Platform, Result};
use crate::{
    model::valid_coin,
    state::{self, Store},
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::Row;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

/// Where Redis keeps the stop.
pub(super) const STOP_KEY: &str = "killswitch:global";
/// The lock the stop, its reset and the copying of a stop are taken under.
pub(super) const STOP_LOCK: &str = "kill-command";
/// How long that lock is held at most.
pub(super) const STOP_LOCK_MS: u64 = 15_000;
/// How often, and how far apart, the lock is asked for: whoever holds it is
/// done in milliseconds, and a stop is not turned away for that.
const STOP_LOCK_TRIES: u32 = 8;
const STOP_LOCK_PAUSE: Duration = Duration::from_millis(250);
/// How long the stop waits for the database, and for Redis at each step. A
/// Redis that is down takes longer than a whole request to say so (its client
/// keeps reconnecting), and the stop must reach the database and its answer
/// the operator well before then.
const DATABASE_WAIT: Duration = Duration::from_secs(3);
const STORE_WAIT: Duration = Duration::from_secs(2);
/// How long `bot-status` and arming wait for the database before they answer
/// without it.
const STATUS_WAIT: Duration = Duration::from_secs(2);
/// How often Redis is asked to take a stop, and the pause between two tries.
const STOP_STORE_TRIES: u32 = 2;
const STOP_STORE_PAUSE: Duration = Duration::from_millis(200);
/// Members read at a time when the marks Redis holds are recorded at start.
const MEMBERS_AT_ONCE: i64 = 500;
/// The longest command id the database keeps. One written into Redis by hand
/// may be anything; a longer one stays in Redis and is not recorded.
const COMMAND_ID_CHARS: usize = 128;

/// The stop in force: one row, or none. A reset deletes it. New, like
/// `manual_marks`: creating them changes and locks no existing table.
pub(super) const STOP_TABLE: &str = "CREATE TABLE IF NOT EXISTS trading_stop (
  only_row BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (only_row),
  command_id VARCHAR(128) NOT NULL,
  include_manual BOOLEAN NOT NULL,
  stopped_at TIMESTAMPTZ NOT NULL
)";
/// The coins in which a member holds a position they opened by hand, which
/// the bot leaves alone. No reference to `users`: adding one would lock it.
pub(super) const MARKS_TABLE: &str = "CREATE TABLE IF NOT EXISTS manual_marks (
  user_id VARCHAR(64) NOT NULL,
  coin VARCHAR(40) NOT NULL,
  marked_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, coin)
)";

/// Where Redis keeps a member's marks: one JSON object, a key for each coin.
pub(super) fn marks_key(member: &str) -> String {
    format!("manualcoins:{member}")
}
/// Whether what Redis holds under `STOP_KEY` is a stop in force.
pub(super) fn killed(held: &Value) -> bool {
    held["killed"] == true
}
/// Now, to the microsecond, which is what the database keeps.
fn now() -> DateTime<Utc> {
    let now = Utc::now();
    DateTime::from_timestamp_micros(now.timestamp_micros()).unwrap_or(now)
}
/// The database, given `DATABASE_WAIT` to answer.
async fn within<T>(work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(DATABASE_WAIT, work)
        .await
        .map_err(|_| Error::Unavailable)?
}
/// Redis, given `STORE_WAIT` to answer. No answer in time is a failure.
async fn soon<T>(work: impl Future<Output = state::Result<T>>) -> state::Result<T> {
    tokio::time::timeout(STORE_WAIT, work)
        .await
        .map_err(|_| state::StateError)?
}

/// A stop, as the database keeps it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stop {
    pub(super) command_id: String,
    pub(super) include_manual: bool,
    pub(super) at: DateTime<Utc>,
}
impl Stop {
    /// A stop pressed now, under a command of its own.
    pub(super) fn pressed(include_manual: bool) -> Self {
        Self {
            command_id: uuid::Uuid::new_v4().to_string(),
            include_manual,
            at: now(),
        }
    }
    /// The command as Redis holds it and the worker reads it.
    pub(super) fn command(&self) -> Value {
        json!({"killed":true,"commandId":self.command_id,"includeManual":self.include_manual,"at":self.at})
    }
    /// Whether `held`, a stop in Redis, is this one.
    fn is(&self, held: &Value) -> bool {
        held["commandId"].as_str() == Some(self.command_id.as_str())
            && (held["includeManual"] == true) == self.include_manual
    }
    /// The stop Redis holds, as the database can keep it: `None` for what is
    /// no stop in force, and for a command the database cannot keep.
    fn held(held: &Value) -> Option<Self> {
        let command_id = held["commandId"].as_str()?;
        if !killed(held) || command_id.is_empty() || command_id.len() > COMMAND_ID_CHARS {
            return None;
        }
        Some(Self {
            command_id: command_id.to_owned(),
            include_manual: held["includeManual"] == true,
            at: serde_json::from_value(held["at"].clone()).unwrap_or_else(|_| now()),
        })
    }
}

impl Database {
    /// The stop in force, if the database holds one.
    pub(super) async fn recorded_stop(&self) -> Result<Option<Stop>> {
        let row = sqlx::query("SELECT command_id, include_manual, stopped_at FROM trading_stop")
            .fetch_optional(&self.pool)
            .await?;
        row.map(|row| {
            Ok(Stop {
                command_id: row.try_get("command_id")?,
                include_manual: row.try_get("include_manual")?,
                at: row.try_get("stopped_at")?,
            })
        })
        .transpose()
    }
    /// Records `stop` as the stop in force, in place of any other.
    pub(super) async fn record_stop(&self, stop: &Stop) -> Result<()> {
        sqlx::query(
            "INSERT INTO trading_stop (only_row, command_id, include_manual, stopped_at) \
             VALUES (TRUE, $1, $2, $3) ON CONFLICT (only_row) DO UPDATE SET \
             command_id = EXCLUDED.command_id, include_manual = EXCLUDED.include_manual, \
             stopped_at = EXCLUDED.stopped_at",
        )
        .bind(&stop.command_id)
        .bind(stop.include_manual)
        .bind(stop.at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    async fn clear_stop(&self) -> Result<()> {
        sqlx::query("DELETE FROM trading_stop")
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    /// Records that `member` holds `coin` by hand. Twice is once.
    pub(super) async fn record_mark(&self, member: &str, coin: &str) -> Result<()> {
        self.record_marks(&[(member.to_owned(), coin.to_owned())])
            .await
    }
    /// Records several marks, each a member and a coin.
    async fn record_marks(&self, marks: &[(String, String)]) -> Result<()> {
        if marks.is_empty() {
            return Ok(());
        }
        let (members, coins): (Vec<&str>, Vec<&str>) = marks
            .iter()
            .map(|(member, coin)| (member.as_str(), coin.as_str()))
            .unzip();
        sqlx::query(
            "INSERT INTO manual_marks (user_id, coin) SELECT * FROM UNNEST($1::text[], $2::text[]) \
             ON CONFLICT (user_id, coin) DO NOTHING",
        )
        .bind(members)
        .bind(coins)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    pub(super) async fn remove_mark(&self, member: &str, coin: &str) -> Result<()> {
        sqlx::query("DELETE FROM manual_marks WHERE user_id = $1 AND coin = $2")
            .bind(member)
            .bind(coin)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub(super) async fn has_mark(&self, member: &str, coin: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM manual_marks WHERE user_id = $1 AND coin = $2)",
        )
        .bind(member)
        .bind(coin)
        .fetch_one(&self.pool)
        .await?)
    }
    /// Every member's marks, in one query.
    pub(super) async fn marks(&self) -> Result<BTreeMap<String, BTreeSet<String>>> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT user_id, coin FROM manual_marks")
            .fetch_all(&self.pool)
            .await?;
        let mut marks: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (member, coin) in rows {
            marks.entry(member).or_default().insert(coin);
        }
        Ok(marks)
    }
}

/// What pressing the stop came to.
#[derive(Debug)]
pub(super) struct Pressed {
    /// The command in force, as Redis names it.
    pub(super) command_id: Value,
    /// A stop was in force already.
    pub(super) already: bool,
    /// Whether the database holds it.
    pub(super) durable: bool,
    /// Whether Redis holds it. Only Redis stops the worker.
    pub(super) in_store: bool,
}

/// Stops trading: the database first, then Redis, under the stop's lock if
/// Redis gives it. A stop the database holds reaches Redis by itself, before
/// the worker is next handed its accounts (`settle`), so of the two ways to be
/// cut off between the writes this order leaves the one that mends itself.
///
/// - The database fails: Redis is written all the same and trading stops.
///   The answer says the stop is not durable; the next comparison records it.
/// - Redis fails or does not answer: the database holds the stop, no account
///   is handed out until Redis holds it too, and the answer says so.
/// - Both fail: an error, and nothing is stopped.
///
/// A Redis that has failed is asked nothing more, and the database has been
/// written within seconds whatever Redis does. A stop already in force is
/// kept under its own command, and recorded if the database lacks it.
pub(super) async fn press_stop(s: &Platform, include_manual: bool) -> Result<Pressed> {
    let store = s.core.store.clone();
    let owner = uuid::Uuid::new_v4().to_string();
    let lock = stop_lock(store.as_ref(), &owner).await;
    if matches!(lock, Ok(false)) {
        return Err(Error::Conflict);
    }
    let pressed = press(s, include_manual, lock.is_ok()).await;
    if lock.is_ok() {
        // The lock runs out by itself if Redis does not take it back.
        let _ = soon(store.release(STOP_LOCK, &owner)).await;
    } else {
        // Redis may have given it without answering in time.
        tokio::spawn(async move {
            let _ = store.release(STOP_LOCK, &owner).await;
        });
    }
    pressed
}
async fn press(s: &Platform, include_manual: bool, store_up: bool) -> Result<Pressed> {
    let store = s.core.store.as_ref();
    let recorded = within(s.db.recorded_stop()).await;
    let held = if store_up {
        soon(store.get(STOP_KEY)).await
    } else {
        Err(state::StateError)
    };
    if let Ok(Some(held)) = &held
        && killed(held)
    {
        let recorded = recorded.ok().flatten();
        let durable = match Stop::held(held) {
            _ if recorded.is_some_and(|row| row.is(held)) => true,
            Some(stop) => within(s.db.record_stop(&stop)).await.is_ok(),
            None => false,
        };
        let command_id = held["commandId"].clone();
        return Ok(Pressed {
            command_id,
            already: true,
            durable,
            in_store: true,
        });
    }
    // A stop the database holds and Redis lost is put back as it was.
    let (stop, already, durable) = match recorded {
        Ok(Some(row)) => (row, true, true),
        _ => {
            let stop = Stop::pressed(include_manual);
            let durable = within(s.db.record_stop(&stop)).await.is_ok();
            (stop, false, durable)
        }
    };
    let mut in_store = false;
    for attempt in 0..STOP_STORE_TRIES {
        if !store_up {
            break;
        }
        if attempt > 0 {
            tokio::time::sleep(STOP_STORE_PAUSE).await;
        }
        if soon(store.put(STOP_KEY, stop.command(), 0)).await.is_ok() {
            in_store = true;
            break;
        }
    }
    if !in_store && !durable {
        return Err(Error::Unavailable);
    }
    Ok(Pressed {
        command_id: stop.command_id.into(),
        already,
        durable,
        in_store,
    })
}

/// Lifts the stop: the database first, then Redis. The caller holds the
/// stop's lock. If the database fails nothing has changed. If Redis then
/// fails the stop stays in Redis, the next comparison records it again, and
/// the reset is made again: a reset never leaves a stop in the database
/// alone, which would come back by itself after the operator saw it lifted.
pub(super) async fn reset_stop(s: &Platform) -> Result<()> {
    within(s.db.clear_stop()).await?;
    s.core.store.delete(STOP_KEY).await?;
    Ok(())
}

/// Takes the stop's lock, asking a few times.
pub(super) async fn stop_lock(store: &dyn Store, owner: &str) -> Result<bool> {
    for attempt in 0..STOP_LOCK_TRIES {
        if attempt > 0 {
            tokio::time::sleep(STOP_LOCK_PAUSE).await;
        }
        if soon(store.lease(STOP_LOCK, owner, STOP_LOCK_MS)).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What a comparison does about the stop.
#[derive(Debug, PartialEq)]
enum Fill {
    Nothing,
    /// The database holds this stop and Redis holds none, or a value that
    /// cannot be read or is no stop in force.
    Store(Stop),
    /// Redis holds this stop and the database none.
    Database(Stop),
}
/// A stop only fills a gap. One is never replaced by another or taken out:
/// when both hold a stop trading is stopped, and only a reset changes that.
/// A value in Redis that cannot be read, with no stop in the database, is
/// left to those who read it: they refuse on it. A stop only Redis holds is
/// recorded if `record` says so.
fn decide(recorded: Option<&Stop>, held: &state::Result<Option<Value>>, record: bool) -> Fill {
    match (recorded, held) {
        (Some(stop), Ok(held)) if !held.as_ref().is_some_and(killed) => Fill::Store(stop.clone()),
        (Some(stop), Err(_)) => Fill::Store(stop.clone()),
        (None, Ok(Some(held))) if record => Stop::held(held).map_or(Fill::Nothing, Fill::Database),
        _ => Fill::Nothing,
    }
}

/// Makes Redis and the database agree about the stop: before the worker is
/// handed its accounts and at the API's start. On a healthy store it is one
/// query and one read, and writes nothing. Anything to write is decided again
/// under the stop's lock, so a stop or a reset in flight is never undone.
///
/// An error means a stop may be missing from Redis: the caller hands nothing
/// out. A stop Redis holds that could not be recorded is not one: it is
/// recorded by the next comparison, and an emergency closure goes on.
pub(super) async fn settle(s: &Platform) -> Result<()> {
    compare(s, true).await
}
/// The same for an order that opens: only a stop the database holds is put
/// back into Redis, where the order's checks read it. Recording a stop only
/// Redis holds is left to the worker's next poll.
pub(super) async fn restore_stop(s: &Platform) -> Result<()> {
    compare(s, false).await
}
async fn compare(s: &Platform, record: bool) -> Result<()> {
    let store = s.core.store.as_ref();
    let recorded = s.db.recorded_stop().await?;
    let first = decide(recorded.as_ref(), &soon(store.get(STOP_KEY)).await, record);
    if first == Fill::Nothing {
        return Ok(());
    }
    let owner = uuid::Uuid::new_v4().to_string();
    if !stop_lock(store, &owner).await.unwrap_or(false) {
        return match first {
            Fill::Store(_) => Err(Error::Unavailable),
            _ => Ok(()),
        };
    }
    let copied = async {
        let recorded = within(s.db.recorded_stop()).await?;
        match decide(recorded.as_ref(), &soon(store.get(STOP_KEY)).await, record) {
            Fill::Nothing => {}
            Fill::Store(stop) => {
                soon(store.put(STOP_KEY, stop.command(), 0)).await?;
                tracing::error!(
                    target: "astradia::operations",
                    error_code = "stop_restored",
                    "Redis had lost the global stop the database holds; it has been put back and trading is stopped"
                );
            }
            Fill::Database(stop) => {
                if within(s.db.record_stop(&stop)).await.is_ok() {
                    tracing::warn!(
                        target: "astradia::operations",
                        error_code = "stop_recorded",
                        "A global stop was in force in Redis alone; it has been recorded in the database"
                    );
                }
            }
        }
        Ok(())
    }
    .await;
    let _ = soon(store.release(STOP_LOCK, &owner)).await;
    copied
}

/// Whether the database holds a stop that Redis, which holds `held`, lacks.
/// Such a stop is put back before the worker is next handed its accounts, so
/// `bot-status` does not report the bot as running and arming says the stop
/// is in force. A database that does not answer in time says no.
pub(super) async fn stop_to_restore(s: &Platform, held: &Value) -> bool {
    if killed(held) {
        return false;
    }
    let recorded = tokio::time::timeout(STATUS_WAIT, s.db.recorded_stop()).await;
    recorded.is_ok_and(|recorded| recorded.is_ok_and(|stop| stop.is_some()))
}

/// The marks Redis holds, recorded in the database: at the API's start, so
/// that marks from before the database kept them are kept from the first
/// deploy on. Nothing is removed. A mark only makes the bot leave a position
/// alone, so copying one is safe. Says whether Redis could be read in full.
async fn record_store_marks(s: &Platform) -> Result<()> {
    let mut after = String::new();
    let mut unread = false;
    loop {
        let members = s.db.user_ids_after(&after, MEMBERS_AT_ONCE).await?;
        let Some(last) = members.last() else { break };
        after = last.clone();
        let keys: Vec<String> = members.iter().map(|member| marks_key(member)).collect();
        let mut marks = Vec::new();
        for (member, held) in members.iter().zip(s.core.store.get_many(&keys).await) {
            unread |= held.is_err();
            let held = held.ok().flatten();
            let coins = held
                .as_ref()
                .and_then(Value::as_object)
                .into_iter()
                .flatten();
            marks.extend(
                coins
                    .filter(|(coin, _)| valid_coin(coin))
                    .map(|(coin, _)| (member.clone(), coin.clone())),
            );
        }
        s.db.record_marks(&marks).await?;
    }
    if unread {
        return Err(Error::Unavailable);
    }
    Ok(())
}

impl Platform {
    /// At start, before a request is served: the marks and a stop that Redis
    /// holds are recorded, and a stop the database holds goes back into
    /// Redis. A failure does not stop the start: the stop is compared again
    /// before the worker is handed its accounts, and the marks at the next
    /// start.
    pub(crate) async fn restore_durable_state(&self) {
        let marks = record_store_marks(self).await;
        let stop = settle(self).await;
        if marks.is_err() || stop.is_err() {
            tracing::error!(
                target: "astradia::operations",
                error_code = "durable_state_not_compared",
                "Redis could not be compared with the database at start; the stop is compared again before the worker is handed its accounts"
            );
        }
    }
}
