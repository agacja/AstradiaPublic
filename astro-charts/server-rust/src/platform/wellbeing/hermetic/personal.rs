//! The Hermetic day read for one member: their own law today, from the sky
//! against their birth chart; where the day's law works in their life; the
//! law of their whole chart; the planetary hours where they are; and what
//! their journal shows over time.
//!
//! The seven planets of Hermetic tradition rule the seven days and, in the
//! Chaldean order, the hours of each day from sunrise. Each planet's law is
//! the one paired with its day. The book reads no charts: this reading is
//! Astradia's own, and the page says so.
//!
//! The hours are counted as Agrippa gives the common way (Three Books of
//! Occult Philosophy, 1533, book two, chapter 34): the time from sunrise to
//! sunset in twelve equal parts and the night in twelve more, the first hour
//! of the day to the lord of that day, then each planet in order to the end of
//! the twenty-four. The Key of Solomon (book one, chapter two) has the same
//! order, begins a planet's day at the rising of the Sun, and says what the
//! hours of each planet are good for, which `GOOD` gives in plain words.
use super::super::{Platform, Result, invalid, unavailable};
use super::{LAWS, Law, day_of, law_of};
use crate::{
    ephemeris::{self as eph, Chart, PLANETS, SIGNS},
    platform::Error,
};
use axum::{
    Json,
    extract::{Path, State},
    http::HeaderMap,
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::f64::consts::PI;

/// The seven planets of tradition, as indices into `PLANETS`, with their laws.
const SEVEN: [(usize, &str); 7] = [
    (0, "vibration"),
    (1, "rhythm"),
    (2, "correspondence"),
    (3, "gender"),
    (4, "polarity"),
    (5, "mentalism"),
    (6, "cause"),
];
/// The Chaldean order the hours follow, slowest first: Saturn, Jupiter, Mars,
/// the Sun, Venus, Mercury, the Moon.
const CHALDEAN: [usize; 7] = [6, 5, 4, 0, 3, 2, 1];
/// What the hours of each planet are good for, after the Key of Solomon, in
/// `PLANETS`' order: its own list in plain words, without its conjurations.
const GOOD: [&str; 7] = [
    "Good for money and success, for winning favour and making friends.",
    "Good for journeys, messages, making peace and love.",
    "Good for speaking, writing, study and quick business.",
    "Good for friendship, kindness and love, pleasant plans and travel.",
    "Good for courage and for anything you have to fight for.",
    "Good for honours, money, friendships and health.",
    "Good for buildings and property, and for study.",
];
/// What the hours are, said once over them.
const HOURS_ABOUT: &str = "An old way to choose the time for something. The day from sunrise to sunset is split into twelve hours and the night into twelve more, so an hour here is longer or shorter than sixty minutes. Each hour belongs to one of the seven planets.";
/// How the hours are counted.
const HOURS_COUNT: &str = "The first hour after sunrise belongs to the planet of the day. The others follow in the old order: Saturn, Jupiter, Mars, the Sun, Venus, Mercury, the Moon. A planet’s day runs from sunrise to the next sunrise, so the hours before sunrise still belong to the day before.";
/// The traditional ruler of each sign, Aries first.
const RULERS: [usize; 12] = [4, 3, 2, 1, 0, 2, 3, 4, 5, 6, 6, 5];

fn law_named(id: &str) -> &'static Law {
    LAWS.iter().find(|l| l.id == id).unwrap_or(&LAWS[0])
}
fn law_of_planet(planet: usize) -> Option<&'static Law> {
    SEVEN
        .iter()
        .find(|(p, _)| *p == planet)
        .map(|(_, id)| law_named(id))
}
fn planet_index(name: &str) -> usize {
    PLANETS.iter().position(|p| *p == name).unwrap_or(0)
}
/// "The Sun", "the Moon", "Mars".
fn named(planet: usize, start: bool) -> String {
    match (planet, start) {
        (0 | 1, true) => format!("The {}", PLANETS[planet]),
        (0 | 1, false) => format!("the {}", PLANETS[planet]),
        _ => PLANETS[planet].to_string(),
    }
}
fn sign_of(lon: f64) -> usize {
    (eph::norm(lon) / 30.) as usize % 12
}
fn ordinal(house: usize) -> &'static str {
    [
        "1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th",
    ][(house + 11) % 12]
}

/// The points of a chart a planet of the day can touch: its ten planets,
/// then the Ascendant and the Midheaven.
const POINTS: [&str; 12] = [
    "Sun",
    "Moon",
    "Mercury",
    "Venus",
    "Mars",
    "Jupiter",
    "Saturn",
    "Uranus",
    "Neptune",
    "Pluto",
    "Ascendant",
    "Midheaven",
];
/// What each point is in a person, as the law of the day reads it.
const AREAS: [&str; 12] = [
    "your sense of self",
    "your mood",
    "your thinking",
    "your love life",
    "your drive",
    "your faith",
    "your work",
    "your freedom",
    "your intuition",
    "your power",
    "your first impression",
    "your career",
];
/// What each house holds, as the day's law works in it.
const HOUSES: [&str; 12] = [
    "you, your body and how you begin things",
    "your money and what you own",
    "your words, your siblings and your neighbourhood",
    "your home and family",
    "love, play and what you create",
    "your daily work and your health",
    "your partner and close relationships",
    "shared money, intimacy and deep change",
    "travel, study and what you believe",
    "your career and your name",
    "your friends and your hopes",
    "rest, solitude and what is hidden",
];
/// The aspects a planet of the day makes to a point, and how they are said.
const ASPECTS: [(f64, &str); 5] = [
    (0., "meets"),
    (60., "supports"),
    (90., "presses on"),
    (120., "supports"),
    (180., "faces"),
];
/// How close a planet must come to touch a point today.
const ORB: f64 = 3.;

fn fill(template: &str, area: &str) -> String {
    let capital = area[..1].to_uppercase() + &area[1..];
    template.replace("{Area}", &capital).replace("{area}", area)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Today {
    law: &'static str,
    name: &'static str,
    planet: &'static str,
    title: String,
    text: String,
}
/// The member's own law today: the law of the planet of the sky that comes
/// closest to a point of their chart, or the day's law when none is close.
fn today_law(natal: &[f64; 12], sky: &[f64; 10], fallback: &'static Law) -> Today {
    let mut best: Option<(f64, usize, usize, &str)> = None;
    for (planet, _) in SEVEN {
        for (point, lon) in natal.iter().enumerate() {
            let apart = eph::wrap(sky[planet] - lon).abs();
            for (angle, verb) in ASPECTS {
                let off = (apart - angle).abs();
                if off <= ORB && best.is_none_or(|b| off < b.0) {
                    best = Some((off, planet, point, verb));
                }
            }
        }
    }
    match best
        .and_then(|(_, planet, point, verb)| Some((planet, point, verb, law_of_planet(planet)?)))
    {
        Some((planet, point, verb, law)) => Today {
            law: law.id,
            name: law.name,
            planet: PLANETS[planet],
            title: format!(
                "{} {verb} your {} today.",
                named(planet, true),
                POINTS[point]
            ),
            text: fill(law.yours, AREAS[point]),
        },
        None => Today {
            law: fallback.id,
            name: fallback.name,
            planet: fallback.planet,
            title: "No planet comes close to yours today, so the day’s law is yours too.".into(),
            text: fill(fallback.yours, "your day"),
        },
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Where {
    planet: &'static str,
    house: usize,
    text: String,
}
/// Where the day's law works in the member's life: the house its planet holds.
fn where_it_works(natal: &Chart, law: &'static Law) -> Where {
    let planet = planet_index(law.planet);
    let house = eph::house(natal.longitude(PLANETS[planet]), &natal.house_cusps);
    Where {
        planet: PLANETS[planet],
        house,
        text: format!(
            "{}, the planet of the day, stands in your {} house: {}. {}",
            named(planet, true),
            ordinal(house),
            HOUSES[house - 1],
            law.there
        ),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lifelong {
    law: &'static str,
    name: &'static str,
    planet: &'static str,
    text: String,
}
/// The law of the whole chart: the law of the planet that rules the rising sign.
fn lifelong(natal: &Chart) -> Option<Lifelong> {
    let rising = sign_of(natal.ascendant);
    let ruler = RULERS[rising];
    let law = law_of_planet(ruler)?;
    Some(Lifelong {
        law: law.id,
        name: law.name,
        planet: PLANETS[ruler],
        text: format!(
            "Your rising sign is {}, ruled by {}. {}",
            SIGNS[rising],
            named(ruler, false),
            law.lifelong
        ),
    })
}

// ── The hours ───────────────────────────────────────────────────────────────

/// Sunrise and sunset on a date at a place, in UTC, by the NOAA solar
/// equations (to within a minute or two). None where the Sun does not rise or
/// does not set that day.
pub(super) fn sun_times(
    date: NaiveDate,
    lat: f64,
    lon: f64,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let year = if date.leap_year() { 366. } else { 365. };
    let g = 2. * PI / year * (f64::from(date.ordinal()) - 1.);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2. * g).cos()
            - 0.040849 * (2. * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2. * g).cos()
        + 0.000907 * (2. * g).sin()
        - 0.002697 * (3. * g).cos()
        + 0.00148 * (3. * g).sin();
    let phi = lat.to_radians();
    let cos_ha = 90.833_f64.to_radians().cos() / (phi.cos() * decl.cos()) - phi.tan() * decl.tan();
    if !(-1.0..=1.0).contains(&cos_ha) {
        return None;
    }
    let ha = cos_ha.acos().to_degrees();
    let midnight = date.and_hms_opt(0, 0, 0)?.and_utc();
    let at = |minutes: f64| midnight + Duration::seconds((minutes * 60.).round() as i64);
    Some((
        at(720. - 4. * (lon + ha) - eqtime),
        at(720. - 4. * (lon - ha) - eqtime),
    ))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hour {
    planet: &'static str,
    law: &'static str,
    /// What the planet's hours are good for.
    good: &'static str,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    night: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hours {
    /// "where you are" or "at your birthplace".
    place: &'static str,
    sunrise: DateTime<Utc>,
    sunset: DateTime<Utc>,
    /// The hours of the night before that are left after the member's
    /// midnight: until sunrise they still belong to the day before.
    before: Vec<Hour>,
    hours: Vec<Hour>,
    /// What the hours are, and how they are counted.
    about: &'static str,
    count: &'static str,
}
/// The planetary hours of a day: twelve from sunrise to sunset and twelve from
/// sunset to the next sunrise, the first ruled by the planet of the day and
/// the rest following the Chaldean order.
fn day_hours(
    date: NaiveDate,
    lat: f64,
    lon: f64,
) -> Option<(DateTime<Utc>, DateTime<Utc>, Vec<Hour>)> {
    let (sunrise, sunset) = sun_times(date, lat, lon)?;
    let (next, _) = sun_times(date.succ_opt()?, lat, lon)?;
    let ruler = planet_index(law_of(date).planet);
    let first = CHALDEAN.iter().position(|p| *p == ruler)?;
    let day = (sunset - sunrise) / 12;
    let night = (next - sunset) / 12;
    let hours = (0..24)
        .map(|k| {
            let planet = CHALDEAN[(first + k) % 7];
            let (from, length, i) = if k < 12 {
                (sunrise, day, k)
            } else {
                (sunset, night, k - 12)
            };
            let start = from + length * i as i32;
            Hour {
                planet: PLANETS[planet],
                law: law_of_planet(planet).map_or("", |l| l.id),
                good: GOOD[planet],
                start,
                end: start + length,
                night: k >= 12,
            }
        })
        .collect();
    Some((sunrise, sunset, hours))
}
/// A planetary hour: its planet, and when it starts and ends.
pub(in crate::platform) type PlanetHour = (&'static str, DateTime<Utc>, DateTime<Utc>);
/// The hours of the planetary day that begins at sunrise on `date`.
pub(in crate::platform) fn planet_hours(
    date: NaiveDate,
    lat: f64,
    lon: f64,
) -> Option<Vec<PlanetHour>> {
    let (_, _, hours) = day_hours(date, lat, lon)?;
    Some(
        hours
            .into_iter()
            .map(|hour| (hour.planet, hour.start, hour.end))
            .collect(),
    )
}
/// The hours of the planetary day that begins at sunrise on `date`, with what
/// is left of the night before after `midnight`, the start of the member's
/// own day.
fn hours_of(
    date: NaiveDate,
    lat: f64,
    lon: f64,
    place: &'static str,
    midnight: DateTime<Utc>,
) -> Option<Hours> {
    let (sunrise, sunset, hours) = day_hours(date, lat, lon)?;
    let before = date
        .pred_opt()
        .and_then(|yesterday| day_hours(yesterday, lat, lon))
        .map(|(_, _, hours)| {
            hours
                .into_iter()
                .filter(|h| h.night && h.end > midnight)
                .collect()
        })
        .unwrap_or_default();
    Some(Hours {
        place,
        sunrise,
        sunset,
        before,
        hours,
        about: HOURS_ABOUT,
        count: HOURS_COUNT,
    })
}

// ── The requests ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Asked {
    /// The member's offset from UTC that day, for their noon.
    offset_minutes: i32,
    /// Where they are, if they share it, rounded by the app. Never stored.
    latitude: Option<f64>,
    longitude: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Personal {
    today: Today,
    #[serde(rename = "where")]
    works: Where,
    lifelong: Option<Lifelong>,
}

/// A day of the Hermetic journal read for the member: the day itself, their
/// own law and where it works, the law of their chart and the hours of the
/// day where they are (or where they were born).
pub(super) async fn day(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(date): Path<String>,
    Json(asked): Json<Asked>,
) -> Result<Json<Value>> {
    s.require_subscription(&h).await?;
    let owner = s.user_id(&h)?;
    let date = super::super::day(&date)?;
    let here = match (asked.latitude, asked.longitude) {
        (Some(lat), Some(lon))
            if (-90.0..=90.).contains(&lat) && (-180.0..=180.).contains(&lon) =>
        {
            Some((lat, lon))
        }
        (None, None) => None,
        _ => return Err(invalid()),
    };
    if !(-960..=960).contains(&asked.offset_minutes) {
        return Err(invalid());
    }
    let account = s.db.user(&owner).await?.ok_or(Error::Unauthorized)?;
    let birth = crate::platform::signals::parse_birth(&account);
    let noon = date.and_hms_opt(12, 0, 0).ok_or_else(invalid)?.and_utc()
        - Duration::minutes(i64::from(asked.offset_minutes));
    let midnight = noon - Duration::hours(12);
    let hours = match (here, birth) {
        (Some((lat, lon)), _) => hours_of(date, lat, lon, "where you are", midnight),
        (None, Some((_, lat, lon))) => hours_of(date, lat, lon, "at your birthplace", midnight),
        (None, None) => None,
    };
    let personal = match birth {
        Some((born, lat, lon)) => {
            let permit = s
                .core
                .cpu
                .clone()
                .try_acquire_owned()
                .map_err(|_| unavailable())?;
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                eph::charting(|| -> anyhow::Result<Personal> {
                    let natal = eph::chart(born, lat, lon)?;
                    let sky = eph::sky(noon)?;
                    let sky: [f64; 10] =
                        std::array::from_fn(|i| sky.get(PLANETS[i]).copied().unwrap_or(0.));
                    let points: [f64; 12] = std::array::from_fn(|i| natal.longitude(POINTS[i]));
                    let law = law_of(date);
                    Ok(Personal {
                        today: today_law(&points, &sky, law),
                        works: where_it_works(&natal, law),
                        lifelong: lifelong(&natal),
                    })
                })
            })
            .await
            .map_err(|_| unavailable())?
            .ok()
        }
        None => None,
    };
    Ok(Json(json!({
        "success": true,
        "day": day_of(date),
        "personal": personal,
        "hours": hours,
    })))
}

/// What the member's Hermetic journal shows over the last four months: how
/// often they wrote and practised, their run of days, the laws they wrote
/// about, and a question from the law they wrote least about.
pub(super) async fn insights(State(s): State<Platform>, h: HeaderMap) -> Result<Json<Value>> {
    s.require_subscription(&h).await?;
    let owner = s.user_id(&h)?;
    let today = Utc::now().date_naive();
    let rows = sqlx::query("SELECT entry_date,payload,revision,updated_at FROM hermetic_journal WHERE user_id=$1 AND entry_date >= $2 ORDER BY entry_date DESC")
        .bind(&owner)
        .bind(today - Duration::days(120))
        .fetch_all(&s.db.pool)
        .await?;
    let entries = rows
        .iter()
        .map(|row| super::open(&s, &owner, row))
        .collect::<Result<Vec<_>>>()?;
    let mut written: Vec<(NaiveDate, &str, bool)> = entries
        .iter()
        .filter_map(|e| {
            let entry = &e["entry"];
            let date = NaiveDate::parse_from_str(entry["date"].as_str()?, "%Y-%m-%d").ok()?;
            Some((date, entry["law"].as_str()?, entry["practiced"].as_bool()?))
        })
        .collect();
    written.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(Json(
        json!({"success": true, "insights": summary(&written, today)}),
    ))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Count {
    law: &'static str,
    name: &'static str,
    planet: &'static str,
    count: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    entries: usize,
    practiced: usize,
    /// Days written in a row, up to today or yesterday.
    streak: usize,
    laws: Vec<Count>,
    note: String,
    question: Option<String>,
}
/// The summary of written days, newest first.
fn summary(written: &[(NaiveDate, &str, bool)], today: NaiveDate) -> Summary {
    let practiced = written.iter().filter(|w| w.2).count();
    let mut streak = 0;
    let mut expect = if written.first().is_some_and(|w| w.0 == today) {
        today
    } else {
        today - Duration::days(1)
    };
    for (date, _, _) in written {
        if *date == expect {
            streak += 1;
            expect -= Duration::days(1);
        } else if *date < expect {
            break;
        }
    }
    let laws: Vec<Count> = LAWS
        .iter()
        .map(|law| Count {
            law: law.id,
            name: law.name,
            planet: law.planet,
            count: written.iter().filter(|w| w.1 == law.id).count(),
        })
        .collect();
    let note = match written.len() {
        0 => "Your Hermetic journal is empty so far. Today’s law is a good place to begin."
            .to_string(),
        n => {
            let days = if n == 1 {
                "1 day".to_string()
            } else {
                format!("{n} days")
            };
            let run = if streak >= 2 {
                format!(" You have written {streak} days running.")
            } else {
                String::new()
            };
            format!(
                "You wrote on {days} in the last four months and did the practice on {practiced}.{run}"
            )
        }
    };
    let question = (!written.is_empty())
        .then(|| laws.iter().min_by_key(|c| c.count))
        .flatten()
        .map(|quiet| {
            let law = law_named(quiet.law);
            format!(
                "You have written least about {}, the law of {}s. {}",
                law.name, law.day, law.prompts[0]
            )
        });
    Summary {
        entries: written.len(),
        practiced,
        streak,
        laws,
        note,
        question,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ephemeris::Planet;
    use std::collections::BTreeMap;

    fn chart(places: [f64; 10], ascendant: f64) -> Chart {
        let cusps: Vec<f64> = (0..12)
            .map(|i| eph::norm(ascendant + f64::from(i) * 30.))
            .collect();
        let planets: BTreeMap<String, Planet> = PLANETS
            .iter()
            .zip(places)
            .map(|(name, longitude)| {
                (
                    name.to_lowercase(),
                    Planet {
                        name: (*name).into(),
                        symbol: String::new(),
                        longitude,
                        sign: SIGNS[sign_of(longitude)].into(),
                        sign_symbol: String::new(),
                        degree: 0.,
                        minute: 0.,
                        house: eph::house(longitude, &cusps),
                        retrograde: false,
                    },
                )
            })
            .collect();
        Chart {
            planets,
            ascendant,
            midheaven: eph::norm(ascendant + 270.),
            house_cusps: cusps,
            aspects: Vec::new(),
            houses: Vec::new(),
            birth_latitude: 0.,
            birth_longitude: 0.,
            true_node: None,
        }
    }
    fn date(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn sunrise_and_sunset_are_where_they_should_be() {
        // Warsaw on 2 December 2026: sunrise about 06:24 UTC, sunset about 14:26 UTC.
        let (rise, set) = sun_times(date("2026-12-02"), 52.23, 21.01).unwrap();
        assert!(
            (rise - date("2026-12-02").and_hms_opt(6, 24, 0).unwrap().and_utc())
                .num_minutes()
                .abs()
                <= 5,
            "{rise}"
        );
        assert!(
            (set - date("2026-12-02").and_hms_opt(14, 26, 0).unwrap().and_utc())
                .num_minutes()
                .abs()
                <= 5,
            "{set}"
        );
        // No sunrise in Tromsø in December.
        assert!(sun_times(date("2026-12-20"), 69.65, 18.96).is_none());
    }

    #[test]
    fn the_hours_follow_the_chaldean_order_from_the_planet_of_the_day() {
        // A Wednesday: Mercury, then the Moon, Saturn, Jupiter, Mars, the Sun, Venus.
        // Midnight in Warsaw is an hour before midnight in UTC.
        let midnight =
            |day: &str| date(day).and_hms_opt(0, 0, 0).unwrap().and_utc() - Duration::hours(1);
        let hours = hours_of(
            date("2026-12-02"),
            52.23,
            21.01,
            "where you are",
            midnight("2026-12-02"),
        )
        .unwrap();
        let first: Vec<&str> = hours.hours.iter().take(8).map(|h| h.planet).collect();
        assert_eq!(
            first,
            [
                "Mercury", "Moon", "Saturn", "Jupiter", "Mars", "Sun", "Venus", "Mercury"
            ]
        );
        assert_eq!(hours.hours.len(), 24);
        assert_eq!(hours.hours[0].start, hours.sunrise);
        assert_eq!(hours.hours[12].start, hours.sunset);
        assert!(hours.hours.windows(2).all(|w| w[0].end == w[1].start));
        assert_eq!(hours.hours[0].law, "correspondence");
        assert!(hours.hours.iter().all(|h| h.good.starts_with("Good for")));
        assert_eq!(hours.hours[0].good, GOOD[2]);
        // The next day begins with the planet of Thursday.
        let next = hours_of(
            date("2026-12-03"),
            52.23,
            21.01,
            "where you are",
            midnight("2026-12-03"),
        )
        .unwrap();
        assert_eq!(next.hours[0].planet, "Jupiter");
        // Before its sunrise the night still belongs to Wednesday: the hours
        // left after midnight are the end of Wednesday's twenty-four, and the
        // last of them, Saturn's, runs up to the sunrise.
        let before: Vec<&str> = next.before.iter().map(|h| h.planet).collect();
        let tail: Vec<&str> = hours.hours[hours.hours.len() - before.len()..]
            .iter()
            .map(|h| h.planet)
            .collect();
        assert_eq!(before, tail);
        assert!((5..=7).contains(&before.len()), "{before:?}");
        assert_eq!(before.last(), Some(&"Saturn"));
        let (last, first) = (next.before.last().unwrap(), &next.before[0]);
        assert!((next.sunrise - last.end).num_seconds().abs() <= 1);
        assert!(first.start <= midnight("2026-12-03") && first.end > midnight("2026-12-03"));
        assert!(next.before.iter().all(|h| h.night));
    }

    #[test]
    fn the_closest_planet_of_the_day_gives_the_members_own_law() {
        let natal: [f64; 12] = [
            100., 200., 15., 20., 30., 40., 50., 60., 70., 80., 150., 60.,
        ];
        // At 245° no planet touches any point.
        let mut sky = [245.; 10];
        // Saturn 0.4° from square to the natal Sun, the Moon 2° from it.
        sky[6] = 190.4;
        sky[1] = 102.;
        let today = today_law(&natal, &sky, law_of(date("2026-12-02")));
        assert_eq!(today.law, "cause");
        assert_eq!(today.title, "Saturn presses on your Sun today.");
        assert_eq!(
            today.text,
            "What you do about your sense of self today has lasting effects."
        );
        // Nothing close: the day's law is the member's too.
        let far = today_law(&natal, &[245.; 10], law_of(date("2026-12-02")));
        assert_eq!(far.law, "correspondence");
        assert_eq!(
            far.text,
            "Your day mirrors what is going on inside you today."
        );
    }

    #[test]
    fn the_day_works_in_a_house_and_the_chart_has_its_law() {
        // Virgo rising (ruled by Mercury), Mercury in the 7th house.
        let c = chart([100., 200., 335., 20., 30., 40., 50., 60., 70., 80.], 155.);
        let works = where_it_works(&c, law_of(date("2026-12-02")));
        assert_eq!(works.house, 7);
        assert!(works.text.starts_with("Mercury, the planet of the day, stands in your 7th house: your partner and close relationships."), "{}", works.text);
        let life = lifelong(&c).unwrap();
        assert_eq!((life.law, life.planet), ("correspondence", "Mercury"));
        assert!(
            life.text
                .starts_with("Your rising sign is Virgo, ruled by Mercury.")
        );
        // Leo rising: the Sun, Vibration.
        assert_eq!(lifelong(&chart([0.; 10], 130.)).unwrap().law, "vibration");
    }

    #[test]
    fn the_summary_counts_runs_and_asks_about_the_quietest_law() {
        let today = date("2026-12-02");
        let written = [
            (date("2026-12-02"), "correspondence", true),
            (date("2026-12-01"), "polarity", false),
            (date("2026-11-30"), "rhythm", true),
            (date("2026-11-27"), "gender", true),
        ];
        let s = summary(&written, today);
        assert_eq!((s.entries, s.practiced, s.streak), (4, 3, 3));
        assert_eq!(
            s.note,
            "You wrote on 4 days in the last four months and did the practice on 3. You have written 3 days running."
        );
        assert!(
            s.question
                .unwrap()
                .starts_with("You have written least about Mentalism, the law of Thursdays.")
        );
        // A run that ended yesterday still counts, one that ended before does not.
        assert_eq!(summary(&written[1..], today).streak, 2);
        assert_eq!(summary(&written[3..], today).streak, 0);
        let empty = summary(&[], today);
        assert!(
            empty.question.is_none() && empty.note.starts_with("Your Hermetic journal is empty")
        );
    }

    #[test]
    fn every_text_is_plain() {
        let mut texts: Vec<String> = AREAS
            .iter()
            .chain(&HOUSES)
            .chain(&GOOD)
            .chain(&[HOURS_ABOUT, HOURS_COUNT])
            .map(|s| s.to_string())
            .collect();
        for law in &LAWS {
            texts.extend([law.lifelong, law.yours, law.there].map(String::from));
            for area in AREAS {
                texts.push(fill(law.yours, area));
            }
        }
        for text in &texts {
            for banned in ['—', '–', '!', ';'] {
                assert!(!text.contains(banned), "{banned} in {text}");
            }
        }
    }
}
