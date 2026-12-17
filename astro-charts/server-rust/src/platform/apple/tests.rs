//! Purchases and notices as the App Store sends them, signed with the test
//! certificates (`signed::tests`) in place of Apple's.
use super::signed::tests::{signed, trust};
use super::*;
use crate::platform::tests::{call, database, drop_database, platform, platform_on};
use chrono::Duration;

/// Apple's record of one period of `subscription`, bought for `account`
/// (`None`: bought outside the app, so without a token).
fn record(
    subscription: &str,
    account: Option<&str>,
    purchased: DateTime<Utc>,
    expires: DateTime<Utc>,
    signed_at: DateTime<Utc>,
) -> Value {
    json!({
        "bundleId": APP,
        "productId": PRO_MONTHLY,
        "environment": "Production",
        "type": "Auto-Renewable Subscription",
        "inAppOwnershipType": "PURCHASED",
        "transactionId": format!("{subscription}{}", purchased.timestamp()),
        "originalTransactionId": subscription,
        "purchaseDate": purchased.timestamp_millis(),
        "expiresDate": expires.timestamp_millis(),
        "signedDate": signed_at.timestamp_millis(),
        "appAccountToken": account.map(|account| account_token(account).to_string()),
    })
}
/// The same record after Apple refunded the period.
fn refunded(mut record: Value, at: DateTime<Utc>) -> Value {
    record["revocationDate"] = at.timestamp_millis().into();
    record["revocationReason"] = 0.into();
    record["signedDate"] = at.timestamp_millis().into();
    record
}
/// The body of a notice of `kind` about `record`.
fn notice_of(kind: &str, record: Option<&Value>) -> Value {
    let mut data = json!({"bundleId": APP, "environment": "Production"});
    if let Some(record) = record {
        data["signedTransactionInfo"] = signed(record).into();
    }
    json!({"signedPayload": signed(&json!({
        "notificationType": kind,
        "notificationUUID": "0c5b2a9e-8f0a-4b61-9d57-3f1b6f0e7a11",
        "version": "2.0",
        "signedDate": Utc::now().timestamp_millis(),
        "data": data,
    }))})
}
const NOBODY: (&str, &str) = ("x-none", "x");

const LIGHT_PATH: &str = "/api/arcana/sanctum/spins";

fn light_pack(member: &str, id: &str, product: &str, env: &str, at: DateTime<Utc>) -> Value {
    json!({
        "bundleId": APP, "environment":env, "type":"Consumable", "quantity":1,
        "productId":format!("{APP}.arcana.{product}"),"inAppOwnershipType":"PURCHASED",
        "signedDate":at.timestamp_millis(), "purchaseDate":at.timestamp_millis(),
        "transactionId":id, "originalTransactionId":id,
        "appAccountToken":account_token(member).to_string()
    })
}

impl Store {
    async fn ball(&self, user: &str, env: &str, mut body: Value) -> (StatusCode, Value) {
        let bearer = format!(
            "Bearer {}",
            self.sessions
                .core
                .auth
                .issue_session(user, "m@example.test")
                .unwrap()
        );
        if body.is_null() {
            return call(
                &self.app,
                "GET",
                &format!("{LIGHT_PATH}?environment={env}"),
                ("authorization", &bearer),
                body,
            )
            .await;
        }
        if body.get("accountId").is_none() {
            body["accountId"] = json!(user);
        }
        body["environment"] = json!(env);
        call(
            &self.app,
            "POST",
            LIGHT_PATH,
            ("authorization", &bearer),
            body,
        )
        .await
    }
    async fn light(&self, body: Value) -> Value {
        let (status, reply) = self.ball("alice", "Production", body).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply["accountId"], "alice");
        assert_eq!(reply["environment"], "Production");
        assert_eq!(reply["success"], true);
        reply
    }
}

fn buy_light(pack: &Value) -> Value {
    json!({"action":"buy","signedTransaction":signed(pack)})
}

#[test]
fn sandbox_app_proof_requires_signed_app_bundle_environment_and_creation_date() {
    let trust = trust();
    let at = now();
    let payload =
        json!({"receiptType":"Sandbox","bundleId":APP,"receiptCreationDate":at.timestamp_millis()});
    let jws = signed(&payload);
    assert!(trust.sandbox_app(&jws, at));
    assert!(trust.open(&jws, at).is_err());
    // The test certificate is not an Apple-issued chain.
    assert!(!super::sandbox_app(&jws, at));
    assert!(!trust.sandbox_app("broken", at));
    assert!(!trust.sandbox_app(
        &signed(&light_pack("ana", "1234", "light20", "Sandbox", at)),
        at
    ));
    for (field, bad) in [
        ("receiptType", json!("Production")),
        ("bundleId", json!("com.example.other")),
        (
            "receiptCreationDate",
            json!((at + Duration::days(1)).timestamp_millis()),
        ),
    ] {
        let mut invalid = payload.clone();
        invalid[field] = bad;
        assert!(!trust.sandbox_app(&signed(&invalid), at));
    }
}

#[tokio::test]
async fn light_upgrade_preserves_the_last_symbol_and_credits_gameplay_across_midnight() {
    let Some(s) = Store::open().await else { return };
    s.account("alice", "none", None, None).await;
    s.account("bob", "none", None, None).await;
    // Simulate the deployed wallet before the collection column was added.
    sqlx::raw_sql(
        "DROP TABLE arcana_light_earned;
        ALTER TABLE arcana_light DROP COLUMN visions;
        INSERT INTO arcana_light(user_id,environment,draws,free,last,revision,dust)
        VALUES ('alice','Production',1,3,'moth',2,4);",
    )
    .execute(&s.db.pool)
    .await
    .unwrap();
    assert_eq!(
        s.db.create_missing_schema().await.unwrap(),
        [super::SPIN_PROGRESS]
    );
    assert!(s.db.create_missing_schema().await.unwrap().is_empty());
    let before = s.light(Value::Null).await;
    assert_eq!(before["visions"], json!(["moth"]));
    assert_eq!(before["spins"], 5);
    // A prior day's completed road was never collected. Both challenges
    // are won today. Concurrent refreshes must deliver all six only once.
    sqlx::query("INSERT INTO arcana_light_earned (user_id,day,kind,slot)
        SELECT 'alice',(now() AT TIME ZONE 'UTC')::date-offset_days,kind,slot
        FROM (VALUES (1,0,1),(1,0,2),(0,0,1),(0,0,2),(0,3,1),(0,3,2)) AS awards(offset_days,kind,slot)")
        .execute(&s.db.pool).await.unwrap();
    let (a, b) = tokio::join!(s.light(Value::Null), s.light(Value::Null));
    assert_eq!(
        a["earnedNow"].as_i64().unwrap() + b["earnedNow"].as_i64().unwrap(),
        6
    );
    for reply in [a, b] {
        assert_eq!(reply["spins"], 11);
        assert_eq!(reply["journeyEarned"], 2);
        assert_eq!(reply["duelEarned"], 2);
        assert_eq!(reply["revision"], 4);
    }
    assert_eq!(s.light(Value::Null).await["earnedNow"], 0);
    assert_eq!(s.ball("bob", "Production", Value::Null).await.1["spins"], 2);
    let beta = s.ball("alice", "Sandbox", Value::Null).await.1;
    assert_eq!(beta["earnedNow"], 6);
    assert_eq!(beta["spins"], 8);
    assert_eq!(beta["visions"], json!([]));
    let after = s.light(json!({"action":"spin","revision":4})).await;
    assert_eq!(after["spins"], 10);
    assert_eq!(after["earnedNow"], 0);
    assert_eq!(after["duelEarned"], 2);
    assert_eq!(after["journeyEarned"], 2);
    let seen = after["visions"].as_array().unwrap();
    assert!(seen.contains(&json!("moth")) && seen.contains(&after["last"]));
    assert_eq!(seen.len(), if after["last"] == "moth" { 1 } else { 2 });
    assert_eq!(s.light(Value::Null).await["visions"], after["visions"]);
    s.close().await;
}

#[tokio::test]
async fn light_visits_spending_and_redemption_are_serialized_and_account_scoped() {
    let Some(s) = Store::open().await else { return };
    s.account("alice", "none", None, None).await;
    assert_eq!(
        call(
            &s.app,
            "GET",
            &format!("{LIGHT_PATH}?environment=Production"),
            NOBODY,
            Value::Null
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        s.ball("alice", "Xcode", Value::Null).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        s.ball("deleted", "Production", Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (one, two) = tokio::join!(s.light(Value::Null), s.light(Value::Null));
    assert_eq!(one, two);
    assert_eq!(
        one,
        json!({"success":true,"accountId":"alice","revision":1,"environment":"Production",
        "spins":2,"freeRemaining":2,"dust":0,"crowns":0,"owned":[],"count":0,"sinceCrown":0,
        "journeyEarned":0,"duelEarned":0,"earnedNow":0,"visions":[]})
    );
    let spin = json!({"action":"spin","revision":1});
    let (a, b) = tokio::join!(s.light(spin.clone()), s.light(spin.clone()));
    assert_ne!(a["applied"], b["applied"]);
    assert_eq!(a["last"], b["last"]);
    assert_eq!(a["count"], 1);
    assert_eq!(a["spins"], 1);
    assert_eq!(b["spins"], 1);
    assert_eq!(s.light(spin).await["applied"], false);
    let spent = s.light(json!({"action":"spin","revision":2})).await;
    assert_eq!(spent["spins"], 0);
    let empty = s.light(json!({"action":"spin","revision":3})).await;
    assert_eq!(empty["applied"], false);
    assert_eq!(empty["revision"], 3);
    assert_eq!(
        s.light(json!({"action":"redeem","prize":"tide","revision":3}))
            .await["applied"],
        false
    );
    for body in [
        json!({"action":"spin","revision":3,"dust":500}),
        json!({"action":"redeem","revision":3,"prize":"magician"}),
        json!({"action":"spin","revision":3,"prize":"storm"}),
        json!({"action":"spin"}),
        json!({"action":"buy","signedTransaction":"fake"}),
    ] {
        assert_eq!(
            s.ball("alice", "Production", body).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        s.ball(
            "alice",
            "Production",
            json!({"action":"spin","revision":3,"accountId":"bob"})
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    sqlx::query(
        "UPDATE arcana_light SET visited=visited-1, crowns=9,dust=204 WHERE user_id='alice'",
    )
    .execute(&s.db.pool)
    .await
    .unwrap();
    let mut latest = s.light(Value::Null).await;
    assert_eq!(latest["revision"], 4);
    assert_eq!(latest["spins"], 2);
    for prize in [
        "tide", "eclipse", "ember", "opal", "nova", "umbra", "vision", "vision",
    ] {
        let request = json!({"revision":latest["revision"],"action":"redeem","prize":prize});
        let (a, b) = tokio::join!(s.light(request.clone()), s.light(request));
        assert_ne!(a["applied"], b["applied"]);
        assert_eq!(a["revision"], b["revision"]);
        latest = a;
        if prize != "vision" {
            let again = s
                .light(json!({"revision":latest["revision"],"action":"redeem","prize":prize}))
                .await;
            assert_eq!(again["applied"], false);
        }
    }
    assert_eq!(
        latest["owned"],
        json!(["tide", "eclipse", "ember", "opal", "nova", "umbra"])
    );
    assert_eq!(latest["spins"], 4);
    assert_eq!(latest["dust"], 0);
    assert_eq!(latest["crowns"], 0);
    assert_eq!(latest["count"], 2);
    assert_eq!(latest["revision"], 12);
    let denied = s
        .light(json!({"action":"redeem","prize":"vision","revision":12}))
        .await;
    assert_eq!(denied["applied"], false);
    assert_eq!(denied["spins"], 4);
    s.close().await;
}

#[tokio::test]
async fn light_storekit_requires_signed_account_bound_products_and_separate_wallets() {
    let Some(s) = Store::open().await else { return };
    s.account("alice", "none", None, None).await;
    s.account("bob", "none", None, None).await;
    let at = now() - days(1);
    let good = light_pack("alice", "T100", "light10", "Production", at);
    for (field, wrong) in [
        ("type", json!("Non-Consumable")),
        ("bundleId", json!("other.app")),
        ("productId", json!(PRO_MONTHLY)),
        ("environment", json!("Xcode")),
        ("quantity", json!(2)),
        ("inAppOwnershipType", json!("FAMILY_SHARED")),
        ("appAccountToken", Value::Null),
        ("transactionId", json!("")),
        ("expiresDate", json!(at.timestamp_millis())),
    ] {
        let mut bad = good.clone();
        bad[field] = wrong;
        let (code, _) = s.ball("alice", "Production", buy_light(&bad)).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{field}");
    }
    assert_eq!(
        s.ball("bob", "Production", buy_light(&good)).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        s.ball("alice", "Sandbox", buy_light(&good)).await.0,
        StatusCode::FORBIDDEN
    );
    let mut total = 2;
    let mut revision = 1;
    s.light(Value::Null).await;
    for (product, n) in [
        ("light10", 10),
        ("light20", 20),
        ("light30", 40),
        ("light60", 100),
        ("light100", 200),
    ] {
        let pack = light_pack("alice", product, product, "Production", at);
        let (a, b) = tokio::join!(s.light(buy_light(&pack)), s.light(buy_light(&pack)));
        assert_ne!(a["applied"], b["applied"]);
        total += n;
        revision += 1;
        assert_eq!(a["spins"], total);
        assert_eq!(a["freeRemaining"], 2);
        assert_eq!(a["revision"], revision);
        assert_eq!(b["spins"], total);
        assert_eq!(b["revision"], revision);
        assert_eq!(
            s.notify("ONE_TIME_CHARGE", Some(&pack)).await.0,
            StatusCode::OK
        );
        assert_eq!(s.light(Value::Null).await["spins"], total);
    }
    let sandbox = light_pack("alice", "light10", "light10", "Sandbox", at);
    let (_, blank) = s.ball("alice", "Sandbox", Value::Null).await;
    assert_eq!(blank["spins"], 2);
    let (status, beta) = s.ball("alice", "Sandbox", buy_light(&sandbox)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(beta["spins"], 12);
    assert_eq!(s.light(Value::Null).await["spins"], 372);
    assert_eq!(s.ball("bob", "Production", Value::Null).await.1["spins"], 2);
    assert!(!s.membership("alice").await.3);
    s.close().await;
}

#[tokio::test]
async fn light_refunds_remove_only_unspent_charges_and_cannot_be_undone_by_replay() {
    let Some(s) = Store::open().await else { return };
    s.account("alice", "none", None, None).await;
    let at = now() - days(5);
    let purchased = light_pack("alice", "packA", "light10", "Production", at);
    let (notice, buy) = tokio::join!(
        s.notify("ONE_TIME_CHARGE", Some(&purchased)),
        s.light(buy_light(&purchased))
    );
    assert_eq!(notice.0, StatusCode::OK);
    assert_eq!(buy["spins"], 10);
    let mut latest = s.light(Value::Null).await;
    assert_eq!(latest["spins"], 12);
    for _ in 0..5 {
        latest = s
            .light(json!({"action":"spin","revision":latest["revision"]}))
            .await;
    }
    assert_eq!(latest["spins"], 7);
    let other = light_pack("alice", "packB", "light20", "Production", at + days(1));
    assert_eq!(s.light(buy_light(&other)).await["spins"], 27);
    let mut part = refunded(purchased.clone(), at + days(1));
    part["revocationPercentage"] = json!(50_000);
    assert_eq!(s.notify("REFUND", Some(&part)).await.0, StatusCode::OK);
    assert_eq!(s.light(Value::Null).await["spins"], 22);
    let refund = refunded(purchased.clone(), at + days(2));
    assert_eq!(s.notify("REFUND", Some(&refund)).await.0, StatusCode::OK);
    let after = s.light(Value::Null).await;
    assert_eq!(after["spins"], 20);
    assert_eq!(after["dust"], latest["dust"]);
    assert_eq!(s.notify("REFUND", Some(&refund)).await.0, StatusCode::OK);
    assert_eq!(s.light(buy_light(&purchased)).await["applied"], false);
    let mut later = purchased.clone();
    later["signedDate"] = json!((at + days(3)).timestamp_millis());
    assert_eq!(s.light(buy_light(&later)).await["applied"], false);
    assert_eq!(s.light(Value::Null).await, after);
    assert_eq!(
        s.notify("REFUND_REVERSED", Some(&later)).await.0,
        StatusCode::OK
    );
    assert_eq!(s.notify("REFUND", Some(&refund)).await.0, StatusCode::OK);
    assert_eq!(s.light(Value::Null).await["spins"], 27);
    let early = light_pack("alice", "packC", "light100", "Production", at);
    let reversed = refunded(early.clone(), at + days(1));
    assert_eq!(s.notify("REFUND", Some(&reversed)).await.0, StatusCode::OK);
    let ignored = s.light(buy_light(&early)).await;
    assert_eq!(ignored["spins"], 27);
    assert_eq!(ignored["applied"], false);
    s.close().await;
}

/// The routes over a test database, believing the test certificates.
struct Store {
    db: super::super::Database,
    app: Router,
    sessions: Platform,
}
impl Store {
    async fn open() -> Option<Self> {
        let Some(db) = database().await else {
            eprintln!(
                "Skipped database integration: set PLATFORM_TEST_DATABASE_URL to a disposable loopback database"
            );
            return None;
        };
        db.init_audio_briefings().await.unwrap();
        let (s, _) = platform_on(db.clone());
        Some(Self {
            db,
            app: routes(Arc::new(trust())).with_state(s.clone()),
            sessions: s,
        })
    }
    /// An account as the other ways of paying leave one.
    async fn account(
        &self,
        id: &str,
        status: &str,
        provider: Option<&str>,
        expires: Option<DateTime<Utc>>,
    ) {
        sqlx::query("INSERT INTO users(id,email,subscription_status,subscription_provider,subscription_expires_at) VALUES($1,$1||'@example.test',$2,$3,$4)")
            .bind(id)
            .bind(status)
            .bind(provider)
            .bind(expires.map(|at| at.naive_utc()))
            .execute(&self.db.pool)
            .await
            .unwrap();
    }
    /// The app of `member` hands a record in.
    async fn hand_in(&self, member: &str, record: &Value) -> (StatusCode, Value) {
        let bearer = format!(
            "Bearer {}",
            self.sessions
                .core
                .auth
                .issue_session(member, "m@example.test")
                .unwrap()
        );
        call(
            &self.app,
            "POST",
            "/api/apple/transactions",
            ("authorization", &bearer),
            json!({"signedTransaction": signed(record)}),
        )
        .await
    }
    /// Apple sends a notice.
    async fn notify(&self, kind: &str, record: Option<&Value>) -> (StatusCode, Value) {
        let body = notice_of(kind, record);
        call(&self.app, "POST", "/api/apple/notifications", NOBODY, body).await
    }
    /// An account's status, provider and end, and whether that is Pro now.
    async fn membership(&self, id: &str) -> (String, Option<String>, Option<DateTime<Utc>>, bool) {
        let row = sqlx::query("SELECT subscription_status,subscription_provider,subscription_expires_at FROM users WHERE id=$1")
            .bind(id)
            .fetch_one(&self.db.pool)
            .await
            .unwrap();
        let expires: Option<chrono::NaiveDateTime> = row.get("subscription_expires_at");
        let member = self.db.membership(id).await.unwrap().unwrap();
        (
            row.get("subscription_status"),
            row.get("subscription_provider"),
            expires.map(|at| at.and_utc()),
            member.has_subscription_at(Utc::now()),
        )
    }
    /// Whose membership a subscription pays for.
    async fn holder(&self, subscription: &str) -> Option<String> {
        sqlx::query_scalar(
            "SELECT user_id FROM apple_subscriptions WHERE original_transaction_id=$1",
        )
        .bind(subscription)
        .fetch_optional(&self.db.pool)
        .await
        .unwrap()
    }
    async fn close(self) {
        drop(self.app);
        drop(self.sessions);
        drop_database(self.db).await;
    }
}
/// Whole milliseconds, as Apple writes a moment and the database keeps one.
fn now() -> DateTime<Utc> {
    DateTime::from_timestamp_millis(Utc::now().timestamp_millis()).unwrap()
}
fn days(n: i64) -> Duration {
    Duration::days(n)
}

/// The iPhone app's own test holds `ProSubscription.accountToken` to the same
/// identifier and the same token (`ModelTests.swift` in AstradiaKit).
#[test]
fn the_purchase_token_is_the_one_the_app_computes() {
    assert_eq!(
        account_token("user_1795816785904_949c1bf0e09546bdaa20fbabcec7fef9").to_string(),
        "d6401d23-a26b-8916-a8f4-067c0ceca32c"
    );
    assert_ne!(account_token("alice"), account_token("alicf"));
}
/// `ProStore.deliver` sends the signed record and nothing else; Apple may add
/// to what it sends.
#[test]
fn the_app_sends_the_signed_record_only_and_apple_what_it_likes() {
    let read: Purchase = serde_json::from_value(json!({"signedTransaction":"a.b.c"})).unwrap();
    assert_eq!(read.signed_transaction, "a.b.c");
    let extra = json!({"signedTransaction":"a.b.c","account":"another"});
    assert!(serde_json::from_value::<Purchase>(extra).is_err());
    let notice: Notice =
        serde_json::from_value(json!({"signedPayload":"a.b.c","added":"later"})).unwrap();
    assert_eq!(notice.signed_payload, "a.b.c");
}
#[test]
fn only_a_period_of_a_plan_is_read() {
    let at = now();
    let good = record("2000000123456789", Some("alice"), at, at + days(30), at);
    let read = |record: &Value| period(record.to_string().as_bytes());
    assert_eq!(
        read(&good).unwrap(),
        Period {
            plan: Plan::Pro,
            subscription: "2000000123456789".into(),
            environment: "Production".into(),
            transaction: format!("2000000123456789{}", at.timestamp()),
            purchased: at,
            signed: at,
            expires: at + days(30),
            revoked: None,
            account: Some(account_token("alice")),
        }
    );
    let changed = |field: &str, value: Value| {
        let mut record = good.clone();
        record[field] = value;
        record
    };
    // A refund is read, and so is the sandbox that App Review buys in.
    assert_eq!(
        read(&refunded(good.clone(), at + days(1))).unwrap().revoked,
        Some(at + days(1))
    );
    assert!(read(&changed("environment", "Sandbox".into())).is_ok());
    // A purchase without a token: started again from the App Store itself.
    for token in [Value::Null, "".into()] {
        assert_eq!(
            read(&changed("appAccountToken", token)).unwrap().account,
            None
        );
    }
    assert_eq!(
        read(&changed("productId", MARKETS_MONTHLY.into()))
            .unwrap()
            .plan,
        Plan::Markets
    );
    // Not this app, not this product, Xcode's own store, no end, and
    // identifiers and a token that are not what Apple writes.
    for (field, value) in [
        ("bundleId", json!("xyz.astradia.other")),
        ("productId", json!("xyz.astradia.app.coins")),
        ("environment", json!("Xcode")),
        ("expiresDate", Value::Null),
        ("purchaseDate", json!("yesterday")),
        ("transactionId", json!("")),
        ("originalTransactionId", json!("1'; DROP TABLE users;--")),
        ("originalTransactionId", json!("9".repeat(65))),
        ("appAccountToken", json!("alice")),
    ] {
        assert_eq!(
            read(&changed(field, value.clone())).err(),
            Some(Error::Invalid),
            "{field} {value}"
        );
    }
    assert_eq!(period(b"not json").err(), Some(Error::Invalid));
}

/// Through the service's whole router, where Apple's root is the one
/// believed: a record signed by anyone else changes nothing, and the two
/// routes are guarded as they should be.
#[tokio::test]
async fn nothing_signed_by_anyone_but_apple_is_believed() {
    let s = platform();
    let bearer = format!(
        "Bearer {}",
        s.core
            .auth
            .issue_session("member", "m@example.test")
            .unwrap()
    );
    let member = ("authorization", bearer.as_str());
    let app = crate::platform::router(s);
    let at = now();
    let record = record("2000000123456789", Some("member"), at, at + days(30), at);
    let purchase = json!({"signedTransaction": signed(&record)});
    let invalid = json!({"success":false,"error":"Invalid request"});
    let transactions = "/api/apple/transactions";
    // A purchase needs a session.
    let (status, _) = call(&app, "POST", transactions, NOBODY, purchase.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // One that Apple did not sign is refused before the database is asked
    // anything, with an answer the app can show and act on.
    for body in [purchase, json!({"signedTransaction":"a.b.c"})] {
        let (status, reply) = call(&app, "POST", transactions, member, body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(reply["code"], "APPLE_PURCHASE_NOT_CONFIRMED");
    }
    let (status, reply) = call(&app, "POST", transactions, member, json!({})).await;
    assert_eq!((status, reply), (StatusCode::BAD_REQUEST, invalid.clone()));
    // A notice needs none, and is refused unless Apple signed it.
    let body = notice_of("DID_RENEW", Some(&record));
    let (status, _) = call(&app, "POST", "/api/apple/notifications", NOBODY, body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, reply) = call(&app, "POST", "/api/apple/notifications", NOBODY, json!({})).await;
    assert_eq!((status, reply), (StatusCode::BAD_REQUEST, invalid));
}

#[tokio::test]
async fn a_purchase_makes_the_account_pro_and_apple_keeps_it_so() {
    let Some(store) = Store::open().await else {
        return;
    };
    let t = now();
    store.account("alice", "none", None, None).await;
    store.account("bob", "none", None, None).await;
    let subscription = "390000111111111";
    // Bought twenty days ago, paid for another ten.
    let first = record(
        subscription,
        Some("alice"),
        t - days(20),
        t + days(10),
        t - days(20),
    );
    let pro_until = |end: DateTime<Utc>| {
        (
            "active".to_owned(),
            Some("apple".to_owned()),
            Some(end),
            true,
        )
    };

    // The app hands it in: Pro, to the end Apple names. Twice changes nothing.
    for _ in 0..2 {
        let (status, reply) = store.hand_in("alice", &first).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply["subscriptionActive"], true);
        assert_eq!(store.membership("alice").await, pro_until(t + days(10)));
    }
    // It is alice's. Another account that hands it in gets nothing.
    let (status, reply) = store.hand_in("bob", &first).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(reply["code"], "APPLE_PURCHASE_OTHER_ACCOUNT");
    assert!(!store.membership("bob").await.3);
    assert_eq!(store.holder(subscription).await.as_deref(), Some("alice"));

    // Apple renews with no app open, and says so.
    let second = record(subscription, Some("alice"), t + days(10), t + days(40), t);
    let (status, reply) = store.notify("DID_RENEW", Some(&second)).await;
    assert_eq!((status, reply), (StatusCode::OK, json!({"received":true})));
    assert_eq!(store.membership("alice").await, pro_until(t + days(40)));
    // A late copy of the month before changes nothing.
    let (status, reply) = store.hand_in("alice", &first).await;
    assert_eq!(
        (status, &reply["subscriptionActive"]),
        (StatusCode::OK, &json!(true))
    );
    assert_eq!(store.membership("alice").await, pro_until(t + days(40)));

    // Apple refunds the running period: the time it paid for is not owed.
    let refund = refunded(second.clone(), t + Duration::seconds(1));
    assert_eq!(
        store.notify("REFUND", Some(&refund)).await.0,
        StatusCode::OK
    );
    let (status, provider, _, pro) = store.membership("alice").await;
    assert_eq!(
        (status.as_str(), provider.as_deref(), pro),
        ("expired", Some("apple"), false)
    );
    // The record signed before the refund does not bring it back...
    let (status, reply) = store.hand_in("alice", &second).await;
    assert_eq!(
        (status, &reply["subscriptionActive"]),
        (StatusCode::OK, &json!(false))
    );
    // ...and Apple taking the refund back does.
    let mut restored = second.clone();
    restored["signedDate"] = (t + Duration::seconds(2)).timestamp_millis().into();
    assert_eq!(
        store.notify("REFUND_REVERSED", Some(&restored)).await.0,
        StatusCode::OK
    );
    assert_eq!(store.membership("alice").await, pro_until(t + days(40)));

    // A period that has run out is stored and grants nothing: the end the
    // membership already had is what lets it lapse.
    let lapsed = record(
        "390000222222222",
        Some("bob"),
        t - days(40),
        t - days(10),
        t - days(40),
    );
    let (status, reply) = store.hand_in("bob", &lapsed).await;
    assert_eq!(
        (status, &reply["subscriptionActive"]),
        (StatusCode::OK, &json!(false))
    );
    assert_eq!(store.membership("bob").await.0, "none");
    assert_eq!(
        store.holder("390000222222222").await.as_deref(),
        Some("bob")
    );
    store.close().await;
}

#[tokio::test]
async fn a_notice_is_enough_and_one_about_nobody_is_only_acknowledged() {
    let Some(store) = Store::open().await else {
        return;
    };
    let t = now();
    store.account("dave", "none", None, None).await;
    let received = (StatusCode::OK, json!({"received":true}));
    // Apple's notice of a purchase comes before the app has handed it in, or
    // the app never does: the token names the account all the same.
    let bought = record("390000333333333", Some("dave"), t, t + days(30), t);
    assert_eq!(store.notify("SUBSCRIBED", Some(&bought)).await, received);
    let (status, provider, expires, pro) = store.membership("dave").await;
    assert_eq!(
        (status.as_str(), provider.as_deref(), expires, pro),
        ("active", Some("apple"), Some(t + days(30)), true)
    );
    // A token that names no account, a purchase without one that nobody has
    // handed in, a notice with no record, and one about something else this
    // developer sells: acknowledged, so that Apple stops sending them.
    let stranger = record("390000444444444", Some("nobody-here"), t, t + days(30), t);
    let untold = record("390000555555555", None, t, t + days(30), t);
    let mut other = bought.clone();
    other["productId"] = "xyz.astradia.app.coins".into();
    for (kind, record) in [
        ("SUBSCRIBED", Some(&stranger)),
        ("DID_RENEW", Some(&untold)),
        ("TEST", None),
        ("ONE_TIME_CHARGE", Some(&other)),
    ] {
        assert_eq!(store.notify(kind, record).await, received, "{kind}");
    }
    assert_eq!(store.holder("390000444444444").await, None);
    assert_eq!(store.holder("390000555555555").await, None);
    // A notice whose record Apple did not sign is not acknowledged.
    let mut body = notice_of("DID_RENEW", Some(&bought));
    body["signedPayload"] = format!("{}x", body["signedPayload"].as_str().unwrap()).into();
    let (status, _) = call(&store.app, "POST", "/api/apple/notifications", NOBODY, body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    store.close().await;
}

#[tokio::test]
async fn a_subscription_pays_for_one_account_at_a_time() {
    let Some(store) = Store::open().await else {
        return;
    };
    let t = now();
    for id in ["erin", "frank", "gina"] {
        store.account(id, "none", None, None).await;
    }
    // Started again from the App Store's own page, so without a token: it is
    // the account's that hands it in first, and no other's after that.
    let outside = "390000666666666";
    let first = record(outside, None, t, t + days(30), t);
    assert_eq!(store.hand_in("erin", &first).await.0, StatusCode::OK);
    assert_eq!(store.hand_in("frank", &first).await.0, StatusCode::CONFLICT);
    assert!(!store.membership("frank").await.3);
    // Apple's notice of its renewal finds the account by the subscription.
    let renewal = record(outside, None, t + days(30), t + days(60), t);
    assert_eq!(
        store.notify("DID_RENEW", Some(&renewal)).await.0,
        StatusCode::OK
    );
    assert_eq!(store.membership("erin").await.2, Some(t + days(60)));

    // One Apple account, two Astradia accounts. Gina's subscription ran out
    // a month ago. The same Apple account now buys again signed in as frank:
    // Apple keeps the subscription's identifier, and the token says frank.
    let shared = "390000777777777";
    let ginas = record(
        shared,
        Some("gina"),
        t - days(60),
        t - days(30),
        t - days(60),
    );
    assert_eq!(store.hand_in("gina", &ginas).await.0, StatusCode::OK);
    assert_eq!(store.holder(shared).await.as_deref(), Some("gina"));
    let franks = record(shared, Some("frank"), t, t + days(30), t);
    // Handed in from gina's session it is refused: the token is frank's.
    assert_eq!(store.hand_in("gina", &franks).await.0, StatusCode::CONFLICT);
    let (status, reply) = store.hand_in("frank", &franks).await;
    assert_eq!(
        (status, &reply["subscriptionActive"]),
        (StatusCode::OK, &json!(true))
    );
    assert_eq!(store.holder(shared).await.as_deref(), Some("frank"));
    assert!(!store.membership("gina").await.3);
    // Its renewal, by notice, is frank's too.
    let renewal = record(shared, Some("frank"), t + days(30), t + days(60), t);
    assert_eq!(
        store.notify("DID_RENEW", Some(&renewal)).await.0,
        StatusCode::OK
    );
    assert_eq!(store.membership("frank").await.2, Some(t + days(60)));
    assert!(!store.membership("gina").await.3);
    store.close().await;
}

#[tokio::test]
async fn what_was_paid_another_way_is_left_alone() {
    let Some(store) = Store::open().await else {
        return;
    };
    let t = now();
    // Paid in crypto for another ten days; a membership without an end.
    store
        .account("carol", "active", Some("nowpayments"), Some(t + days(10)))
        .await;
    store.account("lifer", "active", None, None).await;
    let crypto_end = store.membership("carol").await.2;

    // An App Store period that ends sooner changes nothing about it...
    let short = record("390000810000000", Some("carol"), t, t + days(5), t);
    assert_eq!(store.hand_in("carol", &short).await.0, StatusCode::OK);
    let (status, provider, expires, pro) = store.membership("carol").await;
    assert_eq!(
        (status.as_str(), provider.as_deref(), expires, pro),
        ("active", Some("nowpayments"), crypto_end, true)
    );
    // ...and a refund of it takes nothing away.
    let refund = refunded(short, t + Duration::seconds(1));
    assert_eq!(
        store.notify("REFUND", Some(&refund)).await.0,
        StatusCode::OK
    );
    assert!(store.membership("carol").await.3);
    // One that runs further makes the App Store the provider, to its end.
    let long = record("390000820000000", Some("carol"), t, t + days(40), t);
    assert_eq!(store.hand_in("carol", &long).await.0, StatusCode::OK);
    let (_, provider, expires, _) = store.membership("carol").await;
    assert_eq!(
        (provider.as_deref(), expires),
        (Some("apple"), Some(t + days(40)))
    );

    // A second App Store subscription on the same account (another Apple
    // account in the household), paid for twenty days. A refund of the
    // longer one leaves the membership running as far as this one is paid;
    // a refund of both ends it.
    let other = record("390000830000000", Some("carol"), t, t + days(20), t);
    assert_eq!(store.hand_in("carol", &other).await.0, StatusCode::OK);
    assert_eq!(store.membership("carol").await.2, Some(t + days(40)));
    let refund = refunded(long, t + Duration::seconds(1));
    assert_eq!(
        store.notify("REFUND", Some(&refund)).await.0,
        StatusCode::OK
    );
    let (status, provider, expires, pro) = store.membership("carol").await;
    assert_eq!(
        (status.as_str(), provider.as_deref(), expires, pro),
        ("active", Some("apple"), Some(t + days(20)), true)
    );
    let refund = refunded(other, t + Duration::seconds(1));
    assert_eq!(
        store.notify("REFUND", Some(&refund)).await.0,
        StatusCode::OK
    );
    let (status, _, _, pro) = store.membership("carol").await;
    assert_eq!((status.as_str(), pro), ("expired", false));

    // A membership without an end keeps having none, and its provider.
    let period = record("390000840000000", Some("lifer"), t, t + days(30), t);
    assert_eq!(store.hand_in("lifer", &period).await.0, StatusCode::OK);
    let refund = refunded(period, t + Duration::seconds(1));
    assert_eq!(
        store.notify("REFUND", Some(&refund)).await.0,
        StatusCode::OK
    );
    assert_eq!(
        store.membership("lifer").await,
        ("active".to_owned(), None, None, true)
    );
    store.close().await;
}

/// A member moves between the two plans in the App Store: one subscription,
/// whose periods are of one plan or the other.
#[tokio::test]
async fn a_subscription_moves_between_the_plans_and_back() {
    let Some(store) = Store::open().await else {
        return;
    };
    let t = now();
    let of =
        |plan: Plan, purchased: DateTime<Utc>, expires: DateTime<Utc>, signed: DateTime<Utc>| {
            let mut record = record("390000900000000", Some("iris"), purchased, expires, signed);
            record["productId"] = match plan {
                Plan::Pro => PRO_MONTHLY,
                Plan::Markets => MARKETS_MONTHLY,
            }
            .into();
            record
        };
    store.account("iris", "none", None, None).await;
    // Both dates of the membership, and what it opens now.
    let has = || async {
        let until: Option<chrono::NaiveDateTime> =
            sqlx::query_scalar("SELECT markets_until FROM users WHERE id='iris'")
                .fetch_one(&store.db.pool)
                .await
                .unwrap();
        let member = store.db.membership("iris").await.unwrap().unwrap();
        (
            member.plan_at(Utc::now()),
            store.membership("iris").await.2,
            until.map(|at| at.and_utc()),
        )
    };
    let never = DateTime::from_timestamp(0, 0);

    // Pro for a month, ten days ago.
    let pro = of(Plan::Pro, t - days(10), t + days(20), t - days(10));
    let (status, reply) = store.hand_in("iris", &pro).await;
    assert_eq!(
        (status, &reply["plan"]),
        (StatusCode::OK, &json!("pro")),
        "{reply}"
    );
    assert_eq!(has().await, (Some(Plan::Pro), Some(t + days(20)), never));
    // Markets from today. Apple gives back the days of Pro that are left.
    let markets = of(Plan::Markets, t, t + days(30), t);
    let (status, reply) = store.hand_in("iris", &markets).await;
    assert_eq!(
        (status, &reply["plan"]),
        (StatusCode::OK, &json!("markets")),
        "{reply}"
    );
    assert_eq!(has().await, (Some(Plan::Markets), Some(t + days(30)), None));
    // The month of Pro handed in again, late, changes nothing.
    assert_eq!(store.hand_in("iris", &pro).await.1["plan"], "markets");
    assert_eq!(has().await, (Some(Plan::Markets), Some(t + days(30)), None));
    // Back to Pro at the next period: Markets until this one would have ended.
    let back = of(
        Plan::Pro,
        t + days(30),
        t + days(60),
        t + Duration::seconds(1),
    );
    assert_eq!(
        store.notify("DID_RENEW", Some(&back)).await.0,
        StatusCode::OK
    );
    assert_eq!(
        has().await,
        (Some(Plan::Markets), Some(t + days(60)), Some(t + days(30)))
    );
    // That period refunded, with a second subscription of the household on
    // Pro still paid for: the membership is what that one pays for.
    let mut second = record("390000910000000", Some("iris"), t, t + days(15), t);
    second["productId"] = PRO_MONTHLY.into();
    assert_eq!(store.hand_in("iris", &second).await.0, StatusCode::OK);
    let refund = refunded(back, t + Duration::seconds(2));
    assert_eq!(
        store.notify("REFUND", Some(&refund)).await.0,
        StatusCode::OK
    );
    assert_eq!(has().await, (Some(Plan::Pro), Some(t + days(15)), never));
    // And with one on Markets: both.
    let mut third = record("390000920000000", Some("iris"), t, t + days(12), t);
    third["productId"] = MARKETS_MONTHLY.into();
    assert_eq!(store.hand_in("iris", &third).await.0, StatusCode::OK);
    assert_eq!(
        has().await,
        (Some(Plan::Markets), Some(t + days(15)), Some(t + days(12)))
    );
    let mut longer = record("390000930000000", Some("iris"), t, t + days(40), t);
    longer["productId"] = MARKETS_MONTHLY.into();
    assert_eq!(store.hand_in("iris", &longer).await.0, StatusCode::OK);
    assert_eq!(has().await, (Some(Plan::Markets), Some(t + days(40)), None));
    let refund = refunded(longer, t + Duration::seconds(3));
    assert_eq!(
        store.notify("REFUND", Some(&refund)).await.0,
        StatusCode::OK
    );
    assert_eq!(
        has().await,
        (Some(Plan::Markets), Some(t + days(15)), Some(t + days(12)))
    );
    store.close().await;
}

/// What an older instance wrote has no plan, and was the one plan there was.
#[tokio::test]
async fn a_subscription_without_a_plan_is_of_markets() {
    let Some(store) = Store::open().await else {
        return;
    };
    let t = now();
    store.account("jo", "none", None, None).await;
    for (id, ends) in [("390000940000000", 20), ("390000950000000", 40)] {
        let mut period = record(id, Some("jo"), t, t + days(ends), t);
        period["productId"] = MARKETS_MONTHLY.into();
        assert_eq!(store.hand_in("jo", &period).await.0, StatusCode::OK);
    }
    sqlx::query("UPDATE apple_subscriptions SET plan=NULL")
        .execute(&store.db.pool)
        .await
        .unwrap();
    let mut longer = record("390000950000000", Some("jo"), t, t + days(40), t);
    longer["productId"] = MARKETS_MONTHLY.into();
    let refund = refunded(longer, t + Duration::seconds(1));
    assert_eq!(
        store.notify("REFUND", Some(&refund)).await.0,
        StatusCode::OK
    );
    let member = store.db.membership("jo").await.unwrap().unwrap();
    assert_eq!(member.plan_at(Utc::now()), Some(Plan::Markets));
    assert_eq!(store.membership("jo").await.2, Some(t + days(20)));
    store.close().await;
}
