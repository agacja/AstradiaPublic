//! The Oracle: three readings of one birth chart, each by an engine of its
//! own. `wealth` finds the aspects astrologers call the signs of great
//! fortunes, `career` the paths of work the chart points to, and `love` the
//! signs of a lasting relationship, and for a chart that leans away from one,
//! whether it is the chart of someone content alone.
//!
//! Every reading is made the same way. The signs the literature names for a
//! subject are looked for in the chart, each with a weight for how strong the
//! literature holds it to be. A sign found counts by its weight times its
//! intensity in this chart: how exact an aspect is and whether it is still
//! applying, and how strong its planets are by William Lilly's table of
//! fortitudes and debilities (Christian Astrology, 1647): sign, house, motion
//! and distance from the Sun. The weights and the method stay on the server:
//! a reading names the signs found, says in a word how strong each is, and
//! gives a score.
//!
//! The chart is made once by the ephemeris, the same chart as the natal chart
//! page. The Oracle is part of Pro (`access::required`).
use super::{Error, Platform, Result, charts::date};
use crate::{
    ephemeris::{self as eph, Chart, PLANETS, Position, SIGNS},
    security::strict,
};
use axum::{Json, Router, extract::State, routing::post};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

mod career;
mod love;
mod vedic;
mod wealth;

pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/astrology/oracle", post(oracle))
        // The app up to build 37 asks for the wealth reading alone.
        .route("/api/astrology/wealth", post(wealth_only))
}

const SUN: usize = 0;
const MOON: usize = 1;
const MERCURY: usize = 2;
const VENUS: usize = 3;
const MARS: usize = 4;
const JUPITER: usize = 5;
const SATURN: usize = 6;
const URANUS: usize = 7;
const NEPTUNE: usize = 8;
const PLUTO: usize = 9;

/// The traditional ruler of each sign, Aries first, as an index into `PLANETS`.
const RULERS: [usize; 12] = [
    MARS, VENUS, MERCURY, MOON, SUN, MERCURY, VENUS, MARS, JUPITER, SATURN, SATURN, JUPITER,
];

// ── What a chart is read from ───────────────────────────────────────────────

/// The parts of a chart the engines look at. A chart from a date alone (the
/// famous, for the wealth signatures) has no houses, angles or node, and
/// what needs them is not looked for.
pub(super) struct Sky {
    lon: [f64; 10],
    retrograde: [bool; 10],
    /// Degrees a day, from the ephemeris when it gave them, otherwise each
    /// planet's mean motion (backwards and slower when retrograde).
    speed: [f64; 10],
    /// North of the celestial equator above zero, when the ephemeris gave it.
    declination: Option<[f64; 10]>,
    /// Lahiri's ayanamsa at the birth: how far the sidereal zodiac of Vedic
    /// astrology stands behind the tropical one.
    ayanamsa: f64,
    houses: Option<Houses>,
}
struct Houses {
    cusps: [f64; 12],
    of: [usize; 10],
    ascendant: f64,
    node: Option<f64>,
}
impl Sky {
    fn of(chart: &Chart, at: DateTime<Utc>, positions: Option<&[Position; 10]>) -> Self {
        let lon = std::array::from_fn(|i| chart.longitude(PLANETS[i]));
        let retrograde: [bool; 10] =
            std::array::from_fn(|i| chart.planet(PLANETS[i]).is_some_and(|p| p.retrograde));
        let speed = std::array::from_fn(|i| match positions {
            Some(p) => p[i].speed_longitude,
            None if retrograde[i] => -MOTION[i] / 2.,
            None => MOTION[i],
        });
        let declination = positions.map(|p| std::array::from_fn(|i| p[i].declination));
        let mut cusps = [0.; 12];
        for (slot, cusp) in cusps.iter_mut().zip(&chart.house_cusps) {
            *slot = *cusp;
        }
        let houses = (chart.house_cusps.len() == 12).then(|| Houses {
            cusps,
            of: std::array::from_fn(|i| eph::house(lon[i], &chart.house_cusps)),
            ascendant: chart.ascendant,
            node: chart.true_node,
        });
        Self {
            lon,
            retrograde,
            speed,
            declination,
            ayanamsa: lahiri(at),
            houses,
        }
    }
    #[cfg(test)]
    pub(super) fn dated(lon: [f64; 10]) -> Self {
        Self {
            lon,
            retrograde: [false; 10],
            speed: MOTION,
            declination: None,
            ayanamsa: 23.85,
            houses: None,
        }
    }
    fn sign(&self, planet: usize) -> usize {
        sign_of(self.lon[planet])
    }
    fn house(&self, planet: usize) -> Option<usize> {
        self.houses.as_ref().map(|h| h.of[planet])
    }
    /// The traditional ruler of a house: the ruler of the sign on its cusp.
    fn ruler(&self, house: usize) -> Option<usize> {
        self.houses
            .as_ref()
            .map(|h| RULERS[sign_of(h.cusps[house - 1])])
    }
    fn ascendant(&self) -> Option<f64> {
        self.houses.as_ref().map(|h| h.ascendant)
    }
    /// The Midheaven, the cusp of the 10th house.
    fn midheaven(&self) -> Option<f64> {
        self.houses.as_ref().map(|h| h.cusps[9])
    }
    /// Whether the birth was by day, the Sun above the horizon.
    fn day(&self) -> Option<bool> {
        self.house(SUN).map(|house| house >= 7)
    }
    /// The Part of Fortune: as far from the Ascendant as the Moon is from the
    /// Sun by day, and the other way round by night.
    fn fortune(&self) -> Option<f64> {
        let h = self.houses.as_ref()?;
        Some(eph::norm(if self.day()? {
            h.ascendant + self.lon[MOON] - self.lon[SUN]
        } else {
            h.ascendant + self.lon[SUN] - self.lon[MOON]
        }))
    }
}

/// Lahiri's ayanamsa as Swiss Ephemeris defines it (SE_SIDM_LAHIRI):
/// 23.245524743° on 21 March 1956 (JD 2435553.5), carried by the IAU 1976
/// general precession in longitude, plus the nutation in longitude, because
/// the tropical places it is taken from are of the true equinox of date. A
/// straight line through one date was 30" off in 1992, enough to move a
/// planet across a sign.
fn lahiri(at: DateTime<Utc>) -> f64 {
    const EPOCH: f64 = 2_435_553.5;
    const AT_EPOCH: f64 = 23.245_524_743;
    let jd = eph::jd(at);
    AT_EPOCH + precession(jd) - precession(EPOCH) + nutation(jd)
}
/// The general precession in longitude since J2000 (Lieske, IAU 1976), in
/// degrees.
fn precession(jd: f64) -> f64 {
    let t = (jd - 2_451_545.) / 36_525.;
    (5029.0966 * t + 1.11113 * t * t - 0.000_006 * t * t * t) / 3600.
}
/// The nutation in longitude in degrees, from its four largest terms
/// (Meeus, Astronomical Algorithms, chapter 22), within half an arcsecond.
fn nutation(jd: f64) -> f64 {
    let t = (jd - 2_451_545.) / 36_525.;
    let node = (125.044_52 - 1_934.136_261 * t).to_radians();
    let sun = (280.466_5 + 36_000.769_8 * t).to_radians();
    let moon = (218.316_5 + 481_267.881_3 * t).to_radians();
    (-17.20 * node.sin() - 1.32 * (2. * sun).sin() - 0.23 * (2. * moon).sin()
        + 0.21 * (2. * node).sin())
        / 3600.
}

/// A planet as it stands in a sentence: the Sun and the Moon take "the".
fn named(planet: usize, start: bool) -> String {
    match (planet, start) {
        (SUN | MOON, true) => format!("The {}", PLANETS[planet]),
        (SUN | MOON, false) => format!("the {}", PLANETS[planet]),
        _ => PLANETS[planet].to_string(),
    }
}
fn sign_of(lon: f64) -> usize {
    (eph::norm(lon) / 30.) as usize % 12
}
fn placed(sky: &Sky, planet: usize) -> String {
    format!("{} in {}", PLANETS[planet], SIGNS[sky.sign(planet)])
}
fn ordinal(house: usize) -> &'static str {
    [
        "1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th",
    ][(house + 11) % 12]
}

// ── How strong a planet is: Lilly's fortitudes and debilities ───────────────

/// The signs each planet rules, Aries 0: the seven of tradition, and the
/// modern rulers for Uranus, Neptune and Pluto.
const DOMICILE: [&[usize]; 10] = [
    &[4],
    &[3],
    &[2, 5],
    &[1, 6],
    &[0, 7],
    &[8, 11],
    &[9, 10],
    &[10],
    &[11],
    &[7],
];
/// The sign each planet is exalted in, where it has one.
const EXALTATION: [Option<usize>; 10] = [
    Some(0),
    Some(1),
    Some(5),
    Some(11),
    Some(9),
    Some(3),
    Some(6),
    None,
    None,
    None,
];
/// The rulers of each triplicity by day and by night, fire first, as Lilly
/// gives them.
const TRIPLICITY: [(usize, usize); 4] = [
    (SUN, JUPITER),
    (VENUS, MOON),
    (SATURN, MERCURY),
    (MARS, MARS),
];

/// A planet's fortitudes less its debilities, in the points of Lilly's
/// table: its sign (rulership 5, exaltation 4, triplicity 3, detriment 5
/// and fall 4 off), its house (1st and 10th 5, 4th, 7th and 11th 4, 2nd and
/// 5th 3, 9th 2, 3rd 1, 6th and 8th 2 off, 12th 5 off), its motion (direct 4,
/// retrograde 5 off, swift 2, slow 2 off), the Sun (free of its rays 5,
/// cazimi 5, under its beams 4 off, combust 5 off), its side of the Sun, the
/// Moon's light, and partile contacts with the benefics, the malefics and
/// the nodes.
fn fortitude(sky: &Sky, planet: usize) -> f64 {
    let sign = sky.sign(planet);
    let mut points = 0.;
    if DOMICILE[planet].contains(&sign) {
        points += 5.;
    }
    if DOMICILE[planet].contains(&((sign + 6) % 12)) {
        points -= 5.;
    }
    if let Some(exalted) = EXALTATION[planet] {
        if sign == exalted {
            points += 4.;
        } else if sign == (exalted + 6) % 12 {
            points -= 4.;
        }
    }
    if planet <= SATURN {
        let (by_day, by_night) = TRIPLICITY[sign % 4];
        if planet
            == if sky.day() == Some(false) {
                by_night
            } else {
                by_day
            }
        {
            points += 3.;
        }
    }
    if let Some(house) = sky.house(planet) {
        points += match house {
            1 | 10 => 5.,
            4 | 7 | 11 => 4.,
            2 | 5 => 3.,
            9 => 2.,
            3 => 1.,
            6 | 8 => -2.,
            12 => -5.,
            _ => 0.,
        };
    }
    if (MERCURY..=SATURN).contains(&planet) {
        points += if sky.retrograde[planet] { -5. } else { 4. };
    }
    // Swift or slow against its mean motion.
    if planet <= SATURN {
        points += if sky.speed[planet].abs() >= MOTION[planet] {
            2.
        } else {
            -2.
        };
    }
    if planet != SUN {
        let off = eph::wrap(sky.lon[planet] - sky.lon[SUN]).abs();
        points += if off <= 17. / 60. {
            5.
        } else if off <= 8.5 {
            -5.
        } else if off <= 17. {
            -4.
        } else {
            5.
        };
        // Rising before the Sun, east of it, or setting after it.
        let east = eph::norm(sky.lon[SUN] - sky.lon[planet]) < 180.;
        points += match planet {
            MARS | JUPITER | SATURN if east => 2.,
            MARS | JUPITER | SATURN => -2.,
            MERCURY | VENUS if east => -2.,
            MERCURY | VENUS => 2.,
            // The Moon growing in light, or waning.
            MOON if !east => 2.,
            MOON => -2.,
            _ => 0.,
        };
    }
    for other in [JUPITER, VENUS, SATURN, MARS] {
        if other == planet {
            continue;
        }
        let apart = eph::wrap(sky.lon[planet] - sky.lon[other]).abs();
        let at = |angle: f64| (apart - angle).abs() <= 1.;
        points += match (other, at(0.), at(60.), at(90.), at(120.), at(180.)) {
            (JUPITER | VENUS, true, ..) => 5.,
            (JUPITER | VENUS, _, _, _, true, _) => 4.,
            (JUPITER | VENUS, _, true, ..) => 3.,
            (SATURN | MARS, true, ..) => -5.,
            (SATURN | MARS, .., true) => -4.,
            (SATURN | MARS, _, _, true, ..) => -3.,
            _ => 0.,
        };
    }
    if let Some(node) = sky.houses.as_ref().and_then(|h| h.node) {
        let off = eph::wrap(sky.lon[planet] - node).abs();
        if off <= 1. {
            points += 4.;
        } else if off >= 179. {
            points -= 4.;
        }
    }
    points
}

/// The points a planet has before any dignity or debility of its own: what
/// an unafflicted planet in a sign and house that neither help nor harm it
/// gets for its motion and its distance from the Sun.
fn neutral(planet: usize) -> f64 {
    match planet {
        SUN => 0.,
        MERCURY..=SATURN => 9.,
        _ => 5.,
    }
}

/// How strong a planet is in this chart, as a multiplier: 1 for a planet
/// that is neither helped nor harmed, up to 1.5 for the strongest and down
/// to 0.5 for the weakest.
fn power(sky: &Sky, planet: usize) -> f64 {
    (1. + (fortitude(sky, planet) - neutral(planet)) / 30.).clamp(0.5, 1.5)
}

// ── Aspects and placements, with their intensity ────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Conjunction,
    Sextile,
    Square,
    Trine,
    Opposition,
}
/// The major aspects, their angles and their orbs.
const ASPECTS: [(Kind, &str, f64, f64); 5] = [
    (Kind::Conjunction, "conjunct", 0., 8.),
    (Kind::Sextile, "sextile", 60., 5.),
    (Kind::Square, "square", 90., 7.),
    (Kind::Trine, "trine", 120., 8.),
    (Kind::Opposition, "opposite", 180., 8.),
];
/// The aspect between two longitudes, if any: its kind, its word, its angle,
/// its orb, and how close it is, from 0 at the edge of the orb to 1 when
/// exact.
fn aspect(a: f64, b: f64) -> Option<(Kind, &'static str, f64, f64, f64)> {
    let apart = eph::wrap(a - b).abs();
    ASPECTS.iter().find_map(|&(kind, word, angle, orb)| {
        let off = (apart - angle).abs();
        (off <= orb).then(|| (kind, word, angle, off, 1. - off / orb))
    })
}

/// The mean daily motion of each planet, in degrees.
const MOTION: [f64; 10] = [
    0.9856, 13.176, 1.383, 1.2, 0.524, 0.083, 0.0335, 0.0117, 0.006, 0.004,
];
/// Whether an aspect is still to perfect: at their speeds, the two planets
/// draw closer to the exact angle.
fn applying(sky: &Sky, a: usize, b: usize, angle: f64) -> bool {
    let off = |days: f64| {
        let apart =
            eph::wrap((sky.lon[a] + sky.speed[a] * days) - (sky.lon[b] + sky.speed[b] * days));
        (apart.abs() - angle).abs()
    };
    off(0.01) < off(0.)
}

/// Two planets at the same declination, on the same side of the equator
/// (parallel) or on opposite sides (contra-parallel), within a degree: the
/// Magi Society counts both with the conjunction and the trine.
fn parallel(sky: &Sky, a: usize, b: usize) -> Option<Found> {
    let d = sky.declination?;
    let (same, word) = if (d[a] - d[b]).abs() <= 1. {
        ((d[a] - d[b]).abs(), "parallel")
    } else if (d[a] + d[b]).abs() <= 1. {
        ((d[a] + d[b]).abs(), "contra-parallel")
    } else {
        return None;
    };
    Some(Found {
        strength: (0.75 + 0.25 * (1. - same)) * (power(sky, a) * power(sky, b)).sqrt(),
        detail: format!(
            "{} {word} {} in declination, {} from exact.",
            named(a, true),
            named(b, false),
            degrees(same)
        ),
    })
}

/// How strongly an aspect between two planets works in this chart: how much
/// its kind counts for the sign looked for, how exact it is (fully within a
/// degree, by half at the edge of its orb), whether it applies or separates,
/// and how strong the two planets are.
fn between(sky: &Sky, a: usize, b: usize, weigh: fn(Kind) -> f64) -> Option<Found> {
    let (kind, word, angle, orb, close) = aspect(sky.lon[a], sky.lon[b])?;
    let counts = weigh(kind);
    let exact = if orb <= 1. { 1. } else { 0.5 + 0.5 * close };
    let motion = if applying(sky, a, b, angle) { 1.1 } else { 0.9 };
    (counts > 0.).then(|| Found {
        strength: counts * exact * motion * (power(sky, a) * power(sky, b)).sqrt(),
        detail: format!(
            "{} {word} {}, {} from exact.",
            placed(sky, a),
            placed(sky, b),
            degrees(orb)
        ),
    })
}
/// The strongest of several findings of one sign.
fn best(found: impl IntoIterator<Item = Found>) -> Option<Found> {
    found
        .into_iter()
        .max_by(|a, b| a.strength.total_cmp(&b.strength))
}
fn degrees(orb: f64) -> String {
    format!("{:.1}°", eph::round(orb * 10.) / 10.)
}
/// A planet in one of these houses, as strong as the planet is, and a little
/// stronger within 5° of the house's cusp.
fn in_house(sky: &Sky, planet: usize, houses: &[usize]) -> Option<Found> {
    let all = sky.houses.as_ref()?;
    let house = all.of[planet];
    let near = eph::norm(sky.lon[planet] - all.cusps[house - 1]) <= 5.;
    houses.contains(&house).then(|| Found {
        strength: power(sky, planet) * if near { 1.1 } else { 1. },
        detail: format!("{}, in your {} house.", placed(sky, planet), ordinal(house)),
    })
}

/// What a sign found in a chart: its intensity there, around 1 for a sign
/// of ordinary strength, and the placement that shows it.
struct Found {
    strength: f64,
    detail: String,
}

/// A sign the literature names for a subject, looked for in a chart `T`
/// (the tropical sky, or the Vedic chart).
struct Rule<T: 'static> {
    id: &'static str,
    title: &'static str,
    /// How strong the literature holds the sign to be. Below zero it counts
    /// against.
    weight: f64,
    text: &'static str,
    find: fn(&T) -> Option<Found>,
}

/// A sign as a reading shows it: never its weight or its points.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Shown {
    id: &'static str,
    title: &'static str,
    /// What kind of sign it is, where the reading names kinds.
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<&'static str>,
    /// How strong it is in this chart, in a word.
    power: &'static str,
    detail: String,
    text: &'static str,
    /// Famous people born with it, by date alone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    famous: Vec<String>,
}

/// A sign found in a chart, with its points: weight times intensity.
struct Hit<T: 'static> {
    rule: &'static Rule<T>,
    found: Found,
    points: f64,
}
impl<T> Hit<T> {
    fn shown(self, tag: Option<&'static str>) -> Shown {
        Shown {
            id: self.rule.id,
            title: self.rule.title,
            tag,
            power: power_word(self.found.strength),
            detail: self.found.detail,
            text: self.rule.text,
            famous: Vec::new(),
        }
    }
}
/// Every sign of a list found in a chart, the weightiest first.
fn hits<T>(rules: &'static [Rule<T>], chart: &T) -> Vec<Hit<T>> {
    let mut hits: Vec<Hit<T>> = rules
        .iter()
        .filter_map(|rule| {
            (rule.find)(chart).map(|found| Hit {
                rule,
                points: points(rule.weight, found.strength),
                found,
            })
        })
        .collect();
    hits.sort_by(|a, b| b.points.abs().total_cmp(&a.points.abs()));
    hits
}
fn sum<T>(hits: &[Hit<T>]) -> f64 {
    hits.iter().map(|h| h.points).sum()
}

/// The points a sign adds: its weight times its intensity. A weight below
/// zero takes points away.
fn points(weight: f64, strength: f64) -> f64 {
    weight * strength.clamp(0., 2.)
}

/// How strong a sign is in this chart, in a word.
fn power_word(strength: f64) -> &'static str {
    if strength >= 1.25 {
        "Very strong"
    } else if strength >= 0.95 {
        "Strong"
    } else if strength >= 0.7 {
        "Moderate"
    } else {
        "Light"
    }
}

/// A score from 1 to 99 that grows with the points of the signs found and
/// never reaches the top: three classic signs at ordinary strength make
/// about two thirds of it.
fn rising(points: f64, scale: f64) -> u32 {
    (100. * (1. - (-points.max(0.) / scale).exp()))
        .round()
        .clamp(1., 99.) as u32
}
/// A score from 1 to 99 for signs for and against: the share of the points
/// that are for, drawn toward the middle when few signs are found.
fn balance(for_: f64, against: f64) -> u32 {
    const PRIOR: f64 = 5.;
    (100. * (for_ + PRIOR) / (for_ + against + 2. * PRIOR))
        .round()
        .clamp(1., 99.) as u32
}

/// The share of the chart in each element, fire, earth, air and water: the
/// Sun, the Moon and the Ascendant count twice, the Midheaven and the other
/// classical planets once.
fn elements(sky: &Sky) -> [f64; 4] {
    let mut count = [0.; 4];
    for (planet, weight) in [
        (SUN, 2.),
        (MOON, 2.),
        (MERCURY, 1.),
        (VENUS, 1.),
        (MARS, 1.),
        (JUPITER, 1.),
        (SATURN, 1.),
    ] {
        count[sky.sign(planet) % 4] += weight;
    }
    if let Some(asc) = sky.ascendant() {
        count[sign_of(asc) % 4] += 2.;
    }
    if let Some(mc) = sky.midheaven() {
        count[sign_of(mc) % 4] += 1.;
    }
    let total: f64 = count.iter().sum();
    count.map(|c| c / total)
}

/// One line for every reading, short on purpose.
const CAVEAT: &str = "For reflection and fun, not a forecast.";

// ── The request ─────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Birth {
    birth_date: String,
    latitude: f64,
    longitude: f64,
}

/// A reading by both traditions. The Vedic one needs the rising sign and
/// the nodes, which every chart made here has.
#[derive(Serialize)]
struct Both<W, V> {
    western: W,
    vedic: Option<V>,
}
#[derive(Serialize)]
struct Oracle {
    success: bool,
    wealth: Both<wealth::Reading, wealth::Reading>,
    career: Both<career::Reading, career::Reading>,
    love: Both<love::Reading, love::Reading>,
    caveat: &'static str,
}
fn all(sky: &Sky) -> Oracle {
    let vedic = vedic::Vedic::of(sky);
    Oracle {
        success: true,
        wealth: Both {
            western: wealth::read(sky),
            vedic: vedic.as_ref().map(vedic::wealth::read),
        },
        career: Both {
            western: career::read(sky),
            vedic: vedic.as_ref().map(vedic::career::read),
        },
        love: Both {
            western: love::read(sky),
            vedic: vedic.as_ref().map(vedic::love::read),
        },
        caveat: CAVEAT,
    }
}

/// A birth's chart from the ephemeris' cache, read by `read` on one of the
/// CPU slots.
async fn reading<T: Send + 'static>(
    s: &Platform,
    b: Birth,
    read: impl FnOnce(&Sky) -> T + Send + 'static,
) -> Result<T> {
    let at = date(&b.birth_date)?;
    let (latitude, longitude) = (b.latitude, b.longitude);
    if !(-90.0..=90.).contains(&latitude) || !(-180.0..=180.).contains(&longitude) {
        return Err(Error::Invalid);
    }
    let permit = s
        .core
        .cpu
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::Unavailable)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        eph::charting(|| {
            let chart = eph::chart(at, latitude, longitude)?;
            // The same cached answer the chart was made from: speeds and
            // declinations, at no extra request.
            let positions: Vec<Position> = (0..PLANETS.len())
                .map(|i| eph::position(at, i))
                .collect::<anyhow::Result<_>>()?;
            let positions: Option<[Position; 10]> = positions.try_into().ok();
            Ok::<T, anyhow::Error>(read(&Sky::of(&chart, at, positions.as_ref())))
        })
    })
    .await
    .map_err(|_| Error::Unavailable)?
    .map_err(|_| Error::Unavailable)
}

/// The three readings of a birth, from one chart.
async fn oracle(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Birth>,
) -> Result<Json<Oracle>> {
    reading(&s, b, all).await.map(Json)
}

/// One reading alone, with the flag pages check.
#[derive(Serialize)]
struct Answer<T> {
    success: bool,
    #[serde(flatten)]
    reading: T,
}

async fn wealth_only(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Birth>,
) -> Result<Json<Answer<wealth::Reading>>> {
    reading(&s, b, |sky| Answer {
        success: true,
        reading: wealth::read(sky),
    })
    .await
    .map(Json)
}

#[cfg(test)]
mod tests;
