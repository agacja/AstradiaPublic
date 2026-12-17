//! The deck: the 78 Rider-Waite cards, what each means, and how each reads in
//! a place of a spread.
//!
//! The names, pictures, meanings and advice are the website's own tables,
//! written to `data/tarot/base.json` by `scripts/tarot-data.ts` so that the
//! three-card reading and these spreads speak with one voice. How a card reads
//! in a place is written here, in `data/tarot/*.json`: for each card, upright
//! and reversed, its tone and a sentence for each kind of place.
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

/// Whether a card, the way up it lies, is hard, open or kind.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Heavy,
    Mixed,
    Light,
}

impl Tone {
    /// -1, 0 or 1.
    pub fn score(self) -> i32 {
        match self {
            Self::Heavy => -1,
            Self::Mixed => 0,
            Self::Light => 1,
        }
    }

    /// Its place in the tables of sentences, which go light, mixed, heavy.
    pub fn index(self) -> usize {
        match self {
            Self::Light => 0,
            Self::Mixed => 1,
            Self::Heavy => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
pub enum Element {
    Fire,
    Water,
    Air,
    Earth,
}

impl Element {
    pub const ALL: [Self; 4] = [Self::Fire, Self::Water, Self::Air, Self::Earth];

    pub fn name(self) -> &'static str {
        match self {
            Self::Fire => "Fire",
            Self::Water => "Water",
            Self::Air => "Air",
            Self::Earth => "Earth",
        }
    }

    /// How this element stands to another: the elemental dignities. Fire and
    /// Air feed each other, as Water and Earth do. Fire and Water work against
    /// each other, as Air and Earth do.
    pub fn to(self, other: Self) -> Dignity {
        use Element::{Air, Earth, Fire, Water};
        match (self, other) {
            (a, b) if a == b => Dignity::Same,
            (Fire, Air) | (Air, Fire) | (Water, Earth) | (Earth, Water) => Dignity::Friendly,
            (Fire, Water) | (Water, Fire) | (Air, Earth) | (Earth, Air) => Dignity::Contrary,
            _ => Dignity::Neutral,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dignity {
    Same,
    Friendly,
    Contrary,
    Neutral,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Suit {
    Wands,
    Cups,
    Swords,
    Pentacles,
}

impl Suit {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wands => "Wands",
            Self::Cups => "Cups",
            Self::Swords => "Swords",
            Self::Pentacles => "Pentacles",
        }
    }
}

/// How a card reads in a place, one way up. Each is a sentence or two that
/// stands on its own.
#[derive(Debug, Deserialize)]
#[serde(from = "(Tone, String, String, String, String, String)")]
pub struct Voice {
    pub tone: Tone,
    /// As the state of things.
    pub now: String,
    /// As where it came from.
    pub from: String,
    /// As what stands in the way.
    pub block: String,
    /// As what helps.
    pub gift: String,
    /// As where it leads.
    pub ahead: String,
}

impl From<(Tone, String, String, String, String, String)> for Voice {
    fn from(
        (tone, now, from, block, gift, ahead): (Tone, String, String, String, String, String),
    ) -> Self {
        Self {
            tone,
            now,
            from,
            block,
            gift,
            ahead,
        }
    }
}

/// A card as the shared tables have it. Pairs are upright, then reversed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseCard {
    name: String,
    suit: Option<Suit>,
    /// "1" to "10", "page", "knight", "queen" or "king"; none for the Major Arcana.
    rank: Option<String>,
    element: Option<Element>,
    image: String,
    picture: String,
    question: String,
    short: [String; 2],
    essence: [String; 2],
    advice: [String; 2],
    /// A Major Arcana card's sign, planet or element.
    correspondence: Option<String>,
    /// A Major Arcana card's archetype.
    theme: Option<String>,
}

pub struct Card {
    pub name: String,
    pub suit: Option<Suit>,
    pub rank: Option<String>,
    pub element: Option<Element>,
    pub image: String,
    /// What the picture shows.
    pub picture: String,
    /// A question to ask yourself.
    pub question: String,
    short: [String; 2],
    essence: [String; 2],
    advice: [String; 2],
    pub correspondence: Option<String>,
    pub theme: Option<String>,
    voices: [Voice; 2],
}

impl Card {
    pub fn is_major(&self) -> bool {
        self.suit.is_none()
    }

    /// The card's name in a sentence: "the Fool", "the Ten of Cups", "Strength".
    pub fn called(&self) -> String {
        if let Some(name) = self.name.strip_prefix("The ") {
            format!("the {name}")
        } else if self.suit.is_some() || self.name == "Wheel of Fortune" {
            format!("the {}", self.name)
        } else {
            self.name.clone()
        }
    }

    /// Which way up a card lies, as the pairs keep it.
    fn side(reversed: bool) -> usize {
        usize::from(reversed)
    }

    /// The card's meaning in a few words, a noun phrase.
    pub fn short(&self, reversed: bool) -> &str {
        &self.short[Self::side(reversed)]
    }

    /// What the card means, in two sentences.
    pub fn essence(&self, reversed: bool) -> &str {
        &self.essence[Self::side(reversed)]
    }

    pub fn advice(&self, reversed: bool) -> &str {
        &self.advice[Self::side(reversed)]
    }

    pub fn voice(&self, reversed: bool) -> &Voice {
        &self.voices[Self::side(reversed)]
    }
}

/// One of the twelve areas of life: the astrological houses.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Area {
    pub id: String,
    pub house: usize,
    pub title: String,
    pub covers: String,
    pub sign: String,
    pub ruler: String,
    pub element: Element,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rank {
    /// "Fives".
    pub plural: String,
    /// Read after "stand for".
    pub meaning: String,
    /// "Five".
    pub name: String,
    /// What it does to its suit's theme: read after "the Five".
    pub effect: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Base {
    cards: Vec<BaseCard>,
    areas: Vec<Area>,
    ranks: HashMap<String, Rank>,
    suit_in_area: HashMap<Suit, HashMap<String, String>>,
    suit_traits: HashMap<Suit, String>,
    court_roles: HashMap<String, String>,
    element_focus: HashMap<Element, String>,
    element_gifts: HashMap<Element, String>,
}

pub struct Deck {
    /// The Major Arcana in order, then the suits.
    pub cards: Vec<Card>,
    pub areas: Vec<Area>,
    ranks: HashMap<String, Rank>,
    suit_in_area: HashMap<Suit, HashMap<String, String>>,
    suit_traits: HashMap<Suit, String>,
    court_roles: HashMap<String, String>,
    element_focus: HashMap<Element, String>,
    element_gifts: HashMap<Element, String>,
}

/// How many Major Arcana cards open the deck.
pub const MAJORS: usize = 22;

/// The house style has no semicolons: each half of such a sentence becomes a
/// sentence. The shared tables were written before it.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, part) in text.split("; ").enumerate() {
        if i == 0 {
            out.push_str(part);
            continue;
        }
        out.push_str(". ");
        let mut letters = part.chars();
        out.extend(letters.next().map(|c| c.to_ascii_uppercase()));
        out.push_str(letters.as_str());
    }
    out
}

fn load() -> Result<Deck, serde_json::Error> {
    let base: Base = serde_json::from_str(include_str!("../../../data/tarot/base.json"))?;
    let mut voices: HashMap<String, [Voice; 2]> = HashMap::new();
    for text in [
        include_str!("../../../data/tarot/majors.json"),
        include_str!("../../../data/tarot/wands.json"),
        include_str!("../../../data/tarot/cups.json"),
        include_str!("../../../data/tarot/swords.json"),
        include_str!("../../../data/tarot/pentacles.json"),
    ] {
        voices.extend(serde_json::from_str::<HashMap<String, [Voice; 2]>>(text)?);
    }
    let cards = base
        .cards
        .into_iter()
        .map(|c| {
            let voices = voices.remove(&c.name).ok_or_else(|| {
                <serde_json::Error as serde::de::Error>::custom(format!("no voice: {}", c.name))
            })?;
            Ok(Card {
                name: c.name,
                suit: c.suit,
                rank: c.rank,
                element: c.element,
                image: c.image,
                picture: plain(&c.picture),
                question: plain(&c.question),
                short: c.short.map(|t| plain(&t)),
                essence: c.essence.map(|t| plain(&t)),
                advice: c.advice.map(|t| plain(&t)),
                correspondence: c.correspondence,
                theme: c.theme,
                voices,
            })
        })
        .collect::<Result<Vec<Card>, serde_json::Error>>()?;
    Ok(Deck {
        cards,
        areas: base.areas,
        ranks: base.ranks,
        suit_in_area: base.suit_in_area,
        suit_traits: base.suit_traits,
        court_roles: base.court_roles,
        element_focus: base.element_focus,
        element_gifts: base.element_gifts,
    })
}

#[expect(
    clippy::expect_used,
    reason = "the tables are embedded at compile time and the tests load them"
)]
pub fn deck() -> &'static Deck {
    static DECK: LazyLock<Deck> = LazyLock::new(|| load().expect("tarot tables"));
    &DECK
}

impl Deck {
    pub fn area(&self, id: &str) -> Option<&Area> {
        self.areas.iter().find(|a| a.id == id)
    }

    pub fn rank(&self, card: &Card) -> Option<&Rank> {
        self.ranks.get(card.rank.as_deref()?)
    }

    pub fn rank_named(&self, rank: &str) -> Option<&Rank> {
        self.ranks.get(rank)
    }

    /// What a suit stands for in an area of life: "strategy at work: decisions".
    pub fn suit_in(&self, suit: Suit, area: &Area) -> &str {
        self.suit_in_area
            .get(&suit)
            .and_then(|areas| areas.get(&area.id))
            .map_or("", String::as_str)
    }

    /// What a question turns on when an element leads: "will and desire".
    pub fn focus(&self, element: Element) -> &str {
        self.element_focus.get(&element).map_or("", String::as_str)
    }

    /// What is missing when no card of an element is there: "drive".
    pub fn gift(&self, element: Element) -> &str {
        self.element_gifts.get(&element).map_or("", String::as_str)
    }

    /// The person a court card can stand for: "young or new to this, sharp and
    /// honest".
    pub fn person(&self, card: &Card) -> Option<String> {
        let role = self.court_roles.get(card.rank.as_deref()?)?;
        let traits = self.suit_traits.get(&card.suit?)?;
        // "in charge with authority, sharp and honest"
        Some(format!("{}, {traits}", role.replace(", ", " ")))
    }
}

/// A card as it was drawn.
#[derive(Clone, Copy)]
pub struct Drawn {
    pub card: &'static Card,
    pub reversed: bool,
}

impl Drawn {
    pub fn tone(&self) -> Tone {
        self.card.voice(self.reversed).tone
    }

    pub fn voice(&self) -> &'static Voice {
        self.card.voice(self.reversed)
    }

    pub fn short(&self) -> &'static str {
        self.card.short(self.reversed)
    }

    pub fn advice(&self) -> &'static str {
        self.card.advice(self.reversed)
    }

    /// The card in a sentence: "the Fool", "the Ten of Cups reversed",
    /// "Strength".
    pub fn label(&self) -> String {
        let name = self.card.called();
        if self.reversed {
            format!("{name} reversed")
        } else {
            name
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deck_is_whole_and_in_order() {
        let deck = deck();
        assert_eq!(deck.cards.len(), 78);
        assert!(deck.cards[..MAJORS].iter().all(Card::is_major));
        assert!(deck.cards[MAJORS..].iter().all(|c| !c.is_major()));
        assert_eq!(deck.cards[0].name, "The Fool");
        assert_eq!(deck.cards[21].name, "The World");
        for suit in [Suit::Wands, Suit::Cups, Suit::Swords, Suit::Pentacles] {
            let of = deck.cards.iter().filter(|c| c.suit == Some(suit)).count();
            assert_eq!(of, 14, "{suit:?}");
        }
        assert_eq!(deck.areas.len(), 12);
        for card in &deck.cards {
            assert!(card.image.starts_with("https://upload.wikimedia.org/"));
            assert_eq!(card.is_major(), card.theme.is_some(), "{}", card.name);
            assert_eq!(card.is_major(), deck.rank(card).is_none(), "{}", card.name);
        }
    }

    #[test]
    fn every_card_has_its_own_words_for_every_kind_of_place() {
        let mut seen = std::collections::HashSet::new();
        for card in &deck().cards {
            for reversed in [false, true] {
                let v = card.voice(reversed);
                for text in [&v.now, &v.from, &v.block, &v.gift, &v.ahead] {
                    assert!(text.split(' ').count() >= 4, "{}: {text}", card.name);
                    assert!(seen.insert(text.clone()), "{}: twice: {text}", card.name);
                }
            }
        }
        assert_eq!(seen.len(), 780);
    }

    #[test]
    fn a_semicolon_becomes_a_full_stop() {
        assert_eq!(
            plain("Wait and listen; the answer is still forming."),
            "Wait and listen. The answer is still forming."
        );
        for card in &deck().cards {
            for reversed in [false, true] {
                for text in [card.essence(reversed), card.advice(reversed)] {
                    assert!(!text.contains(';'), "{text}");
                }
            }
        }
    }

    #[test]
    fn elements_stand_to_each_other_as_the_dignities_say() {
        use Element::{Air, Earth, Fire, Water};
        assert_eq!(Fire.to(Fire), Dignity::Same);
        assert_eq!(Fire.to(Air), Dignity::Friendly);
        assert_eq!(Water.to(Earth), Dignity::Friendly);
        assert_eq!(Fire.to(Water), Dignity::Contrary);
        assert_eq!(Earth.to(Air), Dignity::Contrary);
        assert_eq!(Fire.to(Earth), Dignity::Neutral);
        for a in Element::ALL {
            for b in Element::ALL {
                assert_eq!(a.to(b), b.to(a));
            }
        }
    }
}
