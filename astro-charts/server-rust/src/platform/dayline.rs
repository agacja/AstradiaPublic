//! The day's line: one sentence for a person's day, read from their own
//! chart, with the reason it was chosen.
//!
//! A day's contacts are the moments of it when a planet of the sky stands at
//! an exact angle (0, 60, 90, 120 or 180 degrees) to a point of the birth
//! chart. The line is the one of the day's strongest contact. A slow planet
//! counts before a fast one and the Moon last, because a slow contact comes
//! once in years and the Moon makes two or three every day; the points that
//! are most the person (Sun, Moon, Ascendant, Venus) count before the others,
//! and a contact of the Moon in the waking hours before one at night. On the
//! few days nothing is exact, the line is the one of the sign the Moon is in.
//!
//! The lines are a library of sentences written for Astradia
//! (`data/day-lines.json`), and nothing is made up when a day is read: the
//! same chart on the same day reads the same, however often and from whatever
//! day on it is asked. That is why a phone can plan two months of them ahead
//! and still show the same sentence on the day itself.
//!
//! The first day asked for also lists three things to do and three to leave
//! (`data/day-dos.json`): one from each of its contacts, the strongest first,
//! an easy contact giving a thing to do and a tense one a thing to leave with
//! what to do instead; what is missing comes from the sign the Moon is in.
//!
//! The sky comes from the grid of noons the scorer keeps anyway
//! (`transits::window`), read between two noons along the planets' own
//! speeds, so a day's line costs the chart and nothing else.
use super::{Error, Platform, Result, charts::date};
use crate::{
    ephemeris::{self as eph, norm, wrap},
    security::strict,
    transits,
};
use axum::{Json, Router, extract::State, routing::post};
use chrono::{DateTime, Days, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

mod pick;

pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/astrology/day-lines", post(day_lines))
        .merge(pick::router())
}

const DAY_MS: i64 = 86_400_000;
const HOUR_MS: i64 = 3_600_000;
/// How many days one request may ask for: two months, what a phone plans.
const MAX_DAYS: u32 = 62;
/// How far from today the first day asked for may be.
const REACH_DAYS: i64 = 2;
/// How many of a day's contacts are listed beside its line.
const MOMENTS: usize = 8;
/// How many things to do a day lists, and how many to leave.
const ADVICE: usize = 3;
/// The sidereal month and year, for taking the lines of one contact in turn.
const MONTH_MS: i64 = 2_360_591_510;
const YEAR_MS: i64 = 31_558_149_504;

const SUN: usize = 0;
pub(super) const MOON: usize = 1;
const MERCURY: usize = 2;
const VENUS: usize = 3;
const MARS: usize = 4;
const JUPITER: usize = 5;
const SATURN: usize = 6;
const PLUTO: usize = 9;

/// The points of a chart a contact is read for, and how much each is the person.
const POINTS: [(&str, f64); 9] = [
    ("Sun", 1.15),
    ("Moon", 1.15),
    ("Mercury", 1.),
    ("Venus", 1.1),
    ("Mars", 1.),
    ("Jupiter", 0.85),
    ("Saturn", 0.9),
    ("Ascendant", 1.1),
    ("Midheaven", 1.),
];
/// Points that are not known without the hour of birth: the Moon moves half a
/// sign in a day, the two angles round the whole circle.
const NEEDS_HOUR: [&str; 3] = ["Moon", "Ascendant", "Midheaven"];
/// How much a contact counts by the planet that makes it, in `PLANETS`' order.
const WEIGHT: [f64; 10] = [30., 10., 26., 32., 34., 60., 58., 70., 66., 72.];

/// How the planet stands to the point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Stand {
    Meets,
    Flows,
    Tests,
}
impl Stand {
    fn verb(self) -> &'static str {
        match self {
            Stand::Meets => "meets",
            Stand::Flows => "flows to",
            Stand::Tests => "tests",
        }
    }
}
/// An angle a contact can have: how far the planet is past the point, what it
/// is called, how it stands, its place among the angles that stand so, and
/// how much it counts.
struct Angle {
    degrees: f64,
    name: &'static str,
    stand: Stand,
    turn: usize,
    weight: f64,
}
const fn angle(degrees: f64, name: &'static str, stand: Stand, turn: usize, weight: f64) -> Angle {
    Angle {
        degrees,
        name,
        stand,
        turn,
        weight,
    }
}
/// Whether a planet meeting a point of a chart asks something first: Mars,
/// Saturn or Pluto do, and so does anything that meets the chart's own Mars
/// or Saturn. The day line reads a meeting by this, and so does every other
/// reader that needs one answer for it (`arcana/sky.rs`).
pub(super) fn meeting_is_tense(planet: &str, point: &str) -> bool {
    matches!(planet, "Mars" | "Saturn" | "Pluto") || matches!(point, "Mars" | "Saturn")
}
const ANGLES: [Angle; 8] = [
    angle(0., "conjunction", Stand::Meets, 0, 1.15),
    angle(60., "sextile", Stand::Flows, 0, 0.85),
    angle(90., "square", Stand::Tests, 0, 1.05),
    angle(120., "trine", Stand::Flows, 1, 1.),
    angle(180., "opposition", Stand::Tests, 1, 1.05),
    angle(240., "trine", Stand::Flows, 2, 1.),
    angle(270., "square", Stand::Tests, 2, 1.05),
    angle(300., "sextile", Stand::Flows, 3, 0.85),
];

// ── The library ─────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Point {
    /// The part of life it is, in a word.
    theme: String,
    /// What it is in a chart.
    is: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Library {
    /// By planet, point and how they stand.
    lines: BTreeMap<String, BTreeMap<String, BTreeMap<Stand, Vec<String>>>>,
    /// By the sign the Moon is in.
    signs: BTreeMap<String, Vec<String>>,
    /// What each planet brings.
    bodies: BTreeMap<String, String>,
    points: BTreeMap<String, Point>,
    /// What the angle between them means.
    stands: BTreeMap<Stand, String>,
}
static LIBRARY: LazyLock<std::result::Result<Library, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/day-lines.json")).map_err(|e| e.to_string())
});
fn library() -> Result<&'static Library> {
    LIBRARY.as_ref().map_err(|_| Error::Unavailable)
}

/// What the planet brings, what the point is and what the angle means.
fn reading(library: &Library, planet: &str, point: &str, stand: Stand) -> String {
    [
        library.bodies.get(planet).map_or("", String::as_str),
        library.points.get(point).map_or("", |p| p.is.as_str()),
        library.stands.get(&stand).map_or("", String::as_str),
    ]
    .join(" ")
}

/// The dos and don'ts, written for Astradia like the lines.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Advices {
    /// By planet and point: things to do when the planet flows to or meets it.
    easy: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// By planet and point: a thing to leave when it is tense, and what to do instead.
    tense: BTreeMap<String, BTreeMap<String, Vec<(String, String)>>>,
    /// By the sign the Moon is in.
    signs: BTreeMap<String, SignAdvice>,
    /// What the Moon in each sign is like.
    moon: BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignAdvice {
    #[serde(rename = "do")]
    dos: Vec<String>,
    #[serde(rename = "dont")]
    donts: Vec<(String, String)>,
}
static ADVICES: LazyLock<std::result::Result<Advices, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/day-dos.json")).map_err(|e| e.to_string())
});
fn advices() -> Result<&'static Advices> {
    ADVICES.as_ref().map_err(|_| Error::Unavailable)
}

// ── The sky ─────────────────────────────────────────────────────────────────

/// The sky's path over the days asked for, from noon to noon.
struct Path {
    noons: Vec<(i64, transits::Day)>,
}
impl Path {
    /// Where `planet` is `part` of the way from noon `i` to the next, as the
    /// cubic through both places that leaves and arrives at its own speed.
    /// Over a day that is the Moon's place to a thousandth of a degree.
    fn between(&self, planet: usize, i: usize, part: f64) -> f64 {
        let (Some((_, a)), Some((_, b))) = (self.noons.get(i), self.noons.get(i + 1)) else {
            return 0.;
        };
        let (from, moved) = (a.lon[planet], wrap(b.lon[planet] - a.lon[planet]));
        let (leaves, arrives) = (a.speed[planet], b.speed[planet]);
        let (s, s2, s3) = (part, part * part, part * part * part);
        from + (s3 - 2. * s2 + s) * leaves + (3. * s2 - 2. * s3) * moved + (s3 - s2) * arrives
    }
    /// Where `planet` is at `at`, or `None` outside the path.
    fn longitude(&self, planet: usize, at: i64) -> Option<f64> {
        let i = self.noons.partition_point(|(noon, _)| *noon <= at);
        let i = i.checked_sub(1)?;
        let (noon, _) = self.noons.get(i)?;
        self.noons.get(i + 1)?;
        Some(norm(self.between(
            planet,
            i,
            (at - noon) as f64 / DAY_MS as f64,
        )))
    }
}

/// Where the ten planets are at a moment near today, from the same grid.
pub(super) fn sky_at(now: DateTime<Utc>) -> Result<[f64; 10]> {
    let window = transits::window(now).map_err(|_| Error::Unavailable)?;
    let path = Path {
        noons: window.noons().collect(),
    };
    let mut sky = [0.; 10];
    for (planet, place) in sky.iter_mut().enumerate() {
        *place = path
            .longitude(planet, now.timestamp_millis())
            .ok_or(Error::Unavailable)?;
    }
    Ok(sky)
}

/// A moment when a planet is exactly at an angle to a point.
#[derive(Clone, Copy, Debug)]
struct Contact {
    planet: usize,
    /// Index into `POINTS`.
    point: usize,
    /// Index into `ANGLES`.
    angle: usize,
    at: i64,
    retrograde: bool,
}
impl Contact {
    fn angle(&self) -> &'static Angle {
        &ANGLES[self.angle]
    }
    fn point(&self) -> &'static str {
        POINTS[self.point].0
    }
    /// How much it counts among the day's contacts, at the place where the
    /// clock is `offset` milliseconds ahead of UTC.
    fn weight(&self, offset: i64) -> f64 {
        let mut weight = WEIGHT[self.planet] * POINTS[self.point].1 * self.angle().weight;
        if self.planet == MOON {
            let hour = (self.at + offset).rem_euclid(DAY_MS) / HOUR_MS;
            weight *= if (7..22).contains(&hour) { 1.3 } else { 0.7 };
        }
        weight
    }
    /// "The Moon flows to your Venus".
    fn why(&self) -> String {
        let name = eph::PLANETS[self.planet];
        let article = if self.planet <= MOON { "The " } else { "" };
        format!(
            "{article}{name} {} your {}",
            self.angle().stand.verb(),
            self.point()
        )
    }
    /// Which of the lines for such a contact this one gets: they are taken in
    /// turn, so that a contact that comes again soon says something else.
    fn turn(&self, lines: usize) -> usize {
        let around = if self.planet == MOON {
            self.at.div_euclid(MONTH_MS)
        } else {
            self.at.div_euclid(YEAR_MS)
        };
        let around = usize::try_from(around.rem_euclid(64)).unwrap_or_default();
        (self.angle().turn + around + usize::from(self.retrograde)) % lines.max(1)
    }
    /// Whether it asks something first: a tense angle, or a meeting with Mars,
    /// Saturn or Pluto, or with the chart's own Mars or Saturn.
    fn is_tense(&self) -> bool {
        match self.angle().stand {
            Stand::Tests => true,
            Stand::Flows => false,
            Stand::Meets => meeting_is_tense(eph::PLANETS[self.planet], self.point()),
        }
    }
    /// Whether it comes in the waking hours, where the clock is `offset`
    /// milliseconds ahead of UTC.
    fn awake(&self, offset: i64) -> bool {
        let hour = (self.at + offset).rem_euclid(DAY_MS) / HOUR_MS;
        (8..23).contains(&hour)
    }
    /// The hours a contact of the Moon is for, on the hour and within the day
    /// that begins at `start`: from two and a half hours before it, while the
    /// Moon comes closer, to half an hour after. The others are for the day.
    fn span(&self, offset: i64, start: i64) -> Option<(i64, i64)> {
        if self.planet != MOON {
            return None;
        }
        let floor = |at: i64| (at + offset).div_euclid(HOUR_MS) * HOUR_MS - offset;
        let from = floor(self.at - HOUR_MS * 5 / 2).max(start);
        let until = floor(self.at + HOUR_MS / 2 + HOUR_MS - 1).min(start + DAY_MS);
        (from < until).then_some((from, until))
    }
    /// How long it is felt.
    fn pace(&self) -> &'static str {
        match self.planet {
            MOON => "hours",
            SUN | MERCURY | VENUS | MARS => "days",
            JUPITER | SATURN => "weeks",
            _ => "months",
        }
    }
}

/// Every contact from `start` to `end` with the points given (index into
/// `POINTS`, and where it is), in the order they come.
fn contacts(path: &Path, points: &[(usize, f64)], start: i64, end: i64) -> Vec<Contact> {
    let mut found = Vec::new();
    for (i, pair) in path.noons.windows(2).enumerate() {
        let (from, to) = (pair[0].0, pair[1].0);
        if to <= start || from >= end {
            continue;
        }
        for planet in 0..10 {
            // The Moon passes a sign in two days, and a contact can lie at
            // either end of a step only if the step is short.
            let steps = if planet == MOON { 4 } else { 2 };
            let place =
                |step: usize| path.between(planet, i, step as f64 / f64::from(steps as u32));
            let places: Vec<f64> = (0..=steps).map(place).collect();
            for &(point, natal) in points {
                for (angle, shape) in ANGLES.iter().enumerate() {
                    let target = natal + shape.degrees;
                    for step in 0..steps {
                        let (a, b) = (wrap(places[step] - target), wrap(places[step + 1] - target));
                        // The far side of the circle changes sign too.
                        if a.abs() > 30. || b.abs() > 30. || (a < 0.) == (b < 0.) {
                            continue;
                        }
                        let exact = crossing(
                            |part| wrap(path.between(planet, i, part) - target),
                            step as f64 / steps as f64,
                            (step + 1) as f64 / steps as f64,
                        );
                        let at = from + (exact * DAY_MS as f64) as i64;
                        if (start..end).contains(&at) {
                            found.push(Contact {
                                planet,
                                point,
                                angle,
                                at,
                                retrograde: b < a,
                            });
                        }
                    }
                }
            }
        }
    }
    found.sort_by_key(|c| (c.at, c.planet, c.point));
    found
}

/// Where `off`, which changes sign between `low` and `high`, is zero.
fn crossing(off: impl Fn(f64) -> f64, mut low: f64, mut high: f64) -> f64 {
    let below = off(low) < 0.;
    for _ in 0..32 {
        let middle = f64::midpoint(low, high);
        if (off(middle) < 0.) == below {
            low = middle;
        } else {
            high = middle;
        }
    }
    f64::midpoint(low, high)
}

// ── The answer ──────────────────────────────────────────────────────────────

/// A contact of the day, as it is listed beside the line.
#[derive(Debug, PartialEq, Serialize)]
struct Moment {
    at: String,
    why: String,
    theme: String,
    stand: Stand,
}
/// Something to do or to leave today, and what it rests on.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Advice {
    text: String,
    /// For a thing to leave: what to do instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    instead: Option<String>,
    /// "The Moon flows to your Venus", or "The Moon is in Taurus".
    why: String,
    /// What the planet brings, what the point is and what the angle means.
    reading: String,
    /// How long it is felt: hours, days, weeks, months, or the day.
    pace: &'static str,
    /// The hours it is for, when it is a contact of the Moon.
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<String>,
}
/// The hours around a contact of the Moon.
#[derive(Debug, PartialEq, Serialize)]
struct Hours {
    from: String,
    until: String,
    theme: String,
}
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DayLine {
    date: String,
    line: String,
    /// What it rests on: "The Moon flows to your Venus".
    why: String,
    theme: String,
    /// How the planet stands to the point; none on a day of the Moon's sign.
    stand: Option<Stand>,
    /// How long it is felt: hours, days, weeks, months, or the day.
    pace: &'static str,
    /// When it is exact.
    at: Option<String>,
    planet: &'static str,
    /// The point of the chart, or the sign the Moon is in.
    point: String,
    /// The angle's name: "trine".
    aspect: Option<&'static str>,
    /// What the planet brings, what the point is and what the angle means.
    reading: String,
    /// The day's contacts, for the first day asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    moments: Option<Vec<Moment>>,
    /// The waking hours the Moon makes easy, and the ones it makes tense.
    #[serde(skip_serializing_if = "Option::is_none")]
    best: Option<Hours>,
    #[serde(skip_serializing_if = "Option::is_none")]
    slow: Option<Hours>,
    /// Three things to do today and three to leave, for the first day asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    dos: Option<Vec<Advice>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    donts: Option<Vec<Advice>>,
}

fn iso(at: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(at)
        .unwrap_or_default()
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// A chart's points: index into `POINTS` and where each is.
fn points(chart: &eph::Chart, hour_known: bool) -> Vec<(usize, f64)> {
    POINTS
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| hour_known || !NEEDS_HOUR.contains(name))
        .map(|(i, (name, _))| (i, chart.longitude(name)))
        .collect()
}

/// A span of the day, and the theme it is for.
#[derive(Clone, Debug, PartialEq)]
struct Span {
    from: i64,
    until: i64,
    theme: String,
}
impl From<Span> for Hours {
    fn from(span: Span) -> Self {
        Hours {
            from: iso(span.from),
            until: iso(span.until),
            theme: span.theme,
        }
    }
}

/// The hours around the day's strongest contact of the Moon of the kind
/// `wanted` takes: from two and a half hours before it, while the Moon comes
/// closer, to half an hour after.
fn hours(
    day: &[Contact],
    offset: i64,
    library: &Library,
    wanted: impl Fn(&Contact) -> bool,
) -> Option<Span> {
    let awake = |c: &&Contact| {
        let hour = (c.at + offset).rem_euclid(DAY_MS) / HOUR_MS;
        c.planet == MOON && (8..23).contains(&hour)
    };
    let contact = day
        .iter()
        .filter(awake)
        .filter(|c| wanted(c))
        .max_by(|a, b| a.weight(offset).total_cmp(&b.weight(offset)))?;
    Some(Span {
        from: contact.at - HOUR_MS * 5 / 2,
        until: contact.at + HOUR_MS / 2,
        theme: library.points.get(contact.point())?.theme.clone(),
    })
}

/// The easy hours and the tense ones, kept apart: where they meet, the later
/// begin when the earlier end, and what is left of less than an hour goes.
fn apart(best: Option<Span>, slow: Option<Span>) -> (Option<Span>, Option<Span>) {
    let (Some(mut best), Some(mut slow)) = (best.clone(), slow.clone()) else {
        return (best, slow);
    };
    if slow.from <= best.from {
        best.from = best.from.max(slow.until);
    } else {
        slow.from = slow.from.max(best.until);
    }
    let long = |span: Span| (span.until - span.from >= HOUR_MS).then_some(span);
    (long(best), long(slow))
}

/// The day that begins at `start`, at the place where the clock is `offset`
/// milliseconds ahead of UTC.
fn day_line(
    path: &Path,
    natal: &[(usize, f64)],
    day: NaiveDate,
    start: i64,
    offset: i64,
    first: bool,
) -> Result<DayLine> {
    let library = library()?;
    let today = contacts(path, natal, start, start + DAY_MS);
    let strongest = today.iter().max_by(|a, b| {
        // Of two that count the same, the earlier.
        (a.weight(offset).total_cmp(&b.weight(offset))).then(b.at.cmp(&a.at))
    });
    let theme = |point: &str| library.points.get(point).map(|p| p.theme.clone());
    let mut out = match strongest {
        Some(c) => {
            let stand = c.angle().stand;
            let name = eph::PLANETS[c.planet];
            let lines = library
                .lines
                .get(name)
                .and_then(|points| points.get(c.point()))
                .and_then(|stands| stands.get(&stand))
                .ok_or(Error::Unavailable)?;
            let point = library.points.get(c.point()).ok_or(Error::Unavailable)?;
            DayLine {
                date: day.to_string(),
                line: lines
                    .get(c.turn(lines.len()))
                    .ok_or(Error::Unavailable)?
                    .clone(),
                why: c.why(),
                theme: point.theme.clone(),
                stand: Some(stand),
                pace: c.pace(),
                at: Some(iso(c.at)),
                planet: name,
                point: c.point().to_owned(),
                aspect: Some(c.angle().name),
                reading: reading(library, name, c.point(), stand),
                moments: None,
                best: None,
                slow: None,
                dos: None,
                donts: None,
            }
        }
        None => moon_day(path, library, day, start)?,
    };
    if first {
        out.moments = Some(
            today
                .iter()
                .filter_map(|c| {
                    Some(Moment {
                        at: iso(c.at),
                        why: c.why(),
                        theme: theme(c.point())?,
                        stand: c.angle().stand,
                    })
                })
                .take(MOMENTS)
                .collect(),
        );
        let best = hours(&today, offset, library, |c| {
            c.angle().stand == Stand::Flows
                || (c.angle().stand == Stand::Meets
                    && !matches!(POINTS[c.point].0, "Mars" | "Saturn"))
        });
        let slow = hours(&today, offset, library, |c| c.angle().stand == Stand::Tests);
        let (best, slow) = apart(best, slow);
        (out.best, out.slow) = (best.map(Hours::from), slow.map(Hours::from));
        let (dos, donts) = advice(&today, path, library, start, offset)?;
        (out.dos, out.donts) = (Some(dos), Some(donts));
    }
    Ok(out)
}

/// The day's three things to do and three to leave. Each contact gives one,
/// the strongest first: an easy contact a thing to do, a tense one a thing to
/// leave and what to do instead. A contact of the Moon in the night gives none,
/// since its hours are slept through. What is missing comes from the sign the
/// Moon is in at noon, taken in turn day by day.
fn advice(
    today: &[Contact],
    path: &Path,
    library: &Library,
    start: i64,
    offset: i64,
) -> Result<(Vec<Advice>, Vec<Advice>)> {
    let book = advices()?;
    let mut order: Vec<&Contact> = today
        .iter()
        .filter(|c| c.planet != MOON || c.awake(offset))
        .collect();
    order.sort_by(|a, b| (b.weight(offset).total_cmp(&a.weight(offset))).then(a.at.cmp(&b.at)));
    let (mut dos, mut donts): (Vec<Advice>, Vec<Advice>) = (Vec::new(), Vec::new());
    for c in order {
        let (planet, point) = (eph::PLANETS[c.planet], c.point());
        let (from, until) = c.span(offset, start).map_or((None, None), |(from, until)| {
            (Some(iso(from)), Some(iso(until)))
        });
        let advice = |text: &String, instead: Option<&String>| Advice {
            text: text.clone(),
            instead: instead.cloned(),
            why: c.why(),
            reading: reading(library, planet, point, c.angle().stand),
            pace: c.pace(),
            from: from.clone(),
            until: until.clone(),
        };
        if c.is_tense() {
            let options = book
                .tense
                .get(planet)
                .and_then(|points| points.get(point))
                .ok_or(Error::Unavailable)?;
            if donts.len() < ADVICE
                && let Some((text, instead)) =
                    fresh(options, c.turn(options.len()), |(text, _)| text, &donts)
            {
                donts.push(advice(text, Some(instead)));
            }
        } else {
            let options = book
                .easy
                .get(planet)
                .and_then(|points| points.get(point))
                .ok_or(Error::Unavailable)?;
            if dos.len() < ADVICE
                && let Some(text) = fresh(options, c.turn(options.len()), |text| text, &dos)
            {
                dos.push(advice(text, None));
            }
        }
    }
    let noon = start + DAY_MS / 2;
    let sign = eph::sign(path.longitude(MOON, noon).ok_or(Error::Unavailable)?);
    let (of_sign, about) = (
        book.signs.get(sign).ok_or(Error::Unavailable)?,
        book.moon.get(sign).ok_or(Error::Unavailable)?,
    );
    let turn = usize::try_from(noon.div_euclid(DAY_MS).rem_euclid(64)).unwrap_or_default();
    let of_the_day = |text: &String, instead: Option<&String>| Advice {
        text: text.clone(),
        instead: instead.cloned(),
        why: format!("The Moon is in {sign}"),
        reading: about.clone(),
        pace: "day",
        from: None,
        until: None,
    };
    while dos.len() < ADVICE {
        let Some(text) = fresh(&of_sign.dos, turn, |text| text, &dos) else {
            break;
        };
        dos.push(of_the_day(text, None));
    }
    while donts.len() < ADVICE {
        let Some((text, instead)) = fresh(&of_sign.donts, turn, |(text, _)| text, &donts) else {
            break;
        };
        donts.push(of_the_day(text, Some(instead)));
    }
    Ok((dos, donts))
}

/// The first of `options`, from the one at `start` round, whose text is not
/// listed yet.
fn fresh<'a, T>(
    options: &'a [T],
    start: usize,
    text: impl Fn(&T) -> &String,
    listed: &[Advice],
) -> Option<&'a T> {
    (0..options.len())
        .map(|i| &options[(start + i) % options.len()])
        .find(|option| listed.iter().all(|a| a.text != *text(option)))
}

/// A day on which nothing is exact: the sign the Moon is in at its noon.
fn moon_day(path: &Path, library: &Library, day: NaiveDate, start: i64) -> Result<DayLine> {
    let noon = start + DAY_MS / 2;
    let sign = eph::sign(path.longitude(MOON, noon).ok_or(Error::Unavailable)?);
    let lines = library.signs.get(sign).ok_or(Error::Unavailable)?;
    let around = usize::try_from(noon.div_euclid(MONTH_MS).rem_euclid(64)).unwrap_or_default();
    Ok(DayLine {
        date: day.to_string(),
        line: lines
            .get(around % lines.len().max(1))
            .ok_or(Error::Unavailable)?
            .clone(),
        why: format!("The Moon is in {sign}"),
        theme: "The Moon".to_owned(),
        stand: None,
        pace: "day",
        at: None,
        planet: "Moon",
        point: sign.to_owned(),
        aspect: None,
        reading: "Nothing in the sky stands exactly at an angle to your chart today, so the day takes the mood of the sign the Moon is in.".to_owned(),
        moments: None,
        best: None,
        slow: None,
        dos: None,
        donts: None,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    /// The moment of birth, as the natal chart takes it.
    birth_date: String,
    latitude: f64,
    longitude: f64,
    /// Whether the hour of birth is known; without it the Moon and the angles
    /// of the chart are left out.
    #[serde(default = "known")]
    hour_known: bool,
    /// The first day, on the person's own calendar.
    date: String,
    /// How far their clock is ahead of UTC, in minutes.
    offset: i32,
    #[serde(default = "one")]
    days: u32,
}
fn known() -> bool {
    true
}
fn one() -> u32 {
    1
}

#[derive(Serialize)]
struct Answer {
    success: bool,
    days: Vec<DayLine>,
}

/// The days asked for, from the sky's path and the chart's points.
fn answer(
    path: &Path,
    natal: &[(usize, f64)],
    first: NaiveDate,
    offset: i32,
    days: u32,
) -> Result<Answer> {
    let offset = i64::from(offset) * 60_000;
    let midnight = first.and_time(chrono::NaiveTime::MIN).and_utc();
    let days = (0..days)
        .map(|ahead| {
            let day = first
                .checked_add_days(Days::new(u64::from(ahead)))
                .ok_or(Error::Invalid)?;
            let start = midnight.timestamp_millis() - offset + i64::from(ahead) * DAY_MS;
            day_line(path, natal, day, start, offset, ahead == 0)
        })
        .collect::<Result<_>>()?;
    Ok(Answer {
        success: true,
        days,
    })
}

async fn day_lines(
    State(s): State<Platform>,
    strict::Json(asked): strict::Json<Asked>,
) -> Result<Json<Answer>> {
    let at = date(&asked.birth_date)?;
    let first = NaiveDate::parse_from_str(&asked.date, "%Y-%m-%d").map_err(|_| Error::Invalid)?;
    let now = Utc::now();
    let away = (first - now.date_naive()).num_days().abs();
    if !(-90.0..=90.).contains(&asked.latitude)
        || !(-180.0..=180.).contains(&asked.longitude)
        || !(-840..=840).contains(&asked.offset)
        || !(1..=MAX_DAYS).contains(&asked.days)
        || away > REACH_DAYS
    {
        return Err(Error::Invalid);
    }
    let permit = s.core.cpu_permit().await.ok_or(Error::RateLimited)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let chart = eph::charting(|| eph::chart(at, asked.latitude, asked.longitude))
            .map_err(|_| Error::Unavailable)?;
        // The grid is the same for everyone and for the scorer, so it is not
        // counted as this caller's.
        let window = transits::window(now).map_err(|_| Error::Unavailable)?;
        let path = Path {
            noons: window.noons().collect(),
        };
        answer(
            &path,
            &points(&chart, asked.hour_known),
            first,
            asked.offset,
            asked.days,
        )
    })
    .await
    .map_err(|_| Error::Unavailable)?
    .map(Json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;
    use std::collections::{BTreeSet, HashMap};

    fn library() -> &'static Library {
        LIBRARY.as_ref().unwrap_or_else(|e| panic!("{e}"))
    }
    fn every_line() -> Vec<String> {
        let l = library();
        let contacts = l
            .lines
            .values()
            .flat_map(|points| points.values())
            .flat_map(|stands| stands.values())
            .flatten();
        contacts
            .chain(l.signs.values().flatten())
            .cloned()
            .collect()
    }

    #[test]
    fn the_library_has_a_line_for_every_contact() {
        let l = library();
        for (i, planet) in eph::PLANETS.iter().enumerate() {
            assert!(l.bodies.contains_key(*planet), "{planet}");
            for (point, _) in POINTS {
                let stands = &l.lines[*planet][point];
                let count = |stand: Stand| stands.get(&stand).map_or(0, Vec::len);
                // The Moon comes back every month and gets a line for each of
                // its angles; the others come back once a year or less.
                let expected = match i {
                    MOON => (2, 4, 3),
                    SUN | MERCURY | VENUS | MARS => (1, 2, 2),
                    _ => (1, 1, 1),
                };
                let found = (
                    count(Stand::Meets),
                    count(Stand::Flows),
                    count(Stand::Tests),
                );
                assert_eq!(found, expected, "{planet} {point}");
            }
        }
        for sign in eph::SIGNS {
            assert_eq!(l.signs[sign].len(), 2, "{sign}");
        }
        assert_eq!(l.stands.len(), 3);
        assert_eq!(l.points.len(), POINTS.len());
    }

    #[test]
    fn every_line_is_its_own_and_in_the_house_style() {
        let lines = every_line();
        assert_eq!(lines.len(), 420);
        let mut seen = BTreeSet::new();
        for line in &lines {
            assert!(seen.insert(line.to_lowercase()), "twice: {line}");
            assert!(line.chars().count() <= 90, "too long to notify: {line}");
            assert!(line.ends_with(['.', '?']), "{line}");
            assert!(!line.contains(['!', ';', '—', '–', '\'']), "{line}");
        }
        let l = library();
        for text in l
            .bodies
            .values()
            .chain(l.stands.values())
            .chain(l.points.values().map(|p| &p.is))
        {
            assert!(
                text.ends_with('.') && !text.contains(['!', ';', '—', '\'']),
                "{text}"
            );
        }
    }

    /// A sky that stands still except for one planet, which moves steadily.
    fn still(planet: usize, start: f64, per_day: f64, days: i64) -> Path {
        let noons = (-1..=days)
            .map(|d| {
                let mut day = transits::Day {
                    lon: [0.; 10],
                    speed: [0.; 10],
                };
                for (i, lon) in day.lon.iter_mut().enumerate() {
                    *lon = 1. + i as f64;
                }
                day.lon[planet] = norm(start + per_day * d as f64);
                day.speed[planet] = per_day;
                (d * DAY_MS + DAY_MS / 2, day)
            })
            .collect();
        Path { noons }
    }

    #[test]
    fn a_contact_is_found_at_its_exact_moment() {
        // The Moon is at 100 degrees at noon of day 0 and makes 12 a day: at
        // noon of day 1 it is at 112. Venus at 106 is met at midnight between.
        let path = still(MOON, 100., 12., 3);
        let found = contacts(&path, &[(3, 106.)], 0, 2 * DAY_MS);
        let met: Vec<_> = found.iter().filter(|c| c.planet == MOON).collect();
        assert_eq!(met.len(), 1, "{found:?}");
        assert!((met[0].at - DAY_MS).abs() < 1_000, "{:?}", met[0]);
        assert_eq!(met[0].angle().name, "conjunction");
        assert!(!met[0].retrograde);
        assert_eq!(met[0].why(), "The Moon meets your Venus");
        // And across 0 degrees, where the numbers start again.
        let path = still(MOON, 354., 12., 3);
        let found = contacts(&path, &[(3, 0.)], 0, 2 * DAY_MS);
        let met: Vec<_> = found
            .iter()
            .filter(|c| c.planet == MOON && c.angle().stand == Stand::Meets)
            .collect();
        assert_eq!(met.len(), 1);
        assert!((met[0].at - DAY_MS).abs() < 1_000, "{:?}", met[0]);
    }

    #[test]
    fn a_planet_going_back_over_a_point_is_retrograde() {
        let path = still(MERCURY, 101., -1., 3);
        let found = contacts(&path, &[(0, 100.)], 0, 3 * DAY_MS);
        let met: Vec<_> = found.iter().filter(|c| c.planet == MERCURY).collect();
        assert_eq!(met.len(), 1);
        assert!(met[0].retrograde);
        assert_eq!(met[0].why(), "Mercury meets your Sun");
    }

    #[test]
    fn the_moon_counts_least_and_more_by_day() {
        let contact = |planet, at| Contact {
            planet,
            point: 3,
            angle: 3,
            at,
            retrograde: false,
        };
        let noon = DAY_MS / 2;
        for planet in (0..10).filter(|p| *p != MOON) {
            assert!(contact(planet, 0).weight(0) > contact(MOON, noon).weight(0));
        }
        assert!(contact(MOON, noon).weight(0) > contact(MOON, 3 * HOUR_MS).weight(0));
        // Three in the morning in UTC is the afternoon ten hours east.
        let east = 10 * HOUR_MS;
        assert!(contact(MOON, 3 * HOUR_MS).weight(east) > contact(MOON, 3 * HOUR_MS).weight(0));
    }

    #[test]
    fn a_contact_that_comes_again_says_something_else() {
        let moon = |angle, at| Contact {
            planet: MOON,
            point: 3,
            angle,
            at,
            retrograde: false,
        };
        // The four easy angles of one month take the four lines between them.
        let month = 100 * MONTH_MS;
        let turns: BTreeSet<_> = [1, 3, 5, 7]
            .iter()
            .map(|a| moon(*a, month).turn(4))
            .collect();
        assert_eq!(turns.len(), 4);
        // The same angle a month later is another line.
        assert_ne!(moon(1, month).turn(4), moon(1, month + MONTH_MS).turn(4));
        let venus = |retrograde| Contact {
            planet: VENUS,
            point: 3,
            angle: 2,
            at: month,
            retrograde,
        };
        assert_ne!(venus(false).turn(2), venus(true).turn(2));
        assert_eq!(moon(0, month).turn(0), 0);
    }

    /// Births all over the year and the map.
    const BIRTHS: [(&str, f64, f64); 5] = [
        ("1990-06-15T12:00:00Z", 52.2, 21.),
        ("1984-01-02T03:20:00Z", 40.7, -74.),
        ("2001-09-30T22:45:00Z", -33.9, 151.2),
        ("1975-11-11T06:05:00Z", 19.4, -99.1),
        ("1996-03-20T17:30:00Z", 35.7, 139.7),
    ];
    fn real() -> (Path, NaiveDate) {
        let now = date("2026-12-01T12:00:00.000Z").unwrap_or_default();
        let window = transits::window(now).unwrap_or_else(|e| panic!("{e}"));
        (
            Path {
                noons: window.noons().collect(),
            },
            now.date_naive(),
        )
    }
    fn natal(birth: (&str, f64, f64)) -> Vec<(usize, f64)> {
        let at = date(birth.0).unwrap_or_else(|_| panic!("{}", birth.0));
        let chart = eph::chart(at, birth.1, birth.2).unwrap_or_else(|e| panic!("{e}"));
        points(&chart, true)
    }

    #[test]
    fn the_sky_between_two_noons_is_the_real_one() {
        let (path, first) = real();
        for hours in [3, 11, 20, 45, 64, 190] {
            let at =
                first.and_time(chrono::NaiveTime::MIN).and_utc() + chrono::Duration::hours(hours);
            let sky = eph::sky(at).unwrap_or_else(|e| panic!("{e}"));
            for (i, name) in eph::PLANETS.iter().enumerate() {
                let read = path
                    .longitude(i, at.timestamp_millis())
                    .unwrap_or_else(|| panic!("{name}"));
                let off = wrap(read - sky[*name]).abs();
                assert!(off < 0.003, "{name} {hours} h: {off}");
            }
        }
    }

    #[test]
    fn a_contact_of_the_real_sky_is_exact() {
        let (path, first) = real();
        let points = natal(BIRTHS[0]);
        let start = first
            .and_time(chrono::NaiveTime::MIN)
            .and_utc()
            .timestamp_millis();
        let found = contacts(&path, &points, start, start + 5 * DAY_MS);
        assert!(found.len() >= 8, "{}", found.len());
        for c in &found {
            let at = DateTime::<Utc>::from_timestamp_millis(c.at).unwrap_or_default();
            let sky = eph::sky(at).unwrap_or_else(|e| panic!("{e}"));
            let point = points
                .iter()
                .find(|(i, _)| *i == c.point)
                .map_or(0., |(_, lon)| *lon);
            let off = wrap(sky[eph::PLANETS[c.planet]] - point - c.angle().degrees).abs();
            assert!(off < 0.005, "{} {}: {off}", c.why(), iso(c.at));
        }
    }

    #[test]
    fn a_day_reads_the_same_whatever_day_it_is_asked_from() {
        let (path, first) = real();
        let points = natal(BIRTHS[1]);
        let Ok(long) = answer(&path, &points, first, 60, MAX_DAYS) else {
            panic!("the days can be read")
        };
        assert_eq!(long.days.len(), 62);
        for ahead in [1_u64, 9, 40] {
            let day = first + Days::new(ahead);
            let Ok(mut one) = answer(&path, &points, day, 60, 1) else {
                panic!("the day can be read")
            };
            let mut alone = one.days.remove(0);
            assert!(alone.moments.is_some() && alone.dos.is_some());
            (alone.moments, alone.best, alone.slow) = (None, None, None);
            (alone.dos, alone.donts) = (None, None);
            assert_eq!(alone, long.days[ahead as usize]);
        }
    }

    #[test]
    fn two_months_of_lines_are_varied() {
        let (path, first) = real();
        for birth in BIRTHS {
            let points = natal(birth);
            let Ok(all) = answer(&path, &points, first, -300, MAX_DAYS) else {
                panic!("the days can be read")
            };
            let mut when: HashMap<&str, usize> = HashMap::new();
            for (i, day) in all.days.iter().enumerate() {
                assert!(!day.line.is_empty() && !day.why.is_empty() && !day.reading.is_empty());
                if let Some(before) = when.insert(&day.line, i) {
                    assert!(
                        i - before > 5,
                        "{birth:?} says {} again on day {i}",
                        day.line
                    );
                }
            }
            assert!(
                when.len() >= 48,
                "{birth:?}: {} different lines",
                when.len()
            );
            let planets: BTreeSet<_> = all.days.iter().map(|d| d.planet).collect();
            assert!(planets.len() >= 4, "{birth:?}: {planets:?}");
            let tested = all
                .days
                .iter()
                .filter(|d| d.stand == Some(Stand::Tests))
                .count();
            assert!((10..=40).contains(&tested), "{birth:?}: {tested} tests");
        }
    }

    #[test]
    fn the_day_lists_its_contacts_and_hours() {
        let (path, first) = real();
        let points = natal(BIRTHS[0]);
        let mut hours_seen = 0;
        for ahead in 0..20 {
            let Ok(mut one) = answer(&path, &points, first + Days::new(ahead), 60, 1) else {
                panic!("the day can be read")
            };
            let mut day = one.days.remove(0);
            let moments = day.moments.take().unwrap_or_default();
            assert!(moments.windows(2).all(|m| m[0].at <= m[1].at));
            if let Some(at) = &day.at
                && moments.len() < MOMENTS
            {
                assert!(moments.iter().any(|m| m.at == *at && m.why == day.why));
            }
            for hours in [&day.best, &day.slow].into_iter().flatten() {
                hours_seen += 1;
                let (Ok(from), Ok(until)) = (date(&hours.from), date(&hours.until)) else {
                    panic!("{hours:?}")
                };
                assert!(
                    (60..=180).contains(&(until - from).num_minutes()),
                    "{hours:?}"
                );
                // Awake: the contact itself is between 8 and 23 o'clock there.
                let local = until - chrono::Duration::minutes(30) + chrono::Duration::hours(1);
                assert!((8..23).contains(&local.hour()), "{hours:?}");
            }
            if let (Some(best), Some(slow)) = (&day.best, &day.slow) {
                assert!(
                    best.until <= slow.from || slow.until <= best.from,
                    "{day:?}"
                );
            }
        }
        assert!(hours_seen > 15, "{hours_seen}");
    }

    #[test]
    fn the_easy_hours_and_the_tense_ones_do_not_meet() {
        let span = |from: i64| Span {
            from: from * HOUR_MS,
            until: (from + 3) * HOUR_MS,
            theme: "Love".into(),
        };
        // Far apart, both stay whole.
        assert_eq!(
            apart(Some(span(9)), Some(span(15))),
            (Some(span(9)), Some(span(15)))
        );
        // Touching for an hour, the later one begins an hour later.
        let (best, slow) = apart(Some(span(11)), Some(span(9)));
        assert_eq!(slow, Some(span(9)));
        assert_eq!(
            best.map(|b| (b.from, b.until)),
            Some((12 * HOUR_MS, 14 * HOUR_MS))
        );
        // Almost together, only the earlier one is named.
        assert_eq!(
            apart(
                Some(span(9)),
                Some(Span {
                    from: 9 * HOUR_MS + 1,
                    until: 12 * HOUR_MS + 1,
                    theme: "Mind".into()
                })
            ),
            (Some(span(9)), None)
        );
        assert_eq!(apart(None, Some(span(9))), (None, Some(span(9))));
    }

    #[test]
    fn without_the_hour_the_moon_and_the_angles_are_left_out() {
        let at = date(BIRTHS[0].0).unwrap_or_default();
        let chart = eph::chart(at, 52.2, 21.).unwrap_or_else(|e| panic!("{e}"));
        let names: Vec<_> = points(&chart, false)
            .iter()
            .map(|(i, _)| POINTS[*i].0)
            .collect();
        assert_eq!(
            names,
            ["Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn"]
        );
        let (path, first) = real();
        let Ok(all) = answer(&path, &points(&chart, false), first, 0, MAX_DAYS) else {
            panic!("the days can be read")
        };
        assert!(all.days.iter().all(|d| !d.line.is_empty()));
    }

    #[test]
    fn a_day_without_contacts_is_the_moons_sign() {
        // A sky that does not move makes no contact at all.
        let path = still(MOON, 40., 0., 3);
        let Ok(all) = answer(
            &path,
            &[(0, 200.5)],
            NaiveDate::from_ymd_opt(1970, 1, 2).unwrap_or_default(),
            0,
            1,
        ) else {
            panic!("the day can be read")
        };
        let day = &all.days[0];
        assert_eq!(day.why, "The Moon is in Taurus");
        assert_eq!((day.stand, day.pace, &day.at), (None, "day", &None));
        assert!(library().signs["Taurus"].contains(&day.line));
        assert_eq!(day.moments.as_deref(), Some(&[][..]));
        // With nothing exact, all six come from the Moon's sign.
        for list in [&day.dos, &day.donts] {
            let list = list.as_deref().unwrap_or_default();
            assert_eq!(list.len(), ADVICE);
            assert!(
                list.iter()
                    .all(|a| a.why == "The Moon is in Taurus" && a.pace == "day")
            );
        }
    }

    fn advices() -> &'static Advices {
        ADVICES.as_ref().unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn the_library_has_dos_and_donts_for_every_contact() {
        let book = advices();
        for (i, planet) in eph::PLANETS.iter().enumerate() {
            // The Moon comes back every month, the fast planets every year,
            // and the slow ones seldom.
            let expected = match i {
                MOON => 3,
                SUN | MERCURY | VENUS | MARS => 2,
                _ => 1,
            };
            for (point, _) in POINTS {
                assert_eq!(
                    book.easy[*planet][point].len(),
                    expected,
                    "{planet} {point}"
                );
                assert_eq!(
                    book.tense[*planet][point].len(),
                    expected,
                    "{planet} {point}"
                );
            }
        }
        for sign in eph::SIGNS {
            assert_eq!(book.signs[sign].dos.len(), ADVICE, "{sign}");
            assert_eq!(book.signs[sign].donts.len(), ADVICE, "{sign}");
            assert!(book.moon[sign].starts_with(&format!("The Moon is in {sign}")));
        }
    }

    #[test]
    fn every_do_and_dont_is_short_and_in_the_house_style() {
        let book = advices();
        let dos: Vec<&String> = book
            .easy
            .values()
            .flat_map(|points| points.values().flatten())
            .chain(book.signs.values().flat_map(|s| &s.dos))
            .collect();
        let donts: Vec<&(String, String)> = book
            .tense
            .values()
            .flat_map(|points| points.values().flatten())
            .chain(book.signs.values().flat_map(|s| &s.donts))
            .collect();
        let clean = |text: &str| !text.contains(['!', ';', '—', '–', '\'']) && text.trim() == text;
        // Short enough for half a phone's width, and no full stop: they are items.
        for text in dos
            .iter()
            .copied()
            .chain(donts.iter().map(|(text, _)| text))
        {
            assert!(
                clean(text) && text.chars().count() <= 34 && !text.ends_with('.'),
                "{text}"
            );
        }
        for text in donts
            .iter()
            .map(|(_, instead)| instead)
            .chain(book.moon.values())
        {
            assert!(
                clean(text) && text.ends_with('.') && text.chars().count() <= 80,
                "{text}"
            );
        }
        for list in [
            book.easy
                .values()
                .flat_map(|p| p.values().flatten())
                .collect::<Vec<_>>(),
            book.tense
                .values()
                .flat_map(|p| p.values().flatten().map(|(t, _)| t))
                .collect(),
        ] {
            let mut seen = BTreeSet::new();
            assert!(
                list.iter().all(|t| seen.insert(t.to_lowercase())),
                "a text twice"
            );
        }
    }

    #[test]
    fn a_day_lists_three_to_do_and_three_to_leave() {
        let (path, first) = real();
        for birth in [BIRTHS[0], BIRTHS[3]] {
            let points = natal(birth);
            let mut from_contacts = 0;
            for ahead in 0..30 {
                let day = first + Days::new(ahead);
                let Ok(mut one) = answer(&path, &points, day, 60, 1) else {
                    panic!("the day can be read")
                };
                let day_line = one.days.remove(0);
                let (Some(dos), Some(donts)) = (&day_line.dos, &day_line.donts) else {
                    panic!("the first day lists them")
                };
                assert_eq!((dos.len(), donts.len()), (ADVICE, ADVICE), "{day}");
                let texts: BTreeSet<_> = dos.iter().chain(donts).map(|a| &a.text).collect();
                assert_eq!(texts.len(), ADVICE * 2, "{day}: {texts:?}");
                assert!(
                    dos.iter()
                        .all(|a| a.instead.is_none() && !a.reading.is_empty())
                );
                assert!(
                    donts
                        .iter()
                        .all(|a| a.instead.is_some() && !a.reading.is_empty())
                );
                let midnight =
                    day.and_time(chrono::NaiveTime::MIN).and_utc() - chrono::Duration::minutes(60);
                for a in dos.iter().chain(donts) {
                    from_contacts += usize::from(!a.why.starts_with("The Moon is in"));
                    if let (Some(from), Some(until)) = (&a.from, &a.until) {
                        let (Ok(from), Ok(until)) = (date(from), date(until)) else {
                            panic!("{a:?}")
                        };
                        // On the hour, within the day, and three or four hours long at most.
                        assert!(
                            from < until && from.minute() == 0 && until.minute() == 0,
                            "{a:?}"
                        );
                        assert!(
                            midnight <= from && until <= midnight + chrono::Duration::days(1),
                            "{a:?}"
                        );
                        assert!((until - from).num_hours() <= 4, "{a:?}");
                    }
                }
            }
            // Most of them come from the day's own contacts.
            assert!(from_contacts > 30 * 2, "{birth:?}: {from_contacts}");
        }
    }
}
