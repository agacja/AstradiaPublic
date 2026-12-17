//! The twelve published birth periods in Sun Bear and Wabun Wind's Earth Astrology.
//! Each entry links to Walt Klamath's account in the Siletz News Letter.
use super::{Error, Platform, Result, charts::date};
use crate::{ephemeris as eph, security::strict};
use axum::{Json, Router, extract::State, routing::post};
use chrono::{DateTime, Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub fn router() -> Router<Platform> {
    Router::new().route("/api/astrology/birth-totem", post(birth_totem))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totem {
    #[serde(skip)]
    first_day: u32,
    pub animal: &'static str,
    pub moon: &'static str,
    pub season: &'static str,
    pub span: &'static str,
    pub stone: &'static str,
    pub clan: &'static str,
    pub element: &'static str,
    pub direction: &'static str,
    pub spirit_keeper: &'static str,
    pub plant: &'static str,
    pub color: &'static str,
    pub nature: &'static str,
    pub gifts: &'static str,
    pub challenge: &'static str,
    pub compatible: &'static str,
    pub source: &'static str,
}

// Starts in March with Budding Trees Moon, in the wheel's clockwise order.
static TOTEMS: [Totem; 12] = [
    Totem {
        first_day: 21,
        animal: "Red Hawk",
        moon: "Budding Trees Moon",
        season: "Spring",
        span: "March 21 to April 19",
        stone: "fire opal",
        clan: "Thunderbird",
        element: "Fire",
        direction: "East",
        spirit_keeper: "Wabun",
        plant: "Dandelion",
        color: "yellow",
        nature: "Red Hawk sees possibilities quickly and moves readily from one undertaking to another.",
        gifts: "The account associates this moon with independence and optimism.",
        challenge: "Patience gives a promising beginning time to develop.",
        compatible: "Deer, Sturgeon, Elk and Otter",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-04-01/ed-1/seq-8.pdf",
    },
    Totem {
        first_day: 20,
        animal: "Beaver",
        moon: "Frogs Return Moon",
        season: "Spring",
        span: "April 20 to May 20",
        stone: "chrysocolla",
        clan: "Turtle",
        element: "Earth",
        direction: "East",
        spirit_keeper: "Wabun",
        plant: "Blue camas",
        color: "blue",
        nature: "Beaver builds a life around home and steady work, sometimes keeping feelings private.",
        gifts: "Affection and the patience to finish a task are characteristic themes.",
        challenge: "The reading cautions against stubbornness and excess.",
        compatible: "Flicker, Brown Bear, Snow Goose and Cougar",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-05-01/ed-1/seq-3.pdf",
    },
    Totem {
        first_day: 21,
        animal: "Deer",
        moon: "Corn Planting Moon",
        season: "Spring",
        span: "May 21 to June 20",
        stone: "moss agate",
        clan: "Butterfly",
        element: "Air",
        direction: "East",
        spirit_keeper: "Wabun",
        plant: "Yarrow",
        color: "green and white",
        nature: "Deer notices changes quickly and takes pleasure in making beautiful things.",
        gifts: "Resourcefulness and sensitivity go together in this account.",
        challenge: "The challenge is to follow through and give others the benefit of the doubt.",
        compatible: "Red Hawk, Sturgeon, Raven and Otter",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-06-01/ed-1/seq-4.pdf",
    },
    Totem {
        first_day: 21,
        animal: "Flicker",
        moon: "Strong Sun Moon",
        season: "Summer",
        span: "June 21 to July 22",
        stone: "carnelian agate",
        clan: "Frog",
        element: "Water",
        direction: "South",
        spirit_keeper: "Shawnodese",
        plant: "Wild rose",
        color: "pink",
        nature: "Flicker is receptive to changes in its surroundings.",
        gifts: "The reading emphasizes gentleness and a vivid imagination.",
        challenge: "The lesson is to find an independent course amid changing influences.",
        compatible: "Brown Bear, Snake, Cougar and Beaver",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-07-01/ed-1/seq-3.pdf",
    },
    Totem {
        first_day: 23,
        animal: "Sturgeon",
        moon: "Ripe Berries Moon",
        season: "Summer",
        span: "July 23 to August 22",
        stone: "garnet and iron",
        clan: "Thunderbird",
        element: "Fire",
        direction: "South",
        spirit_keeper: "Shawnodese",
        plant: "Raspberry",
        color: "red",
        nature: "Sturgeon often avoids a confrontation, yet can stand its ground when challenged.",
        gifts: "The account pairs courage with an unexpected playfulness.",
        challenge: "The challenge is to exercise strength without dominating others.",
        compatible: "Raven, Elk, Red Hawk and Deer",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-08-01/ed-1/seq-3.pdf",
    },
    Totem {
        first_day: 23,
        animal: "Brown Bear",
        moon: "Harvest Moon",
        season: "Summer",
        span: "August 23 to September 22",
        stone: "amethyst",
        clan: "Turtle",
        element: "Earth",
        direction: "South",
        spirit_keeper: "Shawnodese",
        plant: "Violet",
        color: "purple",
        nature: "Brown Bear finds satisfaction in familiar work and keeps at it.",
        gifts: "The account brings curiosity and a gentle manner together with endurance.",
        challenge: "The lesson is to make room for companionship and sympathy.",
        compatible: "Snake, Snow Goose, Beaver and Flicker",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1991-09-01/ed-1/seq-5.pdf",
    },
    Totem {
        first_day: 23,
        animal: "Raven",
        moon: "Ducks Fly Moon",
        season: "Autumn",
        span: "September 23 to October 23",
        stone: "bloodstone jasper",
        clan: "Butterfly",
        element: "Air",
        direction: "West",
        spirit_keeper: "Mudjekeewis",
        plant: "Mullein",
        color: "brown",
        nature: "Raven is attentive to the group and takes an interest in what lies out of sight.",
        gifts: "Cooperation and adaptability are central to this reading.",
        challenge: "The challenge is to take responsibility and to weigh what others say.",
        compatible: "Elk, Otter, Deer and Sturgeon",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1991-10-01/ed-1/seq-3.pdf",
    },
    Totem {
        first_day: 24,
        animal: "Snake",
        moon: "Freeze Up Moon",
        season: "Autumn",
        span: "October 24 to November 21",
        stone: "copper and malachite",
        clan: "Frog",
        element: "Water",
        direction: "West",
        spirit_keeper: "Mudjekeewis",
        plant: "Thistle",
        color: "orange",
        nature: "Snake keeps its own counsel and persists in pursuing what matters.",
        gifts: "The account emphasizes determination and the wisdom that can accompany it.",
        challenge: "Its lesson is to question suspicion before acting on it.",
        compatible: "Snow Goose, Cougar, Flicker and Brown Bear",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-11-01/ed-1/seq-4.pdf",
    },
    Totem {
        first_day: 22,
        animal: "Elk",
        moon: "Long Snows Moon",
        season: "Autumn",
        span: "November 22 to December 21",
        stone: "obsidian",
        clan: "Thunderbird",
        element: "Fire",
        direction: "West",
        spirit_keeper: "Mudjekeewis",
        plant: "Black spruce",
        color: "black",
        nature: "Elk values solitude and speaks up when something seems unjust.",
        gifts: "Independence and generosity of spirit are central themes.",
        challenge: "The challenge is to listen when a disagreement turns into an argument.",
        compatible: "Otter, Red Hawk, Sturgeon and Raven",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1991-12-01/ed-1/seq-3.pdf",
    },
    Totem {
        first_day: 22,
        animal: "Snow Goose",
        moon: "Earth Renewal Moon",
        season: "Winter",
        span: "December 22 to January 19",
        stone: "quartz",
        clan: "Turtle",
        element: "Earth",
        direction: "North",
        spirit_keeper: "Waboose",
        plant: "Birch",
        color: "white",
        nature: "Snow Goose values continuity in the home and takes obligations seriously.",
        gifts: "The account singles out the ability to organize work carefully.",
        challenge: "The lesson is to allow time for play and cultivate humility.",
        compatible: "Cougar, Beaver and Snake",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-01-01/ed-1/seq-4.pdf",
    },
    Totem {
        first_day: 20,
        animal: "Otter",
        moon: "Rest and Cleansing Moon",
        season: "Winter",
        span: "January 20 to February 18",
        stone: "silver",
        clan: "Butterfly",
        element: "Air",
        direction: "North",
        spirit_keeper: "Waboose",
        plant: "Quaking aspen",
        color: "silver",
        nature: "Otter combines a lively curiosity with concern for others.",
        gifts: "The reading describes an inventive mind and a practical willingness to help.",
        challenge: "Its challenge is to put an idea into practice and adjust when circumstances change.",
        compatible: "Red Hawk, Deer, Raven and Elk",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-02-01/ed-1/seq-4.pdf",
    },
    Totem {
        first_day: 19,
        animal: "Cougar",
        moon: "Big Winds Moon",
        season: "Winter",
        span: "February 19 to March 20",
        stone: "turquoise",
        clan: "Frog",
        element: "Water",
        direction: "North",
        spirit_keeper: "Waboose",
        plant: "Plantain",
        color: "blue-green",
        nature: "Cougar approaches unfamiliar company cautiously and opens up as trust grows.",
        gifts: "The account emphasizes fairness, gentleness and imagination.",
        challenge: "The lesson is to stay grounded when feelings are easily hurt.",
        compatible: "Beaver, Flicker, Snake and Snow Goose",
        source: "https://oregonnews.uoregon.edu/lccn/2025240418/1992-03-01/ed-1/seq-3.pdf",
    },
];

pub fn all() -> &'static [Totem; 12] {
    &TOTEMS
}

pub fn period(day: NaiveDate) -> usize {
    let next = (day.month0() as usize + 10) % 12;
    if day.day() < TOTEMS[next].first_day {
        (next + 11) % 12
    } else {
        next
    }
}

/// Current clients send their recorded local birthday. Older clients serialized
/// the instant as UTC, losing the civil day. Only return a period for such an
/// instant when every possible local date agrees.
pub fn from_birth(raw: &str) -> Result<Option<usize>> {
    let at = date(raw)?;
    if raw.len() == 10 {
        return Ok(Some(period(at.date_naive())));
    }
    let timestamp = DateTime::parse_from_rfc3339(raw).map_err(|_| Error::Invalid)?;
    if !raw.ends_with(['Z', 'z']) {
        return Ok(Some(period(timestamp.date_naive())));
    }
    let first = period((at - Duration::hours(12)).date_naive());
    let last = period((at + Duration::hours(14)).date_naive());
    Ok((first == last).then_some(first))
}

pub fn card(index: usize) -> Value {
    let entry = &TOTEMS[index];
    let mut value = json!(entry);
    // Existing card clients decode these names as required strings.
    value["wheelAnimal"] = json!(entry.animal);
    value["wheelStone"] = json!(entry.stone);
    value["stoneMeaning"] = json!(format!("The mineral association of the {}.", entry.moon));
    value
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Moment {
    birth_date: String,
}

async fn birth_totem(
    State(s): State<Platform>,
    strict::Json(m): strict::Json<Moment>,
) -> Result<Json<Value>> {
    let index = from_birth(&m.birth_date)?.ok_or(Error::Invalid)?;
    let mut answer = json!({"success": true, "totem": card(index)});
    // Legacy timestamp clients also display the astronomical Sun position.
    if m.birth_date.len() != 10 {
        let at = date(&m.birth_date)?;
        let permit = s
            .core
            .cpu
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Unavailable)?;
        let sun = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            eph::charting(|| eph::position(at, 0))
        })
        .await
        .map_err(|_| Error::Unavailable)?
        .map_err(|_| Error::Unavailable)?;
        let lon = eph::norm(sun.longitude);
        answer["sun"] =
            json!({"sign": eph::sign(lon), "degree": (lon % 30. * 100.).floor() / 100.});
    }
    Ok(Json(answer))
}
