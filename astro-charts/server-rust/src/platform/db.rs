use super::{Error, Result, access::Plan};
use crate::vault::Vault;
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::{str::FromStr, time::Duration};
#[derive(Clone)]
pub struct Database {
    pub pool: PgPool,
}
/// Sensitive columns never enter this object. Public responses use explicit DTOs.
#[derive(Clone)]
pub struct User {
    pub data: Value,
}
impl User {
    pub fn text(&self, k: &str) -> &str {
        self.data[k].as_str().unwrap_or("")
    }
    pub fn id(&self) -> &str {
        self.text("id")
    }
    pub fn yes(&self, k: &str) -> bool {
        self.data[k].as_bool().unwrap_or(false)
    }
    pub fn privy_ready(&self) -> bool {
        !self.text("privy_agent_wallet_id").is_empty()
            && self.yes("privy_agent_registered")
            && !self.text("wallet_address").is_empty()
            && self
                .text("wallet_address")
                .eq_ignore_ascii_case(self.text("privy_agent_address"))
    }
    pub fn has_key(&self) -> bool {
        self.yes("has_bytea_key")
    }
    pub fn enabled(&self) -> Vec<String> {
        self.data["bot_enabled_coins"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_else(|| vec!["BTC".into()])
    }
    pub fn public(&self) -> Value {
        json!({"id":self.id(),"email":self.text("email"),"createdAt":timestamp(self.text("created_at")),"subscription":{"status":self.data["subscription_status"],"provider":self.data["subscription_provider"],"expiresAt":timestamp(self.text("subscription_expires_at")),"plan":self.plan_at(chrono::Utc::now()).map(Plan::name),"marketsUntil":timestamp(self.text("markets_until"))}})
    }
}
/// PostgreSQL's SQLSTATE for a statement that names a column that is not there.
const UNDEFINED_COLUMN: &str = "42703";
/// BYTEA homes on `users` for secrets that used to live in TEXT columns.
/// Additive and nullable: an older instance never names these columns and is
/// unaffected. Each is added by the start that first finds it missing.
pub(super) const SECRET_COLUMNS: [&str; 2] = ["solana_key_cipher", "password_hash_bytes"];
/// A column on `users` that a BYTEA column replaced. Nothing reads it, writes
/// it, filters on it or needs it to exist: a later release drops it. Only the
/// inventory names it, and only after finding that it is still there.
struct Retired {
    /// The name its count is published under.
    report: &'static str,
    column: &'static str,
    /// What the column holds that its replacement does not.
    held: &'static str,
}
/// What an attempt to drop the retired columns and table came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Retirement {
    /// They were dropped by this call.
    Dropped,
    /// They were already gone.
    NothingLeft,
    /// Something in them is kept nowhere else; nothing was dropped. Names the
    /// count that was not zero.
    StillHolds(&'static str),
}
/// All names are fixed here, in code.
const RETIRED: [Retired; 3] = [
    Retired {
        report: "tradingKeyText",
        column: "hyperliquid_api_key_encrypted",
        held: "hyperliquid_api_key_encrypted IS NOT NULL",
    },
    Retired {
        report: "solanaKeyText",
        column: "solana_private_key_encrypted",
        held: "solana_private_key_encrypted IS NOT NULL",
    },
    // Every account created before the column was retired still has its hash
    // here as well as in the BYTEA column, so counting values would publish
    // how many accounts there are. Only a hash with no BYTEA copy is counted:
    // that is what dropping the column would lose.
    Retired {
        report: "passwordHashText",
        column: "password_hash",
        held: "password_hash IS NOT NULL AND password_hash_bytes IS NULL",
    },
];
/// Every column a loaded `User` may carry, named one by one, plus one flag
/// derived from the key column. Nothing else in the table can reach a `User`:
/// a secret column that exists today or is added later is excluded by default
/// instead of having to be remembered in a list of things to strip.
const SAFE_USER: &str = "jsonb_build_object('id',u.id,'email',u.email,'created_at',u.created_at,'subscription_status',u.subscription_status,'subscription_provider',u.subscription_provider,'subscription_expires_at',u.subscription_expires_at,'markets_until',u.markets_until,'stripe_customer_id',u.stripe_customer_id,'alchemy_id',u.alchemy_id,'wallet_address',u.wallet_address,'trading_bot_enabled',u.trading_bot_enabled,'bot_enabled_coins',u.bot_enabled_coins,'ignore_personal_luck',u.ignore_personal_luck,'privy_agent_wallet_id',u.privy_agent_wallet_id,'privy_agent_address',u.privy_agent_address,'privy_agent_registered',u.privy_agent_registered,'birth_date',u.birth_date,'birth_time',u.birth_time,'birth_location',u.birth_location,'birth_latitude',u.birth_latitude,'birth_longitude',u.birth_longitude,'birth_timezone_offset',u.birth_timezone_offset,'current_location',u.current_location,'current_latitude',u.current_latitude,'current_longitude',u.current_longitude,'has_bytea_key',u.hl_key_cipher IS NOT NULL)";
/// A provider's renewal notice arrives a little after the paid period ends.
/// While a membership is still marked active, the worker keeps the account for
/// this long past the stored expiry, so a renewing member is not dropped (and
/// no exit that falls due is voided) in that gap. A membership the provider has
/// ended is lapsed at once, whatever its date. Trading is part of Markets: a
/// membership that is Pro alone is none to the worker.
const RENEWAL_GRACE_HOURS: i64 = 6;
fn managed_by_worker(u: &User, now: chrono::DateTime<chrono::Utc>) -> bool {
    u.has_plan_at(
        Plan::Markets,
        now - chrono::Duration::hours(RENEWAL_GRACE_HOURS),
    )
}
/// The longest any one statement on a pooled connection may run. The slowest
/// statement a request makes takes milliseconds; without a limit a stalled
/// one would hold one of the ten connections for as long as it ran. Work that
/// legitimately runs longer sets its own limit on its own connection.
pub(super) const STATEMENT_TIMEOUT: &str = "15s";
/// How long a pooled connection may sit idle inside an open transaction
/// before the server ends its session. Such a session keeps its locks and
/// holds back vacuum; no transaction here waits on anything but its own
/// statements.
pub(super) const IDLE_IN_TRANSACTION_TIMEOUT: &str = "60s";
/// How long schema changes wait for a table lock. Every ordinary query on the
/// table queues behind a waiting schema change, so the wait is kept short and
/// the change is tried again a little later instead.
pub(super) const DDL_LOCK_TIMEOUT: &str = "2s";
/// The pauses before the second, third and fourth try of a schema change
/// that could not get its table lock. Between tries nothing is queued.
const DDL_RETRY_PAUSES: [std::time::Duration; 3] = [
    std::time::Duration::from_secs(1),
    std::time::Duration::from_secs(2),
    std::time::Duration::from_secs(4),
];
/// PostgreSQL's SQLSTATE for a lock that was not granted within `lock_timeout`.
const LOCK_NOT_AVAILABLE: &str = "55P03";
fn lock_not_available(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|database| database.code())
        .as_deref()
        == Some(LOCK_NOT_AVAILABLE)
}
/// Runs a schema change, and runs it again after a pause each time it gave up
/// waiting for its table lock: a few short waits instead of one long one.
/// Any other error, or the last lock timeout, is returned as it is.
pub(super) async fn retrying_lock_timeouts<T, F, Fut>(mut attempt: F) -> sqlx::Result<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = sqlx::Result<T>>,
{
    let mut pauses = DDL_RETRY_PAUSES.iter();
    loop {
        match attempt().await {
            Err(error) if lock_not_available(&error) => match pauses.next() {
                Some(pause) => tokio::time::sleep(*pause).await,
                None => return Err(error),
            },
            done => return done,
        }
    }
}
/// The options every pooled connection is opened with.
fn pooled(options: PgConnectOptions) -> PgConnectOptions {
    options.options([
        ("statement_timeout", STATEMENT_TIMEOUT),
        (
            "idle_in_transaction_session_timeout",
            IDLE_IN_TRANSACTION_TIMEOUT,
        ),
    ])
}
impl Database {
    pub async fn connect(url: &str) -> Result<Self> {
        let parsed = reqwest::Url::parse(url).map_err(|_| Error::Unavailable)?;
        let local = parsed
            .host_str()
            .is_some_and(|h| matches!(h, "localhost" | "127.0.0.1" | "[::1]"));
        let options = PgConnectOptions::from_str(url)
            .map_err(|_| Error::Unavailable)?
            .ssl_mode(if local {
                PgSslMode::Disable
            } else {
                if parsed
                    .host_str()
                    .is_some_and(|h| h.ends_with(".railway.internal"))
                {
                    PgSslMode::Disable
                } else {
                    PgSslMode::Require
                }
            });
        // A connection is not pinged before every statement: that was one
        // more round trip on each one. It is still checked when it goes back
        // to the pool, and one that died while idle fails one statement.
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(10))
            .test_before_acquire(false)
            .connect_with(pooled(options))
            .await
            .map_err(|_| Error::Unavailable)?;
        Ok(Self { pool })
    }
    pub async fn user(&self, id: &str) -> Result<Option<User>> {
        self.find("id", id).await
    }
    /// Membership checks run on every paid request. Project only the three
    /// fields they need, so PostgreSQL never serializes avatars or credentials.
    pub async fn membership(&self, id: &str) -> Result<Option<User>> {
        Ok(sqlx::query_scalar::<_, Value>(
            "SELECT jsonb_build_object('subscription_status', subscription_status, 'subscription_expires_at', subscription_expires_at, 'markets_until', markets_until) FROM users WHERE id=$1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .map(|data| User { data }))
    }
    pub async fn email(&self, email: &str) -> Result<Option<User>> {
        self.find("email", email).await
    }
    pub async fn external(&self, id: &str) -> Result<Option<User>> {
        self.find("alchemy_id", id).await
    }
    pub async fn wallet(&self, address: &str) -> Result<Option<User>> {
        let q = format!("SELECT {SAFE_USER} FROM users u WHERE lower(wallet_address)=lower($1)");
        Ok(sqlx::query_scalar::<_, Value>(&q)
            .bind(address)
            .fetch_optional(&self.pool)
            .await?
            .map(|data| User { data }))
    }
    async fn find(&self, column: &str, value: &str) -> Result<Option<User>> {
        let q = format!("SELECT {SAFE_USER} FROM users u WHERE {column}=$1");
        Ok(sqlx::query_scalar::<_, Value>(&q)
            .bind(value)
            .fetch_optional(&self.pool)
            .await?
            .map(|data| User { data }))
    }
    /// The password hash, from its BYTEA column and nowhere else. Every
    /// account has one there; an account without one has no password to
    /// sign in with.
    pub async fn password(&self, id: &str) -> Result<SecretString> {
        let stored: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT password_hash_bytes FROM users WHERE id=$1")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
        let bytes = stored.ok_or(Error::Unauthorized)?;
        Ok(String::from_utf8(bytes)
            .map_err(|_| Error::Unavailable)?
            .into())
    }
    /// What the retired columns and the replaced table still hold, for the
    /// release that drops them. A column is counted only while it exists and
    /// is `null` once it is gone, so this works before and after the drop.
    /// Counts only, and only of what was never moved: no id, and nothing that
    /// tells how many accounts there are.
    pub async fn legacy_inventory(&self) -> Result<Value> {
        // `users` is resolved here exactly as the counts below resolve it.
        let present: Vec<String> = sqlx::query_scalar(
            "SELECT ARRAY(SELECT a.attname::text FROM pg_attribute a WHERE a.attrelid = to_regclass('users') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = ANY($1))",
        )
        .bind(RETIRED.map(|retired| retired.column).as_slice())
        .fetch_one(&self.pool)
        .await?;
        let mut inventory = serde_json::Map::new();
        for retired in &RETIRED {
            let held = self.retired_count(retired, &present).await?;
            inventory.insert(retired.report.into(), json!(held));
        }
        let without_bytes: i64 =
            sqlx::query_scalar("SELECT count(*) FROM users WHERE password_hash_bytes IS NULL")
                .fetch_one(&self.pool)
                .await?;
        inventory.insert("passwordsWithoutBytes".into(), json!(without_bytes));
        let old_table: bool =
            sqlx::query_scalar("SELECT to_regclass('audio_briefings') IS NOT NULL")
                .fetch_one(&self.pool)
                .await?;
        inventory.insert("oldBriefingsTable".into(), json!(old_table));
        Ok(inventory.into())
    }
    /// How much one retired column still holds, or `None` when the column is
    /// not in `present` or was dropped after `present` was read.
    /// Drops the columns and the table that were replaced. Called only once
    /// no running code names them (the release before this one stopped), and
    /// only does anything while they still exist.
    ///
    /// Everything happens in one transaction under the schema lock. Inside
    /// it, with the table locked against writers, every retired column is
    /// counted again: if one still holds a value its replacement does not, or
    /// any account is without its password bytes, nothing is dropped. What is
    /// dropped therefore held nothing that is not kept elsewhere.
    ///
    /// The table lock is waited for briefly and asked for again a few times
    /// (`retrying_lock_timeouts`): every query on `users` queues behind it.
    pub async fn retire_legacy_schema(&self) -> Result<Retirement> {
        Ok(retrying_lock_timeouts(|| self.try_retire_legacy_schema()).await?)
    }
    async fn try_retire_legacy_schema(&self) -> sqlx::Result<Retirement> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(714284903)")
            .execute(&mut *tx)
            .await?;
        sqlx::query(&format!("SET LOCAL lock_timeout = '{DDL_LOCK_TIMEOUT}'"))
            .execute(&mut *tx)
            .await?;
        let present: Vec<String> = sqlx::query_scalar(
            "SELECT ARRAY(SELECT a.attname::text FROM pg_attribute a WHERE a.attrelid = to_regclass('users') AND a.attnum > 0 AND NOT a.attisdropped AND a.attname = ANY($1))",
        )
        .bind(RETIRED.map(|retired| retired.column).as_slice())
        .fetch_one(&mut *tx)
        .await?;
        let old_table: bool =
            sqlx::query_scalar("SELECT to_regclass('audio_briefings') IS NOT NULL")
                .fetch_one(&mut *tx)
                .await?;
        if present.is_empty() && !old_table {
            return Ok(Retirement::NothingLeft);
        }
        if !present.is_empty() {
            // No sign-up, key change or sweep can slip in between the counts
            // and the drop.
            sqlx::query("LOCK TABLE users IN ACCESS EXCLUSIVE MODE")
                .execute(&mut *tx)
                .await?;
            for retired in RETIRED
                .iter()
                .filter(|r| present.iter().any(|p| p == r.column))
            {
                let held: i64 = sqlx::query_scalar(&format!(
                    "SELECT count(*) FROM users WHERE {}",
                    retired.held
                ))
                .fetch_one(&mut *tx)
                .await?;
                if held > 0 {
                    return Ok(Retirement::StillHolds(retired.report));
                }
            }
            let without_bytes: i64 =
                sqlx::query_scalar("SELECT count(*) FROM users WHERE password_hash_bytes IS NULL")
                    .fetch_one(&mut *tx)
                    .await?;
            if without_bytes > 0 && present.iter().any(|p| p == "password_hash") {
                return Ok(Retirement::StillHolds("passwordsWithoutBytes"));
            }
            for column in &present {
                // Names come from the fixed list above, never from input.
                sqlx::query(&format!("ALTER TABLE users DROP COLUMN IF EXISTS {column}"))
                    .execute(&mut *tx)
                    .await?;
            }
        }
        if old_table {
            sqlx::query("DROP TABLE IF EXISTS audio_briefings")
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(Retirement::Dropped)
    }
    async fn retired_count(&self, retired: &Retired, present: &[String]) -> Result<Option<i64>> {
        if !present.iter().any(|name| name == retired.column) {
            return Ok(None);
        }
        let counted = sqlx::query_scalar::<_, i64>(&format!(
            "SELECT count(*) FROM users WHERE {}",
            retired.held
        ))
        .fetch_one(&self.pool)
        .await;
        match counted {
            Ok(held) => Ok(Some(held)),
            Err(error)
                if error
                    .as_database_error()
                    .and_then(|database| database.code())
                    .as_deref()
                    == Some(UNDEFINED_COLUMN) =>
            {
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }
    /// The only accounts the worker ever sees, in any list: trading switched
    /// on, a usable credential, and a membership that is current right now.
    pub async fn active(&self) -> Result<Vec<User>> {
        Ok(self.trading_accounts().await?.0)
    }
    /// Accounts with trading switched on and a usable credential, split into
    /// current members and lapsed ones. A lapsed account is left exactly as it
    /// is (switches, coins, keys and stored state), so the same check lists it
    /// again on the first poll after its membership is active.
    pub async fn trading_accounts(&self) -> Result<(Vec<User>, Vec<User>)> {
        let q = format!(
            "SELECT {SAFE_USER} FROM users u WHERE trading_bot_enabled=true AND (hl_key_cipher IS NOT NULL OR (privy_agent_wallet_id IS NOT NULL AND privy_agent_registered=true)) ORDER BY id"
        );
        let now = chrono::Utc::now();
        Ok(sqlx::query_scalar::<_, Value>(&q)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|data| User { data })
            .partition(|u| managed_by_worker(u, now)))
    }
    /// The stored trading key still sealed, for a reader that holds the vault
    /// key itself: this side never opens it.
    pub async fn sealed_trading_key(&self, id: &str) -> Result<Option<Vec<u8>>> {
        let stored: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT hl_key_cipher FROM users WHERE id=$1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?
                .ok_or(Error::Unauthorized)?;
        Ok(stored.filter(|blob| !blob.is_empty()))
    }
    pub async fn trading_key(&self, id: &str, vault: &Vault) -> Result<Option<SecretString>> {
        match self.sealed_trading_key(id).await? {
            Some(blob) => vault
                .decrypt(&blob)
                .map(Some)
                .map_err(|_| Error::Unavailable),
            None => Ok(None),
        }
    }
    /// Fails a start, before any request is served, if the table lacks a
    /// column that loading a user names.
    pub(super) async fn verify_user_projection(&self) -> Result<()> {
        sqlx::query(&format!("SELECT {SAFE_USER} FROM users u LIMIT 0"))
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub async fn verify_schema(&self) -> Result<()> {
        // Read-only readiness check; no bootstrap migrations or backfills.
        sqlx::query("SELECT id, hl_key_cipher, wallet_address, privy_agent_wallet_id, privy_agent_address, bot_enabled_coins, birth_date FROM users LIMIT 0").execute(&self.pool).await?;
        Ok(())
    }
    /// Account ids in order, the next `limit` after `after` (`""` for the
    /// first page). Ids only, for work that visits every account once.
    pub(super) async fn user_ids_after(&self, after: &str, limit: i64) -> Result<Vec<String>> {
        Ok(
            sqlx::query_scalar("SELECT id FROM users WHERE id > $1 ORDER BY id LIMIT $2")
                .bind(after)
                .bind(limit)
                .fetch_all(&self.pool)
                .await?,
        )
    }
    /// Adds the trades not kept yet to `bot_trades`, the history the track
    /// record reads, and returns how many were new. A receipt that is already
    /// there, by its id, is left exactly as it is, so the same receipt can be
    /// offered any number of times.
    ///
    /// Only receipts the table does not hold yet reach the insert. PostgreSQL
    /// draws the next `id` (a 32-bit `SERIAL`) for every row an insert tries,
    /// also for one `ON CONFLICT DO NOTHING` then skips: offering the same
    /// receipts again and again would use the range up, after which no
    /// receipt could be kept at all. The conflict clause stays for a receipt
    /// that another caller inserts at the same moment.
    pub(super) async fn keep_trades(&self, rows: &[TradeRow]) -> sqlx::Result<u64> {
        // The same receipt twice in one offer goes in once.
        let mut offered = std::collections::HashSet::new();
        let rows: Vec<&TradeRow> = rows
            .iter()
            .filter(|row| offered.insert(row.receipt))
            .collect();
        if rows.is_empty() {
            return Ok(0);
        }
        let column =
            |field: fn(&TradeRow) -> String| rows.iter().map(|r| field(r)).collect::<Vec<_>>();
        // The values go in exactly as the retired writer's statement put
        // them: numbers as their shortest decimal form, rounded by the
        // columns; an empty error as no error; the time in UTC.
        Ok(sqlx::query(
            "INSERT INTO bot_trades (user_id, coin, action, side, size, price, leverage, status, error, created_at, receipt_id) \
             SELECT t.user_id, t.coin, t.action, t.side, t.size::numeric, t.price::numeric, t.leverage, t.status, NULLIF(t.error, ''), t.at AT TIME ZONE 'UTC', t.receipt \
             FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::int4[], $8::text[], $9::text[], $10::timestamptz[], $11::bytea[]) \
             AS t(user_id, coin, action, side, size, price, leverage, status, error, at, receipt) \
             WHERE NOT EXISTS (SELECT 1 FROM bot_trades kept WHERE kept.receipt_id = t.receipt) \
             ON CONFLICT (receipt_id) DO NOTHING",
        )
        .bind(column(|r| r.user_id.clone()))
        .bind(column(|r| r.coin.clone()))
        .bind(column(|r| r.action.clone()))
        .bind(column(|r| r.side.to_owned()))
        .bind(column(|r| r.size.clone()))
        .bind(column(|r| r.price.clone()))
        .bind(rows.iter().map(|r| r.leverage).collect::<Vec<i32>>())
        .bind(column(|r| r.status.clone()))
        .bind(rows.iter().map(|r| r.error.clone()).collect::<Vec<Option<String>>>())
        .bind(rows.iter().map(|r| r.at).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.receipt.to_vec()).collect::<Vec<Vec<u8>>>())
        .execute(&self.pool)
        .await?
        .rows_affected())
    }
}
/// One trade receipt as `bot_trades` holds it: the columns and value formats
/// of the retired writers (`RecordTrade` in the social service and the Node
/// bot before it), which the track record still reads, plus the receipt's own
/// id. Built only by `TradeRow::from_receipt`, so every value fits its column.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TradeRow {
    user_id: String,
    coin: String,
    action: String,
    side: &'static str,
    /// The reported number in its shortest exact decimal form, as the old
    /// writer's driver sent a float; the column rounds it to its scale.
    size: String,
    price: String,
    leverage: i32,
    status: String,
    error: Option<String>,
    at: chrono::DateTime<chrono::Utc>,
    /// The receipt id as the 16 bytes it spells: an order's `0x`-prefixed
    /// client id, or the UUID the activity route gave a receipt without one.
    receipt: [u8; 16],
}
/// Widths of the `bot_trades` columns, in characters.
const USER_ID_CHARS: usize = 64;
const COIN_CHARS: usize = 20;
const ACTION_CHARS: usize = 20;
const STATUS_CHARS: usize = 20;
/// Magnitudes `NUMERIC(20,10)` and `NUMERIC(20,2)` can hold after rounding.
const MAX_SIZE: f64 = 9_999_999_999.0;
const MAX_PRICE: f64 = 9.0e17;
impl TradeRow {
    /// The row for one entry of a member's activity list
    /// (`native-trades:{user}`), or `None` for an entry the table cannot hold
    /// faithfully: no usable id, time, side, status or number.
    ///
    /// A coin or action longer than its column is cut to the column's width;
    /// the retired writers had the same columns and refused such a value.
    /// The leverage column holds whole numbers: a fractional leverage is
    /// rounded (the worker only reports whole ones).
    pub(super) fn from_receipt(user_id: &str, entry: &serde_json::Value) -> Option<Self> {
        // PostgreSQL text cannot hold a NUL character.
        let text = |key: &str| entry[key].as_str().filter(|text| !text.contains('\0'));
        let clipped = |key: &str, width: usize| -> Option<String> {
            Some(text(key)?.chars().take(width).collect())
        };
        let number = |key: &str, max: f64| {
            entry[key]
                .as_f64()
                .filter(|n| n.is_finite() && n.abs() <= max)
                .map(|n| n.to_string())
        };
        if user_id.is_empty() || user_id.chars().count() > USER_ID_CHARS || user_id.contains('\0') {
            return None;
        }
        let side = match text("side")? {
            "LONG" => "LONG",
            "SHORT" => "SHORT",
            _ => return None,
        };
        let status =
            text("status").filter(|s| !s.is_empty() && s.chars().count() <= STATUS_CHARS)?;
        let leverage = entry["leverage"]
            .as_f64()
            .filter(|l| (1.0..=100.).contains(l))?
            .round();
        let error = match &entry["error"] {
            serde_json::Value::Null => None,
            serde_json::Value::String(_) => Some(text("error")?.to_owned()),
            _ => return None,
        };
        Some(Self {
            user_id: user_id.to_owned(),
            coin: clipped("coin", COIN_CHARS).filter(|c| !c.is_empty())?,
            action: clipped("action", ACTION_CHARS)?,
            side,
            size: number("size", MAX_SIZE)?,
            price: number("price", MAX_PRICE)?,
            leverage: leverage as i32,
            status: status.to_owned(),
            error,
            at: timestamp(text("timestamp")?)?,
            receipt: receipt_key(text("id")?)?,
        })
    }
}
/// SQLSTATEs with which `bot_trades` refuses the values of a row themselves:
/// text too long, a number out of range, a time or text it cannot read, a
/// character it cannot hold, a missing value, a check or reference that
/// fails. Asking again with the same values cannot help.
const REFUSED_VALUES: [&str; 11] = [
    "22001", "22003", "22004", "22007", "22008", "22021", "22P02", "22P05", "23502", "23503",
    "23514",
];
/// Whether `bot_trades` refused the values of the row themselves
/// (`REFUSED_VALUES`). Anything else, a sequence that has run out (2200H)
/// among them, is about the table or the database, not the receipt: the
/// receipt is asked for again later.
pub(super) fn refused_values(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|database| database.code())
        .is_some_and(|code| REFUSED_VALUES.contains(&code.as_ref()))
}
/// The 16 bytes a receipt id spells, or `None` for any other id.
fn receipt_key(id: &str) -> Option<[u8; 16]> {
    if let Some(hex_id) = id.strip_prefix("0x").filter(|h| h.len() == 32) {
        return hex::decode(hex_id).ok()?.try_into().ok();
    }
    uuid::Uuid::try_parse(id).ok().map(|id| id.into_bytes())
}

pub fn timestamp(raw: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|d| d.with_timezone(&chrono::Utc))
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S%.f")
                .ok()
                .map(|d| d.and_utc())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tests::{OLD_BRIEFINGS_TABLE, call, database, drop_database, platform_on};
    use axum::http::StatusCode;
    use secrecy::ExposeSecret;

    const NOBODY: (&str, &str) = ("x-none", "x");

    /// The fields the code reads from a loaded user. Keep in step with SAFE_USER.
    const LOADED: [&str; 26] = [
        "id",
        "email",
        "created_at",
        "subscription_status",
        "subscription_provider",
        "subscription_expires_at",
        "markets_until",
        "stripe_customer_id",
        "alchemy_id",
        "wallet_address",
        "trading_bot_enabled",
        "bot_enabled_coins",
        "ignore_personal_luck",
        "privy_agent_wallet_id",
        "privy_agent_address",
        "privy_agent_registered",
        "birth_date",
        "birth_time",
        "birth_location",
        "birth_latitude",
        "birth_longitude",
        "birth_timezone_offset",
        "current_location",
        "current_latitude",
        "current_longitude",
        "has_bytea_key",
    ];

    /// Every connection of the API's pool bounds how long a statement may run
    /// and how long a transaction may sit idle, and none is pinged before
    /// each statement.
    #[tokio::test]
    async fn every_pooled_connection_bounds_statements_and_idle_transactions() {
        let Ok(url) = std::env::var("PLATFORM_TEST_DATABASE_URL") else {
            return;
        };
        let db = Database::connect(&url).await.unwrap();
        // Several connections at once, so not only the first one is looked at.
        let mut held = Vec::new();
        for _ in 0..3 {
            let mut connection = db.pool.acquire().await.unwrap();
            let limits: (String, String) = sqlx::query_as(
                "SELECT current_setting('statement_timeout'), current_setting('idle_in_transaction_session_timeout')",
            )
            .fetch_one(&mut *connection)
            .await
            .unwrap();
            assert_eq!(limits, ("15s".to_owned(), "1min".to_owned()));
            held.push(connection);
        }
        drop(held);
        let options = db.pool.options();
        assert!(!options.get_test_before_acquire());
        assert_eq!(options.get_max_connections(), 10);
        assert_eq!(
            options.get_acquire_timeout(),
            std::time::Duration::from_secs(10)
        );
        db.pool.close().await;
    }

    /// What a listed receipt becomes in `bot_trades`, and which ones the
    /// table cannot hold faithfully.
    #[test]
    fn a_listed_receipt_becomes_a_row_the_old_columns_can_hold() {
        let receipt = json!({"id":"0x0123456789ABCDEF0123456789abcdef","userId":"trader","coin":"BTC","action":"OPEN/INCREASE","side":"LONG","size":0.30000000000000004,"price":97123.456,"leverage":3.0,"status":"executed","error":null,"timestamp":"2026-11-24T10:00:00.120Z"});
        let row = TradeRow::from_receipt("trader", &receipt).unwrap();
        assert_eq!(
            row,
            TradeRow {
                user_id: "trader".into(),
                coin: "BTC".into(),
                action: "OPEN/INCREASE".into(),
                side: "LONG",
                // The shortest exact form, as the old driver sent a float.
                size: "0.30000000000000004".into(),
                price: "97123.456".into(),
                leverage: 3,
                status: "executed".into(),
                error: None,
                at: "2026-11-24T10:00:00.120Z".parse().unwrap(),
                receipt: hex::decode("0123456789abcdef0123456789abcdef")
                    .unwrap()
                    .try_into()
                    .unwrap(),
            }
        );
        // Numbers never in exponent form, and a fractional leverage rounded.
        let mut tiny = receipt.clone();
        tiny["size"] = json!(1e-7);
        tiny["price"] = json!(1e16);
        tiny["leverage"] = json!(2.5);
        let row = TradeRow::from_receipt("trader", &tiny).unwrap();
        assert_eq!(
            (row.size.as_str(), row.price.as_str(), row.leverage),
            ("0.0000001", "10000000000000000", 3)
        );
        // A receipt id the activity route made up is a UUID.
        let mut made_up = receipt.clone();
        let id = uuid::Uuid::new_v4();
        made_up["id"] = id.to_string().into();
        assert_eq!(
            TradeRow::from_receipt("trader", &made_up).unwrap().receipt,
            id.into_bytes()
        );
        // Text longer than its column is cut to the column's width.
        let mut long = receipt.clone();
        long["coin"] = "C".repeat(40).into();
        long["action"] = "LONG 🚀 with a very long name".into();
        let row = TradeRow::from_receipt("trader", &long).unwrap();
        assert_eq!(row.coin, "C".repeat(20));
        assert_eq!(row.action, "LONG 🚀 with a very l");
        assert_eq!(row.action.chars().count(), 20);
        // Nothing the table cannot hold as it is.
        for (key, value) in [
            ("id", json!("t1")),
            ("id", json!("0x0123")),
            ("id", Value::Null),
            ("side", json!("long")),
            ("status", json!("")),
            ("status", json!("s".repeat(21))),
            ("size", json!(1e10)),
            ("size", json!("1")),
            ("price", json!(1e18)),
            ("leverage", json!(0.5)),
            ("leverage", json!(101)),
            ("error", json!(7)),
            ("coin", json!("")),
            ("timestamp", json!("yesterday")),
            ("timestamp", Value::Null),
            ("action", json!("OPEN\u{0}")),
            ("error", json!("failed\u{0}")),
        ] {
            let mut broken = receipt.clone();
            broken[key] = value.clone();
            assert!(
                TradeRow::from_receipt("trader", &broken).is_none(),
                "{key} {value}"
            );
        }
        assert!(TradeRow::from_receipt(&"u".repeat(65), &receipt).is_none());
        assert!(TradeRow::from_receipt("", &receipt).is_none());
    }

    /// Dropping the retired columns locks `users` against everything. It
    /// asks for that lock a short time at a time, so a lookup that arrives
    /// while it waits behind a long reader is held up briefly, not for as
    /// long as the reader reads.
    #[tokio::test]
    async fn retiring_the_old_columns_holds_up_queries_on_users_for_two_seconds_at_most() {
        use crate::platform::tests::{DATABASE_WIDE, lookup_queued_behind};
        let _wide = DATABASE_WIDE.lock().await;
        let Some(db) = database().await else {
            return;
        };
        db.init_audio_briefings().await.unwrap();
        let retiring = db.clone();
        let (waited, retired) = lookup_queued_behind(&db, retiring.retire_legacy_schema()).await;
        assert!(
            waited < std::time::Duration::from_millis(2500),
            "{waited:?}"
        );
        assert_eq!(retired.unwrap(), Retirement::Dropped);
        drop_database(db).await;
    }

    #[tokio::test]
    async fn a_loaded_user_carries_only_named_columns_and_never_a_secret() {
        let Some(db) = database().await else {
            return;
        };
        db.init_audio_briefings().await.unwrap();
        // Columns this code has never heard of: the social service's and one
        // a future release might add.
        sqlx::raw_sql("ALTER TABLE users ADD COLUMN avatar BYTEA; ALTER TABLE users ADD COLUMN future_secret TEXT;")
            .execute(&db.pool)
            .await
            .unwrap();
        // Every secret column is filled, the retired ones included.
        sqlx::query("INSERT INTO users(id,email,password_hash,password_hash_bytes,subscription_status,subscription_provider,subscription_expires_at,markets_until,stripe_customer_id,stripe_subscription_id,nowpayments_order_id,alchemy_id,wallet_address,hyperliquid_api_key_encrypted,hl_key_cipher,trading_bot_enabled,bot_enabled_coins,birth_date,birth_time,birth_location,birth_latitude,birth_longitude,birth_timezone_offset,current_location,current_latitude,current_longitude,referred_by_code,solana_private_key_encrypted,solana_key_cipher,ignore_personal_luck,privy_agent_wallet_id,privy_agent_address,privy_agent_registered,avatar,future_secret)
            VALUES('member','member@example.test','SECRET-hash','SECRET-hash-bytes','active','stripe',now()+interval '3 days',now()+interval '2 days','cus_1','sub_1','order_1','did:privy:abc','0xAbCd000000000000000000000000000000000001','SECRET-legacy','SECRET-cipher',true,ARRAY['BTC','SOL'],'1990-01-02','12:34','Kathmandu',27.7172,85.324,-345,'Warsaw',52.2297,21.0122,'CODE','SECRET-solana','SECRET-solana-cipher',true,'wallet-1','0xabcd000000000000000000000000000000000001',true,'SECRET-avatar','SECRET-future')")
            .execute(&db.pool)
            .await
            .unwrap();
        let everything: Value =
            sqlx::query_scalar("SELECT to_jsonb(u) FROM users u WHERE id='member'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        let (current, lapsed) = db.trading_accounts().await.unwrap();
        assert!(lapsed.is_empty());
        let loaded = [
            db.user("member").await.unwrap().unwrap(),
            db.email("member@example.test").await.unwrap().unwrap(),
            db.external("did:privy:abc").await.unwrap().unwrap(),
            db.wallet("0xABCD000000000000000000000000000000000001")
                .await
                .unwrap()
                .unwrap(),
            current.into_iter().next().unwrap(),
        ];
        for user in &loaded {
            let fields = user.data.as_object().unwrap();
            let mut names: Vec<&str> = fields.keys().map(String::as_str).collect();
            names.sort_unstable();
            let mut expected = LOADED.to_vec();
            expected.sort_unstable();
            assert_eq!(names, expected);
            assert!(!user.data.to_string().contains("SECRET"));
            // Each named column has exactly the value and JSON form it had
            // when the whole row was loaded.
            for name in &LOADED[..25] {
                assert_eq!(fields[*name], everything[*name], "{name}");
                assert!(!fields[*name].is_null(), "{name}");
            }
            assert_eq!(fields["has_bytea_key"], true);
            // The accessors every handler uses see what they saw before.
            assert_eq!(user.id(), "member");
            assert!(user.privy_ready() && user.has_key());
            assert_eq!(user.enabled(), ["BTC", "SOL"]);
            assert!(user.yes("trading_bot_enabled") && user.yes("ignore_personal_luck"));
            assert!(user.has_subscription_at(chrono::Utc::now()));
            let told = &user.public()["subscription"];
            assert_eq!(told["provider"], "stripe");
            assert_eq!(told["plan"], "markets");
            assert_eq!(
                told["marketsUntil"],
                json!(timestamp(user.text("markets_until")))
            );
            assert!(crate::platform::signals::parse_birth(user).is_some());
        }
        // A user without keys or optional data loads with nulls and a false flag.
        sqlx::query("INSERT INTO users(id,email) VALUES('bare','bare@example.test')")
            .execute(&db.pool)
            .await
            .unwrap();
        let bare = db.user("bare").await.unwrap().unwrap();
        assert_eq!(bare.data.as_object().unwrap().len(), LOADED.len());
        assert!(!bare.has_key() && !bare.privy_ready());
        assert_eq!(bare.enabled(), ["BTC"]);
        assert_eq!(bare.text("subscription_status"), "none");
        assert!(db.user("missing").await.unwrap().is_none());
        // A table without a named column stops the start instead of every request.
        db.verify_user_projection().await.unwrap();
        sqlx::query("ALTER TABLE users DROP COLUMN ignore_personal_luck")
            .execute(&db.pool)
            .await
            .unwrap();
        assert!(db.verify_user_projection().await.is_err());
        assert!(db.init_audio_briefings().await.is_err());
        drop_database(db).await;
    }

    /// A private key and the address it signs as. Saving a key for its own
    /// address needs no word from the exchange, so these tests stay offline.
    fn key_and_wallet() -> (String, String) {
        use crate::signing::{LocalSigner, Signer};
        let key = "1".repeat(64);
        let signer = LocalSigner::new(&key.clone().into()).unwrap();
        let wallet = format!("{:#x}", signer.address());
        (key, wallet)
    }
    /// Signs up through the real route; returns the account id and its session.
    async fn sign_up(app: &axum::Router, email: &str, password: &str) -> (String, String) {
        let (status, created) = call(
            app,
            "POST",
            "/api/auth/register",
            NOBODY,
            json!({"email":email,"password":password}),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{created}");
        (
            created["user"]["id"].as_str().unwrap().to_owned(),
            format!("Bearer {}", created["token"].as_str().unwrap()),
        )
    }
    async fn sign_in(app: &axum::Router, email: &str, password: &str) -> StatusCode {
        call(
            app,
            "POST",
            "/api/auth/login",
            NOBODY,
            json!({"email":email,"password":password}),
        )
        .await
        .0
    }
    async fn post(app: &axum::Router, path: &str, session: &str, body: Value) -> StatusCode {
        let (status, reply) = call(app, "POST", path, ("authorization", session), body).await;
        assert!(!reply.to_string().contains(&"1".repeat(64)), "{path}");
        status
    }
    /// Saving a trading key and switching the bot on are for paying members.
    async fn subscribe(db: &Database, id: &str) {
        sqlx::query("UPDATE users SET subscription_status='active',subscription_expires_at=now()+interval '1 day' WHERE id=$1")
            .bind(id)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    /// The three retired columns of one account, as stored.
    async fn retired(db: &Database, id: &str) -> (Option<String>, Option<String>, Option<String>) {
        sqlx::query_as("SELECT password_hash::text,hyperliquid_api_key_encrypted,solana_private_key_encrypted FROM users WHERE id=$1")
            .bind(id)
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    /// The database as the release that drops the retired columns and the old
    /// briefing table leaves it: the API has to start on it and serve
    /// sign-up, sign-in and trading keys without noticing.
    /// The drop itself: nothing goes while anything in a retired column is
    /// kept nowhere else, and once it has gone a second call finds nothing.
    #[tokio::test]
    async fn the_retired_columns_are_dropped_only_when_they_hold_nothing_that_is_not_kept() {
        let Some(db) = database().await else {
            return;
        };
        db.init_audio_briefings().await.unwrap();
        sqlx::raw_sql(OLD_BRIEFINGS_TABLE)
            .execute(&db.pool)
            .await
            .unwrap();
        let columns = || async {
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM pg_attribute a WHERE a.attrelid = to_regclass('users') AND NOT a.attisdropped AND a.attname IN ('hyperliquid_api_key_encrypted','solana_private_key_encrypted','password_hash')",
            )
            .fetch_one(&db.pool)
            .await
            .unwrap()
        };
        // An account from before the columns were retired: its hash in both
        // places, its keys in the BYTEA columns only.
        sqlx::query("INSERT INTO users(id,email,password_hash,password_hash_bytes) VALUES('old','old@example.test','hash',convert_to('hash','UTF8'))")
            .execute(&db.pool)
            .await
            .unwrap();
        for (held, set, clear) in [
            (
                "tradingKeyText",
                "UPDATE users SET hyperliquid_api_key_encrypted='aa:bb:cc' WHERE id='old'",
                "UPDATE users SET hyperliquid_api_key_encrypted=NULL WHERE id='old'",
            ),
            (
                "solanaKeyText",
                "UPDATE users SET solana_private_key_encrypted='aa:bb:cc' WHERE id='old'",
                "UPDATE users SET solana_private_key_encrypted=NULL WHERE id='old'",
            ),
            (
                "passwordHashText",
                "UPDATE users SET password_hash_bytes=NULL WHERE id='old'",
                "UPDATE users SET password_hash_bytes=convert_to('hash','UTF8') WHERE id='old'",
            ),
        ] {
            sqlx::query(set).execute(&db.pool).await.unwrap();
            assert_eq!(
                db.retire_legacy_schema().await.unwrap(),
                Retirement::StillHolds(held)
            );
            assert_eq!(columns().await, 3, "{held}: nothing may be dropped");
            sqlx::query(clear).execute(&db.pool).await.unwrap();
        }
        // An account with no password bytes at all is not left without a hash.
        sqlx::query("INSERT INTO users(id,email) VALUES('bare','bare@example.test')")
            .execute(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            db.retire_legacy_schema().await.unwrap(),
            Retirement::StillHolds("passwordsWithoutBytes")
        );
        assert_eq!(columns().await, 3);
        sqlx::query("DELETE FROM users WHERE id='bare'")
            .execute(&db.pool)
            .await
            .unwrap();

        assert_eq!(
            db.retire_legacy_schema().await.unwrap(),
            Retirement::Dropped
        );
        assert_eq!(columns().await, 0);
        let old_table: bool =
            sqlx::query_scalar("SELECT to_regclass('audio_briefings') IS NOT NULL")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert!(!old_table);
        // The account still signs in from its bytes, and the next start and a
        // second call both find nothing left to do.
        assert_eq!(db.password("old").await.unwrap().expose_secret(), "hash");
        db.verify_schema().await.unwrap();
        db.init_audio_briefings().await.unwrap();
        assert_eq!(
            db.retire_legacy_schema().await.unwrap(),
            Retirement::NothingLeft
        );
        let inventory = db.legacy_inventory().await.unwrap();
        assert!(inventory["tradingKeyText"].is_null(), "{inventory}");
        assert_eq!(inventory["oldBriefingsTable"], false);
        drop_database(db).await;
    }
    #[tokio::test]
    async fn the_api_starts_and_serves_after_the_retired_columns_and_table_are_dropped() {
        let Some(db) = database().await else {
            return;
        };
        sqlx::raw_sql(OLD_BRIEFINGS_TABLE)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::raw_sql("ALTER TABLE users DROP COLUMN hyperliquid_api_key_encrypted, DROP COLUMN solana_private_key_encrypted, DROP COLUMN password_hash; DROP TABLE audio_briefings;")
            .execute(&db.pool)
            .await
            .unwrap();
        // What every start runs, in the order it runs it. With the password
        // column gone there is nothing to make nullable.
        assert!(
            Database::pending_schema(&db.pool)
                .await
                .unwrap()
                .iter()
                .all(|statement| !statement.contains("DROP NOT NULL"))
        );
        for _ in 0..2 {
            db.verify_schema().await.unwrap();
            db.init_audio_briefings().await.unwrap();
        }
        assert!(Database::pending_schema(&db.pool).await.unwrap().is_empty());

        let (s, _) = platform_on(db.clone());
        let vault = s.vault.clone();
        let app = crate::platform::router(s);
        let (id, session) = sign_up(&app, "new@example.test", "new-password").await;
        assert_eq!(
            sign_in(&app, "new@example.test", "new-password").await,
            StatusCode::OK
        );
        assert_eq!(
            sign_in(&app, "new@example.test", "wrong-password").await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            sign_in(&app, "nobody@example.test", "new-password").await,
            StatusCode::UNAUTHORIZED
        );
        let (status, verified) = call(
            &app,
            "GET",
            "/api/auth/verify",
            ("authorization", &session),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(verified["user"]["id"], id.as_str());

        // A trading key is saved, read back both ways and shown as present.
        subscribe(&db, &id).await;
        let (key, wallet) = key_and_wallet();
        assert!(db.trading_key(&id, &vault).await.unwrap().is_none());
        assert!(db.sealed_trading_key(&id).await.unwrap().is_none());
        assert_eq!(
            post(
                &app,
                "/api/trading-config/set-key",
                &session,
                json!({"apiKey":key,"walletAddress":wallet}),
            )
            .await,
            StatusCode::OK
        );
        let opened = db.trading_key(&id, &vault).await.unwrap().unwrap();
        assert_eq!(opened.expose_secret(), key);
        let sealed = db.sealed_trading_key(&id).await.unwrap().unwrap();
        assert_eq!(vault.decrypt(&sealed).unwrap().expose_secret(), key);
        assert!(db.user(&id).await.unwrap().unwrap().has_key());
        let (status, shown) = call(
            &app,
            "GET",
            "/api/trading-config/status",
            ("authorization", &session),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{shown}");
        assert_eq!(shown["hasApiKey"], true);
        assert_eq!(shown["apiWalletAddress"], wallet.as_str());
        assert!(matches!(
            db.trading_key("no-such-account", &vault).await,
            Err(Error::Unauthorized)
        ));

        // The worker's list: a member with a key, a member with a Privy
        // agent, and neither a lapsed one nor one without any credential.
        assert_eq!(
            post(&app, "/api/trading-config/enable", &session, json!({})).await,
            StatusCode::OK
        );
        sqlx::raw_sql("INSERT INTO users(id,email,subscription_status,trading_bot_enabled,privy_agent_wallet_id,privy_agent_registered) VALUES('agent','agent@example.test','active',true,'wallet-1',true),('lapsed','lapsed@example.test','expired',true,'wallet-2',true),('keyless','keyless@example.test','active',true,NULL,false)")
            .execute(&db.pool)
            .await
            .unwrap();
        let ids = |users: Vec<User>| {
            let mut ids: Vec<String> = users.iter().map(|u| u.id().to_owned()).collect();
            ids.sort_unstable();
            ids
        };
        let (current, lapsed) = db.trading_accounts().await.unwrap();
        let mut expected = vec!["agent".to_owned(), id.clone()];
        expected.sort_unstable();
        assert_eq!(ids(current), expected);
        assert_eq!(ids(lapsed), ["lapsed"]);
        assert_eq!(ids(db.active().await.unwrap()), expected);

        // Clearing the key leaves the member without one and out of the list.
        assert_eq!(
            post(&app, "/api/trading-config/clear-key", &session, json!({})).await,
            StatusCode::OK
        );
        assert!(db.trading_key(&id, &vault).await.unwrap().is_none());
        let cleared = db.user(&id).await.unwrap().unwrap();
        assert!(!cleared.has_key() && !cleared.yes("trading_bot_enabled"));
        assert_eq!(ids(db.active().await.unwrap()), ["agent"]);

        // The inventory reports what is gone as gone, instead of failing.
        assert_eq!(
            db.legacy_inventory().await.unwrap(),
            json!({"tradingKeyText":null,"solanaKeyText":null,"passwordHashText":null,"passwordsWithoutBytes":3,"oldBriefingsTable":false})
        );
        // A column dropped just after the catalog was read counts as gone too.
        let listed: Vec<String> = RETIRED.iter().map(|r| r.column.to_owned()).collect();
        for retired in &RETIRED {
            assert_eq!(db.retired_count(retired, &listed).await.unwrap(), None);
        }
        drop_database(db).await;
    }

    /// Until they are dropped the retired columns and the old briefing table
    /// are still there. Whatever they hold is neither used nor changed, and
    /// nothing new is written to them.
    #[tokio::test]
    async fn nothing_is_read_from_or_written_to_the_retired_columns_while_they_exist() {
        let Some(db) = database().await else {
            return;
        };
        // The old briefing table, holding a narration made today.
        sqlx::raw_sql(OLD_BRIEFINGS_TABLE)
            .execute(&db.pool)
            .await
            .unwrap();
        // The vault key the fixture's ciphertexts were made with: the retired
        // text value below is one the previous release would have opened.
        let cases: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/vault.json")).unwrap();
        let old_text = cases["fixtures"][0]["legacy"].as_str().unwrap();
        let vault = Vault::new(cases["key"].as_str().unwrap().into()).unwrap();
        // An account as only a release before the BYTEA columns could have
        // left it: its password hash and its trading key in the text columns.
        sqlx::query("INSERT INTO users(id,email,password_hash,hyperliquid_api_key_encrypted,solana_private_key_encrypted,subscription_status,trading_bot_enabled) VALUES('stale','stale@example.test',$1,$2,$2,'active',true)")
            .bind(bcrypt::hash("stale-password", 4).unwrap())
            .bind(old_text)
            .execute(&db.pool)
            .await
            .unwrap();
        // An account as the previous release wrote it: the hash in both.
        let both = bcrypt::hash("both-password", 4).unwrap();
        sqlx::query("INSERT INTO users(id,email,password_hash,password_hash_bytes) VALUES('both','both@example.test',$1,$2)")
            .bind(&both)
            .bind(both.as_bytes())
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO audio_briefings(user_id,briefing_date,cache_key,transcript,status,attempts,lease_id,lease_expires_at,audio) VALUES('both',(now() AT TIME ZONE 'UTC')::date,$1,'text','ready',1,gen_random_uuid(),now(),'\\x0102')")
            .bind(hex::encode([7u8; 32]))
            .execute(&db.pool)
            .await
            .unwrap();
        let old_table = || async {
            sqlx::query_scalar::<_, Value>(
                "SELECT coalesce(jsonb_agg(to_jsonb(a)),'[]') FROM audio_briefings a",
            )
            .fetch_one(&db.pool)
            .await
            .unwrap()
        };
        let narrations = old_table().await;

        db.verify_schema().await.unwrap();
        db.init_audio_briefings().await.unwrap();
        db.init_audio_briefings().await.unwrap();
        let (mut s, _) = platform_on(db.clone());
        s.vault = std::sync::Arc::new(vault);
        let vault = s.vault.clone();
        let app = crate::platform::router(s);

        // A sign-up stores the hash as bytes and leaves the text column empty.
        let (id, session) = sign_up(&app, "new@example.test", "new-password").await;
        assert_eq!(retired(&db, &id).await, (None, None, None));
        assert_eq!(
            sign_in(&app, "new@example.test", "new-password").await,
            StatusCode::OK
        );
        assert_eq!(
            sign_in(&app, "both@example.test", "both-password").await,
            StatusCode::OK
        );
        // The text column is not where a password is looked up: changing it
        // changes nothing, and a hash that is only there signs nobody in.
        sqlx::query("UPDATE users SET password_hash=$1 WHERE id='both'")
            .bind(bcrypt::hash("other-password", 4).unwrap())
            .execute(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            sign_in(&app, "both@example.test", "both-password").await,
            StatusCode::OK
        );
        assert_eq!(
            sign_in(&app, "both@example.test", "other-password").await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            sign_in(&app, "stale@example.test", "stale-password").await,
            StatusCode::UNAUTHORIZED
        );

        // A key that is only in the text column is not a key any more.
        assert!(db.trading_key("stale", &vault).await.unwrap().is_none());
        assert!(db.sealed_trading_key("stale").await.unwrap().is_none());
        assert!(!db.user("stale").await.unwrap().unwrap().has_key());
        let (current, lapsed) = db.trading_accounts().await.unwrap();
        assert!(current.is_empty() && lapsed.is_empty());

        // Saving and clearing a key touch the BYTEA column only. The text
        // columns of the same row keep whatever was in them, here a marker.
        subscribe(&db, &id).await;
        let (key, wallet) = key_and_wallet();
        let save = json!({"apiKey":key,"walletAddress":wallet});
        assert_eq!(
            post(&app, "/api/trading-config/set-key", &session, save.clone()).await,
            StatusCode::OK
        );
        assert_eq!(retired(&db, &id).await, (None, None, None));
        sqlx::query("UPDATE users SET hyperliquid_api_key_encrypted='left-as-it-was',solana_private_key_encrypted='left-as-it-was' WHERE id=$1")
            .bind(&id)
            .execute(&db.pool)
            .await
            .unwrap();
        let marked = (
            None,
            Some("left-as-it-was".to_owned()),
            Some("left-as-it-was".to_owned()),
        );
        assert_eq!(
            post(&app, "/api/trading-config/set-key", &session, save).await,
            StatusCode::OK
        );
        assert_eq!(retired(&db, &id).await, marked);
        let opened = db.trading_key(&id, &vault).await.unwrap().unwrap();
        assert_eq!(opened.expose_secret(), key);
        assert_eq!(
            post(&app, "/api/trading-config/clear-key", &session, json!({})).await,
            StatusCode::OK
        );
        assert_eq!(retired(&db, &id).await, marked);
        assert!(db.trading_key(&id, &vault).await.unwrap().is_none());
        assert!(!db.user(&id).await.unwrap().unwrap().has_key());
        let (password, trading, solana) = retired(&db, "stale").await;
        assert!(password.is_some());
        assert_eq!(trading.as_deref(), Some(old_text));
        assert_eq!(solana.as_deref(), Some(old_text));

        // The old briefing table is not read: nothing was carried out of it,
        // and not a row of it changed.
        let carried: i64 = sqlx::query_scalar("SELECT count(*) FROM audio_briefings_v2")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(carried, 0);
        assert_eq!(old_table().await, narrations);

        // The inventory counts what was never moved, and nothing else: the
        // hashes that are also stored as bytes are not counted, so it never
        // tells how many accounts there are.
        let inventory = db.legacy_inventory().await.unwrap();
        assert_eq!(
            inventory,
            json!({"tradingKeyText":2,"solanaKeyText":2,"passwordHashText":1,"passwordsWithoutBytes":1,"oldBriefingsTable":true})
        );
        assert!(!inventory.to_string().contains("stale"));
        drop_database(db).await;
    }
}

#[cfg(test)]
mod renewal_grace {
    use super::*;
    #[test]
    fn worker_keeps_an_active_membership_through_the_renewal_gap_only() {
        let now: chrono::DateTime<chrono::Utc> = "2026-11-20T12:00:00Z".parse().unwrap();
        for (status, expires, managed) in [
            ("active", Some("2026-12-01T00:00:00Z"), true),
            ("active", None, true),
            // Paid period ended minutes or a few hours ago, renewal not yet recorded.
            ("active", Some("2026-11-20T11:55:00Z"), true),
            ("active", Some("2026-11-20T06:00:01Z"), true),
            // Past the grace: lapsed.
            ("active", Some("2026-11-20T06:00:00Z"), false),
            ("active", Some("2026-11-13T12:00:00Z"), false),
            // Ended by the provider: lapsed at once, even with time left.
            ("cancelled", Some("2026-12-01T00:00:00Z"), false),
            ("expired", Some("2026-11-20T11:55:00Z"), false),
            ("none", None, false),
        ] {
            let u = User {
                data: json!({"subscription_status":status,"subscription_expires_at":expires}),
            };
            assert_eq!(managed_by_worker(&u, now), managed, "{status} {expires:?}");
            // The same account with a membership that is Pro alone: never.
            let mut pro = u.clone();
            pro.data["markets_until"] = json!("1970-01-01T00:00:00");
            assert!(!managed_by_worker(&pro, now), "{status} {expires:?}");
        }
        // Markets that ended before the membership does has the same gap.
        for (markets, managed) in [
            ("2026-11-21T00:00:00Z", true),
            ("2026-11-20T11:55:00Z", true),
            ("2026-11-20T06:00:00Z", false),
        ] {
            let u = User {
                data: json!({"subscription_status":"active","subscription_expires_at":"2026-12-01T00:00:00Z","markets_until":markets}),
            };
            assert_eq!(managed_by_worker(&u, now), managed, "{markets}");
        }
    }
}
