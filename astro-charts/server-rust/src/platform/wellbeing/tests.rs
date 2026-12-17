use super::*;
use crate::platform::tests::{call, database, platform_on};

pub(super) fn entry() -> Entry {
    serde_json::from_value(json!({
        "date":"2026-01-02", "timeZone":"Europe/Warsaw", "mood":4,"energy":null,"stress":2,
        "sleepHours":7.5,"sleepQuality":4,"habits":["rest"],"notes":"private journal words",
        "prompt":"What helped?", "sky":{"phase":"Waxing Gibbous","illumination":90,"zodiac":"western","aspects":[]}
    })).unwrap()
}
#[test]
fn dates_ratings_and_lengths_are_bounded() {
    assert!(validate(&entry()).is_ok());
    for date in ["2026-02-31", "2026-1-02", "1800-01-01", "2101-01-01"] {
        assert!(day(date).is_err());
    }
    let mut e = entry();
    e.mood = Some(0);
    assert!(validate(&e).is_err());
    e = entry();
    e.sleep_hours = Some(24.1);
    assert!(validate(&e).is_err());
    e = entry();
    e.notes = "a".repeat(5001);
    assert!(validate(&e).is_err());
    e = entry();
    e.habits = vec!["unknown".into()];
    assert!(validate(&e).is_err());
    e = entry();
    e.sky.illumination = -1.0;
    assert!(validate(&e).is_err());
    e = entry();
    e.mood = None;
    e.energy = None;
    e.stress = None;
    e.sleep_hours = None;
    e.sleep_quality = None;
    e.notes.clear();
    e.habits.clear();
    assert!(validate(&e).is_err());
    let mut body = serde_json::to_value(entry()).unwrap();
    body["owner"] = "another-account".into();
    assert!(serde_json::from_value::<Entry>(body).is_err());
}
#[tokio::test]
async fn private_journal_enforces_paid_access_ownership_conflicts_and_exports() {
    let Some(db) = database().await else {
        eprintln!(
            "Skipped database integration: set PLATFORM_TEST_DATABASE_URL to a disposable loopback database"
        );
        return;
    };
    db.init_audio_briefings().await.unwrap();
    assert!(
        super::super::Database::pending_schema(&db.pool)
            .await
            .unwrap()
            .is_empty()
    );
    for (id, status) in [("alice", "active"), ("bob", "active"), ("free", "none")] {
        sqlx::query(
            "INSERT INTO users(id,email,subscription_status) VALUES($1,$1||'@example.test',$2)",
        )
        .bind(id)
        .bind(status)
        .execute(&db.pool)
        .await
        .unwrap();
    }
    let (s, _) = platform_on(db.clone());
    let alice = format!(
        "Bearer {}",
        s.core
            .auth
            .issue_session("alice", "alice@example.test")
            .unwrap()
    );
    let bob = format!(
        "Bearer {}",
        s.core
            .auth
            .issue_session("bob", "bob@example.test")
            .unwrap()
    );
    let free = format!(
        "Bearer {}",
        s.core
            .auth
            .issue_session("free", "free@example.test")
            .unwrap()
    );
    let app = crate::platform::router(s);
    let path = "/api/wellbeing/entries/2026-01-02";
    let reading_path = "/api/wellbeing/entries/2026-01-02/reading";
    let body = json!({"entry":entry(),"revision":null});
    for (token, expected) in [
        ("Bearer invalid", StatusCode::UNAUTHORIZED),
        (free.as_str(), StatusCode::PAYMENT_REQUIRED),
    ] {
        assert_eq!(
            call(&app, "PUT", path, ("authorization", token), body.clone())
                .await
                .0,
            expected
        );
        assert_eq!(
            call(
                &app,
                "GET",
                reading_path,
                ("authorization", token),
                Value::Null
            )
            .await
            .0,
            expected
        );
        assert_eq!(
            call(
                &app,
                "GET",
                "/api/wellbeing/entries?month=2026-01",
                ("authorization", token),
                Value::Null
            )
            .await
            .0,
            expected
        );
    }
    let (status, saved) = call(&app, "PUT", path, ("authorization", &alice), body.clone()).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (status, reading) = call(
        &app,
        "GET",
        reading_path,
        ("authorization", &alice),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reading}");
    assert_eq!(reading["reading"]["date"], "2026-01-02");
    assert_eq!(reading["reading"]["revision"], saved["saved"]["revision"]);
    assert_eq!(reading["reading"]["entryCount"], 1);
    assert!(
        reading["reading"]["summary"]
            .as_str()
            .unwrap()
            .contains("7.5 hours")
    );
    assert!(!reading.to_string().contains("private journal words"));
    assert_eq!(
        call(
            &app,
            "GET",
            reading_path,
            ("authorization", &bob),
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/wellbeing/entries/2026-01-03/reading",
            ("authorization", &alice),
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    let revision = saved["saved"]["revision"].as_str().unwrap();
    let cipher: Vec<u8> =
        sqlx::query_scalar("SELECT payload FROM wellbeing_journal WHERE user_id='alice'")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&cipher).contains("private journal words"));
    assert_eq!(
        call(&app, "PUT", path, ("authorization", &alice), body.clone())
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            path,
            ("authorization", &bob),
            json!({"entry":entry(),"revision":revision})
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        call(
            &app,
            "DELETE",
            path,
            ("authorization", &bob),
            json!({"revision":revision})
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let (_, bob_export) = call(
        &app,
        "GET",
        "/api/wellbeing/export",
        ("authorization", &bob),
        Value::Null,
    )
    .await;
    assert_eq!(bob_export["entries"], json!([]));
    // A new router still reads the persisted encrypted entry.
    let (s, _) = platform_on(db.clone());
    let app = crate::platform::router(s);
    let (_, loaded) = call(
        &app,
        "GET",
        "/api/wellbeing/entries?month=2026-01",
        ("authorization", &alice),
        Value::Null,
    )
    .await;
    assert_eq!(
        loaded["entries"][0]["entry"]["notes"],
        "private journal words"
    );
    let diary = json!({"bedtime":"2026-01-01T23:00:00+01:00","outOfBed":"2026-01-02T07:00:00+01:00","hoursInBed":8.0,"fallAsleepMinutes":15,"awakenings":1,"awakeMinutes":15,"medicines":"private medicine context","morningAlertness":2,"daytimeAlertness":3,"caffeine":[{"at":"2026-01-02T10:00:00+01:00","count":2.0}],"alcohol":[],"naps":[{"at":"2026-01-02T14:00:00+01:00","minutes":20}],"exercise":[{"at":"2026-01-02T17:00:00+01:00","minutes":30}]});
    let mut extended = serde_json::to_value(entry()).unwrap();
    extended["sleepDiary"] = diary.clone();
    let (status, updated) = call(
        &app,
        "PUT",
        path,
        ("authorization", &alice),
        json!({"entry":extended,"revision":revision}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(updated["saved"]["revision"], saved["saved"]["revision"]);
    assert_eq!(updated["saved"]["entry"]["sleepDiary"], diary);
    let sealed: Vec<u8> =
        sqlx::query_scalar("SELECT payload FROM wellbeing_journal WHERE user_id='alice'")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&sealed).contains("private medicine context"));
    let (fresh, _) = platform_on(db.clone());
    let app = crate::platform::router(fresh);
    let (_, reloaded) = call(
        &app,
        "GET",
        "/api/wellbeing/entries?month=2026-01",
        ("authorization", &alice),
        Value::Null,
    )
    .await;
    assert_eq!(reloaded["entries"][0]["entry"]["sleepDiary"], diary);

    let (_, reading) = call(
        &app,
        "GET",
        reading_path,
        ("authorization", &alice),
        Value::Null,
    )
    .await;
    assert_eq!(reading["reading"]["revision"], updated["saved"]["revision"]);
    assert!(
        reading["reading"]["sleepObservations"]
            .as_array()
            .unwrap()
            .len()
            >= 8
    );
    assert!(!reading.to_string().contains("private medicine context"));
    assert_eq!(
        call(
            &app,
            "DELETE",
            path,
            ("authorization", &alice),
            json!({"revision":revision})
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    sqlx::query("UPDATE users SET subscription_status='expired' WHERE id='alice'")
        .execute(&db.pool)
        .await
        .unwrap();
    assert_eq!(
        call(
            &app,
            "GET",
            reading_path,
            ("authorization", &alice),
            Value::Null
        )
        .await
        .0,
        StatusCode::PAYMENT_REQUIRED
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/wellbeing/entries?month=2026-01",
            ("authorization", &alice),
            Value::Null
        )
        .await
        .0,
        StatusCode::PAYMENT_REQUIRED
    );
    let (status, exported) = call(
        &app,
        "GET",
        "/api/wellbeing/export",
        ("authorization", &alice),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(exported["entries"].as_array().unwrap().len(), 1);
    assert_eq!(exported["entries"][0]["entry"]["sleepDiary"], diary);
    assert_eq!(
        call(
            &app,
            "DELETE",
            path,
            ("authorization", &alice),
            json!({"revision":updated["saved"]["revision"]})
        )
        .await
        .0,
        StatusCode::OK
    );
    let (_, exported) = call(
        &app,
        "GET",
        "/api/wellbeing/export",
        ("authorization", &alice),
        Value::Null,
    )
    .await;
    assert_eq!(exported["entries"], json!([]));
    let schema: String = sqlx::query_scalar("SELECT current_schema()")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&db.pool)
        .await
        .unwrap();
    db.pool.close().await;
}
