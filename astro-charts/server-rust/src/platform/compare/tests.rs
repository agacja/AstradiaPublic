use super::*;
use crate::platform::tests::{call, database, drop_database, platform_on};
use std::collections::BTreeSet;

// Four charts, as longitudes in `eph::PLANETS`' order, and a sky.
const A: [f64; 10] = [
    211.2, 195.4, 233.7, 246.1, 112.9, 183., 312.4, 284.6, 286.5, 231.8,
];
const B: [f64; 10] = [
    84.1, 340.2, 64.7, 48.7, 10.6, 104.9, 294.1, 278.2, 283.9, 225.4,
];
const C: [f64; 10] = [
    280.9, 335., 296.2, 306.1, 250.3, 94.7, 285.8, 275.9, 282.1, 227.2,
];
const SKY: [f64; 10] = [249., 160.2, 255.1, 225.3, 160., 148.4, 7.9, 62., 1.2, 304.3];

type Row = (&'static str, &'static str, &'static str, f64, f64);
/// What friends were shown for the pairs A and B, B and C, C and A, A and A:
/// the score, its label, the contacts with their orb and what each counts,
/// and the planets of the sky over both. Recorded from the social service's
/// `synastry.Compare` on 2026-12-01.
type Shown = (i32, &'static str, &'static [Row], &'static [&'static str]);
#[rustfmt::skip]
const SHOWN: [Shown; 4] = [
    (
        6,
        "Mixed, workable",
        &[
            ("Mars", "Saturn", "opposition", 1.2, -4.8),
            ("Uranus", "Jupiter", "opposition", 0.3, -3.8),
            ("Saturn", "Mars", "sextile", 1.8, 3.8),
            ("Jupiter", "Mercury", "trine", 1.7, 2.9),
            ("Mercury", "Saturn", "sextile", 0.4, 2.8),
            ("Venus", "Mars", "trine", 4.5, 2.3),
            ("Neptune", "Jupiter", "opposition", 1.6, -2.2),
            ("Moon", "Neptune", "square", 1.5, -2.2),
            ("Pluto", "Venus", "opposition", 3.1, -1.9),
            ("Neptune", "Venus", "trine", 2.2, 1.9),
            ("Uranus", "Pluto", "sextile", 0.8, 1.7),
            ("Moon", "Jupiter", "square", 0.5, 1.4),
            ("Uranus", "Venus", "trine", 4.1, 1.3),
            ("Moon", "Mars", "opposition", 4.8, -1.2),
        ],
        &["Saturn", "Venus", "Sun"],
    ),
    (
        6,
        "Mixed, workable",
        &[
            ("Moon", "Sun", "sextile", 0.7, 8.6),
            ("Moon", "Mars", "square", 0.1, -5.9),
            ("Mars", "Sun", "square", 0.3, -5.7),
            ("Mars", "Mars", "trine", 0.3, 5.7),
            ("Venus", "Saturn", "trine", 2.9, 3.6),
            ("Jupiter", "Saturn", "opposition", 0.9, -3.4),
            ("Mercury", "Venus", "trine", 1.4, 3.1),
            ("Venus", "Pluto", "opposition", 1.5, -3.),
            ("Mercury", "Moon", "square", 0.3, -2.8),
            ("Jupiter", "Pluto", "trine", 2.3, 2.5),
            ("Moon", "Neptune", "sextile", 1.9, 1.9),
            ("Uranus", "Sun", "conjunction", 2.7, 1.8),
            ("Pluto", "Saturn", "sextile", 0.4, 1.8),
            ("Moon", "Moon", "conjunction", 5.2, 1.8),
        ],
        &["Saturn", "Mars", "Venus", "Sun"],
    ),
    (
        26,
        "Complementary",
        &[
            ("Saturn", "Moon", "square", 0.4, -7.5),
            ("Venus", "Venus", "sextile", 0., 5.),
            ("Moon", "Sun", "trine", 3.8, 3.7),
            ("Mars", "Venus", "conjunction", 4.2, 3.6),
            ("Mars", "Saturn", "sextile", 2.1, 3.5),
            ("Venus", "Jupiter", "trine", 3.1, 2.9),
            ("Jupiter", "Sun", "trine", 3.5, 2.5),
            ("Uranus", "Jupiter", "square", 2.9, -2.1),
            ("Mercury", "Mercury", "sextile", 2.5, 2.),
            ("Moon", "Venus", "square", 1.1, 1.7),
            ("Neptune", "Moon", "square", 3.3, -1.4),
            ("Sun", "Uranus", "conjunction", 3.7, 1.4),
            ("Jupiter", "Jupiter", "square", 1.7, 1.3),
            ("Saturn", "Neptune", "conjunction", 0.7, -1.1),
        ],
        &["Saturn", "Venus", "Sun"],
    ),
    (
        41,
        "Complementary",
        &[
            ("Moon", "Moon", "conjunction", 0., 7.),
            ("Sun", "Sun", "conjunction", 0., 6.),
            ("Jupiter", "Jupiter", "conjunction", 0., 6.),
            ("Venus", "Venus", "conjunction", 0., 5.),
            ("Mercury", "Mercury", "conjunction", 0., 4.),
            ("Saturn", "Moon", "trine", 3., 4.),
            ("Moon", "Saturn", "trine", 3., 4.),
            ("Mars", "Mars", "conjunction", 0., -3.6),
            ("Moon", "Uranus", "square", 0.8, -2.6),
            ("Uranus", "Moon", "square", 0.8, -2.6),
            ("Neptune", "Moon", "square", 1.1, -2.5),
            ("Moon", "Neptune", "square", 1.1, -2.5),
            ("Jupiter", "Venus", "sextile", 3.1, 2.3),
            ("Venus", "Jupiter", "sextile", 3.1, 2.3),
        ],
        &["Jupiter", "Saturn", "Venus", "Sun"],
    ),
];

fn places(chart: [f64; 10]) -> Places {
    chart.map(Some)
}

#[test]
fn friends_and_a_link_come_to_the_same_contacts_and_score() {
    for ((mine, theirs), shown) in [(A, B), (B, C), (C, A), (A, A)].into_iter().zip(SHOWN) {
        let (mine, theirs) = (places(mine), places(theirs));
        let (found, score) = contacts(&mine, &theirs);
        assert_eq!((score, label(score)), (shown.0, shown.1));
        let row = |c: &Contact| {
            let (a, b) = (eph::PLANETS[c.a], eph::PLANETS[c.b]);
            format!("{a} {} {b} {} {}", ASPECTS[c.aspect].0, c.orb, c.score)
        };
        let expected: BTreeSet<String> = shown
            .2
            .iter()
            .map(|(a, b, aspect, orb, score)| format!("{a} {aspect} {b} {orb} {score}"))
            .collect();
        let all: BTreeSet<String> = found.iter().map(row).collect();
        assert_eq!(
            expected.difference(&all).collect::<Vec<_>>(),
            Vec::<&String>::new()
        );
        // The ones that count most come first, and the list ends where theirs does.
        assert!(
            found
                .windows(2)
                .all(|w| w[0].score.abs() >= w[1].score.abs())
        );
        let least = shown.2.last().map_or(0., |row| row.4.abs());
        assert_eq!(
            found.get(shown.2.len() - 1).map(|c| c.score.abs()),
            Some(least)
        );
        // The same planets of the sky stand over both charts.
        let read = together(&mine, &theirs, &SKY);
        let over: Vec<&str> = read
            .iter()
            .filter_map(|text| MOVERS.into_iter().find(|mover| text.contains(mover)))
            .collect();
        assert_eq!(over, shown.3);
    }
}

#[test]
fn which_of_the_two_is_first_changes_the_words_and_not_the_score() {
    let there = read(&places(A), &places(B), &SKY, true);
    let back = read(&places(B), &places(A), &SKY, true);
    assert_eq!((there.score, there.label), (back.score, back.label));
    assert_eq!(there.parts, back.parts);
    assert_eq!(there.together, back.together);
    let first = &there.contacts[0];
    assert!(
        back.contacts
            .iter()
            .any(|c| { (c.mine, c.theirs, c.aspect) == (first.theirs, first.mine, first.aspect) })
    );
    assert!(
        there.summary.starts_with("The strongest contact: your "),
        "{}",
        there.summary
    );
}

#[test]
fn six_parts_are_read_each_in_its_own_words() {
    let seen: BTreeSet<&str> = PARTS
        .iter()
        .flat_map(|part| [part.flows, part.tests, part.mixed, part.quiet])
        .collect();
    assert_eq!(seen.len(), 24);
    for reading in [
        read(&places(A), &places(B), &SKY, true),
        read(&places(B), &places(C), &SKY, true),
    ] {
        assert_eq!(
            reading.parts.iter().map(|p| p.name).collect::<Vec<_>>(),
            [
                "Attraction",
                "Feelings",
                "Talk",
                "Staying power",
                "Growth",
                "Fire"
            ]
        );
        // Not every pair is everything: parts differ from one another.
        let tones: BTreeSet<String> = reading
            .parts
            .iter()
            .map(|p| format!("{:?}", p.tone))
            .collect();
        assert!(tones.len() > 1, "{tones:?}");
    }
    // Nothing known of one chart: nothing is claimed about the two.
    let nothing = read(&[None; 10], &places(B), &SKY, true);
    assert!(nothing.contacts.is_empty() && nothing.together.is_empty());
    assert_eq!((nothing.score, nothing.label), (0, "Mixed, workable"));
    assert!(nothing.parts.iter().all(|part| part.tone == Tone::Quiet));
    assert!(nothing.summary.starts_with("There are few close contacts"));
}

#[test]
fn every_text_is_in_the_house_style() {
    let mut texts: Vec<String> = PAIRS
        .iter()
        .flat_map(|p| [p.core, p.easy, p.hard])
        .chain(
            PARTS
                .iter()
                .flat_map(|p| [p.flows, p.tests, p.mixed, p.quiet]),
        )
        .map(str::to_owned)
        .collect();
    texts.extend(
        eph::PLANETS
            .iter()
            .filter_map(|p| note(p))
            .map(str::to_owned),
    );
    for (mine, theirs) in [(A, B), (B, C), (C, A)] {
        let reading = read(&places(mine), &places(theirs), &SKY, true);
        texts.push(reading.summary);
        texts.extend(reading.contacts.into_iter().map(|c| c.meaning));
        texts.extend(reading.together);
    }
    for text in texts {
        assert!(text.ends_with('.'), "{text}");
        assert!(!text.contains(['!', ';', '—', '–', '\'', '"']), "{text}");
        assert!(!text.contains("  "), "{text}");
    }
    // Every pair of the table is written in the planets' own order, once.
    let order = |p: &str| eph::PLANETS.iter().position(|planet| *planet == p);
    let pairs: BTreeSet<_> = PAIRS.iter().map(|p| p.of).collect();
    assert_eq!(pairs.len(), PAIRS.len());
    for (a, b) in PAIRS
        .iter()
        .map(|p| p.of)
        .chain(PARTS.iter().flat_map(|p| p.pairs.iter().copied()))
    {
        assert!(order(a).is_some() && order(a) <= order(b), "{a} {b}");
    }
}

#[test]
fn without_the_hour_the_moon_is_left_out_and_behind_a_link_the_degrees_are() {
    let mut mine = places(A);
    mine[dayline::MOON] = None;
    let reading = read(&mine, &places(B), &SKY, true);
    assert!(reading.contacts.iter().all(|c| c.mine != "Moon"));
    assert!(reading.contacts.iter().all(|c| c.orb.is_some()));
    let hidden = serde_json::to_string(&read(&mine, &places(B), &SKY, false)).unwrap();
    assert!(!hidden.contains("orb"), "{hidden}");
}

#[test]
fn a_birth_carries_only_what_is_read() {
    let birth = json!({"birthDate":"1992-10-24T07:30:00Z","latitude":52.2,"longitude":21.0});
    let read: Birth = serde_json::from_value(birth.clone()).unwrap();
    assert!(read.hour_known && read.checked().is_ok());
    for (field, value) in [
        ("latitude", json!(91)),
        ("longitude", json!(-181)),
        ("birthDate", json!("yesterday")),
        ("birthDate", json!("1492-10-12T12:00:00Z")),
    ] {
        let mut wrong = birth.clone();
        wrong[field] = value;
        let wrong: Birth = serde_json::from_value(wrong).unwrap();
        assert!(wrong.checked().is_err(), "{field}");
    }
    let mut named = birth;
    named["name"] = "Ana".into();
    assert!(serde_json::from_value::<Birth>(named).is_err());
}

#[test]
fn a_code_is_fifty_random_bits_nobody_misreads() {
    let codes: BTreeSet<String> = (0..500).map(|_| new_code()).collect();
    assert_eq!(codes.len(), 500);
    for code in &codes {
        assert!(is_code(code), "{code}");
        assert!(!code.contains(['i', 'l', 'o', 'u']), "{code}");
    }
    // Every letter of the alphabet is used.
    let letters: BTreeSet<char> = codes.iter().flat_map(|code| code.chars()).collect();
    assert_eq!(letters.len(), LETTERS.len());
    for no in [
        "",
        "short",
        "012345678o",
        "0123456789a",
        "0123 56789",
        "012345678é",
    ] {
        assert!(!is_code(no), "{no}");
    }
}

/// A member's link on a real database: made once, renewed, read by someone
/// with no account, ended. No step of it says when the member was born.
#[tokio::test]
async fn a_link_compares_with_its_member_until_it_is_ended() {
    let Some(db) = database().await else {
        return;
    };
    db.init_audio_briefings().await.unwrap();
    sqlx::raw_sql(include_str!(
        "../../../../server-go/migrations/000006_nick.up.sql"
    ))
    .execute(&db.pool)
    .await
    .unwrap();
    for (id, nick, birth) in [
        ("ana", Some("ana-sky"), Some("1992-10-24")),
        ("ben", None, Some("1990-06-15")),
        ("cleo", Some("cleo"), None),
    ] {
        sqlx::query("INSERT INTO users(id,email,nick,birth_date,birth_time,birth_latitude,birth_longitude,birth_timezone_offset) VALUES($1,$1||'@example.test',$2,$3,'08:30',52.2297,21.0122,1)")
            .bind(id)
            .bind(nick)
            .bind(birth)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    let (s, _) = platform_on(db.clone());
    let auth = s.core.auth.clone();
    let app = crate::platform::router(s);
    let path = "/api/compare/link";
    let mine = |method: &'static str, id: &'static str, body: serde_json::Value| {
        let bearer = format!(
            "Bearer {}",
            auth.issue_session(id, "m@example.test").unwrap()
        );
        let app = app.clone();
        async move { call(&app, method, path, ("authorization", &bearer), body).await }
    };
    const NOBODY: (&str, &str) = ("x-none", "x");

    // Without an account there is no link to make or to read.
    let (status, _) = call(&app, "POST", path, NOBODY, json!({})).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // A link needs a chart to compare with and a name to show.
    for (id, code) in [("cleo", "BIRTH_NEEDED"), ("ben", "NICK_NEEDED")] {
        let (status, body) = mine("POST", id, json!({})).await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::CONFLICT, Some(code))
        );
        let (_, body) = mine("GET", id, json!(null)).await;
        assert!(body["code"].is_null());
    }
    let (status, made) = mine("POST", "ana", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let code = made["code"].as_str().unwrap().to_owned();
    assert!(is_code(&code));
    // Asking again answers the same one.
    assert_eq!(
        mine("POST", "ana", json!({})).await.1["code"],
        code.as_str()
    );
    assert_eq!(
        mine("GET", "ana", json!(null)).await.1["code"],
        code.as_str()
    );
    // A field nobody knows is refused, as everywhere.
    let (status, _) = mine("POST", "ana", json!({"code":"mine"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Anyone with the link learns the nick, and nothing else.
    let (status, body) = call(
        &app,
        "GET",
        &format!("/api/compare/with/{code}"),
        NOBODY,
        json!(null),
    )
    .await;
    assert_eq!(
        (status, body),
        (StatusCode::OK, json!({"success":true,"nick":"ana-sky"}))
    );
    let (status, _) = call(
        &app,
        "GET",
        "/api/compare/with/0000000000",
        NOBODY,
        json!(null),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The reading itself needs the astronomy service.
    if std::env::var("EPHEMERIS_SERVICE_URL").is_ok() {
        let visitor =
            json!({"birthDate":"1990-06-15T10:30:00Z","latitude":52.2297,"longitude":21.0122});
        let reading = format!("/api/compare/with/{code}/reading");
        let (status, body) = call(&app, "POST", &reading, NOBODY, visitor.clone()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["nick"], "ana-sky");
        assert_eq!(body["parts"].as_array().unwrap().len(), 6);
        let text = body.to_string();
        for private in [
            "orb",
            "1992",
            "52.2",
            "21.0",
            "birth",
            "user_id",
            "example.test",
            "\"ana\"",
        ] {
            assert!(!text.contains(private), "{private}: {text}");
        }
        assert_eq!(mine("GET", "ana", json!(null)).await.1["read"], 1);
        // Two births brought by hand come to the same score, with the degrees.
        let two = json!({"mine": visitor, "theirs": {"birthDate":"1992-10-24T07:30:00Z","latitude":52.2297,"longitude":21.0122}});
        let (status, both) = call(&app, "POST", "/api/compare", NOBODY, two).await;
        assert_eq!(status, StatusCode::OK, "{both}");
        assert_eq!(
            (&both["score"], &both["label"]),
            (&body["score"], &body["label"])
        );
        assert!(both["contacts"][0]["orb"].is_number());
    }

    // A new link ends the old one.
    let (_, renewed) = mine("POST", "ana", json!({"renew":true})).await;
    let new = renewed["code"].as_str().unwrap().to_owned();
    assert!(new != code && renewed["read"] == 0);
    for (code, status) in [(&code, StatusCode::NOT_FOUND), (&new, StatusCode::OK)] {
        let found = call(
            &app,
            "GET",
            &format!("/api/compare/with/{code}"),
            NOBODY,
            json!(null),
        )
        .await;
        assert_eq!(found.0, status);
    }
    // Deleting the account takes the link with it.
    sqlx::query("DELETE FROM users WHERE id='ana'")
        .execute(&db.pool)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM compare_links")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
    drop_database(db).await;
}

/// The readings in depth on a real database: for members with Pro, and with a
/// friend only once both have said yes.
#[tokio::test]
async fn depth_is_for_members_and_with_a_friend_for_two_who_agreed() {
    let Some(db) = database().await else {
        return;
    };
    db.init_audio_briefings().await.unwrap();
    for migration in [
        include_str!("../../../../server-go/migrations/000002_social.up.sql"),
        include_str!("../../../../server-go/migrations/000003_synastry_status.up.sql"),
    ] {
        sqlx::raw_sql(migration).execute(&db.pool).await.unwrap();
    }
    for (id, status, markets, birth) in [
        ("ana", "active", Some("epoch"), Some("1992-10-24")),
        ("ben", "none", None, Some("1990-06-15")),
        ("cleo", "active", None, None),
        ("dan", "active", None, Some("1988-03-03")),
    ] {
        sqlx::query("INSERT INTO users(id,email,subscription_status,subscription_expires_at,markets_until,birth_date,birth_time,birth_latitude,birth_longitude,birth_timezone_offset) VALUES($1,$1||'@example.test',$2,now()+interval '9 days',$3::timestamp,$4,'08:30',52.2297,21.0122,1)")
            .bind(id)
            .bind(status)
            .bind(markets)
            .bind(birth)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    let (s, _) = platform_on(db.clone());
    let auth = s.core.auth.clone();
    let app = crate::platform::router(s);
    let post = |path: &'static str, id: &'static str, body: serde_json::Value| {
        let bearer = format!(
            "Bearer {}",
            auth.issue_session(id, "m@example.test").unwrap()
        );
        let app = app.clone();
        async move { call(&app, "POST", path, ("authorization", &bearer), body).await }
    };
    const NOBODY: (&str, &str) = ("x-none", "x");
    let two = json!({
        "mine":{"birthDate":"1992-10-24T07:30:00Z","latitude":52.2297,"longitude":21.0122},
        "theirs":{"birthDate":"1990-06-15T10:30:00Z","latitude":52.2297,"longitude":21.0122},
        "offset":60});
    let path = "/api/compare/depth";
    let with_ben = "/api/compare/friends/ben/depth";

    // Not without an account, and not without a plan.
    let (status, _) = call(&app, "POST", path, NOBODY, two.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    for path in [path, "/api/compare/friends/ana/depth"] {
        let (status, body) = post(path, "ben", two.clone()).await;
        assert_eq!(
            (status, body["plan"].as_str()),
            (StatusCode::PAYMENT_REQUIRED, Some("pro")),
            "{path}"
        );
    }
    // A field nobody knows, and a clock there is nowhere.
    let mut extra = two.clone();
    extra["name"] = "Ben".into();
    let mut clock = two.clone();
    clock["offset"] = 900.into();
    for body in [extra, clock, json!({"mine":two["mine"]})] {
        let (status, _) = post(path, "ana", body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    let (status, _) = post(with_ben, "dan", json!({"friend":"ana"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Two who are not friends, friends who have not said yes to each other,
    // and friends of whom one has not: each is refused the same.
    let friends = |id: &'static str, status: &'static str| {
        let pool = db.pool.clone();
        async move {
            sqlx::query("INSERT INTO friendships(id,requester_id,addressee_id,status) VALUES('f-'||$1,'ana',$1,$2)")
                .bind(id)
                .bind(status)
                .execute(&pool)
                .await
                .unwrap();
        }
    };
    let consent = |id: &'static str, status: &'static str| {
        let pool = db.pool.clone();
        async move {
            sqlx::query("INSERT INTO synastry_consents(id,user_lo,user_hi,requested_by,status) VALUES('c-'||$1,LEAST('ana',$1::varchar),GREATEST('ana',$1::varchar),'ana',$2) ON CONFLICT (user_lo,user_hi) DO UPDATE SET status=EXCLUDED.status")
                .bind(id)
                .bind(status)
                .execute(&pool)
                .await
                .unwrap();
        }
    };
    let refused_to = |id: &'static str| {
        let asked = post(with_ben, id, json!({}));
        async move {
            let (status, body) = asked.await;
            assert_eq!(
                (status, body["code"].as_str()),
                (StatusCode::FORBIDDEN, Some("SYNASTRY_NOT_GRANTED")),
                "{id}: {body}"
            );
        }
    };
    refused_to("ana").await;
    // A yes without the friendship opens nothing, and the other way round.
    consent("ben", "accepted").await;
    refused_to("ana").await;
    friends("ben", "pending").await;
    refused_to("ana").await;
    sqlx::query("UPDATE friendships SET status='accepted'")
        .execute(&db.pool)
        .await
        .unwrap();
    for status in ["pending", "declined"] {
        consent("ben", status).await;
        refused_to("ana").await;
    }
    consent("ben", "accepted").await;
    // It is between those two, and nobody else's.
    refused_to("dan").await;

    if std::env::var("EPHEMERIS_SERVICE_URL").is_ok() {
        let (status, body) = post(path, "ana", two.clone()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["parts"].as_array().unwrap().len(), 6);
        assert_eq!(body["houses"].as_array().unwrap().len(), 2);
        assert!(body["ahead"].as_array().unwrap().len() >= 5, "{body}");
        // The short reading of the same two births comes to the same score.
        let mut short = two.clone();
        short.as_object_mut().unwrap().remove("offset");
        let (_, brief) = call(&app, "POST", "/api/compare", NOBODY, short).await;
        assert_eq!(body["score"], brief["score"]);
        // A friend's is read from the births both have saved, and answers
        // neither of them.
        let (status, with_friend) = post(with_ben, "ana", json!({"offset":60})).await;
        assert_eq!(status, StatusCode::OK, "{with_friend}");
        assert_eq!(with_friend["parts"].as_array().unwrap().len(), 6);
        // The reader's birth is theirs, and the friend's the friend's: the
        // same as if the reader had brought both.
        let mut brought = two.clone();
        brought["theirs"]["birthDate"] = "1990-06-15T07:30:00Z".into();
        let (_, brought) = post(path, "ana", brought).await;
        assert_eq!(with_friend, brought);
        let text = with_friend.to_string();
        for private in ["1992", "1990", "52.2", "21.0", "birthDate", "latitude"] {
            assert!(!text.contains(private), "{private}");
        }
    }
    // Someone without a birth saved cannot be read with.
    friends("cleo", "accepted").await;
    consent("cleo", "accepted").await;
    let (status, body) = post("/api/compare/friends/cleo/depth", "ana", json!({})).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("NO_BIRTH_DATA"))
    );
    // A member may ask only so often.
    let mut last = StatusCode::OK;
    for _ in 0..=DEPTHS_PER_MINUTE {
        last = post(with_ben, "dan", json!({})).await.0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    drop_database(db).await;
}
