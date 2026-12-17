//! Tarot birth cards: the Major Arcana cards of a birth date, with what each
//! says as the card of the personality and of the soul, and the path they
//! make together.
//!
//! They are found the way the common calculators find them (Tarot.com's
//! among them). The civil date of birth is cut into four two-digit numbers,
//! the month, the day and the two halves of the year, and added. A total of
//! 21 or less is the card itself, a two-digit total is brought to the sum of
//! its digits, and a three-digit total to its first two digits plus its last.
//! Anything still above 21 is brought down by the sum of its digits. Then:
//!
//! - a number from 10 to 21 is the personality card, and the sum of its digits
//!   the soul card. 19 passes through 10 on its way down, so it gives three
//!   cards: the Sun, the Wheel of Fortune and the Magician;
//! - a single digit is the soul card, and nine more is the personality card,
//!   the two-digit card whose digits add up to it.
//!
//! The Fool, 0, is never reached: it stands outside the counting.
use super::{Error, Platform, Result};
use crate::security::strict;
use axum::{Json, Router, routing::post};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

pub fn router() -> Router<Platform> {
    Router::new().route("/api/astrology/birth-cards", post(birth_cards))
}

/// A Major Arcana card as a birth card.
struct Major {
    name: &'static str,
    /// What the card is, in a sentence.
    essence: &'static str,
    /// What it gives the one born under it.
    gift: &'static str,
    /// What it asks of them.
    lesson: &'static str,
}

/// The Major Arcana from the Magician (1) to the World (21), with the names of
/// the deck the pages draw.
const MAJORS: [Major; 21] = [
    Major {
        name: "The Magician",
        essence: "The card of skill and will: the one who turns an idea into something real.",
        gift: "You learn fast, speak well and can make things happen with what is at hand.",
        lesson: "Use your gifts for something you believe in, and finish what you start.",
    },
    Major {
        name: "The High Priestess",
        essence: "The card of the inner voice: what is known without being said.",
        gift: "You sense what others miss and keep a calm, private depth.",
        lesson: "Trust your intuition out loud, and let people in.",
    },
    Major {
        name: "The Empress",
        essence: "The card of growth and care: love that makes things flourish.",
        gift: "You nurture people, ideas and places until they grow.",
        lesson: "Give to yourself as freely as you give to others.",
    },
    Major {
        name: "The Emperor",
        essence: "The card of order and leadership: the builder of what lasts.",
        gift: "You bring structure, protect what matters and take charge when it counts.",
        lesson: "Lead without control, and let others carry their share.",
    },
    Major {
        name: "The Hierophant",
        essence: "The card of meaning and teaching: belief handed from one to another.",
        gift: "You learn deeply, keep traditions alive and explain them well.",
        lesson: "Find what you truly believe, not only what you were taught.",
    },
    Major {
        name: "The Lovers",
        essence: "The card of choice and union: the heart deciding.",
        gift: "You connect easily and value closeness and harmony.",
        lesson: "Choose by your own values, even when it means standing apart.",
    },
    Major {
        name: "The Chariot",
        essence: "The card of drive and direction: will held on course.",
        gift: "You move forward with determination and win through effort.",
        lesson: "Steer rather than force, and know where you are going before you go.",
    },
    Major {
        name: "Strength",
        essence: "The card of gentle courage: power that does not need to shout.",
        gift: "You stay steady under pressure and calm others with patience.",
        lesson: "Be soft with yourself, and let your strength include your feelings.",
    },
    Major {
        name: "The Hermit",
        essence: "The card of solitude and wisdom: the lamp carried alone.",
        gift: "You think deeply, see clearly and give wise counsel.",
        lesson: "Share what you find, and come back down from the mountain.",
    },
    Major {
        name: "Wheel of Fortune",
        essence: "The card of cycles and turning points: life rising and falling.",
        gift: "You adapt to change and spot the moment when things turn.",
        lesson: "Ride the cycles without clinging to the highs or dreading the lows.",
    },
    Major {
        name: "Justice",
        essence: "The card of truth and balance: cause weighed against effect.",
        gift: "You see fairly, decide clearly and stand by what is right.",
        lesson: "Weigh the heart as well as the facts, and learn to forgive.",
    },
    Major {
        name: "The Hanged Man",
        essence: "The card of surrender: the pause that changes the view.",
        gift: "You see things from angles others never try.",
        lesson: "Let go of what you cannot hold, and wait without losing heart.",
    },
    Major {
        name: "Death",
        essence: "The card of endings that make room: transformation.",
        gift: "You can let go, start over and come back changed.",
        lesson: "Close each chapter cleanly so the next can begin.",
    },
    Major {
        name: "Temperance",
        essence: "The card of balance and blending: the right measure of everything.",
        gift: "You find the middle way and bring opposites together.",
        lesson: "Be patient with your own pace, and keep away from both extremes.",
    },
    Major {
        name: "The Devil",
        essence: "The card of desire and attachment: what binds and what tempts.",
        gift: "You know passion, ambition and the pull of the material world from the inside.",
        lesson: "Notice what holds you, and choose freedom over habit.",
    },
    Major {
        name: "The Tower",
        essence: "The card of sudden change: what is false falls away.",
        gift: "You can face upheaval and rebuild on truer ground.",
        lesson: "Let outworn structures fall before they fall on you.",
    },
    Major {
        name: "The Star",
        essence: "The card of hope and healing: light after the storm.",
        gift: "You inspire others and keep faith when things look dark.",
        lesson: "Believe in your own worth as much as you believe in others.",
    },
    Major {
        name: "The Moon",
        essence: "The card of dreams and the unknown: the path by moonlight.",
        gift: "You have a rich imagination and a feel for what lies beneath.",
        lesson: "Face your fears in the dark, and tell intuition from illusion.",
    },
    Major {
        name: "The Sun",
        essence: "The card of joy and vitality: life seen in full light.",
        gift: "You bring warmth, optimism and energy wherever you go.",
        lesson: "Shine without needing to be seen, and rest when the light dims.",
    },
    Major {
        name: "Judgement",
        essence: "The card of awakening: answering a call.",
        gift: "You can rise from the past and become who you are meant to be.",
        lesson: "Forgive the old story, yours and other people’s, and answer your calling.",
    },
    Major {
        name: "The World",
        essence: "The card of completion: the dance of a whole life.",
        gift: "You see the big picture and bring things to a full close.",
        lesson: "Finish what you begin, then open the next circle.",
    },
];

/// The path a set of birth cards makes, by its soul card, the Magician's first.
const PATHS: [(&str, &str); 9] = [
    (
        "The path of will",
        "Your cards ask you to learn what your will can do. Skill and timing are your tools and the turns of life your teachers: aim deliberately, and act when the wheel turns.",
    ),
    (
        "The path of inner knowing",
        "Your cards ask you to listen inward and to live by what is true. Intuition, fairness and a sense of calling guide you, and your task is to act on what you already know.",
    ),
    (
        "The path of creation",
        "Your cards ask you to bring things to life. You grow ideas, people and places, and you learn when to let go so that what you made can stand on its own.",
    ),
    (
        "The path of structure",
        "Your cards ask you to build what lasts and to know when to end it. You give shape and protection, and you renew them by letting old forms go.",
    ),
    (
        "The path of meaning",
        "Your cards ask you to find what you believe and to live it in balance. You learn, teach and blend, and your faith grows by being tested.",
    ),
    (
        "The path of love and choice",
        "Your cards ask you to choose with your heart and to stay free. Closeness matters to you, and your lesson is to love without losing yourself.",
    ),
    (
        "The path of drive",
        "Your cards ask you to move forward with purpose. You win by will, and when a structure breaks you build again on truer ground.",
    ),
    (
        "The path of courage",
        "Your cards ask you to be strong and gentle at once. Patience and hope are your strength, and they heal you as much as they heal others.",
    ),
    (
        "The path of inner light",
        "Your cards ask you to find your own way through the unknown. Solitude, reflection and intuition lead you, and what you find is meant to be shared.",
    ),
];

const PERSONALITY: &str =
    "Your personality card: how you meet the world and what you are here to develop in it.";
const BRIDGE: &str = "Your bridge card: the turning point between the other two.";
const SOUL: &str = "Your soul card: the purpose under everything you do.";

/// "14 + 5 = 19": a number brought down to the sum of its tens and its last digit.
fn step(n: u32) -> (String, u32) {
    let down = n / 10 + n % 10;
    (format!("{} + {} = {down}", n / 10, n % 10), down)
}

/// The birth cards of a civil date, the personality card first, and the sums
/// that led to them, each as it is written out.
fn cards_of(date: NaiveDate) -> (Vec<u32>, Vec<String>) {
    let year = u32::try_from(date.year()).unwrap_or_default();
    let parts = [date.month(), date.day(), year / 100, year % 100];
    let total: u32 = parts.iter().sum();
    let mut sums = vec![format!(
        "{:02} + {:02} + {:02} + {:02} = {total}",
        parts[0], parts[1], parts[2], parts[3]
    )];
    let mut n = total;
    // A total over 21 comes down by its tens and its last digit: for two
    // digits that is the sum of the digits, for three the first two plus the
    // last. Then by the sum of its digits while it is still over 21.
    if n > 21 {
        let (written, down) = step(n);
        sums.push(written);
        n = down;
    }
    while n > 21 {
        let (written, down) = step(n);
        sums.push(written);
        n = down;
    }
    let cards = if n >= 10 {
        let mut cards = vec![n];
        let mut m = n;
        while m >= 10 {
            let (written, down) = step(m);
            sums.push(written);
            m = down;
            cards.push(m);
        }
        // Only 19 passes through a second two-digit card on its way down.
        cards
    } else {
        sums.push(format!("{n} + 9 = {}", n + 9));
        vec![n + 9, n]
    };
    (cards, sums)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Birth {
    /// The civil date of birth as the birthplace's calendar has it, "1992-10-24".
    date: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CardOut {
    /// The card's number in the Major Arcana, 1 to 21.
    number: u32,
    name: &'static str,
    /// "Personality", "Bridge" or "Soul".
    role: &'static str,
    role_text: &'static str,
    essence: &'static str,
    gift: &'static str,
    lesson: &'static str,
}

#[derive(Serialize)]
struct PathOut {
    name: &'static str,
    text: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    success: bool,
    /// The sums that found the cards, as written out: "10 + 24 + 19 + 92 = 145".
    sums: Vec<String>,
    /// The personality card first and the soul card last.
    cards: Vec<CardOut>,
    path: PathOut,
}

fn reading(date: NaiveDate) -> Answer {
    let (numbers, sums) = cards_of(date);
    let last = numbers.len() - 1;
    let cards = numbers
        .iter()
        .enumerate()
        .map(|(i, &number)| {
            let major = &MAJORS[number as usize - 1];
            let (role, role_text) = match i {
                0 => ("Personality", PERSONALITY),
                i if i == last => ("Soul", SOUL),
                _ => ("Bridge", BRIDGE),
            };
            CardOut {
                number,
                name: major.name,
                role,
                role_text,
                essence: major.essence,
                gift: major.gift,
                lesson: major.lesson,
            }
        })
        .collect();
    let (name, text) = PATHS[numbers[last] as usize - 1];
    Answer {
        success: true,
        sums,
        cards,
        path: PathOut { name, text },
    }
}

async fn birth_cards(strict::Json(b): strict::Json<Birth>) -> Result<Json<Answer>> {
    let date = NaiveDate::parse_from_str(&b.date, "%Y-%m-%d").map_err(|_| Error::Invalid)?;
    if !(1800..=2200).contains(&date.year()) {
        return Err(Error::Invalid);
    }
    Ok(Json(reading(date)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sum of a number's digits.
    fn digits(mut n: u32) -> u32 {
        let mut sum = 0;
        while n > 0 {
            sum += n % 10;
            n /= 10;
        }
        sum
    }

    fn cards(y: i32, m: u32, d: u32) -> Vec<u32> {
        cards_of(NaiveDate::from_ymd_opt(y, m, d).unwrap_or_default()).0
    }

    #[test]
    fn the_calculators_own_examples() {
        // 02 + 05 + 19 + 62 = 88, 8 + 8 = 16, 1 + 6 = 7.
        assert_eq!(cards(1962, 2, 5), [16, 7]);
        // 10 + 23 + 20 + 00 = 53, 5 + 3 = 8, and 8 + 9 = 17.
        assert_eq!(cards(2000, 10, 23), [17, 8]);
        // 06 + 28 + 19 + 91 = 144, 14 + 4 = 18, 1 + 8 = 9.
        assert_eq!(cards(1991, 6, 28), [18, 9]);
        // 06 + 11 + 19 + 92 = 128, 12 + 8 = 20, 2 + 0 = 2.
        assert_eq!(cards(1992, 6, 11), [20, 2]);
    }

    #[test]
    fn nineteen_gives_three_cards() {
        // 10 + 24 + 19 + 92 = 145, 14 + 5 = 19, 1 + 9 = 10, 1 + 0 = 1.
        let (numbers, sums) = cards_of(NaiveDate::from_ymd_opt(1992, 10, 24).unwrap_or_default());
        assert_eq!(numbers, [19, 10, 1]);
        assert_eq!(
            sums,
            [
                "10 + 24 + 19 + 92 = 145",
                "14 + 5 = 19",
                "1 + 9 = 10",
                "1 + 0 = 1"
            ]
        );
        let answer = reading(NaiveDate::from_ymd_opt(1992, 10, 24).unwrap_or_default());
        let roles: Vec<&str> = answer.cards.iter().map(|c| c.role).collect();
        assert_eq!(roles, ["Personality", "Bridge", "Soul"]);
        assert_eq!(answer.cards[0].name, "The Sun");
        assert_eq!(answer.path.name, "The path of will");
    }

    #[test]
    fn every_date_gives_cards_from_one_to_twenty_one() {
        let mut day = NaiveDate::from_ymd_opt(1900, 1, 1).unwrap_or_default();
        let end = NaiveDate::from_ymd_opt(2100, 12, 31).unwrap_or_default();
        while day <= end {
            let (numbers, _) = cards_of(day);
            assert!((2..=3).contains(&numbers.len()), "{day}");
            assert!(numbers.iter().all(|n| (1..=21).contains(n)), "{day}");
            // The soul card is a single digit and the others reduce to it.
            let soul = numbers[numbers.len() - 1];
            assert!(soul <= 9, "{day}");
            assert!(
                numbers
                    .iter()
                    .all(|&n| n == soul || digits(n) == soul || digits(digits(n)) == soul),
                "{day}"
            );
            day = day.succ_opt().unwrap_or(end + chrono::Duration::days(1));
        }
    }

    #[test]
    fn the_texts_are_whole_plain_sentences() {
        let mut texts: Vec<&str> = vec![PERSONALITY, BRIDGE, SOUL];
        for m in &MAJORS {
            texts.extend([m.essence, m.gift, m.lesson]);
        }
        texts.extend(PATHS.iter().map(|(_, text)| *text));
        let mut seen = std::collections::HashSet::new();
        for text in texts {
            assert!(text.ends_with('.'), "{text}");
            for banned in ['—', '–', '!', ';'] {
                assert!(!text.contains(banned), "{banned} in {text}");
            }
            assert!(seen.insert(text), "said twice: {text}");
        }
    }
}
