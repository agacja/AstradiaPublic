//! Read Your Chart. A v1 date fixes the sky, wording, natal target and choices
//! for everyone. Only the natal longitude and the answer depend on the reader.
use super::{Error, Platform, Result, charts};
use crate::{ephemeris as eph, security::strict};
use axum::{Json, Router, extract::State, routing::post};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub fn router() -> Router<Platform> {
    Router::new().route("/api/astrology/chart-challenge", post(chart_challenge))
}

/// Shared links remain readable across days and time zones. Both the public
/// page and the API accept the same civil dates supported by the natal charts.
pub(super) fn challenge_date(raw: &str) -> Option<NaiveDate> {
    if raw.len() != 10 {
        return None;
    }
    let day = NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()?;
    ((1800..=2100).contains(&day.year()) && day.to_string() == raw).then_some(day)
}

pub(super) fn shared_question(day: NaiveDate) -> String {
    Question::for_day(day).text
}

const fn v1() -> u8 {
    1
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    #[serde(default = "v1")]
    version: u8,
    date: String,
    birth_date: String,
    latitude: f64,
    longitude: f64,
}

struct Question {
    natal: &'static str,
    candidates: [&'static str; 3],
    angle: u16,
    angle_name: &'static str,
    text: String,
}

impl Question {
    fn for_day(day: NaiveDate) -> Self {
        // Keep this schedule fixed for v1 links. 3 December 2026 is day zero.
        let edition = day.num_days_from_ce() - 739_953;
        const TARGETS: [&str; 5] = ["Sun", "Venus", "Mars", "Mercury", "Jupiter"];
        const GROUPS: [[&str; 3]; 4] = [
            ["Mercury", "Moon", "Venus"],
            ["Mars", "Venus", "Jupiter"],
            ["Moon", "Saturn", "Mercury"],
            ["Jupiter", "Mars", "Moon"],
        ];
        let natal = TARGETS[edition.rem_euclid(TARGETS.len() as i32) as usize];
        let group = edition.div_euclid(3).rem_euclid(GROUPS.len() as i32) as usize;
        let (angle, angle_name, text) = match edition.rem_euclid(3) {
            0 => (
                0,
                "a conjunction",
                format!("Which of these is closest to your natal {natal} on the zodiac wheel?"),
            ),
            1 => (
                120,
                "a trine",
                format!("Which of these is closest to a trine (120°) with your natal {natal}?"),
            ),
            _ => (
                180,
                "an opposition",
                format!("Which of these is closest to an opposition (180°) to your natal {natal}?"),
            ),
        };
        Self {
            natal,
            candidates: GROUPS[group],
            angle,
            angle_name,
            text,
        }
    }
}

#[derive(Serialize)]
struct Choice {
    id: String,
    label: &'static str,
    longitude: f64,
    /// Shortest distance around the zodiac from the reader's natal target.
    degrees: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    version: u8,
    date: NaiveDate,
    sky_at: DateTime<Utc>,
    question: String,
    target_planet: &'static str,
    target_longitude: f64,
    target_angle: u16,
    choices: Vec<Choice>,
    answer_id: String,
    accepted_ids: Vec<String>,
    explanation: String,
}

#[derive(Serialize)]
struct Answer {
    success: bool,
    challenge: Challenge,
}

fn resolve(
    question: Question,
    sky_at: DateTime<Utc>,
    natal: f64,
    sky: &BTreeMap<String, f64>,
) -> Result<Challenge> {
    let choices = question
        .candidates
        .into_iter()
        .map(|label| {
            let longitude = *sky.get(label).ok_or(Error::Unavailable)?;
            Ok(Choice {
                id: label.to_ascii_lowercase(),
                label,
                longitude,
                degrees: eph::wrap(longitude - natal).abs(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let angle = f64::from(question.angle);
    let error = |choice: &Choice| (choice.degrees - angle).abs();
    let best = choices
        .iter()
        .min_by(|a, b| error(a).total_cmp(&error(b)))
        .ok_or(Error::Unavailable)?;
    // Grade with the precision shown by both clients. In a near tie two
    // displayed separations may be equally close even though their raw
    // longitudes distinguish them. Keep the true winner for the illustration.
    let displayed_error =
        |choice: &Choice| ((choice.degrees * 10.).round() - angle * 10.).abs() as u16;
    let accepted_ids: Vec<_> = choices
        .iter()
        .filter(|choice| displayed_error(choice) == displayed_error(best))
        .map(|choice| choice.id.clone())
        .collect();
    let mut explanation = format!(
        "{} is {:.1}° from your natal {}. Of these three separations, this is closest to {}°, the angle of {}.",
        best.label, best.degrees, question.natal, question.angle, question.angle_name,
    );
    if accepted_ids.len() > 1 {
        explanation
            .push_str(" All choices tied at the displayed precision of 0.1° count as correct.");
    }
    Ok(Challenge {
        version: v1(),
        date: sky_at.date_naive(),
        sky_at,
        question: question.text,
        target_planet: question.natal,
        target_longitude: natal,
        target_angle: question.angle,
        answer_id: best.id.clone(),
        accepted_ids,
        choices,
        explanation,
    })
}

async fn chart_challenge(
    State(s): State<Platform>,
    strict::Json(asked): strict::Json<Asked>,
) -> Result<Json<Answer>> {
    if asked.version != v1() {
        return Err(Error::Invalid);
    }
    let day = challenge_date(&asked.date).ok_or(Error::Invalid)?;
    let sky_at = day.and_hms_opt(12, 0, 0).ok_or(Error::Invalid)?.and_utc();
    let birth = charts::date(&asked.birth_date)?;
    charts::coordinates(asked.latitude, asked.longitude)?;
    // All v1 questions use geocentric tropical planetary longitudes. They
    // require neither a house system nor a topocentric observer.
    let permit = s.core.cpu_permit().await.ok_or(Error::RateLimited)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let question = Question::for_day(day);
        let (birth_sky, sky) =
            eph::charting(|| -> anyhow::Result<_> { Ok((eph::sky(birth)?, eph::sky(sky_at)?)) })
                .map_err(|_| Error::Unavailable)?;
        let natal = *birth_sky.get(question.natal).ok_or(Error::Unavailable)?;
        let challenge = resolve(question, sky_at, natal, &sky)?;
        Ok(Json(Answer {
            success: true,
            challenge,
        }))
    })
    .await
    .map_err(|_| Error::Unavailable)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tests::{call, platform};
    use axum::http::StatusCode;
    use serde_json::{Value, json};

    #[test]
    fn canonical_dates_include_old_shared_links_and_real_leap_days() {
        for date in ["1800-01-01", "2000-02-29", "2026-12-03", "2100-12-31"] {
            assert_eq!(challenge_date(date).unwrap().to_string(), date);
        }
        for invalid in [
            "",
            "1799-12-31",
            "2101-01-01",
            "2026-2-03",
            "2100-02-29",
            "2026-12-03Z",
        ] {
            assert!(challenge_date(invalid).is_none());
        }
    }

    fn measure(date: &str, natal: f64, longitudes: [f64; 3]) -> Challenge {
        let day = challenge_date(date).unwrap();
        let q = Question::for_day(day);
        let sky = q
            .candidates
            .into_iter()
            .map(str::to_owned)
            .zip(longitudes)
            .collect();
        resolve(q, day.and_hms_opt(12, 0, 0).unwrap().and_utc(), natal, &sky).unwrap()
    }

    #[test]
    fn angular_distance_wraps_and_all_three_lessons_grade_against_their_angle() {
        let close = measure("2026-12-03", 359., [1., 16., 241.]);
        assert_eq!((close.target_angle, close.choices[0].degrees), (0, 2.));
        assert_eq!(close.answer_id, close.choices[0].id);
        let trine = measure("2026-12-04", 359., [1., 239., 181.]);
        assert_eq!((trine.target_angle, trine.choices[1].degrees), (120, 120.));
        assert_eq!(trine.answer_id, trine.choices[1].id);
        let opposite = measure("2026-12-05", 359., [1., 239., 179.1]);
        assert_eq!(opposite.target_angle, 180);
        assert_eq!(opposite.answer_id, opposite.choices[2].id);
    }

    #[test]
    fn choices_tied_at_the_displayed_precision_are_both_accepted() {
        let c = measure("2026-12-04", 0., [120.049, 119.99, 120.2]);
        assert_eq!(c.answer_id, c.choices[1].id);
        assert_eq!(
            c.accepted_ids,
            [c.choices[0].id.clone(), c.choices[1].id.clone()]
        );
        assert!(c.explanation.contains("0.1°"));
    }

    const ROUTE: &str = "/api/astrology/chart-challenge";
    const GUEST: (&str, &str) = ("x-no-account", "guest");

    // Fictional birth instants with city-center coordinates for Paris and Tokyo.
    const PARIS: (&str, f64, f64) = ("1994-07-14T13:45:00Z", 48.8566, 2.3522);
    const TOKYO: (&str, f64, f64) = ("1992-01-01T10:00:00Z", 35.6762, 139.6503);

    fn ask((birth, latitude, longitude): (&str, f64, f64)) -> Value {
        json!({"date":"2026-12-03", "birthDate":birth, "latitude":latitude, "longitude":longitude, "version":1})
    }

    #[tokio::test]
    async fn malformed_questions_fail_before_calling_the_ephemeris() {
        let app = router().with_state(platform());
        for (field, invalid) in [
            ("date", json!("2026-02-31")),
            ("version", json!(2)),
            ("latitude", json!(91)),
            ("longitude", json!(-181)),
            ("birthDate", json!("yesterday")),
            ("answerId", json!("moon")),
        ] {
            let mut body = ask(PARIS);
            body[field] = invalid;
            assert_eq!(
                call(&app, "POST", ROUTE, GUEST, body).await.0,
                StatusCode::BAD_REQUEST
            );
        }
    }

    #[tokio::test]
    async fn sharing_a_v1_question_uses_the_recipients_own_swiss_chart() {
        let app = crate::platform::router(platform());
        let mut results = Vec::new();
        for (profile, expected) in [(PARIS, "moon"), (TOKYO, "mercury")] {
            let (status, reply) = call(&app, "POST", ROUTE, GUEST, ask(profile)).await;
            assert_eq!(status, StatusCode::OK, "{reply}");
            let challenge = &reply["challenge"];
            assert_eq!(challenge["answerId"], expected);
            assert_eq!(challenge["acceptedIds"], json!([expected]));
            assert_eq!(challenge["skyAt"], "2026-12-03T12:00:00Z");
            assert_eq!(challenge["version"], 1);
            results.push(challenge.clone());
        }
        let (first, friend) = (&results[0], &results[1]);
        for key in ["question", "date", "targetPlanet", "targetAngle"] {
            assert_eq!(first[key], friend[key], "{key}");
        }
        assert_ne!(first["targetLongitude"], friend["targetLongitude"]);
        for i in 0..3 {
            for key in ["id", "label", "longitude"] {
                assert_eq!(first["choices"][i][key], friend["choices"][i][key], "{key}");
            }
        }
        let mut legacy = ask(PARIS);
        legacy.as_object_mut().unwrap().remove("version");
        assert_eq!(
            call(&app, "POST", ROUTE, GUEST, legacy).await.1["challenge"],
            *first
        );
    }
}
