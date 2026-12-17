//! The sky of an adventure: the member's own transits, read by the service's
//! one transit calculation and turned into at most three conditions of play.
//!
//! Nothing is counted here. The aspects come from `charts::passing`, the
//! function behind `POST /api/astrology/transits`, fed with the chart of the
//! birth the game was begun with. Whether an aspect helps or asks for care is
//! the product's own reading where it has one, and a rule of the game stated
//! here where it has none. The conditions are rules of a game. They say
//! nothing about the member's day.
use super::rules::Weather;
use crate::{
    ephemeris as eph,
    platform::{charts, dayline, db::User, signals},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
mod composition;
pub(super) use composition::{Arrival, Transit};

/// A reading younger than this is used as it is: the sky is not read again
/// for every visit, and never for a card.
pub(super) const FRESH: i64 = 30 * 60;
/// When the calculation fails, a reading up to this old may still begin an
/// adventure, and the page shows when it was made. Past it nothing is put in
/// its place: a new adventure waits, and saved ones go on under their own.
pub(super) const KEPT: i64 = 6 * 60 * 60;

/// The birth a game was begun with. It is written once and never follows the
/// account's profile afterwards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Birth {
    /// Whose it is. A sealed birth is only ever read for this account.
    pub owner: String,
    pub date: String,
    /// `None` when the hour of birth is not known.
    pub time: Option<String>,
    pub place: String,
    pub latitude: f64,
    pub longitude: f64,
    /// The moment the chart is cast for, in seconds of UTC.
    pub moment: i64,
    /// How the chart is cast, kept so that a later change of method shows.
    pub method: String,
    pub locked_at: i64,
}
/// How a game chart is cast.
const METHOD: &str = "tropical zodiac, the service's ephemeris, noon when the hour is unknown";

impl Birth {
    /// The account's birth as the rest of the service reads it, or `None`
    /// when the account has none that can be read.
    pub(super) fn of(user: &User, now: DateTime<Utc>) -> Option<Self> {
        let (moment, latitude, longitude) = signals::parse_birth(user)?;
        let time = user.text("birth_time");
        Some(Self {
            owner: user.id().to_owned(),
            date: user.text("birth_date").to_owned(),
            time: (!time.is_empty()).then(|| time.to_owned()),
            place: user.text("birth_location").to_owned(),
            latitude,
            longitude,
            moment: moment.timestamp(),
            method: METHOD.to_owned(),
            locked_at: now.timestamp(),
        })
    }
    /// What the page shows of it.
    pub(super) fn view(&self) -> Value {
        json!({"date": self.date, "time": self.time, "place": self.place})
    }
}

/// One aspect from the sky to the birth chart, as the transit service names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Aspect {
    /// Places in `eph::PLANETS`: the planet in the sky, and the one of the chart.
    pub planet: u8,
    pub point: u8,
    /// A place in `charts::TRANSIT_ASPECTS`.
    pub kind: u8,
    /// Hundredths of a degree from exact.
    pub orb: u16,
    pub applying: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Influence {
    pub weather: Weather,
    pub aspect: Aspect,
}
/// The sky an adventure is played under.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Sky {
    /// When it was read, in seconds of UTC.
    pub at: i64,
    /// A fingerprint of the transit service's answer it was taken from.
    pub hash: String,
    pub influences: Vec<Influence>,
    /// Other aspects of that moment, shown and not played.
    pub others: Vec<Aspect>,
    /// This adventure began using a cached reading after a calculation failed.
    /// Older saves predate provenance and retain their original fresh default.
    #[serde(default)]
    pub stale: bool,
    /// Zero is the original weather model. Existing adventures keep it.
    #[serde(default)]
    pub transit_revision: u8,
    #[serde(default)]
    pub transits: Vec<Transit>,
    #[serde(default)]
    pub lunar: Option<Lunar>,
}

/// The same real Sun/Moon geometry already present in the transit rows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Lunar {
    pub phase: String,
    pub angle_hundredths: u16,
    pub illumination: u8,
    pub at: i64,
}
impl Lunar {
    fn from_rows(rows: &[charts::Passing], at: DateTime<Utc>) -> Option<Self> {
        let sun = rows.iter().find(|row| row.planet == "Sun")?.longitude()?;
        let moon = rows.iter().find(|row| row.planet == "Moon")?.longitude()?;
        let geometry =
            std::collections::BTreeMap::from([("Sun".into(), sun), ("Moon".into(), moon)]);
        let phase = crate::display::celestial::moon(&geometry);
        Some(Self {
            phase: phase["phase"].as_str()?.into(),
            angle_hundredths: ((phase["angle"].as_f64()? * 100.).round() as u32 % 36000) as u16,
            illumination: phase["illumination"].as_f64()?.round().clamp(0., 100.) as u8,
            at: at.timestamp(),
        })
    }
}
impl Sky {
    /// New adventures may reinterpret the real aspects in a cached old
    /// snapshot, but never invent an aspect missing from that snapshot.
    pub(super) fn upgrade(mut self) -> Self {
        if self.transit_revision == 0 {
            self.transits = composition::choose(
                self.influences
                    .iter()
                    .map(|i| i.aspect)
                    .chain(self.others.iter().copied()),
            );
            self.transit_revision = 1;
        }
        self
    }
    pub(super) fn active_aspects(&self) -> Vec<Aspect> {
        if self.transit_revision > 0 {
            self.transits
                .iter()
                .filter(|t| t.valid())
                .map(|t| t.aspect)
                .collect()
        } else {
            self.influences.iter().map(|i| i.aspect).collect()
        }
    }
    #[cfg(test)]
    pub(super) fn weather(&self) -> Vec<Weather> {
        self.influences.iter().map(|i| i.weather).collect()
    }
    /// How many of its conditions ask for care, and how many help.
    pub(super) fn leaning(&self) -> (u8, u8) {
        if self.transit_revision > 0 {
            let hard = self.transits.iter().filter(|t| t.challenging()).count() as u8;
            return (hard, self.transits.len() as u8 - hard);
        }
        let hard = self
            .influences
            .iter()
            .filter(|i| !i.weather.helps())
            .count();
        (
            u8::try_from(hard).unwrap_or(u8::MAX),
            u8::try_from(self.influences.len() - hard).unwrap_or(u8::MAX),
        )
    }
}

/// Whether an aspect helps (`Some(true)`), asks for care (`Some(false)`) or
/// is only shown. A trine or sextile helps and a square or opposition asks
/// for care: the game's own mapping, since the transit service names the
/// angle and no more. A conjunction is read as the product already reads it:
/// the day line's rule for a meeting that asks something first, and Venus or
/// Jupiter coming to a point as a help, which is how the day picker counts
/// them. Any other conjunction is shown and changes nothing.
fn lean(planet: &str, kind: &str, point: &str) -> Option<bool> {
    match kind {
        "Trine" | "Sextile" => Some(true),
        "Square" | "Opposition" => Some(false),
        "Conjunction" if dayline::meeting_is_tense(planet, point) => Some(false),
        "Conjunction" if matches!(planet, "Venus" | "Jupiter") => Some(true),
        _ => None,
    }
}
/// The condition a planet in the sky brings: by the planet, and by whether
/// its aspect helps.
fn weather(planet: &str, helps: bool) -> Option<Weather> {
    Some(match (planet, helps) {
        ("Sun" | "Mars", true) => Weather::Vitality,
        ("Jupiter" | "Saturn", true) => Weather::Foundation,
        ("Moon" | "Venus" | "Neptune", true) => Weather::Shelter,
        ("Mercury" | "Uranus" | "Pluto", true) => Weather::Adaptation,
        ("Sun" | "Mars", false) => Weather::Heat,
        ("Jupiter" | "Saturn", false) => Weather::Weight,
        ("Moon" | "Venus" | "Neptune", false) => Weather::Sensitivity,
        ("Mercury" | "Uranus" | "Pluto", false) => Weather::Echo,
        _ => return None,
    })
}

/// At most this many conditions, and at most this many of them hard.
const MOST: usize = 3;
const HARD_MOST: usize = 2;
const OTHERS: usize = 4;

/// Chooses the conditions from the transit service's rows: the tightest
/// aspects first, each kind of condition once, never more than two that ask
/// for care, and none made up when fewer qualify. Without an hour of birth
/// the chart's Moon may stand several degrees from where it is read, so its
/// aspects are left out.
pub(super) fn select(rows: &[charts::Passing], at: DateTime<Utc>, timed: bool) -> Sky {
    let place = |name: &str| {
        eph::PLANETS
            .iter()
            .position(|p| *p == name)
            .and_then(|i| u8::try_from(i).ok())
    };
    let mut found: Vec<(Aspect, Option<Weather>)> = Vec::new();
    for row in rows {
        for a in &row.aspects_to_natal {
            if !timed && a.natal_planet == "Moon" {
                continue;
            }
            let kind = charts::TRANSIT_ASPECTS
                .iter()
                .position(|k| k.0 == a.aspect_type)
                .and_then(|i| u8::try_from(i).ok());
            let (Some(planet), Some(point), Some(kind)) =
                (place(row.planet), place(a.natal_planet), kind)
            else {
                continue;
            };
            let aspect = Aspect {
                planet,
                point,
                kind,
                orb: (a.orb * 100.).round().clamp(0., 60_000.) as u16,
                applying: a.is_applying,
            };
            let brings = lean(row.planet, a.aspect_type, a.natal_planet)
                .and_then(|helps| weather(row.planet, helps));
            found.push((aspect, brings));
        }
    }
    // Tightest first. Equal orbs keep the order of the planets, then of the
    // chart's points, then of the angles, so the same sky always reads alike.
    found.sort_by_key(|(a, _)| (a.orb, a.planet, a.point, a.kind));
    let transits = composition::choose(found.iter().map(|(aspect, _)| *aspect));
    let mut influences: Vec<Influence> = Vec::new();
    let mut others = Vec::new();
    for (aspect, brings) in found {
        let taken = brings.filter(|weather| {
            influences.len() < MOST
                && !influences.iter().any(|i| i.weather == *weather)
                && (weather.helps()
                    || influences.iter().filter(|i| !i.weather.helps()).count() < HARD_MOST)
        });
        match taken {
            Some(weather) => influences.push(Influence { weather, aspect }),
            None if others.len() < OTHERS => others.push(aspect),
            None => {}
        }
    }
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(rows).unwrap_or_default());
    Sky {
        at: at.timestamp(),
        stale: false,
        hash: hex::encode(&hash.finalize()[..16]),
        influences,
        others,
        transit_revision: 1,
        transits,
        lunar: Lunar::from_rows(rows, at),
    }
}

/// Reads the sky of `at` for a locked birth. Blocking: it asks the ephemeris.
pub(super) fn read(birth: &Birth, at: DateTime<Utc>) -> anyhow::Result<Sky> {
    let born = DateTime::from_timestamp(birth.moment, 0)
        .ok_or_else(|| anyhow::anyhow!("birth out of range"))?;
    let natal = eph::chart(born, birth.latitude, birth.longitude)?;
    Ok(select(
        &charts::passing(&natal, at)?,
        at,
        birth.time.is_some(),
    ))
}

impl Weather {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Weather::Vitality => "Vitality",
            Weather::Foundation => "Foundation",
            Weather::Shelter => "Shelter",
            Weather::Adaptation => "Adaptation",
            Weather::Heat => "Heat",
            Weather::Weight => "Weight",
            Weather::Sensitivity => "Sensitivity",
            Weather::Echo => "Echo",
        }
    }
    /// The rule of play, word for word what `rules.rs` does.
    pub(super) const fn rule(self) -> &'static str {
        match self {
            Weather::Vitality => "Your first Strike each round deals 1 more.",
            Weather::Foundation => "Your first Guard each round gives 1 more Block.",
            Weather::Shelter => "Your first Ground each round gives 1 more Block.",
            Weather::Adaptation => "Your first Signature each fight removes 1 Pressure.",
            Weather::Heat => "Your Signature adds 1 Pressure.",
            Weather::Weight => {
                "Your first Strike each round deals 1 less. A Ground clears the next one."
            }
            Weather::Sensitivity => "Losing HP to an enemy adds 1 Pressure, once a round.",
            Weather::Echo => "A Signature right after a Signature turn adds 1 Pressure.",
        }
    }
    /// Factual interactions, without prescribing the player's next move.
    pub(super) const fn response(self) -> &'static str {
        match self {
            Weather::Vitality => "Further Strikes in the same round use their usual damage.",
            Weather::Foundation => "The extra Block shares the normal 18 Block limit.",
            Weather::Shelter => {
                "Ground still costs 1 Energy and removes 2 Pressure before other bonuses."
            }
            Weather::Adaptation => {
                "It removes Pressure after the first Signature and its other effects resolve."
            }
            Weather::Heat => {
                "Ground removes Pressure. All challenging sky effects share a limit of 1 added Pressure per round."
            }
            Weather::Weight => {
                "Ground clears one penalty on a first Strike. Vitality and Weight can cancel each other."
            }
            Weather::Sensitivity => {
                "A fully blocked attack adds no Pressure from Sensitivity. Ground removes Pressure already present."
            }
            Weather::Echo => {
                "A turn without a Signature breaks the sequence. Sky Pressure is limited to 1 per round."
            }
        }
    }
}

impl Aspect {
    /// "Mars is square your natal Moon".
    pub(super) fn source(&self) -> String {
        let planet = eph::PLANETS[usize::from(self.planet) % eph::PLANETS.len()];
        let point = eph::PLANETS[usize::from(self.point) % eph::PLANETS.len()];
        let article = if self.planet <= 1 { "The " } else { "" };
        let stands = match charts::TRANSIT_ASPECTS[usize::from(self.kind) % 5].0 {
            "Conjunction" => "is conjunct",
            "Sextile" => "is sextile",
            "Square" => "is square",
            "Trine" => "is trine",
            _ => "is opposite",
        };
        format!("{article}{planet} {stands} your natal {point}")
    }
    /// "0.42° from exact, closing".
    fn closeness(&self) -> String {
        format!(
            "{}.{:02}° from exact, {}",
            self.orb / 100,
            self.orb % 100,
            if self.applying { "closing" } else { "parting" }
        )
    }
}

/// The sky as the page shows it. `stale` says the reading is older than a
/// fresh one because the sky could not be read just now.
pub(super) fn view(sky: &Sky, stale: bool) -> Value {
    let effects: Vec<Value> = if sky.transit_revision > 0 {
        sky.transits
            .iter()
            .filter(|t| t.valid())
            .map(|transit| {
                json!({
                    "id": transit.id(), "name": transit.name(), "helps": !transit.challenging(),
                    "source": transit.aspect.source(), "orb": transit.aspect.closeness(),
                    "rule": transit.rule(), "response": transit.response(),
                    "domain": transit.domain(), "arrival": transit.word(),
                    "planet": eph::PLANETS[usize::from(transit.aspect.planet)],
                    "natalPoint": eph::PLANETS[usize::from(transit.aspect.point)],
                })
            })
            .collect()
    } else {
        sky.influences
            .iter()
            .map(|i| {
                json!({
                    "id": i.weather,
                    "name": i.weather.name(),
                    "helps": i.weather.helps(),
                    "source": i.aspect.source(),
                    "orb": i.aspect.closeness(),
                    "rule": i.weather.rule(),
                    "response": i.weather.response(),
                })
            })
            .collect()
    };
    let active = sky.active_aspects();
    let others: Vec<String> = sky
        .others
        .iter()
        .filter(|a| {
            !active
                .iter()
                .any(|b| (a.planet, a.point, a.kind) == (b.planet, b.point, b.kind))
        })
        .map(Aspect::source)
        .collect();
    json!({
        "lunar": sky.lunar,
        "at": DateTime::from_timestamp(sky.at, 0).map(|at| at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
        "stale": stale || sky.stale,
        "effects": effects,
        "others": others,
        "channels": super::tree::channel_notes(sky),
        "transitRevision": sky.transit_revision,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_sky_saves_default_fresh_and_fallback_provenance_survives_storage() {
        let old = json!({"at": 100, "hash": "old", "influences": [], "others": []});
        let mut sky: Sky = serde_json::from_value(old).unwrap();
        assert!(!sky.stale);
        sky.stale = true;
        let bytes = rmp_serde::to_vec_named(&sky).unwrap();
        let restored: Sky = rmp_serde::from_slice(&bytes).unwrap();
        assert_eq!(view(&restored, false)["stale"], true);
        assert_eq!(restored.at, 100, "the calculation time is not refreshed");
    }

    #[test]
    fn new_selection_uses_all_three_identities_and_never_invents_cached_aspects() {
        let aspect = |planet, point, kind, orb| Aspect {
            planet,
            point,
            kind,
            orb,
            applying: true,
        };
        let selected = composition::choose([
            aspect(4, 1, 2, 1),
            aspect(4, 6, 2, 2),
            aspect(8, 2, 2, 3),
            aspect(6, 6, 3, 4),
            aspect(255, 0, 0, 0),
            aspect(4, 1, 2, 5),
        ]);
        assert_eq!(selected.len(), 3);
        assert_eq!(selected[0].id(), "transit-4-1-2");
        assert_eq!(
            selected[1].id(),
            "transit-4-6-2",
            "same force and aspect with a different natal target is distinct"
        );
        assert_eq!(
            selected[2].id(),
            "transit-6-6-3",
            "at most two challenging aspects"
        );
        let old: Sky = serde_json::from_value(json!({
            "at": 100, "hash":"locked-real", "influences":[{"weather":"heat","aspect":aspect(4,1,2,1)}],
            "others":[aspect(6,6,3,4)],
        })).unwrap();
        assert_eq!(old.transit_revision, 0);
        assert_eq!(view(&old, false)["effects"][0]["id"], "heat");
        let new = old.clone().upgrade();
        assert_eq!(new.transits.len(), 2);
        assert_eq!((new.at, new.hash.as_str()), (100, "locked-real"));
        assert_eq!(view(&new, false)["effects"][0]["id"], "transit-4-1-2");
        assert_eq!(
            old.transit_revision, 0,
            "saved old adventures were not rewritten"
        );
        let empty: Sky =
            serde_json::from_value(json!({"at":100,"hash":"empty","influences":[],"others":[]}))
                .unwrap();
        assert!(empty.upgrade().transits.is_empty());
    }

    #[test]
    fn every_planet_has_a_distinct_force_and_each_target_names_its_own_domain() {
        let transit = |planet, point| Transit {
            aspect: Aspect {
                planet,
                point,
                kind: 3,
                orb: 1,
                applying: false,
            },
        };
        let forces: std::collections::HashSet<_> =
            (0..10).map(|p| transit(p, 0).cadence()).collect();
        let domains: std::collections::HashSet<_> =
            (0..10).map(|p| transit(0, p).domain()).collect();
        assert_eq!(forces.len(), 10);
        assert_eq!(domains.len(), 10);
        assert!(!transit(1, 0).pulse(2, true, true, true, true, true));
        assert!(!transit(2, 0).pulse(4, true, true, true, true, true));
        assert_eq!(transit(5, 0).magnitude(), 2);
        assert!(!transit(7, 0).pulse(1, true, true, false, true, true));
        assert!(!transit(9, 0).pulse(1, true, true, true, true, false));
    }
}
