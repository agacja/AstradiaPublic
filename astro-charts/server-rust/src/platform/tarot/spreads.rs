//! The spreads: what each is for, its places and how they lie on the table.
//!
//! - The Celtic Cross has the ten places and the order A. E. Waite gave it in
//!   *The Pictorial Key to the Tarot* (1910): what covers, crosses, crowns and
//!   lies beneath, behind and before, then the asker, the house, the hopes and
//!   fears, and what will come.
//! - The seven-card horseshoe, the career cross, the full Moon's six places
//!   and the new Moon's five (seed, soil, water, light, bloom) are the common
//!   modern ones.
//! - The twelve houses lie as on a chart, from the Ascendant on the left and
//!   counter-clockwise. The year lies as a clock, from the month it is drawn
//!   in, with a thirteenth card for the year itself.
//! - The elements lie as a compass, Earth in the north, with Spirit in the
//!   middle. The chakras rise from the root to the crown.
//! - The Major Arcana spread is Oswald Wirth's: the cards plead for and
//!   against, a judge weighs, a verdict falls, and the fifth card is not drawn
//!   but is the sum of the other four.
use super::{deck, moon::Phase};
use chrono::{DateTime, Datelike, Utc};
use serde::Serialize;

/// What a place asks of its card, which decides how the card is read there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Heart,
    Challenge,
    Aim,
    Root,
    Passing,
    Coming,
    You,
    Around,
    HopesFears,
    Outcome,
    Past,
    Present,
    Hidden,
    Obstacle,
    Others,
    Advice,
    Strength,
    House,
    Month,
    Year,
    Element(deck::Element),
    Spirit,
    Chakra(usize),
    Mask,
    Shadow,
    Source,
    Trigger,
    Gift,
    Home,
    For,
    Against,
    Judge,
    Verdict,
    Key,
    Stand,
    Leads,
    Revealed,
    Harvest,
    Release,
    Gratitude,
    Unlit,
    Carry,
    Seed,
    Soil,
    Water,
    Bloom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Celtic,
    Horseshoe,
    Houses,
    Year,
    Elements,
    Chakras,
    Shadow,
    Majors,
    Career,
    Full,
    New,
}

pub struct Spread {
    pub kind: Kind,
    pub id: &'static str,
    pub name: &'static str,
    /// What it is for, in a few words.
    pub short: &'static str,
    /// What it is for.
    pub purpose: &'static str,
    /// When to choose it.
    pub when: &'static str,
    /// How many cards lie on the table.
    pub cards: usize,
    /// Whether it can be asked about one area of life.
    pub area: bool,
    /// The Moon it waits for.
    pub moon: Option<Phase>,
    /// The table, in card widths. A card is 1 wide and 5/3 high.
    pub width: f64,
    pub height: f64,
}

/// A place on the table: the middle of its card, in card widths from the top
/// left. A turned card lies on its side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct At {
    pub x: f64,
    pub y: f64,
    pub turned: bool,
}

#[derive(Clone, Debug)]
pub struct Place {
    pub title: String,
    /// What the place is about.
    pub asks: String,
    pub role: Role,
    pub at: At,
}

/// Every spread, in the order they are offered. The three cards (past, present
/// and future for one area of life) are the website's own and come first there.
pub const SPREADS: [Spread; 11] = [
    Spread {
        kind: Kind::Celtic,
        id: "celtic-cross",
        name: "Celtic Cross",
        short: "One question from every side",
        purpose: "The classic reading. Ten cards look at one question from every side: what is going on, what is in the way, where it comes from and where it leads.",
        when: "Choose it when a question matters to you and has more than one layer.",
        cards: 10,
        area: true,
        moon: None,
        width: 5.1,
        height: 7.0,
    },
    Spread {
        kind: Kind::Horseshoe,
        id: "horseshoe",
        name: "Seven-card horseshoe",
        short: "A decision, step by step",
        purpose: "Seven cards in an arch walk through a situation, with what is hidden in it, what other people bring to it and what to do.",
        when: "Choose it for a decision, or when several people or forces are involved.",
        cards: 7,
        area: true,
        moon: None,
        width: 5.6,
        height: 5.0,
    },
    Spread {
        kind: Kind::Career,
        id: "career-cross",
        name: "Career Cross",
        short: "Your work and what to do next",
        purpose: "Five cards about your work: where you stand, what blocks you, what you have going for you, what to do next and where it leads.",
        when: "Choose it for a job, a project, a difficult boss or a change of direction.",
        cards: 5,
        area: false,
        moon: None,
        width: 3.4,
        height: 5.3,
    },
    Spread {
        kind: Kind::Houses,
        id: "houses",
        name: "Twelve houses",
        short: "Every area of your life",
        purpose: "One card for each of the twelve astrological houses: a broad look at every area of your life at once.",
        when: "Choose it for an overview, when you want to see where life flows and where it asks for care.",
        cards: 12,
        area: false,
        moon: None,
        width: 7.2,
        height: 9.2,
    },
    Spread {
        kind: Kind::Year,
        id: "year",
        name: "Year ahead",
        short: "The next twelve months",
        purpose: "One card for each of the next twelve months, and one for the theme of the whole year.",
        when: "Choose it at a birthday, at New Year or whenever you want to see the road ahead.",
        cards: 13,
        area: false,
        moon: None,
        width: 7.2,
        height: 9.2,
    },
    Spread {
        kind: Kind::Elements,
        id: "elements",
        name: "Four elements",
        short: "Where you are out of balance",
        purpose: "Earth, Fire, Air and Water, and Spirit in the middle: how your practical life, your drive, your thoughts and your feelings are doing, and what holds them together.",
        when: "Choose it when you feel out of balance and want to know where.",
        cards: 5,
        area: false,
        moon: None,
        width: 3.4,
        height: 5.3,
    },
    Spread {
        kind: Kind::Chakras,
        id: "chakras",
        name: "Seven chakras",
        short: "Your energy, root to crown",
        purpose: "Seven cards from the root to the crown, one for each energy centre of the body: where you are open, where you need care and where something is blocked.",
        when: "Choose it as a check-in with yourself, above all when you feel drained.",
        cards: 7,
        area: false,
        moon: None,
        width: 7.3,
        height: 4.1,
    },
    Spread {
        kind: Kind::Shadow,
        id: "shadow",
        name: "Shadow",
        short: "What you keep out of sight",
        purpose: "A look at the side of yourself you keep out of sight: what it is, where it comes from, how it acts and the strength it hides.",
        when: "Choose it when the same pattern keeps coming back, and when you have the calm to look at it.",
        cards: 6,
        area: false,
        moon: None,
        width: 3.4,
        height: 3.6,
    },
    Spread {
        kind: Kind::Majors,
        id: "majors",
        name: "Major Arcana",
        short: "One large question",
        purpose: "Oswald Wirth's spread, with only the twenty-two great cards. It weighs your question like a court: what speaks for it, what speaks against it, how to judge and what follows.",
        when: "Choose it for one large question about your path.",
        cards: 5,
        area: false,
        moon: None,
        width: 3.4,
        height: 5.3,
    },
    Spread {
        kind: Kind::Full,
        id: "full-moon",
        name: "Full Moon",
        short: "What has come to light",
        purpose: "The Full Moon is the time of light and harvest. Six cards look at what has come to light, what has grown since the New Moon and what to let go.",
        when: "It is open for three days around each Full Moon.",
        cards: 6,
        area: false,
        moon: Some(Phase::Full),
        width: 5.0,
        height: 5.9,
    },
    Spread {
        kind: Kind::New,
        id: "new-moon",
        name: "New Moon",
        short: "A new intention",
        purpose: "The New Moon is the dark before a beginning. Five cards follow an intention as it grows, from the seed to the flower.",
        when: "It is open for three days around each New Moon.",
        cards: 5,
        area: false,
        moon: Some(Phase::New),
        width: 3.4,
        height: 5.3,
    },
];

pub fn named(id: &str) -> Option<&'static Spread> {
    SPREADS.iter().find(|s| s.id == id)
}

/// The chakras, from the root up: name, and what each is about.
pub const CHAKRAS: [(&str, &str); 7] = [
    ("Root", "Safety and ground: home, body and money."),
    (
        "Sacral",
        "Feeling and pleasure: desire, closeness and creativity.",
    ),
    ("Solar plexus", "Will and confidence: your power to act."),
    ("Heart", "Love: giving, receiving and forgiving."),
    ("Throat", "Your voice: saying what is true for you."),
    (
        "Third eye",
        "Insight: seeing clearly and trusting your intuition.",
    ),
    ("Crown", "Meaning: trust in something larger than you."),
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The twelve months that begin with the one `now` is in: "December 2026".
pub fn months(now: DateTime<Utc>) -> [String; 12] {
    let first = now.month0() as usize;
    std::array::from_fn(|i| {
        let month = first + i;
        let year = now.year() + i32::from(month >= 12);
        format!("{} {year}", MONTHS[month % 12])
    })
}

fn place(title: &str, asks: &str, role: Role, x: f64, y: f64) -> Place {
    Place {
        title: title.to_owned(),
        asks: asks.to_owned(),
        role,
        at: At {
            x,
            y,
            turned: false,
        },
    }
}

/// A point of an ellipse, `degrees` counter-clockwise from the right.
fn around(x: f64, y: f64, rx: f64, ry: f64, degrees: f64) -> (f64, f64) {
    let a = degrees.to_radians();
    let cut = |n: f64| (n * 1000.).round() / 1000.;
    (cut(x + rx * a.cos()), cut(y - ry * a.sin()))
}

/// A five-card cross: the middle, and what lies left, right, above and below.
mod cross {
    pub const MIDDLE: (f64, f64) = (1.7, 2.65);
    pub const LEFT: (f64, f64) = (0.5, 2.65);
    pub const RIGHT: (f64, f64) = (2.9, 2.65);
    pub const TOP: (f64, f64) = (1.7, 0.85);
    pub const BOTTOM: (f64, f64) = (1.7, 4.45);
}

impl Spread {
    /// The places in the order their cards are dealt.
    pub fn places(&self, now: DateTime<Utc>) -> Vec<Place> {
        match self.kind {
            Kind::Celtic => celtic(),
            Kind::Horseshoe => vec![
                place("The past", "What led up to this.", Role::Past, 0.5, 4.15),
                place(
                    "The present",
                    "How things are now.",
                    Role::Present,
                    0.7,
                    2.4,
                ),
                place(
                    "What is hidden",
                    "An influence you do not see, or would rather not see.",
                    Role::Hidden,
                    1.75,
                    0.95,
                ),
                place(
                    "The obstacle",
                    "What you have to get past.",
                    Role::Obstacle,
                    2.8,
                    0.85,
                ),
                place(
                    "Other people",
                    "What others bring to it, their attitude and their influence.",
                    Role::Others,
                    3.85,
                    0.95,
                ),
                place("What to do", "The best way to act.", Role::Advice, 4.9, 2.4),
                place(
                    "The outcome",
                    "Where it leads if you follow that advice.",
                    Role::Outcome,
                    5.1,
                    4.15,
                ),
            ],
            Kind::Career => {
                let ((mx, my), (lx, ly), (rx, ry)) = (cross::MIDDLE, cross::LEFT, cross::RIGHT);
                let ((bx, by), (tx, ty)) = (cross::BOTTOM, cross::TOP);
                vec![
                    place(
                        "Where you stand",
                        "Your position at work right now.",
                        Role::Stand,
                        mx,
                        my,
                    ),
                    place(
                        "The obstacle",
                        "What slows you down or blocks you.",
                        Role::Obstacle,
                        lx,
                        ly,
                    ),
                    place(
                        "Your strength",
                        "What you have going for you.",
                        Role::Strength,
                        rx,
                        ry,
                    ),
                    place("The next step", "What to do now.", Role::Advice, bx, by),
                    place(
                        "Where it leads",
                        "The direction this path supports.",
                        Role::Leads,
                        tx,
                        ty,
                    ),
                ]
            }
            Kind::Houses => deck::deck()
                .areas
                .iter()
                .enumerate()
                .map(|(i, area)| {
                    let (x, y) = around(3.6, 4.6, 3.1, 3.75, 195. + 30. * i as f64);
                    let mut covers = area.covers.clone();
                    if let Some(first) = covers.get_mut(0..1) {
                        first.make_ascii_uppercase();
                    }
                    place(&area.title, &format!("{covers}."), Role::House, x, y)
                })
                .collect(),
            Kind::Year => {
                let mut places: Vec<Place> = months(now)
                    .iter()
                    .enumerate()
                    .map(|(i, month)| {
                        let (x, y) = around(3.6, 4.6, 3.1, 3.75, 90. - 30. * i as f64);
                        let asks = if i == 0 {
                            "The rest of this month."
                        } else {
                            "What this month brings."
                        };
                        place(month, asks, Role::Month, x, y)
                    })
                    .collect();
                places.push(place(
                    "The theme of the year",
                    "The tone underneath all twelve months.",
                    Role::Year,
                    3.6,
                    4.6,
                ));
                places
            }
            Kind::Elements => {
                use deck::Element::{Air, Earth, Fire, Water};
                let ((mx, my), (lx, ly), (rx, ry)) = (cross::MIDDLE, cross::LEFT, cross::RIGHT);
                let ((bx, by), (tx, ty)) = (cross::BOTTOM, cross::TOP);
                vec![
                    place(
                        "Earth",
                        "Your practical life: body, money, work and home.",
                        Role::Element(Earth),
                        tx,
                        ty,
                    ),
                    place(
                        "Fire",
                        "Your drive: what you want and what moves you.",
                        Role::Element(Fire),
                        bx,
                        by,
                    ),
                    place(
                        "Air",
                        "Your thoughts: what is on your mind and what needs saying.",
                        Role::Element(Air),
                        rx,
                        ry,
                    ),
                    place(
                        "Water",
                        "Your feelings: what touches you and what you need.",
                        Role::Element(Water),
                        lx,
                        ly,
                    ),
                    place(
                        "Spirit",
                        "What holds the four together and gives them a direction.",
                        Role::Spirit,
                        mx,
                        my,
                    ),
                ]
            }
            Kind::Chakras => CHAKRAS
                .iter()
                .enumerate()
                .map(|(i, (title, asks))| {
                    let step = i as f64;
                    place(
                        title,
                        asks,
                        Role::Chakra(i),
                        0.5 + 1.05 * step,
                        3.2 - 0.39 * step,
                    )
                })
                .collect(),
            Kind::Shadow => vec![
                place(
                    "The face you show",
                    "How you want to be seen.",
                    Role::Mask,
                    0.5,
                    0.85,
                ),
                place(
                    "The shadow",
                    "What you keep out of sight, even from yourself.",
                    Role::Shadow,
                    1.7,
                    0.85,
                ),
                place(
                    "Where it comes from",
                    "What taught you to hide it.",
                    Role::Source,
                    2.9,
                    0.85,
                ),
                place(
                    "How it shows up",
                    "How it acts in your life when you are not looking.",
                    Role::Trigger,
                    0.5,
                    2.7,
                ),
                place(
                    "The gift in it",
                    "The strength you hid together with it.",
                    Role::Gift,
                    1.7,
                    2.7,
                ),
                place(
                    "Bringing it home",
                    "How to let it in.",
                    Role::Home,
                    2.9,
                    2.7,
                ),
            ],
            Kind::Majors => {
                let ((mx, my), (lx, ly), (rx, ry)) = (cross::MIDDLE, cross::LEFT, cross::RIGHT);
                let ((bx, by), (tx, ty)) = (cross::BOTTOM, cross::TOP);
                vec![
                    place(
                        "For",
                        "What speaks for it, and what you can rely on.",
                        Role::For,
                        lx,
                        ly,
                    ),
                    place(
                        "Against",
                        "What speaks against it, and what to be careful of.",
                        Role::Against,
                        rx,
                        ry,
                    ),
                    place(
                        "The judge",
                        "What to weigh, and how to decide.",
                        Role::Judge,
                        tx,
                        ty,
                    ),
                    place("The verdict", "What comes of it.", Role::Verdict, bx, by),
                    place(
                        "The key",
                        "What everything depends on. It is not drawn: it is the sum of the other four.",
                        Role::Key,
                        mx,
                        my,
                    ),
                ]
            }
            Kind::Full => {
                let spots =
                    [90., 30., -30., -90., -150., 150.].map(|a| around(2.5, 2.95, 1.95, 2.1, a));
                let words = [
                    (
                        "What comes to light",
                        "What this Full Moon shows you.",
                        Role::Revealed,
                    ),
                    (
                        "The harvest",
                        "What has grown since the New Moon.",
                        Role::Harvest,
                    ),
                    (
                        "What to release",
                        "What has done its work and can go.",
                        Role::Release,
                    ),
                    (
                        "What to be thankful for",
                        "What to see and appreciate.",
                        Role::Gratitude,
                    ),
                    (
                        "Still in shadow",
                        "What the light has not reached yet.",
                        Role::Unlit,
                    ),
                    (
                        "Carrying it on",
                        "How to take all this into the weeks ahead.",
                        Role::Carry,
                    ),
                ];
                words
                    .into_iter()
                    .zip(spots)
                    .map(|((title, asks, role), (x, y))| place(title, asks, role, x, y))
                    .collect()
            }
            Kind::New => {
                let ((mx, my), (lx, ly), (rx, ry)) = (cross::MIDDLE, cross::LEFT, cross::RIGHT);
                let ((bx, by), (tx, ty)) = (cross::BOTTOM, cross::TOP);
                vec![
                    place(
                        "The seed",
                        "What to plant, the intention of this cycle.",
                        Role::Seed,
                        bx,
                        by,
                    ),
                    place(
                        "The soil",
                        "What it stands on, and what to prepare.",
                        Role::Soil,
                        lx,
                        ly,
                    ),
                    place(
                        "The water",
                        "What feeds it and keeps it alive.",
                        Role::Water,
                        rx,
                        ry,
                    ),
                    place(
                        "The light",
                        "What brings it out into the open, and what to do.",
                        Role::Advice,
                        mx,
                        my,
                    ),
                    place(
                        "The bloom",
                        "What it can become by the next Full Moon.",
                        Role::Bloom,
                        tx,
                        ty,
                    ),
                ]
            }
        }
    }
}

fn celtic() -> Vec<Place> {
    let mut places = vec![
        place(
            "The heart of it",
            "Where you stand now, and what this is really about.",
            Role::Heart,
            1.9,
            3.5,
        ),
        place(
            "What crosses you",
            "The challenge: what stands in the way or pulls against you.",
            Role::Challenge,
            1.9,
            3.5,
        ),
        place(
            "What you reach for",
            "Your aim, or the best that can come of this as things are.",
            Role::Aim,
            1.9,
            1.65,
        ),
        place(
            "What lies beneath",
            "The root: what this grew out of.",
            Role::Root,
            1.9,
            5.35,
        ),
        place(
            "What is passing",
            "The recent past, an influence on its way out.",
            Role::Passing,
            0.5,
            3.5,
        ),
        place(
            "What is coming",
            "The near future, the next influence to arrive.",
            Role::Coming,
            3.3,
            3.5,
        ),
        place(
            "You in this",
            "Your own attitude and your part in it.",
            Role::You,
            4.6,
            6.15,
        ),
        place(
            "Around you",
            "The people and the setting that shape this.",
            Role::Around,
            4.6,
            4.38,
        ),
        place(
            "Hopes and fears",
            "What you wish for and what you worry about, often the same thing.",
            Role::HopesFears,
            4.6,
            2.62,
        ),
        place(
            "The outcome",
            "Where all of this leads if it goes on as it is.",
            Role::Outcome,
            4.6,
            0.85,
        ),
    ];
    places[1].at.turned = true;
    places
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap()
    }

    #[test]
    fn every_spread_has_the_cards_it_says() {
        let mut ids = std::collections::HashSet::new();
        for spread in &SPREADS {
            assert_eq!(spread.places(now()).len(), spread.cards, "{}", spread.id);
            assert!(ids.insert(spread.id));
            assert_eq!(named(spread.id).map(|s| s.id), Some(spread.id));
        }
        assert!(named("three").is_none());
    }

    /// Cards lie on the table and next to each other. Only the card that
    /// crosses the Celtic Cross's first lies on another.
    #[test]
    fn no_card_hides_another_or_hangs_off_the_table() {
        let half = |at: At| {
            if at.turned {
                (5. / 6., 0.5)
            } else {
                (0.5, 5. / 6.)
            }
        };
        for spread in &SPREADS {
            let places = spread.places(now());
            for (i, a) in places.iter().enumerate() {
                let (w, h) = half(a.at);
                assert!(
                    a.at.x - w >= -0.02
                        && a.at.x + w <= spread.width + 0.02
                        && a.at.y - h >= -0.02
                        && a.at.y + h <= spread.height + 0.02,
                    "{}: {} hangs off the table",
                    spread.id,
                    a.title
                );
                for b in &places[i + 1..] {
                    if spread.kind == Kind::Celtic
                        && a.role == Role::Heart
                        && b.role == Role::Challenge
                    {
                        continue;
                    }
                    let (bw, bh) = half(b.at);
                    let apart = (a.at.x - b.at.x).abs() >= w + bw - 0.02
                        || (a.at.y - b.at.y).abs() >= h + bh - 0.02;
                    assert!(apart, "{}: {} lies on {}", spread.id, b.title, a.title);
                }
            }
        }
    }

    #[test]
    fn the_year_begins_with_the_month_it_is_drawn_in() {
        let m = months(now());
        assert_eq!(m[0], "December 2026");
        assert_eq!(m[1], "January 2027");
        assert_eq!(m[11], "November 2027");
        let june = months(Utc.with_ymd_and_hms(2027, 6, 30, 23, 59, 59).unwrap());
        assert_eq!(june[0], "June 2027");
        assert_eq!(june[7], "January 2028");
    }

    #[test]
    fn the_houses_begin_under_the_ascendant_and_run_counter_clockwise() {
        let places = named("houses").unwrap().places(now());
        // The first house on the left, the fourth below, the seventh on the
        // right, the tenth above.
        assert!(places[0].at.x < 1. && places[0].at.y > 4.6);
        assert!(places[3].at.y > 7.);
        assert!(places[6].at.x > 6. && places[6].at.y < 4.6);
        assert!(places[9].at.y < 1.5);
        assert_eq!(places[9].title, "Career & reputation");
        assert_eq!(places[9].asks, "Career, ambition, reputation and standing.");
    }

    #[test]
    fn the_words_keep_the_house_style() {
        for spread in &SPREADS {
            let places = spread.places(now());
            let words = places
                .iter()
                .flat_map(|p| [p.title.clone(), p.asks.clone()])
                .chain([spread.name, spread.purpose, spread.when].map(str::to_owned));
            for text in words {
                assert!(!text.contains([';', '!', '—', '–']), "{text}");
            }
        }
    }
}
