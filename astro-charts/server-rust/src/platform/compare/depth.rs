//! Two charts read in depth, for members with Pro: each part of the
//! relationship at length, where each one's planets fall in the other's
//! houses, the chart the two make together, and the months ahead of it.
//!
//! The contacts, what they count and how a part stands are those of the short
//! reading. The texts (`data/compare-depth.json`) are written for Astradia;
//! one that tells the two apart names them `{a}` and `{b}`, and is read as
//! "you" and "they" whichever of the two it is.
use super::{ASPECTS, Contact, Harmony, NATURE, PARTS, Part, Places, Tone, apart, contacts, label};
use crate::{
    ephemeris::{self as eph, norm, wrap},
    platform::{Error, Result},
    transits,
};
use chrono::{DateTime, Datelike, Duration, FixedOffset, Utc};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

// ── The texts ───────────────────────────────────────────────────────────────

/// One text for each sign, from Aries, or for each house, from the first.
type Twelve = [String; 12];
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Texts {
    /// The two as a whole, by what the score comes to.
    labels: BTreeMap<String, String>,
    elements: BTreeMap<String, Amount>,
    /// What a planet's sign says of one person.
    needs: BTreeMap<String, Twelve>,
    /// What the signs of two people's planet say of each other, by how many
    /// signs apart they are.
    signs: BTreeMap<String, [String; 7]>,
    parts: BTreeMap<String, Tones>,
    pairs: BTreeMap<String, PairText>,
    again: Again,
    /// The parts of life the houses are.
    areas: Twelve,
    houses: BTreeMap<String, Twelve>,
    composite: BTreeMap<String, Twelve>,
    composite_houses: BTreeMap<String, Twelve>,
    composite_aspects: BTreeMap<String, Ways>,
    /// By the planet of the sky and the point of the bond's chart.
    ahead: BTreeMap<String, BTreeMap<String, Ways>>,
    /// A new or a full Moon on a point of the bond's chart.
    moons: BTreeMap<String, BTreeMap<String, String>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Amount {
    much: String,
    little: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tones {
    flows: PartText,
    tests: PartText,
    mixed: PartText,
    quiet: PartText,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartText {
    lead: String,
    helps: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairText {
    core: String,
    easy: String,
    hard: String,
}
/// What is said of a pair that touches from both sides, the second time.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Again {
    /// At the same kind of angle.
    same: String,
    /// At another.
    other: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ways {
    easy: String,
    hard: String,
}
static TEXTS: LazyLock<std::result::Result<Texts, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/compare-depth.json"))
        .map_err(|e| e.to_string())
});
fn texts() -> Result<&'static Texts> {
    TEXTS.as_ref().map_err(|_| Error::Unavailable)
}
impl Tones {
    fn of(&self, tone: Tone) -> &PartText {
        match tone {
            Tone::Flows => &self.flows,
            Tone::Tests => &self.tests,
            Tone::Mixed => &self.mixed,
            Tone::Quiet => &self.quiet,
        }
    }
}

/// Which of the two a text speaks of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Who {
    You,
    They,
}
impl Who {
    fn other(self) -> Self {
        match self {
            Self::You => Self::They,
            Self::They => Self::You,
        }
    }
    /// As subject, at a sentence's start, as owner, as owner at a sentence's
    /// start, and as object.
    fn words(self) -> [&'static str; 5] {
        match self {
            Self::You => ["you", "You", "your", "Your", "you"],
            Self::They => ["they", "They", "their", "Their", "them"],
        }
    }
}
/// A text with the two it names put in: `{a}` is `a`, `{b}` the other.
fn said(text: &str, a: Who) -> String {
    let (one, two) = (a.words(), a.other().words());
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some((token, after)) = after.split_once('}') else {
            break;
        };
        out.push_str(match token {
            "a" => one[0],
            "A" => one[1],
            "as" => one[2],
            "As" => one[3],
            "ao" => one[4],
            "b" => two[0],
            "B" => two[1],
            "bs" => two[2],
            "Bs" => two[3],
            "bo" => two[4],
            _ => "",
        });
        rest = after;
    }
    out.push_str(rest);
    out
}

// ── Two people ──────────────────────────────────────────────────────────────

/// A chart as it is read in depth.
#[derive(Clone)]
pub(super) struct Person {
    pub places: Places,
    /// The Ascendant and the twelve cusps, when the hour is known.
    pub frame: Option<(f64, Vec<f64>)>,
}
fn index(planet: &str) -> Option<usize> {
    eph::PLANETS.iter().position(|name| *name == planet)
}
/// Which of the twelve signs a place is in, from zero.
fn sign(place: f64) -> usize {
    ((norm(place) / 30.) as usize).min(11)
}
impl Person {
    fn place(&self, planet: &str) -> Option<f64> {
        self.places.get(index(planet)?).copied().flatten()
    }
}

/// The planet whose sign tells how a person is in a part of the relationship,
/// in the order of `PARTS`.
const SPEAKS: [&str; 6] = ["Venus", "Moon", "Mercury", "Saturn", "Jupiter", "Mars"];
/// How many contacts are read at length in each part.
const IN_A_PART: usize = 3;
const ELEMENTS: [&str; 4] = ["Fire", "Earth", "Air", "Water"];

#[derive(Debug, Serialize)]
struct SignOut {
    planet: &'static str,
    sign: &'static str,
    text: String,
}
#[derive(Debug, Serialize)]
struct ContactOut {
    mine: &'static str,
    theirs: &'static str,
    aspect: &'static str,
    tone: Tone,
    orb: f64,
    /// What the two planets are to live with.
    text: String,
    /// What the angle between them makes of it. Left out where the same was
    /// just said of the same pair from the other side.
    #[serde(skip_serializing_if = "Option::is_none")]
    way: Option<String>,
}
#[derive(Debug, Serialize)]
struct PartOut {
    name: &'static str,
    tone: Tone,
    lead: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    you: Option<SignOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    they: Option<SignOut>,
    /// What the two signs say of each other.
    #[serde(skip_serializing_if = "Option::is_none")]
    between: Option<&'static str>,
    contacts: Vec<ContactOut>,
    helps: &'static str,
}
#[derive(Debug, Serialize)]
struct Placed {
    planet: &'static str,
    house: usize,
    area: &'static str,
    text: String,
}
/// Where one person's planets fall in the other's houses.
#[derive(Debug, Serialize)]
struct Overlay {
    /// Whose planets: "you" or "they".
    whose: &'static str,
    placed: Vec<Placed>,
}
#[derive(Debug, Serialize)]
struct BondPlanet {
    planet: &'static str,
    sign: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    house: Option<usize>,
    text: String,
}
#[derive(Debug, Serialize)]
struct BondAspect {
    planets: [&'static str; 2],
    aspect: &'static str,
    tone: Tone,
    text: &'static str,
}
#[derive(Debug, Serialize)]
struct Bond {
    planets: Vec<BondPlanet>,
    aspects: Vec<BondAspect>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
struct DayAhead {
    date: String,
    tone: Tone,
    title: String,
    text: &'static str,
}
#[derive(Debug, Serialize)]
struct Month {
    /// "2026-12".
    month: String,
    days: Vec<DayAhead>,
}
/// Two charts read in depth.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Depth {
    success: bool,
    score: i32,
    label: &'static str,
    opening: Vec<String>,
    parts: Vec<PartOut>,
    houses: Vec<Overlay>,
    bond: Bond,
    ahead: Vec<Month>,
}

/// Reads two charts in depth, with the sky's path over the months ahead.
pub(super) fn read(
    mine: &Person,
    theirs: &Person,
    path: &Path,
    now: DateTime<Utc>,
    offset: FixedOffset,
) -> Result<Depth> {
    let texts = texts()?;
    let (found, score) = contacts(&mine.places, &theirs.places);
    let bond = Composite::of(mine, theirs);
    let parts = PARTS
        .iter()
        .zip(SPEAKS)
        .map(|(part, speaks)| in_depth(texts, part, speaks, mine, theirs, &found))
        .collect::<Option<Vec<_>>>()
        .ok_or(Error::Unavailable)?;
    Ok(Depth {
        success: true,
        score,
        label: label(score),
        opening: opening(texts, mine, theirs, score).ok_or(Error::Unavailable)?,
        parts,
        houses: houses(texts, mine, theirs),
        ahead: ahead(texts, &bond, path, now, offset),
        bond: bond.read(texts),
    })
}

/// The two of you as a whole: what the score comes to, and what there is a
/// great deal or very little of in the two charts together.
fn opening(
    texts: &'static Texts,
    mine: &Person,
    theirs: &Person,
    score: i32,
) -> Option<Vec<String>> {
    let mut out = vec![texts.labels.get(label(score))?.clone()];
    let mut shares = [0_u32; 4];
    for person in [mine, theirs] {
        for (planet, weight) in [
            ("Sun", 2),
            ("Moon", 2),
            ("Mercury", 1),
            ("Venus", 1),
            ("Mars", 1),
        ] {
            if let Some(place) = person.place(planet) {
                shares[sign(place) % 4] += weight;
            }
        }
    }
    let all: u32 = shares.iter().sum();
    let amounts = || ELEMENTS.iter().zip(shares);
    if let Some((element, _)) = amounts()
        .filter(|(_, share)| share * 100 >= all * 43)
        .max_by_key(|(_, share)| *share)
    {
        out.push(texts.elements.get(*element)?.much.clone());
    }
    if let Some((element, _)) = amounts().find(|(_, share)| share * 100 <= all * 8) {
        out.push(texts.elements.get(*element)?.little.clone());
    }
    Some(out)
}

/// One part of the relationship, at length.
fn in_depth(
    texts: &'static Texts,
    part: &'static Part,
    speaks: &'static str,
    mine: &Person,
    theirs: &Person,
    found: &[Contact],
) -> Option<PartOut> {
    let tone = part.stands(found);
    let text = texts.parts.get(part.name)?.of(tone);
    let person = |person: &Person, who: Who| {
        let at = sign(person.place(speaks)?);
        Some(SignOut {
            planet: speaks,
            sign: eph::SIGNS[at],
            text: said(texts.needs.get(speaks)?.get(at)?, who),
        })
    };
    let between = mine
        .place(speaks)
        .zip(theirs.place(speaks))
        .and_then(|(a, b)| {
            let apart = (sign(a) + 12 - sign(b)) % 12;
            texts.signs.get(part.name)?.get(apart.min(12 - apart))
        });
    Some(PartOut {
        name: part.name,
        tone,
        lead: &text.lead,
        you: person(mine, Who::You),
        they: person(theirs, Who::They),
        between: between.map(String::as_str),
        contacts: at_length(texts, part, found),
        helps: &text.helps,
    })
}
/// The contacts of a part that count most, at length.
fn at_length(texts: &Texts, part: &Part, found: &[Contact]) -> Vec<ContactOut> {
    let mut told: BTreeMap<(usize, usize), bool> = BTreeMap::new();
    found
        .iter()
        .filter(|contact| part.speaks_of(contact))
        .filter_map(|contact| {
            let easy = match contact.harmony() {
                Harmony::Easy => true,
                Harmony::Hard => false,
                Harmony::Blend => contact.score > 0.,
            };
            let pair = (contact.a.min(contact.b), contact.a.max(contact.b));
            let before = told.insert(pair, easy);
            told_of(texts, contact, easy, before)
        })
        .take(IN_A_PART)
        .collect()
}
/// A contact at length: what the two planets are to live with, and what an
/// easy or a hard angle between them makes of it. `before` is which of the
/// two it was when the same pair was told from the other side.
fn told_of(
    texts: &Texts,
    contact: &Contact,
    easy: bool,
    before: Option<bool>,
) -> Option<ContactOut> {
    let (low, high) = (contact.a.min(contact.b), contact.a.max(contact.b));
    let pair = texts
        .pairs
        .get(&format!("{}-{}", eph::PLANETS[low], eph::PLANETS[high]))?;
    let way = if easy { &pair.easy } else { &pair.hard };
    // `{a}` is whose planet comes first in the pair.
    let a = if contact.a <= contact.b {
        Who::You
    } else {
        Who::They
    };
    Some(ContactOut {
        mine: eph::PLANETS[contact.a],
        theirs: eph::PLANETS[contact.b],
        aspect: ASPECTS[contact.aspect].0,
        tone: contact.tone(),
        orb: contact.orb,
        text: match before {
            None => said(&pair.core, a),
            Some(then) if then == easy => texts.again.same.clone(),
            Some(_) => texts.again.other.clone(),
        },
        way: (before != Some(easy)).then(|| said(way, a)),
    })
}

/// Where each one's planets fall in the other's houses, as far as the hours
/// of birth are known.
fn houses(texts: &'static Texts, mine: &Person, theirs: &Person) -> Vec<Overlay> {
    let overlay = |whose: &'static str, of: &Person, within: &Person, who: Who| {
        let (_, cusps) = within.frame.as_ref()?;
        let placed = eph::PLANETS
            .into_iter()
            .zip(of.places)
            .filter_map(|(planet, place)| {
                let house = eph::house(place?, cusps);
                let at = house.checked_sub(1)?;
                Some(Placed {
                    planet,
                    house,
                    area: texts.areas.get(at)?,
                    text: said(texts.houses.get(planet)?.get(at)?, who),
                })
            })
            .collect();
        Some(Overlay { whose, placed })
    };
    [
        overlay("they", theirs, mine, Who::They),
        overlay("you", mine, theirs, Who::You),
    ]
    .into_iter()
    .flatten()
    .collect()
}

// ── The chart the two make together ─────────────────────────────────────────

/// The planets of the bond that are read by sign.
const READ: [&str; 5] = ["Sun", "Moon", "Mercury", "Venus", "Mars"];
/// The planets of the bond that are read by the angles between them.
const JOINED: [&str; 6] = ["Sun", "Moon", "Venus", "Mars", "Jupiter", "Saturn"];
/// How many of those angles are read.
const BOND_ASPECTS: usize = 5;

/// The place halfway between two, on the shorter way.
fn midpoint(a: f64, b: f64) -> f64 {
    norm(a + wrap(b - a) / 2.)
}
/// The chart of the midpoints of two charts.
struct Composite {
    places: Places,
    ascendant: Option<f64>,
}
impl Composite {
    fn of(mine: &Person, theirs: &Person) -> Self {
        let mut places: Places = [None; 10];
        for ((place, a), b) in places.iter_mut().zip(mine.places).zip(theirs.places) {
            *place = a.zip(b).map(|(a, b)| midpoint(a, b));
        }
        // In a sky Mercury and Venus are never far from the Sun. Of the two
        // points halfway between theirs, the one near the bond's Sun counts.
        if let Some(Some(sun)) = places.first().copied() {
            for inner in ["Mercury", "Venus"] {
                if let Some(Some(place)) = index(inner).and_then(|i| places.get_mut(i))
                    && apart(*place, sun) > 90.
                {
                    *place = norm(*place + 180.);
                }
            }
        }
        Self {
            places,
            ascendant: mine
                .frame
                .as_ref()
                .zip(theirs.frame.as_ref())
                .map(|((a, _), (b, _))| midpoint(*a, *b)),
        }
    }
    /// The place of a planet of the bond, or of its Ascendant.
    fn point(&self, name: &str) -> Option<f64> {
        if name == "Ascendant" {
            return self.ascendant;
        }
        self.places.get(index(name)?).copied().flatten()
    }
    /// The house of a place, by whole signs from the Ascendant.
    fn house(&self, place: f64) -> Option<usize> {
        let first = sign(self.ascendant?);
        Some((sign(place) + 12 - first) % 12 + 1)
    }
    fn read(&self, texts: &'static Texts) -> Bond {
        let planets = std::iter::once("Ascendant")
            .chain(READ)
            .filter_map(|name| {
                let place = self.point(name)?;
                let at = sign(place);
                let mut text = texts.composite.get(name)?.get(at)?.clone();
                let house = self.house(place).filter(|_| name != "Ascendant");
                if let Some(where_it_is) = house
                    .and_then(|house| texts.composite_houses.get(name)?.get(house.checked_sub(1)?))
                {
                    text.push(' ');
                    text.push_str(where_it_is);
                }
                Some(BondPlanet {
                    planet: name,
                    sign: eph::SIGNS[at],
                    house,
                    text,
                })
            })
            .collect();
        Bond {
            planets,
            aspects: self.aspects(texts),
        }
    }
    /// The closest angles between the planets of the bond.
    fn aspects(&self, texts: &'static Texts) -> Vec<BondAspect> {
        let mut found = Vec::new();
        for (i, a) in JOINED.into_iter().enumerate() {
            for b in JOINED.into_iter().skip(i + 1) {
                let (Some(at), Some(bt)) = (self.point(a), self.point(b)) else {
                    continue;
                };
                let distance = apart(at, bt);
                let Some((name, off, allowed, harmony)) =
                    ASPECTS.iter().find_map(|(name, degrees, orb, harmony)| {
                        let off = (distance - degrees).abs();
                        (off <= *orb).then_some((*name, off, *orb, *harmony))
                    })
                else {
                    continue;
                };
                let Some(ways) = texts.composite_aspects.get(&format!("{a}-{b}")) else {
                    continue;
                };
                let nature = |name| index(name).and_then(|i| NATURE.get(i)).copied();
                let kind = match harmony {
                    Harmony::Easy => true,
                    Harmony::Hard => false,
                    Harmony::Blend => nature(a).zip(nature(b)).is_none_or(|(a, b)| a + b >= 0.),
                };
                found.push((
                    off / allowed,
                    BondAspect {
                        planets: [a, b],
                        aspect: name,
                        tone: if kind { Tone::Flows } else { Tone::Tests },
                        text: if kind { &ways.easy } else { &ways.hard },
                    },
                ));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
            .into_iter()
            .map(|(_, aspect)| aspect)
            .take(BOND_ASPECTS)
            .collect()
    }
}

// ── The months ahead ────────────────────────────────────────────────────────

/// The planets of the sky that are read over the bond's chart, and how much
/// each counts.
const MOVERS: [(&str, f64); 5] = [
    ("Jupiter", 5.),
    ("Saturn", 5.),
    ("Venus", 3.),
    ("Mars", 3.),
    ("Sun", 2.),
];
/// The points of the bond's chart they touch.
const POINTS: [(&str, f64); 5] = [
    ("Sun", 3.),
    ("Moon", 3.),
    ("Venus", 2.5),
    ("Ascendant", 2.5),
    ("Mars", 1.5),
];
/// The angles, what they are called, whether they are hard, and what counts.
const ANGLES: [(f64, &str, bool, f64); 8] = [
    (0., "conjunct", false, 1.3),
    (60., "sextile", false, 0.7),
    (90., "square", true, 1.05),
    (120., "trine", false, 1.),
    (180., "opposite", true, 1.1),
    (240., "trine", false, 1.),
    (270., "square", true, 1.05),
    (300., "sextile", false, 0.7),
];
/// How many days of each kind a month shows, beside new and full Moons.
const EACH: usize = 5;
/// How near a new or full Moon has to be to a point of the bond's chart.
const MOON_ORB: f64 = 3.;
/// How far ahead the days are read. The sky's path reaches a day further.
const DAYS_AHEAD: i64 = 180;

/// How hard it is when a planet meets a point: Mars and Saturn press.
fn presses(planet: &str) -> bool {
    matches!(planet, "Mars" | "Saturn")
}

/// Where the planets are at one noon.
#[derive(Clone, Copy)]
struct Noon {
    /// In milliseconds since 1970.
    at: i64,
    lon: [f64; 10],
}
impl Noon {
    fn place(&self, planet: usize) -> f64 {
        self.lon.get(planet).copied().unwrap_or_default()
    }
}
/// The sky's path over the months ahead, from noon to noon.
pub(super) struct Path(Vec<Noon>);
impl Path {
    /// From the grid the scorer keeps: nothing is asked for that it has not.
    pub(super) fn from(now: DateTime<Utc>) -> Result<Self> {
        let window = transits::window(now).map_err(|_| Error::Unavailable)?;
        let noons = window.noons().map(|(at, day)| Noon { at, lon: day.lon });
        Ok(Self(noons.collect()))
    }
    fn days(&self) -> impl Iterator<Item = (Noon, Noon)> + '_ {
        self.0.iter().copied().zip(self.0.iter().copied().skip(1))
    }
}

struct Event {
    at: DateTime<Utc>,
    weight: f64,
    /// Whether it is a new or full Moon, which a month always shows.
    moon: bool,
    tone: Tone,
    title: String,
    text: &'static str,
}

/// The days of the months ahead that matter to the bond's chart.
fn ahead(
    texts: &'static Texts,
    bond: &Composite,
    path: &Path,
    now: DateTime<Utc>,
    offset: FixedOffset,
) -> Vec<Month> {
    let until = now + Duration::days(DAYS_AHEAD);
    let mut events = passes(texts, bond, path);
    events.extend(moons(texts, bond, path));
    events.retain(|event| event.at >= now && event.at < until);
    let mut months: BTreeMap<(i32, u32), Vec<Event>> = BTreeMap::new();
    for event in events {
        let day = event.at.with_timezone(&offset);
        months
            .entry((day.year(), day.month()))
            .or_default()
            .push(event);
    }
    months
        .into_iter()
        .map(|((year, month), mut events)| {
            events.sort_by(|a, b| b.weight.total_cmp(&a.weight));
            // Of what falls on one day, one line of each kind: what counts
            // most. Where the bond's planets stand together, the sky touches
            // several of them within hours.
            let mut left = [EACH; 2];
            let mut shown = BTreeSet::new();
            events.retain(|event| {
                if event.moon {
                    return true;
                }
                let kind = usize::from(event.tone == Tone::Tests);
                let day = event.at.with_timezone(&offset).date_naive();
                let kept = left[kind] > 0 && shown.insert((day, kind));
                if kept {
                    left[kind] -= 1;
                }
                kept
            });
            events.sort_by_key(|event| event.at);
            Month {
                month: format!("{year:04}-{month:02}"),
                days: events
                    .into_iter()
                    .map(|event| DayAhead {
                        date: event
                            .at
                            .with_timezone(&offset)
                            .format("%Y-%m-%d")
                            .to_string(),
                        tone: event.tone,
                        title: event.title,
                        text: event.text,
                    })
                    .collect(),
            }
        })
        .collect()
}
/// Every time a planet of the sky is exactly at an angle to a point.
fn passes(texts: &'static Texts, bond: &Composite, path: &Path) -> Vec<Event> {
    let mut out = Vec::new();
    for (mover, counts) in MOVERS {
        let (Some(planet), Some(by_point)) = (index(mover), texts.ahead.get(mover)) else {
            continue;
        };
        for (name, weight) in POINTS {
            let (Some(point), Some(ways)) = (bond.point(name), by_point.get(name)) else {
                continue;
            };
            for (degrees, aspect, hard, angle) in ANGLES {
                let hard = hard || (degrees == 0. && presses(mover));
                let off = |place: f64| wrap(place - point - degrees);
                for (from, to) in path.days() {
                    let (a, b) = (off(from.place(planet)), off(to.place(planet)));
                    // Passed between the two noons, and not on the far side
                    // of the circle.
                    if (a < 0.) == (b < 0.) || (a - b).abs() > 20. {
                        continue;
                    }
                    let Some(at) = between(from.at, to.at, a / (a - b)) else {
                        continue;
                    };
                    out.push(Event {
                        at,
                        weight: counts * weight * angle,
                        moon: false,
                        tone: if hard { Tone::Tests } else { Tone::Flows },
                        title: format!("{mover} {aspect} composite {name}"),
                        text: if hard { &ways.hard } else { &ways.easy },
                    });
                }
            }
        }
    }
    out
}
/// The new and full Moons that fall on the bond's Sun, Moon or Venus.
fn moons(texts: &'static Texts, bond: &Composite, path: &Path) -> Vec<Event> {
    let mut out = Vec::new();
    let (Some(sun), Some(moon)) = (index("Sun"), index("Moon")) else {
        return out;
    };
    for (kind, title, across) in [("new", "New Moon", 0.), ("full", "Full Moon", 180.)] {
        let Some(by_point) = texts.moons.get(kind) else {
            continue;
        };
        let off = |place: &Noon| wrap(place.place(moon) - place.place(sun) - across);
        for (from, to) in path.days() {
            let (a, b) = (off(&from), off(&to));
            if a >= 0. || b < 0. || b - a > 20. {
                continue;
            }
            let part = a / (a - b);
            let place = norm(from.place(moon) + wrap(to.place(moon) - from.place(moon)) * part);
            let nearest = ["Sun", "Moon", "Venus"]
                .into_iter()
                .filter_map(|name| Some((name, apart(place, bond.point(name)?))))
                .filter(|(_, orb)| *orb <= MOON_ORB)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let (Some((name, _)), Some(at)) = (nearest, between(from.at, to.at, part)) else {
                continue;
            };
            let Some(text) = by_point.get(name) else {
                continue;
            };
            out.push(Event {
                at,
                weight: 100.,
                moon: true,
                tone: if kind == "new" {
                    Tone::Flows
                } else {
                    Tone::Mixed
                },
                title: format!("{title} on composite {name}"),
                text,
            });
        }
    }
    out
}
/// The moment `part` of the way between two.
fn between(from: i64, to: i64, part: f64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp_millis(from + ((to - from) as f64 * part).round() as i64)
}

#[cfg(test)]
mod tests;
