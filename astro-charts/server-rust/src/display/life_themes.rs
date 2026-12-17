//! The astro map's lines and line crossings read by area of life, for one
//! natal chart: what each line is good for (travel, living there, love,
//! career, networking, friendship, adventure) and what to watch for on it
//! (accidents, losing money, crises, lost ties, relationship drama, health
//! strain). A symbolic model, not a measured effect: the planet's traditional
//! meaning, weighted by the angle it is on, the house it sits in and the
//! houses it rules at birth, its natal aspects and its sign dignity. Words and
//! weights: ../../data/cartography-themes.json.
use crate::{
    display::{
        calendar::ordinal,
        cartography::{dignity, ruled_houses},
    },
    ephemeris::{self as eph, Chart},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, sync::OnceLock};

/// One area of life a line can help or harm.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Travel,
    Home,
    Love,
    Career,
    Networking,
    Friendship,
    Adventure,
    Accidents,
    MoneyLoss,
    Trauma,
    LosingTies,
    Drama,
    Health,
}

impl Theme {
    pub const ALL: [Theme; 13] = [
        Theme::Travel,
        Theme::Home,
        Theme::Love,
        Theme::Career,
        Theme::Networking,
        Theme::Friendship,
        Theme::Adventure,
        Theme::Accidents,
        Theme::MoneyLoss,
        Theme::Trauma,
        Theme::LosingTies,
        Theme::Drama,
        Theme::Health,
    ];

    /// The id the page knows the theme by.
    pub fn id(self) -> &'static str {
        match self {
            Theme::Travel => "travel",
            Theme::Home => "home",
            Theme::Love => "love",
            Theme::Career => "career",
            Theme::Networking => "networking",
            Theme::Friendship => "friendship",
            Theme::Adventure => "adventure",
            Theme::Accidents => "accidents",
            Theme::MoneyLoss => "money_loss",
            Theme::Trauma => "trauma",
            Theme::LosingTies => "losing_ties",
            Theme::Drama => "drama",
            Theme::Health => "health",
        }
    }

    /// Something a line is good for, rather than something to watch for.
    pub fn is_good(self) -> bool {
        matches!(
            self,
            Theme::Travel
                | Theme::Home
                | Theme::Love
                | Theme::Career
                | Theme::Networking
                | Theme::Friendship
                | Theme::Adventure
        )
    }

    fn kind(self) -> &'static str {
        if self.is_good() { "good" } else { "caution" }
    }
}

type Weights = BTreeMap<Theme, f64>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    planets: BTreeMap<String, PlanetData>,
    angles: BTreeMap<String, AngleData>,
    houses: BTreeMap<usize, HouseData>,
    pairs: BTreeMap<String, PairData>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PlanetData {
    stands_for: String,
    /// Sun, Moon, Mercury, Venus and Jupiter: they bring the good side of the
    /// houses they touch; the others bring the hard side as well.
    benefic: bool,
    weights: Weights,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AngleData {
    meaning: String,
    weights: Weights,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HouseData {
    area: String,
    good: Vec<Theme>,
    caution: Vec<Theme>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairData {
    text: String,
    /// The pair's themes, the main one first.
    themes: Vec<Theme>,
}

#[expect(
    clippy::expect_used,
    reason = "the text is embedded at compile time and the tests below parse it"
)]
fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/cartography-themes.json"))
            .expect("cartography themes")
    })
}

fn weight(weights: &Weights, theme: Theme) -> f64 {
    weights.get(&theme).copied().unwrap_or(0.)
}

/// 0–100: 5.6 points of weight give about 63, and it never passes 100.
fn score(raw: f64) -> u8 {
    (100. * (1. - (-raw / 5.6).exp())).round().clamp(0., 100.) as u8
}

/// Below 30 a theme is not worth naming.
fn level(score: u8) -> Option<&'static str> {
    match score {
        60.. => Some("strong"),
        45.. => Some("moderate"),
        30.. => Some("mild"),
        _ => None,
    }
}

fn your(p: &str) -> String {
    format!("your {p}")
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// "the Sun", "the Moon", "Venus".
fn named(p: &str) -> String {
    if matches!(p, "Sun" | "Moon") {
        format!("the {p}")
    } else {
        p.to_owned()
    }
}

/// How much of the other planet's meaning a natal aspect lends a line: from
/// 0.05 at the edge of its orb to 0.6 when exact, as a close aspect marks a
/// chart far more than a wide one. Aspects of the Sun or Moon are measured
/// against wider orbs (12°, 10° for a sextile, against 8° and 6°), as
/// tradition gives the lights the widest orbs of all, so they count for more.
fn aspect_share(kind: &str, orb: f64, p: &str, other: &str) -> f64 {
    let lights = [p, other]
        .iter()
        .any(|name| matches!(*name, "Sun" | "Moon"));
    let widest = match (kind == "Sextile", lights) {
        (true, true) => 10.,
        (true, false) => 6.,
        (false, true) => 12.,
        (false, false) => 8.,
    };
    0.05 + 0.55 * (1. - orb / widest).clamp(0., 1.)
}

fn verb(kind: &str) -> &'static str {
    match kind {
        "Conjunction" => "is conjunct",
        "Sextile" => "is sextile",
        "Square" => "squares",
        "Trine" => "trines",
        "Opposition" => "opposes",
        _ => "aspects",
    }
}

/// How much a house adds to a theme for a planet in it (`scale` 1) or ruling
/// it (`scale` 0.6). A benefic brings the house's good side only; any other
/// planet brings its hard side in full and only a little of its good side.
fn house_weight(house: &HouseData, theme: Theme, benefic: bool, scale: f64) -> f64 {
    if house.good.contains(&theme) {
        if benefic { scale } else { scale * 0.3 }
    } else if house.caution.contains(&theme) && !benefic {
        scale
    } else {
        0.
    }
}

/// A strong planet makes its good side larger and its hard side smaller; a
/// weak one the other way round. The note says so where it matters.
fn dignity_factor(dignity: &str, good: bool, p: &str, sign: &str) -> (f64, Option<String>) {
    let you = capitalized(&your(p));
    match (dignity, good) {
        ("domicile", true) => (
            1.2,
            Some(format!(
                "{you} is in {sign}, its own sign, so its gifts come easily"
            )),
        ),
        ("exalted", true) => (
            1.2,
            Some(format!(
                "{you} is exalted in {sign}, so its gifts come easily"
            )),
        ),
        ("domicile" | "exalted", false) => (0.8, None),
        ("detriment", false) => (
            1.2,
            Some(format!(
                "{you} is in {sign}, its detriment, so it is harder to handle"
            )),
        ),
        ("fall", false) => (
            1.2,
            Some(format!(
                "{you} is in its fall in {sign}, so it is harder to handle"
            )),
        ),
        ("detriment" | "fall", true) => (0.85, None),
        _ => (1., None),
    }
}

/// One theme of one line: how strongly it applies and the chart's reasons.
#[derive(Serialize)]
pub struct LineTheme {
    pub id: &'static str,
    pub kind: &'static str,
    pub score: u8,
    pub level: &'static str,
    pub why: Vec<String>,
}

struct Reason {
    weight: f64,
    text: String,
}

/// Every theme of planet `p` on angle `line` that is worth naming, strongest
/// first; none for a planet or angle the chart or the text does not have.
pub fn line_themes(chart: &Chart, p: &str, line: &str) -> Vec<LineTheme> {
    let d = data();
    let (Some(natal), Some(planet), Some(angle)) =
        (chart.planet(p), d.planets.get(p), d.angles.get(line))
    else {
        return Vec::new();
    };
    let you = capitalized(&your(p));
    let dignity = dignity(p, &natal.sign);
    let ruled = ruled_houses(chart, p);
    let aspects = chart
        .aspects
        .iter()
        .filter_map(|a| {
            let other = if a.planet1 == p {
                &a.planet2
            } else if a.planet2 == p {
                &a.planet1
            } else {
                return None;
            };
            Some((a.kind.as_str(), other.as_str(), a.orb))
        })
        .collect::<Vec<_>>();

    let mut themes = Vec::new();
    for theme in Theme::ALL {
        let good = theme.is_good();
        let mut sum = 0.;
        let mut reasons = Vec::new();

        let own = weight(&planet.weights, theme);
        sum += own;
        if own >= 1. {
            // The planet's general meaning is said above the themes already:
            // the member's own chart comes first among the reasons.
            reasons.push(Reason {
                weight: own * 0.3,
                text: format!(
                    "{} stands for {}",
                    capitalized(&named(p)),
                    planet.stands_for
                ),
            });
        }
        // A planet that sits in a house it also rules is one reason, not two.
        let mut own_house = None;
        if let Some(house) = d.houses.get(&natal.house) {
            let add = house_weight(house, theme, planet.benefic, 1.);
            if add > 0. {
                sum += add;
                let verb = if ruled.contains(&natal.house) {
                    "sits in and rules"
                } else {
                    "sits in"
                };
                own_house = Some(reasons.len());
                reasons.push(Reason {
                    weight: add,
                    text: format!(
                        "{you} {verb} your {} house ({})",
                        ordinal(natal.house),
                        house.area
                    ),
                });
            }
        }
        for &number in &ruled {
            let Some(house) = d.houses.get(&number) else {
                continue;
            };
            let add = house_weight(house, theme, planet.benefic, 0.6);
            if add <= 0. {
                continue;
            }
            sum += add;
            match own_house.and_then(|i| reasons.get_mut(i)) {
                Some(reason) if number == natal.house => reason.weight += add,
                _ => reasons.push(Reason {
                    weight: add,
                    text: format!(
                        "{you} rules your {} house ({})",
                        ordinal(number),
                        house.area
                    ),
                }),
            }
        }
        // A conjunction fuses both planets; a trine or sextile lends some of
        // the other planet's good side, a square or opposition its hard side,
        // the more the closer the aspect is to exact.
        for &(kind, other, orb) in &aspects {
            let lends = match kind {
                "Conjunction" => true,
                "Trine" | "Sextile" => good,
                "Square" | "Opposition" => !good,
                _ => false,
            };
            let add = match d.planets.get(other) {
                Some(partner) if lends => {
                    aspect_share(kind, orb, p, other) * weight(&partner.weights, theme)
                }
                _ => 0.,
            };
            if add > 0. {
                sum += add;
                if add >= 0.4 {
                    reasons.push(Reason {
                        weight: add,
                        text: format!(
                            "{you} {} {} in your birth chart, {orb:.1}° from exact",
                            verb(kind),
                            your(other)
                        ),
                    });
                }
            }
        }
        if sum <= 0. {
            continue;
        }

        let on_angle = weight(&angle.weights, theme);
        if on_angle >= 1.4 {
            reasons.push(Reason {
                weight: (on_angle - 1.) * 3.,
                text: format!("On this line {} is on {}", named(p), angle.meaning),
            });
        }
        let (factor, note) = dignity_factor(dignity, good, p, &natal.sign);
        if let Some(text) = note {
            reasons.push(Reason { weight: 0.5, text });
        }
        let points = score(on_angle * sum * factor);
        let Some(level) = level(points) else {
            continue;
        };
        reasons.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        themes.push(LineTheme {
            id: theme.id(),
            kind: theme.kind(),
            score: points,
            level,
            why: reasons.into_iter().take(3).map(|r| r.text).collect(),
        });
    }
    themes.sort_by(|a, b| b.score.cmp(&a.score));
    themes
}

fn aspect_note(a: &str, b: &str, aspect: Option<&str>) -> String {
    let (a, b) = (your(a), your(b));
    match aspect {
        Some("Conjunction") => format!(
            "At birth {a} and {b} are conjunct: they already act as one in your chart, so this crossing doubles what you know of them."
        ),
        Some("Trine") => format!(
            "At birth {a} trines {b}: the two support each other, so this blend comes easily."
        ),
        Some("Sextile") => {
            format!("At birth {a} is sextile {b}: a helpful link that rewards a little effort.")
        }
        Some("Square") => format!(
            "At birth {a} squares {b}: the mix is powerful but tense, and asks for conscious handling."
        ),
        Some("Opposition") => format!(
            "At birth {a} opposes {b}: you feel pulled between the two, and balance is the work."
        ),
        _ => capitalized(&format!(
            "{a} and {b} form no major aspect at birth, so this combination may feel new to you."
        )),
    }
}

/// What the meeting of each two planets means where their lines cross, keyed
/// "Sun-Moon" in the order of `eph::PLANETS`, coloured by the natal aspect
/// between the two: a trine or sextile eases it, a square or opposition makes
/// it harder, a conjunction makes it stronger either way.
pub fn crossings(chart: &Chart) -> Value {
    let d = data();
    let mut out = Map::new();
    for (i, a) in eph::PLANETS.iter().enumerate() {
        for b in eph::PLANETS.iter().skip(i + 1) {
            let key = format!("{a}-{b}");
            let Some(pair) = d.pairs.get(&key) else {
                continue;
            };
            let aspect = chart
                .aspects
                .iter()
                .find(|x| {
                    (x.planet1 == *a && x.planet2 == *b) || (x.planet1 == *b && x.planet2 == *a)
                })
                .map(|x| x.kind.as_str());
            let (eased, harder): (f64, f64) = match aspect {
                Some("Trine" | "Sextile") => (1.15, 0.85),
                Some("Square" | "Opposition") => (0.9, 1.2),
                Some("Conjunction") => (1.1, 1.1),
                _ => (1., 1.),
            };
            let themes = pair
                .themes
                .iter()
                .enumerate()
                .filter_map(|(rank, &theme)| {
                    let base = [65., 55., 50.][rank.min(2)];
                    let factor = if theme.is_good() { eased } else { harder };
                    let points = (base * factor).round().clamp(0., 100.) as u8;
                    level(points).map(|level| {
                        json!({"id": theme.id(), "kind": theme.kind(), "score": points, "level": level})
                    })
                })
                .collect::<Vec<_>>();
            out.insert(
                key,
                json!({"text": pair.text, "aspect": aspect, "note": aspect_note(a, b, aspect), "themes": themes}),
            );
        }
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ephemeris::{Aspect, Planet};

    /// A chart with each planet in a sign and house, house cusps in the given
    /// signs, and the given aspects.
    fn chart(
        placed: &[(&str, &str, usize)],
        cusps: [&str; 12],
        aspects: &[(&str, &str, &str)],
    ) -> Chart {
        let planets = placed
            .iter()
            .map(|&(name, sign, house)| {
                let planet = Planet {
                    name: name.into(),
                    symbol: String::new(),
                    longitude: 0.,
                    sign: sign.into(),
                    sign_symbol: String::new(),
                    degree: 10.,
                    minute: 0.,
                    house,
                    retrograde: false,
                };
                (name.to_lowercase(), planet)
            })
            .collect();
        Chart {
            planets,
            ascendant: 0.,
            midheaven: 270.,
            house_cusps: (0..12).map(|i| f64::from(i) * 30.).collect(),
            aspects: aspects
                .iter()
                .map(|&(planet1, planet2, kind)| Aspect {
                    planet1: planet1.into(),
                    planet2: planet2.into(),
                    kind: kind.into(),
                    angle: 0.,
                    orb: 1.,
                    symbol: String::new(),
                })
                .collect(),
            houses: cusps
                .iter()
                .enumerate()
                .map(|(i, sign)| json!({"number": i + 1, "sign": sign}))
                .collect(),
            birth_latitude: 0.,
            birth_longitude: 0.,
            true_node: None,
        }
    }

    const ARIES_RISING: [&str; 12] = [
        "Aries",
        "Taurus",
        "Gemini",
        "Cancer",
        "Leo",
        "Virgo",
        "Libra",
        "Scorpio",
        "Sagittarius",
        "Capricorn",
        "Aquarius",
        "Pisces",
    ];

    /// Every planet in a neutral sign and house unless a test says otherwise.
    fn placed<'a>(changes: &[(&'a str, &'a str, usize)]) -> Vec<(&'a str, &'a str, usize)> {
        eph::PLANETS
            .iter()
            .map(|&name| {
                changes
                    .iter()
                    .copied()
                    .find(|(changed, _, _)| *changed == name)
                    .unwrap_or((name, "Gemini", 3))
            })
            .collect()
    }

    fn find<'a>(themes: &'a [LineTheme], id: &str) -> Option<&'a LineTheme> {
        themes.iter().find(|theme| theme.id == id)
    }

    #[test]
    fn the_text_covers_every_planet_angle_house_and_pair() {
        let d = data();
        for p in eph::PLANETS {
            assert!(d.planets.contains_key(p), "{p} has no weights");
        }
        for line in ["MC", "IC", "ASC", "DSC"] {
            let angle = &d.angles[line];
            for theme in Theme::ALL {
                assert!(
                    angle.weights.contains_key(&theme),
                    "{line} has no {theme:?}"
                );
            }
        }
        assert_eq!(
            d.houses.keys().copied().collect::<Vec<_>>(),
            (1..=12).collect::<Vec<_>>()
        );
        let mut keys = Vec::new();
        for (i, a) in eph::PLANETS.iter().enumerate() {
            for b in eph::PLANETS.iter().skip(i + 1) {
                keys.push(format!("{a}-{b}"));
            }
        }
        let mut known = d.pairs.keys().cloned().collect::<Vec<_>>();
        known.sort();
        keys.sort();
        assert_eq!(
            known, keys,
            "one text for each two planets, named in chart order"
        );
    }

    #[test]
    fn venus_on_the_descendant_is_for_love_and_says_why() {
        let c = chart(&placed(&[("Venus", "Libra", 7)]), ARIES_RISING, &[]);
        let themes = line_themes(&c, "Venus", "DSC");
        let first = themes.first().map(|theme| theme.id);
        assert_eq!(first, Some("love"));
        let love = find(&themes, "love").map(|theme| (theme.level, theme.why.join(" | ")));
        let Some((level, why)) = love else {
            panic!("no love theme");
        };
        assert_eq!(level, "strong");
        assert!(
            why.contains("Your Venus sits in and rules your 7th house"),
            "{why}"
        );
        assert!(!why.contains("Your Venus rules your 7th house"), "{why}");
        assert!(why.contains("Descendant"), "{why}");
    }

    #[test]
    fn mars_rising_in_the_first_house_warns_of_accidents() {
        let c = chart(&placed(&[("Mars", "Leo", 1)]), ARIES_RISING, &[]);
        let themes = line_themes(&c, "Mars", "ASC");
        let accidents = find(&themes, "accidents").map(|theme| (theme.kind, theme.level));
        assert_eq!(accidents, Some(("caution", "strong")));
        // The same Mars on the IC is far milder for the body.
        let home = line_themes(&c, "Mars", "IC");
        let at_home = find(&home, "accidents").map_or(0, |theme| theme.score);
        let rising = find(&themes, "accidents").map_or(0, |theme| theme.score);
        assert!(at_home < rising, "{at_home} vs {rising}");
    }

    #[test]
    fn a_benefic_takes_only_the_good_side_of_its_house() {
        // Jupiter in the 12th house: no loneliness from the house itself.
        let c = chart(&placed(&[("Jupiter", "Gemini", 12)]), ARIES_RISING, &[]);
        let themes = line_themes(&c, "Jupiter", "IC");
        assert!(find(&themes, "losing_ties").is_none());
        // Saturn there brings it.
        let c = chart(&placed(&[("Saturn", "Gemini", 12)]), ARIES_RISING, &[]);
        let themes = line_themes(&c, "Saturn", "IC");
        let lonely = find(&themes, "losing_ties").map(|theme| theme.why.join(" | "));
        assert!(lonely.is_some_and(|why| why.contains("12th house")));
    }

    #[test]
    fn ruling_a_house_spreads_the_line_into_it() {
        // Libra on the 10th house cusp: Venus rules the career house.
        let mut cusps = ARIES_RISING;
        cusps[9] = "Libra";
        let ruler = chart(&placed(&[("Venus", "Gemini", 3)]), cusps, &[]);
        let plain = chart(&placed(&[("Venus", "Gemini", 3)]), ARIES_RISING, &[]);
        let with =
            find(&line_themes(&ruler, "Venus", "MC"), "career").map_or(0, |theme| theme.score);
        let without =
            find(&line_themes(&plain, "Venus", "MC"), "career").map_or(0, |theme| theme.score);
        assert!(with > without, "{with} vs {without}");
    }

    #[test]
    fn a_hard_aspect_lends_the_other_planets_trouble() {
        let base = placed(&[("Mars", "Gemini", 3)]);
        let tense = chart(&base, ARIES_RISING, &[("Mars", "Pluto", "Square")]);
        let easy = chart(&base, ARIES_RISING, &[("Mars", "Pluto", "Trine")]);
        let drama = |c: &Chart| {
            find(&line_themes(c, "Mars", "DSC"), "drama").map_or(0, |theme| theme.score)
        };
        assert!(
            drama(&tense) > drama(&easy),
            "{} vs {}",
            drama(&tense),
            drama(&easy)
        );
        let why =
            find(&line_themes(&tense, "Mars", "DSC"), "drama").map(|theme| theme.why.join(" | "));
        assert!(why.is_some_and(|why| why.contains("Your Mars squares your Pluto")));
    }

    #[test]
    fn a_close_aspect_lends_more_than_a_wide_one_and_the_lights_most() {
        assert!(
            aspect_share("Square", 1., "Mars", "Pluto")
                > aspect_share("Square", 7., "Mars", "Pluto")
        );
        assert!((aspect_share("Square", 0., "Mars", "Pluto") - 0.6).abs() < 1e-9);
        assert!(
            aspect_share("Square", 3., "Moon", "Uranus")
                > aspect_share("Square", 3., "Mars", "Uranus")
        );
        assert!(aspect_share("Sextile", 6., "Venus", "Mars") <= 0.05 + 1e-9);
        // On a chart: the Moon's close square to Uranus marks its DSC line with
        // relationship drama, more than a wide square does, and says so.
        let base = placed(&[("Moon", "Libra", 10)]);
        let drama = |orb: f64| {
            let mut c = chart(&base, ARIES_RISING, &[("Moon", "Uranus", "Square")]);
            if let Some(aspect) = c.aspects.first_mut() {
                aspect.orb = orb;
            }
            find(&line_themes(&c, "Moon", "DSC"), "drama")
                .map(|theme| (theme.score, theme.why.join(" | ")))
        };
        let (close, why) = drama(1.).unwrap_or_default();
        let (wide, _) = drama(7.).unwrap_or_default();
        assert!(close > wide, "{close} vs {wide}");
        assert!(
            why.contains("Your Moon squares your Uranus in your birth chart, 1.0° from exact"),
            "{why}"
        );
    }

    #[test]
    fn dignity_strengthens_the_good_side() {
        let own = chart(&placed(&[("Venus", "Taurus", 3)]), ARIES_RISING, &[]);
        let exile = chart(&placed(&[("Venus", "Aries", 3)]), ARIES_RISING, &[]);
        let love = |c: &Chart| {
            find(&line_themes(c, "Venus", "DSC"), "love").map_or(0, |theme| theme.score)
        };
        assert!(love(&own) > love(&exile));
    }

    #[test]
    fn crossings_name_every_pair_and_the_natal_aspect() {
        let c = chart(
            &placed(&[]),
            ARIES_RISING,
            &[("Venus", "Jupiter", "Trine"), ("Mars", "Saturn", "Square")],
        );
        let all = crossings(&c);
        assert_eq!(all.as_object().map(Map::len), Some(45));
        assert_eq!(all["Venus-Jupiter"]["aspect"], "Trine");
        assert!(
            all["Venus-Jupiter"]["note"]
                .as_str()
                .is_some_and(|n| n.contains("trines your Jupiter"))
        );
        assert_eq!(all["Sun-Moon"]["aspect"], Value::Null);
        assert!(
            all["Sun-Moon"]["note"]
                .as_str()
                .is_some_and(|n| n.starts_with("Your Sun and your Moon form no major aspect"))
        );
        // A square makes the hard side of a crossing stronger than no aspect does.
        let plain = crossings(&chart(&placed(&[]), ARIES_RISING, &[]));
        let accidents = |v: &Value| {
            v["Mars-Saturn"]["themes"]
                .as_array()
                .and_then(|themes| themes.iter().find(|t| t["id"] == "accidents"))
                .and_then(|t| t["score"].as_u64())
                .unwrap_or(0)
        };
        assert!(accidents(&all) > accidents(&plain));
    }
}
