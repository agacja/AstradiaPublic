use super::{
    Error, Platform, Result,
    db::{TradeRow, refused_values},
};
use crate::{
    exchange::number,
    flight,
    model::{Side, valid_coin},
    security::strict,
};
use axum::{
    Json, Router,
    extract::State,
    http::HeaderMap,
    routing::{get, post},
};
use ethers_core::types::Address;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{sync::LazyLock, time::Duration};
/// Balance requests one member may make in a minute. The page asks when it
/// opens, after an order and when the member presses refresh.
const BALANCE_REQUESTS_PER_MINUTE: u32 = 30;
/// How long the balances read for one wallet answer the balances route.
const BALANCE_REUSE: Duration = Duration::from_secs(2);
/// Wallets whose balances are kept at once.
const BALANCE_WALLETS: usize = 4096;
/// Balances as the exchange last reported them for a wallet: the perp account
/// value and the spot USDC. Only the balances route reads through here, so
/// requests for one wallet that come together, or within `BALANCE_REUSE`,
/// cost one read of the exchange. A handler that has just moved funds reads
/// the exchange itself.
static BALANCES: LazyLock<flight::Cached<String, (f64, f64), Error>> =
    LazyLock::new(|| flight::Cached::new(BALANCE_REUSE, BALANCE_WALLETS));
/// Live position views being built right now, so requests that miss the short
/// store cache at the same moment share one set of exchange reads.
static LIVE: LazyLock<flight::Group<String, Result<Value>>> = LazyLock::new(flight::Group::new);
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/bot-internal/activity", get(activity))
        .route("/api/bot-internal/live-positions", get(live_positions))
        .route("/api/bot-internal/trade", post(trade))
        .route("/api/bot-internal/positions", post(positions))
        .route("/api/trading-config/balances", get(balances))
}
async fn activity(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let trades = s
        .core
        .store
        .get(&format!("native-trades:{id}"))
        .await?
        .unwrap_or(json!([]));
    let positions = s
        .core
        .store
        .get(&format!("native-positions:{id}"))
        .await?
        .unwrap_or(json!([]));
    let trades: Vec<_> = trades
        .as_array()
        .ok_or(Error::Unavailable)?
        .iter()
        .rev()
        .take(50)
        .rev()
        .cloned()
        .collect();
    Ok(Json(
        json!({"success":true,"trades":trades,"positions":positions}),
    ))
}
// Sent by the bot worker: a field it adds is ignored, not refused (see `security::strict`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    user_id: String,
    coin: String,
    action: String,
    side: Side,
    size: f64,
    price: f64,
    leverage: f64,
    status: String,
    error: Option<String>,
    execution_id: Option<String>,
    /// When the order executed, in milliseconds, as the worker sends it with
    /// every receipt. A receipt is dated when it is recorded here, as it
    /// always was; the field is declared so that those receipts are accepted.
    #[serde(rename = "executedAt")]
    _executed_at: Option<i64>,
}
async fn trade(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Report>,
) -> Result<Json<Value>> {
    let p = s.principal(&h)?;
    p.bot_only()?;
    let id = p.user(Some(&b.user_id))?;
    if !valid_coin(&b.coin)
        || !b.size.is_finite()
        || b.size < 0.
        || !b.price.is_finite()
        || b.price < 0.
        || !(1.0..=100.).contains(&b.leverage)
        || !["pending", "executed", "failed"].contains(&b.status.as_str())
        || b.action.len() > 100
        || b.error.as_ref().is_some_and(|v| v.len() > 500)
        || b.execution_id.as_ref().is_some_and(|v| {
            v.len() != 34 || !v.starts_with("0x") || !v[2..].bytes().all(|c| c.is_ascii_hexdigit())
        })
    {
        return Err(Error::Invalid);
    }
    let owner = uuid::Uuid::new_v4().to_string();
    let lock = format!("trade-report:{id}");
    if !s.core.store.lease(&lock, &owner, 15000).await? {
        return Err(Error::Unavailable);
    }
    // The member's activity list, as before: the newest hundred receipts.
    // What comes out is the receipt as listed, also when it was listed by an
    // earlier delivery of the same report.
    let result: Result<Value> = async {
        let key = format!("native-trades:{id}");
        let mut trades = s.core.store.get(&key).await?.unwrap_or(json!([]));
        let items = trades.as_array_mut().ok_or(Error::Unavailable)?;
        if let Some(listed) = b
            .execution_id
            .as_ref()
            .and_then(|e| items.iter().find(|t| t["id"] == e.as_str()))
        {
            return Ok(listed.clone());
        }
        let execution_id = b
            .execution_id
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let receipt = json!({"id":execution_id,"userId":id,"coin":b.coin,"action":b.action,"side":b.side,"size":b.size,"price":b.price,"leverage":b.leverage,"status":b.status,"error":b.error,"timestamp":chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis,true)});
        items.push(receipt.clone());
        if items.len() > 100 {
            items.drain(..items.len() - 100);
        }
        s.core.store.put(&key, trades, 0).await?;
        Ok(receipt)
    }
    .await;
    s.core.store.release(&lock, &owner).await?;
    keep_in_history(&s, &id, &result?).await;
    Ok(Json(json!({"success":true})))
}
/// How long a trade report waits for the trade history to take its receipt.
const HISTORY_WAIT: Duration = Duration::from_secs(3);
/// Members with a receipt the trade history did not take when it was
/// reported, one entry each, waiting for the upkeep to copy their activity
/// lists again. The line is kept in the state store, so whichever instance
/// does the next upkeep retries them, after a restart too.
pub(super) const RETRIES: &str = "bot-trades-retries";
/// At most this many members wait in line; past that a failure is only
/// logged, and the receipt stays in the activity list.
const MAX_RETRIES: u64 = 10_000;
/// Members taken from the line per upkeep.
const RETRIES_PER_UPKEEP: usize = 1_000;
/// A member whose list still cannot be copied this long after their receipt
/// was first not kept leaves the line: that is many hourly upkeeps.
const RETRY_FOR_HOURS: i64 = 7 * 24;
/// Adds a reported receipt to `bot_trades`, the history the track record
/// reads, beside the activity list that keeps only the newest hundred.
///
/// The report has been accepted once the activity list holds the receipt, as
/// it always was: the worker goes on with the account's cycle only after
/// that, so a database that is slow or unavailable must not hold up trading.
/// A receipt the history could not take now puts its member in line
/// (`RETRIES`); the upkeep then copies their list (`reconcile_receipts`),
/// which keeps each receipt once whenever it comes.
async fn keep_in_history(s: &Platform, user: &str, receipt: &Value) {
    let Some(row) = TradeRow::from_receipt(user, receipt) else {
        tracing::warn!(
            target: "astradia::receipts",
            error_code = "trade_receipt_unrecordable",
            "A trade receipt has no form the trade history can hold; it stays in the activity list only"
        );
        return;
    };
    let (cause, refused) = match tokio::time::timeout(HISTORY_WAIT, s.db.keep_trades(&[row])).await
    {
        Ok(Ok(_)) => return,
        Ok(Err(error)) => (sqlstate(&error), refused_values(&error)),
        Err(_) => ("timeout".to_owned(), false),
    };
    tracing::warn!(
        target: "astradia::receipts",
        error_code = "trade_receipt_not_kept",
        cause = %cause,
        "A trade receipt was not added to the trade history"
    );
    // Copied later from the activity list, unless the table refused the
    // values themselves: then it would refuse them again.
    if !refused {
        retry_later(s, user).await;
    }
}
/// Puts the member in line for the next upkeep to copy their list again. A
/// member already waiting keeps their place and the time they started.
async fn retry_later(s: &Platform, user: &str) {
    let queued = match s.core.store.queue_len(RETRIES).await {
        Ok(waiting) if waiting < MAX_RETRIES => s
            .core
            .store
            .enqueue(RETRIES, user, json!({"since":chrono::Utc::now()}))
            .await
            .is_ok(),
        _ => false,
    };
    if !queued {
        tracing::warn!(
            target: "astradia::receipts",
            error_code = "trade_receipt_retry_not_queued",
            "A receipt the trade history did not take could not be queued for a retry; it stays in the activity list"
        );
    }
}
/// The error's SQLSTATE, a short fixed code safe to log, or `unavailable`.
fn sqlstate(error: &sqlx::Error) -> String {
    error
        .as_database_error()
        .and_then(|database| database.code())
        .filter(|code| code.len() == 5 && code.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map_or_else(|| "unavailable".to_owned(), |code| code.into_owned())
}
/// What copying activity lists into the trade history came to.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Copied {
    /// Lists read.
    pub(super) lists: usize,
    /// Receipts the history did not have yet and now keeps.
    pub(super) added: u64,
    /// Entries with no form the history can hold (no usable id, time, side,
    /// status or number) or whose values it refuses. They stay in the
    /// activity list only.
    pub(super) unrecordable: usize,
    /// Members in line whose list could not be copied this time; they stay
    /// in line.
    pub(super) failed: usize,
}
impl Copied {
    fn absorb(&mut self, other: Self) {
        self.lists += other.lists;
        self.added += other.added;
        self.unrecordable += other.unrecordable;
        self.failed += other.failed;
    }
}
/// Copies one member's activity list into the trade history. A receipt it
/// already keeps is left as it is, so copying the same list again adds
/// nothing, and draws no id.
async fn copy_list(s: &Platform, user: &str) -> Result<Copied> {
    let mut copied = Copied::default();
    let Some(list) = s.core.store.get(&format!("native-trades:{user}")).await? else {
        return Ok(copied);
    };
    copied.lists = 1;
    let entries = list.as_array().map(Vec::as_slice).unwrap_or_default();
    let rows: Vec<TradeRow> = entries
        .iter()
        .filter_map(|entry| TradeRow::from_receipt(user, entry))
        .collect();
    copied.unrecordable = entries.len() - rows.len();
    match s.db.keep_trades(&rows).await {
        Ok(added) => copied.added = added,
        // A value the table refuses fails the whole statement: the rest of
        // the list is kept one receipt at a time, without that one.
        Err(error) if refused_values(&error) => {
            for row in &rows {
                match s.db.keep_trades(std::slice::from_ref(row)).await {
                    Ok(added) => copied.added += added,
                    Err(error) if refused_values(&error) => copied.unrecordable += 1,
                    Err(error) => return Err(error.into()),
                }
            }
        }
        Err(error) => return Err(error.into()),
    }
    Ok(copied)
}
/// Copies these members' activity lists into the trade history, stopping at
/// the first list that cannot be copied.
pub(super) async fn copy_receipts(s: &Platform, users: &[String]) -> Result<Copied> {
    let mut copied = Copied::default();
    for user in users {
        copied.absorb(copy_list(s, user).await?);
    }
    Ok(copied)
}
/// Set in the state store once every member's activity list has been copied.
/// Deleting it has the next upkeep copy every list again, which adds only
/// what the history lacks: for receipts listed while a release that did not
/// write the history was running, after a rollback.
const BACKFILLED: &str = "bot-trades-backfill";
/// Members read per page while copying every list.
const BACKFILL_PAGE: i64 = 500;
/// Brings the trade history up to date with the activity lists. The first
/// time, every member's list is copied: the receipts reported before the
/// history was written. Then, every time, the members in line (`RETRIES`)
/// have their lists copied again and leave the line once that worked.
/// Nothing else is offered again, so receipts the history keeps are not
/// gone through hour after hour.
pub(super) async fn reconcile_receipts(s: &Platform) -> Result<Copied> {
    let mut copied = Copied::default();
    if s.core.store.get(BACKFILLED).await?.is_none() {
        copied.absorb(backfill(s).await?);
    }
    copied.absorb(retry(s).await?);
    Ok(copied)
}
/// Copies every member's list, a page of members at a time, and then sets
/// `BACKFILLED`. An interrupted copy is done again by the next upkeep.
async fn backfill(s: &Platform) -> Result<Copied> {
    let mut copied = Copied::default();
    let mut after = String::new();
    loop {
        let page = s.db.user_ids_after(&after, BACKFILL_PAGE).await?;
        let Some(last) = page.last() else {
            break;
        };
        after.clone_from(last);
        copied.absorb(copy_receipts(s, &page).await?);
    }
    s.core
        .store
        .put(
            BACKFILLED,
            json!({"version":1,"finishedAt":chrono::Utc::now()}),
            0,
        )
        .await?;
    Ok(copied)
}
/// Copies the lists of the members in line. A member leaves the line once
/// their list was copied, or, still failing, when they have waited
/// `RETRY_FOR_HOURS`.
async fn retry(s: &Platform) -> Result<Copied> {
    let mut copied = Copied::default();
    let now = chrono::Utc::now();
    for (user, entry) in s
        .core
        .store
        .queue_front(RETRIES, RETRIES_PER_UPKEEP)
        .await?
    {
        match copy_list(s, &user).await {
            Ok(done) => {
                copied.absorb(done);
                s.core.store.dequeue(RETRIES, &user).await?;
            }
            Err(_) => {
                copied.failed += 1;
                let since = entry["since"].as_str().and_then(super::db::timestamp);
                if since.is_none_or(|since| now - since > chrono::Duration::hours(RETRY_FOR_HOURS))
                {
                    tracing::warn!(
                        target: "astradia::receipts",
                        error_code = "trade_receipt_retry_given_up",
                        "A member's receipts could not be copied for a week; they stay in the activity list"
                    );
                    s.core.store.dequeue(RETRIES, &user).await?;
                }
            }
        }
    }
    Ok(copied)
}
// Sent by the bot worker: a field it adds is ignored, not refused (see `security::strict`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Positions {
    user_id: String,
    /// Free-form: each is stored with the fixed set of keys the handler
    /// copies from it, and nothing else.
    positions: Vec<Value>,
}
async fn positions(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Positions>,
) -> Result<Json<Value>> {
    let p = s.principal(&h)?;
    p.bot_only()?;
    let id = p.user(Some(&b.user_id))?;
    if b.positions.len() > 100 {
        return Err(Error::Invalid);
    }
    let mut display = Vec::new();
    for p in b.positions {
        let coin = p["coin"]
            .as_str()
            .filter(|c| valid_coin(c))
            .ok_or(Error::Invalid)?;
        let mut item = json!({"userId":id,"coin":coin});
        for key in [
            "side",
            "size",
            "entryPrice",
            "currentPrice",
            "leverage",
            "pnl",
            "pnlPercent",
            "unrealizedPnl",
        ] {
            item[key] = p[key].clone();
        }
        display.push(item);
    }
    s.core
        .store
        .put(&format!("native-positions:{id}"), json!(display), 0)
        .await?;
    Ok(Json(json!({"success":true})))
}
fn num(v: &Value) -> f64 {
    number(v).unwrap_or(0.)
}
pub async fn live(s: &Platform, id: &str) -> Result<Value> {
    let u = s.db.user(id).await?.ok_or(Error::NotFound)?;
    let wallet = u.text("wallet_address");
    if wallet.is_empty() {
        return Ok(json!({"success":true,"positions":[],"message":"No wallet configured"}));
    }
    wallet.parse::<Address>().map_err(|_| Error::Invalid)?;
    let key = format!(
        "native-live:{id}:{}",
        chrono::Utc::now().timestamp_millis() / 3000
    );
    if let Some(c) = s.core.store.get(&key).await? {
        return Ok(c);
    }
    LIVE.run(key.clone(), || read_live(s, id, wallet, &key))
        .await
}
/// Builds the live view from the exchange and keeps it under `key`.
async fn read_live(s: &Platform, id: &str, wallet: &str, key: &str) -> Result<Value> {
    // A request that arrived just as another finished finds its result.
    if let Some(c) = s.core.store.get(key).await? {
        return Ok(c);
    }
    let (main, xyz, mids, xyz_mids) = tokio::join!(
        s.core
            .info
            .request(json!({"type":"clearinghouseState","user":wallet})),
        s.core
            .info
            .request(json!({"type":"clearinghouseState","user":wallet,"dex":"xyz"})),
        s.core.info.mids(None),
        s.core.info.mids(Some("xyz"))
    );
    let main = main.map_err(|_| Error::Unavailable)?;
    let partial = xyz.is_err();
    let xyz = xyz.unwrap_or(Value::Null);
    let mids = mids.unwrap_or_default();
    let xyz_mids = xyz_mids.unwrap_or_default();
    let mut positions = Vec::new();
    for row in main["assetPositions"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(xyz["assetPositions"].as_array().into_iter().flatten())
    {
        let p = &row["position"];
        let size = number(&p["szi"]).map_err(|_| Error::Unavailable)?;
        if size == 0. {
            continue;
        }
        let market = p["coin"].as_str().ok_or(Error::Unavailable)?;
        let coin = s.core.info.app_coin(market);
        let entry = num(&p["entryPx"]);
        let current = number(&mids[market])
            .or_else(|_| number(&xyz_mids[market]))
            .unwrap_or(entry);
        let leverage = num(&p["leverage"]["value"]).max(1.);
        let fallback = (current - entry) * size;
        let pnl = number(&p["unrealizedPnl"]).unwrap_or(fallback);
        positions.push(json!({"userId":id,"coin":coin,"side":if size>0.{"LONG"}else{"SHORT"},"size":size.abs(),"entryPrice":entry,"currentPrice":current,"leverage":leverage,"pnl":pnl,"pnlPercent":if entry>0.{fallback/(entry*size.abs())*100.*leverage}else{0.},"liquidationPx":number(&p["liquidationPx"]).ok(),"positionValue":current*size.abs(),"marginUsed":num(&p["marginUsed"]),"returnOnEquity":num(&p["returnOnEquity"])*100.}));
    }
    let manual = s
        .core
        .store
        .get(&format!("manualcoins:{id}"))
        .await?
        .unwrap_or(json!({}));
    let manual: Vec<_> = manual
        .as_object()
        .ok_or(Error::Unavailable)?
        .keys()
        .cloned()
        .collect();
    let sum = |key: &str| num(&main["marginSummary"][key]) + num(&xyz["marginSummary"][key]);
    let pnl: f64 = positions.iter().map(|p| num(&p["pnl"])).sum();
    let value = json!({"success":true,"positions":positions,"manualCoins":manual,"partial":partial,"accountSummary":{"accountValue":sum("accountValue"),"totalMarginUsed":sum("totalMarginUsed"),"totalNtlPos":sum("totalNtlPos"),"withdrawable":num(&main["withdrawable"]),"totalUnrealizedPnl":pnl},"timestamp":chrono::Utc::now()});
    s.core.store.put(key, value.clone(), 6).await?;
    Ok(value)
}
async fn live_positions(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    Ok(Json(live(&s, &id).await?))
}
/// The balances of the member's wallet as the exchange reports them now.
pub async fn balance_summary(s: &Platform, u: &super::User) -> Result<Value> {
    let wallet = u.text("wallet_address");
    wallet.parse::<Address>().map_err(|_| Error::Invalid)?;
    let (perp, spot) = read_balances(s, wallet).await?;
    Ok(balances_body(wallet, perp, spot))
}
fn balances_body(wallet: &str, perp: f64, spot: f64) -> Value {
    json!({"success":true,"perpBalance":perp,"spotBalance":spot,"tradingWalletAddress":wallet})
}
/// One read of a wallet's perp account value and spot USDC at the exchange.
async fn read_balances(s: &Platform, wallet: &str) -> Result<(f64, f64)> {
    let (main, spot) = tokio::join!(
        s.core
            .info
            .request(json!({"type":"clearinghouseState","user":wallet})),
        s.core
            .info
            .request(json!({"type":"spotClearinghouseState","user":wallet}))
    );
    let main = main.map_err(|_| Error::Unavailable)?;
    let spot = spot.map_err(|_| Error::Unavailable)?;
    let balance = spot["balances"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|b| b["coin"] == "USDC")
        .map_or(0., |b| num(&b["total"]));
    Ok((num(&main["marginSummary"]["accountValue"]), balance))
}
async fn balances(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    s.core
        .auth
        .scoped_quota("balances", &id, BALANCE_REQUESTS_PER_MINUTE)?;
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    let wallet = u.text("wallet_address");
    wallet.parse::<Address>().map_err(|_| Error::Invalid)?;
    let read = || read_balances(&s, wallet);
    let (perp, spot) = BALANCES.get(wallet.to_ascii_lowercase(), read).await?;
    Ok(Json(balances_body(wallet, perp, spot)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        exchange::Info,
        platform::tests::{call, database, drop_database, platform_on},
    };
    use axum::http::StatusCode;
    use std::sync::{Arc, Mutex};

    /// Every read the stand-in exchange was asked for, by kind.
    type Asked = Arc<Mutex<Vec<String>>>;
    async fn info(State(asked): State<Asked>, Json(body): Json<Value>) -> Json<Value> {
        let kind = body["type"].as_str().unwrap_or("").to_owned();
        asked.lock().unwrap().push(kind.clone());
        // Slow enough that requests sent together are in flight together.
        tokio::time::sleep(Duration::from_millis(40)).await;
        Json(match kind.as_str() {
            "clearinghouseState" => {
                json!({"marginSummary":{"accountValue":"1234.5"},"withdrawable":"1000","assetPositions":[]})
            }
            "spotClearinghouseState" => {
                json!({"balances":[{"coin":"USDC","total":"77.25","hold":"0"}]})
            }
            _ => Value::Null,
        })
    }
    fn asked(reads: &Asked, kind: &str) -> usize {
        let reads = reads.lock().unwrap();
        reads.iter().filter(|read| *read == kind).count()
    }

    /// The platform on a test database, in front of the stand-in exchange.
    async fn desk() -> Option<(Platform, Asked, crate::platform::Database)> {
        let db = database().await?;
        let reads = Asked::default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes = Router::new()
            .route("/info", post(info))
            .with_state(reads.clone());
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        let (mut s, _) = platform_on(db.clone());
        s.core.info = Info::at(&base).unwrap();
        Some((s, reads, db))
    }

    #[tokio::test]
    async fn live_position_requests_made_together_share_one_set_of_reads() {
        let Some((s, reads, db)) = desk().await else {
            return;
        };
        sqlx::query("INSERT INTO users(id,email,password_hash,wallet_address) VALUES('member','m@example.test','x','0x00000000000000000000000000000000000ba1a6')")
            .execute(&db.pool)
            .await
            .unwrap();
        let session = s.core.auth.issue_session("member", "m@example.test");
        let bearer = format!("Bearer {}", session.unwrap());
        let app = crate::platform::router(s);
        let mut together = tokio::task::JoinSet::new();
        for _ in 0..8 {
            let (app, bearer) = (app.clone(), bearer.clone());
            together.spawn(async move {
                let member = ("authorization", bearer.as_str());
                let path = "/api/bot-internal/live-positions";
                call(&app, "GET", path, member, Value::Null).await
            });
        }
        while let Some(reply) = together.join_next().await {
            let (status, body) = reply.unwrap();
            assert_eq!(status, StatusCode::OK, "{body}");
            assert_eq!(body["accountSummary"]["accountValue"], 2469.);
        }
        // One view reads the account twice, once per dex. Eight requests used
        // to read it sixteen times. (Twice two if they straddle a new bucket.)
        let account_reads = asked(&reads, "clearinghouseState");
        assert!((2..=4).contains(&account_reads), "{account_reads}");
        drop_database(db).await;
    }

    #[tokio::test]
    async fn balance_requests_for_one_wallet_share_one_read_and_are_limited_per_member() {
        let Some((s, reads, db)) = desk().await else {
            return;
        };
        // Two accounts on one wallet, each spelling the address its own way.
        // No other test uses this address, so no other test shares its reads.
        let wallets = [
            ("first", "0x00000000000000000000000000000000000BA1A5"),
            ("second", "0x00000000000000000000000000000000000ba1a5"),
        ];
        for (id, wallet) in wallets {
            sqlx::query("INSERT INTO users(id,email,password_hash,wallet_address) VALUES($1,$1||'@example.test','x',$2)")
                .bind(id)
                .bind(wallet)
                .execute(&db.pool)
                .await
                .unwrap();
        }
        let app = crate::platform::router(s.clone());
        let balances = |id: &'static str| {
            let session = s.core.auth.issue_session(id, "m@example.test").unwrap();
            let app = app.clone();
            async move {
                let bearer = format!("Bearer {session}");
                let member = ("authorization", bearer.as_str());
                let path = "/api/trading-config/balances";
                call(&app, "GET", path, member, Value::Null).await
            }
        };
        // Ten requests at once cost the exchange one read of each kind.
        let mut together = tokio::task::JoinSet::new();
        for n in 0..10 {
            let (id, wallet) = wallets[n % 2];
            let request = balances(id);
            together.spawn(async move { (request.await, wallet) });
        }
        while let Some(reply) = together.join_next().await {
            let ((status, body), wallet) = reply.unwrap();
            assert_eq!(status, StatusCode::OK, "{body}");
            assert_eq!(body["perpBalance"], 1234.5);
            assert_eq!(body["spotBalance"], 77.25);
            // Each member is shown the address as they saved it.
            assert_eq!(body["tradingWalletAddress"], wallet);
        }
        assert_eq!(asked(&reads, "clearinghouseState"), 1);
        assert_eq!(asked(&reads, "spotClearinghouseState"), 1);
        // So does a request a moment later.
        assert_eq!(balances("first").await.0, StatusCode::OK);
        assert_eq!(asked(&reads, "clearinghouseState"), 1);
        // A handler that has just moved funds reads the exchange itself, and
        // what it read is not what the route answers with afterwards.
        let user = s.db.user("first").await.unwrap().unwrap();
        balance_summary(&s, &user).await.unwrap();
        balance_summary(&s, &user).await.unwrap();
        assert_eq!(asked(&reads, "clearinghouseState"), 3);
        // After the reuse time the route reads again.
        tokio::time::pause();
        tokio::time::advance(BALANCE_REUSE + Duration::from_millis(1)).await;
        tokio::time::resume();
        assert_eq!(balances("first").await.0, StatusCode::OK);
        assert_eq!(asked(&reads, "clearinghouseState"), 4);
        assert_eq!(asked(&reads, "spotClearinghouseState"), 4);
        // One member's requests are limited; the other's are not affected.
        for n in 7..BALANCE_REQUESTS_PER_MINUTE {
            assert_eq!(balances("first").await.0, StatusCode::OK, "{n}");
        }
        assert_eq!(balances("first").await.0, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(balances("second").await.0, StatusCode::OK);
        // However many were made, the exchange was read once per reuse time.
        assert!(asked(&reads, "clearinghouseState") <= 6);
        drop_database(db).await;
    }
}

#[cfg(test)]
mod receipt_tests {
    use super::*;
    use crate::platform::{
        Database,
        tests::{BOT_SECRET, call, database, drop_database, platform_on},
    };
    use crate::state::Store;
    use axum::http::StatusCode;

    const WORKER: (&str, &str) = ("x-bot-secret", BOT_SECRET);
    /// A fill as the worker reports it (`runtime.rs` flush): the receipt id,
    /// when it was executed, and the report itself.
    fn fill(user: &str, receipt: Option<&str>, size: f64, price: f64, error: Value) -> Value {
        let mut body = json!({"userId":user,"coin":"BTC","action":"OPEN/INCREASE","side":"LONG","size":size,"price":price,"leverage":3.0,"status":"executed","error":error,"executedAt":1_764_000_000_000_i64});
        if let Some(receipt) = receipt {
            body["executionId"] = receipt.into();
        }
        body
    }
    /// The member's rows as the track record reads them (`RecentBotTrades`
    /// in the social service), numbers as PostgreSQL holds them, oldest first.
    async fn history(db: &Database, user: &str) -> Vec<Value> {
        sqlx::query_scalar("SELECT jsonb_build_object('coin',coin,'action',action,'side',COALESCE(side,''),'size',COALESCE(size,0)::text,'price',COALESCE(price,0)::text,'leverage',COALESCE(leverage,0),'status',COALESCE(status,''),'error',error,'receipt',encode(receipt_id,'hex')) FROM bot_trades WHERE user_id=$1 ORDER BY id")
            .bind(user)
            .fetch_all(&db.pool)
            .await
            .unwrap()
    }
    async fn listed(store: &dyn Store, user: &str) -> Vec<Value> {
        let list = store.get(&format!("native-trades:{user}")).await.unwrap();
        list.and_then(|l| l.as_array().cloned()).unwrap_or_default()
    }

    #[tokio::test]
    async fn a_reported_fill_is_kept_once_in_the_trade_history_in_the_old_format() {
        let Some(db) = database().await else {
            return;
        };
        db.init_audio_briefings().await.unwrap();
        let (s, store) = platform_on(db.clone());
        let app = crate::platform::router(s);
        let receipt = "0x0123456789ABCDEF0123456789abcdef";
        // Delivered three times, as after replies that were lost.
        for _ in 0..3 {
            let body = fill("trader", Some(receipt), 0.1 + 0.2, 97_123.456, Value::Null);
            let (status, reply) = call(&app, "POST", "/api/bot-internal/trade", WORKER, body).await;
            assert_eq!(status, StatusCode::OK, "{reply}");
        }
        // The activity list is as it was: one entry per receipt.
        let list = listed(store.as_ref(), "trader").await;
        assert_eq!(list.len(), 1);
        // The history holds it once, in the retired writer's format: numbers
        // rounded by the columns, a whole leverage, no error.
        assert_eq!(
            history(&db, "trader").await,
            [
                json!({"coin":"BTC","action":"OPEN/INCREASE","side":"LONG","size":"0.3000000000","price":"97123.46","leverage":3,"status":"executed","error":null,"receipt":"0123456789abcdef0123456789abcdef"})
            ]
        );
        // Dated when it was listed, in UTC, in the column the track record
        // orders by.
        let listed_at = timestamp_of(&list[0]);
        let kept_at: chrono::NaiveDateTime =
            sqlx::query_scalar("SELECT created_at FROM bot_trades WHERE user_id='trader'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(kept_at, listed_at.naive_utc());

        // A report without a receipt id (an older reporter) is listed under a
        // new id and kept under that same id. An empty error is no error, the
        // price keeps two decimals and a tiny size ten.
        let body = fill("trader", None, 1e-7, 0.123_456, json!(""));
        assert_eq!(
            call(&app, "POST", "/api/bot-internal/trade", WORKER, body)
                .await
                .0,
            StatusCode::OK
        );
        let body = fill(
            "trader",
            Some("0x00000000000000000000000000000002"),
            2.0,
            1.0,
            json!("Order could not be placed"),
        );
        assert_eq!(
            call(&app, "POST", "/api/bot-internal/trade", WORKER, body)
                .await
                .0,
            StatusCode::OK
        );
        let list = listed(store.as_ref(), "trader").await;
        let new_id = uuid::Uuid::parse_str(list[1]["id"].as_str().unwrap()).unwrap();
        let rows = history(&db, "trader").await;
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1]["receipt"], new_id.simple().to_string());
        assert_eq!(
            (&rows[1]["size"], &rows[1]["price"], &rows[1]["error"]),
            (&json!("0.0000001000"), &json!("0.12"), &Value::Null)
        );
        assert_eq!(rows[2]["error"], "Order could not be placed");
        assert_eq!(rows[2]["receipt"], "00000000000000000000000000000002");
        drop_database(db).await;
    }
    fn timestamp_of(entry: &Value) -> chrono::DateTime<chrono::Utc> {
        crate::platform::db::timestamp(entry["timestamp"].as_str().unwrap()).unwrap()
    }

    /// A receipt the table refuses does not keep the rest of its list out.
    #[tokio::test]
    async fn a_refused_receipt_leaves_the_rest_of_its_list_kept() {
        let Some(db) = database().await else {
            return;
        };
        db.init_audio_briefings().await.unwrap();
        // A rule this test adds so that one receipt is refused.
        sqlx::query("ALTER TABLE bot_trades ADD CONSTRAINT no_doge CHECK (coin <> 'DOGE')")
            .execute(&db.pool)
            .await
            .unwrap();
        let (s, store) = platform_on(db.clone());
        let entry = |id: &str, coin: &str| json!({"id":id,"coin":coin,"action":"OPEN/INCREASE","side":"LONG","size":1.0,"price":2.0,"leverage":1.0,"status":"executed","error":null,"timestamp":"2026-11-01T00:00:00.000Z"});
        store
            .put(
                "native-trades:member",
                json!([
                    entry("0x000000000000000000000000000000e1", "BTC"),
                    entry("0x000000000000000000000000000000e2", "DOGE"),
                    entry("0x000000000000000000000000000000e3", "ETH")
                ]),
                0,
            )
            .await
            .unwrap();
        let copied = copy_receipts(&s, &["member".to_owned()]).await.unwrap();
        assert_eq!(
            copied,
            Copied {
                lists: 1,
                added: 2,
                unrecordable: 1,
                failed: 0
            }
        );
        let coins: Vec<String> =
            sqlx::query_scalar("SELECT coin FROM bot_trades WHERE user_id='member' ORDER BY id")
                .fetch_all(&db.pool)
                .await
                .unwrap();
        assert_eq!(coins, ["BTC", "ETH"]);
        drop_database(db).await;
    }

    #[tokio::test]
    async fn the_upkeep_copies_listed_receipts_into_the_history_once() {
        let Some(db) = database().await else {
            return;
        };
        // More members than one page, one of them a trading account.
        sqlx::raw_sql("INSERT INTO users(id,email,password_hash) SELECT 'member_'||lpad(i::text,4,'0'), 'm'||i||'@example.test', 'x' FROM generate_series(1,600) i;
            INSERT INTO users(id,email,password_hash,subscription_status,trading_bot_enabled,privy_agent_wallet_id,privy_agent_registered) VALUES ('trader','t@example.test','x','active',true,'wallet-1',true),('quiet','q@example.test','x','none',false,NULL,false)")
            .execute(&db.pool)
            .await
            .unwrap();
        let (s, store) = platform_on(db.clone());
        let app = crate::platform::router(s.clone());
        // Before this release's start the history has no receipt column. The
        // report is still accepted: it is in the activity list.
        let body = fill(
            "trader",
            Some("0x000000000000000000000000000000a1"),
            1.0,
            10.0,
            Value::Null,
        );
        let (status, reply) = call(&app, "POST", "/api/bot-internal/trade", WORKER, body).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(listed(store.as_ref(), "trader").await.len(), 1);
        // Lists written before the history was: a member on the second page
        // with two receipts and an entry that is not one, and one on the first.
        let receipt = |id: &str, at: &str| json!({"id":id,"userId":"x","coin":"ETH","action":"REDUCE/CLOSE","side":"SHORT","size":0.5,"price":3000.0,"leverage":2.0,"status":"executed","error":null,"timestamp":at});
        store
            .put(
                "native-trades:member_0550",
                json!([
                    receipt("0x000000000000000000000000000000b1", "2026-10-01T10:00:00.000Z"),
                    {"id":"t1","coin":"BTC"},
                    receipt("0x000000000000000000000000000000b2", "2026-10-02T10:00:00.000Z")
                ]),
                0,
            )
            .await
            .unwrap();
        store
            .put(
                "native-trades:member_0001",
                json!([receipt(
                    "0x000000000000000000000000000000c1",
                    "2026-10-03T10:00:00.120Z"
                )]),
                0,
            )
            .await
            .unwrap();

        // The start adds the column; the first upkeep copies every list
        // (three), and then the one of the member in line for a retry.
        db.init_audio_briefings().await.unwrap();
        assert_eq!(store.queue_len(RETRIES).await.unwrap(), 1);
        let first = reconcile_receipts(&s).await.unwrap();
        assert_eq!(
            first,
            Copied {
                lists: 4,
                added: 4,
                unrecordable: 1,
                failed: 0
            }
        );
        assert_eq!(store.queue_len(RETRIES).await.unwrap(), 0);
        assert_eq!(history(&db, "member_0550").await.len(), 2);
        let kept_at: chrono::NaiveDateTime =
            sqlx::query_scalar("SELECT created_at FROM bot_trades WHERE user_id='member_0001'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        let listed_at = crate::platform::db::timestamp("2026-10-03T10:00:00.120Z").unwrap();
        assert_eq!(kept_at, listed_at.naive_utc());
        assert!(store.get(BACKFILLED).await.unwrap().is_some());
        // Later passes read only the lists of members in line: none here. A
        // trading account's list is not gone through again hour after hour,
        // not even a receipt listed without the history, as a release that
        // did not write it would have left it.
        let mut list = listed(store.as_ref(), "trader").await;
        list.push(receipt(
            "0x000000000000000000000000000000a2",
            "2026-11-01T10:00:00.000Z",
        ));
        store
            .put("native-trades:trader", json!(list), 0)
            .await
            .unwrap();
        assert_eq!(reconcile_receipts(&s).await.unwrap(), Copied::default());
        assert_eq!(history(&db, "trader").await.len(), 1);
        // With the marker deleted by hand, the next upkeep copies every list
        // again, which adds only what the history lacks.
        store.delete(BACKFILLED).await.unwrap();
        let again = reconcile_receipts(&s).await.unwrap();
        assert_eq!((again.lists, again.added), (3, 1));
        assert_eq!(history(&db, "trader").await.len(), 2);
        // A member who no longer trades, whose receipt the history could not
        // take when it was reported, is copied by the next pass.
        sqlx::query("DROP INDEX idx_bot_trades_receipt_id")
            .execute(&db.pool)
            .await
            .unwrap();
        let body = fill(
            "quiet",
            Some("0x000000000000000000000000000000d1"),
            1.0,
            10.0,
            Value::Null,
        );
        assert_eq!(
            call(&app, "POST", "/api/bot-internal/trade", WORKER, body)
                .await
                .0,
            StatusCode::OK
        );
        assert!(history(&db, "quiet").await.is_empty());
        assert_eq!(store.queue_len(RETRIES).await.unwrap(), 1);
        db.init_audio_briefings().await.unwrap();
        let next = reconcile_receipts(&s).await.unwrap();
        assert_eq!((next.lists, next.added), (1, 1));
        assert_eq!(history(&db, "quiet").await.len(), 1);
        assert_eq!(store.queue_len(RETRIES).await.unwrap(), 0);
        assert_eq!(reconcile_receipts(&s).await.unwrap().added, 0);
        // Each receipt once, whatever was copied how often.
        let total: i64 = sqlx::query_scalar("SELECT count(*) FROM bot_trades")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(total, 6);
        drop_database(db).await;
    }

    /// The next value of `bot_trades.id`'s sequence, without drawing it.
    async fn next_id(db: &Database) -> i64 {
        let sequence: String =
            sqlx::query_scalar("SELECT pg_get_serial_sequence('bot_trades', 'id')")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        let (last, called): (i64, bool) =
            sqlx::query_as(&format!("SELECT last_value, is_called FROM {sequence}"))
                .fetch_one(&db.pool)
                .await
                .unwrap();
        if called { last + 1 } else { last }
    }

    /// A receipt the history keeps draws no id when it is offered again, by
    /// a repeated report or by a copy of its list: the 32-bit id range is
    /// used only by receipts that are added.
    #[tokio::test]
    async fn offering_kept_receipts_again_draws_no_ids() {
        let Some(db) = database().await else {
            return;
        };
        db.init_audio_briefings().await.unwrap();
        let (s, _) = platform_on(db.clone());
        let app = crate::platform::router(s.clone());
        let report = |receipt: &str| fill("trader", Some(receipt), 1.0, 10.0, Value::Null);
        let first = "0x000000000000000000000000000000f1";
        let (status, reply) = call(
            &app,
            "POST",
            "/api/bot-internal/trade",
            WORKER,
            report(first),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        let before = next_id(&db).await;
        for _ in 0..5 {
            let (status, _) = call(
                &app,
                "POST",
                "/api/bot-internal/trade",
                WORKER,
                report(first),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            let copied = copy_receipts(&s, &["trader".to_owned()]).await.unwrap();
            assert_eq!((copied.lists, copied.added), (1, 0));
        }
        assert_eq!(next_id(&db).await, before);
        // A new receipt takes exactly one.
        let second = "0x000000000000000000000000000000f2";
        let (status, _) = call(
            &app,
            "POST",
            "/api/bot-internal/trade",
            WORKER,
            report(second),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(next_id(&db).await, before + 1);
        assert_eq!(history(&db, "trader").await.len(), 2);
        drop_database(db).await;
    }

    /// When the ids have run out (2200H) the receipt is not taken for one
    /// whose values the table refuses: its member waits in line, in the state
    /// store any instance reads, and the next upkeep keeps it once ids are
    /// available again.
    #[tokio::test]
    async fn a_receipt_not_kept_for_want_of_ids_is_retried_by_any_instance() {
        let Some(db) = database().await else {
            return;
        };
        db.init_audio_briefings().await.unwrap();
        let (s, store) = platform_on(db.clone());
        let app = crate::platform::router(s.clone());
        sqlx::query("SELECT setval(pg_get_serial_sequence('bot_trades', 'id'), 2147483647)")
            .execute(&db.pool)
            .await
            .unwrap();
        let body = fill(
            "trader",
            Some("0x000000000000000000000000000000f3"),
            1.0,
            10.0,
            Value::Null,
        );
        let (status, reply) = call(&app, "POST", "/api/bot-internal/trade", WORKER, body).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert!(history(&db, "trader").await.is_empty());
        assert_eq!(store.queue_len(RETRIES).await.unwrap(), 1);
        // A copy fails as the table's failure, not as receipts it refuses.
        assert!(copy_receipts(&s, &["trader".to_owned()]).await.is_err());
        // The every-list copy is done; another instance (sharing the state
        // store) retries the member once ids are available again.
        store
            .put(BACKFILLED, json!({"version":1}), 0)
            .await
            .unwrap();
        let mut other = s.clone();
        other.core.store = store.clone();
        let failed = reconcile_receipts(&other).await.unwrap();
        assert_eq!((failed.failed, failed.added), (1, 0));
        assert_eq!(store.queue_len(RETRIES).await.unwrap(), 1);
        sqlx::query("SELECT setval(pg_get_serial_sequence('bot_trades', 'id'), 1, false)")
            .execute(&db.pool)
            .await
            .unwrap();
        let kept = reconcile_receipts(&other).await.unwrap();
        assert_eq!((kept.lists, kept.added, kept.failed), (1, 1, 0));
        assert_eq!(store.queue_len(RETRIES).await.unwrap(), 0);
        assert_eq!(history(&db, "trader").await.len(), 1);
        drop_database(db).await;
    }
}
