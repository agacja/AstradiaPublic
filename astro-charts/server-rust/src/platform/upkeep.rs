//! Background upkeep of the database: indexes, the trade history and expired
//! audio. Never on a request path, and one instance at a time: every instance
//! tries each hour, and only the one holding the upkeep lock does the work.
//!
//! The statements on the upkeep's own connection go through the `Executor`
//! methods, whose futures are boxed and `Send`: the spawned upkeep task could
//! not otherwise be proven `Send` across them.
use super::{Database, Platform, activity, briefings::AUDIO_EXPIRY_BATCH};
use sqlx::{Connection, Executor, PgConnection, Row};
use std::time::Duration;

/// PostgreSQL session advisory lock held by the instance doing the upkeep.
/// Distinct from the schema lock (714284903) that starts take, so a start
/// never waits for an index build.
pub(super) const UPKEEP_LOCK: i64 = 714_284_904;
/// The first upkeep runs this long after start. By then the older instances
/// of a rolling deploy have stopped, so the one-time copy of every member's
/// trade receipts also finds those the last of them listed.
const FIRST_UPKEEP: Duration = Duration::from_secs(600);
/// Every instance offers to do the upkeep this often.
const UPKEEP_EVERY: Duration = Duration::from_secs(3600);
/// An index build waits this long for a lock before it is left for the next
/// upkeep. It never blocks reads or writes, only other schema changes.
const INDEX_LOCK_TIMEOUT: &str = "10s";
/// An index build may run this long: it reads the whole table, and nothing
/// waits for it.
const INDEX_STATEMENT_TIMEOUT: &str = "10min";
/// Indexes for lookups that otherwise read the whole table. Each expression
/// is exactly the one the lookup filters on.
pub(super) const INDEXES: [(&str, &str); 2] = [
    // Signing in with a wallet (`auth.rs` link_by_wallet) and `Database::wallet`.
    (
        "idx_users_wallet_lower",
        "CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_users_wallet_lower ON users (lower(wallet_address))",
    ),
    // The referral of a payment, inside the payment's transaction (`affiliate.rs`).
    (
        "idx_referrals_payment",
        "CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_referrals_payment ON referrals (payment_id)",
    ),
];
/// Indexes the retired Node bootstrap created beside a UNIQUE constraint on
/// the same column. Each is dropped only once the catalog shows it is an
/// exact duplicate of another valid index (`exact_duplicate`).
pub(super) const DUPLICATES: [&str; 2] = ["idx_users_email", "idx_affiliates_code"];
/// Expired audio is deleted in batches, with a pause between batches, and at
/// most this many batches per upkeep; what is left goes next time.
const AUDIO_EXPIRY_BATCHES: usize = 200;
const AUDIO_EXPIRY_PAUSE: Duration = Duration::from_millis(200);

/// What one upkeep did. Counts only.
#[derive(Debug, Default)]
pub(super) struct Upkept {
    pub(super) indexes_built: usize,
    pub(super) duplicates_dropped: usize,
    pub(super) receipts: activity::Copied,
    pub(super) audio_expired: u64,
    /// The parts that failed; each is tried again by the next upkeep.
    pub(super) failed: Vec<&'static str>,
}

/// Starts the hourly upkeep of this process.
pub(super) fn start(runtime: &tokio::runtime::Handle, platform: Platform) {
    runtime.spawn(async move {
        tokio::time::sleep(FIRST_UPKEEP).await;
        loop {
            match upkeep(&platform).await {
                Ok(Some(done)) => tracing::info!(
                    target: "astradia::upkeep",
                    indexes_built = done.indexes_built,
                    duplicates_dropped = done.duplicates_dropped,
                    receipts_added = done.receipts.added,
                    receipts_unrecordable = done.receipts.unrecordable,
                    receipts_retry_failed = done.receipts.failed,
                    audio_expired = done.audio_expired,
                    failed = ?done.failed,
                    "Database upkeep finished"
                ),
                Ok(None) => {}
                Err(_) => tracing::warn!(
                    target: "astradia::upkeep",
                    error_code = "upkeep_unavailable",
                    "Database upkeep could not start; it is tried again in an hour"
                ),
            }
            tokio::time::sleep(UPKEEP_EVERY).await;
        }
    });
}

/// Does the upkeep if no other instance is doing it, and returns what it
/// did; `None` when another instance holds the upkeep lock.
///
/// The lock is a session lock on a connection of its own, taken out of the
/// pool and closed at the end: it cannot be left behind on a pooled
/// connection, and it is released by the server if this process dies.
pub(super) async fn upkeep(s: &Platform) -> super::Result<Option<Upkept>> {
    let mut connection = s.db.pool.acquire().await?.detach();
    let held: bool = connection
        .fetch_one(sqlx::query("SELECT pg_try_advisory_lock($1)").bind(UPKEEP_LOCK))
        .await?
        .try_get(0)?;
    if !held {
        let _ = connection.close().await;
        return Ok(None);
    }
    let mut done = Upkept::default();
    if keep_indexes(&mut connection, &mut done).await.is_err() {
        done.failed.push("indexes");
    }
    match activity::reconcile_receipts(s).await {
        Ok(copied) => done.receipts = copied,
        Err(_) => done.failed.push("receipts"),
    }
    match expire_audio(&mut connection).await {
        Ok(expired) => done.audio_expired = expired,
        Err(_) => done.failed.push("audio"),
    }
    let _ = connection
        .execute(sqlx::query("SELECT pg_advisory_unlock($1)").bind(UPKEEP_LOCK))
        .await;
    let _ = connection.close().await;
    Ok(Some(done))
}

/// Builds each missing index without blocking reads or writes, rebuilds one
/// that an interrupted build left invalid, and drops the exact duplicates.
async fn keep_indexes(connection: &mut PgConnection, done: &mut Upkept) -> sqlx::Result<()> {
    connection
        .execute(
            format!(
                "SET lock_timeout = '{INDEX_LOCK_TIMEOUT}'; SET statement_timeout = '{INDEX_STATEMENT_TIMEOUT}'"
            )
            .as_str(),
        )
        .await?;
    let result = build_and_drop(connection, done).await;
    // Back to the limits the connection was opened with.
    connection
        .execute("RESET lock_timeout; RESET statement_timeout")
        .await?;
    result
}
async fn build_and_drop(connection: &mut PgConnection, done: &mut Upkept) -> sqlx::Result<()> {
    for (name, create) in INDEXES {
        if build_index(connection, name, create).await? {
            done.indexes_built += 1;
        }
    }
    for name in DUPLICATES {
        if exact_duplicate(connection, name).await? {
            // The name is from the fixed list above, never from input.
            connection
                .execute(format!("DROP INDEX CONCURRENTLY IF EXISTS {name}").as_str())
                .await?;
            done.duplicates_dropped += 1;
        }
    }
    Ok(())
}

/// Whether `name` had to be built (or rebuilt) and now is.
///
/// A concurrent build that is interrupted (a timeout, a lost connection)
/// leaves the index behind marked invalid: it is maintained on every write
/// and used by no query, and `IF NOT EXISTS` would keep it forever. Such an
/// index is dropped and built again. Only the upkeep lock holder builds these
/// indexes, so an invalid one is never another session's build in progress.
async fn build_index(
    connection: &mut PgConnection,
    name: &str,
    create: &str,
) -> sqlx::Result<bool> {
    let valid: Option<bool> = connection
        .fetch_optional(
            sqlx::query("SELECT indisvalid FROM pg_index WHERE indexrelid = to_regclass($1)")
                .bind(name),
        )
        .await?
        .map(|row| row.try_get(0))
        .transpose()?;
    match valid {
        Some(true) => return Ok(false),
        Some(false) => {
            connection
                .execute(format!("DROP INDEX CONCURRENTLY IF EXISTS {name}").as_str())
                .await?;
        }
        None => {}
    }
    // A single statement on its own, outside any transaction, as a
    // concurrent build has to be (a bare `&str` is sent as a simple query).
    connection.execute(create).await?;
    Ok(true)
}

/// Whether the index `name` exists and duplicates another valid index of the
/// same table exactly: same access method, key and included columns,
/// operator classes, collations, orderings, expressions and predicate. An
/// index that is unique, a primary key or an exclusion index, or that backs
/// any constraint (foreign keys included), never counts as a duplicate.
pub(super) async fn exact_duplicate(
    connection: &mut PgConnection,
    name: &str,
) -> sqlx::Result<bool> {
    connection
        .fetch_one(
            sqlx::query(
                "SELECT EXISTS (
                   SELECT 1
                   FROM pg_index d
                   JOIN pg_class dc ON dc.oid = d.indexrelid
                   JOIN pg_index k ON k.indrelid = d.indrelid AND k.indexrelid <> d.indexrelid
                   JOIN pg_class kc ON kc.oid = k.indexrelid
                   WHERE d.indexrelid = to_regclass($1)
                     AND NOT d.indisunique AND NOT d.indisprimary AND NOT d.indisexclusion
                     AND NOT EXISTS (SELECT 1 FROM pg_constraint c WHERE c.conindid = d.indexrelid)
                     AND k.indisvalid AND k.indislive
                     AND kc.relam = dc.relam
                     AND k.indnatts = d.indnatts AND k.indnkeyatts = d.indnkeyatts
                     AND k.indkey = d.indkey AND k.indclass = d.indclass
                     AND k.indcollation = d.indcollation AND k.indoption = d.indoption
                     AND pg_get_expr(k.indexprs, k.indrelid) IS NOT DISTINCT FROM pg_get_expr(d.indexprs, d.indrelid)
                     AND pg_get_expr(k.indpred, k.indrelid) IS NOT DISTINCT FROM pg_get_expr(d.indpred, d.indrelid)
                 )",
            )
            .bind(name),
        )
        .await?
        .try_get(0)
}

/// Deletes the briefings older than the seven days kept, a batch at a time.
async fn expire_audio(connection: &mut PgConnection) -> sqlx::Result<u64> {
    let mut expired = 0;
    for _ in 0..AUDIO_EXPIRY_BATCHES {
        let deleted = Database::expire_audio_batch(connection).await?;
        expired += deleted;
        if deleted < AUDIO_EXPIRY_BATCH as u64 {
            break;
        }
        tokio::time::sleep(AUDIO_EXPIRY_PAUSE).await;
    }
    Ok(expired)
}

#[cfg(test)]
mod tests;
