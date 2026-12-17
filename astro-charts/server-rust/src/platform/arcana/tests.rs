//! The game over HTTP and a real database: what a member can do, what lands
//! once however often it is sent, and what the service refuses.
use super::{
    road::{Run, Stage},
    rules, sky, store,
};
use crate::platform::{
    Database, Platform,
    tests::{call, database, drop_database, platform_on},
};
use axum::http::StatusCode;
use chrono::Utc;
use serde_json::{Value, json};

#[test]
fn automatic_moves_are_exclusive_and_have_a_distinct_replay_key() {
    let read = |value| {
        serde_json::from_value::<super::Move>(value)
            .unwrap()
            .action()
    };
    assert_eq!(
        read(json!({"revision": 0, "auto": true})),
        Some(super::Act::Auto)
    );
    assert_eq!(super::Act::Auto.bytes(), [4, 0]);
    assert_eq!(
        read(json!({"revision": 0, "auto": true, "holdSpecial": true})),
        Some(super::Act::AutoHoldingSpecial)
    );
    assert_eq!(
        read(json!({"revision": 0, "auto": true, "holdSpecial": false})),
        Some(super::Act::Auto)
    );
    assert_ne!(
        super::Act::Auto.bytes(),
        super::Act::AutoHoldingSpecial.bytes()
    );
    for body in [
        json!({"revision": 0, "auto": false}),
        json!({"revision": 0, "holdSpecial": true}),
        json!({"revision": 0, "holdSpecial": false}),
        json!({"revision": 0, "auto": false, "holdSpecial": true}),
        json!({"revision": 0, "card": "signature", "holdSpecial": true}),
        json!({"revision": 0, "choice": 0, "holdSpecial": true}),
        json!({"revision": 0, "pass": true, "holdSpecial": true}),
        json!({"revision": 0, "auto": true, "card": "strike"}),
        json!({"revision": 0, "auto": true, "choice": 0}),
        json!({"revision": 0, "auto": true, "pass": true}),
        json!({"revision": 0}),
    ] {
        assert_eq!(read(body), None);
    }
    assert_eq!(
        read(json!({"revision": 0, "card": "strike"})),
        Some(super::Act::Card(rules::Card::Strike))
    );
}

#[test]
fn loadout_requests_cannot_supply_unlocks_account_ids_or_unknown_keepsakes() {
    for body in [
        json!({"charms": [], "xp": 999999}),
        json!({"charms": [], "userId": "someone-else"}),
        json!({"charms": [], "slots": 3}),
        json!({"charms": ["not-a-gift"]}),
        json!({"charms": [22]}),
        json!({}),
    ] {
        assert!(serde_json::from_value::<super::Loadout>(body).is_err());
    }
    assert_eq!(
        serde_json::from_value::<super::Loadout>(json!({"charms": ["iron-charm"]}))
            .unwrap()
            .charms,
        [rules::Charm::Iron],
    );
}

pub(super) fn sanctum_snapshot() -> Value {
    json!({
        "schema": 1,
        "ledger": {
            "day": "2026-12-15", "available": 3, "collection": ["wolf", "moth"],
            "discoveries": 2, "choices": ["storm", "crown"], "attuned": "wolf",
            "last": "moth", "drawn": ["wolf", "moth"], "trial": "fenrir",
            "previewReady": false, "trust": {"full-moon-wolf": 4},
            "victories": ["cathedral.dawn", "familiar.full-moon-wolf.mirror"],
            "seals": {"blackmoon": 6, "dawn": 5}, "latestRoads": ["road-1"],
            "earnedDays": ["2026-12-15"], "earnedRoads": ["road-1"], "polish": 1
        },
        "familiars": {"wins": ["familiar.full-moon-wolf.mirror"], "bonds": {"full-moon-wolf": 2}},
        "chosen": ["fenrir", "magician", "silver"]
    })
}

#[tokio::test]
async fn sanctum_sync_checks_auth_ownership_and_revision_even_on_simultaneous_first_write() {
    let Some(game) = Game::stored().await else {
        return;
    };
    let path = "/api/arcana/sanctum";
    let blank =
        |user: &str| json!({"success": true, "accountId": user, "revision": 0, "state": null});
    let snapshot = sanctum_snapshot();
    let first = json!({"accountId":"traveller","revision": 0, "state": snapshot});
    for (method, body) in [("GET", Value::Null), ("POST", first.clone())] {
        assert_eq!(
            call(&game.app, method, path, ("authorization", ""), body)
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
    }
    for user in ["traveller", "visitor"] {
        game.member(user, None).await;
        assert_eq!(game.get(user, path).await, blank(user));
    }
    // A request queued before an account switch cannot touch the new member.
    assert_eq!(
        game.post("visitor", path, first.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    // A previous production schema has the game and its users but no backup.
    sqlx::query("DROP TABLE arcana_sanctum")
        .execute(&game.db.pool)
        .await
        .unwrap();
    assert_eq!(
        game.db.create_missing_schema().await.unwrap(),
        [super::SANCTUM_TABLE]
    );
    assert!(game.db.create_missing_schema().await.unwrap().is_empty());
    let mut second = first.clone();
    second["state"]["chosen"] = json!([]);
    for revision in 0..=1 {
        let mut a = first.clone();
        let mut b = second.clone();
        for row in [&mut a, &mut b] {
            row["revision"] = json!(revision);
            row["state"]["ledger"]["available"] = json!(revision + 1);
        }
        let ((code_a, left), (code_b, right)) = tokio::join!(
            game.post("traveller", path, a.clone()),
            game.post("traveller", path, b.clone())
        );
        assert_eq!(code_a, StatusCode::OK, "{left}");
        assert_eq!(code_b, StatusCode::OK, "{right}");
        assert_ne!(left["applied"], right["applied"]);
        let saved = if left["applied"] == true { a } else { b };
        let latest = json!({"success":true,"accountId":"traveller","revision":revision+1,"state":saved["state"]});
        for reply in [left, right] {
            assert_eq!(reply["accountId"], "traveller");
            assert_eq!(reply["revision"], revision + 1);
            assert_eq!(reply["state"], latest["state"]);
        }
        assert_eq!(game.get("traveller", path).await, latest);
        assert_eq!(game.get("visitor", path).await, blank("visitor"));
        // Retrying a stale request cannot advance the counter or roll it back.
        let (_, retry) = game.post("traveller", path, saved).await;
        assert_eq!(retry["applied"], false);
        assert_eq!(retry["revision"], revision + 1);
        let (_, unchanged) = game
            .post(
                "traveller",
                path,
                json!({
                    "accountId":"traveller","revision": revision+1, "state": latest["state"]
                }),
            )
            .await;
        assert_eq!(unchanged["applied"], true);
        assert_eq!(game.get("traveller", path).await, latest);
    }
    for bad in [
        json!({"revision":0,"state": snapshot}),
        json!({"accountId":"visitor","revision":0,"state": snapshot,"userId":"traveller"}),
        json!({"accountId":"visitor","revision":-1,"state":snapshot}),
        json!({"accountId":"visitor","revision":0,"state":null}),
    ] {
        assert_eq!(
            game.post("visitor", path, bad).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(game.get("visitor", path).await, blank("visitor"));
    let mut legacy = snapshot;
    legacy.as_object_mut().unwrap().remove("schema");
    let (status, restored) = game
        .post(
            "visitor",
            path,
            json!({
                "accountId":"visitor", "revision":0, "state":legacy
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(restored["state"], sanctum_snapshot());
    assert_eq!(game.get("visitor", path).await["state"], sanctum_snapshot());
    sqlx::query("DELETE FROM users WHERE id='traveller'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    assert_eq!(
        game.post("traveller", path, first).await.0,
        StatusCode::UNAUTHORIZED
    );
    game.member("traveller", None).await;
    assert_eq!(game.get("traveller", path).await, blank("traveller"));
    drop_database(game.db).await;
}

#[tokio::test]
async fn keepsakes_are_account_scoped_earned_frozen_and_atomic_with_journey_start() {
    let Some(game) = Game::stored().await else {
        return;
    };
    let path = "/api/arcana/loadout";
    let xp: i32 = (1..16).map(|level| 100 + 25 * (level - 1)).sum();
    let kept: sky::Sky = serde_json::from_value(json!({
        "at": Utc::now().timestamp(), "hash": "explicit-test-snapshot",
        "influences": [], "others": [], "stale": false,
    }))
    .unwrap();
    for user in ["keeper", "visitor"] {
        game.member(user, Some("1990-05-01")).await;
        let (status, body) = game
            .post(
                user,
                "/api/arcana/begin",
                json!({"date": "1990-05-01", "time": "08:30"}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        sqlx::query(
            "UPDATE arcana_profiles SET xp=$2, trained=TRUE, chapter=2, sky=$3 WHERE user_id=$1",
        )
        .bind(user)
        .bind(xp)
        .bind(rmp_serde::to_vec_named(&kept).unwrap())
        .execute(&game.db.pool)
        .await
        .unwrap();
    }
    // Simulate the preceding production schema: re-running the normal
    // additive bootstrap restores an empty loadout without replacing earned
    // progression or the locked character/birth rows.
    sqlx::query("ALTER TABLE arcana_profiles DROP COLUMN loadout")
        .execute(&game.db.pool)
        .await
        .unwrap();
    game.db.init_audio_briefings().await.unwrap();
    game.db.init_audio_briefings().await.unwrap();
    let unchanged: i32 =
        sqlx::query_scalar("SELECT xp FROM arcana_profiles WHERE user_id='keeper'")
            .fetch_one(&game.db.pool)
            .await
            .unwrap();
    assert_eq!(unchanged, xp);
    let chosen = json!(["split-seal", "memory-vessel", "quiet-mirror"]);
    let (status, body) = game.post("keeper", path, json!({"charms": chosen})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["progression"]["equipped"], chosen);
    assert_eq!(body["progression"]["level"], 16);
    assert_eq!(body["progression"]["slots"], 3);
    assert_eq!(
        game.get("visitor", "/api/arcana").await["progression"]["equipped"],
        json!([])
    );
    for (charms, code) in [
        (json!(["root-stone", "root-stone"]), "LOADOUT_DUPLICATE"),
        (json!(["lantern-shard", "iron-charm"]), "LOADOUT_PILLAR"),
        (json!(["path-mercy"]), "KEEPSAKE_LOCKED"),
        (
            json!(["root-stone", "ember-thread", "iron-charm", "feather"]),
            "LOADOUT_SLOTS",
        ),
    ] {
        let (status, body) = game.post("keeper", path, json!({"charms": charms})).await;
        assert_eq!(status, StatusCode::CONFLICT, "{body}");
        assert_eq!(body["code"], code);
    }
    sqlx::query("UPDATE arcana_profiles SET xp=100 WHERE user_id='visitor'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    let (status, body) = game
        .post("visitor", path, json!({"charms": ["split-seal"]}))
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "KEEPSAKE_LOCKED");

    let charms = |run: &Value| {
        run["charms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|gift| gift["id"].clone())
            .collect::<Vec<_>>()
    };
    let (status, begun) = game
        .post(
            "keeper",
            "/api/arcana/adventures",
            json!({"kind": "journey"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{begun}");
    assert_eq!(json!(charms(&begun["run"])), chosen);
    let (status, body) = game.post("keeper", path, json!({"charms": []})).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "RUN_ACTIVE");
    assert_eq!(
        game.get("keeper", "/api/arcana").await["progression"]["editable"],
        false
    );
    let (status, ended) = game
        .post(
            "keeper",
            "/api/arcana/runs/journey/abandon",
            json!({"revision": 0}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{ended}");
    assert_eq!(
        game.post("keeper", path, json!({"charms": []})).await.0,
        StatusCode::OK
    );
    // Future equipment changes cannot mutate the finished snapshot.
    let Some(store::Loaded::Run(saved)) = store::load(&game.s, "keeper", super::Kind::Journey)
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(serde_json::to_value(&saved.run.kit.charms).unwrap(), chosen);

    // The profile row lock resolves either ordering: an accepted equipment
    // change appears in the new run; otherwise the running journey rejects it.
    let (equipped, started) = tokio::join!(
        game.post("keeper", path, json!({"charms": ["root-stone"]})),
        game.post(
            "keeper",
            "/api/arcana/adventures",
            json!({"kind": "journey"})
        ),
    );
    assert_eq!(started.0, StatusCode::OK, "{}", started.1);
    if equipped.0 == StatusCode::OK {
        assert_eq!(charms(&started.1["run"]), [json!("root-stone")]);
    } else {
        assert_eq!(equipped.1["code"], "RUN_ACTIVE");
        assert!(charms(&started.1["run"]).is_empty());
    }
    let (status, gate) = game
        .post("keeper", "/api/arcana/adventures", json!({"kind": "gate"}))
        .await;
    assert_eq!(status, StatusCode::OK, "{gate}");
    assert!(
        charms(&gate["run"]).is_empty(),
        "Daily Gate never inherits keepsakes"
    );
    drop_database(game.db).await;
}

struct Game {
    db: Database,
    s: Platform,
    app: axum::Router,
}
impl Game {
    /// A database with the game's tables and the social service's, or `None`
    /// where the tests have no database or no ephemeris to ask.
    async fn new() -> Option<Self> {
        if std::env::var("EPHEMERIS_SERVICE_URL").is_err() {
            return None;
        }
        Self::stored().await
    }
    /// Storage/authorization tests use explicit saved skies and do not need
    /// an ephemeris service. They still require the disposable test database.
    async fn stored() -> Option<Self> {
        let db = database().await?;
        db.init_audio_briefings().await.unwrap();
        for migration in [
            include_str!("../../../../server-go/migrations/000002_social.up.sql"),
            include_str!("../../../../server-go/migrations/000006_nick.up.sql"),
        ] {
            sqlx::raw_sql(migration).execute(&db.pool).await.unwrap();
        }
        let (s, _) = platform_on(db.clone());
        Some(Self {
            db,
            app: crate::platform::router(s.clone()),
            s,
        })
    }
    /// A member with no plan at all: the game is free.
    async fn member(&self, id: &str, born: Option<&str>) {
        sqlx::query("INSERT INTO users(id,email,subscription_status,birth_date,birth_time,birth_latitude,birth_longitude,birth_timezone_offset,birth_location) VALUES($1,$1||'@example.test','none',$2,'08:30',52.2297,21.0122,1,'Warsaw')")
            .bind(id)
            .bind(born)
            .execute(&self.db.pool)
            .await
            .unwrap();
    }
    async fn send(&self, method: &str, user: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let bearer = format!(
            "Bearer {}",
            self.s
                .core
                .auth
                .issue_session(user, "m@example.test")
                .unwrap()
        );
        call(&self.app, method, path, ("authorization", &bearer), body).await
    }
    async fn get(&self, user: &str, path: &str) -> Value {
        let (status, body) = self.send("GET", user, path, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }
    async fn post(&self, user: &str, path: &str, body: Value) -> (StatusCode, Value) {
        self.send("POST", user, path, body).await
    }
    /// Begins the game for a member and finishes the lesson.
    async fn ready(&self, user: &str, born: &str) {
        self.member(user, Some(born)).await;
        let (status, body) = self
            .post(
                user,
                "/api/arcana/begin",
                json!({"date": born, "time": "08:30"}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let (status, body) = self
            .post(user, "/api/arcana/adventures", json!({"kind": "training"}))
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let last = self.walk(user, "training", body["run"].clone()).await;
        assert_eq!(last["run"]["result"]["outcome"], "won", "{last}");
    }
    /// Changes a saved run where it lies, as no request can.
    async fn rig(&self, user: &str, kind: &str, change: impl FnOnce(&mut Run)) {
        let kind = ["journey", "training", "gate", "duel"]
            .iter()
            .position(|name| *name == kind)
            .unwrap() as i16;
        let state: Vec<u8> =
            sqlx::query_scalar("SELECT state FROM arcana_runs WHERE user_id=$1 AND kind=$2")
                .bind(user)
                .bind(kind)
                .fetch_one(&self.db.pool)
                .await
                .unwrap();
        let mut run: Run = rmp_serde::from_slice(&state).unwrap();
        change(&mut run);
        sqlx::query("UPDATE arcana_runs SET state=$3 WHERE user_id=$1 AND kind=$2")
            .bind(user)
            .bind(kind)
            .bind(store::encode(&run).unwrap())
            .execute(&self.db.pool)
            .await
            .unwrap();
    }
    async fn act(&self, user: &str, kind: &str, body: Value) -> (StatusCode, Value) {
        self.post(user, &format!("/api/arcana/runs/{kind}/act"), body)
            .await
    }
    /// New journeys choose a pillar and starter gift before the first fight.
    /// A saved legacy journey can reach that fight after just the pillar.
    async fn enter(&self, user: &str, mut run: Value) -> Value {
        while run["stage"] != "fight" {
            assert!(run["stage"] == "tale" || run["stage"] == "offer");
            let (status, chosen) = self
                .act(
                    user,
                    "journey",
                    json!({"revision": run["revision"], "choice": 0}),
                )
                .await;
            assert_eq!(status, StatusCode::OK, "{chosen}");
            run = chosen["run"].clone();
        }
        run
    }
    /// Wins the fight a run stands in with one Strike: the enemy is left 1 HP.
    async fn win(&self, user: &str, kind: &str, revision: &Value) -> Value {
        let revision = if kind == "journey" && *revision == 0 {
            let run = self.get(user, "/api/arcana").await["runs"]["journey"].clone();
            self.enter(user, run).await["revision"].clone()
        } else {
            revision.clone()
        };
        self.rig(user, kind, |run| {
            let Stage::Fight(fight) = &mut run.stage else {
                panic!("not in a fight")
            };
            fight.foe.hp = 1;
            fight.foe.block = 0;
        })
        .await;
        let (status, body) = self
            .act(user, kind, json!({"revision": revision, "card": "strike"}))
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }
    /// Walks a run to its end: every fight won at once, the first choice
    /// taken everywhere. Returns the last answer.
    async fn walk(&self, user: &str, kind: &str, mut run: Value) -> Value {
        let mut last = json!({"run": run.clone()});
        for _ in 0..40 {
            let revision = run["revision"].clone();
            last = match run["stage"].as_str().unwrap() {
                "done" => return last,
                "fight" => self.win(user, kind, &revision).await,
                _ => {
                    let (status, body) = self
                        .act(user, kind, json!({"revision": revision, "choice": 0}))
                        .await;
                    assert_eq!(status, StatusCode::OK, "{body}");
                    body
                }
            };
            run = last["run"].clone();
        }
        panic!("the road did not end: {run}");
    }
    async fn count(&self, sql: &str, user: &str) -> i64 {
        sqlx::query_scalar(sql)
            .bind(user)
            .fetch_one(&self.db.pool)
            .await
            .unwrap()
    }
    async fn xp(&self, user: &str) -> i64 {
        self.count(
            "SELECT xp::bigint FROM arcana_profiles WHERE user_id=$1",
            user,
        )
        .await
    }
    async fn end(self) {
        drop_database(self.db).await;
    }
}

#[tokio::test]
async fn the_game_begins_once_with_one_character_and_the_birth_it_was_begun_with() {
    let Some(game) = Game::new().await else {
        return;
    };
    game.member("ana", Some("1992-10-24")).await;
    game.member("nobirth", None).await;

    // Before it is begun: nothing but the birth details to confirm.
    let (status, _) = call(
        &game.app,
        "GET",
        "/api/arcana",
        ("x-none", "x"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(hub["character"], Value::Null);
    assert_eq!(
        hub["birth"],
        json!({"date": "1992-10-24", "time": "08:30", "place": "Warsaw"})
    );
    assert_eq!(hub["about"].as_array().unwrap().len(), 3);

    // What is confirmed must be what the account holds, and nothing else is read.
    let begin = "/api/arcana/begin";
    for (body, status, code) in [
        (
            json!({"date": "1992-10-25", "time": "08:30"}),
            StatusCode::CONFLICT,
            "BIRTH_CHANGED",
        ),
        (
            json!({"date": "1992-10-24", "time": "09:00"}),
            StatusCode::CONFLICT,
            "BIRTH_CHANGED",
        ),
        (
            json!({"date": "1992-10-24", "time": "08:30", "avatar": "sun"}),
            StatusCode::BAD_REQUEST,
            "",
        ),
        (json!({"time": "08:30"}), StatusCode::BAD_REQUEST, ""),
    ] {
        let (got, answer) = game.post("ana", begin, body.clone()).await;
        assert_eq!(got, status, "{body}");
        if !code.is_empty() {
            assert_eq!(answer["code"], code, "{body}");
        }
    }
    let (status, answer) = game
        .post("nobirth", begin, json!({"date": "", "time": null}))
        .await;
    assert_eq!(
        (status, answer["code"].as_str()),
        (StatusCode::CONFLICT, Some("BIRTH_REQUIRED"))
    );
    assert_eq!(
        game.count("SELECT count(*) FROM arcana_profiles WHERE user_id<>$1", "")
            .await,
        0
    );

    // Begun eight times at once and once more later: one character.
    let confirmed = json!({"date": "1992-10-24", "time": "08:30"});
    let together = together((0..8).map(|_| game.post("ana", begin, confirmed.clone()))).await;
    let mut drawn: Vec<String> = together
        .iter()
        .map(|(status, body)| {
            assert_eq!(*status, StatusCode::OK, "{body}");
            body["character"]["avatar"]["id"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    let (_, later) = game.post("ana", begin, confirmed.clone()).await;
    drawn.push(
        later["character"]["avatar"]["id"]
            .as_str()
            .unwrap()
            .to_owned(),
    );
    drawn.dedup();
    assert_eq!(drawn.len(), 1, "{drawn:?}");
    assert_eq!(
        game.count(
            "SELECT count(*) FROM arcana_profiles WHERE user_id=$1",
            "ana"
        )
        .await,
        1
    );

    // The birth is kept sealed: its date is nowhere in the row as text.
    let sealed: Vec<u8> =
        sqlx::query_scalar("SELECT birth FROM arcana_profiles WHERE user_id='ana'")
            .fetch_one(&game.db.pool)
            .await
            .unwrap();
    assert!(!sealed.windows(10).any(|w| w == b"1992-10-24"));

    // The account's profile moves on. The game's chart does not.
    let before = game.get("ana", "/api/arcana").await;
    assert_eq!(
        before["character"]["avatar"]["id"].as_str().unwrap(),
        drawn[0]
    );
    assert_eq!(before["character"]["level"], 1);
    sqlx::query("UPDATE users SET birth_date='2001-01-01', birth_time='23:59', birth_location='Lima', birth_latitude=-12.0, birth_longitude=-77.0 WHERE id='ana'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    let after = game.get("ana", "/api/arcana").await;
    assert_eq!(after["birth"], before["birth"]);
    assert_eq!(after["birth"]["date"], "1992-10-24");
    assert_eq!(after["character"]["avatar"], before["character"]["avatar"]);
    let still: Vec<u8> =
        sqlx::query_scalar("SELECT birth FROM arcana_profiles WHERE user_id='ana'")
            .fetch_one(&game.db.pool)
            .await
            .unwrap();
    assert_eq!(still, sealed);
    // Begun again with the new details: the character stands, and so does
    // the birth it was begun with.
    let (status, again) = game
        .post("ana", begin, json!({"date": "2001-01-01", "time": "23:59"}))
        .await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(
        again["character"]["avatar"]["id"].as_str().unwrap(),
        drawn[0]
    );
    assert_eq!(
        game.get("ana", "/api/arcana").await["birth"]["date"],
        "1992-10-24"
    );

    // An account that goes takes its game with it.
    sqlx::query("DELETE FROM users WHERE id='ana'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    assert_eq!(
        game.count(
            "SELECT count(*) FROM arcana_profiles WHERE user_id=$1",
            "ana"
        )
        .await,
        0
    );
    game.end().await;
}

/// Several requests in flight at once.
async fn together<F: std::future::Future>(all: impl Iterator<Item = F>) -> Vec<F::Output> {
    let mut pinned: Vec<_> = all.map(Box::pin).collect();
    let mut done: Vec<Option<F::Output>> = pinned.iter().map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut waiting = false;
        for (at, future) in pinned.iter_mut().enumerate() {
            if done[at].is_none() {
                match future.as_mut().poll(cx) {
                    std::task::Poll::Ready(out) => done[at] = Some(out),
                    std::task::Poll::Pending => waiting = true,
                }
            }
        }
        if waiting {
            std::task::Poll::Pending
        } else {
            std::task::Poll::Ready(())
        }
    })
    .await;
    done.into_iter().map(Option::unwrap).collect()
}

#[tokio::test]
async fn an_adventure_is_played_move_by_move_and_every_move_lands_once() {
    let Some(game) = Game::new().await else {
        return;
    };
    game.member("ana", Some("1992-10-24")).await;
    game.member("ben", Some("1990-06-15")).await;
    let start = "/api/arcana/adventures";
    let journey = json!({"kind": "journey"});

    // Not before the game is begun, and not before the lesson is done.
    let (status, body) = game.post("ana", start, journey.clone()).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("NOT_BEGUN"))
    );
    let (status, _) = game
        .post(
            "ana",
            "/api/arcana/begin",
            json!({"date": "1992-10-24", "time": "08:30"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = game.post("ana", start, journey.clone()).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("TRAIN_FIRST"))
    );
    for body in [
        json!({"kind": "duel"}),
        json!({"kind": "quest"}),
        json!({"kind": "training", "chapter": 1}),
        json!({"kind": "journey", "hp": 400}),
    ] {
        let (status, _) = game.post("ana", start, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }

    // The lesson: one card at a time, and a card it holds back is refused
    // with the run as it stands.
    let (status, body) = game.post("ana", start, json!({"kind": "training"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let run = body["run"].clone();
    assert_eq!(
        (&run["stage"], &run["revision"], &run["lesson"]["step"]),
        (&json!("fight"), &json!(0), &json!(1))
    );
    assert_eq!(run["sky"], Value::Null, "a lesson has no sky over it");
    let (status, body) = game
        .act(
            "ana",
            "training",
            json!({"revision": 0, "card": "signature"}),
        )
        .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("LESSON"))
    );
    assert_eq!(body["run"]["revision"], 0);
    let last = game.walk("ana", "training", run).await;
    assert_eq!(last["run"]["result"]["outcome"], "won");
    assert!(
        last["rewards"].as_array().unwrap().is_empty(),
        "a lesson pays nothing"
    );
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(hub["character"]["trained"], true);
    assert_eq!(hub["runs"], json!({}), "a finished run is not in progress");

    // A chapter opens when the one before it is done.
    let (status, body) = game
        .post("ana", start, json!({"kind": "journey", "chapter": 2}))
        .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("CHAPTER_LOCKED"))
    );
    let (status, body) = game.post("ana", start, json!({"kind": "gate"})).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("GATE_LOCKED"))
    );
    let (status, body) = game.post("ana", start, journey.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let run = body["run"].clone();
    assert_eq!(run["chapter"]["number"], 1);
    assert!(run["sky"]["effects"].is_array(), "{run}");
    let places = run["road"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["place"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(places.len(), 18);
    assert_eq!(places.iter().filter(|place| **place == "gift").count(), 5);
    assert_eq!(places.iter().filter(|place| **place == "forge").count(), 2);
    assert_eq!(places.iter().filter(|place| **place == "battle").count(), 5);
    assert_eq!(places.first(), Some(&"tale"));
    assert_eq!(places.last(), Some(&"guardian"));
    // Two charms that worked in one round on this road, for the codex.
    game.rig("ana", "journey", |run| {
        run.totals
            .pairs
            .push((rules::Charm::Iron, rules::Charm::TwinCoin));
    })
    .await;
    // One at a time: a second start is told of the first, and changes nothing.
    let (status, body) = game.post("ana", start, journey.clone()).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("RUN_ACTIVE"))
    );
    assert_eq!(body["run"]["id"], run["id"]);

    // A move names the revision it was played from, and is one thing.
    let act = |body: Value| game.act("ana", "journey", body);
    for body in [
        json!({"revision": 0}),
        json!({"revision": 0, "card": "strike", "choice": 0}),
        json!({"revision": 0, "card": "strike", "pass": true}),
        json!({"revision": 0, "pass": false}),
        json!({"revision": 0, "card": "fireball"}),
        json!({"revision": 0, "card": "strike", "damage": 99}),
        json!({"revision": 0, "card": "strike", "hp": 40}),
        json!({"card": "strike"}),
    ] {
        let (status, _) = act(body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    let (status, _) = game
        .act("ana", "quest", json!({"revision": 0, "card": "strike"}))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Nobody plays another member's run: theirs is the only one they reach.
    let (status, body) = game
        .act("ben", "journey", json!({"revision": 0, "card": "strike"}))
        .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("NO_RUN"))
    );

    // Choose the opening pillar; legacy manual clients can still play a
    // card, while the current native app uses the automatic endpoint.
    let entered = game.enter("ana", run.clone()).await;
    assert_eq!(entered["revision"], 2);
    let (status, first) = act(json!({"revision": 2, "card": "strike"})).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["run"]["revision"], 3);
    assert_eq!(first["run"]["fight"]["energy"], 1);
    assert_eq!(first["events"][0]["what"], "card");
    let hp = first["run"]["fight"]["foe"]["hp"].clone();
    // Sent again, because its answer was lost: made once, and told how it stands.
    let (status, again) = act(json!({"revision": 2, "card": "strike"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (&again["replayed"], &again["run"]["revision"]),
        (&json!(true), &json!(3))
    );
    assert_eq!(again["run"]["fight"]["foe"]["hp"], hp);
    assert_eq!(again["run"]["fight"]["energy"], 1);
    // Another move from the old turn, or from a turn that never was: refused.
    for body in [
        json!({"revision": 2, "card": "guard"}),
        json!({"revision": 7, "card": "strike"}),
        json!({"revision": -1, "card": "strike"}),
    ] {
        let (status, stale) = act(body.clone()).await;
        assert_eq!(
            (status, stale["code"].as_str()),
            (StatusCode::CONFLICT, Some("STALE")),
            "{body}"
        );
        assert_eq!(stale["run"]["revision"], 3);
    }
    // The same move twice at the same moment: it is played once.
    let both = together((0..2).map(|_| act(json!({"revision": 3, "card": "guard"})))).await;
    assert!(
        both.iter().any(|(status, _)| *status == StatusCode::OK),
        "{both:?}"
    );
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(hub["runs"]["journey"]["revision"], 4, "{both:?}");
    // A card there is no Energy for costs nothing and moves nothing.
    game.rig("ana", "journey", |run| {
        if let Stage::Fight(fight) = &mut run.stage {
            fight.energy = 1;
        }
    })
    .await;
    let revision = hub["runs"]["journey"]["revision"].clone();
    let (status, body) = act(json!({"revision": revision, "card": "signature"})).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("NO_ENERGY"))
    );
    let (status, body) = act(json!({"revision": revision, "choice": 0})).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("NOT_NOW"))
    );

    // Six fights pay once: four ordinary 6s, the elite's 16, the guardian's
    // 30 and 40 for completion. The chapter still earns 110 XP.
    let run = game.get("ana", "/api/arcana").await["runs"]["journey"].clone();
    let last = game.walk("ana", "journey", run).await;
    assert_eq!(last["run"]["result"]["outcome"], "won", "{last}");
    assert_eq!(last["run"]["result"]["earned"], 110);
    assert!(
        !last["run"]["result"]["lines"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        last["rewards"],
        json!([{"xp": 30, "why": "Guardian defeated"}, {"xp": 40, "why": "Adventure completed"}])
    );
    assert_eq!(
        last["character"]["unlocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["slot-1", "lantern-shard", "root-stone", "ember-thread"]
    );
    let mut progress = last["character"].clone();
    progress.as_object_mut().unwrap().remove("unlocks");
    assert_eq!(
        progress,
        json!({"level": 2, "xp": 110, "into": 10, "next": 125, "leveledUp": true})
    );
    assert_eq!(game.xp("ana").await, 110);
    assert_eq!(
        game.count(
            "SELECT sum(xp)::bigint FROM arcana_rewards WHERE user_id=$1",
            "ana"
        )
        .await,
        110
    );
    assert_eq!(
        game.count(
            "SELECT count(*) FROM arcana_rewards WHERE user_id=$1",
            "ana"
        )
        .await,
        7
    );
    // The last move sent again pays nothing more, and a finished run takes no move.
    let ended = last["run"]["revision"].as_i64().unwrap();
    let (status, again) = act(json!({"revision": ended - 1, "card": "strike"})).await;
    assert_eq!((status, &again["replayed"]), (StatusCode::OK, &json!(true)));
    assert!(
        again.get("character").is_none(),
        "a replay cannot reannounce or reaward unlocks"
    );
    let (status, over) = act(json!({"revision": ended, "card": "strike"})).await;
    assert_eq!(
        (status, over["code"].as_str()),
        (StatusCode::CONFLICT, Some("RUN_OVER"))
    );
    let (status, over) = game
        .post(
            "ana",
            "/api/arcana/runs/journey/abandon",
            json!({"revision": ended}),
        )
        .await;
    assert_eq!(
        (status, over["code"].as_str()),
        (StatusCode::CONFLICT, Some("RUN_OVER"))
    );
    assert_eq!(game.xp("ana").await, 110);

    // What it left on the character: the next chapter, the count, the codex,
    // and one line of history that holds nothing of the birth.
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(hub["runs"], json!({}));
    assert_eq!(
        (&hub["character"]["adventures"], &hub["character"]["won"]),
        (&json!(1), &json!(1))
    );
    let chapters = hub["realm"]["chapters"].as_array().unwrap();
    assert_eq!(
        (
            &chapters[0]["done"],
            &chapters[1]["open"],
            &chapters[2]["open"]
        ),
        (&json!(true), &json!(true), &json!(false))
    );
    assert_eq!(hub["gate"]["open"], true);
    let met = hub["codex"]["enemies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["met"] == true)
        .count();
    assert_eq!(met, 5, "three ordinary enemies, an elite and the guardian");
    assert_eq!(
        hub["codex"]["tales"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["met"] == true)
            .count(),
        1
    );
    assert!(
        hub["codex"]["pairs"]
            .as_array()
            .unwrap()
            .contains(&json!(["Iron Charm", "Twin Coin"]))
    );
    let (outcome, chapter, avatar): (i16, i16, i16) = sqlx::query_as(
        "SELECT outcome, chapter, avatar FROM arcana_history WHERE user_id='ana' AND kind=0",
    )
    .fetch_one(&game.db.pool)
    .await
    .unwrap();
    assert_eq!((outcome, chapter), (0, 1));
    assert!((0..22).contains(&avatar));
    let columns: Vec<String> = sqlx::query_scalar("SELECT column_name::text FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='arcana_history'")
        .fetch_all(&game.db.pool)
        .await
        .unwrap();
    assert!(
        !columns
            .iter()
            .any(|c| c.contains("birth") || c.contains("sky")),
        "{columns:?}"
    );

    // The next adventure takes the place of the finished one. One left
    // behind keeps what its fights secured, and opens nothing.
    let (status, body) = game
        .post("ana", start, json!({"kind": "journey", "chapter": 2}))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["run"]["chapter"]["number"], 2);
    let won = game.win("ana", "journey", &body["run"]["revision"]).await;
    assert_eq!(won["rewards"], json!([{"xp": 6, "why": "Battle won"}]));
    let (status, left) = game
        .post(
            "ana",
            "/api/arcana/runs/journey/abandon",
            json!({"revision": won["run"]["revision"]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{left}");
    assert_eq!(
        (
            &left["run"]["result"]["outcome"],
            &left["run"]["result"]["earned"]
        ),
        (&json!("left"), &json!(6))
    );
    assert_eq!(game.xp("ana").await, 116);
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(
        (&hub["character"]["adventures"], &hub["character"]["won"]),
        (&json!(2), &json!(1))
    );
    assert_eq!(hub["realm"]["chapters"][2]["open"], false);
    assert_eq!(
        game.count(
            "SELECT count(*) FROM arcana_history WHERE user_id=$1 AND kind=0",
            "ana"
        )
        .await,
        2
    );

    // A road lost: it says what ended it and what to try, keeps what was
    // secured before, and the enemy it fell to is kept for the counts.
    let (status, body) = game.post("ana", start, journey.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut run = game.enter("ana", body["run"].clone()).await;
    let foe = run["fight"]["foe"]["name"].as_str().unwrap().to_owned();
    for _ in 0..12 {
        if run["stage"] == "done" {
            break;
        }
        game.rig("ana", "journey", |run| {
            if let Stage::Fight(fight) = &mut run.stage {
                fight.hp = 1;
            }
        })
        .await;
        let (status, body) = act(json!({"revision": run["revision"], "pass": true})).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        run = body["run"].clone();
    }
    assert_eq!(run["result"]["outcome"], "lost", "{run}");
    assert_eq!(run["result"]["earned"], 0);
    assert!(
        run["result"]["cause"].as_str().unwrap().starts_with(&foe),
        "{run}"
    );
    assert!(!run["result"]["advice"].as_str().unwrap().is_empty());
    assert_eq!(game.xp("ana").await, 116);
    let fell: Option<i16> = sqlx::query_scalar(
        "SELECT foe FROM arcana_history WHERE user_id='ana' AND kind=0 AND outcome=1",
    )
    .fetch_one(&game.db.pool)
    .await
    .unwrap();
    assert!(fell.is_some());
    assert_eq!(
        game.count(
            "SELECT count(*) FROM arcana_history WHERE user_id=$1 AND foe IS NOT NULL",
            "ana"
        )
        .await,
        1
    );
    game.end().await;
}

#[tokio::test]
async fn automatic_turn_retries_and_concurrent_wins_never_replay_or_repay() {
    let Some(game) = Game::new().await else {
        return;
    };
    game.ready("auto", "1992-10-24").await;
    let (status, begun) = game
        .post("auto", "/api/arcana/adventures", json!({"kind":"journey"}))
        .await;
    assert_eq!(status, StatusCode::OK);
    game.enter("auto", begun["run"].clone()).await;
    game.rig("auto", "journey", |run| {
        if let Stage::Fight(fight) = &mut run.stage {
            fight.foe.hp = 150;
            fight.foe.max_hp = 150;
        }
    })
    .await;
    let (status, first) = game
        .act("auto", "journey", json!({"revision":2,"auto":true}))
        .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["run"]["revision"], 3);
    assert_eq!(first["run"]["fight"]["round"], 2);
    let (status, retry) = game
        .act("auto", "journey", json!({"revision":2,"auto":true}))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(retry["replayed"], true);
    assert_eq!(retry["run"], first["run"]);
    assert_eq!(retry["events"], json!([]));
    assert_eq!(retry["rewards"], json!([]));
    let (status, stale) = game
        .act("auto", "journey", json!({"revision":2,"card":"strike"}))
        .await;
    assert_eq!(
        (status, stale["code"].as_str()),
        (StatusCode::CONFLICT, Some("STALE"))
    );
    game.rig("auto", "journey", |run| {
        if let Stage::Fight(fight) = &mut run.stage {
            fight.foe.hp = 1;
        }
    })
    .await;
    let both =
        together((0..2).map(|_| game.act("auto", "journey", json!({"revision":3,"auto":true}))))
            .await;
    assert!(both.iter().any(|(status, _)| *status == StatusCode::OK));
    let hub = game.get("auto", "/api/arcana").await;
    assert_eq!(hub["runs"]["journey"]["revision"], 4);
    assert_eq!(hub["runs"]["journey"]["stage"], "offer");
    assert_eq!(game.xp("auto").await, 6);
    let (status, _) = game
        .act("auto", "journey", json!({"revision":4,"auto":true}))
        .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "combat stops at player choices"
    );
    assert_eq!(game.xp("auto").await, 6);
    game.end().await;
}

#[tokio::test]
async fn an_adventure_keeps_its_sky_and_a_failed_reading_never_becomes_a_calm_one() {
    let Some(game) = Game::new().await else {
        return;
    };
    // A member of this test alone: readings in flight are shared by the
    // member's id, and this one's are made to fail.
    game.ready("sol", "1992-10-24").await;
    let start = "/api/arcana/adventures";
    let now = Utc::now();

    // The game's sky is the transit service's answer for the sealed birth:
    // every condition and every aspect shown is one of its rows.
    let account = game.s.db.user("sol").await.unwrap().unwrap();
    let birth = sky::Birth::of(&account, now).unwrap();
    let read = {
        let birth = birth.clone();
        tokio::task::spawn_blocking(move || {
            let natal = crate::ephemeris::chart(
                chrono::DateTime::from_timestamp(birth.moment, 0).unwrap(),
                birth.latitude,
                birth.longitude,
            )
            .unwrap();
            (
                sky::read(&birth, now).unwrap(),
                crate::platform::charts::passing(&natal, now).unwrap(),
            )
        })
        .await
        .unwrap()
    };
    let (sky, rows) = read;
    let lunar = sky
        .lunar
        .as_ref()
        .expect("actual Sun/Moon transit rows carry lunar geometry");
    let sun = rows
        .iter()
        .find(|r| r.planet == "Sun")
        .unwrap()
        .longitude()
        .unwrap();
    let moon = rows
        .iter()
        .find(|r| r.planet == "Moon")
        .unwrap()
        .longitude()
        .unwrap();
    let angle = (moon - sun).rem_euclid(360.);
    assert_eq!(
        lunar.angle_hundredths,
        ((angle * 100.).round() as u32 % 36000) as u16
    );
    let illumination = ((1. - angle.to_radians().cos()) * 50.).round() as u8;
    assert_eq!(lunar.illumination, illumination);
    assert_eq!(lunar.at, sky.at);
    assert_eq!(sky.transit_revision, 1);
    assert!(sky.transits.len() <= 3);
    assert!(
        sky.transits
            .iter()
            .filter(|transit| transit.challenging())
            .count()
            <= 2
    );
    assert_eq!(sky, sky::select(&rows, now, true));
    for aspect in sky.active_aspects().iter().chain(&sky.others) {
        let found = rows.iter().any(|row| {
            row.planet == crate::ephemeris::PLANETS[usize::from(aspect.planet)]
                && row.aspects_to_natal.iter().any(|to| {
                    to.natal_planet == crate::ephemeris::PLANETS[usize::from(aspect.point)]
                        && to.aspect_type
                            == crate::platform::charts::TRANSIT_ASPECTS[usize::from(aspect.kind)].0
                        && (to.orb * 100.).round() as u16 == aspect.orb
                        && to.is_applying == aspect.applying
                })
        });
        assert!(
            found,
            "{} is not one of the transit service's aspects",
            aspect.source()
        );
    }

    // An adventure begins under the reading kept, and keeps it whatever the
    // sky moves to: here two conditions that ask for care.
    let kept = |at: i64, weather: &[rules::Weather]| sky::Sky {
        at,
        lunar: None,
        transits: Vec::new(),
        transit_revision: 0,
        stale: false,
        hash: "kept".into(),
        influences: weather
            .iter()
            .map(|weather| {
                let (planet, point, kind) = match weather {
                    rules::Weather::Heat => (4, 1, 2),
                    rules::Weather::Weight => (6, 6, 2),
                    rules::Weather::Vitality => (0, 4, 3),
                    _ => panic!("this test has three explicit transit identities"),
                };
                sky::Influence {
                    weather: *weather,
                    aspect: sky::Aspect {
                        planet,
                        point,
                        kind,
                        orb: 40,
                        applying: true,
                    },
                }
            })
            .collect(),
        others: Vec::new(),
    };
    let keep = |sky: sky::Sky| {
        let pool = game.db.pool.clone();
        async move {
            sqlx::query("UPDATE arcana_profiles SET sky=$1 WHERE user_id='sol'")
                .bind(rmp_serde::to_vec_named(&sky).unwrap())
                .execute(&pool)
                .await
                .unwrap();
        }
    };
    let hard = [rules::Weather::Heat, rules::Weather::Weight];
    keep(kept(now.timestamp() - 60, &hard)).await;
    let (status, body) = game.post("sol", start, json!({"kind": "journey"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let effects = |run: &Value| -> Vec<String> {
        run["sky"]["effects"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(effects(&body["run"]), ["transit-4-1-2", "transit-6-6-2"]);
    assert_eq!(
        body["run"]["sky"]["effects"][0]["source"],
        "Mars is square your natal Moon"
    );
    assert_eq!(
        body["run"]["sky"]["effects"][0]["rule"],
        "The heart runs hot. Each Strike gains 1 damage; the second Strike of a round attempts 1 Pressure. A turn containing Ground and Strike has no repeated-Strike cost."
    );
    // The sky moves on. The adventure does not.
    keep(kept(now.timestamp(), &[rules::Weather::Vitality])).await;
    let hub = game.get("sol", "/api/arcana").await;
    assert_eq!(hub["sky"]["effects"][0]["id"], "transit-0-4-3");
    assert_eq!(
        effects(&hub["runs"]["journey"]),
        ["transit-4-1-2", "transit-6-6-2"]
    );
    let won = game
        .win("sol", "journey", &hub["runs"]["journey"]["revision"])
        .await;
    assert_eq!(effects(&won["run"]), ["transit-4-1-2", "transit-6-6-2"]);
    // A genuinely pre-upgrade saved sky stays on its original rules even
    // while the hub describes the current composed sky for the next run.
    game.rig("sol", "journey", |run| {
        run.sky = Some(kept(now.timestamp() - 60, &hard));
        run.kit.transits.clear();
        run.kit.sky = hard.to_vec();
    })
    .await;
    let restored = game.get("sol", "/api/arcana").await;
    assert_eq!(effects(&restored["runs"]["journey"]), ["heat", "weight"]);
    assert_eq!(restored["sky"]["effects"][0]["id"], "transit-0-4-3");
    let (status, _) = game
        .post(
            "sol",
            "/api/arcana/runs/journey/abandon",
            json!({"revision": won["run"]["revision"]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    // The sky cannot be read: the sealed birth is given a moment no chart
    // can be cast for. A reading of the last hours still begins an
    // adventure, and the page is told it is an older one.
    let mut unreadable = birth.clone();
    unreadable.moment = i64::MAX;
    sqlx::query("UPDATE arcana_profiles SET birth=$1 WHERE user_id='sol'")
        .bind(store::seal(&game.s, &unreadable).unwrap())
        .execute(&game.db.pool)
        .await
        .unwrap();
    keep(kept(now.timestamp() - 2 * 3600, &hard)).await;
    let hub = game.get("sol", "/api/arcana").await;
    assert_eq!(hub["sky"]["stale"], true, "{}", hub["sky"]);
    let (status, body) = game.post("sol", start, json!({"kind": "journey"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(effects(&body["run"]), ["transit-4-1-2", "transit-6-6-2"]);
    assert_eq!(body["run"]["sky"]["stale"], true);
    // Provenance survives the stored-run round trip, not just the start response.
    let hub = game.get("sol", "/api/arcana").await;
    assert_eq!(hub["runs"]["journey"]["sky"]["stale"], true);
    let (status, _) = game
        .post(
            "sol",
            "/api/arcana/runs/journey/abandon",
            json!({"revision": 0}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    // Older than that, or none at all: no adventure begins, and none is
    // given a calm sky to begin under. The hub still opens.
    for older in [Some(kept(now.timestamp() - 7 * 3600, &hard)), None] {
        match older {
            Some(sky) => keep(sky).await,
            None => {
                sqlx::query("UPDATE arcana_profiles SET sky=NULL WHERE user_id='sol'")
                    .execute(&game.db.pool)
                    .await
                    .unwrap();
            }
        }
        let hub = game.get("sol", "/api/arcana").await;
        assert_eq!(hub["sky"], Value::Null);
        assert!(hub["character"]["avatar"]["id"].is_string());
        let (status, body) = game.post("sol", start, json!({"kind": "journey"})).await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::SERVICE_UNAVAILABLE, Some("SKY_UNAVAILABLE"))
        );
        let hub = game.get("sol", "/api/arcana").await;
        assert_eq!(hub["runs"], json!({}));
    }
    // A sealed birth is opened for its own account only.
    sqlx::query("UPDATE arcana_profiles SET birth=$1 WHERE user_id='sol'")
        .bind(
            store::seal(
                &game.s,
                &sky::Birth {
                    owner: "someone-else".into(),
                    ..birth
                },
            )
            .unwrap(),
        )
        .execute(&game.db.pool)
        .await
        .unwrap();
    let (status, _) = game.send("GET", "sol", "/api/arcana", Value::Null).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    game.end().await;
}

#[tokio::test]
async fn the_daily_gate_pays_once_a_day_and_keeps_the_best_score() {
    let Some(game) = Game::new().await else {
        return;
    };
    game.ready("ana", "1992-10-24").await;
    sqlx::query("UPDATE arcana_profiles SET chapter=2 WHERE user_id='ana'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    let start = "/api/arcana/adventures";
    let gate = json!({"kind": "gate"});
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(
        hub["gate"],
        json!({"day": Utc::now().date_naive().to_string(), "open": true, "opensAfter": "The Threshold", "best": null, "cleared": false, "xp": 20})
    );

    // Cleared: 20 XP, and the day's score.
    let (status, body) = game.post("ana", start, gate.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["run"]["road"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["place"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["battle", "elite", "camp", "guardian"]
    );
    let first = game.walk("ana", "gate", body["run"].clone()).await;
    assert_eq!(
        first["rewards"],
        json!([{"xp": 20, "why": "Daily Gate cleared"}])
    );
    let score = first["run"]["result"]["score"].as_u64().unwrap();
    assert!(score > 500, "{first}");
    assert_eq!(game.xp("ana").await, 20);
    // Left on the way the second time: the day keeps the better score.
    let (_, body) = game.post("ana", start, gate.clone()).await;
    let won = game.win("ana", "gate", &body["run"]["revision"]).await;
    let (status, left) = game
        .post(
            "ana",
            "/api/arcana/runs/gate/abandon",
            json!({"revision": won["run"]["revision"]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{left}");
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(
        (&hub["gate"]["best"], &hub["gate"]["cleared"]),
        (&json!(score), &json!(true))
    );
    // Cleared again the same day: played, scored, and not paid twice.
    let (_, body) = game.post("ana", start, gate.clone()).await;
    let again = game.walk("ana", "gate", body["run"].clone()).await;
    assert_eq!(again["run"]["result"]["outcome"], "won");
    assert_eq!(again["rewards"], json!([]));
    assert_eq!(again["run"]["result"]["earned"], 0);
    assert_eq!(game.xp("ana").await, 20);
    assert_eq!(
        game.count("SELECT count(*) FROM arcana_trials WHERE user_id=$1", "ana")
            .await,
        1
    );
    assert_eq!(
        game.count(
            "SELECT count(*) FROM arcana_history WHERE user_id=$1 AND kind=2",
            "ana"
        )
        .await,
        3
    );
    // The same enemies for everyone that day: a second member meets the first's.
    game.ready("ben", "1990-06-15").await;
    sqlx::query("UPDATE arcana_profiles SET chapter=2 WHERE user_id='ben'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    let (_, theirs) = game.post("ben", start, gate.clone()).await;
    let (_, mine) = game.post("ana", start, gate).await;
    assert_eq!(
        theirs["run"]["fight"]["foe"]["id"],
        mine["run"]["fight"]["foe"]["id"]
    );
    game.end().await;
}

#[tokio::test]
async fn journey_vision_is_account_authorized_saved_and_shared_in_daily_duels() {
    let Some(game) = Game::new().await else {
        return;
    };
    game.ready("ana", "1992-10-24").await;
    game.ready("ben", "1990-06-15").await;
    sqlx::raw_sql("INSERT INTO friendships(id,requester_id,addressee_id,status) VALUES ('f1','ana','ben','accepted');
        INSERT INTO arcana_light(user_id,environment,visions,last) VALUES
        ('ana','Production',ARRAY['wolf','storm'],'storm'),
        ('ana','Sandbox',ARRAY['moth'],'moth')")
        .execute(&game.db.pool).await.unwrap();
    let start = "/api/arcana/adventures?starlit=true&moonwater=true";
    let duel = "/api/arcana/duels?starlit=true&mirror=true&visions=true";
    let daily = game.get("ana", "/api/arcana").await["duelVision"].clone();
    assert!(super::sanctum::relic(daily.as_str().unwrap()));
    assert_eq!(game.get("ben", "/api/arcana").await["duelVision"], daily);
    for (user, env, request, vision, source) in [
        ("ana", "Production", "wolf", json!("wolf"), "equipped"),
        ("ana", "Production", "moth", json!("storm"), "last"),
        ("ana", "Production", "unknown", json!("storm"), "last"),
        ("ana", "Sandbox", "moth", daily.clone(), "loan"),
        ("ben", "Production", "wolf", daily.clone(), "loan"),
    ] {
        let mut body = json!({"kind":"journey","experience":"tarotJourneys","journeyPath":"arcana","lightEnvironment":env,"vision":request});
        if env == "Sandbox" {
            body["appTransaction"] = json!("invalid");
        }
        let (status, response) = game.post(user, start, body.clone()).await;
        assert_eq!(status, StatusCode::OK, "{response}");
        let run = &response["run"];
        assert_eq!(run["vision"], vision);
        assert_eq!(run["visionStatus"], source);
        assert_eq!(run["visionUsed"], false);
        // Starting again, even with another equipped power, cannot change a saved run.
        body["vision"] = json!("storm");
        assert_eq!(game.post(user, start, body).await.0, StatusCode::CONFLICT);
        let saved = game.get(user, "/api/arcana").await["runs"]["journey"].clone();
        assert_eq!(saved["id"], run["id"]);
        assert_eq!(saved["vision"], vision);
        assert_eq!(saved["visionStatus"], source);
        assert_eq!(
            game.post(
                user,
                "/api/arcana/runs/journey/abandon",
                json!({"revision":run["revision"]})
            )
            .await
            .0,
            StatusCode::OK
        );
    }
    assert_eq!(
        game.post("ana", start, json!({"kind":"training","vision":"wolf"}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        game.post("ana", duel, json!({"rival":"ben","vision":"wolf"}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let (status, legacy) = game
        .post(
            "ana",
            start,
            json!({"kind":"journey","experience":"tarotJourneys"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{legacy}");
    assert!(legacy["run"]["vision"].is_null());
    for (user, rival) in [("ana", "ben"), ("ben", "ana")] {
        let (status, reply) = game.post(user, duel, json!({"rival":rival})).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply["run"]["visionStatus"], "duel");
        assert_eq!(reply["run"]["vision"], daily);
        assert_eq!(
            game.get(user, "/api/arcana").await["runs"]["duel"]["vision"],
            daily
        );
    }
    game.end().await;
}

#[tokio::test]
async fn light_by_play_rewards_only_real_endings_and_improvements_once_per_day() {
    let Some(game) = Game::new().await else {
        return;
    };
    game.ready("ana", "1992-10-24").await;
    game.ready("ben", "1990-06-15").await;
    sqlx::raw_sql("UPDATE arcana_profiles SET avatar=0 WHERE user_id='ana';
        UPDATE arcana_profiles SET avatar=4 WHERE user_id='ben';
        INSERT INTO friendships(id,requester_id,addressee_id,status) VALUES ('f1','ana','ben','accepted')")
        .execute(&game.db.pool).await.unwrap();
    let wallet = "/api/arcana/sanctum/spins?environment=Production";
    let duel = "/api/arcana/duels";
    assert_eq!(game.get("ana", wallet).await["spins"], 2);
    for (ending, expected) in [
        ("abandon", 0),
        ("lost", 1),
        ("lost", 0),
        ("won", 1),
        ("won", 0),
    ] {
        let (status, begin) = game.post("ana", duel, json!({"rival":"ben"})).await;
        assert_eq!(status, StatusCode::OK, "{begin}");
        let revision = &begin["run"]["revision"];
        match ending {
            "abandon" => assert_eq!(
                game.post(
                    "ana",
                    "/api/arcana/runs/duel/abandon",
                    json!({"revision":revision})
                )
                .await
                .0,
                StatusCode::OK
            ),
            "lost" => {
                game.rig("ana", "duel", |run| {
                    if let Stage::Fight(fight) = &mut run.stage {
                        fight.hp = 1;
                    }
                })
                .await;
                let command = json!({"revision":revision,"pass":true});
                let (_, end) = game.act("ana", "duel", command.clone()).await;
                assert_eq!(end["run"]["result"]["outcome"], "lost");
                assert_eq!(game.act("ana", "duel", command).await.1["replayed"], true);
            }
            _ => {
                game.win("ana", "duel", revision).await;
            }
        }
        let current = game.get("ana", wallet).await;
        assert_eq!(current["earnedNow"], expected, "{current}");
        assert_eq!(current["journeyEarned"], 0);
    }
    assert_eq!(game.get("ben", wallet).await["spins"], 2);
    assert_eq!(game.get("ana", wallet).await["spins"], 4);
    let journey = "/api/arcana/adventures";
    for _ in 0..2 {
        let (status, begin) = game.post("ana", journey, json!({"kind":"journey"})).await;
        assert_eq!(status, StatusCode::OK, "{begin}");
        let end = game.walk("ana", "journey", begin["run"].clone()).await;
        assert_eq!(end["run"]["result"]["outcome"], "won");
        let light = game.get("ana", wallet).await;
        assert_eq!(light["spins"], 6);
        assert_eq!(light["journeyEarned"], 2);
        assert_eq!(light["duelEarned"], 2);
    }
    game.end().await;
}

#[tokio::test]
async fn a_duel_is_with_a_friend_who_has_a_character_and_pays_once_a_day_each() {
    let Some(game) = Game::new().await else {
        return;
    };
    game.ready("ana", "1992-10-24").await;
    game.ready("ben", "1990-06-15").await;
    game.member("cleo", Some("1988-03-03")).await;
    game.ready("dan", "1985-01-20").await;
    // Characters by hand, so the numbers below hold: the Fool against the Emperor.
    sqlx::raw_sql(
        "UPDATE arcana_profiles SET avatar=0 WHERE user_id='ana';
         UPDATE arcana_profiles SET avatar=4, xp=225, third=0 WHERE user_id='ben';
         UPDATE users SET nick='benedict' WHERE id='ben';
         INSERT INTO friendships(id,requester_id,addressee_id,status) VALUES
           ('f1','ana','ben','accepted'),('f2','cleo','ana','accepted'),('f3','ana','dan','pending');",
    )
    .execute(&game.db.pool)
    .await
    .unwrap();
    let duels = "/api/arcana/duels";

    // Only a friend, and only one who has a character.
    for (rival, status) in [
        ("cleo", StatusCode::NOT_FOUND),
        ("dan", StatusCode::NOT_FOUND),
        ("nobody", StatusCode::NOT_FOUND),
        ("ana", StatusCode::BAD_REQUEST),
        ("", StatusCode::BAD_REQUEST),
    ] {
        let (got, body) = game.post("ana", duels, json!({"rival": rival})).await;
        assert_eq!(got, status, "{rival}: {body}");
    }
    let (status, _) = game
        .post("ana", duels, json!({"rival": "ben", "plan": [0, 0, 0]}))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let friends = game.get("ana", "/api/arcana/friends").await;
    assert_eq!(
        friends["friends"],
        json!([{
            "id": "ben",
            "name": "benedict",
            "avatar": {"id": "emperor", "numeral": "IV", "name": "The Emperor"},
            "level": 3,
            "record": {"wins": 0, "losses": 0},
            "theirs": {"wins": 0, "losses": 0},
            "xpToday": true,
            "gate": null,
        }])
    );

    // The friend's character stands with its own duel HP and its talent's,
    // the challenger with theirs, and it plays its plan in the open.
    let (status, body) = game.post("ana", duels, json!({"rival": "ben"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let run = &body["run"];
    assert_eq!(
        run["rival"],
        json!({"id": "ben", "name": "benedict", "avatar": "emperor", "avatarName": "The Emperor", "level": 3})
    );
    let fight = &run["fight"];
    assert_eq!(
        (&fight["hp"], &fight["maxHp"]),
        (&json!(42), &json!(42)),
        "the Fool's duel HP"
    );
    assert_eq!(
        (&fight["foe"]["hp"], &fight["foe"]["name"]),
        (&json!(70), &json!("The Emperor"))
    );
    assert_eq!(fight["foe"]["intent"]["name"], "Strike, Strike");
    assert_eq!(fight["foe"]["intent"]["hits"], json!([12]));
    assert_eq!(fight["roundsMost"], 12);
    assert!(run["sky"].is_null() && run["charms"].as_array().unwrap().is_empty());
    let (status, body) = game.post("ana", duels, json!({"rival": "ben"})).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("RUN_ACTIVE"))
    );

    // Won: 15 XP, the first time that day.
    let won = game.win("ana", "duel", &json!(0)).await;
    assert_eq!(won["run"]["result"]["outcome"], "won");
    assert_eq!(
        won["rewards"],
        json!([{"xp": 15, "why": "First win over this friend today"}])
    );
    assert_eq!(game.xp("ana").await, 15);
    // Won again: counted, and not paid.
    let (_, body) = game.post("ana", duels, json!({"rival": "ben"})).await;
    let again = game.win("ana", "duel", &body["run"]["revision"]).await;
    assert_eq!(
        (&again["rewards"], &again["run"]["result"]["earned"]),
        (&json!([]), &json!(0))
    );
    assert_eq!(game.xp("ana").await, 15);
    // Lost: the Emperor's two Strikes against 1 HP and no Block.
    let (_, body) = game.post("ana", duels, json!({"rival": "ben"})).await;
    game.rig("ana", "duel", |run| {
        if let Stage::Fight(fight) = &mut run.stage {
            fight.hp = 1;
        }
    })
    .await;
    let (status, lost) = game
        .act(
            "ana",
            "duel",
            json!({"revision": body["run"]["revision"], "pass": true}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{lost}");
    assert_eq!(lost["run"]["result"]["outcome"], "lost");
    assert!(
        lost["run"]["result"]["cause"]
            .as_str()
            .unwrap()
            .contains("Your friend's character")
    );
    assert!(lost["run"]["result"]["advice"].is_string());
    // Left: a loss as well.
    let (_, body) = game.post("ana", duels, json!({"rival": "ben"})).await;
    let (status, _) = game
        .post(
            "ana",
            "/api/arcana/runs/duel/abandon",
            json!({"revision": body["run"]["revision"]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let mine = game.get("ana", "/api/arcana/friends").await;
    assert_eq!(
        mine["friends"][0]["record"],
        json!({"wins": 2, "losses": 2})
    );
    assert_eq!(mine["friends"][0]["xpToday"], false);
    let theirs = game.get("ben", "/api/arcana/friends").await;
    assert_eq!(theirs["friends"][0]["id"], "ana");
    assert_eq!(
        theirs["friends"][0]["theirs"],
        json!({"wins": 2, "losses": 2})
    );
    assert_eq!(
        theirs["friends"][0]["record"],
        json!({"wins": 0, "losses": 0})
    );
    assert_eq!(theirs["friends"][0]["xpToday"], true);
    // A duel is not an adventure: it is not counted among them.
    assert_eq!(
        game.get("ana", "/api/arcana").await["character"]["adventures"],
        0
    );

    // Changing duel versions must not re-open the reward or duplicate a
    // replayed cast. Reopening the duel keeps the same limited hand.
    let (_, body) = game
        .post(
            "ana",
            "/api/arcana/duels?starlit=true&mirror=true",
            json!({"rival":"ben"}),
        )
        .await;
    let run = &body["run"];
    assert_eq!(run["controls"]["tarotCards"], true);
    assert_eq!(run["arena"]["reactionsLeft"], 3);
    let command = json!({"revision":0, "runId":run["id"], "weave":"spell.fireball.cast"});
    let (status, cast) = game.act("ana", "duel", command.clone()).await;
    assert_eq!(status, StatusCode::OK, "{cast}");
    assert_eq!(cast["run"]["fight"]["energy"], 1);
    let (_, replay) = game.act("ana", "duel", command).await;
    assert_eq!(replay["replayed"], true);
    assert_eq!(replay["run"], cast["run"]);
    let again = game.win("ana", "duel", &cast["run"]["revision"]).await;
    assert_eq!(again["rewards"], json!([]));
    assert_eq!(game.xp("ana").await, 15);

    // No longer friends: no duel, and nothing listed.
    sqlx::query("DELETE FROM friendships WHERE id='f1'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    let (status, _) = game.post("ana", duels, json!({"rival": "ben"})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        game.get("ana", "/api/arcana/friends").await["friends"],
        json!([])
    );
    // The friend's account goes: the records between them go with it.
    sqlx::query("DELETE FROM users WHERE id='ben'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    assert_eq!(
        game.count("SELECT count(*) FROM arcana_duels WHERE user_id=$1", "ana")
            .await,
        0
    );
    game.end().await;
}

#[tokio::test]
async fn talents_open_at_their_level_and_a_run_under_other_rules_is_closed() {
    let Some(game) = Game::new().await else {
        return;
    };
    game.ready("ana", "1992-10-24").await;
    let talents = "/api/arcana/talents";
    let third = json!({"level": 3, "choice": "hp"});

    // Not before its level, and nothing that is not one of the two.
    let (status, body) = game.post("ana", talents, third.clone()).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("TALENT_CLOSED"))
    );
    for body in [
        json!({"level": 3, "choice": "guard"}),
        json!({"level": 6, "choice": "hp"}),
        json!({"level": 9, "choice": "hp"}),
        json!({"level": 3}),
        json!({"level": 3, "choice": "hp", "xp": 9000}),
    ] {
        let (status, _) = game.post("ana", talents, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    sqlx::query("UPDATE arcana_profiles SET xp=224 WHERE user_id='ana'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    let (status, _) = game.post("ana", talents, third.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    sqlx::query("UPDATE arcana_profiles SET xp=225 WHERE user_id='ana'")
        .execute(&game.db.pool)
        .await
        .unwrap();
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(hub["character"]["level"], 3);
    assert_eq!(
        (
            &hub["character"]["talents"][0]["open"],
            &hub["character"]["talents"][1]["open"],
            &hub["character"]["maxHp"]
        ),
        (&json!(true), &json!(false), &json!(40))
    );
    let (status, body) = game.post("ana", talents, third.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // The talent of a level not reached stays closed.
    let (status, _) = game
        .post("ana", talents, json!({"level": 6, "choice": "guard"}))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(hub["character"]["talents"][0]["chosen"], "hp");
    assert_eq!(hub["character"]["maxHp"], 42);
    // The next adventure is played with it.
    let (status, body) = game
        .post("ana", "/api/arcana/adventures", json!({"kind": "journey"}))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        (&body["run"]["hp"], &body["run"]["maxHp"]),
        (&json!(42), &json!(42))
    );
    // A talent can be changed, at no cost. The adventure under way keeps
    // the one it began with.
    let (status, body) = game
        .post("ana", talents, json!({"level": 3, "choice": "strike"}))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(hub["character"]["talents"][0]["chosen"], "strike");
    assert_eq!(hub["character"]["maxHp"], 40);
    assert_eq!(hub["runs"]["journey"]["maxHp"], 42);
    assert_eq!(game.xp("ana").await, 225);

    // A run kept under rules this service no longer plays by is closed when
    // it is next touched. What it earned stays, and a new one can begin.
    let won = game.win("ana", "journey", &json!(0)).await;
    assert_eq!(won["rewards"][0]["xp"], 6);
    game.rig("ana", "journey", |run| run.rules = 0).await;
    let (status, body) = game
        .act(
            "ana",
            "journey",
            json!({"revision": won["run"]["revision"], "choice": 0}),
        )
        .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::GONE, Some("RUN_RETIRED"))
    );
    assert_eq!(
        game.count(
            "SELECT count(*) FROM arcana_runs WHERE user_id=$1 AND kind=0",
            "ana"
        )
        .await,
        0
    );
    assert_eq!(game.xp("ana").await, 231);
    let (status, body) = game
        .act("ana", "journey", json!({"revision": 0, "choice": 0}))
        .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("NO_RUN"))
    );
    // The same, found by the hub: it says which kind was closed, once.
    let (status, _) = game
        .post("ana", "/api/arcana/adventures", json!({"kind": "journey"}))
        .await;
    assert_eq!(status, StatusCode::OK);
    sqlx::query("UPDATE arcana_runs SET state='\\x00' WHERE user_id='ana' AND kind=0")
        .execute(&game.db.pool)
        .await
        .unwrap();
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(
        (&hub["retired"], &hub["runs"]),
        (&json!(["journey"]), &json!({}))
    );
    let hub = game.get("ana", "/api/arcana").await;
    assert_eq!(hub["retired"], json!([]));
    // The new one begins with the talent as it is now.
    let (status, body) = game
        .post("ana", "/api/arcana/adventures", json!({"kind": "journey"}))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["run"]["maxHp"], 40);
    game.end().await;
}

#[tokio::test]
async fn held_special_retries_are_distinct_and_manual_release_resumes_without_repaying() {
    let Some(game) = Game::stored().await else {
        return;
    };
    game.member("held", Some("1990-05-01")).await;
    let (status, _) = game
        .post(
            "held",
            "/api/arcana/begin",
            json!({"date":"1990-05-01", "time":"08:30"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let snapshot: sky::Sky = serde_json::from_value(json!({"at":Utc::now().timestamp(), "hash":"held-fixture", "influences":[], "others":[], "stale":false})).unwrap();
    let run = Run::journey(
        rules::Kit {
            avatar: rules::MAGICIAN,
            ..rules::Kit::default()
        },
        1,
        snapshot,
        42,
    );
    store::start(
        &game.s,
        "held",
        super::Kind::Journey,
        "held-fixture",
        &run,
        None,
    )
    .await
    .unwrap()
    .unwrap();
    for revision in 0..2 {
        let (status, chosen) = game
            .act("held", "journey", json!({"revision":revision, "choice":0}))
            .await;
        assert_eq!(status, StatusCode::OK, "{chosen}");
    }
    game.rig("held", "journey", |run| {
        let Stage::Fight(f) = &mut run.stage else {
            panic!()
        };
        f.foe.hp = 500;
        f.foe.max_hp = 500;
        f.hp = 200;
        f.max_hp = 200;
        f.grace = rules::GRACE_FULL;
    })
    .await;
    let (status, held) = game
        .act(
            "held",
            "journey",
            json!({"revision":2, "auto":true, "holdSpecial":true}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{held}");
    assert_eq!(held["run"]["controls"]["holdSpecial"], true);
    assert_eq!(held["run"]["fight"]["grace"], 3);
    let (status, retry) = game
        .act(
            "held",
            "journey",
            json!({"revision":2, "auto":true, "holdSpecial":true}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(retry["replayed"], true);
    assert_eq!(retry["run"], held["run"]);
    let (status, wrong_retry) = game
        .act("held", "journey", json!({"revision":2, "auto":true}))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(wrong_retry["code"], "STALE");
    let (status, special) = game
        .act("held", "journey", json!({"revision":3, "card":"signature"}))
        .await;
    assert_eq!(status, StatusCode::OK, "{special}");
    assert!(
        special["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["what"] == "exalted")
    );
    let (status, retry) = game
        .act("held", "journey", json!({"revision":3, "card":"signature"}))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(retry["replayed"], true);
    assert_eq!(retry["run"], special["run"]);
    let (status, resumed) = game
        .act(
            "held",
            "journey",
            json!({"revision":4, "auto":true, "holdSpecial":true}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{resumed}");
    game.rig("held", "journey", |run| {
        let Stage::Fight(f) = &mut run.stage else {
            panic!()
        };
        f.foe.hp = 1;
    })
    .await;
    let both = together((0..2).map(|_| {
        game.act(
            "held",
            "journey",
            json!({"revision":5, "auto":true, "holdSpecial":true}),
        )
    }))
    .await;
    assert!(both.iter().any(|(status, _)| *status == StatusCode::OK));
    assert_eq!(game.xp("held").await, 6);
    let hub = game.get("held", "/api/arcana").await;
    assert_eq!(hub["runs"]["journey"]["revision"], 6);
    let (status, retry) = game
        .act(
            "held",
            "journey",
            json!({"revision":5, "auto":true, "holdSpecial":true}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(retry["replayed"], true);
    assert_eq!(game.xp("held").await, 6);
    let before = hub["runs"]["journey"].clone();
    let (status, refused) = game
        .act(
            "held",
            "journey",
            json!({"revision":6, "auto":true, "holdSpecial":true}),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(refused["run"], before);
    game.end().await;
}

#[test]
fn living_tactic_requests_are_exclusive_and_have_stable_separate_replay_keys() {
    use super::{Act, Move, equipment::Tactic};
    for tactic in [
        Tactic::Strike,
        Tactic::Guard,
        Tactic::Ground,
        Tactic::Signature,
        Tactic::Fireball,
        Tactic::LifeDrain,
        Tactic::DestinySwap,
        Tactic::MirrorWard,
        Tactic::MercyWard,
        Tactic::BoundarySeal,
    ] {
        let body = json!({"revision":4,"tactic":tactic.id()});
        assert_eq!(
            serde_json::from_value::<Move>(body.clone())
                .unwrap()
                .action(),
            Some(Act::Tactic(tactic))
        );
        assert_eq!(Act::Tactic(tactic).bytes(), [5, tactic as u8]);
        assert_ne!(Act::Tactic(tactic).bytes(), Act::Auto.bytes());
        for (field, value) in [
            ("auto", json!(true)),
            ("holdSpecial", json!(false)),
            ("pass", json!(false)),
            ("card", json!("strike")),
            ("choice", json!(0)),
        ] {
            let mut mixed = body.clone();
            mixed[field] = value;
            assert_eq!(
                serde_json::from_value::<Move>(mixed).unwrap().action(),
                None
            );
        }
    }
    assert!(
        serde_json::from_value::<Move>(json!({"revision":0,"tactic":"unearned-superpower"}))
            .is_err()
    );
    assert!(
        serde_json::from_value::<super::Start>(json!({"kind":"journey","experience":"other"}))
            .is_err()
    );
    assert!(
        serde_json::from_value::<super::Start>(json!({"kind":"journey"}))
            .unwrap()
            .experience
            .is_none()
    );
    assert!(
        serde_json::from_value::<super::Start>(
            json!({"kind":"journey","experience":"livingJourney"})
        )
        .unwrap()
        .experience
        .is_some()
    );
}

#[test]
fn tarot_commands_have_stable_distinct_replay_ids_and_reject_mixed_actions() {
    use super::{equipment::Tactic, tarot::Tarot};
    let mut keys = std::collections::BTreeSet::new();
    for (number, technique) in Tarot::ALL.into_iter().enumerate() {
        let tactic = Tactic::from_tarot(technique);
        let body = json!({"revision": 9, "tactic": format!("tarot-{}",technique.id())});
        let request: super::Move = serde_json::from_value(body.clone()).unwrap();
        let action = request.action().unwrap();
        assert_eq!(action, super::Act::Tactic(tactic));
        assert_eq!(action.bytes(), [5, 10 + number as u8]);
        assert!(keys.insert(action.bytes()));
        for extra in ["auto", "pass", "holdSpecial"] {
            let mut mixed = body.clone();
            mixed[extra] = true.into();
            assert!(
                serde_json::from_value::<super::Move>(mixed)
                    .unwrap()
                    .action()
                    .is_none()
            );
        }
    }
    assert!(
        serde_json::from_value::<super::Move>(json!({"revision":0,"tactic":"tarot-unknown"}))
            .is_err()
    );
    assert!(
        serde_json::from_value::<super::Move>(
            json!({"revision":0,"tactic":"tarot-fool","tarot":["world"]})
        )
        .is_err()
    );
    for path in ["arcana", "kabbalah", "kybalion"] {
        let request: super::Start = serde_json::from_value(
            json!({"kind":"journey","experience":"tarotJourneys","journeyPath":path}),
        )
        .unwrap();
        assert_eq!(request.journey_path.unwrap().id(), path);
    }
    assert!(
        serde_json::from_value::<super::Start>(
            json!({"kind":"journey","experience":"tarotJourneys","journeyPath":"invented"})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<super::Start>(
            json!({"kind":"journey","experience":"tarotJourneys","unlocked":["world"]})
        )
        .is_err()
    );
    let old: super::Leave = serde_json::from_value(json!({"revision":0})).unwrap();
    assert!(old.run_id.is_none());
    let new: super::Leave =
        serde_json::from_value(json!({"revision":0,"runId":"exact-road"})).unwrap();
    assert_eq!(new.run_id.as_deref(), Some("exact-road"));
}
