//! Operator controls never accept credentials in query strings. Emergency work
//! is persisted and executed only by the leased worker, using reduce-only orders.
use super::{Error, Platform, Result, durable};
use crate::security::strict;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/bot-internal/emergency-kill", post(kill))
        .route("/api/bot-internal/reset-kill-switch", post(reset))
        .route("/api/bot-internal/arm-store", post(arm))
        .route("/api/bot-internal/bot-status", get(status))
        .route("/api/bot-internal/reconcile-positions", post(reconcile))
        .route("/api/bot-internal/debug-trades", get(debug_trades))
        .route("/api/trading-config/debug-bot-users", get(users))
        .route(
            "/api/trading-config/debug-privy-wallets",
            get(privy_wallets),
        )
        .route("/api/trading-config/unify-account", post(unify))
        .route("/api/signals/update", post(feed_update))
        .route("/api/signals/latest", get(feed))
}
pub fn operator(h: &HeaderMap) -> Result<()> {
    let expected = std::env::var("OPERATOR_API_KEY").map_err(|_| Error::Forbidden)?;
    let provided = h
        .get("x-operator-key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if expected.len() < 32
        || h.get_all("x-operator-key").iter().count() != 1
        || !bool::from(
            Sha256::digest(expected.as_bytes()).ct_eq(&Sha256::digest(provided.as_bytes())),
        )
    {
        return Err(Error::Forbidden);
    }
    Ok(())
}
pub fn operator_path(path: &str) -> bool {
    matches!(
        path,
        "/api/trading-config/debug-bot-users"
            | "/api/trading-config/debug-privy-wallets"
            | "/api/trading-config/unify-account"
    )
}
fn bot(s: &Platform, h: &HeaderMap) -> Result<()> {
    s.principal(h)?.bot_only()?;
    Ok(())
}
/// Whether an emergency stop asks to close positions members opened by hand
/// too: only a boolean `includeManual` in a JSON object says so. The stop is
/// sent by hand, in an emergency, so any other body, or none, is a stop that
/// leaves those positions alone, never a refusal.
fn includes_manual(body: &[u8]) -> bool {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|body| body["includeManual"].as_bool())
        .unwrap_or(false)
}
async fn kill(
    State(s): State<Platform>,
    h: HeaderMap,
    body: axum::body::Bytes,
) -> Result<(StatusCode, Json<Value>)> {
    // The caller first: only the worker's credential stops trading.
    bot(&s, &h)?;
    let include_manual = includes_manual(&body);
    // The database, then Redis (`durable::press_stop`). A Redis that does not
    // answer cannot stop the worker yet, but the stop is recorded and put
    // into Redis before the worker is next handed its accounts.
    let pressed = durable::press_stop(&s, include_manual).await?;
    if !pressed.in_store {
        tracing::error!(
            target: "astradia::operations",
            error_code = "stop_not_in_store",
            "A global stop was recorded in the database but Redis did not take it; no account is handed to the worker until it does"
        );
        return Ok((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(
                json!({"success":false,"status":"recorded","commandId":pressed.command_id,"durable":true,"error":"The stop is recorded but not in force yet: Redis did not take it. No account is handed to the worker until it does. Press the stop again to try now"}),
            ),
        ));
    }
    if !pressed.durable {
        tracing::error!(
            target: "astradia::operations",
            error_code = "stop_not_durable",
            "A global stop is in force in Redis but the database did not record it; it is recorded once the database answers"
        );
    }
    let message = if pressed.already {
        "Trading remains stopped; inspect bot-status for closure progress"
    } else {
        "Trading stopped; position closure queued for the worker"
    };
    Ok((
        StatusCode::ACCEPTED,
        Json(
            json!({"success":true,"status":"queued","commandId":pressed.command_id,"durable":pressed.durable,"message":message}),
        ),
    ))
}
async fn reset(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    bot(&s, &h)?;
    let owner = uuid::Uuid::new_v4().to_string();
    if !durable::stop_lock(s.core.store.as_ref(), &owner).await? {
        return Err(Error::Conflict);
    }
    let result = durable::reset_stop(&s).await;
    s.core.store.release(durable::STOP_LOCK, &owner).await?;
    result?;
    Ok(Json(
        json!({"success":true,"message":"Kill switch reset; pending orders still require reconciliation"}),
    ))
}
/// Arms the store: from here on its missing stops count as "not stopped" and
/// both services may add risk again (`state::armed`).
///
/// Sent by hand, like the stop and its reset, with the same credential: once
/// when this check is first deployed, and again whenever the store came back
/// without its mark and someone has looked at what it lost. Nothing here
/// checks the store for them. A stop that is in force stays in force; the
/// answer says whether one is, so that whoever arms sees what trading will
/// resume under. Arming a store that is armed changes nothing.
///
/// Two operators arming at once are kept apart by a lock of its own, not the
/// stop's: an arm in flight must never make an emergency stop wait.
async fn arm(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    bot(&s, &h)?;
    let owner = uuid::Uuid::new_v4().to_string();
    if !s.core.store.lease("arm-command", &owner, 15000).await? {
        return Err(Error::Conflict);
    }
    let result = async {
        let store = s.core.store.as_ref();
        let (mark, new) = crate::state::armed::arm(store, chrono::Utc::now()).await?;
        let stop = store.get(durable::STOP_KEY).await?.unwrap_or(Value::Null);
        // A stop Redis lost and the database holds is in force from the
        // worker's next poll on, before anything is opened.
        let stopped = durable::killed(&stop) || durable::stop_to_restore(&s, &stop).await;
        if new {
            tracing::info!(
                target: "astradia::operations",
                stopped,
                "The store was armed by an operator; both services may add risk again"
            );
        }
        let message = match (new, stopped) {
            (true, false) => "Store armed; the worker opens positions again from its next poll",
            (false, false) => "Store was armed already; nothing changed",
            (_, true) => {
                "Store armed; the global stop is still in force, and trading resumes only when it is reset"
            }
        };
        Ok(Json(
            json!({"success":true,"armed":true,"armedAt":mark["at"],"alreadyArmed":!new,"isKilled":stopped,"message":message}),
        ))
    }
    .await;
    s.core.store.release("arm-command", &owner).await?;
    result
}
async fn status(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    if operator(&h).is_err() {
        bot(&s, &h)?;
    }
    let worker = s
        .core
        .store
        .get("rust-worker-status")
        .await?
        .unwrap_or(Value::Null);
    let kill = s
        .core
        .store
        .get("killswitch:global")
        .await?
        .unwrap_or(Value::Null);
    let heartbeat = s
        .core
        .store
        .get("rust-worker-heartbeat")
        .await?
        .unwrap_or(Value::Null);
    // Without its mark the store may have lost a stop: nothing is opened or
    // increased then, so the bot is not reported as running. A mark that
    // cannot be read is shown as a missing one: the store is not armed
    // either way, and this is where an operator looks before arming it.
    let mark = s.core.store.get(crate::state::armed::KEY).await;
    let mark = mark.unwrap_or(None);
    let armed = crate::state::armed::marked(mark.as_ref());
    let armed_at = mark.filter(|_| armed).map(|mark| mark["at"].clone());
    let alive = worker_alive(chrono::Utc::now().timestamp_millis(), &heartbeat, &worker);
    // Nor while the database holds a stop Redis lost: it is back before the
    // worker is next handed its accounts.
    let restoring = durable::stop_to_restore(&s, &kill).await;
    Ok(Json(
        json!({"success":true,"status":{"initialized":alive,"running":alive&&kill["killed"]!=true&&armed&&!restoring,"isKilled":kill["killed"]==true,"storeArmed":armed,"storeArmedAt":armed_at,"activeUsers":worker["activeUsers"],"runtime":"rust","heartbeat":worker["heartbeat"],"emergency":worker["emergency"]},"commandId":kill["commandId"]}),
    ))
}
/// The heartbeat marks the worker's last completed cycle. The worker publishes
/// how long a cycle may take before it counts as stalled; a worker from before
/// that change wrote the heartbeat on a short fixed interval instead.
fn worker_alive(now: i64, heartbeat: &Value, worker: &Value) -> bool {
    let stale_after = worker["staleAfterMs"]
        .as_i64()
        .filter(|ms| *ms > 0)
        .unwrap_or(90000);
    // The heartbeat is read back from the store: a value far in the past must
    // read as stale, not overflow.
    now.saturating_sub(heartbeat.as_i64().unwrap_or(0)) < stale_after
}
async fn users(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    operator(&h)?;
    let users=s.db.active().await?.into_iter().map(|u|json!({"userId":u.id(),"enabled":u.yes("trading_bot_enabled"),"walletAddress":u.text("wallet_address"),"hasApiKey":u.has_key(),"privyReady":u.privy_ready(),"enabledCoins":u.enabled()})).collect::<Vec<_>>();
    Ok(Json(
        json!({"success":true,"users":users,"count":users.len()}),
    ))
}
async fn debug_trades(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    bot(&s, &h)?;
    let mut out = Vec::new();
    for u in s.db.active().await? {
        out.push(json!({"userId":u.id(),"trades":s.core.store.get(&format!("native-trades:{}",u.id())).await?.unwrap_or(json!([])),"positions":s.core.store.get(&format!("native-positions:{}",u.id())).await?.unwrap_or(json!([]))}));
    }
    Ok(Json(json!({"success":true,"users":out})))
}
async fn reconcile(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    bot(&s, &h)?;
    let mut count = 0;
    for u in s.db.active().await? {
        let address = u
            .text("wallet_address")
            .parse()
            .map_err(|_| Error::Invalid)?;
        let account = s
            .core
            .info
            .snapshot(address)
            .await
            .map_err(|_| Error::Unavailable)?;
        crate::state::write(
            s.core.store.as_ref(),
            &format!("native-positions:{}", u.id()),
            &account.positions,
            0,
        )
        .await?;
        count += 1;
    }
    Ok(Json(json!({"success":true,"reconciled":count})))
}
async fn privy_wallets(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    operator(&h)?;
    let app = std::env::var("PRIVY_APP_ID").map_err(|_| Error::Unavailable)?;
    let secret = crate::runtime::secret("PRIVY_APP_SECRET").map_err(|_| Error::Unavailable)?;
    use secrecy::ExposeSecret;
    let mut out = Vec::new();
    for u in s.db.active().await? {
        let id = u.text("privy_agent_wallet_id");
        if id.is_empty() {
            continue;
        }
        let mut url = reqwest::Url::parse("https://api.privy.io/v1/wallets/")
            .map_err(|_| Error::Unavailable)?;
        url.path_segments_mut()
            .map_err(|_| Error::Unavailable)?
            .push(id);
        let response = s
            .http
            .get(url)
            .basic_auth(&app, Some(secret.expose_secret()))
            .header("privy-app-id", &app)
            .send()
            .await
            .map_err(|_| Error::Unavailable)?;
        if !response.status().is_success() {
            return Err(Error::Unavailable);
        }
        let wallet = crate::exchange::bounded_json(response, 65536)
            .await
            .map_err(|_| Error::Unavailable)?;
        out.push(json!({"userId":u.id(),"address":wallet["address"],"matchesMaster":wallet["address"].as_str().is_some_and(|a|a.eq_ignore_ascii_case(u.text("wallet_address")))}));
    }
    Ok(Json(json!({"success":true,"wallets":out})))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UserQuery {
    user_id: String,
}
async fn unify(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Query(q): strict::Query<UserQuery>,
) -> Result<Json<Value>> {
    operator(&h)?;
    super::wallet::live_gate()?;
    let (store, account) = (s.core.store.clone(), q.user_id.clone());
    super::account_task(store, &account, std::time::Duration::ZERO, async move {
        let u = s.db.user(&q.user_id).await?.ok_or(Error::NotFound)?;
        let client =
            super::wallet::client(&s, &u, tokio_util::sync::CancellationToken::new()).await?;
        client
            .unify_account()
            .await
            .map_err(|_| Error::Unavailable)?;
        Ok(Json(json!({"success":true,"abstraction":"unifiedAccount"})))
    })
    .await
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FeedEntry {
    coin: Option<String>,
    action: Option<String>,
    confidence: Option<f64>,
    leverage: Option<f64>,
    #[serde(default)]
    enabled: bool,
}
async fn feed_update(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<FeedEntry>,
) -> Result<Json<Value>> {
    bot(&s, &h)?;
    let coin = b
        .coin
        .as_deref()
        .filter(|c| crate::model::valid_coin(c))
        .ok_or(Error::Invalid)?;
    let action = b
        .action
        .as_deref()
        .filter(|a| a.len() <= 100)
        .ok_or(Error::Invalid)?;
    let confidence = b.confidence.unwrap_or(0.);
    let leverage = b.leverage.unwrap_or(1.);
    if !(0.0..=100.).contains(&confidence) || !(1.0..=100.).contains(&leverage) {
        return Err(Error::Invalid);
    }
    let lock = "legacy-feed";
    let owner = uuid::Uuid::new_v4().to_string();
    if !s.core.store.lease(lock, &owner, 15000).await? {
        return Err(Error::Conflict);
    }
    let result=async{let mut data=s.core.store.get(lock).await?.unwrap_or(json!({}));if data.as_object().is_none_or(|o|o.len()>=100&&!o.contains_key(coin)){return Err(Error::Invalid)}data[coin]=json!({"coin":coin,"action":action,"confidence":confidence,"leverage":leverage,"enabled":b.enabled,"timestamp":chrono::Utc::now().timestamp_millis()});s.core.store.put(lock,data,0).await?;Ok(Json(json!({"success":true})))}.await;
    s.core.store.release(lock, &owner).await?;
    result
}
async fn feed(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    bot(&s, &h)?;
    let data = s.core.store.get("legacy-feed").await?.unwrap_or(json!({}));
    let signals = data
        .as_object()
        .ok_or(Error::Unavailable)?
        .values()
        .filter(|v| v["enabled"] == true)
        .cloned()
        .collect::<Vec<_>>();
    Ok(Json(json!({"signals":signals,"count":signals.len()})))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The emergency stop is sent by hand: the caller is checked first, and
    /// then any body, or none, stops trading. Only a boolean `includeManual`
    /// asks for positions opened by hand to be closed too.
    #[tokio::test]
    async fn the_emergency_stop_checks_the_caller_first_and_reads_any_body() {
        use crate::{
            platform::tests::{BOT_SECRET, call, database, drop_database, platform_on},
            state::Store,
        };
        use tower::ServiceExt;
        // A paying member, so that only the route's own rule refuses them.
        let Some(db) = database().await else {
            return;
        };
        db.init_audio_briefings().await.unwrap();
        sqlx::query("INSERT INTO users(id,email,password_hash,subscription_status,subscription_expires_at) VALUES('member','member@example.test','x','active',now()+interval '1 day')")
            .execute(&db.pool)
            .await
            .unwrap();
        let (s, store) = platform_on(db.clone());
        let member = format!(
            "Bearer {}",
            s.core
                .auth
                .issue_session("member", "member@example.test")
                .unwrap()
        );
        let app = crate::platform::router(s);
        let send = |who: (&'static str, String), kind: Option<&'static str>, body: &'static str| {
            let app = app.clone();
            async move {
                let mut request = axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/bot-internal/emergency-kill")
                    .header(who.0, who.1);
                if let Some(kind) = kind {
                    request = request.header("content-type", kind);
                }
                let request = request.body(axum::body::Body::from(body)).unwrap();
                app.oneshot(request).await.unwrap().status()
            }
        };
        let json = Some("application/json");
        // Nobody, and a member, are refused before anything is read.
        for body in [
            r#"{"includeManual":true}"#,
            r#"{"includeManual":true,"reason":"drill"}"#,
            "not json",
            "",
        ] {
            let nobody = ("x-none", "x".to_owned());
            assert_eq!(send(nobody, json, body).await, StatusCode::UNAUTHORIZED);
            let member = ("authorization", member.clone());
            assert_eq!(send(member, json, body).await, StatusCode::FORBIDDEN);
        }
        assert!(store.get("killswitch:global").await.unwrap().is_none());
        // The worker's credential stops trading whatever the body is.
        for (kind, body, manual) in [
            (None, "", false),
            (json, r#"{"includeManual":true,"reason":"drill"}"#, true),
            (json, r#"{"includeManual":"true"}"#, false),
            (json, "[true]", false),
            (Some("text/plain"), "stop everything", false),
            (json, r#"{"includeManual":false}"#, false),
        ] {
            let bot = ("x-bot-secret", BOT_SECRET.to_owned());
            assert_eq!(send(bot, kind, body).await, StatusCode::ACCEPTED, "{body}");
            let command = store.get("killswitch:global").await.unwrap().unwrap();
            assert_eq!(command["killed"], true, "{body}");
            assert_eq!(command["includeManual"], manual, "{body}");
            // Reset as an operator resets it: one deleted from Redis alone
            // would be put back from the database.
            let reset = "/api/bot-internal/reset-kill-switch";
            let bot = ("x-bot-secret", BOT_SECRET);
            let (code, _) = call(&app, "POST", reset, bot, Value::Null).await;
            assert_eq!(code, StatusCode::OK, "{body}");
            assert!(store.get("killswitch:global").await.unwrap().is_none());
        }
        drop_database(db).await;
    }

    /// Arming the store is done by hand, with the worker's credential, like
    /// the stop and its reset. It writes the mark once, leaves a stop that is
    /// in force alone, and the status route shows what it did.
    #[tokio::test]
    async fn only_the_workers_credential_arms_the_store_and_arming_it_again_changes_nothing() {
        use crate::{
            platform::tests::{BOT_SECRET, call, database, drop_database, platform_on},
            state::{Store, armed},
        };
        // A paying member, so that only the route's own rule refuses them.
        let Some(db) = database().await else {
            return;
        };
        sqlx::query("INSERT INTO users(id,email,password_hash,subscription_status,subscription_expires_at) VALUES('member','member@example.test','x','active',now()+interval '1 day')")
            .execute(&db.pool)
            .await
            .unwrap();
        let (s, store) = platform_on(db.clone());
        // The store as it is after losing its state, with a worker at work.
        store.delete(armed::KEY).await.unwrap();
        let beat = json!(chrono::Utc::now().timestamp_millis());
        store.put("rust-worker-heartbeat", beat, 0).await.unwrap();
        let session = s.core.auth.issue_session("member", "member@example.test");
        let member = format!("Bearer {}", session.unwrap());
        let app = crate::platform::router(s);
        let (arm, status) = (
            "/api/bot-internal/arm-store",
            "/api/bot-internal/bot-status",
        );
        let bot = ("x-bot-secret", BOT_SECRET);
        // Nobody, and a member, are refused, and the store stays as it was.
        let nobody = call(&app, "POST", arm, ("x-none", "x"), Value::Null).await;
        assert_eq!(nobody.0, StatusCode::UNAUTHORIZED);
        let refused = call(&app, "POST", arm, ("authorization", &member), Value::Null).await;
        assert_eq!(refused.0, StatusCode::FORBIDDEN);
        assert!(!armed::read(store.as_ref()).await.unwrap());
        // The status says that the store is not armed, and that the bot is
        // therefore not running, alive as the worker is.
        let (_, seen) = call(&app, "GET", status, bot, Value::Null).await;
        assert_eq!(seen["status"]["initialized"], true);
        assert_eq!(seen["status"]["storeArmed"], false);
        assert_eq!(seen["status"]["storeArmedAt"], Value::Null);
        assert_eq!(seen["status"]["running"], false);

        // The worker's credential arms it.
        let (code, first) = call(&app, "POST", arm, bot, Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{first}");
        assert_eq!(first["armed"], true);
        assert_eq!(first["alreadyArmed"], false);
        assert_eq!(first["isKilled"], false);
        let at = first["armedAt"].clone();
        assert!(
            at.as_str()
                .is_some_and(|at| at.parse::<chrono::DateTime<chrono::Utc>>().is_ok())
        );
        assert!(armed::read(store.as_ref()).await.unwrap());
        let (_, seen) = call(&app, "GET", status, bot, Value::Null).await;
        assert_eq!(seen["status"]["storeArmed"], true);
        assert_eq!(seen["status"]["storeArmedAt"], at);
        assert_eq!(seen["status"]["running"], true);
        // Arming it again changes nothing: the mark still says when it was armed.
        let held = store.get(armed::KEY).await.unwrap();
        let (code, again) = call(&app, "POST", arm, bot, Value::Null).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(again["alreadyArmed"], true);
        assert_eq!(again["armedAt"], at);
        assert_eq!(store.get(armed::KEY).await.unwrap(), held);

        // A second arm at the same moment is turned away. The stop is not:
        // arming has a lock of its own, so an arm in flight never makes an
        // emergency stop wait.
        store.delete(armed::KEY).await.unwrap();
        let another = "another operator";
        assert!(store.lease("arm-command", another, 15000).await.unwrap());
        let (code, _) = call(&app, "POST", arm, bot, Value::Null).await;
        assert_eq!(code, StatusCode::CONFLICT);
        assert!(!armed::read(store.as_ref()).await.unwrap());
        let kill = "/api/bot-internal/emergency-kill";
        let (code, stopped) = call(&app, "POST", kill, bot, Value::Null).await;
        assert_eq!(code, StatusCode::ACCEPTED);
        store.release("arm-command", another).await.unwrap();
        // The store came back without its mark and a stop is pressed: arming
        // says that the stop is in force, and leaves it in force.
        let (code, armed_again) = call(&app, "POST", arm, bot, Value::Null).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(armed_again["alreadyArmed"], false);
        assert_eq!(armed_again["isKilled"], true);
        let stop = store.get("killswitch:global").await.unwrap().unwrap();
        assert_eq!(stop["killed"], true);
        assert_eq!(stop["commandId"], stopped["commandId"]);
        let (_, seen) = call(&app, "GET", status, bot, Value::Null).await;
        assert_eq!(seen["status"]["storeArmed"], true);
        assert_eq!(seen["status"]["isKilled"], true);
        assert_eq!(seen["status"]["running"], false);
        drop_database(db).await;
    }

    /// Something under the mark's key that this service did not write cannot
    /// be read. The status still answers, and says the store is not armed;
    /// arming replaces what is there.
    #[tokio::test]
    async fn a_mark_that_cannot_be_read_is_shown_as_missing_and_replaced_by_arming() {
        use crate::{
            platform::tests::{BOT_SECRET, call, platform},
            state::{MemoryStore, StateError, Store, armed},
        };
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        /// A store whose mark cannot be read until it is written again.
        struct Garbled {
            inner: MemoryStore,
            unreadable: AtomicBool,
        }
        #[async_trait::async_trait]
        impl Store for Garbled {
            async fn get(&self, key: &str) -> crate::state::Result<Option<Value>> {
                if key == armed::KEY && self.unreadable.load(Ordering::SeqCst) {
                    return Err(StateError);
                }
                self.inner.get(key).await
            }
            async fn put(&self, key: &str, value: Value, ttl: u64) -> crate::state::Result<()> {
                if key == armed::KEY {
                    self.unreadable.store(false, Ordering::SeqCst);
                }
                self.inner.put(key, value, ttl).await
            }
            async fn delete(&self, key: &str) -> crate::state::Result<()> {
                self.inner.delete(key).await
            }
            async fn lease(&self, key: &str, owner: &str, ttl: u64) -> crate::state::Result<bool> {
                self.inner.lease(key, owner, ttl).await
            }
            async fn release(&self, key: &str, owner: &str) -> crate::state::Result<()> {
                self.inner.release(key, owner).await
            }
            async fn nonce(&self, signer: &str, now: u64) -> crate::state::Result<u64> {
                self.inner.nonce(signer, now).await
            }
        }
        let store = Arc::new(Garbled {
            inner: MemoryStore::empty(),
            unreadable: AtomicBool::new(true),
        });
        let mut s = platform();
        s.core.store = store.clone();
        let app = crate::platform::router(s);
        let bot = ("x-bot-secret", BOT_SECRET);
        let status = "/api/bot-internal/bot-status";
        let (code, seen) = call(&app, "GET", status, bot, Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{seen}");
        assert_eq!(seen["status"]["storeArmed"], false);
        assert_eq!(seen["status"]["running"], false);
        let arm = "/api/bot-internal/arm-store";
        let (code, armed_now) = call(&app, "POST", arm, bot, Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{armed_now}");
        assert_eq!(armed_now["alreadyArmed"], false);
        assert!(armed::read(store.as_ref()).await.unwrap());
        let (_, seen) = call(&app, "GET", status, bot, Value::Null).await;
        assert_eq!(seen["status"]["storeArmed"], true);
        assert_eq!(seen["status"]["storeArmedAt"], armed_now["armedAt"]);
    }

    #[test]
    fn a_slow_cycle_is_alive_until_the_bound_the_worker_published() {
        let worker = json!({"staleAfterMs":600_000});
        let beat = json!(1_000_000);
        // Several minutes into one paced cycle: still alive.
        assert!(worker_alive(1_000_000 + 300_000, &beat, &worker));
        assert!(!worker_alive(1_000_000 + 600_000, &beat, &worker));
        // A worker that publishes no bound keeps the previous fixed window.
        assert!(worker_alive(1_000_000 + 89_999, &beat, &Value::Null));
        assert!(!worker_alive(1_000_000 + 90_000, &beat, &Value::Null));
        // No heartbeat at all is never alive.
        assert!(!worker_alive(1_000_000, &Value::Null, &worker));
        // A heartbeat at the far end of the range reads as stale instead of
        // overflowing the subtraction.
        assert!(!worker_alive(1_000_000, &json!(i64::MIN), &worker));
        assert!(!worker_alive(i64::MAX, &json!(i64::MIN), &Value::Null));
    }
}
