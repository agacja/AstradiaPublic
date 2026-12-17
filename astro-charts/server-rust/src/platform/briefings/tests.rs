use super::*;
use axum::{body::Body, extract::Query, http::Request, routing::post};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn voice() -> Voice {
    Voice {
        key: "local-test-only".into(),
        id: "agacja-test".into(),
        model: "eleven_multilingual_v2".into(),
        endpoint: "http://127.0.0.1:1/".into(),
    }
}
fn day() -> Value {
    json!({"date": Utc::now().date_naive(), "overallLabel":"Excellent day", "financialLabel":"Neutral for money", "aspects":[{"score":1,"plain":"Small theme."},{"score":-8,"plain":"Strong theme."},{"score":5,"plain":"Second theme."}], "moneyHouseTransits":[], "retrogrades":[], "moonPhase":"waxing_gibbous"})
}
#[test]
fn script_uses_existing_analysis_and_invalidates_changed_inputs() {
    let mut v = voice();
    let draft = build(&day(), "profile-a", &v).unwrap();
    assert!(draft.transcript.contains("an excellent day"));
    assert!(draft.transcript.contains("waxing gibbous"));
    assert!(!draft.transcript.contains("Small theme"));
    assert!(draft.transcript.contains("not a market forecast"));
    assert!(draft.transcript.contains("not financial advice"));
    assert_eq!(draft.id, build(&day(), "profile-a", &v).unwrap().id);
    assert_ne!(draft.id, build(&day(), "profile-b", &v).unwrap().id);
    v.id = "different-voice".into();
    assert_ne!(draft.id, build(&day(), "profile-a", &v).unwrap().id);
    let mut huge = day();
    huge["aspects"][1]["plain"] = "a".repeat(3501).into();
    assert!(build(&huge, "a", &v).is_err());
}

async fn provider(app: Router) -> (String, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let handle = tokio::spawn(async {
        axum::serve(listener, app).await.unwrap();
    });
    (url, handle)
}
#[tokio::test]
async fn provider_request_is_bounded_and_errors_are_private() {
    let client = crate::security::http_client().unwrap();
    for (status, mime, bytes) in [
        (StatusCode::OK, "audio/mpeg", vec![1, 2, 3]),
        (
            StatusCode::OK,
            "application/json",
            b"private provider data".to_vec(),
        ),
        (
            StatusCode::UNAUTHORIZED,
            "audio/mpeg",
            b"private billing details".to_vec(),
        ),
        (StatusCode::OK, "audio/mpeg", vec![]),
        (StatusCode::OK, "audio/mpeg", vec![0; MAX_AUDIO_BYTES + 1]),
        (StatusCode::TEMPORARY_REDIRECT, "audio/mpeg", vec![1]),
    ] {
        let expected_ok = status == StatusCode::OK && mime == "audio/mpeg" && bytes.len() == 3;
        let app = Router::new().route(
            "/agacja-test",
            post(
                move |h: HeaderMap,
                      Query(q): Query<std::collections::HashMap<String, String>>,
                      Json(body): Json<Value>| async move {
                    assert_eq!(h["xi-api-key"], "local-test-only");
                    assert_eq!(q["output_format"], "mp3_44100_128");
                    assert_eq!(body["model_id"], "eleven_multilingual_v2");
                    assert_eq!(body["text"], "Daily reading.");
                    assert_eq!(body.as_object().unwrap().len(), 3);
                    (
                        status,
                        [
                            ("content-type", mime),
                            ("location", "http://127.0.0.1:1/forbidden"),
                        ],
                        bytes,
                    )
                },
            ),
        );
        let (url, task) = provider(app).await;
        let mut v = voice();
        v.endpoint = url;
        let result = synthesize(&client, &v, "Daily reading.").await;
        assert_eq!(result.is_ok(), expected_ok);
        if let Err(error) = result {
            assert_eq!(error.0, StatusCode::BAD_GATEWAY);
            assert!(!error.1.contains("private"));
        }
        task.abort();
    }
}

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: &str,
) -> (StatusCode, Vec<u8>) {
    let mut req = Request::builder().uri(path).method(method);
    if let Some(token) = token {
        req = req.header("authorization", format!("Bearer {token}"));
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_owned())).unwrap())
        .await
        .unwrap();
    (
        res.status(),
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
}
fn json_body(result: &(StatusCode, Vec<u8>)) -> Value {
    serde_json::from_slice(&result.1).unwrap()
}

#[tokio::test]
async fn adding_the_list_price_preserves_outstanding_invoices() {
    use crate::platform::tests::{database, drop_database};
    let Some(db) = database().await else {
        return;
    };
    db.create_missing_schema().await.unwrap();
    sqlx::raw_sql(
        "ALTER TABLE payments DROP COLUMN list_price_cents;
         INSERT INTO payments(id,provider,amount,currency,status,plan)
         VALUES ('old','nowpayments',7.19,'USD','pending','pro');",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        db.create_missing_schema().await.unwrap(),
        [PAYMENT_LIST_PRICE]
    );
    let row: (f64, Option<i32>) = sqlx::query_as(
        "SELECT amount::float8, list_price_cents FROM payments WHERE id='old' AND status='pending'",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(row, (7.19, None));
    assert!(db.create_missing_schema().await.unwrap().is_empty());
    drop_database(db).await;
}

/// The first start runs what is pending; every later start finds nothing
/// pending, issues no DDL, and so can never wait on (or queue everyone else
/// behind) a lock on `users`.
#[tokio::test]
async fn only_the_first_start_issues_ddl_and_later_starts_never_lock_users() {
    use crate::platform::tests::{database, drop_database};
    let Some(db) = database().await else {
        return;
    };
    let pool = &db.pool;
    // A database from before the BYTEA columns: neither of them, the VARCHAR
    // password column still required, no briefing table, and one plan.
    sqlx::raw_sql("ALTER TABLE users DROP COLUMN solana_key_cipher; ALTER TABLE users DROP COLUMN password_hash_bytes; ALTER TABLE users DROP COLUMN markets_until; ALTER TABLE payments DROP COLUMN plan; ALTER TABLE payments DROP COLUMN list_price_cents;")
        .execute(pool)
        .await
        .unwrap();
    let columns = || async {
        sqlx::query_scalar::<_, Vec<String>>("SELECT ARRAY(SELECT column_name::text FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='users' AND column_name IN ('solana_key_cipher','password_hash_bytes') AND data_type='bytea' ORDER BY 1)")
            .fetch_one(pool)
            .await
            .unwrap()
    };
    let password_text_required = || async {
        sqlx::query_scalar::<_, bool>("SELECT is_nullable = 'NO' FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='users' AND column_name='password_hash'")
            .fetch_one(pool)
            .await
            .unwrap()
    };
    assert!(columns().await.is_empty());
    assert!(password_text_required().await);
    // What a sign-up stores from this release on: the hash as bytes only.
    let sign_up =
        "INSERT INTO users(id,email,password_hash_bytes) VALUES($1,$1||'@example.test','hash')";

    // First start: exactly the pending statements below, each on its own.
    // The trade history is there (provisioned), without its receipt column.
    // The signal decision log is a new table: nothing existing is altered.
    // So are those after it: the global stop, the manual marks, the journal,
    // the App Store subscriptions and the links to compare charts with. The
    // two plans are a nullable column in each of three tables. The game's
    // six tables are new as well.
    let pending = Database::pending_schema(pool).await.unwrap();
    assert_eq!(
        pending,
        [
            "ALTER TABLE users ADD COLUMN IF NOT EXISTS solana_key_cipher BYTEA",
            "ALTER TABLE users ADD COLUMN IF NOT EXISTS password_hash_bytes BYTEA",
            "ALTER TABLE users ALTER COLUMN password_hash DROP NOT NULL",
            TABLE,
            INDEX,
            RECEIPT_COLUMN,
            RECEIPT_INDEX,
            crate::platform::signal_log::TABLE,
            crate::platform::durable::STOP_TABLE,
            crate::platform::durable::MARKS_TABLE,
            crate::platform::wellbeing::TABLE,
            crate::platform::wellbeing::hermetic::TABLE,
            crate::platform::apple::TABLE,
            crate::platform::compare::TABLE,
            MARKETS_UNTIL,
            PAYMENT_PLAN,
            PAYMENT_LIST_PRICE,
            crate::platform::apple::PLAN_COLUMN,
            crate::platform::arcana::TABLES,
            crate::platform::arcana::SANCTUM_TABLE,
            crate::platform::apple::SPIN_TABLES,
            crate::platform::apple::SPIN_PROGRESS,
        ]
    );
    assert_eq!(db.create_missing_schema().await.unwrap(), pending);
    assert_eq!(
        columns().await,
        ["password_hash_bytes", "solana_key_cipher"]
    );
    assert!(!password_text_required().await);
    let cache_key: String = sqlx::query_scalar("SELECT data_type::text FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='audio_briefings_v2' AND column_name='cache_key'")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(cache_key, "bytea");
    // A sign-up through this release is accepted, and so is one through an
    // instance of the previous release that is still serving: it fills both.
    sqlx::query(sign_up)
        .bind("new")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO users(id,email,password_hash,password_hash_bytes) VALUES('previous','previous@example.test','hash','hash')")
        .execute(pool)
        .await
        .unwrap();

    // Later starts: nothing is pending, so no DDL is issued at all.
    assert!(Database::pending_schema(pool).await.unwrap().is_empty());
    assert!(db.create_missing_schema().await.unwrap().is_empty());

    // Observed from outside: a long-running writer holds an ordinary lock on
    // `users`. Any DDL on the table, even one that changes nothing, has to
    // wait for it...
    let mut busy = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE users IN ROW EXCLUSIVE MODE")
        .execute(&mut *busy)
        .await
        .unwrap();
    for statement in [
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS solana_key_cipher BYTEA",
        PASSWORD_TEXT_OPTIONAL,
    ] {
        let mut probe = pool.begin().await.unwrap();
        sqlx::query("SET LOCAL lock_timeout = '200ms'")
            .execute(&mut *probe)
            .await
            .unwrap();
        assert!(
            sqlx::query(statement).execute(&mut *probe).await.is_err(),
            "{statement} needs the table lock even when it has nothing left to change"
        );
        probe.rollback().await.unwrap();
    }
    // ...while a whole later start completes at once behind the same writer.
    for _ in 0..2 {
        tokio::time::timeout(Duration::from_secs(5), db.init_audio_briefings())
            .await
            .expect("a later start must not wait for any lock on users")
            .unwrap();
    }
    busy.rollback().await.unwrap();

    // Only what is pending is run: one column here, nothing else.
    sqlx::query("ALTER TABLE users DROP COLUMN password_hash_bytes")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        db.create_missing_schema().await.unwrap(),
        ["ALTER TABLE users ADD COLUMN IF NOT EXISTS password_hash_bytes BYTEA"]
    );
    sqlx::query("DROP INDEX audio_briefings_v2_date_idx")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(db.create_missing_schema().await.unwrap(), [INDEX]);
    // A password column that is required again is made optional again.
    sqlx::raw_sql("UPDATE users SET password_hash='hash' WHERE password_hash IS NULL; ALTER TABLE users ALTER COLUMN password_hash SET NOT NULL;")
        .execute(pool)
        .await
        .unwrap();
    assert!(
        sqlx::query(sign_up)
            .bind("refused")
            .execute(pool)
            .await
            .is_err()
    );
    assert_eq!(
        db.create_missing_schema().await.unwrap(),
        [PASSWORD_TEXT_OPTIONAL]
    );
    sqlx::query(sign_up)
        .bind("accepted")
        .execute(pool)
        .await
        .unwrap();
    assert!(db.create_missing_schema().await.unwrap().is_empty());
    // Once the column has been dropped there is nothing to make optional, and
    // a database without the briefing table starts just the same.
    sqlx::raw_sql("ALTER TABLE users DROP COLUMN password_hash; DROP TABLE audio_briefings_v2;")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        Database::pending_schema(pool).await.unwrap(),
        [TABLE, INDEX]
    );
    db.init_audio_briefings().await.unwrap();
    db.init_audio_briefings().await.unwrap();
    assert!(Database::pending_schema(pool).await.unwrap().is_empty());
    sqlx::query(sign_up)
        .bind("later")
        .execute(pool)
        .await
        .unwrap();
    let narrations: i64 = sqlx::query_scalar("SELECT count(*) FROM audio_briefings_v2")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(narrations, 0);
    // A database provisioned without the trade history gets it, in the
    // retired bootstrap's form, with the receipt column and its index.
    sqlx::query("DROP TABLE bot_trades")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        Database::pending_schema(pool).await.unwrap(),
        [TRADES_TABLE, RECEIPT_COLUMN, RECEIPT_INDEX]
    );
    db.init_audio_briefings().await.unwrap();
    assert!(Database::pending_schema(pool).await.unwrap().is_empty());
    let receipt: String = sqlx::query_scalar("SELECT data_type::text FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='bot_trades' AND column_name='receipt_id'")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(receipt, "bytea");
    drop_database(db).await;
}

/// A start with a schema change to make waits for a table lock a short time
/// at a time. Every query on the table queues behind the waiting change, so a
/// long reader in front of it used to hold all of them up for as long as it
/// read (up to the old 15 s limit).
#[tokio::test]
async fn a_start_with_a_schema_change_holds_up_queries_on_users_for_two_seconds_at_most() {
    use crate::platform::tests::{DATABASE_WIDE, database, drop_database, lookup_queued_behind};
    let _wide = DATABASE_WIDE.lock().await;
    let Some(db) = database().await else {
        return;
    };
    db.init_audio_briefings().await.unwrap();
    // A release that adds a column finds it missing.
    sqlx::query("ALTER TABLE users DROP COLUMN solana_key_cipher")
        .execute(&db.pool)
        .await
        .unwrap();
    let starting = db.clone();
    let (waited, ran) = lookup_queued_behind(&db, starting.create_missing_schema()).await;
    // The lookup waited for one short wait of the change, not for the reader.
    assert!(waited < Duration::from_millis(2500), "{waited:?}");
    // The change itself was asked for again until the reader had gone.
    assert_eq!(
        ran.unwrap(),
        ["ALTER TABLE users ADD COLUMN IF NOT EXISTS solana_key_cipher BYTEA"]
    );
    assert!(Database::pending_schema(&db.pool).await.unwrap().is_empty());
    drop_database(db).await;
}

/// Claiming today's narration is part of a member's request: it never
/// deletes older audio, which the background upkeep does in batches.
#[tokio::test]
async fn claiming_todays_narration_leaves_older_audio_to_the_upkeep() {
    use crate::platform::tests::{database, drop_database};
    let Some(db) = database().await else {
        return;
    };
    db.init_audio_briefings().await.unwrap();
    sqlx::raw_sql("INSERT INTO users(id,email,password_hash) VALUES ('paid','paid@example.test','x'),('other','other@example.test','x');
        INSERT INTO audio_briefings_v2 (user_id,briefing_date,cache_key,transcript,status,attempts,lease_id,lease_expires_at,audio)
        SELECT 'other', (now() AT TIME ZONE 'UTC')::date - d, sha256(convert_to(d::text,'UTF8')), 'text', 'ready', 1, gen_random_uuid(), now(), '\\x0102'
        FROM unnest(ARRAY[7,8,30]) d")
        .execute(&db.pool)
        .await
        .unwrap();
    let d = build(&day(), "profile", &voice()).unwrap();
    let lease = uuid::Uuid::new_v4().to_string();
    assert!(claim(&db, "paid", &d, &lease).await.unwrap());
    let expired: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM audio_briefings_v2 WHERE {AUDIO_EXPIRED}"
    ))
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(expired, 3);
    drop_database(db).await;
}
