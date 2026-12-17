use super::*;
use crate::platform::tests::{DATABASE_WIDE, database, drop_database, platform_on};

/// The plan PostgreSQL picks when it may not read a whole table: an index
/// shows up in it only if the index can serve the query at all.
async fn plan(db: &Database, sql: &str) -> String {
    let mut tx = db.pool.begin().await.unwrap();
    sqlx::query("SET LOCAL enable_seqscan = off")
        .execute(&mut *tx)
        .await
        .unwrap();
    let lines: Vec<String> = sqlx::query_scalar(&format!("EXPLAIN (COSTS OFF) {sql}"))
        .fetch_all(&mut *tx)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    lines.join("\n")
}
/// `Some(valid)` for an index that exists, `None` for one that does not.
async fn validity(db: &Database, name: &str) -> Option<bool> {
    sqlx::query_scalar("SELECT indisvalid FROM pg_index WHERE indexrelid = to_regclass($1)")
        .bind(name)
        .fetch_optional(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn lookup_indexes_are_built_concurrently_and_an_interrupted_build_is_redone() {
    let _wide = DATABASE_WIDE.lock().await;
    let Some(db) = database().await else {
        return;
    };
    // The upkeep runs on a database a start has set up.
    db.init_audio_briefings().await.unwrap();
    // Two accounts saved the same wallet, spelt differently, as nothing
    // prevents; one payment has a referral.
    sqlx::raw_sql("INSERT INTO users(id,email,password_hash,wallet_address) VALUES ('a','a@example.test','x','0xAbC0000000000000000000000000000000000001'),('b','b@example.test','x','0xabc0000000000000000000000000000000000001'); INSERT INTO payments(id,user_id,provider,amount,currency,status) VALUES ('pay','a','stripe',10,'usd','completed'); INSERT INTO referrals(id,user_id,payment_id,original_amount,paid_amount,commission_amount) VALUES ('ref','a','pay',10,9,4)")
        .execute(&db.pool)
        .await
        .unwrap();
    // The statements exactly as the sign-in, the wallet lookup and the
    // payment's referral make them.
    let wallet = "'0xABC0000000000000000000000000000000000001'";
    let link = format!(
        "UPDATE users SET alchemy_id='did:privy:x' WHERE lower(wallet_address)=lower({wallet}) AND (alchemy_id IS NULL OR alchemy_id NOT LIKE 'did:privy:%' OR alchemy_id='did:privy:x') AND (SELECT count(*) FROM users WHERE lower(wallet_address)=lower({wallet}))=1"
    );
    let lookup = format!("SELECT id FROM users u WHERE lower(wallet_address)=lower({wallet})");
    let referral = "SELECT to_jsonb(r) FROM referrals r WHERE payment_id='pay' LIMIT 1";
    for sql in [&link, &lookup] {
        assert!(!plan(&db, sql).await.contains("idx_users_wallet_lower"));
    }
    assert!(!plan(&db, referral).await.contains("idx_referrals_payment"));
    // A concurrent build that stops part-way leaves its index behind,
    // invalid: here a unique build over the shared wallet.
    assert!(
        sqlx::raw_sql(
            "CREATE UNIQUE INDEX CONCURRENTLY idx_users_wallet_lower ON users (lower(wallet_address))"
        )
        .execute(&db.pool)
        .await
        .is_err()
    );
    assert_eq!(validity(&db, "idx_users_wallet_lower").await, Some(false));

    let (s, _) = platform_on(db.clone());
    let done = upkeep(&s).await.unwrap().unwrap();
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert_eq!(done.indexes_built, 2);
    for (name, _) in INDEXES {
        assert_eq!(validity(&db, name).await, Some(true), "{name}");
    }
    // Built again as the lookups need it: not unique, so two accounts may
    // still share a wallet.
    let unique: bool = sqlx::query_scalar(
        "SELECT indisunique FROM pg_index WHERE indexrelid = to_regclass('idx_users_wallet_lower')",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert!(!unique);
    for sql in [&link, &lookup] {
        assert!(
            plan(&db, sql).await.contains("idx_users_wallet_lower"),
            "{sql}"
        );
    }
    assert!(plan(&db, referral).await.contains("idx_referrals_payment"));
    // Nothing is built twice.
    let again = upkeep(&s).await.unwrap().unwrap();
    assert!(again.failed.is_empty(), "{:?}", again.failed);
    assert_eq!(again.indexes_built, 0);
    drop_database(db).await;
}

#[tokio::test]
async fn only_exact_duplicates_of_another_index_are_dropped() {
    let _wide = DATABASE_WIDE.lock().await;
    let Some(db) = database().await else {
        return;
    };
    db.init_audio_briefings().await.unwrap();
    let exists = |name: &'static str| {
        let pool = db.pool.clone();
        async move {
            sqlx::query_scalar::<_, bool>("SELECT to_regclass($1) IS NOT NULL")
                .bind(name)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    // As the retired bootstrap left every database: both duplicates exist.
    assert!(exists("idx_users_email").await && exists("idx_affiliates_code").await);
    // A listed name whose index differs in anything is not a duplicate: here
    // a predicate.
    sqlx::raw_sql("DROP INDEX idx_users_email; CREATE INDEX idx_users_email ON users(email) WHERE email IS NOT NULL")
        .execute(&db.pool)
        .await
        .unwrap();
    let mut connection = db.pool.acquire().await.unwrap();
    assert!(
        !exact_duplicate(&mut connection, "idx_users_email")
            .await
            .unwrap()
    );
    assert!(
        exact_duplicate(&mut connection, "idx_affiliates_code")
            .await
            .unwrap()
    );
    // Never a constraint's index, a primary key, an index that is only the
    // leading part of another, or one that does not exist.
    for name in [
        "users_email_key",
        "users_pkey",
        "affiliates_code_key",
        "idx_bot_trades_user",
        "idx_bot_trades_user_created",
        "idx_referrals_affiliate",
        "no_such_index",
    ] {
        assert!(
            !exact_duplicate(&mut connection, name).await.unwrap(),
            "{name}"
        );
    }
    drop(connection);

    let (s, _) = platform_on(db.clone());
    let done = upkeep(&s).await.unwrap().unwrap();
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert_eq!(done.duplicates_dropped, 1);
    assert!(!exists("idx_affiliates_code").await);
    for kept in [
        "idx_users_email",
        "users_email_key",
        "affiliates_code_key",
        "idx_bot_trades_user",
    ] {
        assert!(exists(kept).await, "{kept}");
    }
    // Once it is an exact duplicate it goes as well.
    sqlx::raw_sql("DROP INDEX idx_users_email; CREATE INDEX idx_users_email ON users(email)")
        .execute(&db.pool)
        .await
        .unwrap();
    let done = upkeep(&s).await.unwrap().unwrap();
    assert_eq!(done.duplicates_dropped, 1);
    assert!(!exists("idx_users_email").await && exists("users_email_key").await);
    // Sign-in by email is served by the constraint's index, as before.
    assert!(
        plan(&db, "SELECT id FROM users u WHERE email='a@example.test'")
            .await
            .contains("users_email_key")
    );
    assert_eq!(upkeep(&s).await.unwrap().unwrap().duplicates_dropped, 0);
    drop_database(db).await;
}

#[tokio::test]
async fn expired_audio_is_deleted_in_batches_by_one_instance_at_a_time() {
    let _wide = DATABASE_WIDE.lock().await;
    let Some(db) = database().await else {
        return;
    };
    db.init_audio_briefings().await.unwrap();
    // 45 members, each with a briefing from today, from six days ago (the
    // oldest still kept) and from seven days ago (expired).
    sqlx::raw_sql("INSERT INTO users(id,email,password_hash) SELECT 'm'||i, 'm'||i||'@example.test', 'x' FROM generate_series(1,45) i;
        INSERT INTO audio_briefings_v2 (user_id,briefing_date,cache_key,transcript,status,attempts,lease_id,lease_expires_at,audio)
        SELECT 'm'||i, (now() AT TIME ZONE 'UTC')::date - d, sha256(convert_to('m'||i||'/'||d,'UTF8')), 'text', 'ready', 1, gen_random_uuid(), now(), '\\x0102'
        FROM generate_series(1,45) i, unnest(ARRAY[0,6,7]) d")
        .execute(&db.pool)
        .await
        .unwrap();
    let by_age = || async {
        sqlx::query_as::<_, (i32, i64)>("SELECT ((now() AT TIME ZONE 'UTC')::date - briefing_date)::int, count(*) FROM audio_briefings_v2 GROUP BY 1 ORDER BY 1")
            .fetch_all(&db.pool)
            .await
            .unwrap()
    };
    assert_eq!(by_age().await, [(0, 45), (6, 45), (7, 45)]);
    let (s, _) = platform_on(db.clone());

    // Another instance is doing the upkeep: this one does nothing at all.
    let mut other = db.pool.acquire().await.unwrap();
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(UPKEEP_LOCK)
        .execute(&mut *other)
        .await
        .unwrap();
    assert!(upkeep(&s).await.unwrap().is_none());
    assert_eq!(by_age().await, [(0, 45), (6, 45), (7, 45)]);
    sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(UPKEEP_LOCK)
        .execute(&mut *other)
        .await
        .unwrap();
    drop(other);

    // Then this one does it: the expired day goes, in batches, and the seven
    // days kept stay.
    let done = upkeep(&s).await.unwrap().unwrap();
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert_eq!(done.audio_expired, 45);
    assert_eq!(by_age().await, [(0, 45), (6, 45)]);
    assert_eq!(upkeep(&s).await.unwrap().unwrap().audio_expired, 0);
    // The lock was given back.
    let mut connection = db.pool.acquire().await.unwrap().detach();
    let free: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
        .bind(UPKEEP_LOCK)
        .fetch_one(&mut connection)
        .await
        .unwrap();
    assert!(free);
    connection.close().await.unwrap();
    drop_database(db).await;
}
