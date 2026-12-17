//! Account settings use the existing columns and Redis keys. No startup writes.
use super::{Error, Platform, Result, User, refused};
use crate::{
    exchange::Binding,
    model::valid_coin,
    security::strict,
    signing::{LocalSigner, Signer},
    state,
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use ethers_core::types::Address;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/trading-config/set-key", post(set_key))
        .route("/api/trading-config/set-wallet", post(set_wallet))
        .route("/api/trading-config/enable", post(enable))
        .route("/api/trading-config/disable", post(disable))
        .route("/api/trading-config/clear-key", post(clear_key))
        .route("/api/trading-config/status", get(status))
        .route(
            "/api/trading-config/ignore-personal-luck",
            post(ignore_luck),
        )
        .route("/api/trading-config/toggle-coin", post(toggle))
        .route("/api/bot-internal/signal/update", post(signal_update))
        .route("/api/bot-internal/personal-luck", post(personal_luck))
        .route("/api/bot-internal/reset-daily-loss", post(reset_daily_loss))
}
pub async fn flags(s: &Platform, id: &str) -> Result<BTreeMap<String, bool>> {
    Ok(
        state::read(s.core.store.as_ref(), &format!("signalenabled:{id}"))
            .await?
            .unwrap_or_default(),
    )
}
pub fn effective(u: &User, f: &BTreeMap<String, bool>) -> Vec<String> {
    let mut coins: BTreeSet<_> = u.enabled().into_iter().collect();
    for (c, en) in f {
        if *en {
            coins.insert(c.clone());
        } else {
            coins.remove(c);
        }
    }
    coins.into_iter().collect()
}
pub async fn set_flag(s: &Platform, id: &str, coin: &str, enabled: bool) -> Result<Vec<String>> {
    // A share without a market has signals only: there is nothing to switch on.
    if !valid_coin(coin) || (enabled && !s.core.info.tradable(coin)) {
        return Err(Error::Invalid);
    }
    let lock = format!("settings:{id}");
    let owner = uuid::Uuid::new_v4().to_string();
    if !s.core.store.lease(&lock, &owner, 15000).await? {
        return Err(Error::Unavailable);
    }
    let result = async {
        let user = s.db.user(id).await?.ok_or(Error::NotFound)?;
        let mut flags = flags(s, id).await?;
        flags.insert(coin.into(), enabled);
        if flags.len() > 100 {
            return Err(Error::Invalid);
        }
        let coins = effective(&user, &flags);
        // Persist authoritative flags first. If PostgreSQL fails, retries reconcile
        // the denormalized list; an explicit OFF never disappears during a deploy.
        state::write(
            s.core.store.as_ref(),
            &format!("signalenabled:{id}"),
            &flags,
            0,
        )
        .await?;
        sqlx::query("UPDATE users SET bot_enabled_coins=$1 WHERE id=$2")
            .bind(&coins)
            .bind(id)
            .execute(&s.db.pool)
            .await?;
        Ok(coins)
    }
    .await;
    s.core.store.release(&lock, &owner).await?;
    result
}
/// Changes to a member's trading credentials per minute. Each may ask the
/// exchange about the key. The exchange itself is only asked a few times a
/// minute for all members together; past that a key is saved unchecked and
/// the worker checks it before trading.
const KEY_CHANGES_PER_MINUTE: u32 = 10;
/// How long a credential change waits for the exchange's word on a key. The
/// change holds the account while it waits, and the worker cannot work an
/// account that is held. No answer in this time is no answer.
const KEY_CHECK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// Asks the exchange about a key for at most `KEY_CHECK_TIMEOUT`.
async fn checked(lookup: impl std::future::Future<Output = Binding>) -> Binding {
    tokio::time::timeout(KEY_CHECK_TIMEOUT, lookup)
        .await
        .unwrap_or(Binding::Unknown)
}
/// Why a signing key is not accepted for a wallet, if it is not.
///
/// A key that trades another account (it is another account's agent, or an
/// account of its own) would have the bot read one account and trade another,
/// so it is always refused. A key the exchange does not know at all is
/// refused only while the member is entering it (`entering`): they are there
/// to approve it and save again, whereas a key saved long ago is left to the
/// exchange to reject order by order. A key the exchange could not be asked about is accepted:
/// the worker asks again before it trades.
fn key_refusal(binding: Binding, entering: bool) -> Option<Response> {
    match binding {
        Binding::Mismatch => Some(refused(
            StatusCode::CONFLICT,
            "KEY_WRONG_ACCOUNT",
            "This key trades a different Hyperliquid account than this wallet address. Check the wallet address, or create an API wallet from the account you want to trade.",
        )),
        Binding::NotAgent if entering => Some(refused(
            StatusCode::CONFLICT,
            "KEY_NOT_APPROVED",
            "Hyperliquid does not list this key as an API wallet. Approve it for your account on Hyperliquid, wait a minute and save it again.",
        )),
        Binding::Confirmed | Binding::NotAgent | Binding::Unknown => None,
    }
}
fn key_address(key: &secrecy::SecretString) -> Option<Address> {
    LocalSigner::new(key).ok().map(|signer| signer.address())
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KeyBody {
    api_key: secrecy::SecretString,
    wallet_address: String,
}
async fn set_key(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<KeyBody>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    s.core
        .auth
        .scoped_quota("trading-key", &id, KEY_CHANGES_PER_MINUTE)?;
    let wallet = b
        .wallet_address
        .parse::<Address>()
        .map_err(|_| Error::Invalid)?;
    let signer = key_address(&b.api_key).ok_or(Error::Invalid)?;
    // Nothing is stored for a key that would trade a different account.
    let binding = checked(s.core.info.binding_now(signer, wallet)).await;
    if let Some(refusal) = key_refusal(binding, true) {
        return Ok(refusal);
    }
    let encrypted = s
        .vault
        .encrypt(&b.api_key)
        .map_err(|_| Error::Unavailable)?;
    let result = sqlx::query("UPDATE users SET hl_key_cipher=$1,wallet_address=$2 WHERE id=$3")
        .bind(encrypted)
        .bind(&b.wallet_address)
        .bind(&id)
        .execute(&s.db.pool)
        .await?;
    if result.rows_affected() != 1 {
        return Err(Error::NotFound);
    }
    Ok(
        Json(json!({"success":true,"message":"API key and master wallet address stored securely"}))
            .into_response(),
    )
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WalletBody {
    wallet_address: String,
}
async fn set_wallet(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<WalletBody>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    s.core
        .auth
        .scoped_quota("trading-key", &id, KEY_CHANGES_PER_MINUTE)?;
    let wallet = b
        .wallet_address
        .parse::<Address>()
        .map_err(|_| Error::Invalid)?;
    // A saved key has to act for the wallet it is being pointed at.
    if let Some(key) = s.db.trading_key(&id, &s.vault).await? {
        let signer = key_address(&key).ok_or(Error::Unavailable)?;
        let binding = checked(s.core.info.binding_now(signer, wallet)).await;
        if let Some(refusal) = key_refusal(binding, false) {
            return Ok(refusal);
        }
    }
    let n = sqlx::query("UPDATE users SET wallet_address=$1 WHERE id=$2")
        .bind(&b.wallet_address)
        .bind(id)
        .execute(&s.db.pool)
        .await?
        .rows_affected();
    if n != 1 {
        return Err(Error::NotFound);
    }
    Ok(Json(
        json!({"success":true,"walletAddress":b.wallet_address,"message":"Master wallet address stored"}),
    )
    .into_response())
}
async fn enable(State(s): State<Platform>, h: HeaderMap) -> Result<Response> {
    let id = s.user_id(&h)?;
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    let wallet = u.text("wallet_address").parse::<Address>();
    if !u.has_key() && !u.privy_ready() {
        return Err(Error::Invalid);
    }
    let wallet = wallet.map_err(|_| Error::Invalid)?;
    // The bot is not switched on for a key known to trade another account.
    // What the exchange said when the key was saved is reused here.
    if !u.privy_ready()
        && let Some(key) = s.db.trading_key(&id, &s.vault).await?
    {
        let signer = key_address(&key).ok_or(Error::Unavailable)?;
        let binding = checked(s.core.info.binding(signer, wallet)).await;
        if let Some(refusal) = key_refusal(binding, false) {
            return Ok(refusal);
        }
    }
    sqlx::query("UPDATE users SET trading_bot_enabled=true WHERE id=$1")
        .bind(id)
        .execute(&s.db.pool)
        .await?;
    Ok(Json(json!({"success":true,"message":"Trading bot enabled"})).into_response())
}
async fn disable(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    sqlx::query("UPDATE users SET trading_bot_enabled=false WHERE id=$1")
        .bind(id)
        .execute(&s.db.pool)
        .await?;
    Ok(Json(
        json!({"success":true,"message":"Trading bot disabled"}),
    ))
}
async fn clear_key(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    sqlx::query("UPDATE users SET trading_bot_enabled=false,hl_key_cipher=NULL WHERE id=$1")
        .bind(id)
        .execute(&s.db.pool)
        .await?;
    Ok(Json(json!({"success":true,"message":"API key cleared"})))
}
/// What a member is told about new positions, as one of three fixed words.
///
/// `held`: the service is holding back every order that opens or adds, the
/// bot's and a member's own (`state::hold`). Positions can still be closed.
/// Which of the two things holds them back is not said, and neither is a
/// command, a time or anything else an operator sees in `bot-status`.
///
/// `unknown`: the stop could not be read. The route still answers, because
/// the page needs the rest to offer the member their own switch. It does not
/// say `allowed`: nothing is opened while the stop cannot be read, and the
/// page would call that trading. It does not say `held` either: `held`
/// promises that positions can still be closed, and on such a store a close
/// fails too. The page then claims neither.
fn new_positions(hold: &state::Result<state::Hold>) -> &'static str {
    match hold {
        Ok(hold) if hold.holds() => "held",
        Ok(_) => "allowed",
        Err(_) => "unknown",
    }
}
async fn status(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let u = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    // Read beside the member's switches, so the route waits on the store no
    // more often than it did.
    let (flags, hold) = tokio::join!(flags(&s, &id), state::hold(s.core.store.as_ref()));
    let flags = flags?;
    let address = if u.privy_ready() {
        Some(u.text("privy_agent_address").to_owned())
    } else {
        match s.db.trading_key(&id, &s.vault).await? {
            Some(key) => Some(format!(
                "{:#x}",
                LocalSigner::new(&key)
                    .map_err(|_| Error::Unavailable)?
                    .address()
            )),
            None => None,
        }
    };
    Ok(Json(
        json!({"success":true,"hasApiKey":u.has_key()||u.privy_ready(),"privyAgent":if u.privy_ready(){Some(u.text("privy_agent_address"))}else{None},"botEnabled":u.yes("trading_bot_enabled"),"enabledCoins":effective(&u,&flags),"apiWalletAddress":address,"masterWalletAddress":u.data["wallet_address"],"ignorePersonalLuck":u.yes("ignore_personal_luck"),"newPositions":new_positions(&hold)}),
    ))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ignore {
    ignore: bool,
}
async fn ignore_luck(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Ignore>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    sqlx::query("UPDATE users SET ignore_personal_luck=$1 WHERE id=$2")
        .bind(b.ignore)
        .bind(id)
        .execute(&s.db.pool)
        .await?;
    Ok(Json(json!({"success":true,"ignorePersonalLuck":b.ignore})))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Toggle {
    coin: String,
    enabled: bool,
}
async fn toggle(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Toggle>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    let coin = b.coin.to_uppercase();
    let coins = set_flag(&s, &id, &coin, b.enabled).await?;
    Ok(Json(json!({"success":true,"enabledCoins":coins})))
}
/// A member's choice for one coin, and nothing else: an action or a
/// confidence from a browser was never authoritative and is not accepted.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SignalChoice {
    user_id: Option<String>,
    coin: Option<String>,
    enabled: Option<bool>,
}
async fn signal_update(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<SignalChoice>,
) -> Result<Json<Value>> {
    let id = s.principal(&h)?.user(b.user_id.as_deref())?;
    let coin = b.coin.ok_or(Error::Invalid)?.to_uppercase();
    if !valid_coin(&coin) {
        return Err(Error::Invalid);
    }
    if let Some(enabled) = b.enabled {
        set_flag(&s, &id, &coin, enabled).await?;
    }
    Ok(Json(json!({"success":true})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Enabled {
    enabled: bool,
}
async fn personal_luck(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Enabled>,
) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    s.core
        .store
        .put(
            &format!("personalluck:{id}"),
            json!({"enabled":b.enabled}),
            0,
        )
        .await?;
    Ok(Json(json!({"success":true,"enabled":b.enabled})))
}
async fn reset_daily_loss(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    let id = s.user_id(&h)?;
    s.core.store.delete(&format!("dailyloss:{id}")).await?;
    Ok(Json(
        json!({"success":true,"message":"Daily-loss pause cleared; bot resumes on its next poll"}),
    ))
}

#[cfg(test)]
mod key_tests {
    use super::*;
    use http_body_util::BodyExt;

    async fn code(refusal: Option<Response>) -> Option<(StatusCode, String)> {
        let response = refusal?;
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["success"], false);
        assert!(body["error"].as_str().is_some_and(|text| !text.is_empty()));
        Some((status, body["code"].as_str().unwrap().to_owned()))
    }

    #[tokio::test]
    async fn only_a_key_that_trades_elsewhere_or_a_new_key_nobody_approved_is_refused() {
        let wrong = Some((StatusCode::CONFLICT, "KEY_WRONG_ACCOUNT".to_owned()));
        let unapproved = Some((StatusCode::CONFLICT, "KEY_NOT_APPROVED".to_owned()));
        for (binding, entering, expected) in [
            (Binding::Confirmed, true, None),
            (Binding::Confirmed, false, None),
            // Proven to trade another account: refused whenever it is seen.
            (Binding::Mismatch, true, wrong.clone()),
            (Binding::Mismatch, false, wrong),
            // Not approved by anyone: refused while it is being entered only.
            (Binding::NotAgent, true, unapproved),
            (Binding::NotAgent, false, None),
            // The exchange could not be asked: the worker asks before trading.
            (Binding::Unknown, true, None),
            (Binding::Unknown, false, None),
        ] {
            assert_eq!(
                code(key_refusal(binding, entering)).await,
                expected,
                "{binding:?} {entering}"
            );
        }
    }
}

/// What `GET /api/trading-config/status` tells a member about new positions,
/// through the real router, for every state the stop and the mark can be in.
#[cfg(test)]
mod status_tests {
    use super::*;
    use crate::{
        platform::{
            Database,
            tests::{call, database, drop_database, platform_on},
        },
        state::{MemoryStore, Store, Unreadable, armed},
    };
    use std::sync::Arc;

    const STOP: &str = "killswitch:global";
    const PATH: &str = "/api/trading-config/status";
    /// A stop as the operator route writes it. Nothing of it may be shown.
    fn stop() -> Value {
        json!({"killed":true,"commandId":"c0ffee-command","includeManual":true,"at":"2026-11-26T10:00:00Z"})
    }
    /// A member whose bot is on, with a trading key of their own.
    async fn member() -> Option<Database> {
        let db = database().await?;
        let (s, _) = platform_on(db.clone());
        let key: secrecy::SecretString = "01".repeat(32).into();
        let wallet = format!("{:#x}", LocalSigner::new(&key).unwrap().address());
        sqlx::query("INSERT INTO users(id,email,password_hash,hl_key_cipher,wallet_address,trading_bot_enabled,bot_enabled_coins) VALUES('member','member@example.test','x',$1,$2,true,ARRAY['BTC','ETH'])")
            .bind(s.vault.encrypt(&key).unwrap())
            .bind(wallet)
            .execute(&db.pool)
            .await
            .unwrap();
        Some(db)
    }
    /// The member's status as the page reads it, with the service on `store`.
    async fn asked(db: &Database, store: Arc<dyn Store>) -> (StatusCode, Value) {
        let (mut s, _) = platform_on(db.clone());
        s.core.store = store;
        let session = s.core.auth.issue_session("member", "member@example.test");
        let bearer = format!("Bearer {}", session.unwrap());
        let app = crate::platform::router(s);
        call(&app, "GET", PATH, ("authorization", &bearer), Value::Null).await
    }
    /// The word about new positions, from an answer that is otherwise whole.
    fn word(answer: &(StatusCode, Value)) -> &str {
        let (status, body) = answer;
        assert_eq!(*status, StatusCode::OK, "{body}");
        assert_eq!(body["success"], true);
        // The member's own part is there whatever is held back.
        assert_eq!(body["hasApiKey"], true);
        assert_eq!(body["botEnabled"], true);
        assert_eq!(body["enabledCoins"], json!(["BTC", "ETH"]));
        body["newPositions"].as_str().unwrap()
    }

    #[tokio::test]
    async fn the_status_says_held_during_a_stop_and_on_a_store_without_its_mark() {
        let Some(db) = member().await else {
            return;
        };
        // A healthy store: nothing holds new positions back.
        let store = Arc::new(MemoryStore::default());
        assert_eq!(word(&asked(&db, store.clone()).await), "allowed");
        // A global stop is in force.
        store.put(STOP, stop(), 0).await.unwrap();
        assert_eq!(word(&asked(&db, store.clone()).await), "held");
        // The stop is reset.
        store.delete(STOP).await.unwrap();
        assert_eq!(word(&asked(&db, store.clone()).await), "allowed");
        // A stop that was pressed and is no longer in force.
        store.put(STOP, json!({"killed":false}), 0).await.unwrap();
        assert_eq!(word(&asked(&db, store.clone()).await), "allowed");
        // The store does not carry its mark: it may have lost a stop.
        store.delete(armed::KEY).await.unwrap();
        assert_eq!(word(&asked(&db, store.clone()).await), "held");
        // Both at once.
        store.put(STOP, stop(), 0).await.unwrap();
        assert_eq!(word(&asked(&db, store.clone()).await), "held");
        // An operator arms the store and resets the stop.
        armed::arm(store.as_ref(), chrono::Utc::now())
            .await
            .unwrap();
        assert_eq!(word(&asked(&db, store.clone()).await), "held");
        store.delete(STOP).await.unwrap();
        assert_eq!(word(&asked(&db, store.clone()).await), "allowed");
        // A store that came back empty says so from its first read.
        let empty = Arc::new(MemoryStore::empty());
        assert_eq!(word(&asked(&db, empty).await), "held");
        drop_database(db).await;
    }

    /// The member learns that new positions are held back and nothing else:
    /// the answer has the fields it always had and one word more, and no part
    /// of the stop or the mark is in it, whichever of them holds.
    #[tokio::test]
    async fn the_status_gives_one_word_and_nothing_of_the_stop_or_the_mark() {
        let Some(db) = member().await else {
            return;
        };
        let stopped = Arc::new(MemoryStore::default());
        stopped.put(STOP, stop(), 0).await.unwrap();
        let unarmed = Arc::new(MemoryStore::empty());
        let mut answers = Vec::new();
        for store in [stopped, unarmed, Arc::new(MemoryStore::default())] {
            let (status, body) = asked(&db, store).await;
            assert_eq!(status, StatusCode::OK);
            let mut fields: Vec<&str> = body
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            fields.sort_unstable();
            assert_eq!(
                fields,
                [
                    "apiWalletAddress",
                    "botEnabled",
                    "enabledCoins",
                    "hasApiKey",
                    "ignorePersonalLuck",
                    "masterWalletAddress",
                    "newPositions",
                    "privyAgent",
                    "success"
                ]
            );
            let text = body.to_string();
            for private in [
                "c0ffee",
                "commandId",
                "includeManual",
                "killed",
                "2026-11-26",
                "armed",
                "store",
                "isKilled",
            ] {
                assert!(!text.contains(private), "{private} in {text}");
            }
            answers.push(body["newPositions"].clone());
        }
        // A stop and a missing mark read the same to a member.
        assert_eq!(answers, ["held", "held", "allowed"]);
        drop_database(db).await;
    }

    /// A store read that fails does not fail the route. A mark that cannot be
    /// read is a missing one, as everywhere. A stop that cannot be read is
    /// answered as `unknown`: neither that positions are being opened, nor
    /// that only new ones are held back.
    #[tokio::test]
    async fn a_stop_that_cannot_be_read_is_answered_as_unknown_and_the_rest_as_always() {
        let Some(db) = member().await else {
            return;
        };
        let on = |inner: MemoryStore, keys: &'static [&'static str]| -> Arc<dyn Store> {
            Arc::new(Unreadable { inner, keys })
        };
        let armed_store = MemoryStore::default;
        assert_eq!(
            word(&asked(&db, on(armed_store(), &[armed::KEY])).await),
            "held"
        );
        assert_eq!(
            word(&asked(&db, on(armed_store(), &[STOP])).await),
            "unknown"
        );
        assert_eq!(
            word(&asked(&db, on(armed_store(), &[STOP, armed::KEY])).await),
            "unknown"
        );
        // A store that lost its state and whose stop cannot be read.
        assert_eq!(
            word(&asked(&db, on(MemoryStore::empty(), &[STOP])).await),
            "unknown"
        );
        // A stop in force beside a mark that cannot be read is a stop.
        let stopped = armed_store();
        stopped.put(STOP, stop(), 0).await.unwrap();
        assert_eq!(word(&asked(&db, on(stopped, &[armed::KEY])).await), "held");
        // The member's own switches are another matter, and were before: the
        // route cannot say which coins the bot trades without them.
        let (status, _) = asked(&db, on(armed_store(), &["signalenabled:member"])).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        drop_database(db).await;
    }

    /// What an operator sees stays the operator's: a member's session reads
    /// nothing from `bot-status`, held back or not.
    #[tokio::test]
    async fn a_member_still_reads_nothing_from_the_operator_status() {
        let Some(db) = member().await else {
            return;
        };
        let (s, store) = platform_on(db.clone());
        store.put(STOP, stop(), 0).await.unwrap();
        let session = s.core.auth.issue_session("member", "member@example.test");
        let bearer = format!("Bearer {}", session.unwrap());
        let app = crate::platform::router(s);
        let path = "/api/bot-internal/bot-status";
        let (status, body) = call(&app, "GET", path, ("authorization", &bearer), Value::Null).await;
        assert!(
            status == StatusCode::FORBIDDEN || status == StatusCode::UNAUTHORIZED,
            "{status}"
        );
        let text = body.to_string();
        for private in ["storeArmed", "isKilled", "commandId", "c0ffee"] {
            assert!(!text.contains(private), "{private} in {text}");
        }
        drop_database(db).await;
    }

    #[test]
    fn the_word_is_one_of_three() {
        use crate::state::{Hold, StateError};
        let hold = |stopped, unarmed| Ok(Hold { stopped, unarmed });
        assert_eq!(new_positions(&hold(false, false)), "allowed");
        assert_eq!(new_positions(&hold(true, false)), "held");
        assert_eq!(new_positions(&hold(false, true)), "held");
        assert_eq!(new_positions(&hold(true, true)), "held");
        assert_eq!(new_positions(&Err(StateError)), "unknown");
    }
}
