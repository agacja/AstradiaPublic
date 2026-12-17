//! A spread read: each card by the place it lies in, and the cards together.
//!
//! A card is read by three things: what it means, which way up it lies, and
//! what its place asks. Its own sentence for that kind of place comes first
//! (`deck::Voice`), then what it means for a card this kind or this hard to
//! lie there (`words`), and where the spread is about an area of life, what
//! its suit and rank do in that area. The cards together are read by the pairs
//! each spread is made of, by how their elements stand to each other, and by
//! what leads, what is missing and what comes twice.
use super::{
    deck::{self, Area, Deck, Dignity, Drawn, Element, Tone},
    moon::Window,
    spreads::{self, Kind, Place, Role, Spread},
    words::{self, Mark},
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct Section {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub when: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct MarkOut {
    pub kind: Mark,
    pub text: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardOut {
    pub number: usize,
    pub place: String,
    pub asks: String,
    pub name: &'static str,
    pub reversed: bool,
    pub image: &'static str,
    pub mark: MarkOut,
    /// What the card says in this place, in a sentence or two.
    pub headline: String,
    /// What the card means anywhere.
    pub meaning: &'static str,
    /// What it means for such a card to lie here.
    pub here: String,
    /// What to do with it. Empty when the headline is the advice.
    pub advice: &'static str,
    pub question: &'static str,
    pub picture: &'static str,
    /// What the reading rests on.
    pub why: String,
}

#[derive(Debug, Serialize)]
pub struct SpreadOut {
    pub id: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Reading {
    pub spread: SpreadOut,
    /// The area of life it was asked about: "Career & reputation".
    pub about: Option<&'static str>,
    pub headline: String,
    /// How the cards speak to each other.
    pub story: Vec<Section>,
    /// What leads, what is missing and what comes twice.
    pub balance: String,
    pub advice: Vec<Step>,
    pub cards: Vec<CardOut>,
}

/// What the cards are read with besides themselves.
pub struct Context {
    pub area: Option<&'static Area>,
    pub now: DateTime<Utc>,
    /// The Moon the spread waited for.
    pub moon: Option<Window>,
}

const NUMBERS: [&str; 14] = [
    "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "thirteen",
];

fn number(n: usize) -> &'static str {
    NUMBERS.get(n).copied().unwrap_or("many")
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|c| c.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn ordinal(n: usize) -> String {
    let end = match n {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// "A", "A and B", "A, B and C".
fn list<T: AsRef<str>>(words: &[T]) -> String {
    match words {
        [] => String::new(),
        [one] => one.as_ref().to_owned(),
        [head @ .., last] => {
            let head: Vec<&str> = head.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", head.join(", "), last.as_ref())
        }
    }
}

/// A sentence that may begin with a card's name.
macro_rules! said {
    ($($part:tt)*) => {
        capital(&format!($($part)*))
    };
}

/// The text with its sentences joined by one space, the empty ones left out.
fn join<const N: usize>(parts: [String; N]) -> String {
    let parts: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    parts.join(" ")
}

/// "the Moon", "Mercury".
fn planet(name: &str) -> String {
    match name {
        "Sun" | "Moon" => format!("the {name}"),
        _ => name.to_owned(),
    }
}

/// An area in a sentence: "love and partnerships".
fn named(area: &Area) -> String {
    let title = area.title.replace(" & ", " and ");
    let mut letters = title.chars();
    letters
        .next()
        .map(|c| c.to_lowercase().chain(letters).collect())
        .unwrap_or_default()
}

/// How a card stands to a house: at home when it is the Major Arcana card of
/// the house's own sign or ruler, otherwise by its element. A planet's card
/// has no element.
enum Affinity {
    Home,
    By(Dignity),
    Planet,
}

fn affinity(d: &Drawn, area: &Area) -> Affinity {
    if d.card.correspondence.as_ref() == Some(&area.sign)
        || d.card.correspondence.as_ref() == Some(&area.ruler)
    {
        return Affinity::Home;
    }
    d.card
        .element
        .map_or(Affinity::Planet, |e| Affinity::By(e.to(area.element)))
}

/// A house's strength: its card's tone first, then how the card stands to it.
fn house_score(d: &Drawn, area: &Area) -> i32 {
    let fit = match affinity(d, area) {
        Affinity::Home => 3,
        Affinity::By(Dignity::Same) => 2,
        Affinity::By(Dignity::Friendly) | Affinity::Planet => 1,
        Affinity::By(Dignity::Neutral) => 0,
        Affinity::By(Dignity::Contrary) => -2,
    };
    d.tone().score() * 4 + fit
}

/// How an element's place is doing: its card's tone, and how the card's own
/// element stands to it.
fn element_score(d: &Drawn, element: Element) -> i32 {
    let fit = match d.card.element.map(|e| e.to(element)) {
        Some(Dignity::Same) => 2,
        Some(Dignity::Friendly) | None => 1,
        Some(Dignity::Neutral) => 0,
        Some(Dignity::Contrary) => -2,
    };
    d.tone().score() * 2 + fit
}

/// An element's state: 0 strong, 1 in between, 2 strained. Only a kind card
/// makes it strong, and a hard one always strains it.
fn element_state(d: &Drawn, element: Element) -> usize {
    match (d.tone(), element_score(d, element)) {
        (Tone::Light, 2..) => 0,
        (Tone::Heavy, _) | (_, ..=-2) => 2,
        _ => 1,
    }
}

/// A chakra's state: 0 open, 1 needs care, 2 blocked. A reversed card turns
/// inward, so only a kind one is open then.
fn chakra_state(d: &Drawn) -> usize {
    match (d.tone(), d.reversed) {
        (Tone::Light, _) => 0,
        (Tone::Mixed, false) => 1,
        (Tone::Mixed, true) | (Tone::Heavy, _) => 2,
    }
}

/// What a suit and its rank do in an area of life, or a Major Arcana card's
/// archetype there.
fn lens(deck: &Deck, d: &Drawn, area: &Area) -> String {
    let (Some(suit), Some(rank)) = (d.card.suit, deck.rank(d.card)) else {
        return format!(
            "{} {} for {}. Here that is about {}.",
            d.card.name,
            stands(d),
            d.card.theme.as_deref().unwrap_or_default(),
            area.covers
        );
    };
    format!(
        "In {}, {} are about {}. The {} {}.",
        named(area),
        suit.name(),
        deck.suit_in(suit, area),
        rank.name,
        rank.effect
    )
}

/// "stands", or "stand" for the one card that is two people.
fn stands(d: &Drawn) -> &'static str {
    if d.card.name == "The Lovers" {
        "stand"
    } else {
        "stands"
    }
}

/// What the reading of a card rests on: its rank and suit, or its planet,
/// sign or element.
fn why(deck: &Deck, d: &Drawn) -> String {
    let mut text = match (d.card.suit, deck.rank(d.card), d.card.element) {
        (Some(suit), Some(rank), Some(element)) => format!(
            "{} stand for {}. {} are the suit of {}.",
            rank.plural,
            rank.meaning,
            suit.name(),
            element.name()
        ),
        _ => format!(
            "{} {} the card of {}, one of the twenty-two Major Arcana.",
            d.card.name,
            if d.card.name == "The Lovers" {
                "are"
            } else {
                "is"
            },
            planet(d.card.correspondence.as_deref().unwrap_or_default())
        ),
    };
    if d.reversed {
        text.push_str(" Reversed, its energy is blocked, delayed or turned inward.");
    }
    text
}

/// Which side of a card is the one to hope for: upright, unless it is the harder.
fn hopeful_side(d: &Drawn) -> bool {
    d.card.voice(true).tone > d.card.voice(false).tone
}

/// The card's own sentence for a place.
fn headline(role: Role, d: &Drawn) -> String {
    let v = d.voice();
    match role {
        Role::Heart
        | Role::You
        | Role::Present
        | Role::House
        | Role::Month
        | Role::Element(_)
        | Role::Spirit
        | Role::Chakra(_)
        | Role::Mask
        | Role::Stand
        | Role::Revealed => v.now.clone(),
        Role::Root | Role::Passing | Role::Past | Role::Source | Role::Soil => v.from.clone(),
        Role::Challenge
        | Role::Obstacle
        | Role::Shadow
        | Role::Trigger
        | Role::Against
        | Role::Release => v.block.clone(),
        Role::Strength | Role::Gift | Role::For | Role::Harvest | Role::Gratitude | Role::Water => {
            v.gift.clone()
        }
        Role::Aim
        | Role::Coming
        | Role::Outcome
        | Role::Year
        | Role::Verdict
        | Role::Leads
        | Role::Bloom => v.ahead.clone(),
        Role::Advice | Role::Judge | Role::Home | Role::Carry | Role::Seed => d.advice().to_owned(),
        Role::Hidden | Role::Unlit => match v.tone {
            Tone::Light => v.gift.clone(),
            Tone::Mixed => v.from.clone(),
            Tone::Heavy => v.block.clone(),
        },
        Role::Around => format!("Around you it is about {}.", d.short()),
        Role::Others => format!("What other people bring to this is {}.", d.short()),
        Role::HopesFears => {
            let side = hopeful_side(d);
            format!(
                "Hope and fear meet in this card. On the side of hope is {}, and on the side of fear is {}.",
                d.card.short(side),
                d.card.short(!side)
            )
        }
        Role::Key => format!(
            "Everything depends on {}.",
            d.card.theme.as_deref().unwrap_or_default()
        ),
    }
}

/// What to do with a card in its place: its own advice, unless it is a good
/// thing in the way.
fn advice(role: Role, d: &Drawn) -> &'static str {
    match words::overdone(role) {
        Some(text) if d.tone() == Tone::Light => text,
        _ => d.advice(),
    }
}

/// Whether a place's headline is the card's advice itself.
fn is_advice(role: Role) -> bool {
    matches!(
        role,
        Role::Advice | Role::Judge | Role::Home | Role::Carry | Role::Seed
    )
}

/// The mark of a card in its place, and what it means for it to lie there.
fn here(deck: &Deck, i: usize, role: Role, d: &Drawn, at: &Table) -> (Mark, &'static str, String) {
    let (mark, label, text) = words::say(role, d.tone());
    match role {
        Role::HopesFears => {
            let hope = d.reversed == hopeful_side(d);
            let (mark, label, louder) = if hope {
                (Mark::Flow, "Hope is louder", "hope")
            } else {
                (Mark::Test, "Fear is louder", "fear")
            };
            (
                mark,
                label,
                format!(
                    "As the card lies, {louder} is the louder of the two at the moment. Often they are one wish seen from both sides, so ask which of them you are acting from."
                ),
            )
        }
        Role::Month => {
            let focus = match (d.card.suit, deck.rank(d.card), d.card.element) {
                (Some(suit), Some(rank), Some(element)) => format!(
                    "{} make it a month of {}, and the {} {}.",
                    suit.name(),
                    deck.focus(element),
                    rank.name,
                    rank.effect
                ),
                _ => format!(
                    "A Major Arcana card makes this a month to remember. It is about {}.",
                    d.card.theme.as_deref().unwrap_or_default()
                ),
            };
            let what = words::MONTHS[d.tone().index()][i % 4];
            (mark, label, format!("{focus} {what}"))
        }
        Role::House => {
            let Some(area) = deck.areas.get(i) else {
                return (mark, label, text.to_owned());
            };
            let fit = match affinity(d, area) {
                Affinity::Home => {
                    "The card belongs to this house, so it speaks with special weight here."
                }
                Affinity::By(Dignity::Same) => {
                    "Its element is at home here, so what it says shows quickly."
                }
                Affinity::By(Dignity::Friendly) => {
                    "Its element helps this house, so things move easily."
                }
                Affinity::By(Dignity::Contrary) => {
                    "Its element works against this house, so expect some friction before it settles."
                }
                Affinity::By(Dignity::Neutral) => "",
                Affinity::Planet => {
                    "It is a planet's card, and it turns this part of your life rather than nudging it."
                }
            };
            (
                mark,
                label,
                join([
                    words::HOUSES[d.tone().index()][i % 4].to_owned(),
                    lens(deck, d, area),
                    fit.to_owned(),
                ]),
            )
        }
        Role::Element(element) => {
            let state = element_state(d, element);
            let (mark, label) = [
                (Mark::Flow, "Strong"),
                (Mark::Rest, "In between"),
                (Mark::Test, "Strained"),
            ][state];
            let name = element.name();
            let dignity = match d.card.element.map(|e| (e, e.to(element))) {
                Some((_, Dignity::Same)) => format!(
                    "{} card lies in the place of {name}, so this part of you is wide awake.",
                    if matches!(element, Element::Air | Element::Earth) {
                        format!("An {name}")
                    } else {
                        format!("A {name}")
                    }
                ),
                Some((e, Dignity::Friendly)) => format!(
                    "{} feeds {name}, so this part of you gets what it needs from another.",
                    e.name()
                ),
                Some((e, Dignity::Contrary)) => format!(
                    "{} works against {name}, so this part of you is held down by another.",
                    e.name()
                ),
                Some((e, Dignity::Neutral)) => format!(
                    "{} leaves {name} alone, so this part of you runs on its own.",
                    e.name()
                ),
                None => "A planet's card lies here, so this part of you is going through something larger than a mood.".to_owned(),
            };
            let feed = words::FEED[element_index(element)][state];
            (mark, label, format!("{dignity} {feed}"))
        }
        Role::Spirit => (mark, label, text.to_owned()),
        Role::Chakra(c) => {
            let state = chakra_state(d);
            let (mark, label) = [
                (Mark::Flow, "Open"),
                (Mark::Rest, "Needs care"),
                (Mark::Test, "Blocked"),
            ][state];
            (mark, label, words::CHAKRAS[c][state].to_owned())
        }
        Role::Key => (mark, label, join([at.sum.clone(), text.to_owned()])),
        _ => {
            let area = at.area.map(|a| lens(deck, d, a)).unwrap_or_default();
            (mark, label, join([text.to_owned(), area]))
        }
    }
}

fn element_index(element: Element) -> usize {
    match element {
        Element::Fire => 0,
        Element::Water => 1,
        Element::Air => 2,
        Element::Earth => 3,
    }
}

/// How two cards stand to each other by their elements, nothing when they
/// leave each other alone. `way` is which of the ways of saying it to use.
fn link(a: &Drawn, b: &Drawn, way: usize) -> String {
    let way = way % 3;
    match (a.card.element, b.card.element) {
        (Some(x), Some(y)) => {
            let text = match x.to(y) {
                Dignity::Same => words::SAME[way],
                Dignity::Friendly => words::FRIENDLY[way],
                Dignity::Contrary => words::CONTRARY[way],
                Dignity::Neutral => return String::new(),
            };
            text.replace("{x}", x.name()).replace("{y}", y.name())
        }
        (None, _) => turns(a, way),
        (_, None) => turns(b, way),
    }
}

/// A planet's card turns a matter.
fn turns(d: &Drawn, way: usize) -> String {
    let planet = planet(d.card.correspondence.as_deref().unwrap_or_default());
    let text = words::PLANET[way]
        .replace("{card}", &d.label())
        .replace("{planet}", &planet);
    capital(&text)
}

/// The average of the tones: 0 good, 1 mixed, 2 hard.
fn mood(cards: &[&Drawn]) -> usize {
    let total: i32 = cards.iter().map(|d| d.tone().score()).sum();
    let third = cards.len() as i32;
    match total * 3 {
        n if n >= third => 0,
        n if n <= -third => 2,
        _ => 1,
    }
}

/// The cards on the table with what they are read by.
struct Table<'a> {
    spread: &'static Spread,
    places: &'a [Place],
    drawn: &'a [Drawn],
    area: Option<&'static Area>,
    moon: Option<Window>,
    /// How the Major Arcana spread's fifth card was found.
    sum: String,
}

impl Table<'_> {
    fn card(&self, i: usize) -> &Drawn {
        &self.drawn[i]
    }

    fn name(&self, i: usize) -> String {
        self.drawn[i].label()
    }

    fn tone(&self, i: usize) -> usize {
        self.drawn[i].tone().index()
    }

    fn pair(&self, table: &[[&'static str; 3]; 3], a: usize, b: usize) -> String {
        table[self.tone(a)][self.tone(b)].to_owned()
    }

    /// How two cards stand to each other, said in one of three ways.
    fn link(&self, a: usize, b: usize, way: usize) -> String {
        link(self.card(a), self.card(b), way)
    }

    /// The place with the highest score and the one with the lowest, the
    /// first of each.
    fn extremes(&self, of: usize, score: impl Fn(usize) -> i32) -> (usize, usize) {
        let mut best = 0;
        let mut worst = 0;
        for i in 1..of {
            if score(i) > score(best) {
                best = i;
            }
            if score(i) < score(worst) {
                worst = i;
            }
        }
        (best, worst)
    }

    /// What an outcome has to do with what stood in the way of it.
    fn through(&self, outcome: usize, obstacle: usize) -> String {
        let (o, b) = (self.card(outcome), self.card(obstacle));
        if o.card.suit.is_some() && o.card.suit == b.card.suit {
            "It is of the same suit as what stands in the way, so the road there leads through it."
                .to_owned()
        } else if o.card.is_major() {
            "It is a Major Arcana card, so this leads to something larger than the everyday."
                .to_owned()
        } else if b.card.is_major() {
            "What stands in the way is a Major Arcana card and the outcome is not, so the obstacle is larger than what comes after it.".to_owned()
        } else {
            match b.card.element.zip(o.card.element).map(|(x, y)| x.to(y)) {
                Some(Dignity::Contrary) => "Its element works against the one that stands in the way, so it comes when that is dealt with.".to_owned(),
                Some(Dignity::Friendly) => "Its element is fed by the one that stands in the way, so even the obstacle is of use.".to_owned(),
                _ => "What stands in the way has little to do with where it leads, so do not let it hold all your attention.".to_owned(),
            }
        }
    }
}

fn section(title: &str, text: String) -> Section {
    Section {
        title: title.to_owned(),
        text,
    }
}

/// The headline, the story and the steps of advice.
type Told = (String, Vec<Section>, Vec<(String, usize)>);

fn celtic(t: &Table) -> Told {
    let hope = t.card(8);
    let fears = usize::from(hope.reversed != hopeful_side(hope));
    let headline = join([
        words::ARC[t.tone(0)][t.tone(9)].to_owned(),
        format!(
            "At the heart is {}, {} crosses it, and it leads to {}.",
            t.name(0),
            t.name(1),
            t.name(9)
        ),
    ]);
    let story = vec![
        section(
            "The heart and the challenge",
            join([
                said!(
                    "{} is where you stand, and {} crosses it.",
                    t.name(0),
                    t.name(1)
                ),
                t.pair(&words::HEART, 0, 1),
                t.link(0, 1, 0),
            ]),
        ),
        section(
            "What you want and where it comes from",
            join([
                said!(
                    "{} is what you reach for, and {} is what it grew out of.",
                    t.name(2),
                    t.name(3)
                ),
                t.pair(&words::AIM, 2, 3),
                t.link(2, 3, 1),
            ]),
        ),
        section(
            "What is leaving and what is coming",
            join([
                said!("{} is passing, and {} is on its way.", t.name(4), t.name(5)),
                t.pair(&words::PASSING, 4, 5),
                t.link(4, 5, 2),
            ]),
        ),
        section(
            "You and what is around you",
            join([
                said!(
                    "{} is your part in it, and {} is what surrounds you.",
                    t.name(6),
                    t.name(7)
                ),
                t.pair(&words::YOU, 6, 7),
                t.link(6, 7, 3),
            ]),
        ),
        section(
            "Hopes, fears and the outcome",
            join([
                said!(
                    "{} holds your hopes and fears, and {} is where it leads.",
                    t.name(8),
                    t.name(9)
                ),
                words::HOPE[fears][t.tone(9)].to_owned(),
                t.through(9, 1),
            ]),
        ),
    ];
    let advice = vec![
        ("To get past the challenge".to_owned(), 1),
        ("For you".to_owned(), 6),
        ("Looking ahead".to_owned(), 9),
    ];
    (headline, story, advice)
}

fn horseshoe(t: &Table) -> Told {
    let headline = join([
        words::ARC[t.tone(1)][t.tone(6)].to_owned(),
        said!(
            "{} is how things are, and {} is where they lead if you follow the advice.",
            t.name(1),
            t.name(6)
        ),
    ]);
    let story = vec![
        section(
            "From the past to the present",
            join([
                said!(
                    "{} lies behind you, and {} is how it is now.",
                    t.name(0),
                    t.name(1)
                ),
                t.pair(&words::BEGAN, 0, 1),
                t.link(0, 1, 0),
            ]),
        ),
        section(
            "What is hidden and what stands in the way",
            join([
                said!(
                    "{} works out of sight, and {} stands in the way.",
                    t.name(2),
                    t.name(3)
                ),
                t.pair(&words::HIDDEN, 2, 3),
                t.link(2, 3, 1),
            ]),
        ),
        section(
            "Other people and what to do",
            join([
                said!(
                    "{} is what others bring, and {} is the advice.",
                    t.name(4),
                    t.name(5)
                ),
                words::OTHERS[t.tone(4)].to_owned(),
                t.link(4, 5, 2),
            ]),
        ),
        section(
            "Where it leads",
            join([
                said!("{} is the outcome.", t.name(6)),
                t.through(6, 3),
                t.link(5, 6, 3),
            ]),
        ),
    ];
    let advice = vec![
        ("To get past the obstacle".to_owned(), 3),
        ("What to do".to_owned(), 5),
        ("Looking ahead".to_owned(), 6),
    ];
    (headline, story, advice)
}

fn career(t: &Table) -> Told {
    let headline = join([
        words::ARC[t.tone(0)][t.tone(4)].to_owned(),
        format!(
            "At work you stand with {}, and {} shows the next step.",
            t.name(0),
            t.name(3)
        ),
    ]);
    let story = vec![
        section(
            "Where you stand and what blocks you",
            join([
                said!(
                    "{} is where you stand, and {} blocks you.",
                    t.name(0),
                    t.name(1)
                ),
                t.pair(&words::WORK, 0, 1),
                t.link(0, 1, 0),
            ]),
        ),
        section(
            "What you have and what to do",
            join([
                said!(
                    "{} is your strength, and {} is the next step.",
                    t.name(2),
                    t.name(3)
                ),
                words::STRENGTH[t.tone(2)].to_owned(),
                t.link(2, 3, 1),
            ]),
        ),
        section(
            "Where it leads",
            join([
                said!("{} is where this path goes.", t.name(4)),
                t.through(4, 1),
            ]),
        ),
    ];
    let advice = vec![
        ("To get past the obstacle".to_owned(), 1),
        ("The next step".to_owned(), 3),
        ("Looking ahead".to_owned(), 4),
    ];
    (headline, story, advice)
}

/// A part of life made of a few houses, with what to say when they are good,
/// mixed and hard.
const PARTS: [(&str, [usize; 3], [&str; 3]); 4] = [
    (
        "You, your home and your inner life",
        [1, 4, 12],
        [
            "You have firm ground inside. You can trust how you feel about yourself and your home.",
            "Inside it changes from day to day. Some quiet, and a little order at home, help more than you think.",
            "Inside there is strain. Be gentle with yourself before you take on anything else.",
        ],
    ),
    (
        "Love and closeness",
        [5, 7, 8],
        [
            "Love and closeness go well. Let people near.",
            "In love there is something to talk about. It goes better spoken than guessed.",
            "Love asks for care. Do not decide anything in the heat of it.",
        ],
    ),
    (
        "Work, money and health",
        [2, 6, 10],
        [
            "Work and money are in good hands, and your efforts show.",
            "Work and money need attention. Some of it goes well, and some of it waits for a decision.",
            "Work, money or health is a strain. Put one thing in order, the most practical one.",
        ],
    ),
    (
        "Other people and the wider world",
        [3, 9, 11],
        [
            "Friends, learning and travel carry you. Say yes to invitations.",
            "Among people, and in your plans, things are open. Ask before you assume.",
            "Talk, plans or friendships are bumpy. Check what was really said.",
        ],
    ),
];

fn houses(t: &Table, deck: &Deck) -> Told {
    let score = |i: usize| house_score(t.card(i), &deck.areas[i]);
    let (best, worst) = t.extremes(12, score);
    let light = t.drawn.iter().filter(|d| d.tone() == Tone::Light).count();
    let heavy = t.drawn.iter().filter(|d| d.tone() == Tone::Heavy).count();
    let (high, low) = (named(&deck.areas[best]), named(&deck.areas[worst]));
    let headline = if best == worst {
        "All twelve areas of your life stand about even, so begin with the one that matters most to you."
            .to_owned()
    } else if light >= 7 {
        format!("Most of your life is going well, above all {high}. Look after {low}.")
    } else if heavy >= 5 {
        format!(
            "A good deal asks for care at the moment, {low} most of all. Your strength is in {high}."
        )
    } else {
        format!(
            "It is a mixed picture. The brightest part is {high}, and the part that asks for care is {low}."
        )
    };
    let mut story: Vec<Section> = PARTS
        .iter()
        .map(|(title, houses, texts)| {
            let cards: Vec<&Drawn> = houses.iter().map(|h| t.card(h - 1)).collect();
            let names: Vec<String> = houses
                .iter()
                .map(|&h| format!("{} in the {}", t.name(h - 1), ordinal(h)))
                .collect();
            section(
                title,
                format!("{} Here lie {}.", texts[mood(&cards)], list(&names)),
            )
        })
        .collect();
    let home: Vec<String> = (0..12)
        .filter(|&i| matches!(affinity(t.card(i), &deck.areas[i]), Affinity::Home))
        .map(|i| format!("{} in the {}", t.name(i), ordinal(deck.areas[i].house)))
        .collect();
    if !home.is_empty() {
        story.push(section(
            "Where the cards speak loudest",
            format!(
                "{} {} at home there, so what {} counts double.",
                capital(&list(&home)),
                if home.len() == 1 { "is" } else { "are" },
                if home.len() == 1 {
                    "it says"
                } else {
                    "they say"
                }
            ),
        ));
    }
    // Where every area stands even, the advice is for you and for those close to you.
    let advice = if best == worst {
        [0, 6]
            .map(|i| (format!("To look after {}", named(&deck.areas[i])), i))
            .to_vec()
    } else {
        vec![
            (format!("To enjoy {high}"), best),
            (format!("To look after {low}"), worst),
        ]
    };
    (headline, story, advice)
}

/// "December 2026" without its year.
fn month_only(title: &str) -> &str {
    title.split(' ').next().unwrap_or(title)
}

fn year(t: &Table) -> Told {
    // A month's weight: its tone, and more of it for a Major Arcana card.
    let score = |i: usize| {
        let d = t.card(i);
        d.tone().score() * if d.card.is_major() { 3 } else { 2 }
    };
    let (best, worst) = t.extremes(12, score);
    let (high, low) = (&t.places[best].title, &t.places[worst].title);
    let kind = ["A kind year", "A year of choices", "A year of change"][t.tone(12)];
    let headline = if best == worst {
        format!("{kind}, and no month stands far above or below the others.")
    } else if t.card(worst).tone() == Tone::Heavy {
        format!("{kind}, with {high} as its high point and {low} as the month to go gently.")
    } else {
        format!("{kind}, with {high} as its high point and no month that is really hard.")
    };
    let mut story = vec![section(
        "The theme",
        join([
            said!("{} is the card of the year.", t.name(12)),
            t.card(12).voice().now.clone(),
            words::say(Role::Year, t.card(12).tone()).2.to_owned(),
        ]),
    )];
    const STRETCH: [&str; 3] = [
        "A good stretch. Put the things that matter here.",
        "A mixed stretch. Keep your plans flexible.",
        "A demanding stretch. Keep it free of extra load.",
    ];
    for quarter in 0..4 {
        let first = quarter * 3;
        let cards: Vec<&Drawn> = (first..first + 3).map(|i| t.card(i)).collect();
        let names: Vec<String> = (first..first + 3)
            .map(|i| format!("{} in {}", t.name(i), month_only(&t.places[i].title)))
            .collect();
        story.push(section(
            &format!("{} to {}", t.places[first].title, t.places[first + 2].title),
            format!("{} It brings {}.", STRETCH[mood(&cards)], list(&names)),
        ));
    }
    let turns: Vec<&str> = (0..12)
        .filter(|&i| t.card(i).card.is_major())
        .map(|i| t.places[i].title.as_str())
        .collect();
    story.push(section(
        "Turning points",
        match turns.len() {
            0 => "No Major Arcana card falls on a month, so the year is made of everyday steps, and they are yours to take.".to_owned(),
            1 => format!("The one Major Arcana card falls on {}, and that is the turning point of your year.", turns[0]),
            _ => format!("The Major Arcana cards fall on {}, and those are the turning points of your year.", list(&turns)),
        },
    ));
    let mut advice = vec![
        ("For the whole year".to_owned(), 12),
        (format!("In {high}"), best),
    ];
    if best != worst {
        advice.push((format!("In {low}"), worst));
    }
    (headline, story, advice)
}

/// The four elements in the order of the spread's places, with what each is
/// in a sentence.
const PLACES: [(Element, &str); 4] = [
    (Element::Earth, "practical life"),
    (Element::Fire, "drive"),
    (Element::Air, "mind"),
    (Element::Water, "heart"),
];

fn elements(t: &Table) -> Told {
    let score = |i: usize| element_score(t.card(i), PLACES[i].0);
    let (best, worst) = t.extremes(4, score);
    let headline = if score(best) == score(worst) {
        "Your four elements stand about even, so listen to what holds them together.".to_owned()
    } else {
        format!(
            "Your {} is strongest right now, and your {} needs you most.",
            PLACES[best].1, PLACES[worst].1
        )
    };
    let scale = |a: usize, b: usize, texts: [&str; 3]| {
        let difference = score(a) - score(b);
        texts[if difference >= 2 {
            0
        } else if difference <= -2 {
            2
        } else {
            1
        }]
        .to_owned()
    };
    let story = vec![
        section(
            "What you want and what you feel",
            join([
                said!("{} lies in Fire and {} in Water.", t.name(1), t.name(3)),
                scale(
                    1,
                    3,
                    [
                        "What you want is louder than what you feel, so ask the quieter one before you act.",
                        "What you want and what you feel can go together right now.",
                        "What you feel is stronger than what you want. Act on one small wish, so that the feeling has somewhere to go.",
                    ],
                ),
                t.link(1, 3, 0),
            ]),
        ),
        section(
            "What you think and what you do",
            join([
                said!("{} lies in Air and {} in Earth.", t.name(2), t.name(0)),
                scale(
                    2,
                    0,
                    [
                        "Your head is ahead of your hands. Do one of the things you have been thinking about.",
                        "What you think and what you do go hand in hand.",
                        "Your hands are ahead of your head. Stop for a moment and ask whether it still makes sense.",
                    ],
                ),
                t.link(2, 0, 1),
            ]),
        ),
        section(
            "What holds it together",
            join([
                said!("{} lies in the middle, as Spirit.", t.name(4)),
                t.card(4).voice().gift.clone(),
                words::say(Role::Spirit, t.card(4).tone()).2.to_owned(),
            ]),
        ),
    ];
    let mut advice = vec![(format!("For your {}", PLACES[worst].1), worst)];
    if best != worst {
        advice.push((format!("To use your {}", PLACES[best].1), best));
    }
    advice.push(("To hold it together".to_owned(), 4));
    (headline, story, advice)
}

fn chakras(t: &Table) -> Told {
    let state = |i: usize| chakra_state(t.card(i));
    // Open first, then by how kind the card is.
    let (best, worst) = t.extremes(7, |i| -(state(i) as i32) * 4 + t.card(i).tone().score());
    let name = |i: usize| spreads::CHAKRAS[i].0.to_lowercase();
    let open = (0..7).filter(|&i| state(i) == 0).count();
    let headline = match open {
        7 => "All seven of your centres are open. Enjoy it, and share it.".to_owned(),
        0 => format!(
            "None of your seven centres is fully open right now. Start with the {}, and with something small and kind.",
            name(worst)
        ),
        1 => format!(
            "One of your seven centres is open, the {}. The {} needs you most.",
            name(best),
            name(worst)
        ),
        n => format!(
            "{} of your seven centres are open. You are strongest at the {}, and the {} needs you most.",
            capital(number(n)),
            name(best),
            name(worst)
        ),
    };
    let mood_of = |range: std::ops::Range<usize>| {
        let total: i32 = range.map(|i| 1 - state(i) as i32).sum();
        match total {
            1.. => 0,
            0 => 1,
            _ => 2,
        }
    };
    let blocked = (0..7).find(|&i| state(i) == 2);
    let story = vec![
        section(
            "Ground, feeling and will",
            [
                "The lower three carry you. You have ground under you and the strength to act.",
                "The lower three are uneven. A bit of order and a bit of pleasure would do them good.",
                "The lower three are low. Begin with the body before you work on anything else.",
            ][mood_of(0..3)]
            .to_owned(),
        ),
        section(
            "The heart",
            [
                "The heart is open, and it joins what is above it and what is below.",
                "The heart is careful, so what is above it and what is below do not quite reach each other.",
                "The heart is closed for now, and that keeps your body and your mind apart. Be gentle here.",
            ][state(3)]
            .to_owned(),
        ),
        section(
            "Voice, insight and meaning",
            [
                "The upper three are clear. You can see, say and trust.",
                "The upper three come and go. Quiet and a pen will help.",
                "The upper three are clouded. Do not decide anything large this week.",
            ][mood_of(4..7)]
            .to_owned(),
        ),
        section(
            "Where the energy stops",
            match blocked {
                Some(0) => "The energy is held up right at the start, at the root. Loosen that one, and everything above it gets easier.".to_owned(),
                Some(6) => "The energy rises freely from the root and meets resistance only at the crown. What is missing is meaning, not strength.".to_owned(),
                Some(i) => format!("Coming up from the root, the energy first meets resistance at the {}. Loosen that one, and those above it get easier.", name(i)),
                None => "Nothing stops the energy on its way up from the root to the crown.".to_owned(),
            },
        ),
    ];
    let mut advice = vec![(format!("For the {}", name(worst)), worst)];
    if best != worst {
        advice.push((format!("From your strength, the {}", name(best)), best));
    }
    (headline, story, advice)
}

fn shadow(t: &Table) -> Told {
    let headline = format!(
        "Behind the face of {} stands {}, and it guards a gift: {}.",
        t.name(0),
        t.name(1),
        t.name(4)
    );
    let story = vec![
        section(
            "What you show and what you hide",
            join([
                said!(
                    "{} is the face, and {} is the shadow behind it.",
                    t.name(0),
                    t.name(1)
                ),
                t.pair(&words::SHADOW, 0, 1),
                t.link(0, 1, 0),
            ]),
        ),
        section(
            "Where it comes from and how it acts",
            join([
                said!(
                    "{} taught you to hide it, and {} is how it comes out.",
                    t.name(2),
                    t.name(3)
                ),
                words::SOURCE[t.tone(2)].to_owned(),
                t.link(2, 3, 1),
            ]),
        ),
        section(
            "The gift and the way home",
            join([
                said!(
                    "{} is the strength that was hidden with it, and {} shows the way back.",
                    t.name(4),
                    t.name(5)
                ),
                words::HOME[t.tone(5)].to_owned(),
                t.link(4, 5, 2),
                if t.card(4).card.suit.is_some() && t.card(4).card.suit == t.card(1).card.suit {
                    "The gift is of the same suit as the shadow, so they are two sides of one thing.".to_owned()
                } else {
                    String::new()
                },
            ]),
        ),
    ];
    let advice = vec![
        ("When it shows up".to_owned(), 3),
        ("To bring it home".to_owned(), 5),
    ];
    (headline, story, advice)
}

fn majors(t: &Table) -> Told {
    let key = t.card(4);
    let theme = key.card.theme.as_deref().unwrap_or_default();
    let verdict = [
        "The verdict is in your favour.",
        "The verdict is a yes, with conditions.",
        "The verdict is not yet, or not like this.",
    ][t.tone(3)];
    let twice = (0..4).find(|&i| t.card(i).card.name == key.card.name);
    let story = vec![
        section(
            "For and against",
            join([
                said!("{} speaks for it, and {} speaks against it.", t.name(0), t.name(1)),
                t.pair(&words::COURT, 0, 1),
                t.link(0, 1, 0),
            ]),
        ),
        section(
            "The judge and the verdict",
            join([
                said!("{} judges, and {} is what follows.", t.name(2), t.name(3)),
                words::JUDGE[t.tone(2)].to_owned(),
                t.link(2, 3, 1),
            ]),
        ),
        section(
            "The key",
            join([
                t.sum.clone(),
                format!("Everything depends on {theme}."),
                twice
                    .map(|i| {
                        format!(
                            "The same card lies in the place called {}, so that place weighs double.",
                            t.places[i].title.to_lowercase()
                        )
                    })
                    .unwrap_or_default(),
            ]),
        ),
    ];
    let advice = vec![("To decide".to_owned(), 2), ("Above all".to_owned(), 4)];
    (
        format!("{verdict} Everything depends on {theme}."),
        story,
        advice,
    )
}

/// What a Moon in a sign is about, as the spread's first section.
fn in_sign(t: &Table, phase: &str, texts: &[&str; 12]) -> Option<Section> {
    let sign = t.moon?.sign;
    let i = deck::deck()
        .areas
        .iter()
        .position(|area| area.sign == sign)?;
    Some(section(
        &format!("{phase} in {sign}"),
        format!("This {phase} is in {sign}. {}", texts[i]),
    ))
}

fn full_moon(t: &Table) -> Told {
    let seen = [
        "Something good has come to light.",
        "Something half seen has become clear.",
        "Something hard has come to light, and that is the turning point.",
    ][t.tone(0)];
    let headline = format!(
        "{seen} The card to loosen is {}, and the one to be glad of is {}.",
        t.name(2),
        t.name(3)
    );
    let mut story: Vec<Section> = in_sign(t, "Full Moon", &words::FULL_IN)
        .into_iter()
        .collect();
    story.push(section(
        "Light and shadow",
        join([
            said!(
                "{} is what comes to light, and {} is what stays in shadow.",
                t.name(0),
                t.name(4)
            ),
            words::LIGHT[t.tone(0)].to_owned(),
            t.link(0, 4, 0),
        ]),
    ));
    story.push(section(
        "Harvest and thanks",
        join([
            said!(
                "{} is what has grown, and {} is what to be thankful for.",
                t.name(1),
                t.name(3)
            ),
            words::HARVEST[t.tone(1)].to_owned(),
            t.link(1, 3, 1),
        ]),
    ));
    story.push(section(
        "Letting go and carrying on",
        join([
            said!(
                "{} can go, and {} shows how to carry on.",
                t.name(2),
                t.name(5)
            ),
            words::RELEASE[t.tone(2)].to_owned(),
            t.link(2, 5, 2),
        ]),
    ));
    let advice = vec![
        ("To let go".to_owned(), 2),
        ("To carry it on".to_owned(), 5),
    ];
    (headline, story, advice)
}

fn new_moon(t: &Table) -> Told {
    let start = [
        "This is a good seed, and it can bloom by the Full Moon.",
        "This is a seed that asks for patience.",
        "This cycle begins with clearing the ground.",
    ][t.tone(4)];
    let headline = format!(
        "{start} The seed is {}, and what it can become is {}.",
        t.name(0),
        t.name(4)
    );
    let mut story: Vec<Section> = in_sign(t, "New Moon", &words::NEW_IN).into_iter().collect();
    story.push(section(
        "The seed and the soil",
        join([
            said!(
                "{} is the seed, and {} is what it stands on.",
                t.name(0),
                t.name(1)
            ),
            words::SOIL[t.tone(1)].to_owned(),
            t.link(0, 1, 0),
        ]),
    ));
    story.push(section(
        "Water and light",
        join([
            said!(
                "{} feeds it, and {} brings it out into the open.",
                t.name(2),
                t.name(3)
            ),
            words::WATER[t.tone(2)].to_owned(),
            t.link(2, 3, 1),
        ]),
    ));
    story.push(section(
        "The bloom",
        join([
            said!("{} is what it can become.", t.name(4)),
            words::BLOOM[t.tone(4)].to_owned(),
            t.link(0, 4, 2),
        ]),
    ));
    let advice = vec![
        ("Your intention".to_owned(), 0),
        ("To feed it".to_owned(), 2),
        ("To bring it out".to_owned(), 3),
    ];
    (headline, story, advice)
}

/// What leads in a spread, what is missing, what comes twice, and which way
/// the cards lean on the whole.
fn balance(t: &Table, deck: &Deck) -> String {
    let n = t.drawn.len();
    let mut out: Vec<String> = Vec::new();
    let light = t.drawn.iter().filter(|d| d.tone() == Tone::Light).count();
    let heavy = t.drawn.iter().filter(|d| d.tone() == Tone::Heavy).count();
    out.push(if light >= heavy + n.div_ceil(4) {
        "On the whole the cards are on your side.".to_owned()
    } else if heavy >= light + n.div_ceil(4) {
        "On the whole the cards are heavy, so go gently and do not ask everything of yourself at once.".to_owned()
    } else {
        "On the whole light and heavy hold the balance.".to_owned()
    });

    if t.spread.kind != Kind::Majors {
        let majors: Vec<String> = t
            .drawn
            .iter()
            .filter(|d| d.card.is_major())
            .map(Drawn::label)
            .collect();
        out.push(match majors.len() {
            0 => "There is no Major Arcana card, so this is about everyday choices, and they are in your hands.".to_owned(),
            m if m * 2 > n => format!("{} of the {} cards are Major Arcana, so this is a turning point larger than everyday events.", capital(number(m)), number(n)),
            1 => format!("The one Major Arcana card, {}, marks where it matters most.", majors[0]),
            _ => format!("The Major Arcana cards, {}, mark where it matters most.", list(&majors)),
        });
        let of = |e: Element| t.drawn.iter().filter(|d| d.card.element == Some(e)).count();
        let leading = Element::ALL
            .into_iter()
            .find(|&e| of(e) >= 2 && of(e) * 5 >= n * 2);
        if let Some(e) = leading {
            out.push(format!(
                "{} leads, with {} of the {} cards, so it turns on {}.",
                e.name(),
                number(of(e)),
                number(n),
                deck.focus(e)
            ));
        }
        let missing: Vec<Element> = Element::ALL.into_iter().filter(|&e| of(e) == 0).collect();
        if !missing.is_empty() && missing.len() < 3 {
            let names: Vec<&str> = missing.iter().map(|e| e.name()).collect();
            let gifts: Vec<&str> = missing.iter().map(|&e| deck.gift(e)).collect();
            out.push(format!(
                "There is no {} card, so {} {} not part of the picture yet.",
                names.join(" or "),
                list(&gifts),
                if missing.len() == 1 { "is" } else { "are" }
            ));
        }
        // A number or a court rank that comes more often than chance would have it.
        let mut ranks: HashMap<&str, usize> = HashMap::new();
        for d in t.drawn {
            if let Some(rank) = d.card.rank.as_deref() {
                *ranks.entry(rank).or_default() += 1;
            }
        }
        let often = if n >= 10 { 3 } else { 2 };
        let mut repeated: Vec<(&str, usize)> =
            ranks.into_iter().filter(|&(_, k)| k >= often).collect();
        repeated.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        if let Some((rank, k)) = repeated.first()
            && let Some(rank) = deck.rank_named(rank)
        {
            out.push(format!(
                "{} {} appear, and {} stand for {}.",
                capital(number(*k)),
                rank.plural,
                rank.plural.to_lowercase(),
                rank.meaning
            ));
        }
        if let Some(d) = t.drawn.iter().find(|d| deck.person(d.card).is_some())
            && n <= 10
            && let Some(person) = deck.person(d.card)
        {
            out.push(said!(
                "{} may stand for a person in this, someone {person}. It can also be that side of you.",
                d.card.called()
            ));
        }
    }
    let reversed = t.drawn.iter().filter(|d| d.reversed).count();
    if reversed == 0 {
        out.push("No card is reversed, so the message is direct.".to_owned());
    } else if reversed * 3 >= n * 2 {
        out.push(
            "Most of the cards are reversed. Much of this is delayed or turned inward, so think before you act."
                .to_owned(),
        );
    }
    out.join(" ")
}

/// The Major Arcana spread's fifth card: the numbers of the four, added, and
/// 22 taken away as long as more than that is left. 22 is the Fool.
pub fn wirth(numbers: [usize; 4]) -> (usize, String) {
    let total: usize = numbers.iter().sum();
    let left = if total > 22 {
        (total - 1) % 22 + 1
    } else {
        total
    };
    let sum = format!(
        "{} + {} + {} + {} = {total}",
        numbers[0], numbers[1], numbers[2], numbers[3]
    );
    let text = if left == total {
        format!("It is the sum of the other four: {sum}.")
    } else {
        format!(
            "It is the sum of the other four: {sum}, and {left} once 22 is taken away{}.",
            if (total - left) / 22 == 2 {
                " twice"
            } else if (total - left) / 22 == 3 {
                " three times"
            } else {
                ""
            }
        )
    };
    (left % 22, text)
}

/// Reads the cards drawn for a spread. There must be one for each of its
/// places; for the Major Arcana spread the fifth is the sum of the four.
pub fn read(spread: &'static Spread, drawn: &[Drawn], cx: &Context) -> Reading {
    let deck = deck::deck();
    let places = spread.places(cx.now);
    let sum = if spread.kind == Kind::Majors {
        let number = |i: usize| {
            deck.cards
                .iter()
                .position(|c| c.name == drawn[i].card.name)
                .unwrap_or_default()
        };
        wirth([number(0), number(1), number(2), number(3)]).1
    } else {
        String::new()
    };
    let area = match spread.kind {
        Kind::Career => deck.area("career"),
        _ if spread.area => cx.area,
        _ => None,
    };
    let table = Table {
        spread,
        places: &places,
        drawn,
        area,
        moon: cx.moon,
        sum,
    };
    let (headline_text, story, steps) = match spread.kind {
        Kind::Celtic => celtic(&table),
        Kind::Horseshoe => horseshoe(&table),
        Kind::Career => career(&table),
        Kind::Houses => houses(&table, deck),
        Kind::Year => year(&table),
        Kind::Elements => elements(&table),
        Kind::Chakras => chakras(&table),
        Kind::Shadow => shadow(&table),
        Kind::Majors => majors(&table),
        Kind::Full => full_moon(&table),
        Kind::New => new_moon(&table),
    };
    let cards = places
        .iter()
        .zip(drawn)
        .enumerate()
        .map(|(i, (place, d))| {
            let (mark, label, here) = here(deck, i, place.role, d, &table);
            CardOut {
                number: i + 1,
                place: place.title.clone(),
                asks: place.asks.clone(),
                name: &d.card.name,
                reversed: d.reversed,
                image: &d.card.image,
                mark: MarkOut {
                    kind: mark,
                    text: label,
                },
                headline: headline(place.role, d),
                meaning: d.card.essence(d.reversed),
                here,
                advice: if is_advice(place.role) {
                    ""
                } else {
                    advice(place.role, d)
                },
                question: &d.card.question,
                picture: &d.card.picture,
                why: why(deck, d),
            }
        })
        .collect();
    Reading {
        spread: SpreadOut {
            id: spread.id,
            name: spread.name,
        },
        about: if spread.area {
            cx.area.map(|a| a.title.as_str())
        } else {
            None
        },
        headline: headline_text,
        story,
        balance: balance(&table, deck),
        advice: steps
            .into_iter()
            .map(|(when, i)| Step {
                when,
                text: advice(places[i].role, &drawn[i]).to_owned(),
            })
            .collect(),
        cards,
    }
}
