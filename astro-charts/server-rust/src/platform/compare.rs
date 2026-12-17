//! Two people's charts compared: for anyone who brings both births, and for
//! whoever opens a member's link and brings their own.
//!
//! The contacts between the two charts, how each counts and the score are the
//! ones friends see (the social service's `synastry` package, held equal by
//! the test of recorded readings). On top of them this reads six parts of a
//! relationship, each from the contacts that speak of it, and what the sky
//! touches in both charts now. The texts are written for Astradia and nothing
//! is made up when a comparison is read.
//!
//! A member's link carries a random code. Behind it is the member's chart:
//! the visitor sees how the two meet, never the birth it was read from, and
//! never by how many degrees a contact is exact, which would give the places
//! of the planets away. Nothing about a visitor is stored.
use super::{Error, Platform, Result, User, charts::date, dayline, refused, signals};
use crate::{ephemeris as eph, security::strict};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, FixedOffset, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;

mod depth;

pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/compare", post(two_births))
        .route("/api/compare/depth", post(depth_of_two))
        .route("/api/compare/friends/{id}/depth", post(depth_with_friend))
        .route(
            "/api/compare/link",
            get(link).post(make_link).delete(end_link),
        )
        .route("/api/compare/with/{code}", get(whose))
        .route("/api/compare/with/{code}/reading", post(with_member))
}

/// A member's link: whose chart is behind a code, and how often it was read.
pub(super) const TABLE: &str = "CREATE TABLE IF NOT EXISTS compare_links (
 user_id VARCHAR(64) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
 code BYTEA NOT NULL UNIQUE,
 read_count INTEGER NOT NULL DEFAULT 0,
 created_at TIMESTAMPTZ NOT NULL DEFAULT now()
)";

// ── The contacts ────────────────────────────────────────────────────────────

/// How a contact, or a part of a relationship, stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Tone {
    Flows,
    Tests,
    Mixed,
    Quiet,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Harmony {
    Easy,
    Hard,
    Blend,
}
/// An angle between two charts: its name, degrees, how far from exact it
/// still counts, and what it does.
const ASPECTS: [(&str, f64, f64, Harmony); 5] = [
    ("conjunction", 0., 6., Harmony::Blend),
    ("sextile", 60., 4., Harmony::Easy),
    ("square", 90., 5., Harmony::Hard),
    ("trine", 120., 5., Harmony::Easy),
    ("opposition", 180., 5., Harmony::Hard),
];
/// What two planets mean together, and how much that counts. Keyed in
/// `eph::PLANETS`' order.
struct Pair {
    of: (&'static str, &'static str),
    weight: f64,
    core: &'static str,
    easy: &'static str,
    hard: &'static str,
}
const fn pair(
    a: &'static str,
    b: &'static str,
    weight: f64,
    core: &'static str,
    easy: &'static str,
    hard: &'static str,
) -> Pair {
    Pair {
        of: (a, b),
        weight,
        core,
        easy,
        hard,
    }
}
const PAIRS: [Pair; 18] = [
    pair(
        "Sun",
        "Moon",
        10.,
        "The classic marriage contact. One person’s identity and the other’s feelings belong together.",
        "You support each other naturally.",
        "What one wants and what the other feels often differ, so take turns at deciding.",
    ),
    pair(
        "Sun",
        "Sun",
        6.,
        "Your identities are in direct contact.",
        "Your goals support each other.",
        "Both of you want to lead, so expect some rivalry.",
    ),
    pair(
        "Moon",
        "Moon",
        7.,
        "Your emotions are directly connected.",
        "You need similar things and feel comfortable together.",
        "Your moods clash, and one bad day can cause another.",
    ),
    pair(
        "Venus",
        "Mars",
        9.,
        "The main contact for physical attraction.",
        "You want each other in compatible ways.",
        "The attraction is strong and comes with friction.",
    ),
    pair(
        "Venus",
        "Venus",
        5.,
        "Your tastes and your ways of loving are connected.",
        "You like the same things and show love in the same way.",
        "You show love in different ways and have to learn each other’s.",
    ),
    pair(
        "Sun",
        "Venus",
        7.,
        "One of you finds the other beautiful and lovable.",
        "You like each other and enjoy being together.",
        "The admiration can turn into pressure to please.",
    ),
    pair(
        "Moon",
        "Venus",
        7.,
        "A contact of tenderness and care.",
        "It is one of the best contacts for living together.",
        "You care in different ways, so the comfort offered is not always the comfort needed.",
    ),
    pair(
        "Sun",
        "Saturn",
        8.,
        "A contact of commitment, common in long relationships.",
        "It brings loyalty and stability.",
        "It can feel like criticism or like a duty.",
    ),
    pair(
        "Moon",
        "Saturn",
        8.,
        "A serious emotional connection that lasts.",
        "You can depend on each other.",
        "One can feel judged and the other burdened.",
    ),
    pair(
        "Venus",
        "Saturn",
        7.,
        "Love with commitment.",
        "It grows slowly and lasts.",
        "Affection is held back at times, so say what you need.",
    ),
    pair(
        "Mars",
        "Saturn",
        6.,
        "One person’s drive meets the other’s discipline.",
        "You work well together on long tasks.",
        "One pushes while the other slows down, so divide the work clearly.",
    ),
    pair(
        "Mars",
        "Mars",
        6.,
        "Your energy and drive are directly connected.",
        "You act in the same direction and at the same pace.",
        "You compete and argue easily.",
    ),
    pair(
        "Sun",
        "Jupiter",
        6.,
        "One of you brings the other luck and confidence.",
        "You help each other grow.",
        "You promise and expect too much.",
    ),
    pair(
        "Moon",
        "Jupiter",
        5.,
        "A contact of emotional warmth and generosity.",
        "You lift each other’s mood.",
        "You comfort each other with too much of everything.",
    ),
    pair(
        "Sun",
        "Mars",
        6.,
        "One of you gives the other energy.",
        "You motivate each other and get things done.",
        "You provoke each other, and arguments start fast.",
    ),
    pair(
        "Moon",
        "Mars",
        6.,
        "What one does sets off what the other feels.",
        "You protect each other and react quickly.",
        "Tempers rise fast, so calm down before you talk.",
    ),
    pair(
        "Mercury",
        "Mercury",
        4.,
        "Your minds are directly connected.",
        "You think alike and understand each other quickly.",
        "You think differently and misunderstand each other at times.",
    ),
    pair(
        "Sun",
        "Mercury",
        4.,
        "One of you understands the other and can put it into words.",
        "You talk easily.",
        "You often have to explain yourselves.",
    ),
];
/// How kind each planet is, in `eph::PLANETS`' order.
const NATURE: [f64; 10] = [1., 1., 0.6, 1.4, -0.6, 1.4, -0.8, -0.4, -0.3, -0.4];

/// What a slow planet adds to whatever it touches.
fn note(planet: &str) -> Option<&'static str> {
    Some(match planet {
        "Uranus" => "It brings excitement and a need for freedom.",
        "Neptune" => "It brings empathy and idealism, so keep a realistic view.",
        "Pluto" => "It brings intensity and depth, and questions of power.",
        "Jupiter" => "It brings generosity and growth.",
        "Saturn" => "It brings stability and responsibility.",
        _ => return None,
    })
}

/// A chart as it is compared: where each planet is, by its place in
/// `eph::PLANETS`. `None` for one that is not known.
type Places = [Option<f64>; 10];

/// One contact between the two charts.
#[derive(Clone, Copy, Debug)]
struct Contact {
    /// Indices into `eph::PLANETS`: of the first chart, and of the second.
    a: usize,
    b: usize,
    /// Index into `ASPECTS`.
    aspect: usize,
    orb: f64,
    score: f64,
    /// How it counts in a part of the relationship: its sign, and how close
    /// to exact it is.
    pull: f64,
}
impl Contact {
    fn harmony(&self) -> Harmony {
        ASPECTS[self.aspect].3
    }
    fn pair(&self) -> Option<&'static Pair> {
        let (low, high) = (self.a.min(self.b), self.a.max(self.b));
        let of = (eph::PLANETS[low], eph::PLANETS[high]);
        PAIRS.iter().find(|pair| pair.of == of)
    }
    fn tone(&self) -> Tone {
        match self.score {
            score if score > 0. => Tone::Flows,
            score if score < 0. => Tone::Tests,
            _ => Tone::Mixed,
        }
    }
    /// What the two planets mean together, then what the angle does with it.
    fn meaning(&self) -> String {
        if let Some(pair) = self.pair() {
            return match self.harmony() {
                Harmony::Easy => format!("{} {}", pair.core, pair.easy),
                Harmony::Hard => format!("{} {}", pair.core, pair.hard),
                Harmony::Blend => pair.core.to_owned(),
            };
        }
        let (a, b) = (eph::PLANETS[self.a], eph::PLANETS[self.b]);
        let what = note(a)
            .or_else(|| note(b))
            .unwrap_or("A minor contact in the background.");
        let angle = match self.harmony() {
            Harmony::Blend => "The conjunction makes it a constant theme.",
            Harmony::Easy => "The angle is easy, so it helps more than it disturbs.",
            Harmony::Hard => "The angle is hard, so it shows most under stress.",
        };
        format!("{what} {angle}")
    }
    /// "Your Sun trine their Moon".
    fn words(&self) -> String {
        format!(
            "your {} {} their {}",
            eph::PLANETS[self.a],
            ASPECTS[self.aspect].0,
            eph::PLANETS[self.b]
        )
    }
}

/// How far apart two places are. Written as the social service writes it, so
/// that both round alike.
fn apart(a: f64, b: f64) -> f64 {
    let distance = (eph::norm(a) - eph::norm(b)).abs();
    if distance > 180. {
        360. - distance
    } else {
        distance
    }
}

/// How two places, one in each of two charts, stand to each other, as a
/// comparison counts it: the angle's name, and how close to exact it is, from
/// just above nothing at its edge to one.
pub(super) fn standing(a: f64, b: f64) -> Option<(&'static str, f64)> {
    let distance = apart(a, b);
    ASPECTS.iter().find_map(|aspect| {
        let orb = (distance - aspect.1).abs();
        (orb <= aspect.2).then_some((aspect.0, 1. - orb / (aspect.2 + 1.)))
    })
}

/// Every contact between two charts, the ones that count most first, and the
/// score they come to.
fn contacts(mine: &Places, theirs: &Places) -> (Vec<Contact>, i32) {
    let mut found = Vec::new();
    let (mut raw, mut weights) = (0., 0.);
    for (a, at) in mine.iter().enumerate() {
        for (b, bt) in theirs.iter().enumerate() {
            let (Some(at), Some(bt)) = (at, bt) else {
                continue;
            };
            let distance = apart(*at, *bt);
            let Some((aspect, orb)) = ASPECTS.iter().enumerate().find_map(|(i, aspect)| {
                let orb = (distance - aspect.1).abs();
                (orb <= aspect.2).then_some((i, orb))
            }) else {
                continue;
            };
            let mut contact = Contact {
                a,
                b,
                aspect,
                orb: (orb * 10.).round() / 10.,
                score: 0.,
                pull: 0.,
            };
            let tight = 1. - orb / (ASPECTS[aspect].2 + 1.);
            let weight = contact.pair().map_or_else(
                || ((NATURE[a].abs() + NATURE[b].abs()) * 2.).round(),
                |pair| pair.weight,
            );
            let nature = f64::midpoint(NATURE[a], NATURE[b]);
            let sign = match contact.harmony() {
                Harmony::Easy => 1.,
                Harmony::Hard if nature > 0.8 => 0.3,
                Harmony::Hard => -1.,
                Harmony::Blend if nature >= 0. => 1.,
                Harmony::Blend => -0.6,
            };
            contact.score = (weight * sign * tight * 10.).round() / 10.;
            contact.pull = sign * tight;
            raw += contact.score;
            weights += weight * tight;
            found.push(contact);
        }
    }
    found.sort_by(|a, b| b.score.abs().total_cmp(&a.score.abs()));
    let score = if weights > 0. {
        (raw / weights * 100.).round().clamp(-100., 100.)
    } else {
        0.
    };
    (found, score as i32)
}

fn label(score: i32) -> &'static str {
    match score {
        55.. => "Kindred charts",
        25.. => "Complementary",
        -10.. => "Mixed, workable",
        -40.. => "Challenging",
        _ => "Crucible",
    }
}

// ── The parts of a relationship ─────────────────────────────────────────────

/// A part of a relationship: the pairs of planets that speak of it, and what
/// it is when they flow, test, do both, or say nothing.
struct Part {
    name: &'static str,
    pairs: &'static [(&'static str, &'static str)],
    flows: &'static str,
    tests: &'static str,
    mixed: &'static str,
    quiet: &'static str,
}
const PARTS: [Part; 6] = [
    Part {
        name: "Attraction",
        pairs: &[
            ("Venus", "Mars"),
            ("Venus", "Venus"),
            ("Sun", "Venus"),
            ("Venus", "Uranus"),
            ("Venus", "Pluto"),
        ],
        flows: "The attraction is easy and mutual.",
        tests: "The attraction is strong and comes with tension.",
        mixed: "The attraction comes and goes.",
        quiet: "Attraction is not the main theme between your charts.",
    },
    Part {
        name: "Feelings",
        pairs: &[
            ("Sun", "Moon"),
            ("Moon", "Moon"),
            ("Moon", "Venus"),
            ("Moon", "Jupiter"),
            ("Moon", "Neptune"),
        ],
        flows: "You feel emotionally safe with each other.",
        tests: "Your emotional needs clash, so talk about them early.",
        mixed: "You understand each other’s feelings on some days and miss them on others.",
        quiet: "Your emotions affect each other little, so ask instead of guessing.",
    },
    Part {
        name: "Talk",
        pairs: &[
            ("Sun", "Mercury"),
            ("Moon", "Mercury"),
            ("Mercury", "Mercury"),
            ("Mercury", "Venus"),
            ("Mercury", "Jupiter"),
        ],
        flows: "Communication is easy.",
        tests: "Misunderstandings are common, so check what the other means.",
        mixed: "You talk well about some subjects and badly about others.",
        quiet: "Conversation does not start by itself and needs some effort.",
    },
    Part {
        name: "Staying power",
        pairs: &[
            ("Sun", "Saturn"),
            ("Moon", "Saturn"),
            ("Mercury", "Saturn"),
            ("Venus", "Saturn"),
            ("Sun", "Sun"),
        ],
        flows: "Your charts support a lasting commitment.",
        tests: "There is a sense of duty that can feel heavy.",
        mixed: "It can last if both of you work on it.",
        quiet: "There are few ties of duty, so you stay because you want to.",
    },
    Part {
        name: "Growth",
        pairs: &[
            ("Sun", "Jupiter"),
            ("Venus", "Jupiter"),
            ("Mars", "Jupiter"),
            ("Jupiter", "Jupiter"),
            ("Jupiter", "Saturn"),
        ],
        flows: "You help each other grow.",
        tests: "You encourage each other too much at times.",
        mixed: "You support each other, sometimes without enough caution.",
        quiet: "You neither push nor limit each other.",
    },
    Part {
        name: "Fire",
        pairs: &[
            ("Sun", "Mars"),
            ("Moon", "Mars"),
            ("Mercury", "Mars"),
            ("Mars", "Mars"),
            ("Mars", "Saturn"),
            ("Mars", "Pluto"),
        ],
        flows: "You give each other energy and get things done.",
        tests: "You get into conflict easily.",
        mixed: "The energy between you is mostly useful and sometimes irritating.",
        quiet: "There is little conflict between you, and little push.",
    },
];
/// How much the contacts of a part must come to before it flows or tests.
const DECIDES: f64 = 0.35;

impl Part {
    /// Whether a contact is of a pair that speaks of this part.
    fn speaks_of(&self, contact: &Contact) -> bool {
        let (low, high) = (contact.a.min(contact.b), contact.a.max(contact.b));
        self.pairs
            .contains(&(eph::PLANETS[low], eph::PLANETS[high]))
    }
    fn stands(&self, found: &[Contact]) -> Tone {
        let mut pull = 0.;
        let mut any = false;
        for contact in found {
            if self.speaks_of(contact) {
                any = true;
                pull += contact.pull;
            }
        }
        match pull {
            _ if !any => Tone::Quiet,
            pull if pull > DECIDES => Tone::Flows,
            pull if pull < -DECIDES => Tone::Tests,
            _ => Tone::Mixed,
        }
    }
    fn text(&self, tone: Tone) -> &'static str {
        match tone {
            Tone::Flows => self.flows,
            Tone::Tests => self.tests,
            Tone::Mixed => self.mixed,
            Tone::Quiet => self.quiet,
        }
    }
}

// ── The sky over both ───────────────────────────────────────────────────────

/// The planets that are read over both charts, the slow ones first.
const MOVERS: [&str; 5] = ["Jupiter", "Saturn", "Mars", "Venus", "Sun"];
/// How far from exact a planet of the sky still touches a chart.
const TOUCH: f64 = 3.;

/// What the sky touches in both charts at once.
fn together(mine: &Places, theirs: &Places, sky: &[f64; 10]) -> Vec<String> {
    let touched = |places: &Places, at: f64| {
        places.iter().flatten().any(|place| {
            let distance = apart(at, *place);
            ASPECTS
                .iter()
                .any(|aspect| (distance - aspect.1).abs() <= TOUCH.min(aspect.2))
        })
    };
    let mut out = Vec::new();
    for mover in MOVERS {
        let Some(at) = eph::PLANETS
            .iter()
            .position(|planet| *planet == mover)
            .and_then(|i| sky.get(i))
        else {
            continue;
        };
        if !touched(mine, *at) || !touched(theirs, *at) {
            continue;
        }
        out.push(match mover {
            "Saturn" => "Saturn touches both of your charts now. It is a demanding time for both, so be patient with each other.".to_owned(),
            "Mars" => "Mars touches both of your charts now. Both of you are more irritable than usual.".to_owned(),
            "Sun" => "The Sun touches both of your charts now. It is a good time to be seen together.".to_owned(),
            mover => format!("{mover} touches both of your charts now. It is a good time to make plans together."),
        });
    }
    out
}

// ── The answer ──────────────────────────────────────────────────────────────

#[derive(Debug, PartialEq, Serialize)]
struct PartOut {
    name: &'static str,
    tone: Tone,
    text: &'static str,
}
#[derive(Debug, PartialEq, Serialize)]
struct ContactOut {
    mine: &'static str,
    theirs: &'static str,
    aspect: &'static str,
    tone: Tone,
    /// By how many degrees it is not exact. Left out where the other chart is
    /// behind a link.
    #[serde(skip_serializing_if = "Option::is_none")]
    orb: Option<f64>,
    meaning: String,
}
#[derive(Debug, PartialEq, Serialize)]
struct Reading {
    success: bool,
    score: i32,
    label: &'static str,
    /// The contact that counts most, in a sentence or two.
    summary: String,
    parts: Vec<PartOut>,
    contacts: Vec<ContactOut>,
    together: Vec<String>,
}
/// How many contacts are listed.
const LISTED: usize = 14;

fn read(mine: &Places, theirs: &Places, sky: &[f64; 10], orbs: bool) -> Reading {
    let (found, score) = contacts(mine, theirs);
    let summary = found.first().map_or_else(
        || "There are few close contacts between the two charts. You leave each other a lot of freedom.".to_owned(),
        |top| format!("The strongest contact: {}. {}", top.words(), top.meaning()),
    );
    Reading {
        success: true,
        score,
        label: label(score),
        summary,
        parts: PARTS
            .iter()
            .map(|part| {
                let tone = part.stands(&found);
                PartOut {
                    name: part.name,
                    tone,
                    text: part.text(tone),
                }
            })
            .collect(),
        contacts: found
            .iter()
            .take(LISTED)
            .map(|contact| ContactOut {
                mine: eph::PLANETS[contact.a],
                theirs: eph::PLANETS[contact.b],
                aspect: ASPECTS[contact.aspect].0,
                tone: contact.tone(),
                orb: orbs.then_some(contact.orb),
                meaning: contact.meaning(),
            })
            .collect(),
        together: together(mine, theirs, sky),
    }
}

/// A birth as it is compared.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Birth {
    /// The moment of birth, as the natal chart takes it.
    birth_date: String,
    latitude: f64,
    longitude: f64,
    /// Whether the hour is known. Without it the Moon, which passes half a
    /// sign in a day, is left out.
    #[serde(default = "known")]
    hour_known: bool,
}
fn known() -> bool {
    true
}
/// A birth whose fields have been checked.
#[derive(Clone, Copy)]
pub(super) struct Born {
    at: DateTime<Utc>,
    pub(super) latitude: f64,
    pub(super) longitude: f64,
    pub(super) hour_known: bool,
}
impl Birth {
    fn checked(&self) -> Result<Born> {
        if !(-90.0..=90.).contains(&self.latitude) || !(-180.0..=180.).contains(&self.longitude) {
            return Err(Error::Invalid);
        }
        Ok(Born {
            at: date(&self.birth_date)?,
            latitude: self.latitude,
            longitude: self.longitude,
            hour_known: self.hour_known,
        })
    }
}
impl Born {
    /// The chart. Asks the astronomy service.
    pub(super) fn chart(self) -> Result<eph::Chart> {
        eph::charting(|| eph::chart(self.at, self.latitude, self.longitude))
            .map_err(|_| Error::Unavailable)
    }
    /// Where the planets were.
    fn places(self) -> Result<Places> {
        Ok(self.person()?.places)
    }
    /// The planets, and the houses if the hour is known.
    fn person(self) -> Result<depth::Person> {
        let chart = self.chart()?;
        let mut places = eph::PLANETS.map(|planet| Some(chart.longitude(planet)));
        if !self.hour_known {
            places[dayline::MOON] = None;
        }
        let frame = self
            .hour_known
            .then_some((chart.ascendant, chart.house_cusps));
        Ok(depth::Person { places, frame })
    }
}
/// The birth a member has saved.
pub(super) fn saved(account: &User) -> Option<Born> {
    let (at, latitude, longitude) = signals::parse_birth(account)?;
    Some(Born {
        at,
        latitude,
        longitude,
        hour_known: !account.text("birth_time").is_empty(),
    })
}

/// Compares two births, on a blocking thread behind the CPU gate.
async fn compared(s: &Platform, mine: Born, theirs: Born, orbs: bool) -> Result<Reading> {
    let now = Utc::now();
    let permit = s.core.cpu_permit().await.ok_or(Error::RateLimited)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let sky = dayline::sky_at(now)?;
        Ok(read(&mine.places()?, &theirs.places()?, &sky, orbs))
    })
    .await
    .map_err(|_| Error::Unavailable)?
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Two {
    mine: Birth,
    theirs: Birth,
}
/// Two births someone has brought. Nothing of either is stored.
async fn two_births(
    State(s): State<Platform>,
    strict::Json(two): strict::Json<Two>,
) -> Result<Json<Reading>> {
    let (mine, theirs) = (two.mine.checked()?, two.theirs.checked()?);
    compared(&s, mine, theirs, true).await.map(Json)
}

// ── In depth ────────────────────────────────────────────────────────────────

/// How many readings in depth one member may ask for in a minute.
const DEPTHS_PER_MINUTE: u32 = 10;
/// Reads two births in depth, on a blocking thread behind the CPU gate.
async fn in_depth(s: &Platform, mine: Born, theirs: Born, minutes: i32) -> Result<depth::Depth> {
    let offset = (-14 * 60..=14 * 60)
        .contains(&minutes)
        .then(|| FixedOffset::east_opt(minutes * 60))
        .flatten()
        .ok_or(Error::Invalid)?;
    let now = Utc::now();
    let permit = s.core.cpu_permit().await.ok_or(Error::RateLimited)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let path = depth::Path::from(now)?;
        depth::read(&mine.person()?, &theirs.person()?, &path, now, offset)
    })
    .await
    .map_err(|_| Error::Unavailable)?
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TwoInDepth {
    mine: Birth,
    theirs: Birth,
    /// How many minutes the reader's clock is ahead of UTC: whose day a date
    /// of the months ahead is.
    #[serde(default)]
    offset: i32,
}
/// Two births a member with Pro has brought, in depth. Nothing is stored.
async fn depth_of_two(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(two): strict::Json<TwoInDepth>,
) -> Result<Json<depth::Depth>> {
    let id = s.user_id(&h)?;
    let (mine, theirs) = (two.mine.checked()?, two.theirs.checked()?);
    s.core
        .auth
        .scoped_quota("compare-depth", &id, DEPTHS_PER_MINUTE)?;
    in_depth(&s, mine, theirs, two.offset).await.map(Json)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FriendInDepth {
    #[serde(default)]
    offset: i32,
}
/// A member's chart and a friend's, in depth. Both have said yes to comparing
/// their charts, as the social service keeps it: to be friends is not enough.
/// Read from the births both have saved, of which nothing is answered.
async fn depth_with_friend(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(friend): Path<String>,
    strict::Json(asked): strict::Json<FriendInDepth>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    s.core
        .auth
        .scoped_quota("compare-depth", &id, DEPTHS_PER_MINUTE)?;
    let Some(births) = agreed(&s, &id, &friend).await? else {
        return Ok(refused(
            StatusCode::FORBIDDEN,
            "SYNASTRY_NOT_GRANTED",
            "Comparing your charts needs both of you to accept first.",
        ));
    };
    let birth = |of: &str| saved(births.iter().find(|user| user.id() == of)?);
    let Some((mine, theirs)) = birth(&id).zip(birth(&friend)) else {
        return Ok(refused(
            StatusCode::BAD_REQUEST,
            "NO_BIRTH_DATA",
            "Both of you need your birth details saved.",
        ));
    };
    let reading = in_depth(&s, mine, theirs, asked.offset).await?;
    Ok(Json(reading).into_response())
}
/// The births of two members who are friends and have both said yes to
/// comparing their charts, and of two who have not, nothing. The same two rows
/// decide it as for the social service's own comparison (`SynastryPair`). One
/// statement asks and reads, so no birth leaves the database without the yes,
/// and nothing else of either account does at all.
async fn agreed(s: &Platform, one: &str, other: &str) -> Result<Option<Vec<User>>> {
    let births: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id',u.id,'birth_date',u.birth_date,'birth_time',u.birth_time,'birth_latitude',u.birth_latitude,'birth_longitude',u.birth_longitude,'birth_timezone_offset',u.birth_timezone_offset) FROM users u WHERE u.id IN ($1,$2) AND EXISTS (SELECT 1 FROM friendships f WHERE ((f.requester_id=$1 AND f.addressee_id=$2) OR (f.requester_id=$2 AND f.addressee_id=$1)) AND f.status='accepted') AND EXISTS (SELECT 1 FROM synastry_consents c WHERE c.user_lo=LEAST($1::varchar,$2::varchar) AND c.user_hi=GREATEST($1::varchar,$2::varchar) AND c.status='accepted')",
    )
    .bind(one)
    .bind(other)
    .fetch_all(&s.db.pool)
    .await?;
    Ok((!births.is_empty()).then(|| births.into_iter().map(|data| User { data }).collect()))
}

// ── A member's link ─────────────────────────────────────────────────────────

/// The letters a code is written in: no two that are read as one another.
const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
/// How long a code is: 50 random bits.
const CODE: usize = 10;
/// How often one link may be read in a minute. A reading says little about
/// the chart behind it; thousands of them with made-up births would say more.
const READINGS_PER_MINUTE: u32 = 12;
/// How often a member may make or end their link in a minute.
const CHANGES_PER_MINUTE: u32 = 5;

/// A new code. The bytes come from the system's own generator.
fn new_code() -> String {
    uuid::Uuid::new_v4()
        .into_bytes()
        .iter()
        // Two of a random UUID's bytes carry its version and variant.
        .enumerate()
        .filter(|(i, _)| !matches!(i, 6 | 8))
        .map(|(_, byte)| char::from(LETTERS[usize::from(byte % 32)]))
        .take(CODE)
        .collect()
}
/// Whether a path's last part can be a code at all.
pub(super) fn is_code(text: &str) -> bool {
    text.len() == CODE && text.bytes().all(|b| LETTERS.contains(&b))
}

/// Whose link a code is: the member, and the nick they chose.
pub(super) async fn owner(s: &Platform, code: &str) -> Result<Option<(String, String)>> {
    if !is_code(code) {
        return Ok(None);
    }
    let row = sqlx::query(
        "SELECT l.user_id, u.nick FROM compare_links l JOIN users u ON u.id=l.user_id WHERE l.code=$1 AND u.nick IS NOT NULL",
    )
    .bind(code.as_bytes())
    .fetch_optional(&s.db.pool)
    .await?;
    row.map(|row| Ok((row.try_get("user_id")?, row.try_get("nick")?)))
        .transpose()
}

/// The member's own link, if they have made one.
async fn link(State(s): State<Platform>, h: HeaderMap) -> Result<Json<serde_json::Value>> {
    let id = s.user_id(&h)?;
    let row = sqlx::query("SELECT code, read_count FROM compare_links WHERE user_id=$1")
        .bind(&id)
        .fetch_optional(&s.db.pool)
        .await?;
    let (code, read) = match row {
        Some(row) => {
            let code: Vec<u8> = row.try_get("code")?;
            let read: i32 = row.try_get("read_count")?;
            (
                Some(String::from_utf8(code).map_err(|_| Error::Unavailable)?),
                read,
            )
        }
        None => (None, 0),
    };
    Ok(Json(json!({"success": true, "code": code, "read": read})))
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Make {
    /// Ends the link there is, for a new one nobody has yet.
    #[serde(default)]
    renew: bool,
}
/// Makes the member's link, or answers the one there is.
async fn make_link(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(make): strict::Json<Make>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    s.core
        .auth
        .scoped_quota("compare-link", &id, CHANGES_PER_MINUTE)?;
    let account: User = s.db.user(&id).await?.ok_or(Error::Unauthorized)?;
    if account.text("birth_date").is_empty() {
        return Ok(refused(
            StatusCode::CONFLICT,
            "BIRTH_NEEDED",
            "Save your birth details first. Your link compares with your chart.",
        ));
    }
    let nick: Option<String> = sqlx::query_scalar("SELECT nick FROM users WHERE id=$1")
        .bind(&id)
        .fetch_one(&s.db.pool)
        .await?;
    if nick.is_none() {
        return Ok(refused(
            StatusCode::CONFLICT,
            "NICK_NEEDED",
            "Choose your nick first. It is the name your link shows.",
        ));
    }
    let change = if make.renew {
        "DO UPDATE SET code=EXCLUDED.code, read_count=0, created_at=now()"
    } else {
        "DO UPDATE SET code=compare_links.code"
    };
    let row = sqlx::query(&format!(
        "INSERT INTO compare_links(user_id, code) VALUES($1,$2) ON CONFLICT (user_id) {change} RETURNING code, read_count"
    ))
    .bind(&id)
    .bind(new_code().as_bytes())
    .fetch_one(&s.db.pool)
    .await?;
    let code: Vec<u8> = row.try_get("code")?;
    let read: i32 = row.try_get("read_count")?;
    let code = String::from_utf8(code).map_err(|_| Error::Unavailable)?;
    Ok(Json(json!({"success": true, "code": code, "read": read})).into_response())
}

/// Ends the member's link: whoever still has it finds nothing behind it.
async fn end_link(State(s): State<Platform>, h: HeaderMap) -> Result<Json<serde_json::Value>> {
    let id = s.user_id(&h)?;
    s.core
        .auth
        .scoped_quota("compare-link", &id, CHANGES_PER_MINUTE)?;
    sqlx::query("DELETE FROM compare_links WHERE user_id=$1")
        .bind(&id)
        .execute(&s.db.pool)
        .await?;
    Ok(Json(json!({"success": true})))
}

/// Who a link compares with: their nick, and nothing else of theirs.
async fn whose(
    State(s): State<Platform>,
    Path(code): Path<String>,
) -> Result<Json<serde_json::Value>> {
    let (_, nick) = owner(&s, &code).await?.ok_or(Error::NotFound)?;
    Ok(Json(json!({"success": true, "nick": nick})))
}

/// A visitor's birth, read with the chart behind a link. Nothing of the
/// visitor's is stored but that the link was read once more.
async fn with_member(
    State(s): State<Platform>,
    Path(code): Path<String>,
    strict::Json(birth): strict::Json<Birth>,
) -> Result<Json<serde_json::Value>> {
    let visitor = birth.checked()?;
    let (id, nick) = owner(&s, &code).await?.ok_or(Error::NotFound)?;
    s.core
        .auth
        .scoped_quota("compare-reading", &code, READINGS_PER_MINUTE)?;
    let account = s.db.user(&id).await?.ok_or(Error::NotFound)?;
    let member = saved(&account).ok_or(Error::NotFound)?;
    let reading = compared(&s, visitor, member, false).await?;
    // How often a link was read is told to its member and decides nothing.
    let _ = sqlx::query("UPDATE compare_links SET read_count=read_count+1 WHERE code=$1")
        .bind(code.as_bytes())
        .execute(&s.db.pool)
        .await;
    let mut out = serde_json::to_value(reading).map_err(|_| Error::Unavailable)?;
    out["nick"] = nick.into();
    Ok(Json(out))
}

#[cfg(test)]
mod tests;
