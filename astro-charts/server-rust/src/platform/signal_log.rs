//! A durable record of what the signals decided.
//!
//! A decision lives in Redis for a minute or a day and is then gone, so
//! nothing could say afterwards what the product had told the bot at a given
//! moment, or which release said it. `signal_decisions` keeps that: one row
//! each time what is handed out for a strategy and coin starts to differ from
//! the row before it, in what the bot acts on (the action, its size, the
//! exposure asked for, whether the row is blocked), in the UTC day it is
//! decided for, or in the release that decided it. So a strategy and coin in
//! use has a row for every day, and the row in force at a moment is the
//! latest one at or before it. The numbers a card shows change every minute
//! and are not kept.
//!
//! A row carries the minute the decision was handed out for, not the day it
//! is for.
//!
//! A row holds no score, weight or aspect, only what the bot was told. Nothing
//! serves the table: the signal is not for others to reproduce, and its
//! history would be a map of it. It is read in the database by the operator.
//! Only listed assets are kept; a custom coin belongs to its member's chart.
//!
//! Never on the path of a decision. A decision hands its row to a bounded
//! queue without waiting, a full queue drops the row, and one task writes the
//! rows one at a time. A database that is slow, down or still without the
//! table costs the record some rows and the decision nothing.
//!
//! The table is asked every time. A process keeps no memory of what it last
//! wrote for a decision that is made each minute, because another instance
//! may have written since: every decision that is made is offered, and the
//! statement itself leaves out what the row in force already says, which is
//! about one index lookup a minute for each coin in use. A day's kept
//! decision is read, not made, for the rest of its day, so a process that
//! reads it offers it once a minute until it has seen the table agree, and
//! every ten minutes after that, because another deployment running beside
//! it can write a row after its own. A row that could not be written is
//! therefore written by a later offer, and carries the minute of that offer.
use crate::{flight::locked, model::Strategy, strategy::Decision};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::mpsc, task::JoinHandle};

/// The table, created at start beside the others (`briefings.rs`). New: no
/// existing table is changed, and the release before this one never reads it.
/// A few dozen rows a day, so nothing prunes it.
pub(super) const TABLE: &str = "CREATE TABLE IF NOT EXISTS signal_decisions (
  strategy VARCHAR(32) NOT NULL,
  coin VARCHAR(20) NOT NULL,
  decided_from TIMESTAMPTZ NOT NULL,
  decision_day DATE NOT NULL,
  build VARCHAR(40) NOT NULL,
  action VARCHAR(120) NOT NULL,
  risk VARCHAR(16) NOT NULL,
  leverage DOUBLE PRECISION NOT NULL,
  target_exposure DOUBLE PRECISION,
  confidence DOUBLE PRECISION NOT NULL,
  blocked BOOLEAN NOT NULL,
  PRIMARY KEY (strategy, coin, decided_from)
)";
/// Writes the row unless the row in force at its minute says the same, and
/// answers whether the table agrees with the decision afterwards. It does not
/// when the minute already holds a row that says something else: a row is
/// never rewritten, and the next offer names a later minute. Both lookups are
/// on the primary key.
const RECORD: &str = "WITH in_force AS (
    SELECT decision_day, build, action, risk, leverage, target_exposure, blocked
    FROM signal_decisions
    WHERE strategy = $1 AND coin = $2 AND decided_from <= $3
    ORDER BY decided_from DESC LIMIT 1
  ), same AS (
    SELECT 1 FROM in_force
    WHERE decision_day = $4 AND build = $5 AND action = $6 AND risk = $7 AND leverage = $8
      AND target_exposure IS NOT DISTINCT FROM $9 AND blocked = $11
  ), written AS (
    INSERT INTO signal_decisions
      (strategy, coin, decided_from, decision_day, build, action, risk, leverage,
       target_exposure, confidence, blocked)
    SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11
    WHERE NOT EXISTS (SELECT 1 FROM same)
    ON CONFLICT (strategy, coin, decided_from) DO NOTHING
    RETURNING 1
  )
  SELECT EXISTS (SELECT 1 FROM same) OR EXISTS (SELECT 1 FROM written)";
/// Rows waiting for the writer: far above the few a minute there are.
const QUEUE: usize = 256;
/// How long one row is given to be written before it is left for next time.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
/// How often a process offers a day's kept decision while it has not seen
/// the table agree with it.
const OFFER_EVERY: Duration = Duration::from_secs(60);
/// How long the table's agreement is taken for granted before the decision
/// is offered again. During a deploy an older deployment can write its own
/// row after this one's, and the row in force would then name the wrong
/// release for the rest of the day.
const AGREED_FOR: Duration = Duration::from_secs(600);
/// A failure is logged at most this often, however many rows fail.
const WARN_EVERY: u64 = 60;
/// Text longer than its column is cut, not refused.
const ACTION_CHARS: usize = 120;
const RISK_CHARS: usize = 16;

#[derive(Clone, Debug)]
struct Entry {
    strategy: &'static str,
    coin: String,
    /// The minute the decision was handed out for.
    from: DateTime<Utc>,
    /// The UTC day it is decided for.
    day: NaiveDate,
    build: &'static str,
    action: String,
    risk: String,
    leverage: f64,
    target_exposure: Option<f64>,
    confidence: f64,
    blocked: bool,
    /// A day's kept decision, offered by a process that read it: the writer
    /// notes when the table is seen to agree.
    kept: bool,
}
/// The UTC day a decision is for. `None` for a moment out of range.
fn day_of(decision: &Decision) -> Option<NaiveDate> {
    Some(DateTime::from_timestamp_millis(decision.decision_at)?.date_naive())
}
impl Entry {
    /// `None` for a decision that cannot be stored as it is: a moment out of
    /// range, or a number that is not finite.
    fn of(
        strategy: Strategy,
        coin: &str,
        decision: &Decision,
        build: &'static str,
        kept: bool,
    ) -> Option<Self> {
        let from = DateTime::from_timestamp_millis(decision.timestamp)?;
        let day = day_of(decision)?;
        let finite = decision.leverage.is_finite()
            && decision.confidence.is_finite()
            && decision.target_exposure.is_none_or(f64::is_finite);
        finite.then(|| Self {
            strategy: label(strategy),
            coin: coin.to_owned(),
            from,
            day,
            build,
            action: decision.action.chars().take(ACTION_CHARS).collect(),
            risk: decision.risk.chars().take(RISK_CHARS).collect(),
            leverage: decision.leverage,
            target_exposure: decision.target_exposure,
            confidence: decision.confidence,
            blocked: decision.blocked,
            kept,
        })
    }
}
/// The name a strategy has in the table: the one it has in every payload.
fn label(strategy: Strategy) -> &'static str {
    match strategy {
        Strategy::Revised => "revised",
        Strategy::Archived => "archived-daily-v1",
        Strategy::Website => "website-backtest-v1",
    }
}
/// What one process knows of a day's kept decision: the day, when it last
/// offered it, and whether it has seen the table agree.
struct Kept {
    day: NaiveDate,
    offered: Instant,
    agreed: bool,
}
impl Kept {
    /// How long after the last offer the next one is due.
    fn wait(&self) -> Duration {
        if self.agreed { AGREED_FOR } else { OFFER_EVERY }
    }
}
/// By strategy and coin: as many entries as there are daily strategies and
/// assets their engines chart. Only ever locked for a lookup or an insert,
/// never across an await.
type KeptDays = Mutex<HashMap<&'static str, HashMap<String, Kept>>>;

pub(super) struct Log {
    queue: mpsc::Sender<Entry>,
    kept: Arc<KeptDays>,
}
impl Log {
    /// The log and its writer. The writer ends once the log is dropped and
    /// the rows it holds are written.
    fn new(runtime: &tokio::runtime::Handle, pool: PgPool, queue: usize) -> (Self, JoinHandle<()>) {
        let (sender, receiver) = mpsc::channel(queue);
        let kept = Arc::new(KeptDays::default());
        let writer = runtime.spawn(write_all(pool, kept.clone(), receiver));
        (
            Self {
                queue: sender,
                kept,
            },
            writer,
        )
    }
    /// Offers one row. Returns at once.
    fn offer(&self, entry: Entry) {
        if self.queue.try_send(entry).is_err() {
            warn("queue");
        }
    }
    /// Whether a day's kept decision is due to be offered at `now`, and notes
    /// that it is being offered: once a minute until the table has been seen
    /// to agree, then every ten minutes.
    fn due(&self, strategy: &'static str, coin: &str, day: NaiveDate, now: Instant) -> bool {
        let mut days = locked(&self.kept);
        let coins = days.entry(strategy).or_default();
        let fresh = Kept {
            day,
            offered: now,
            agreed: false,
        };
        match coins.get_mut(coin) {
            Some(known)
                if known.day == day
                    && now.saturating_duration_since(known.offered) < known.wait() =>
            {
                false
            }
            Some(known) => {
                *known = fresh;
                true
            }
            None => {
                coins.insert(coin.to_owned(), fresh);
                true
            }
        }
    }
}
/// Notes that the table was seen to agree with a day's kept decision.
fn agreed(kept: &KeptDays, entry: &Entry) {
    if let Some(known) = locked(kept)
        .get_mut(entry.strategy)
        .and_then(|coins| coins.get_mut(entry.coin.as_str()))
        && known.day == entry.day
    {
        known.agreed = true;
    }
}
async fn write_all(pool: PgPool, kept: Arc<KeptDays>, mut rows: mpsc::Receiver<Entry>) {
    while let Some(entry) = rows.recv().await {
        match tokio::time::timeout(WRITE_TIMEOUT, record(&pool, &entry)).await {
            Ok(Ok(true)) if entry.kept => agreed(&kept, &entry),
            // Written, or its minute holds another row: a later offer names
            // a later minute.
            Ok(Ok(_)) => {}
            Ok(Err(_)) => warn("database"),
            Err(_) => warn("timeout"),
        }
    }
}
/// Writes the row unless the row in force says the same. `true` when the
/// table agrees with the decision afterwards.
async fn record(pool: &PgPool, entry: &Entry) -> sqlx::Result<bool> {
    sqlx::query_scalar(RECORD)
        .bind(entry.strategy)
        .bind(&entry.coin)
        .bind(entry.from)
        .bind(entry.day)
        .bind(entry.build)
        .bind(&entry.action)
        .bind(&entry.risk)
        .bind(entry.leverage)
        .bind(entry.target_exposure)
        .bind(entry.confidence)
        .bind(entry.blocked)
        .fetch_one(pool)
        .await
}
/// One line a minute at most, and never the database's own words.
fn warn(reason: &'static str) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |since| since.as_secs().max(1));
    let last = LAST.load(Ordering::Relaxed);
    let due = last == 0 || now.saturating_sub(last) >= WARN_EVERY;
    if due
        && LAST
            .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        tracing::warn!(
            target: "astradia::signals",
            error_code = "signal_log_unavailable",
            reason,
            "A signal decision could not be recorded; a later offer writes it"
        );
    }
}

static LOG: OnceLock<Log> = OnceLock::new();
/// Starts this process's log, once.
pub(super) fn start(runtime: &tokio::runtime::Handle, pool: PgPool) {
    let (log, _writer) = Log::new(runtime, pool, QUEUE);
    // Already started: the new log is dropped, and its writer ends with it.
    LOG.set(log).ok();
}
/// A decision that was just made, for any strategy.
pub(super) fn made(strategy: Strategy, coin: &str, decision: &Decision, build: &'static str) {
    #[cfg(test)]
    handed("made", strategy, coin, decision);
    if let Some(log) = LOG.get()
        && let Some(entry) = Entry::of(strategy, coin, decision, build, false)
    {
        log.offer(entry);
    }
}
/// A day's kept decision that was just read. Costs a lookup, and a row only
/// while this process has not seen the table agree with it.
pub(super) fn kept(strategy: Strategy, coin: &str, decision: &Decision, build: &'static str) {
    #[cfg(test)]
    handed("kept", strategy, coin, decision);
    let Some(log) = LOG.get() else {
        return;
    };
    let Some(day) = day_of(decision) else {
        return;
    };
    if log.due(label(strategy), coin, day, Instant::now())
        && let Some(entry) = Entry::of(strategy, coin, decision, build, true)
    {
        log.offer(entry);
    }
}

/// What the decision path handed over, for the tests of that path, where no
/// log runs: how (made or kept), the strategy, the coin, and the minute.
#[cfg(test)]
pub(super) type Handed = (&'static str, &'static str, String, i64);
#[cfg(test)]
thread_local! {
    pub(super) static HANDED: std::cell::RefCell<Vec<Handed>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
#[cfg(test)]
fn handed(how: &'static str, strategy: Strategy, coin: &str, decision: &Decision) {
    HANDED.with_borrow_mut(|all| {
        all.push((how, label(strategy), coin.to_owned(), decision.timestamp));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{
        Database,
        tests::{database, drop_database},
    };

    const MINUTE: i64 = 60_000;
    const DAY: i64 = 86_400_000;
    /// 2024-03-01 00:00 UTC.
    const START: i64 = 1_709_251_200_000;

    fn decision(action: &str, blocked: bool, decision_at: i64, timestamp: i64) -> Decision {
        Decision {
            strategy: Strategy::Revised,
            action: action.into(),
            risk: if action.starts_with("WAIT") {
                "NONE"
            } else {
                "TINY"
            }
            .into(),
            confidence: 40.,
            leverage: 1.,
            target_exposure: None,
            decision_at,
            timestamp,
            blocked,
            scores: None,
        }
    }
    /// The standard strategy's decision of a minute counted from `START`.
    fn standard(coin: &str, minute: i64, action: &str) -> Entry {
        let at = START + minute * MINUTE;
        let made = decision(action, action.contains("unavailable"), at, at);
        Entry::of(Strategy::Revised, coin, &made, "abc123", false).unwrap()
    }
    /// A daily strategy's decision handed out in a minute counted from
    /// `START`: it is for the UTC day that minute is in.
    fn daily(coin: &str, minute: i64, action: &str) -> Entry {
        let at = START + minute * MINUTE;
        let made = decision(action, false, at.div_euclid(DAY) * DAY, at);
        Entry::of(Strategy::Archived, coin, &made, "abc123", false).unwrap()
    }
    fn by(mut entry: Entry, build: &'static str) -> Entry {
        entry.build = build;
        entry
    }
    /// One instance's log: offers the rows, then waits for its writer to
    /// have written all of them.
    async fn log_of(db: &Database, rows: Vec<Entry>) {
        let (log, writer) = Log::new(&tokio::runtime::Handle::current(), db.pool.clone(), QUEUE);
        for row in rows {
            log.offer(row);
        }
        drop(log);
        writer.await.unwrap();
    }
    type Shown = (String, String, String, String, String);
    async fn table(db: &Database) -> Vec<Shown> {
        sqlx::query_as(
            "SELECT strategy, coin, to_char(decided_from AT TIME ZONE 'UTC', 'DD HH24:MI'), \
             action, build FROM signal_decisions ORDER BY strategy, coin, decided_from",
        )
        .fetch_all(&db.pool)
        .await
        .unwrap()
    }
    fn row(strategy: &str, coin: &str, from: &str, action: &str, build: &str) -> Shown {
        (
            strategy.into(),
            coin.into(),
            from.into(),
            action.into(),
            build.into(),
        )
    }
    fn revised(coin: &str, from: &str, action: &str) -> Shown {
        row("revised", coin, from, action, "abc123")
    }
    fn archived(from: &str, action: &str) -> Shown {
        row("archived-daily-v1", "BTC", from, action, "abc123")
    }

    #[tokio::test]
    async fn a_row_is_written_when_what_the_bot_acts_on_the_day_or_the_release_changes() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::raw_sql(TABLE).execute(&db.pool).await.unwrap();
        let mut confident = standard("BTC", 1, "LONG (tiny)");
        confident.confidence = 97.;
        for (entry, written) in [
            (standard("BTC", 0, "LONG (tiny)"), true),
            // The same act with another confidence is not a change.
            (confident, false),
            (standard("BTC", 2, "WAIT"), true),
            (standard("BTC", 3, "WAIT"), false),
            // A row the bot may neither open nor close on is a change too.
            (standard("BTC", 4, "WAIT (prices unavailable)"), true),
            (standard("BTC", 5, "WAIT"), true),
            // Another coin has its own history.
            (standard("ETH", 1, "WAIT"), true),
            // The next UTC day starts with a row, changed or not...
            (standard("BTC", 1440, "WAIT"), true),
            (standard("BTC", 1441, "WAIT"), false),
            // ...and so does another release that decides the same.
            (by(standard("BTC", 1442, "WAIT"), "def456"), true),
            (by(standard("BTC", 1443, "WAIT"), "def456"), false),
        ] {
            let before = table(&db).await.len();
            // The table agrees afterwards either way.
            assert!(record(&db.pool, &entry).await.unwrap(), "{entry:?}");
            let grew = table(&db).await.len() - before;
            assert_eq!(grew, usize::from(written), "{entry:?}");
        }
        assert_eq!(
            table(&db).await,
            [
                revised("BTC", "01 00:00", "LONG (tiny)"),
                revised("BTC", "01 00:02", "WAIT"),
                revised("BTC", "01 00:04", "WAIT (prices unavailable)"),
                revised("BTC", "01 00:05", "WAIT"),
                revised("BTC", "02 00:00", "WAIT"),
                row("revised", "BTC", "02 00:02", "WAIT", "def456"),
                revised("ETH", "01 00:01", "WAIT"),
            ]
        );
        drop_database(db).await;
    }
    #[tokio::test]
    async fn two_instances_taking_turns_leave_every_change_in_the_table() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::raw_sql(TABLE).execute(&db.pool).await.unwrap();
        // One instance decides the first and third minutes, the other the
        // second: a return to the earlier decision is a change like any other.
        log_of(&db, vec![standard("BTC", 0, "WAIT")]).await;
        log_of(&db, vec![standard("BTC", 1, "LONG (tiny)")]).await;
        log_of(&db, vec![standard("BTC", 2, "WAIT")]).await;
        // A restart, or a third instance, repeats nothing that is there.
        log_of(
            &db,
            vec![standard("BTC", 3, "WAIT"), standard("BTC", 4, "WAIT")],
        )
        .await;
        assert_eq!(
            table(&db).await,
            [
                revised("BTC", "01 00:00", "WAIT"),
                revised("BTC", "01 00:01", "LONG (tiny)"),
                revised("BTC", "01 00:02", "WAIT"),
            ]
        );
        drop_database(db).await;
    }
    #[tokio::test]
    async fn a_row_that_arrives_late_is_put_right_by_the_next_minute() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::raw_sql(TABLE).execute(&db.pool).await.unwrap();
        // The bot was told WAIT, LONG for one minute, then WAIT again. The
        // return to WAIT reached the table first, when it still ended in
        // WAIT, so nothing was written; the LONG arrived after it.
        log_of(&db, vec![standard("BTC", 0, "WAIT")]).await;
        log_of(&db, vec![standard("BTC", 6, "WAIT")]).await;
        log_of(&db, vec![standard("BTC", 5, "LONG (tiny)")]).await;
        // The next minute's decision is offered like every other, finds the
        // table saying LONG, and is written.
        log_of(&db, vec![standard("BTC", 7, "WAIT")]).await;
        assert_eq!(
            table(&db).await,
            [
                revised("BTC", "01 00:00", "WAIT"),
                revised("BTC", "01 00:05", "LONG (tiny)"),
                revised("BTC", "01 00:07", "WAIT"),
            ]
        );
        drop_database(db).await;
    }
    #[tokio::test]
    async fn a_minute_that_holds_another_row_is_not_rewritten_and_the_next_offer_is_kept() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::raw_sql(TABLE).execute(&db.pool).await.unwrap();
        assert!(record(&db.pool, &standard("BTC", 0, "WAIT")).await.unwrap());
        // Two instances decided the same minute differently: the first row
        // stays, and the table is known not to agree with the second.
        let other = standard("BTC", 0, "LONG (tiny)");
        assert!(!record(&db.pool, &other).await.unwrap());
        assert_eq!(table(&db).await, [revised("BTC", "01 00:00", "WAIT")]);
        // Offered again a minute later, it is written.
        assert!(
            record(&db.pool, &standard("BTC", 1, "LONG (tiny)"))
                .await
                .unwrap()
        );
        assert_eq!(
            table(&db).await,
            [
                revised("BTC", "01 00:00", "WAIT"),
                revised("BTC", "01 00:01", "LONG (tiny)"),
            ]
        );
        drop_database(db).await;
    }
    #[tokio::test]
    async fn a_daily_strategy_has_its_first_decision_of_a_day_and_the_kept_one_when_it_differs() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::raw_sql(TABLE).execute(&db.pool).await.unwrap();
        log_of(
            &db,
            vec![
                // The first poll after midnight, then the decision kept from
                // 00:02, which says the same: one row for the day.
                daily("BTC", 0, "SHORT"),
                daily("BTC", 1, "SHORT"),
                daily("BTC", 2, "SHORT"),
                // The next day decides the same again: a row of its own, at
                // the minute it was handed out.
                daily("BTC", 1440, "SHORT"),
                daily("BTC", 1442, "SHORT"),
                // A day whose kept decision differs from its first one.
                daily("BTC", 2880, "WAIT"),
                daily("BTC", 2882, "LONG (tiny)"),
                // A release deployed that afternoon decides differently.
                by(daily("BTC", 2880 + 14 * 60, "SHORT"), "def456"),
            ],
        )
        .await;
        assert_eq!(
            table(&db).await,
            [
                archived("01 00:00", "SHORT"),
                archived("02 00:00", "SHORT"),
                archived("03 00:00", "WAIT"),
                archived("03 00:02", "LONG (tiny)"),
                row("archived-daily-v1", "BTC", "03 14:00", "SHORT", "def456"),
            ]
        );
        drop_database(db).await;
    }
    #[tokio::test]
    async fn a_row_lost_to_a_database_without_the_table_is_written_by_a_later_offer() {
        let Some(db) = database().await else {
            return;
        };
        // No table yet, as when the database is not there: the row is lost.
        assert!(record(&db.pool, &daily("BTC", 2, "SHORT")).await.is_err());
        log_of(&db, vec![daily("BTC", 2, "SHORT")]).await;
        sqlx::raw_sql(TABLE).execute(&db.pool).await.unwrap();
        assert!(table(&db).await.is_empty());
        // The day's decision is read again and offered again: it is written,
        // under the minute of that offer.
        let mut again = daily("BTC", 9, "SHORT");
        again.kept = true;
        assert!(record(&db.pool, &again).await.unwrap());
        assert_eq!(table(&db).await, [archived("01 00:09", "SHORT")]);
        drop_database(db).await;
    }
    #[tokio::test]
    async fn the_table_is_created_by_the_start_once_and_without_touching_another() {
        let Some(db) = database().await else {
            return;
        };
        let pending = Database::pending_schema(&db.pool).await.unwrap();
        assert!(pending.iter().any(|statement| statement == TABLE));
        let created = db.create_missing_schema().await.unwrap();
        assert!(created.iter().any(|statement| statement == TABLE));
        // Nothing is left to do, and a second start does nothing.
        assert!(Database::pending_schema(&db.pool).await.unwrap().is_empty());
        assert!(db.create_missing_schema().await.unwrap().is_empty());
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT column_name::text FROM information_schema.columns \
             WHERE table_schema = current_schema() AND table_name = 'signal_decisions' \
             ORDER BY ordinal_position",
        )
        .fetch_all(&db.pool)
        .await
        .unwrap();
        // Typed columns only: no score, weight or aspect is kept.
        assert_eq!(
            columns,
            [
                "strategy",
                "coin",
                "decided_from",
                "decision_day",
                "build",
                "action",
                "risk",
                "leverage",
                "target_exposure",
                "confidence",
                "blocked"
            ]
        );
        drop_database(db).await;
    }

    /// A log with nothing reading its queue.
    fn unread(queue: usize) -> (Log, mpsc::Receiver<Entry>) {
        let (sender, receiver) = mpsc::channel(queue);
        let log = Log {
            queue: sender,
            kept: Arc::default(),
        };
        (log, receiver)
    }
    #[tokio::test]
    async fn offering_a_row_never_waits_and_a_full_or_closed_queue_only_drops_it() {
        let (log, mut receiver) = unread(1);
        // Nothing reads the queue: the second and third rows have no room.
        for minute in 0..3 {
            log.offer(standard("BTC", minute, "WAIT"));
        }
        assert!(receiver.try_recv().is_ok());
        assert!(receiver.try_recv().is_err());
        // A writer that is gone is the same.
        drop(receiver);
        log.offer(standard("BTC", 9, "WAIT"));
    }
    #[tokio::test]
    async fn a_days_kept_decision_is_offered_each_minute_until_the_table_is_seen_to_agree() {
        let (log, _receiver) = unread(4);
        let day = |n: u32| NaiveDate::from_ymd_opt(2024, 3, n).unwrap();
        let read = Instant::now();
        let later = |seconds: u64| read + Duration::from_secs(seconds);
        // The first read of the day's decision offers it; the reads of the
        // same minute do not.
        assert!(log.due("archived-daily-v1", "BTC", day(1), read));
        assert!(!log.due("archived-daily-v1", "BTC", day(1), later(1)));
        assert!(!log.due("archived-daily-v1", "BTC", day(1), later(59)));
        // Another coin and another strategy are told apart.
        assert!(log.due("archived-daily-v1", "ETH", day(1), later(1)));
        assert!(log.due("website-backtest-v1", "BTC", day(1), later(1)));
        // Nothing was seen to be written: a minute on it is offered again.
        assert!(log.due("archived-daily-v1", "BTC", day(1), later(60)));
        assert!(!log.due("archived-daily-v1", "BTC", day(1), later(61)));
        // A row of another day settles nothing.
        agreed(&log.kept, &daily("BTC", 1442, "SHORT"));
        assert!(log.due("archived-daily-v1", "BTC", day(1), later(120)));
        // The writer saw the table agree: nothing for ten minutes...
        let mut written = daily("BTC", 2, "SHORT");
        written.kept = true;
        agreed(&log.kept, &written);
        assert!(!log.due("archived-daily-v1", "BTC", day(1), later(180)));
        assert!(!log.due("archived-daily-v1", "BTC", day(1), later(719)));
        // ...then it is offered once more, in case another deployment wrote
        // after it, and each minute again until the table is seen to agree.
        assert!(log.due("archived-daily-v1", "BTC", day(1), later(720)));
        assert!(!log.due("archived-daily-v1", "BTC", day(1), later(779)));
        assert!(log.due("archived-daily-v1", "BTC", day(1), later(780)));
        agreed(&log.kept, &written);
        assert!(!log.due("archived-daily-v1", "BTC", day(1), later(900)));
        // The next day's decision starts over.
        assert!(log.due("archived-daily-v1", "BTC", day(2), later(1_000)));
        assert!(!log.due("archived-daily-v1", "BTC", day(2), later(1_001)));
    }
    #[tokio::test]
    async fn the_writer_notes_agreement_only_for_a_days_kept_decision_the_table_holds() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::raw_sql(TABLE).execute(&db.pool).await.unwrap();
        let (log, writer) = Log::new(&tokio::runtime::Handle::current(), db.pool.clone(), QUEUE);
        let day = NaiveDate::from_ymd_opt(2024, 3, 1).unwrap();
        let read = Instant::now();
        assert!(log.due("archived-daily-v1", "BTC", day, read));
        let mut read_from_the_day = daily("BTC", 3, "SHORT");
        read_from_the_day.kept = true;
        log.offer(read_from_the_day);
        let kept = log.kept.clone();
        drop(log);
        writer.await.unwrap();
        assert_eq!(table(&db).await, [archived("01 00:03", "SHORT")]);
        // Read in one statement: the lock is not held while the schema is dropped.
        let agreed = locked(&kept)["archived-daily-v1"]["BTC"].agreed;
        assert!(agreed);
        drop_database(db).await;
    }
    #[tokio::test]
    async fn the_writer_takes_a_minute_that_holds_another_row_for_no_agreement() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::raw_sql(TABLE).execute(&db.pool).await.unwrap();
        // Another instance decided this minute differently and wrote first.
        assert!(record(&db.pool, &daily("BTC", 3, "WAIT")).await.unwrap());
        let (log, writer) = Log::new(&tokio::runtime::Handle::current(), db.pool.clone(), QUEUE);
        let day = NaiveDate::from_ymd_opt(2024, 3, 1).unwrap();
        let read = Instant::now();
        assert!(log.due("archived-daily-v1", "BTC", day, read));
        let mut ours = daily("BTC", 3, "SHORT");
        ours.kept = true;
        log.offer(ours);
        let kept = log.kept.clone();
        drop(log);
        writer.await.unwrap();
        // The row stands, and the table is not taken to hold ours: a later
        // read offers it again, under a later minute.
        assert_eq!(table(&db).await, [archived("01 00:03", "WAIT")]);
        let agreed = locked(&kept)["archived-daily-v1"]["BTC"].agreed;
        assert!(!agreed);
        drop_database(db).await;
    }
    #[test]
    fn a_decision_that_cannot_be_stored_is_left_out_and_long_text_is_cut() {
        let of = |made: &Decision| Entry::of(Strategy::Revised, "BTC", made, "b", false);
        let mut broken = decision("WAIT", false, START, START);
        broken.leverage = f64::NAN;
        assert!(of(&broken).is_none());
        broken.leverage = 1.;
        broken.target_exposure = Some(f64::INFINITY);
        assert!(of(&broken).is_none());
        broken.target_exposure = None;
        broken.timestamp = i64::MAX;
        assert!(of(&broken).is_none());
        broken.timestamp = START;
        broken.decision_at = i64::MIN;
        assert!(of(&broken).is_none());
        let long = decision(&"é".repeat(500), false, START, START);
        assert_eq!(of(&long).unwrap().action.chars().count(), ACTION_CHARS);
        // The row is of the minute it was handed out for and the day it is for.
        let kept = decision("SHORT", false, START, START + 14 * 60 * MINUTE);
        let entry = of(&kept).unwrap();
        assert_eq!(entry.from.timestamp_millis(), START + 14 * 60 * MINUTE);
        assert_eq!(entry.day, NaiveDate::from_ymd_opt(2024, 3, 1).unwrap());
    }
}
