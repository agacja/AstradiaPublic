use super::*;
use crate::{
    api::AppState,
    exchange::Info,
    platform::Database,
    security::Auth,
    state::{MemoryStore, StateError, Store},
    strategy::Scorers,
    vault::Vault,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

async fn no_lookup(_: String) -> Result<Value> {
    panic!("A signed invoice ID must not require a provider lookup")
}

/// Exercises the actual HTTP webhook, signature verification, database grant,
/// browser polling endpoint and Pro route guard. No recovery endpoint is used.
#[tokio::test]
async fn signed_webhook_automatically_unlocks_the_paid_http_routes() {
    use axum::{
        Router,
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let Ok(key) = std::env::var("NOWPAYMENTS_IPN_SECRET") else {
        return;
    };
    let Some((s, _)) = fixture().await else {
        return;
    };
    let app = crate::platform::router(s.clone());
    let token = s
        .core
        .auth
        .issue_session("renewing", "renewal@example.test")
        .unwrap();
    let paid_request = || {
        Request::builder()
            .uri("/api/astrology/assets/crypto")
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap()
    };
    async fn send(app: &Router, event: &Value, key: Option<&str>) -> StatusCode {
        let mut request = Request::builder()
            .method("POST")
            .uri("/api/nowpayments/webhook")
            .header("content-type", "application/json");
        if let Some(key) = key {
            let mut mac = Hmac::<Sha512>::new_from_slice(key.as_bytes()).unwrap();
            mac.update(&serde_json_canonicalizer::to_vec(event).unwrap());
            request = request.header(
                "x-nowpayments-sig",
                hex::encode(mac.finalize().into_bytes()),
            );
        }
        app.clone()
            .oneshot(request.body(Body::from(event.to_string())).unwrap())
            .await
            .unwrap()
            .status()
    }
    assert_eq!(
        app.clone().oneshot(paid_request()).await.unwrap().status(),
        StatusCode::PAYMENT_REQUIRED
    );
    let mut event = confirmation();
    assert_eq!(send(&app, &event, None).await, StatusCode::UNAUTHORIZED);
    assert_eq!(
        send(&app, &event, Some("incorrect-test-secret")).await,
        StatusCode::UNAUTHORIZED
    );
    event["payment_status"] = "waiting".into();
    assert_eq!(send(&app, &event, Some(&key)).await, StatusCode::OK);
    assert_eq!(
        app.clone().oneshot(paid_request()).await.unwrap().status(),
        StatusCode::PAYMENT_REQUIRED
    );
    // Enough confirmations is not yet settled money: nothing is granted.
    event["payment_status"] = "confirmed".into();
    assert_eq!(send(&app, &event, Some(&key)).await, StatusCode::OK);
    assert_eq!(
        app.clone().oneshot(paid_request()).await.unwrap().status(),
        StatusCode::PAYMENT_REQUIRED
    );
    event["payment_status"] = "finished".into();
    assert_eq!(send(&app, &event, Some(&key)).await, StatusCode::OK);
    assert_renewed(&s).await;
    assert_eq!(
        app.clone().oneshot(paid_request()).await.unwrap().status(),
        StatusCode::OK
    );
    let first_expiry = expiry(&s).await;
    let polling = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/nowpayments/payment-status/123456")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(polling.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&to_bytes(polling.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(body["status"], "finished");
    assert_eq!(send(&app, &event, Some(&key)).await, StatusCode::OK);
    assert_eq!(expiry(&s).await, first_expiry);
    s.db.pool.close().await;
}

#[test]
fn template_frontend_url_never_receives_payment_callbacks() {
    assert_eq!(
        checkout_origin("https://your-app.vercel.app").unwrap(),
        "https://astradia.xyz"
    );
    assert_eq!(
        checkout_origin("https://astradia.xyz/").unwrap(),
        "https://astradia.xyz"
    );
    assert_eq!(
        checkout_origin("https://staging.astradia.xyz/").unwrap(),
        "https://staging.astradia.xyz"
    );
    assert!(checkout_origin("http://astradia.xyz").is_err());
    assert!(checkout_origin("https://user:password@astradia.xyz").is_err());
}

async fn provider_confirmation(payment: String) -> Result<Value> {
    assert_eq!(payment, "987654");
    let mut event = confirmation();
    event["ipn_callback_url"] = "https://your-app.vercel.app/api/nowpayments/webhook".into();
    Ok(event)
}

#[tokio::test]
async fn recovery_credits_a_missed_callback_only_to_its_original_owner() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    // Even a real completed provider payment cannot credit a different account.
    assert!(matches!(
        reconcile_payment(&s, "unrelated", "987654", provider_confirmation).await,
        Err(Error::NotFound)
    ));
    assert!(
        !s.db
            .membership("renewing")
            .await
            .unwrap()
            .unwrap()
            .has_subscription_at(Utc::now())
    );
    assert!(matches!(
        reconcile_payment(&s, "renewing", "111111", |_| async { Ok(confirmation()) }).await,
        Err(Error::Invalid)
    ));
    let restored = reconcile_payment(&s, "renewing", "987654", provider_confirmation)
        .await
        .unwrap()
        .0;
    assert_eq!(restored["status"], "completed");
    assert_eq!(restored["subscriptionActive"], true);
    assert_renewed(&s).await;
    let first = expiry(&s).await;
    let _ = reconcile_payment(&s, "renewing", "987654", provider_confirmation)
        .await
        .unwrap();
    assert_eq!(expiry(&s).await, first);
    s.db.pool.close().await;
}

#[tokio::test]
async fn recovery_reports_committed_access_even_when_affiliate_cache_is_unavailable() {
    let Some((s, store)) = fixture().await else {
        return;
    };
    store.unavailable.store(true, Ordering::SeqCst);
    let restored = reconcile_payment(&s, "renewing", "987654", provider_confirmation)
        .await
        .unwrap()
        .0;
    assert_eq!(restored["subscriptionActive"], true);
    assert_renewed(&s).await;
    s.db.pool.close().await;
}

#[tokio::test]
async fn recovery_cannot_reuse_an_already_credited_expired_subscription() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    let _ = reconcile_payment(&s, "renewing", "987654", provider_confirmation)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE users SET subscription_expires_at=now()-interval '1 day' WHERE id='renewing'",
    )
    .execute(&s.db.pool)
    .await
    .unwrap();
    let expired = expiry(&s).await;
    let retry = reconcile_payment(&s, "renewing", "987654", provider_confirmation)
        .await
        .unwrap()
        .0;
    assert_eq!(retry["status"], "completed");
    assert_eq!(retry["subscriptionActive"], false);
    assert_eq!(expiry(&s).await, expired);
    s.db.pool.close().await;
}

#[tokio::test]
async fn recovery_requires_provider_confirmation_and_the_correct_invoice_amount() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    assert!(matches!(
        reconcile_payment(&s, "renewing", "987654", |_| async {
            Err(Error::Unavailable)
        })
        .await,
        Err(Error::Unavailable)
    ));
    assert!(matches!(
        reconcile_payment(&s, "renewing", "987654", |_| async {
            let mut event = confirmation();
            event["price_amount"] = 1.into();
            Ok(event)
        })
        .await,
        Err(Error::Invalid)
    ));
    let incomplete = reconcile_payment(&s, "renewing", "987654", |_| async {
        let mut event = confirmation();
        event["payment_status"] = "partially_paid".into();
        Ok(event)
    })
    .await
    .unwrap()
    .0;
    assert_eq!(incomplete["status"], "pending");
    assert_eq!(incomplete["subscriptionActive"], false);
    s.db.pool.close().await;
}

#[tokio::test]
async fn recovery_route_requires_a_session_and_validates_ids_before_provider_access() {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let Some((s, _)) = fixture().await else {
        return;
    };
    let app = crate::platform::router(s.clone());
    let unauthenticated = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/nowpayments/reconcile")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"paymentId":"987654"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
    let token = s
        .core
        .auth
        .issue_session("renewing", "renewal@example.test")
        .unwrap();
    for attempt in 0..6 {
        let invalid = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/nowpayments/reconcile")
                    .header("authorization", format!("Bearer {token}"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"paymentId":"../payment"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            invalid.status(),
            if attempt < 5 {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::TOO_MANY_REQUESTS
            }
        );
    }
    s.db.pool.close().await;
}

#[tokio::test]
async fn missing_invoice_is_resolved_from_the_provider_payment() {
    assert_eq!(
        now_invoice(&json!({"invoice_id":123456}), no_lookup)
            .await
            .unwrap(),
        "123456"
    );
    let event = json!({"payment_id":987654,"order_id":"order_renewal"});
    let invoice = now_invoice(&event, |payment| async move {
        assert_eq!(payment, "987654");
        Ok(json!({"payment_id":"987654","invoice_id":123456,"order_id":"order_renewal"}))
    })
    .await
    .unwrap();
    assert_eq!(invoice, "123456");
    for response in [
        json!({"payment_id":111111,"invoice_id":123456,"order_id":"order_renewal"}),
        json!({"payment_id":987654,"invoice_id":123456,"order_id":"different_order"}),
        json!({"payment_id":987654,"order_id":"order_renewal"}),
    ] {
        assert!(matches!(
            now_invoice(&event, |_| async { Ok(response) }).await,
            Err(Error::Invalid)
        ));
    }
    for invalid in [
        json!("../payment"),
        json!(0),
        json!(-1),
        json!(""),
        json!(1.5),
    ] {
        assert!(matches!(
            now_invoice(&json!({"payment_id":invalid}), no_lookup).await,
            Err(Error::Invalid)
        ));
    }
    assert!(matches!(
        now_invoice(&event, |_| async { Err(Error::Unavailable) }).await,
        Err(Error::Unavailable)
    ));
}

#[derive(Default)]
struct RecoverableStore {
    inner: MemoryStore,
    unavailable: AtomicBool,
}

#[async_trait::async_trait]
impl Store for RecoverableStore {
    async fn get(&self, key: &str) -> crate::state::Result<Option<Value>> {
        if self.unavailable.load(Ordering::SeqCst) {
            Err(StateError)
        } else {
            self.inner.get(key).await
        }
    }
    async fn put(&self, key: &str, value: Value, ttl: u64) -> crate::state::Result<()> {
        self.inner.put(key, value, ttl).await
    }
    async fn delete(&self, key: &str) -> crate::state::Result<()> {
        self.inner.delete(key).await
    }
    async fn lease(&self, key: &str, owner: &str, ttl_ms: u64) -> crate::state::Result<bool> {
        self.inner.lease(key, owner, ttl_ms).await
    }
    async fn release(&self, key: &str, owner: &str) -> crate::state::Result<()> {
        self.inner.release(key, owner).await
    }
    async fn nonce(&self, signer: &str, now: u64) -> crate::state::Result<u64> {
        self.inner.nonce(signer, now).await
    }
}

async fn fixture() -> Option<(Platform, Arc<RecoverableStore>)> {
    let url = std::env::var("PLATFORM_TEST_DATABASE_URL").ok()?;
    let parsed = reqwest::Url::parse(&url).unwrap();
    assert_eq!(parsed.host_str(), Some("127.0.0.1"));
    assert!(parsed.port().is_some_and(|port| port != 5432));
    // One connection keeps these temporary tables isolated from all other tests.
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TEMP TABLE users (
        id text PRIMARY KEY, referred_by_code text, subscription_status text,
        subscription_provider text, subscription_expires_at timestamp,
        stripe_subscription_id text, markets_until timestamp);
      CREATE TEMP TABLE payments (
        id text PRIMARY KEY, user_id text, provider text, external_id text,
        amount numeric(10,2), currency text, status text, completed_at timestamp, plan text,
        list_price_cents integer);
      CREATE TEMP TABLE affiliates (
        id text PRIMARY KEY, code text, active boolean, commission_percent integer,
        total_earnings numeric DEFAULT 0, pending_payout numeric DEFAULT 0, total_referrals integer DEFAULT 0);
      CREATE TEMP TABLE referrals (
        id text PRIMARY KEY, affiliate_id text, user_id text, payment_id text,
        original_amount numeric, paid_amount numeric, commission_amount numeric, status text);
      INSERT INTO users VALUES ('renewing',NULL,'expired','nowpayments',now()-interval '2 days'),
        ('unrelated',NULL,'none',NULL,NULL);
      INSERT INTO payments VALUES ('renewal','renewing','nowpayments','123456',19.99,'USD','pending',NULL),
        ('other','unrelated','nowpayments','987654',19.99,'USD','pending',NULL);
      INSERT INTO affiliates(id,code,active,commission_percent) VALUES ('affiliate','EXAMPLE',true,40);")
        .execute(&pool).await.unwrap();
    let store = Arc::new(RecoverableStore::default());
    Some((
        Platform {
            core: AppState {
                auth: Arc::new(Auth::new("b".repeat(40).into(), "j".repeat(40).into()).unwrap()),
                store: store.clone(),
                scorers: Arc::new(Scorers::new().unwrap()),
                info: Info::new(true, None).unwrap(),
                cpu: Arc::new(tokio::sync::Semaphore::new(2)),
            },
            db: Database { pool },
            vault: Arc::new(Vault::new("11".repeat(32).into()).unwrap()),
            http: crate::security::http_client().unwrap(),
        },
        store,
    ))
}

/// The notice of a payment that has settled in full, with the fields
/// NOWPayments documents for its payment notifications.
fn confirmation() -> Value {
    json!({"payment_id":987654,"parent_payment_id":null,"invoice_id":123456,
        "payment_status":"finished","pay_address":"address","payin_extra_id":null,
        "price_amount":19.99,"price_currency":"usd","pay_amount":68.412907,
        "actually_paid":68.412907,"actually_paid_at_fiat":0,"pay_currency":"trx",
        "order_id":"order_renewal","order_description":"Astradia Monthly Subscription",
        "purchase_id":"4944856743","outcome_amount":19.6012,"outcome_currency":"usdttrc20",
        "payment_extra_ids":null,
        "fee":{"currency":"usdttrc20","depositFee":0.2,"withdrawalFee":0,"serviceFee":0.0999}})
}
/// The same payment at an earlier or other status, with `received` of the
/// 68.412907 TRX it asks for arrived so far.
fn notice(status: &str, received: f64) -> Value {
    let mut event = confirmation();
    event["payment_status"] = status.into();
    event["actually_paid"] = received.into();
    event
}
/// A further deposit to the address of payment 987654: a payment of its own.
fn second_deposit(status: &str, asked: f64, received: f64) -> Value {
    let mut event = notice(status, received);
    event["payment_id"] = 987655.into();
    event["parent_payment_id"] = 987654.into();
    event["pay_amount"] = asked.into();
    event
}
async fn is_member(s: &Platform) -> bool {
    let member = s.db.membership("renewing").await.unwrap().unwrap();
    member.has_subscription_at(Utc::now())
}
async fn payment_status(s: &Platform) -> String {
    sqlx::query_scalar("SELECT status FROM payments WHERE id='renewal'")
        .fetch_one(&s.db.pool)
        .await
        .unwrap()
}

#[test]
fn only_an_amount_that_covers_the_request_counts_as_received() {
    let with = |asked: Value, received: Value| {
        let mut event = confirmation();
        event["pay_amount"] = asked;
        event["actually_paid"] = received;
        event
    };
    for (asked, received, full) in [
        (json!(68.412907), json!(68.412907), true),
        (json!(68.412907), json!(70), true),
        // The provider's own client accepts both numbers and numeric text.
        (json!("165.652609"), json!("165.652609"), true),
        (json!(0.00030512), json!("0.00030512"), true),
        // A sender's fee taken out of the amount still covers it.
        (json!(68.412907), json!(68.412906), true),
        (json!(100), json!(95), true),
        // Anything shorter than that does not.
        (json!(100), json!(94.99), false),
        (json!(0.00030512), json!(0.00028), false),
        (json!(68.412907), json!(34.2), false),
        (json!(68.412907), json!(0), false),
        (json!(68.412907), json!(-70), false),
        (json!(68.412907), Value::Null, false),
        (Value::Null, json!(68.412907), false),
        (json!(0), json!(0), false),
        (json!("abc"), json!("abc"), false),
    ] {
        assert_eq!(
            received_in_full(&with(asked.clone(), received.clone())),
            full,
            "{asked} {received}"
        );
    }
    // The quoted price says nothing about what arrived.
    let mut priced = confirmation();
    priced.as_object_mut().unwrap().remove("pay_amount");
    priced.as_object_mut().unwrap().remove("actually_paid");
    assert!(!received_in_full(&priced));
    // A further deposit is never the invoice being covered, whatever it says.
    assert!(!received_in_full(&second_deposit("finished", 5., 5.)));
    assert!(!received_in_full(&second_deposit(
        "finished", 68.412907, 68.412907
    )));
    // A notice that names no parent is an ordinary payment.
    let mut ordinary = confirmation();
    ordinary
        .as_object_mut()
        .unwrap()
        .remove("parent_payment_id");
    assert!(received_in_full(&ordinary));
}

/// The notices of one invoice paid in full, in the order they are sent.
#[tokio::test]
async fn a_full_payment_grants_one_month_once_it_has_finished() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    // Nothing is granted while the money is on its way, whatever has arrived.
    for (status, received) in [
        ("waiting", 0.),
        ("confirming", 68.412907),
        ("confirmed", 68.412907),
        ("sending", 68.412907),
    ] {
        let _ = apply_now_event(&s, &notice(status, received), no_lookup)
            .await
            .unwrap();
        assert!(!is_member(&s).await, "{status}");
        assert_eq!(payment_status(&s).await, "pending", "{status}");
    }
    let _ = apply_now_event(&s, &confirmation(), no_lookup)
        .await
        .unwrap();
    assert_renewed(&s).await;
    let granted = expiry(&s).await;
    assert!(granted > days(27) && granted < days(32), "{granted}");
    s.db.pool.close().await;
}

#[tokio::test]
async fn a_short_payment_is_not_granted_at_any_status() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    // 60 of the 68.412907 TRX asked for arrived.
    for status in [
        "confirming",
        "confirmed",
        "sending",
        "partially_paid",
        // As when the account's covering setting is too low, or a person in
        // the provider's dashboard marks a short payment finished.
        "finished",
    ] {
        let _ = apply_now_event(&s, &notice(status, 60.), no_lookup)
            .await
            .unwrap();
        assert!(!is_member(&s).await, "{status}");
        assert_eq!(payment_status(&s).await, "pending", "{status}");
    }
    // Just under the least share that counts is still short.
    let _ = apply_now_event(&s, &notice("finished", 64.9), no_lookup)
        .await
        .unwrap();
    assert!(!is_member(&s).await);
    // Recovery by the member reads the same provider state and grants nothing.
    let recovered = reconcile_payment(&s, "renewing", "987654", |_| async {
        Ok(notice("finished", 60.))
    })
    .await
    .unwrap()
    .0;
    assert_eq!(recovered["status"], "pending");
    assert_eq!(recovered["subscriptionActive"], false);
    // The invoice stays open: the whole amount arriving later still grants it.
    let _ = apply_now_event(&s, &confirmation(), no_lookup)
        .await
        .unwrap();
    assert_renewed(&s).await;
    s.db.pool.close().await;
}

#[tokio::test]
async fn a_payment_short_only_by_the_senders_fee_is_granted_once_finished() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    // 67 of the 68.412907 TRX asked for arrived: the exchange it was sent
    // from kept its fee. Until the provider calls it finished, nothing.
    for status in ["confirmed", "partially_paid"] {
        let _ = apply_now_event(&s, &notice(status, 67.), no_lookup)
            .await
            .unwrap();
        assert!(!is_member(&s).await, "{status}");
    }
    let _ = apply_now_event(&s, &notice("finished", 67.), no_lookup)
        .await
        .unwrap();
    assert_renewed(&s).await;
    s.db.pool.close().await;
}

#[tokio::test]
async fn a_small_second_deposit_does_not_complete_a_short_payment() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    let _ = apply_now_event(&s, &notice("partially_paid", 60.), no_lookup)
        .await
        .unwrap();
    assert!(!is_member(&s).await);
    // The payer sends 3.5 TRX more to the same address. It is reported as a
    // payment of its own that is complete in itself, or against the amount
    // first asked for, and as finished or partially paid by account setting.
    for (status, asked, received) in [
        ("finished", 3.5, 3.5),
        ("finished", 68.412907, 3.5),
        ("partially_paid", 3.5, 3.5),
        ("confirmed", 3.5, 3.5),
        // Not even one as large as the invoice: it is not this invoice paid.
        ("finished", 68.412907, 68.412907),
    ] {
        let deposit = second_deposit(status, asked, received);
        let _ = apply_now_event(&s, &deposit, no_lookup).await.unwrap();
        assert!(!is_member(&s).await, "{status} {asked} {received}");
        assert_eq!(payment_status(&s).await, "pending", "{status} {asked}");
        // Nor through the member's own recovery of that deposit.
        let recovered =
            reconcile_payment(&s, "renewing", "987655", |_| async { Ok(deposit) }).await;
        assert_eq!(recovered.unwrap().0["subscriptionActive"], false);
    }
    s.db.pool.close().await;
}

#[tokio::test]
async fn a_replayed_finished_notice_grants_nothing_more() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    let _ = apply_now_event(&s, &confirmation(), no_lookup)
        .await
        .unwrap();
    assert_renewed(&s).await;
    let granted = expiry(&s).await;
    // The same notice again, two at once, an earlier status arriving late and
    // a further deposit after the invoice was paid: the month stays one month.
    let again = confirmation();
    let (a, b) = tokio::join!(
        apply_now_event(&s, &again, no_lookup),
        apply_now_event(&s, &again, no_lookup)
    );
    let _ = (a.unwrap(), b.unwrap());
    for event in [
        confirmation(),
        notice("confirmed", 68.412907),
        second_deposit("finished", 68.412907, 68.412907),
        notice("expired", 68.412907),
    ] {
        let _ = apply_now_event(&s, &event, no_lookup).await.unwrap();
        assert_eq!(expiry(&s).await, granted);
        assert_eq!(payment_status(&s).await, "completed");
    }
    s.db.pool.close().await;
}

async fn expiry(s: &Platform) -> chrono::NaiveDateTime {
    sqlx::query_scalar("SELECT subscription_expires_at FROM users WHERE id='renewing'")
        .fetch_one(&s.db.pool)
        .await
        .unwrap()
}

async fn assert_renewed(s: &Platform) {
    assert!(
        s.db.membership("renewing")
            .await
            .unwrap()
            .unwrap()
            .has_subscription_at(Utc::now())
    );
    assert!(
        !s.db
            .membership("unrelated")
            .await
            .unwrap()
            .unwrap()
            .has_subscription_at(Utc::now())
    );
    let status: String = sqlx::query_scalar("SELECT status FROM payments WHERE id='renewal'")
        .fetch_one(&s.db.pool)
        .await
        .unwrap();
    assert_eq!(status, "completed");
    let status: String = sqlx::query_scalar("SELECT status FROM payments WHERE id='other'")
        .fetch_one(&s.db.pool)
        .await
        .unwrap();
    assert_eq!(status, "pending");
}

#[tokio::test]
async fn payment_only_callback_renews_owner_and_duplicates_do_not_extend_again() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    let mut event = confirmation();
    event.as_object_mut().unwrap().remove("invoice_id");
    let lookup = |payment: String| async move {
        assert_eq!(payment, "987654");
        Ok(json!({"payment_id":987654,"invoice_id":123456,"order_id":"order_renewal"}))
    };
    // A provider outage leaves the invoice retryable and access unchanged.
    assert!(matches!(
        apply_now_event(&s, &event, |_| async { Err(Error::Unavailable) }).await,
        Err(Error::Unavailable)
    ));
    assert!(
        !s.db
            .membership("renewing")
            .await
            .unwrap()
            .unwrap()
            .has_subscription_at(Utc::now())
    );
    assert_eq!(
        apply_now_event(&s, &event, lookup).await.unwrap().0,
        json!({"received":true})
    );
    assert_renewed(&s).await;
    let first = expiry(&s).await;
    assert!(first > Utc::now().naive_utc() + chrono::Duration::days(27));
    let _ = apply_now_event(&s, &event, lookup).await.unwrap();
    event["payment_status"] = "expired".into();
    let _ = apply_now_event(&s, &event, lookup).await.unwrap();
    assert_renewed(&s).await;
    assert_eq!(expiry(&s).await, first);
    s.db.pool.close().await;
}

#[tokio::test]
async fn affiliate_cache_failure_cannot_undo_payment_or_access_and_retry_is_idempotent() {
    let Some((s, store)) = fixture().await else {
        return;
    };
    store
        .put("invoice-affiliate:123456", json!({"code":"EXAMPLE"}), 0)
        .await
        .unwrap();
    store.unavailable.store(true, Ordering::SeqCst);
    let event = confirmation();
    assert!(matches!(
        apply_now_event(&s, &event, no_lookup).await,
        Err(Error::Unavailable)
    ));
    assert_renewed(&s).await;
    let first = expiry(&s).await;
    store.unavailable.store(false, Ordering::SeqCst);
    let (a, b) = tokio::join!(
        apply_now_event(&s, &event, no_lookup),
        apply_now_event(&s, &event, no_lookup)
    );
    let _ = a.unwrap();
    let _ = b.unwrap();
    assert_eq!(expiry(&s).await, first);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM referrals")
        .fetch_one(&s.db.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    let affiliate: Value =
        sqlx::query_scalar("SELECT to_jsonb(a) FROM affiliates a WHERE id='affiliate'")
            .fetch_one(&s.db.pool)
            .await
            .unwrap();
    assert_eq!(affiliate["total_earnings"], json!(8.0));
    assert_eq!(affiliate["pending_payout"], json!(8.0));
    assert_eq!(affiliate["total_referrals"], 1);
    s.db.pool.close().await;
}

#[tokio::test]
async fn invalid_amount_currency_and_incomplete_payments_do_not_grant_access() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    for (field, value) in [
        ("price_amount", json!(0.01)),
        ("price_currency", json!("eur")),
    ] {
        let mut event = confirmation();
        event[field] = value;
        assert!(matches!(
            apply_now_event(&s, &event, no_lookup).await,
            Err(Error::Invalid)
        ));
    }
    for status in [
        "waiting",
        "confirming",
        "confirmed",
        "sending",
        "partially_paid",
        "failed",
        "expired",
    ] {
        let mut event = confirmation();
        event["payment_status"] = status.into();
        let _ = apply_now_event(&s, &event, no_lookup).await.unwrap();
        assert!(
            !s.db
                .membership("renewing")
                .await
                .unwrap()
                .unwrap()
                .has_subscription_at(Utc::now())
        );
    }
    // A delayed valid confirmation still repairs a previously failed invoice.
    let _ = apply_now_event(&s, &confirmation(), no_lookup)
        .await
        .unwrap();
    assert_renewed(&s).await;
    s.db.pool.close().await;
}

async fn membership(s: &Platform) -> (String, Option<String>, Option<chrono::NaiveDateTime>) {
    sqlx::query_as(
        "SELECT subscription_status,subscription_provider,subscription_expires_at FROM users WHERE id='renewing'",
    )
    .fetch_one(&s.db.pool)
    .await
    .unwrap()
}

async fn set_membership(s: &Platform, status: &str, provider: &str, expires: Option<&str>) {
    sqlx::query(&format!(
        "UPDATE users SET subscription_status=$1,subscription_provider=$2,stripe_subscription_id='sub_old',subscription_expires_at={} WHERE id='renewing'",
        expires.map_or("NULL".into(), |interval| format!("now()+interval '{interval}'"))
    ))
    .bind(status)
    .bind(provider)
    .execute(&s.db.pool)
    .await
    .unwrap();
}

fn days(n: i64) -> chrono::NaiveDateTime {
    Utc::now().naive_utc() + chrono::Duration::days(n)
}

/// The owner's rule: the end of a Stripe subscription takes access away only
/// while Stripe is still the provider, and no Stripe event shortens an expiry.
#[tokio::test]
async fn stripe_events_only_downgrade_stripe_memberships_and_never_shorten_an_expiry() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    // The card failed, the member then paid a month in crypto.
    set_membership(&s, "active", "nowpayments", Some("20 days")).await;
    let paid = membership(&s).await;
    for ending in ["cancelled", "expired"] {
        apply_stripe_state(&s, "renewing", "sub_old", StripeState::Ended(ending))
            .await
            .unwrap();
        assert_eq!(membership(&s).await, paid, "{ending}");
    }
    assert!(
        s.db.membership("renewing")
            .await
            .unwrap()
            .unwrap()
            .has_subscription_at(Utc::now())
    );
    // A recovered Stripe charge for a shorter period does not cut the paid month...
    apply_stripe_state(
        &s,
        "renewing",
        "sub_old",
        StripeState::Active(Utc::now() + chrono::Duration::days(5), Plan::Markets),
    )
    .await
    .unwrap();
    assert_eq!(membership(&s).await, paid);
    // ...and a longer one extends it, without changing who the provider is.
    apply_stripe_state(
        &s,
        "renewing",
        "sub_old",
        StripeState::Active(Utc::now() + chrono::Duration::days(40), Plan::Markets),
    )
    .await
    .unwrap();
    let (status, provider, expires) = membership(&s).await;
    assert_eq!(
        (status.as_str(), provider.as_deref()),
        ("active", Some("nowpayments"))
    );
    assert!(expires.unwrap() > days(39) && expires.unwrap() < days(41));
    // Events for any other subscription or account change nothing.
    let before = membership(&s).await;
    apply_stripe_state(&s, "renewing", "sub_other", StripeState::Ended("cancelled"))
        .await
        .unwrap();
    apply_stripe_state(&s, "unrelated", "sub_old", StripeState::Ended("cancelled"))
        .await
        .unwrap();
    assert_eq!(membership(&s).await, before);

    // A membership Stripe provides does end with its subscription. Access goes
    // with the status; the stored date is left alone rather than rewritten.
    set_membership(&s, "active", "stripe", Some("12 days")).await;
    let stored = membership(&s).await.2;
    apply_stripe_state(&s, "renewing", "sub_old", StripeState::Ended("expired"))
        .await
        .unwrap();
    let (status, provider, expires) = membership(&s).await;
    assert_eq!(
        (status.as_str(), provider.as_deref()),
        ("expired", Some("stripe"))
    );
    assert_eq!(expires, stored);
    assert!(
        !s.db
            .membership("renewing")
            .await
            .unwrap()
            .unwrap()
            .has_subscription_at(Utc::now())
    );
    // The charge recovers: active again to the period Stripe reports. The date
    // left over from the lapse is not time owed.
    apply_stripe_state(
        &s,
        "renewing",
        "sub_old",
        StripeState::Active(Utc::now() + chrono::Duration::days(3), Plan::Markets),
    )
    .await
    .unwrap();
    let (status, provider, expires) = membership(&s).await;
    assert_eq!(
        (status.as_str(), provider.as_deref()),
        ("active", Some("stripe"))
    );
    assert!(expires.unwrap() > days(2) && expires.unwrap() < days(4));
    apply_stripe_state(&s, "renewing", "sub_old", StripeState::Ended("cancelled"))
        .await
        .unwrap();
    assert_eq!(membership(&s).await.0, "cancelled");
    // A lapsed crypto member whose old Stripe subscription comes back to life
    // is a Stripe member again, so its later end is honoured.
    set_membership(&s, "expired", "nowpayments", Some("-3 days")).await;
    apply_stripe_state(
        &s,
        "renewing",
        "sub_old",
        StripeState::Active(Utc::now() + chrono::Duration::days(30), Plan::Markets),
    )
    .await
    .unwrap();
    assert_eq!(membership(&s).await.1.as_deref(), Some("stripe"));
    // A lifetime membership is never given an end date.
    set_membership(&s, "active", "stripe", None).await;
    apply_stripe_state(
        &s,
        "renewing",
        "sub_old",
        StripeState::Active(Utc::now() + chrono::Duration::days(30), Plan::Markets),
    )
    .await
    .unwrap();
    assert_eq!(membership(&s).await.2, None);
    s.db.pool.close().await;
}

/// A crypto month is added to the time an active member still has; it never
/// builds on the stale date of a lapsed membership.
#[tokio::test]
async fn crypto_payment_extends_remaining_time_but_not_a_lapsed_date() {
    for (status, provider, stored, low, high) in [
        // Second payment while a first one is still running: nothing is lost.
        ("active", "nowpayments", Some("10 days"), 37, 42),
        ("active", "stripe", Some("10 days"), 37, 42),
        // Status still says active but the date has passed: a month from now.
        ("active", "nowpayments", Some("-2 days"), 27, 32),
        // Card failed after Stripe had already rolled the period forward: the
        // unpaid period is not credited on top of the crypto month.
        ("expired", "stripe", Some("25 days"), 27, 32),
        ("cancelled", "stripe", Some("25 days"), 27, 32),
        ("none", "stripe", None, 27, 32),
    ] {
        let Some((s, _)) = fixture().await else {
            return;
        };
        set_membership(&s, status, provider, stored).await;
        let _ = apply_now_event(&s, &confirmation(), no_lookup)
            .await
            .unwrap();
        let (now_status, now_provider, expires) = membership(&s).await;
        assert_eq!(
            (now_status.as_str(), now_provider.as_deref()),
            ("active", Some("nowpayments")),
            "{status} {stored:?}"
        );
        let expires = expires.unwrap();
        assert!(
            expires > days(low) && expires < days(high),
            "{status} {stored:?}: {expires}"
        );
        // The duplicate callback for the same invoice still adds nothing.
        let _ = apply_now_event(&s, &confirmation(), no_lookup)
            .await
            .unwrap();
        assert_eq!(membership(&s).await.2, Some(expires));
        s.db.pool.close().await;
    }
    let Some((s, _)) = fixture().await else {
        return;
    };
    set_membership(&s, "active", "stripe", None).await;
    let _ = apply_now_event(&s, &confirmation(), no_lookup)
        .await
        .unwrap();
    assert_eq!(membership(&s).await.2, None, "lifetime stays lifetime");
    s.db.pool.close().await;
}

/// A Stripe checkout is credited once, and never cuts time already paid for.
#[tokio::test]
async fn stripe_checkout_completes_once_and_keeps_a_longer_paid_period() {
    let Some((s, _)) = fixture().await else {
        return;
    };
    sqlx::query("INSERT INTO payments VALUES ('card','renewing','stripe','cs_first',19.99,'USD','pending',NULL), ('card2','renewing','stripe','cs_second',19.99,'USD','pending',NULL)")
        .execute(&s.db.pool)
        .await
        .unwrap();
    let end = Utc::now() + chrono::Duration::days(30);
    // Another account cannot complete this member's checkout.
    assert!(matches!(
        complete_checkout(
            &s,
            "cs_first",
            "unrelated",
            "sub_new",
            end,
            Plan::Markets,
            None
        )
        .await,
        Err(Error::NotFound)
    ));
    complete_checkout(
        &s,
        "cs_first",
        "renewing",
        "sub_new",
        end,
        Plan::Markets,
        Some("EXAMPLE"),
    )
    .await
    .unwrap();
    let first = membership(&s).await;
    assert_eq!(
        (first.0.as_str(), first.1.as_deref()),
        ("active", Some("stripe"))
    );
    assert!(first.2.unwrap() > days(29) && first.2.unwrap() < days(31));
    let subscription: Option<String> =
        sqlx::query_scalar("SELECT stripe_subscription_id FROM users WHERE id='renewing'")
            .fetch_one(&s.db.pool)
            .await
            .unwrap();
    assert_eq!(subscription.as_deref(), Some("sub_new"));
    // A repeated callback with a different date changes nothing and pays no second commission.
    complete_checkout(
        &s,
        "cs_first",
        "renewing",
        "sub_new",
        end + chrono::Duration::days(30),
        Plan::Markets,
        Some("EXAMPLE"),
    )
    .await
    .unwrap();
    assert_eq!(membership(&s).await, first);
    let referrals: i64 = sqlx::query_scalar("SELECT count(*) FROM referrals")
        .fetch_one(&s.db.pool)
        .await
        .unwrap();
    assert_eq!(referrals, 1);
    // A second checkout whose period ends earlier than the time already held
    // (crypto paid to day 60) is recorded without shortening it.
    set_membership(&s, "active", "nowpayments", Some("60 days")).await;
    complete_checkout(
        &s,
        "cs_second",
        "renewing",
        "sub_second",
        end,
        Plan::Markets,
        None,
    )
    .await
    .unwrap();
    let (status, provider, expires) = membership(&s).await;
    assert_eq!(
        (status.as_str(), provider.as_deref()),
        ("active", Some("stripe"))
    );
    assert!(expires.unwrap() > days(59) && expires.unwrap() < days(61));
    s.db.pool.close().await;
}

// ── Two plans ───────────────────────────────────────────────────────────────

/// Sets both dates of the membership, in days from now. `None` has no end.
async fn set_plan(
    s: &Platform,
    status: &str,
    provider: &str,
    expires: Option<i64>,
    markets: Option<i64>,
) {
    let on = |left: Option<i64>| left.map(days);
    sqlx::query("UPDATE users SET subscription_status=$1,subscription_provider=$2,stripe_subscription_id='sub_old',subscription_expires_at=$3,markets_until=$4 WHERE id='renewing'")
        .bind(status)
        .bind(provider)
        .bind(on(expires))
        .bind(on(markets))
        .execute(&s.db.pool)
        .await
        .unwrap();
}
/// The plan the account has now, and in how many days, rounded, its membership
/// and its Markets time end.
async fn plan(s: &Platform) -> (Option<Plan>, Option<i64>, Option<i64>) {
    let (expires, markets): (Option<chrono::NaiveDateTime>, Option<chrono::NaiveDateTime>) =
        sqlx::query_as(
            "SELECT subscription_expires_at, markets_until FROM users WHERE id='renewing'",
        )
        .fetch_one(&s.db.pool)
        .await
        .unwrap();
    let left = |at: chrono::NaiveDateTime| {
        ((at - Utc::now().naive_utc()).num_minutes() as f64 / 1440.).round() as i64
    };
    let member = s.db.membership("renewing").await.unwrap().unwrap();
    (
        member.plan_at(Utc::now()),
        expires.map(left),
        markets.map(left),
    )
}
/// Long ago: the Markets time of a membership that never had any.
const NEVER: i64 = -15_000;
/// Days from 1970 to now, rounded as `plan` rounds: where 'epoch' lies.
fn epoch_in_days() -> i64 {
    -((Utc::now().timestamp() as f64 / 86_400.).round() as i64)
}

/// A period a provider reports as paid (a card subscription's, an App Store
/// subscription's), for every membership it can find.
#[tokio::test]
async fn a_paid_period_opens_its_plan_and_takes_nothing_away() {
    let (none, pro, markets) = (None, Some(Plan::Pro), Some(Plan::Markets));
    // The membership as it is (status, days to its end, days of Markets), the
    // period (its plan and days to its end), and the membership after it.
    for (status, expires, until, period, ends, after, after_expires, after_until) in [
        // A first purchase.
        (
            "none",
            None,
            None,
            Plan::Markets,
            30,
            markets,
            Some(30),
            none,
        ),
        (
            "none",
            None,
            None,
            Plan::Pro,
            30,
            pro,
            Some(30),
            Some(epoch_in_days()),
        ),
        // After a lapse nothing is left of what was.
        (
            "expired",
            Some(20),
            None,
            Plan::Pro,
            30,
            pro,
            Some(30),
            Some(epoch_in_days()),
        ),
        (
            "cancelled",
            Some(20),
            Some(NEVER),
            Plan::Markets,
            30,
            markets,
            Some(30),
            none,
        ),
        // A renewal of Markets, as of every membership from before.
        (
            "active",
            Some(1),
            None,
            Plan::Markets,
            31,
            markets,
            Some(31),
            none,
        ),
        // A renewal of Pro.
        (
            "active",
            Some(1),
            Some(NEVER),
            Plan::Pro,
            31,
            pro,
            Some(31),
            Some(NEVER),
        ),
        // The same renewal reported again changes nothing.
        (
            "active",
            Some(31),
            Some(NEVER),
            Plan::Pro,
            31,
            pro,
            Some(31),
            Some(NEVER),
        ),
        (
            "active",
            Some(31),
            None,
            Plan::Markets,
            31,
            markets,
            Some(31),
            none,
        ),
        // From Pro to Markets in the middle of the month, to the same end.
        (
            "active",
            Some(12),
            Some(NEVER),
            Plan::Markets,
            12,
            markets,
            Some(12),
            none,
        ),
        // From Markets to Pro at the next period: Markets until it would have
        // ended, and Pro from then on.
        (
            "active",
            Some(5),
            None,
            Plan::Pro,
            35,
            markets,
            Some(35),
            Some(5),
        ),
        (
            "active",
            Some(-2),
            None,
            Plan::Pro,
            30,
            pro,
            Some(30),
            Some(-2),
        ),
        // A period of Pro inside a longer Markets membership changes nothing.
        (
            "active",
            Some(40),
            None,
            Plan::Pro,
            30,
            markets,
            Some(40),
            none,
        ),
        // A period of Markets inside a longer Pro membership is Markets for
        // as long as it goes, and the Pro time stays.
        (
            "active",
            Some(40),
            Some(NEVER),
            Plan::Markets,
            30,
            markets,
            Some(40),
            Some(30),
        ),
        (
            "active",
            Some(40),
            Some(35),
            Plan::Markets,
            30,
            markets,
            Some(40),
            Some(35),
        ),
        (
            "active",
            Some(40),
            Some(30),
            Plan::Markets,
            60,
            markets,
            Some(60),
            none,
        ),
        // Memberships without an end keep having none.
        ("active", None, None, Plan::Pro, 30, markets, none, none),
        ("active", None, None, Plan::Markets, 30, markets, none, none),
        (
            "active",
            None,
            Some(NEVER),
            Plan::Pro,
            30,
            pro,
            none,
            Some(NEVER),
        ),
        (
            "active",
            None,
            Some(NEVER),
            Plan::Markets,
            30,
            markets,
            none,
            Some(30),
        ),
    ] {
        let Some((s, _)) = fixture().await else {
            return;
        };
        set_plan(&s, status, "stripe", expires, until).await;
        let end = Utc::now() + chrono::Duration::days(ends);
        apply_stripe_state(&s, "renewing", "sub_old", StripeState::Active(end, period))
            .await
            .unwrap();
        let told = format!("{status} {expires:?} {until:?}, then {period} to {ends}");
        assert_eq!(
            plan(&s).await,
            (after, after_expires, after_until),
            "{told}"
        );
        // A notice that comes a second time says the same and does nothing.
        apply_stripe_state(&s, "renewing", "sub_old", StripeState::Active(end, period))
            .await
            .unwrap();
        assert_eq!(
            plan(&s).await,
            (after, after_expires, after_until),
            "{told}, again"
        );
        s.db.pool.close().await;
    }
}

/// A month paid in crypto is added to the time there is.
#[tokio::test]
async fn a_crypto_month_is_added_to_the_plan_it_is_for() {
    let (none, pro, markets) = (None, Some(Plan::Pro), Some(Plan::Markets));
    for (status, expires, until, paid, after, after_expires, after_until) in [
        ("none", None, None, "markets", markets, Some(31), none),
        (
            "none",
            None,
            None,
            "pro",
            pro,
            Some(31),
            Some(epoch_in_days()),
        ),
        (
            "expired",
            Some(20),
            None,
            "pro",
            pro,
            Some(31),
            Some(epoch_in_days()),
        ),
        (
            "expired",
            Some(20),
            Some(NEVER),
            "markets",
            markets,
            Some(31),
            none,
        ),
        // Renewals in the last days.
        ("active", Some(2), None, "markets", markets, Some(33), none),
        (
            "active",
            Some(2),
            Some(NEVER),
            "pro",
            pro,
            Some(33),
            Some(NEVER),
        ),
        // Markets for a member with Pro: from now for a month, and the twelve
        // days of Pro there were come after it.
        (
            "active",
            Some(12),
            Some(NEVER),
            "markets",
            markets,
            Some(43),
            Some(31),
        ),
        (
            "active",
            Some(12),
            Some(-3),
            "markets",
            markets,
            Some(43),
            Some(31),
        ),
        // ...and another month follows on that one.
        (
            "active",
            Some(14),
            Some(2),
            "markets",
            markets,
            Some(45),
            Some(33),
        ),
        // Pro for a member whose Markets month ends in two days.
        ("active", Some(2), None, "pro", markets, Some(33), Some(2)),
        (
            "active",
            Some(14),
            Some(2),
            "pro",
            markets,
            Some(45),
            Some(2),
        ),
        // The date has passed, the status has not been changed.
        ("active", Some(-2), None, "pro", pro, Some(31), Some(-2)),
        (
            "active",
            Some(-2),
            Some(NEVER),
            "markets",
            markets,
            Some(31),
            none,
        ),
        (
            "active",
            Some(-2),
            Some(-9),
            "markets",
            markets,
            Some(31),
            none,
        ),
        // Without an end.
        ("active", None, None, "pro", markets, none, none),
        (
            "active",
            None,
            Some(NEVER),
            "markets",
            markets,
            none,
            Some(31),
        ),
        ("active", None, Some(NEVER), "pro", pro, none, Some(NEVER)),
    ] {
        let Some((s, _)) = fixture().await else {
            return;
        };
        set_plan(&s, status, "nowpayments", expires, until).await;
        sqlx::query("UPDATE payments SET plan=$1 WHERE id='renewal'")
            .bind(paid)
            .execute(&s.db.pool)
            .await
            .unwrap();
        let _ = apply_now_event(&s, &confirmation(), no_lookup)
            .await
            .unwrap();
        // A month has 28 to 31 days.
        let near = |got: Option<i64>, told: Option<i64>| match (got, told) {
            (Some(got), Some(told)) => (told - 3..=told).contains(&got),
            (got, told) => got == told,
        };
        let (now, now_expires, now_until) = plan(&s).await;
        let told = format!(
            "{status} {expires:?} {until:?}, then a month of {paid}: {now:?} {now_expires:?} {now_until:?}"
        );
        assert_eq!(now, after, "{told}");
        assert!(
            near(now_expires, after_expires) && near(now_until, after_until),
            "{told}"
        );
        // The same notice again adds nothing.
        let _ = apply_now_event(&s, &confirmation(), no_lookup)
            .await
            .unwrap();
        assert_eq!(
            plan(&s).await,
            (now, now_expires, now_until),
            "{told}, again"
        );
        s.db.pool.close().await;
    }
}

/// A checkout completed at Stripe opens the plan of the price it was for, and
/// the partner's share is of that price.
#[tokio::test]
async fn a_pro_checkout_opens_pro_and_is_booked_at_its_price() {
    pro_checkout(true, (7.99, 7.19, 2.88)).await;
    pro_checkout(false, (11.99, 10.79, 4.32)).await;
}

async fn pro_checkout(legacy: bool, expected: (f64, f64, f64)) {
    let Some((s, _)) = fixture().await else {
        return;
    };
    if legacy {
        // A checkout issued by the previous binary may settle after rollout.
        sqlx::query(
            "INSERT INTO payments(id,user_id,provider,external_id,amount,currency,status,plan)
             VALUES ('card','renewing','stripe','cs_first',7.19,'USD','pending','pro')",
        )
        .execute(&s.db.pool)
        .await
        .unwrap();
    } else {
        save_payment(
            &s,
            "renewing",
            "stripe",
            Plan::Pro,
            Plan::Pro.discounted_dollars(10.),
            "cs_first",
            Some("EXAMPLE"),
        )
        .await
        .unwrap();
    }
    let end = Utc::now() + chrono::Duration::days(30);
    complete_checkout(
        &s,
        "cs_first",
        "renewing",
        "sub_new",
        end,
        Plan::Pro,
        Some("EXAMPLE"),
    )
    .await
    .unwrap();
    assert_eq!(
        plan(&s).await,
        (Some(Plan::Pro), Some(30), Some(epoch_in_days()))
    );
    let (original, paid, commission): (f64, f64, f64) = sqlx::query_as(
        "SELECT original_amount::float8, paid_amount::float8, commission_amount::float8 FROM referrals",
    )
    .fetch_one(&s.db.pool)
    .await
    .unwrap();
    assert_eq!((original, paid, commission), expected);
    s.db.pool.close().await;
}

#[tokio::test]
async fn crypto_invoices_settle_at_the_price_quoted_when_issued() {
    for quoted in [7.99, 11.99] {
        let Some((s, _)) = fixture().await else {
            return;
        };
        let mut event = confirmation();
        if quoted == 7.99 {
            sqlx::query("UPDATE payments SET plan='pro', amount=7.99 WHERE id='renewal'")
                .execute(&s.db.pool)
                .await
                .unwrap();
        } else {
            event["invoice_id"] = 123457.into();
            save_payment(
                &s,
                "renewing",
                "nowpayments",
                Plan::Pro,
                Plan::Pro.dollars(),
                "123457",
                None,
            )
            .await
            .unwrap();
        }
        // An event for the other price must not grant the membership.
        event["price_amount"] = json!(if quoted == 7.99 { 11.99 } else { 7.99 });
        assert!(matches!(
            apply_now_event(&s, &event, no_lookup).await,
            Err(Error::Invalid)
        ));
        assert!(!is_member(&s).await);
        event["price_amount"] = quoted.into();
        let _ = apply_now_event(&s, &event, no_lookup).await.unwrap();
        assert_eq!(plan(&s).await.0, Some(Plan::Pro));
        s.db.pool.close().await;
    }
}
