//! The HTTP wallet routes: an order a member places by hand, closing a
//! position, and moving money between the account's own balances.
//!
//! They prepare, check and journal a request as the private source does. The
//! exchange client that would sign and send it is WITHHELD FROM THE PUBLIC
//! SOURCE (see [`crate::exchange::Client`]), so nothing here reaches the
//! exchange with an order.
use super::{Error, Platform, Result, User, durable, settings};
use crate::{
    exchange::{Client, Exchange, ExchangeError, OrderIntent},
    model::{valid_coin, whole_leverage},
    order_ids::OrderIds,
    security::strict,
    signing::{LocalSigner, PrivySigner, Signer},
};
use axum::{Json, Router, extract::State, http::HeaderMap, routing::post};
use ethers_core::types::Address;
use secrecy::ExposeSecret;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/trading-config/setup-privy-agent", post(setup))
        .route("/api/trading-config/manual-order", post(manual))
        .route("/api/trading-config/close-position", post(close))
        .route("/api/trading-config/transfer", post(transfer))
}
pub(super) fn live_gate() -> Result<()> {
    if std::env::var("ENABLE_LIVE_TRADING").as_deref() != Ok("true") {
        return Err(Error::Unavailable);
    }
    Ok(())
}
pub(super) async fn client(s: &Platform, u: &User, cancel: CancellationToken) -> Result<Client> {
    let account = u
        .text("wallet_address")
        .parse::<Address>()
        .map_err(|_| Error::Invalid)?;
    let signer: Arc<dyn Signer> = if u.privy_ready() {
        Arc::new(
            PrivySigner::new(
                u.text("privy_agent_wallet_id").into(),
                u.text("privy_agent_address")
                    .parse()
                    .map_err(|_| Error::Invalid)?,
                std::env::var("PRIVY_APP_ID").map_err(|_| Error::Unavailable)?,
                crate::runtime::secret("PRIVY_APP_SECRET").map_err(|_| Error::Unavailable)?,
                crate::runtime::secret("PRIVY_AUTHORIZATION_KEY")
                    .map_err(|_| Error::Unavailable)?,
            )
            .map_err(|_| Error::Unavailable)?,
        )
    } else {
        Arc::new(
            LocalSigner::new(
                &s.db
                    .trading_key(u.id(), &s.vault)
                    .await?
                    .ok_or(Error::Invalid)?,
            )
            .map_err(|_| Error::Unavailable)?,
        )
    };
    Ok(Client::new(
        s.core.info.clone(),
        signer,
        account,
        s.core.store.clone(),
        std::env::var("HL_TESTNET").as_deref() == Ok("true"),
        cancel,
    ))
}
async fn setup(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    live_gate()?;
    if u.privy_ready() {
        sqlx::query("UPDATE users SET trading_bot_enabled=true WHERE id=$1")
            .bind(&id)
            .execute(&s.db.pool)
            .await?;
        return Ok(Json(
            json!({"success":true,"agentAddress":u.text("privy_agent_address"),"masterAddress":u.text("wallet_address"),"registered":true,"alreadySetup":true,"exportable":true,"testnet":std::env::var("HL_TESTNET").as_deref()==Ok("true")}),
        ));
    }
    if !u.text("alchemy_id").starts_with("did:privy:") {
        return Err(Error::Invalid);
    }
    // Changing the account address must never abandon funded positions. Existing
    // funded accounts remain on their present signing setup.
    if let Ok(address) = u.text("wallet_address").parse::<Address>() {
        let account = s
            .core
            .info
            .snapshot(address)
            .await
            .map_err(|_| Error::Unavailable)?;
        if account.equity > 0.01 || !account.positions.is_empty() {
            return Err(Error::Conflict);
        }
    }
    let app = std::env::var("PRIVY_APP_ID").map_err(|_| Error::Unavailable)?;
    let secret = crate::runtime::secret("PRIVY_APP_SECRET").map_err(|_| Error::Unavailable)?;
    let signer = std::env::var("PRIVY_SESSION_SIGNER_ID").map_err(|_| Error::Unavailable)?;
    let response=s.http.post("https://api.privy.io/v1/wallets").basic_auth(&app,Some(secret.expose_secret())).header("privy-app-id",&app).header("privy-idempotency-key",format!("user-wallet-{id}")).json(&json!({"chain_type":"ethereum","owner":{"user_id":u.text("alchemy_id")},"additional_signers":[{"signer_id":signer}]})).send().await.map_err(|_|Error::Unavailable)?;
    if !response.status().is_success() {
        return Err(Error::Unavailable);
    }
    let wallet = crate::exchange::bounded_json(response, 65536)
        .await
        .map_err(|_| Error::Unavailable)?;
    let wallet_id = wallet["id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 255)
        .ok_or(Error::Unavailable)?;
    let address = wallet["address"].as_str().ok_or(Error::Unavailable)?;
    address.parse::<Address>().map_err(|_| Error::Unavailable)?;
    // Optimistic guard: don't overwrite an account changed while Privy responds.
    let n=sqlx::query("UPDATE users SET privy_agent_wallet_id=$1,privy_agent_address=$2,privy_agent_registered=true,wallet_address=$2,trading_bot_enabled=true WHERE id=$3 AND wallet_address IS NOT DISTINCT FROM $4").bind(wallet_id).bind(address).bind(&id).bind(u.data["wallet_address"].as_str()).execute(&s.db.pool).await?.rows_affected();
    if n != 1 {
        return Err(Error::Conflict);
    }
    Ok(Json(
        json!({"success":true,"agentAddress":address,"masterAddress":address,"registered":true,"exportable":true,"testnet":std::env::var("HL_TESTNET").as_deref()==Ok("true")}),
    ))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manual {
    coin: String,
    is_buy: bool,
    size: f64,
    #[serde(default = "one")]
    leverage: u32,
    #[serde(default)]
    reduce_only: bool,
}
fn one() -> u32 {
    1
}
async fn manual(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Manual>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    if !valid_coin(&b.coin)
        || !b.size.is_finite()
        || b.size <= 0.
        || !(1..=40).contains(&b.leverage)
    {
        return Err(Error::Invalid);
    }
    // Every attempt, a refused one too, reads the market and the account at
    // the exchange before it is decided. The one exception is an order that
    // opens while new positions are held back: it is refused before either.
    s.core
        .auth
        .scoped_quota("manual-order", &id, ORDER_REQUESTS_PER_MINUTE)?;
    live_gate()?;
    let result = place(s, id, h, b, order_ids()?, false).await?;
    Ok(Json(result))
}
/// Manual orders one member may ask for in a minute: one every two seconds,
/// more than a person placing orders by hand sends.
const ORDER_REQUESTS_PER_MINUTE: u32 = 30;
/// What is known about an order whose submission failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failed {
    /// There is no order: it was never sent, or the exchange answered that it
    /// refused it.
    NotPlaced,
    /// It may have been placed: the answer was lost, late or unreadable.
    Unknown,
}
/// Sorts a failed `execute` by whether an order can exist. Every variant is
/// named, so a new one has to be sorted here before this compiles.
fn failed(error: &ExchangeError) -> Failed {
    match error {
        // Stopped before the order was sent.
        ExchangeError::NotSubmitted(_)
        | ExchangeError::Size
        | ExchangeError::Stale
        | ExchangeError::Cancelled
        | ExchangeError::Signing
        | ExchangeError::State => Failed::NotPlaced,
        // The exchange answered, and the answer was a refusal.
        ExchangeError::Rejected | ExchangeError::RateLimited => Failed::NotPlaced,
        // The order was sent and its answer was lost, unreadable or no fill.
        ExchangeError::Uncertain
        | ExchangeError::Unavailable
        | ExchangeError::Data
        | ExchangeError::NoFill => Failed::Unknown,
    }
}
/// Whether a reduce-only order of `size` closes a position of `position`
/// units: what would be left is less than one lot of the market.
fn closes_position(position: f64, size: f64, size_decimals: u32) -> bool {
    let lot = 10f64.powi(-(size_decimals as i32));
    // A remainder of one whole lot is a position, however the subtraction rounds.
    position - size < lot * (1. - 1e-6)
}
/// Resolved before any state changes.
fn order_ids() -> Result<OrderIds> {
    OrderIds::from_env().map_err(|_| Error::Unavailable)
}
/// Says, at most once a minute, that orders are being refused because the
/// store is not armed.
static UNARMED: crate::state::armed::Notice = crate::state::armed::Notice::new();
/// The command id of the global stop, while one is in force.
async fn stop_in_force(s: &Platform) -> Result<Option<String>> {
    let stop = s.core.store.get("killswitch:global").await?;
    Ok(stop
        .filter(|stop| stop["killed"] == true)
        .and_then(|stop| stop["commandId"].as_str().map(str::to_owned)))
}
/// Places one order for a member. `closing` is the close route: the member's
/// whole position in one coin. It and every other order that can only reduce
/// a position are let through during a global stop.
async fn place(
    s: Platform,
    id: String,
    h: HeaderMap,
    b: Manual,
    ids: OrderIds,
    closing: bool,
) -> Result<Value> {
    // Taking exposure off waits for an account that is busy; adding it does not.
    let wait = if b.reduce_only {
        super::ACCOUNT_WAIT
    } else {
        std::time::Duration::ZERO
    };
    // A submission and its journal finish even if the browser disconnects.
    let (store, account) = (s.core.store.clone(), id.clone());
    super::account_task(store, &account, wait, async move {let (s, id, h, b) = (&s, id.as_str(), &h, &b);let u=s.db.user(id).await?.ok_or(Error::NotFound)?;let cancel=CancellationToken::new();let c=client(s,&u,cancel.clone()).await?;
  // A global stop holds back every order of an ordinary client. A member
  // closing or reducing their own position takes exposure off, which is what
  // the stop is for, so that order goes out under the stop's own command: that
  // client can send reduce-only orders and nothing else, and only while this
  // stop lasts.
  let c=match if closing||b.reduce_only{stop_in_force(s).await?}else{None}{Some(command)=>c.for_emergency(command),None=>c};
  // An order that opens or adds waits until a stop the database holds is
  // back in Redis, where the checks below read it (`durable`).
  if !b.reduce_only{durable::restore_stop(s).await?;}
  let request_id=h.get("idempotency-key").and_then(|v|v.to_str().ok()).map(str::to_owned).unwrap_or_else(||uuid::Uuid::new_v4().to_string());if request_id.len()>100||!request_id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'){return Err(Error::Invalid)}
  let request_key=format!("manual-request:{id}:{request_id}");let fingerprint=json!({"coin":b.coin,"buy":b.is_buy,"size":b.size,"leverage":b.leverage,"reduceOnly":b.reduce_only});
  if let Some(saved)=s.core.store.get(&request_key).await?{if saved["request"]!=fingerprint{return Err(Error::Conflict)}
if saved["response"].is_object(){return Ok(saved["response"].clone())}return Err(Error::Conflict)}
  // An order that opens or adds goes out only while the service holds none
  // back: no global stop is in force, and the store carries its mark. A store
  // without it may have lost the stop, and with it the marks that keep the
  // bot off positions opened by hand (`state::armed`). The order's own record
  // was looked up just above, so this answers for the order, not only for
  // this request. Nothing has been read at the exchange, written or sent for
  // it yet: an order that is held back costs the exchange nothing, and an
  // exchange that cannot be read does not turn it into one that "may have
  // been placed". The member is told that it was not placed because new
  // positions are held back, and no more than that. A stop that cannot be
  // read is no hold. Nothing goes out on it either, as the client below would
  // find, and the member is told only that the order was not placed. Closing
  // and reducing never wait for any of this.
  if !b.reduce_only{match crate::state::hold(s.core.store.as_ref()).await{Ok(hold) if !hold.holds()=>{}Ok(hold)=>{if hold.unarmed{UNARMED.say()}return Err(Error::NewPositionsHeld)}Err(_)=>return Err(Error::OrderNotPlaced)}}
  let meta=c.metadata(&b.coin).await.map_err(|_|Error::Invalid)?;if !b.reduce_only&&b.leverage>meta.max_leverage{return Err(Error::Invalid)}
  let account=c.account().await.map_err(|_|Error::Unavailable)?;
  // The close route means the whole position as it is now. Its size was read
  // before this request waited for the account, and the bot may have added to
  // the position meanwhile: what is held now is what is closed.
  let held;
  let b=if closing{let pos=account.positions.iter().find(|p|p.coin==b.coin).ok_or(Error::NotFound)?;held=Manual{coin:b.coin.clone(),is_buy:!pos.side.buy(),size:pos.size,leverage:b.leverage,reduce_only:true};&held}else{b};
  let mut closes=false;
  if b.reduce_only{let pos=account.positions.iter().find(|p|p.coin==b.coin).ok_or(Error::NotFound)?;if b.is_buy==pos.side.buy()||b.size>pos.size+1e-9{return Err(Error::Invalid)}closes=closes_position(pos.size,b.size,meta.sz_decimals);}else{let price=c.price(&b.coin).await.map_err(|_|Error::Unavailable)?;if b.size*price/(b.leverage as f64)>account.available{return Err(Error::Invalid)}}
  // Save protection before the network side effect; ambiguous responses never
  // leave a potentially filled manual order exposed to bot rebalancing.
  let key=format!("manualcoins:{id}");let mut manual=s.core.store.get(&key).await?.unwrap_or(json!({}));let was_manual=manual.get(&b.coin).is_some();
  // The database keeps the marks too, and Redis may have lost this one.
  let was_manual=was_manual||s.db.has_mark(id,&b.coin).await?;
  // Closing a position the bot manages switches the coin off, so the bot does
  // not open it again. A partial reduction leaves the switch alone: with the
  // coin off, the bot would close the rest of the position on its next cycle.
  // Whether this request is what takes the coin away from the bot.
  let mut switched_off=false;
  // The mark goes to the database, then to Redis. If either does not take
  // it the order is not sent, and a mark this request recorded is taken back.
  if !b.reduce_only{s.db.record_mark(id,&b.coin).await?;manual[&b.coin]=true.into();if let Err(error)=s.core.store.put(&key,manual.clone(),0).await{if !was_manual{let _=s.db.remove_mark(id,&b.coin).await;}return Err(error.into())}}else if !was_manual&&closes{switched_off=settings::effective(&u,&settings::flags(s,id).await?).iter().any(|coin|coin==&b.coin);settings::set_flag(s,id,&b.coin,false).await?;}
  // The marker is this request's own only if the coin was not manual before.
  let marked=!b.reduce_only&&!was_manual;
  let cloid=ids.next();
  let journal=json!({"request":fingerprint,"cloid":cloid,"status":"pending"});
  let intent=OrderIntent{coin:b.coin.clone(),buy:b.is_buy,size:b.size,reduce_only:b.reduce_only,leverage:b.leverage,cloid};
  // Until the order itself is sent, a failure means there is no order.
  let execute=async{s.core.store.put(&request_key,journal.clone(),86400).await.map_err(|_|Failed::NotPlaced)?;if !b.reduce_only{c.ensure_funding().await.map_err(|_|Failed::NotPlaced)?;}c.execute(&intent).await.map_err(|error|failed(&error))};
  let fill=match tokio::time::timeout(std::time::Duration::from_secs(120),execute).await{Ok(Ok(fill))=>fill,outcome=>{cancel.cancel();
   // An order that was certainly not placed leaves no position to protect:
   // the marker this request added is taken back, or the coin would stay
   // manual with nothing the member could close to clear it. After a timeout
   // or an unknown outcome there may be a fill, and the marker stays. A mark
   // leaves the database first, here and after a close below: a failure in
   // between leaves it in Redis, where it only keeps the bot off the coin.
   if matches!(outcome,Ok(Err(Failed::NotPlaced))){
    if marked{s.db.remove_mark(id,&b.coin).await?;manual.as_object_mut().ok_or(Error::Unavailable)?.remove(&b.coin);s.core.store.put(&key,manual,0).await?;}
    // The close that took the coin from the bot did not happen. The bot gets
    // the coin back: left switched off, it would close the position itself
    // on its next cycle, after the member was told that nothing changed.
    if switched_off{settings::set_flag(s,id,&b.coin,true).await?;}
    // Nothing was placed, so the attempt is over and the member is told so
    // rather than left to wonder. Its key is given back: the same request
    // sent again is a new attempt, not a question about this one.
    let _=s.core.store.delete(&request_key).await;
    // What stopped an order that opens or adds may be a hold that began
    // while it waited its turn. The member is told so, as they would have
    // been a moment later.
    let held_back=!b.reduce_only&&crate::state::hold(s.core.store.as_ref()).await.is_ok_and(|hold|hold.holds());
    return Err(if held_back{Error::NewPositionsHeld}else{Error::OrderNotPlaced})}
   return Err(Error::Unavailable)}};
  let response=json!({"success":true,"coin":b.coin,"side":if b.is_buy{"LONG"}else{"SHORT"},"size":b.size,"avgPrice":fill.price,"filledSize":fill.size,"orderId":fill.order_id});
  let mut journal=journal;journal["status"]="executed".into();journal["response"]=response.clone();s.core.store.put(&request_key,journal,86400).await?;
  if b.reduce_only&&was_manual{let after=c.account().await.map_err(|_|Error::Unavailable)?;if !after.positions.iter().any(|p|p.coin==b.coin){s.db.remove_mark(id,&b.coin).await?;manual.as_object_mut().ok_or(Error::Unavailable)?.remove(&b.coin);s.core.store.put(&key,manual,0).await?;}}
  Ok(response)
 }).await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Close {
    coin: String,
}
async fn close(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Close>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    // Every close reads the whole account at the exchange before anything else.
    s.core
        .auth
        .scoped_quota("close-position", &id, CLOSE_REQUESTS_PER_MINUTE)?;
    live_gate()?;
    let closed = close_position(s, id, h, b.coin, order_ids()?).await?;
    Ok(Json(closed))
}
/// Closes one member may ask for in a minute. Each takes a confirmation and a
/// reload of the page, so a person closing every position by hand stays far
/// below it.
const CLOSE_REQUESTS_PER_MINUTE: u32 = 20;
/// Closes the member's whole position in `coin` at market.
async fn close_position(
    s: Platform,
    id: String,
    h: HeaderMap,
    coin: String,
    ids: OrderIds,
) -> Result<Value> {
    if !valid_coin(&coin) {
        return Err(Error::Invalid);
    }
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    let account = s
        .core
        .info
        .snapshot(
            u.text("wallet_address")
                .parse()
                .map_err(|_| Error::Invalid)?,
        )
        .await
        .map_err(|_| Error::Unavailable)?;
    let position = account
        .positions
        .iter()
        .find(|p| p.coin == coin)
        .ok_or(Error::NotFound)?;
    let order = Manual {
        coin,
        is_buy: !position.side.buy(),
        size: position.size,
        leverage: whole_leverage(position.leverage),
        reduce_only: true,
    };
    place(s, id, h, order, ids, true).await
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Transfer {
    amount: f64,
    to_perp: bool,
}
async fn transfer(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Transfer>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    if !b.amount.is_finite() || b.amount <= 0. {
        return Err(Error::Invalid);
    }
    live_gate()?;
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    super::account_task(s.core.store.clone(), &id, super::ACCOUNT_WAIT, async move {
        let c = client(&s, &u, CancellationToken::new()).await?;
        c.transfer(b.amount, b.to_perp)
            .await
            .map_err(|_| Error::Unavailable)?;
        let summary = super::activity::balance_summary(&s, &u).await?;
        Ok(Json(summary))
    })
    .await
}
