use super::*;
use chrono::{Datelike, Days, NaiveDate};
use totems::{all, from_birth, period};

const PERIODS: [(u32, u32, &str); 12] = [
    (1, 20, "Otter"),
    (2, 19, "Cougar"),
    (3, 21, "Red Hawk"),
    (4, 20, "Beaver"),
    (5, 21, "Deer"),
    (6, 21, "Flicker"),
    (7, 23, "Sturgeon"),
    (8, 23, "Brown Bear"),
    (9, 23, "Raven"),
    (10, 24, "Snake"),
    (11, 22, "Elk"),
    (12, 22, "Snow Goose"),
];

#[test]
fn every_civil_day_belongs_to_its_published_period() {
    for year in [1991, 1992] {
        let mut day = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
        let mut expected = "Snow Goose";
        while day.year() == year {
            if let Some((_, _, animal)) = PERIODS
                .iter()
                .find(|(m, d, _)| (*m, *d) == (day.month(), day.day()))
            {
                expected = animal;
            }
            assert_eq!(all()[period(day)].animal, expected, "{day}");
            day = day.checked_add_days(Days::new(1)).unwrap();
        }
    }
}

#[test]
fn preserves_the_date_at_the_birthplace() {
    for value in ["1992-10-24", "1992-10-24T00:15:00+14:00"] {
        assert_eq!(all()[from_birth(value).unwrap().unwrap()].animal, "Snake");
    }
    assert_eq!(
        all()[from_birth("1992-10-23T23:30:00-11:00").unwrap().unwrap()].animal,
        "Raven"
    );
    assert_eq!(from_birth("1992-10-23T23:00:00Z").unwrap(), None);
    assert_eq!(
        all()[from_birth("1992-10-27T23:00:00Z").unwrap().unwrap()].animal,
        "Snake"
    );
    for invalid in ["1992-02-30", "not a date", "1799-01-01"] {
        assert!(from_birth(invalid).is_err());
    }
}

async fn response(input: Value) -> Value {
    let b = serde_json::from_value(input).unwrap();
    medicine_wheel(strict::Json(b)).await.unwrap().0
}

#[tokio::test]
async fn the_birth_card_and_full_reading_agree_on_the_published_snake_account() {
    let r = response(json!({"birthDate": "1992-10-24"})).await;
    let card = totems::card(from_birth("1992-10-24").unwrap().unwrap());
    assert_eq!(r["animal"]["name"], card["animal"]);
    assert_eq!(r["animal"]["name"], "Snake");
    assert_eq!(card["stone"], "copper and malachite");
    assert_eq!(r["animal"]["clan"], "Frog");
    assert_eq!(r["relations"]["rows"][0]["title"], "Beaver");
    assert_eq!(
        r["relations"]["rows"][1]["title"],
        "Snow Goose, Cougar, Flicker and Brown Bear"
    );
    assert_eq!(r["source"], card["source"]);
    for key in [
        "planets",
        "animals",
        "clans",
        "directions",
        "today",
        "birthMoon",
    ] {
        assert!(r.get(key).is_none());
    }
    let old =
        response(json!({"birthDate":"1992-10-27T09:30:00Z","latitude":51.15,"longitude":15.008}))
            .await;
    assert_eq!(old["animal"], r["animal"]);
    assert_eq!(old["clans"]["parts"], json!([]));
    assert_eq!(old["planets"]["rows"], json!([]));
}

#[test]
fn the_workbook_wheel_has_its_published_layout() {
    for i in 0..12 {
        let r = reading(i);
        let stones = &r.wheel.stones;
        assert_eq!(stones.len(), 36);
        let center: Vec<_> = stones.iter().filter(|s| s.kind == "centre").collect();
        assert_eq!(
            center.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            [
                "Earth Mother",
                "Father Sun",
                "Grandmother Moon",
                "Turtle",
                "Frog",
                "Thunderbird",
                "Butterfly"
            ]
        );
        assert!(center[0].x > 0.5 && center[0].y > 0.5);
        assert!(
            stones
                .iter()
                .all(|s| s.planets.is_empty() && !s.detail.sections.is_empty())
        );
        assert_eq!(stones.iter().filter(|s| s.mark == Some("path")).count(), 3);
        assert_eq!(
            stones
                .iter()
                .find(|s| s.mark == Some("birth"))
                .unwrap()
                .name,
            r.animal.moon
        );
        assert!(r.animal.figure.is_empty() || r.figures.contains_key(&r.animal.figure));
    }
}

#[tokio::test]
async fn date_only_card_and_wheel_routes_do_not_need_an_ephemeris() {
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let app = router()
        .merge(totems::router())
        .with_state(crate::platform::tests::platform());
    for (route, key) in [("birth-totem", "totem"), ("medicine-wheel", "animal")] {
        let response = app
            .clone()
            .oneshot(
                Request::post(format!("/api/astrology/{route}"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"birthDate":"1992-10-24"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap())
                .unwrap();
        assert_eq!(body[key]["clan"], "Frog");
        assert_eq!(body[key]["moon"], "Freeze Up Moon");
    }
}
