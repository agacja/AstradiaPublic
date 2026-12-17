//! Sun Bear and Wabun Wind's published birth periods and the 36-stone
//! diagram in Dancing with the Wheel (with Crysalis Mulligan, 1991).
use super::{
    Error, Platform, Result,
    totems::{self, Totem},
};
use crate::security::strict;
use axum::{Json, Router, routing::post};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};

pub fn router() -> Router<Platform> {
    Router::new().route("/api/astrology/medicine-wheel", post(medicine_wheel))
}

// ── The stones of the wheel ─────────────────────────────────────────────────

/// A spirit keeper: the direction, what it guards, and its gifts.
struct Keeper {
    name: &'static str,
    direction: &'static str,
    animal: &'static str,
    plant: &'static str,
    mineral: &'static str,
    time: &'static str,
    season: &'static str,
    life: &'static str,
    text: &'static str,
}
/// North, east, south and west, as the wheel is walked from the winter
/// solstice. A moon's keeper is the one before it.
const KEEPERS: [Keeper; 4] = [
    Keeper {
        name: "Waboose",
        direction: "North",
        animal: "White Buffalo",
        plant: "sweetgrass",
        mineral: "alabaster",
        time: "midnight",
        season: "winter",
        life: "the elder years, and the way round to a new birth",
        text: "Waboose is the spirit keeper of the north, the quarter associated with winter.",
    },
    Keeper {
        name: "Wabun",
        direction: "East",
        animal: "Golden Eagle",
        plant: "tobacco",
        mineral: "red pipestone",
        time: "dawn",
        season: "spring",
        life: "birth and early childhood",
        text: "Wabun is the spirit keeper of the east, the quarter associated with spring.",
    },
    Keeper {
        name: "Shawnodese",
        direction: "South",
        animal: "Coyote",
        plant: "sagebrush",
        mineral: "serpentine",
        time: "midday",
        season: "summer",
        life: "adolescence and early adulthood",
        text: "Shawnodese is the spirit keeper of the south, the quarter associated with summer.",
    },
    Keeper {
        name: "Mudjekeewis",
        direction: "West",
        animal: "Grizzly Bear",
        plant: "cedar",
        mineral: "soapstone",
        time: "twilight",
        season: "autumn",
        life: "the adult years, on the way to becoming an elder",
        text: "Mudjekeewis is the spirit keeper of the west, the quarter associated with autumn.",
    },
];

/// The numbered diagram and stone table in Campbell and Carpendale (2019)
/// reproduce the workbook's four paths, from each keeper towards the centre.
/// https://proceedings2019.arttherapy.org/content/Handout118.pdf
struct Gift {
    name: &'static str,
    animal: &'static str,
    mineral: &'static str,
    color: &'static str,
}

const fn gift(
    name: &'static str,
    animal: &'static str,
    mineral: &'static str,
    color: &'static str,
) -> Gift {
    Gift {
        name,
        animal,
        mineral,
        color,
    }
}

const GIFTS: [Gift; 12] = [
    gift("Cleansing", "Raccoon", "sodalite", "pale green"),
    gift("Renewal", "Earthworm", "peridot", "dark green"),
    gift("Purity", "Dolphin", "Herkimer diamond", "translucent white"),
    gift("Clarity", "Hummingbird", "mica", "clear"),
    gift("Wisdom", "Owl", "jade", "jade green"),
    gift("Illumination", "Firefly", "calcite", "fluorescent"),
    gift("Growth", "Rabbit", "fluorite", "violet"),
    gift("Trust", "Salmon", "lepidolite", "lavender"),
    gift("Love", "Wolf", "rose quartz", "rose"),
    gift("Experience", "Whale", "hematite", "steel grey"),
    gift("Introspection", "Mouse", "lapis lazuli", "royal blue"),
    gift("Strength", "Ant", "amber", "golden yellow"),
];

/// An elemental clan of the centre: its element, and what its people share.
struct Clan {
    name: &'static str,
    element: &'static str,
    text: &'static str,
}
/// In the workbook’s clockwise order after Grandmother Moon.
const CLANS: [Clan; 4] = [
    Clan {
        name: "Turtle",
        element: "Earth",
        text: "The Turtle stone represents the element of earth in the centre circle.",
    },
    Clan {
        name: "Frog",
        element: "Water",
        text: "The Frog stone represents the element of water in the centre circle.",
    },
    Clan {
        name: "Thunderbird",
        element: "Fire",
        text: "The Thunderbird stone represents the element of fire in the centre circle.",
    },
    Clan {
        name: "Butterfly",
        element: "Air",
        text: "The Butterfly stone represents the element of air in the centre circle.",
    },
];

/// The other stones of the centre, after the Creator.
const CENTRE: [(&str, &str); 3] = [
    (
        "Earth Mother",
        "The Earth Mother stone represents the earth that sustains life.",
    ),
    (
        "Father Sun",
        "The Father Sun stone represents the light and warmth of the sun.",
    ),
    (
        "Grandmother Moon",
        "Grandmother Moon is associated with dreams and visions.",
    ),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    success: bool,
    /// The birth animal, and the name of its drawing.
    animal: Animal,
    lead: String,
    identity: Rows,
    wheel: Wheel,
    path: Rows,
    relations: Rows,
    footnote: &'static str,
    source: &'static str,
    /// The drawings of the animals the reading names, by their names.
    figures: BTreeMap<String, &'static Figure>,
}
/// An animal drawn as a constellation in a box of 100: lines through faint
/// stars, and the bright stars on them as x, y and size.
#[derive(Debug, Deserialize, Serialize)]
pub struct Figure {
    lines: Vec<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    circles: Vec<[f64; 3]>,
    stars: Vec<[f64; 3]>,
}
#[expect(
    clippy::expect_used,
    reason = "the drawings are embedded at compile time and a test reads every one"
)]
fn drawings() -> &'static HashMap<String, Figure> {
    static FIGURES: LazyLock<HashMap<String, Figure>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../../data/animal-figures.json"))
            .expect("animal drawings")
    });
    &FIGURES
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Animal {
    name: &'static str,
    /// The animal of Sun Bear's own wheel, the same name when it agrees.
    wheel_name: &'static str,
    /// Which drawing shows it.
    figure: String,
    moon: &'static str,
    span: &'static str,
    clan: &'static str,
    direction: &'static str,
}
#[derive(Serialize)]
struct Rows {
    title: &'static str,
    description: String,
    rows: Vec<Row>,
}
#[derive(Serialize)]
struct Row {
    /// What kind of row it is, in a word or two.
    label: String,
    title: String,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    /// The drawing of an animal row.
    #[serde(skip_serializing_if = "Option::is_none")]
    figure: Option<String>,
}
fn row(label: impl Into<String>, title: impl Into<String>, text: impl Into<String>) -> Row {
    Row {
        label: label.into(),
        title: title.into(),
        text: text.into(),
        note: None,
        figure: None,
    }
}
/// The wheel as it is drawn: every stone, where it lies, and what it says.
#[derive(Serialize)]
struct Wheel {
    stones: Vec<Stone>,
}
#[derive(Serialize)]
struct Stone {
    kind: &'static str,
    name: String,
    /// Where it lies, from 0 to 1 across and down, north at the top.
    x: f64,
    y: f64,
    /// `birth`, `keeper`, `path`, `clan` for the member's own stones.
    #[serde(skip_serializing_if = "Option::is_none")]
    mark: Option<&'static str>,
    /// Empty for older clients that require a list here.
    planets: Vec<&'static str>,
    detail: Detail,
}
#[derive(Serialize)]
struct Detail {
    title: String,
    subtitle: String,
    sections: Vec<Section>,
}
#[derive(Serialize)]
struct Section {
    head: String,
    body: String,
}
fn section(head: impl Into<String>, body: impl Into<String>) -> Section {
    Section {
        head: head.into(),
        body: body.into(),
    }
}

/// Use an existing illustration only when it depicts the published animal.
fn figure(totem: &Totem) -> String {
    let name = match totem.animal {
        "Brown Bear" => "bear".into(),
        "Snow Goose" => "goose".into(),
        animal => animal.to_lowercase(),
    };
    if drawings().contains_key(&name) {
        name
    } else {
        String::new()
    }
}
fn keeper_of(totem: &Totem) -> &'static Keeper {
    KEEPERS
        .iter()
        .find(|k| k.direction == totem.direction)
        .unwrap_or(&KEEPERS[0])
}
/// The clan of an element, as the signs give them.
fn clan_of(totem: &Totem) -> &'static Clan {
    CLANS
        .iter()
        .find(|c| c.name == totem.clan)
        .unwrap_or(&CLANS[0])
}

fn reading(index: usize) -> Reading {
    let t = &totems::all()[index];
    let keeper = keeper_of(t);
    let clan = clan_of(t);
    let opposite = &totems::all()[(index + 6) % 12];
    let identity = Rows {
        title: "Your birth period",
        description: format!("{} · {}", t.moon, t.span),
        rows: vec![
            row("Animal", t.animal, t.nature),
            row("Gifts", "Qualities in the source account", t.gifts),
            row("Challenge", "A lesson of this moon", t.challenge),
            row(
                "Mineral",
                t.stone,
                format!(
                    "The plant is {} and the colour is {}.",
                    t.plant.to_lowercase(),
                    t.color
                ),
            ),
            row("Elemental clan", clan.name, clan.text),
            row("Spirit keeper", keeper.name, keeper.text),
        ],
    };
    let path_index = KEEPERS
        .iter()
        .position(|k| k.name == keeper.name)
        .unwrap_or(0);
    let path = Rows {
        title: "The path from your direction",
        description: format!(
            "Three stones lead from the {} toward the centre in the 1991 workbook.",
            keeper.direction.to_lowercase()
        ),
        rows: GIFTS[path_index * 3..path_index * 3 + 3]
            .iter()
            .enumerate()
            .map(|(i, g)| row(format!("Stone {}", i + 1), g.name, totems_of(g)))
            .collect(),
    };
    let relations = Rows {
        title: "Relations in the published account",
        description: format!(
            "The account of the {} distinguishes a complement from the animals it calls compatible.",
            t.moon
        ),
        rows: vec![
            row(
                "Complement",
                opposite.animal,
                format!(
                    "{} stands across the wheel from {}.",
                    opposite.animal, t.animal
                ),
            ),
            row(
                "Compatible animals",
                t.compatible,
                "These are the animals named for this birth period.",
            ),
        ],
    };
    let name = figure(t);
    let figures = drawings()
        .get(&name)
        .map(|drawing| (name.clone(), drawing))
        .into_iter()
        .collect();
    Reading {
        success: true,
        animal: Animal {
            name: t.animal,
            wheel_name: t.animal,
            figure: name,
            moon: t.moon,
            span: t.span,
            clan: t.clan,
            direction: t.direction,
        },
        lead: format!(
            "{} is the starting place on the wheel for your birth date.",
            t.animal
        ),
        identity,
        wheel: wheel(t),
        path,
        relations,
        figures,
        source: t.source,
        footnote: "Sun Bear and Wabun Wind published this form of Earth Astrology in 1980. Its elemental clans belong to their wheel. The diagram follows Dancing with the Wheel (1991), written with Crysalis Mulligan.",
    }
}

fn gifts_of(keeper: usize) -> Vec<&'static str> {
    GIFTS[keeper * 3..keeper * 3 + 3]
        .iter()
        .map(|g| g.name)
        .collect()
}
/// "a, b and c".
fn listed(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
fn totems_of(g: &Gift) -> String {
    format!(
        "Animal: {}. Mineral: {}. Colour: {}.",
        g.animal, g.mineral, g.color
    )
}
fn sentence_case(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}
/// Every stone of the wheel, where it lies and what it says, with the
/// member's own marked.
fn wheel(yours: &Totem) -> Wheel {
    let at = |angle: f64, radius: f64| {
        let a = angle.to_radians();
        (0.5 + radius * a.cos() / 2., 0.5 + radius * a.sin() / 2.)
    };
    let keeper = keeper_of(yours);
    let mut stones = Vec::with_capacity(36);
    let (x, y) = at(0., 0.);
    stones.push(Stone {
        kind: "creator",
        name: "Creator".into(),
        x,
        y,
        mark: None,
        planets: Vec::new(),
        detail: Detail {
            title: "The Creator".into(),
            subtitle: "The stone in the centre".into(),
            sections: vec![section(
                "At the centre",
                "Every path of the wheel leads here, to the source of all of it. The wheel is walked to come back to the centre.",
            )],
        },
    });
    // The seven stones round the centre.
    let centre: Vec<(&str, String, String, Option<&'static str>)> = CENTRE
        .iter()
        .map(|(name, text)| {
            (
                *name,
                "A stone of the centre".to_owned(),
                (*text).to_owned(),
                None,
            )
        })
        .chain(CLANS.iter().map(|c| {
            (
                c.name,
                format!("The clan of {}", c.element.to_lowercase()),
                c.text.to_owned(),
                (c.name == yours.clan).then_some("clan"),
            )
        }))
        .collect();
    for (i, (name, subtitle, text, mark)) in centre.into_iter().enumerate() {
        let (x, y) = at(i as f64 * 360. / 7. + 360. / 14., 0.34);
        stones.push(Stone {
            kind: "centre",
            name: name.into(),
            x,
            y,
            mark,
            planets: Vec::new(),
            detail: Detail {
                title: name.into(),
                subtitle,
                sections: vec![section("What it holds", text)],
            },
        });
    }
    // The keepers and their paths.
    for (k, keeper_here) in KEEPERS.iter().enumerate() {
        let angle = -90. + 90. * k as f64;
        let (x, y) = at(angle, 1.);
        let own = keeper_here.name == keeper.name;
        stones.push(Stone {
            kind: "keeper",
            name: keeper_here.name.into(),
            x,
            y,
            mark: own.then_some("keeper"),
            planets: Vec::new(),
            detail: Detail {
                title: keeper_here.name.into(),
                subtitle: format!(
                    "Spirit keeper of the {}",
                    keeper_here.direction.to_lowercase()
                ),
                sections: vec![
                    section("The direction", keeper_here.text),
                    section(
                        "Its times",
                        format!(
                            "{}, {}, and {}.",
                            sentence_case(keeper_here.time),
                            keeper_here.season,
                            keeper_here.life
                        ),
                    ),
                    section(
                        "Its totems",
                        format!(
                            "The {}, {} and {}.",
                            keeper_here.animal, keeper_here.plant, keeper_here.mineral
                        ),
                    ),
                    section("Its gifts", format!("{}.", listed(&gifts_of(k)))),
                ],
            },
        });
        for (step, g) in GIFTS[k * 3..k * 3 + 3].iter().enumerate() {
            let (x, y) = at(angle, 0.78 - step as f64 * 0.17);
            stones.push(Stone {
                kind: "path",
                name: g.name.into(),
                x,
                y,
                mark: own.then_some("path"),
                planets: Vec::new(),
                detail: Detail {
                    title: g.name.into(),
                    subtitle: format!(
                        "A gift of {}, step {} to the centre",
                        keeper_here.name,
                        step + 1
                    ),
                    sections: vec![section("Its associations", totems_of(g))],
                },
            });
        }
    }
    // The twelve moons, from the winter solstice, three to each quarter.
    for k in 0..12 {
        // Snow Goose is the first moon clockwise from the north.
        let totem = &totems::all()[(k + 9) % 12];
        let angle = -90. + (k + 1 + k / 3) as f64 * 22.5;
        let (x, y) = at(angle, 1.);
        stones.push(Stone {
            kind: "moon",
            name: totem.moon.into(),
            x,
            y,
            mark: (totem.animal == yours.animal).then_some("birth"),
            planets: Vec::new(),
            detail: Detail {
                title: totem.moon.into(),
                subtitle: format!("{} · {}", totem.animal, totem.span),
                sections: vec![
                    section(format!("The {}", totem.animal), totem.nature),
                    section("Its gifts", totem.gifts),
                    section(
                        "Its totems",
                        format!(
                            "The {}, {}, {}, and the colour {}. {} clan, in the {} of the wheel.",
                            totem.animal.to_lowercase(),
                            totem.plant.to_lowercase(),
                            totem.stone,
                            totem.color,
                            totem.clan,
                            totem.direction.to_lowercase()
                        ),
                    ),
                ],
            },
        });
    }
    Wheel { stones }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Birth {
    birth_date: String,
    // Older clients also send coordinates. Neither changes the birth period.
    #[serde(rename = "latitude")]
    _latitude: Option<f64>,
    #[serde(rename = "longitude")]
    _longitude: Option<f64>,
}

async fn medicine_wheel(strict::Json(b): strict::Json<Birth>) -> Result<Json<Value>> {
    let index = totems::from_birth(&b.birth_date)?.ok_or(Error::Invalid)?;
    let mut answer = json!(reading(index));
    if b.birth_date.len() != 10 {
        // Already-installed clients decode these sections as required objects.
        // Leave the sections empty without fabricating a planet, time or score.
        for key in ["today", "animals", "planets", "birthMoon"] {
            answer[key] = json!({"title":"","description":"","rows":[]});
        }
        for key in ["clans", "directions"] {
            answer[key] = json!({"title":"","description":"","parts":[],"reading":""});
        }
    }
    Ok(Json(answer))
}

#[cfg(test)]
mod tests;
