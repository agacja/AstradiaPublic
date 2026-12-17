//! Chinese astrology: the zodiac animal of the birth year and the Four
//! Pillars (BaZi, 八字) of the moment of birth, with their readings and the
//! caveats that apply to this birth.
//!
//! What it is computed from, and the conventions chosen (each is named to the
//! member in `caveats`):
//!
//! - The popular zodiac animal follows Lunar New Year, which `NEW_YEAR` holds
//!   for 1900 to 2100. Those dates were computed with Swiss Ephemeris under
//!   the rule in use since 1645: months begin on the day of the new moon in
//!   China Standard Time (UTC+8), the eleventh month holds the winter solstice,
//!   and in a year of thirteen months the first month without a principal
//!   solar term is the leap month. They match published dates, the leap-month
//!   years 1985 and 2034 included.
//! - The Four Pillars follow the solar calendar: the year begins at Lichun
//!   (立春, the Sun at 315°) and each month at one of the twelve jie (節)
//!   terms, every 30° from there. Both are read from the Sun's longitude at
//!   the moment of birth, which the ephemeris gives exactly.
//! - The day and the hour are read in local true solar time: the clock time
//!   moved by the birthplace's longitude and by the equation of time. The day
//!   pillar changes at 23:00, at the start of the Zi (Rat) hour, as most
//!   schools have it. The day count is the unbroken sexagenary cycle, in which
//!   1 October 1949 and 1 January 2000 are Jia Zi and Wu Wu days.
//! - The five elements are counted over the eight characters (four stems and
//!   four branches), each branch by its main element.
//! - The member's day is the day's pillar read three ways: its stem against
//!   the Day Master (the Ten Gods), its animal against the member's own and
//!   against the day pillar of birth, and its officer in the Tong Shu almanac
//!   (建除十二神), the day's branch counted from the month's. The day is the
//!   member's own civil date, which the page sends.
use super::{Error, Platform, Result, charts::date};
use crate::{ephemeris as eph, security::strict};
use axum::{Json, Router, extract::State, routing::post};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};

pub fn router() -> Router<Platform> {
    Router::new().route("/api/astrology/chinese", post(chinese))
}

/// The five phases, in their generating order.
const ELEMENTS: [&str; 5] = ["Wood", "Fire", "Earth", "Metal", "Water"];

/// A Heavenly Stem.
struct Stem {
    name: &'static str,
    glyph: &'static str,
    element: u8,
    yang: bool,
}

/// An Earthly Branch and its animal.
struct Branch {
    name: &'static str,
    glyph: &'static str,
    animal: &'static str,
    element: u8,
    /// The double hour it rules, in local solar time.
    hours: &'static str,
}

const STEMS: [Stem; 10] = [
    Stem {
        name: "Jia",
        glyph: "甲",
        element: 0,
        yang: true,
    },
    Stem {
        name: "Yi",
        glyph: "乙",
        element: 0,
        yang: false,
    },
    Stem {
        name: "Bing",
        glyph: "丙",
        element: 1,
        yang: true,
    },
    Stem {
        name: "Ding",
        glyph: "丁",
        element: 1,
        yang: false,
    },
    Stem {
        name: "Wu",
        glyph: "戊",
        element: 2,
        yang: true,
    },
    Stem {
        name: "Ji",
        glyph: "己",
        element: 2,
        yang: false,
    },
    Stem {
        name: "Geng",
        glyph: "庚",
        element: 3,
        yang: true,
    },
    Stem {
        name: "Xin",
        glyph: "辛",
        element: 3,
        yang: false,
    },
    Stem {
        name: "Ren",
        glyph: "壬",
        element: 4,
        yang: true,
    },
    Stem {
        name: "Gui",
        glyph: "癸",
        element: 4,
        yang: false,
    },
];

const BRANCHES: [Branch; 12] = [
    Branch {
        name: "Zi",
        glyph: "子",
        animal: "Rat",
        element: 4,
        hours: "23:00 to 01:00",
    },
    Branch {
        name: "Chou",
        glyph: "丑",
        animal: "Ox",
        element: 2,
        hours: "01:00 to 03:00",
    },
    Branch {
        name: "Yin",
        glyph: "寅",
        animal: "Tiger",
        element: 0,
        hours: "03:00 to 05:00",
    },
    Branch {
        name: "Mao",
        glyph: "卯",
        animal: "Rabbit",
        element: 0,
        hours: "05:00 to 07:00",
    },
    Branch {
        name: "Chen",
        glyph: "辰",
        animal: "Dragon",
        element: 2,
        hours: "07:00 to 09:00",
    },
    Branch {
        name: "Si",
        glyph: "巳",
        animal: "Snake",
        element: 1,
        hours: "09:00 to 11:00",
    },
    Branch {
        name: "Wu",
        glyph: "午",
        animal: "Horse",
        element: 1,
        hours: "11:00 to 13:00",
    },
    Branch {
        name: "Wei",
        glyph: "未",
        animal: "Goat",
        element: 2,
        hours: "13:00 to 15:00",
    },
    Branch {
        name: "Shen",
        glyph: "申",
        animal: "Monkey",
        element: 3,
        hours: "15:00 to 17:00",
    },
    Branch {
        name: "You",
        glyph: "酉",
        animal: "Rooster",
        element: 3,
        hours: "17:00 to 19:00",
    },
    Branch {
        name: "Xu",
        glyph: "戌",
        animal: "Dog",
        element: 2,
        hours: "19:00 to 21:00",
    },
    Branch {
        name: "Hai",
        glyph: "亥",
        animal: "Pig",
        element: 4,
        hours: "21:00 to 23:00",
    },
];

/// The first day of each Chinese year, 1900 to 2100, as (month, day).
#[rustfmt::skip]
static NEW_YEAR: [(u8, u8); 201] = [
    // 1900
    (1, 31), (2, 19), (2, 8), (1, 29), (2, 16), (2, 4), (1, 25), (2, 13), (2, 2), (1, 22),
    // 1910
    (2, 10), (1, 30), (2, 18), (2, 6), (1, 26), (2, 14), (2, 4), (1, 23), (2, 11), (2, 1),
    // 1920
    (2, 20), (2, 8), (1, 28), (2, 16), (2, 5), (1, 24), (2, 13), (2, 2), (1, 23), (2, 10),
    // 1930
    (1, 30), (2, 17), (2, 6), (1, 26), (2, 14), (2, 4), (1, 24), (2, 11), (1, 31), (2, 19),
    // 1940
    (2, 8), (1, 27), (2, 15), (2, 5), (1, 25), (2, 13), (2, 2), (1, 22), (2, 10), (1, 29),
    // 1950
    (2, 17), (2, 6), (1, 27), (2, 14), (2, 3), (1, 24), (2, 12), (1, 31), (2, 18), (2, 8),
    // 1960
    (1, 28), (2, 15), (2, 5), (1, 25), (2, 13), (2, 2), (1, 21), (2, 9), (1, 30), (2, 17),
    // 1970
    (2, 6), (1, 27), (2, 15), (2, 3), (1, 23), (2, 11), (1, 31), (2, 18), (2, 7), (1, 28),
    // 1980
    (2, 16), (2, 5), (1, 25), (2, 13), (2, 2), (2, 20), (2, 9), (1, 29), (2, 17), (2, 6),
    // 1990
    (1, 27), (2, 15), (2, 4), (1, 23), (2, 10), (1, 31), (2, 19), (2, 7), (1, 28), (2, 16),
    // 2000
    (2, 5), (1, 24), (2, 12), (2, 1), (1, 22), (2, 9), (1, 29), (2, 18), (2, 7), (1, 26),
    // 2010
    (2, 14), (2, 3), (1, 23), (2, 10), (1, 31), (2, 19), (2, 8), (1, 28), (2, 16), (2, 5),
    // 2020
    (1, 25), (2, 12), (2, 1), (1, 22), (2, 10), (1, 29), (2, 17), (2, 6), (1, 26), (2, 13),
    // 2030
    (2, 3), (1, 23), (2, 11), (1, 31), (2, 19), (2, 8), (1, 28), (2, 15), (2, 4), (1, 24),
    // 2040
    (2, 12), (2, 1), (1, 22), (2, 10), (1, 30), (2, 17), (2, 6), (1, 26), (2, 14), (2, 2),
    // 2050
    (1, 23), (2, 11), (2, 1), (2, 19), (2, 8), (1, 28), (2, 15), (2, 4), (1, 24), (2, 12),
    // 2060
    (2, 2), (1, 21), (2, 9), (1, 29), (2, 17), (2, 5), (1, 26), (2, 14), (2, 3), (1, 23),
    // 2070
    (2, 11), (1, 31), (2, 19), (2, 7), (1, 27), (2, 15), (2, 5), (1, 24), (2, 12), (2, 2),
    // 2080
    (1, 22), (2, 9), (1, 29), (2, 17), (2, 6), (1, 26), (2, 14), (2, 3), (1, 24), (2, 10),
    // 2090
    (1, 30), (2, 18), (2, 7), (1, 27), (2, 15), (2, 5), (1, 25), (2, 12), (2, 1), (1, 21),
    // 2100
    (2, 9),
];

/// A stem and a branch: one pillar, or one year, month, day or hour of the
/// sixty-fold cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pillar {
    stem: u8,
    branch: u8,
}

impl Pillar {
    /// The pillar at this place in the sixty-fold cycle, Jia Zi being 0.
    fn cycle(index: i64) -> Self {
        Self {
            stem: index.rem_euclid(10) as u8,
            branch: index.rem_euclid(12) as u8,
        }
    }
    fn of_year(year: i32) -> Self {
        // 1984 was Jia Zi.
        Self::cycle(i64::from(year) - 1984)
    }
    fn stem(self) -> &'static Stem {
        &STEMS[usize::from(self.stem)]
    }
    fn branch(self) -> &'static Branch {
        &BRANCHES[usize::from(self.branch)]
    }
    /// "Metal Horse", "Water Rat".
    fn label(self) -> String {
        format!(
            "{} {}",
            ELEMENTS[usize::from(self.stem().element)],
            self.branch().animal
        )
    }
}

/// The local true solar time of a moment at a longitude: the clock of the
/// Sun there. The equation of time is the NOAA approximation, good to about
/// half a minute.
fn solar_time(at: DateTime<Utc>, longitude: f64) -> NaiveDateTime {
    let day = f64::from(at.ordinal0());
    let hour = f64::from(at.hour()) + f64::from(at.minute()) / 60.;
    let year_days =
        if NaiveDate::from_ymd_opt(at.year(), 12, 31).is_some_and(|d| d.ordinal() == 366) {
            366.
        } else {
            365.
        };
    let g = std::f64::consts::TAU / year_days * (day + (hour - 12.) / 24.);
    let equation = 229.18
        * (0.000_075 + 0.001_868 * g.cos()
            - 0.032_077 * g.sin()
            - 0.014_615 * (2. * g).cos()
            - 0.040_849 * (2. * g).sin());
    let seconds = (longitude * 240. + equation * 60.).round() as i64;
    (at + Duration::seconds(seconds)).naive_utc()
}

/// The day of the sixty-fold cycle of a civil date.
fn day_pillar(date: NaiveDate) -> Pillar {
    // The Julian Day Number: 1 January 1 (proleptic Gregorian) is 1721426.
    let jdn = i64::from(date.num_days_from_ce()) + 1_721_425;
    Pillar::cycle(jdn - 11)
}

/// The double hour of a solar time, Zi being 0.
fn hour_branch(t: NaiveDateTime) -> u8 {
    // Zi runs from 23:00, so each double hour begins at an odd hour.
    (t.hour().div_ceil(2) % 12) as u8
}

/// The hour pillar: its stem follows the day's stem (the "five rats" rule).
fn hour_pillar(day: Pillar, branch: u8) -> Pillar {
    Pillar {
        stem: ((day.stem % 5) * 2 + branch) % 10,
        branch,
    }
}

/// The Four Pillars and the zodiac year of one birth.
struct Chart {
    /// The year of the solar calendar, from Lichun.
    solar_year: i32,
    year: Pillar,
    month: Pillar,
    day: Pillar,
    hour: Pillar,
    /// The year of the zodiac animal, from Lunar New Year; the solar year
    /// when the date is outside the table.
    zodiac_year: i32,
    /// Lunar New Year of the civil year of birth, when the table holds it.
    new_year: Option<NaiveDate>,
    civil: NaiveDateTime,
    solar: NaiveDateTime,
    sun: f64,
}

/// The solar year, and the year and month pillars, of a civil year and month
/// whose Sun stands at `sun` degrees.
fn solar_pillars(civil_year: i32, civil_month: u32, sun: f64) -> (i32, Pillar, Pillar) {
    // Before Lichun, January and early February belong to the year before.
    let solar_year = if civil_month <= 2 && (240. ..315.).contains(&sun) {
        civil_year - 1
    } else {
        civil_year
    };
    let year = Pillar::of_year(solar_year);
    // The month of the solar calendar: 0 is the Tiger month, from Lichun.
    let index = ((sun - 315.).rem_euclid(360.) / 30.) as u8 % 12;
    // Its stem follows the year's stem (the "five tigers" rule).
    let tiger = ((year.stem % 5) * 2 + 2) % 10;
    let month = Pillar {
        stem: (tiger + index) % 10,
        branch: (index + 2) % 12,
    };
    (solar_year, year, month)
}

fn chart(at: DateTime<Utc>, sun: f64, longitude: f64, offset_minutes: i64) -> Chart {
    let sun = eph::norm(sun);
    let (solar_year, year, month) = solar_pillars(at.year(), at.month(), sun);
    let solar = solar_time(at, longitude);
    // The day begins at 23:00, with the Zi hour.
    let day_date = if solar.hour() >= 23 {
        solar.date().succ_opt().unwrap_or(solar.date())
    } else {
        solar.date()
    };
    let day = day_pillar(day_date);
    let hour = hour_pillar(day, hour_branch(solar));
    let civil = (at + Duration::minutes(offset_minutes)).naive_utc();
    let new_year = new_year_of(civil.date().year());
    let zodiac_year = match new_year {
        Some(first) if civil.date() < first => civil.date().year() - 1,
        Some(_) => civil.date().year(),
        None => solar_year,
    };
    Chart {
        solar_year,
        year,
        month,
        day,
        hour,
        zodiac_year,
        new_year,
        civil,
        solar,
        sun,
    }
}

fn new_year_of(year: i32) -> Option<NaiveDate> {
    let (month, day) = *NEW_YEAR.get(usize::try_from(year - 1900).ok()?)?;
    NaiveDate::from_ymd_opt(year, u32::from(month), u32::from(day))
}

/// The zodiac year a civil date of China falls in.
fn zodiac_year_of(date: NaiveDate) -> i32 {
    match new_year_of(date.year()) {
        Some(first) if date < first => date.year() - 1,
        _ => date.year(),
    }
}

// ── Relations between animals ───────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Relation {
    Own,
    Clash,
    Secret,
    Trine,
    Harm,
    Neutral,
}

/// How two branches stand to each other in the classical relations.
fn relation(a: u8, b: u8) -> Relation {
    let six = |x: u8, y: u8| {
        [(0, 1), (2, 11), (3, 10), (4, 9), (5, 8), (6, 7)].contains(&(x.min(y), x.max(y)))
    };
    let harm = |x: u8, y: u8| {
        [(0, 7), (1, 6), (2, 5), (3, 4), (8, 11), (9, 10)].contains(&(x.min(y), x.max(y)))
    };
    if a == b {
        Relation::Own
    } else if (a + 12 - b) % 12 == 6 {
        Relation::Clash
    } else if six(a, b) {
        Relation::Secret
    } else if a % 4 == b % 4 {
        Relation::Trine
    } else if harm(a, b) {
        Relation::Harm
    } else {
        Relation::Neutral
    }
}

/// The animals that sit best with this one: its two trine partners and its
/// secret friend.
fn best_matches(branch: u8) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = (0..12u8)
        .filter(|&b| {
            b != branch && matches!(relation(branch, b), Relation::Trine | Relation::Secret)
        })
        .map(|b| BRANCHES[usize::from(b)].animal)
        .collect();
    out.sort_unstable();
    out
}

// ── Readings ────────────────────────────────────────────────────────────────

struct AnimalReading {
    nature: &'static str,
    strengths: &'static str,
    watch: &'static str,
    love: &'static str,
}

/// By branch, Rat first.
const ANIMALS: [AnimalReading; 12] = [
    AnimalReading {
        nature: "Rats are quick, observant and resourceful. You read situations fast, spot openings others miss and are at your best with a plan and a little room to improvise.",
        strengths: "A sharp mind, charm in company and a gift for making something out of very little. You save, prepare and rarely get caught without a way out.",
        watch: "Worry and overthinking. When security feels shaky you can turn guarded or calculating, so leave space for trust and generosity.",
        love: "You are devoted and attentive once you commit, and you show love by looking after the practical details of a shared life.",
    },
    AnimalReading {
        nature: "Oxen are steady, patient and strong. You build slowly and surely, keep your word and earn trust through what you do rather than what you say.",
        strengths: "Endurance, reliability and calm under pressure. Long tasks that tire other people out are where you shine.",
        watch: "Stubbornness. Once your mind is made up it is hard to move, and grudges can sit with you for years. Let new information change the plan.",
        love: "Loyal and protective, you love with deeds more than words and want a partner who values stability as much as you do.",
    },
    AnimalReading {
        nature: "Tigers are brave, magnetic and full of conviction. You stand up for what you believe in and bring energy to every room you walk into.",
        strengths: "Courage, leadership and a strong sense of justice. People follow your lead because you go first and protect those who need it.",
        watch: "Impulsiveness and a quick temper. Acting before thinking can cost you, so give big decisions a night's sleep.",
        love: "Passionate and generous, you need a partner who admires your fire and still gives you room to roam.",
    },
    AnimalReading {
        nature: "Rabbits are gentle, refined and perceptive. You value peace, beauty and kindness, and you notice what others feel before they say it.",
        strengths: "Tact, good taste and a talent for calming tense situations. You are a careful decision maker and a trusted confidant.",
        watch: "Avoiding conflict. Keeping the peace at any cost can leave your own needs unspoken, so practise saying what you want.",
        love: "Tender and loyal, you thrive in a calm, affectionate home and give your heart slowly and fully.",
    },
    AnimalReading {
        nature: "Dragons are bold, ambitious and charismatic. You think big, trust your own vision and attract attention without trying.",
        strengths: "Vision, energy and self-belief. You inspire others, take on large goals and rise to challenges that would frighten most.",
        watch: "Pride and impatience. Expecting the world to keep up with you can make you seem arrogant, so take time to listen.",
        love: "Warm and generous, you love grandly and need a partner who is your equal, not your audience.",
    },
    AnimalReading {
        nature: "Snakes are wise, calm and private. You think deeply, trust your intuition and prefer quality to quantity in everything.",
        strengths: "Insight, elegance and strategic patience. You see what lies beneath the surface and act at exactly the right moment.",
        watch: "Suspicion and possessiveness. Keeping your cards close protects you, though it can also keep people out.",
        love: "Devoted and intense, you choose carefully and love deeply, and you need trust above everything.",
    },
    AnimalReading {
        nature: "Horses are lively, warm and free spirited. You love movement, new places and people, and you work hard when your heart is in it.",
        strengths: "Energy, sociability and independence. You bring enthusiasm and quick thinking, and you recover fast from setbacks.",
        watch: "Restlessness and impatience. Starting more than you finish, or leaving when things get dull, can cost you, so pace yourself.",
        love: "Romantic and spontaneous, you need a partner who shares your adventures and does not try to fence you in.",
    },
    AnimalReading {
        nature: "Goats are gentle, creative and kind. You feel deeply, love beauty and comfort, and bring softness to the people around you.",
        strengths: "Imagination, empathy and artistic sense. You make a home feel warm and know how to care for others.",
        watch: "Worry and dependence. Under pressure you can lose confidence or wait for others to decide, so trust your own judgement.",
        love: "Affectionate and devoted, you want a secure, gentle partnership where feelings are spoken and returned.",
    },
    AnimalReading {
        nature: "Monkeys are clever, curious and playful. You learn fast, solve puzzles for fun and can talk your way into or out of almost anything.",
        strengths: "Wit, inventiveness and adaptability. New problems energise you and you find solutions nobody else would think of.",
        watch: "Restlessness and mischief. Boredom can make you scatter your energy or play games with people, so choose a few goals and stay with them.",
        love: "Fun and affectionate, you need a partner who can keep up with your mind and laugh with you.",
    },
    AnimalReading {
        nature: "Roosters are observant, hardworking and honest. You notice every detail, take pride in doing things properly and say what you think.",
        strengths: "Precision, diligence and courage. You organise well, keep high standards and are reliable to the minute.",
        watch: "Criticism and perfectionism. Your high standards can turn into fault finding, so be as kind to people as you are accurate.",
        love: "Faithful and protective, you show love by caring for your partner's practical world and expect honesty in return.",
    },
    AnimalReading {
        nature: "Dogs are loyal, honest and fair minded. You stand by your people, defend what is right and are trusted for your sincerity.",
        strengths: "Loyalty, integrity and a strong sense of duty. You make a dependable friend and a principled colleague.",
        watch: "Anxiety and pessimism. Expecting the worst wears you down, so let yourself enjoy what is going well.",
        love: "Devoted and steady, you love for life once you trust someone, and you need honesty and loyalty back.",
    },
    AnimalReading {
        nature: "Pigs are warm, generous and sincere. You enjoy life's pleasures, treat people kindly and bring an easy goodwill wherever you go.",
        strengths: "Kindness, tolerance and quiet determination. You work hard for those you love and are a forgiving, loyal friend.",
        watch: "Trusting too easily and overindulging. Your good faith can be taken advantage of, so keep an eye on your own limits.",
        love: "Affectionate and sincere, you give your whole heart and are happiest in a warm, comfortable home.",
    },
];

/// What the element of the birth year adds to the animal, Wood first.
const YEAR_ELEMENT: [&str; 5] = [
    "Wood brings growth, generosity and idealism: your animal's traits lean toward cooperation and long-term plans.",
    "Fire brings passion, confidence and drive: your animal's traits burn brighter and act faster.",
    "Earth brings patience, realism and steadiness: your animal's traits are grounded and dependable.",
    "Metal brings determination, discipline and independence: your animal's traits are firm and focused.",
    "Water brings intuition, flexibility and persuasion: your animal's traits flow through feelings and words.",
];

struct DayMasterReading {
    image: &'static str,
    core: &'static str,
    best: &'static str,
    pressure: &'static str,
}

/// The Day Master, by stem, Jia first.
const DAY_MASTERS: [DayMasterReading; 10] = [
    DayMasterReading {
        image: "A tall tree",
        core: "Jia Wood people grow straight toward their goals. You are principled, steady and protective, and others lean on you the way they lean on a strong trunk.",
        best: "Integrity, long-range vision and a natural sense of responsibility for the people around you.",
        pressure: "You can become rigid. A tree that cannot bend breaks in a storm, so practise flexibility when plans change.",
    },
    DayMasterReading {
        image: "A climbing vine",
        core: "Yi Wood people reach their goals by adapting. You are diplomatic, persistent and resourceful, finding a way around obstacles rather than through them.",
        best: "Tact, resilience and a gift for working with people and circumstances as they are.",
        pressure: "You can lean too much on others or bend so far you lose your shape. Keep your own direction in view.",
    },
    DayMasterReading {
        image: "The sun",
        core: "Bing Fire people shine. You are warm, open and generous, you like to be seen and you light up whoever you are with.",
        best: "Optimism, energy and a talent for lifting the mood and leading by example.",
        pressure: "You can burn too hot or run out of patience. Like the sun you also need time to set and rest.",
    },
    DayMasterReading {
        image: "A candle flame",
        core: "Ding Fire people give a focused, steady light. You are thoughtful, caring and perceptive, and you warm the people closest to you.",
        best: "Insight, devotion and the patience to guide others through the dark.",
        pressure: "You can be sensitive and anxious. A flame flickers in the wind, so protect your energy and your space.",
    },
    DayMasterReading {
        image: "A mountain",
        core: "Wu Earth people are solid and dependable. You are calm, protective and loyal, and people feel safe in your presence.",
        best: "Stability, patience and the strength to carry heavy responsibilities without complaint.",
        pressure: "You can be slow to move and hard to persuade. Let others shift you when the ground itself has changed.",
    },
    DayMasterReading {
        image: "A fertile field",
        core: "Ji Earth people nurture. You are practical, adaptable and generous, and you help ideas and people grow.",
        best: "Care, resourcefulness and a talent for making things work in real life.",
        pressure: "You can worry, overgive and absorb other people's troubles. Tend your own field too.",
    },
    DayMasterReading {
        image: "Raw iron, an axe",
        core: "Geng Metal people are strong and direct. You are decisive, loyal and driven by a clear sense of right and wrong.",
        best: "Courage, determination and the willingness to make the hard call.",
        pressure: "You can be blunt or harsh. Strength lands better when it is shaped with care.",
    },
    DayMasterReading {
        image: "A jewel, a fine blade",
        core: "Xin Metal people are refined and precise. You value quality, beauty and recognition, and you notice every detail.",
        best: "Elegance, high standards and a sharp, discerning mind.",
        pressure: "You can be sensitive to criticism and hard on yourself. A jewel shines with polish, not with fear of scratches.",
    },
    DayMasterReading {
        image: "The ocean, a great river",
        core: "Ren Water people are broad and powerful. You are intelligent, adventurous and resourceful, and you move with great momentum.",
        best: "Vision, adaptability and the drive to explore and connect.",
        pressure: "You can be restless or overwhelming. A river needs banks, so give your energy a direction.",
    },
    DayMasterReading {
        image: "Rain, morning mist",
        core: "Gui Water people are gentle and perceptive. You are intuitive, imaginative and quietly influential, nourishing what you touch.",
        best: "Sensitivity, insight and a subtle, persuasive way with people.",
        pressure: "You can turn secretive or moody. Mist clears when you let a little light in.",
    },
];

/// What a strong element brings, Wood first.
const STRONG: [&str; 5] = [
    "Plenty of Wood: growth, ideas and kindness come naturally. Watch for spreading yourself thin or holding views too firmly.",
    "Plenty of Fire: warmth, drive and expressiveness are yours. Watch for burning out or acting in haste.",
    "Plenty of Earth: steadiness, patience and reliability run deep. Watch for heaviness, worry or resisting change.",
    "Plenty of Metal: discipline, focus and clear judgement are strong. Watch for rigidity and being hard on yourself or others.",
    "Plenty of Water: intuition, wit and adaptability flow easily. Watch for restlessness, fear or drifting without a course.",
];

/// What an element missing from the eight characters asks for, Wood first.
const MISSING: [&str; 5] = [
    "No Wood: planning ahead and growing at your own pace may take conscious effort. Time outdoors, learning and patient goals feed it.",
    "No Fire: self-expression and enthusiasm may need to be chosen on purpose. Sunlight, movement and warm company feed it.",
    "No Earth: routine and feeling settled may not come naturally. Regular meals, a stable home base and simple habits feed it.",
    "No Metal: structure and boundaries may need extra care. Clear plans, tidy spaces and saying no when you mean it feed it.",
    "No Water: rest and reflection may be easy to skip. Quiet time, sleep and listening to your intuition feed it.",
];

/// What each pillar speaks of, year first.
const PILLAR_MEANING: [&str; 4] = [
    "Roots, family background and the face you show the world",
    "Parents, career and the setting you grow up and work in",
    "Yourself (the stem) and your closest partner (the branch)",
    "Children, hopes and the second half of life",
];

fn relation_reading(relation: Relation, year: Pillar) -> (String, String) {
    let animal = year.branch().animal;
    let label = year.label();
    let (title, text) = match relation {
        Relation::Own => (
            format!("Your own year, the {animal}"),
            format!(
                "This is your ben ming nian, the year of your own animal. Tradition sees it as a year of change and of facing yourself, when many wear red for protection. It favours careful choices, health checks and finishing what is unfinished over big gambles. The {label} year asks you to steady your pace."
            ),
        ),
        Relation::Clash => (
            "A year that clashes with you".to_owned(),
            format!(
                "Your animal sits opposite the {animal} on the zodiac circle, the strongest of the clashes (chong). Tradition reads it as a year of movement: a change of home, work or relationship is more likely, and plans can be turned around. Go slowly with risky decisions, keep a buffer of time and money, and treat change as a chance to clear what no longer fits."
            ),
        ),
        Relation::Secret => (
            "A year with a secret friend".to_owned(),
            format!(
                "Your animal and the {animal} are secret friends (liu he), one of the closest bonds of the zodiac. Help tends to arrive quietly, through people and timely chances, and partnerships formed this year are well supported."
            ),
        ),
        Relation::Trine => (
            "A year in your harmony group".to_owned(),
            format!(
                "Your animal and the {animal} belong to the same harmony triangle (san he). The year moves in a direction that suits you, so it is a good time to start projects, widen your circle and ask for what you want."
            ),
        ),
        Relation::Harm => (
            "A year of small frictions".to_owned(),
            format!(
                "Your animal and the {animal} form a harm (hai), a mild tension rather than a clash. Expect misunderstandings and hidden obstacles more than open conflict. Check details, say clearly what you mean and choose your allies with care."
            ),
        ),
        Relation::Neutral => (
            "A steady year".to_owned(),
            format!(
                "Your animal has no special tie to the {animal}, for better or worse. The year's element sets the tone more than any pull between animals, so plan as you normally would."
            ),
        ),
    };
    (title, text)
}

// ── The day ─────────────────────────────────────────────────────────────────

/// One of the Ten Gods: what a stem is to the Day Master, by element and
/// polarity, and the kind of day it makes.
struct God {
    name: &'static str,
    glyph: &'static str,
    /// The day in a few words: "steady earning".
    short: &'static str,
    day: &'static str,
    score: i32,
}

/// In the order of the element relation to the Day Master (the same, produced
/// by it, controlled by it, controlling it, producing it), each with the same
/// polarity first.
const GODS: [God; 10] = [
    God {
        name: "Companion",
        glyph: "比肩",
        short: "peers and teamwork",
        day: "A day of peers. Work alongside others and share the load, and keep your own pace rather than racing anyone.",
        score: 10,
    },
    God {
        name: "Rob Wealth",
        glyph: "劫財",
        short: "guard your money",
        day: "A day when others reach for the same things you do. Guard your money and your time, lend nothing you need, and leave gambles alone.",
        score: -20,
    },
    God {
        name: "Eating God",
        glyph: "食神",
        short: "enjoy and create",
        day: "A day of enjoyment and making things. Cook, create, teach or show your work, and let yourself rest well.",
        score: 25,
    },
    God {
        name: "Hurting Officer",
        glyph: "傷官",
        short: "mind your words",
        day: "A day of bright ideas and sharp words. Say what you think, but with care, above all to bosses and officials.",
        score: -10,
    },
    God {
        name: "Indirect Wealth",
        glyph: "偏財",
        short: "chances with money",
        day: "A day for chances with money. Side projects, sales and quick openings go better than usual, so take them lightly and do not overreach.",
        score: 20,
    },
    God {
        name: "Direct Wealth",
        glyph: "正財",
        short: "steady earning",
        day: "A day for steady earning. Practical work, bills and careful saving pay off.",
        score: 20,
    },
    God {
        name: "Seven Killings",
        glyph: "七殺",
        short: "pressure to meet with courage",
        day: "A day of pressure and push. Face what is hard with courage, but pick no fights and take no risks with your health.",
        score: -20,
    },
    God {
        name: "Direct Officer",
        glyph: "正官",
        short: "order and recognition",
        day: "A day of order and recognition. Keep your commitments and follow the rules, and authority is on your side.",
        score: 15,
    },
    God {
        name: "Indirect Resource",
        glyph: "偏印",
        short: "quiet study",
        day: "A quiet, inward day. Study, research and thinking alone go well, plans with other people less so.",
        score: 0,
    },
    God {
        name: "Direct Resource",
        glyph: "正印",
        short: "support and learning",
        day: "A day of support. Help, advice and learning come easily, so ask for what you need and rest when you can.",
        score: 20,
    },
];

/// The god a stem is to the Day Master.
fn god(master: u8, other: u8) -> &'static God {
    let (m, o) = (&STEMS[usize::from(master)], &STEMS[usize::from(other)]);
    // 0 the same element, 1 produced by the Day Master, 2 controlled by it,
    // 3 controlling it, 4 producing it.
    let step = (o.element + 5 - m.element) % 5;
    &GODS[usize::from(step) * 2 + usize::from(o.yang != m.yang)]
}

/// One of the twelve officers of the Tong Shu almanac.
struct Officer {
    name: &'static str,
    glyph: &'static str,
    text: &'static str,
    score: i32,
}

/// From the day whose branch is the month's own (Establish) onward.
const OFFICERS: [Officer; 12] = [
    Officer {
        name: "Establish",
        glyph: "建",
        text: "The almanac marks it for beginnings: start plans and meet people, but do not move house.",
        score: 5,
    },
    Officer {
        name: "Remove",
        glyph: "除",
        text: "The almanac marks it for clearing out: clean, let go and see to your health, but start no partnership.",
        score: 0,
    },
    Officer {
        name: "Full",
        glyph: "滿",
        text: "The almanac marks it for plenty: gather people, shop and stock up, but sign nothing for the long term.",
        score: 5,
    },
    Officer {
        name: "Balance",
        glyph: "平",
        text: "The almanac marks it as even: routine work and repairs go well, big launches less so.",
        score: 0,
    },
    Officer {
        name: "Stable",
        glyph: "定",
        text: "The almanac marks it for settling: commit, sign and agree, but leave travel and disputes for another day.",
        score: 5,
    },
    Officer {
        name: "Initiate",
        glyph: "執",
        text: "The almanac marks it for practical tasks: collect what is owed and keep hold of your money.",
        score: 0,
    },
    Officer {
        name: "Destruction",
        glyph: "破",
        text: "The almanac marks it for taking apart, not building: no weddings, contracts or launches.",
        score: -15,
    },
    Officer {
        name: "Danger",
        glyph: "危",
        text: "The almanac marks it for care: stay away from heights, risky travel and big bets, and keep the day quiet.",
        score: -10,
    },
    Officer {
        name: "Success",
        glyph: "成",
        text: "The almanac marks it as one of the best days: start, sign, open and celebrate.",
        score: 15,
    },
    Officer {
        name: "Receive",
        glyph: "收",
        text: "The almanac marks it for harvest: collect, close deals and bring things in, but start nothing new.",
        score: 5,
    },
    Officer {
        name: "Open",
        glyph: "開",
        text: "The almanac marks it for opening: start work, open doors and celebrate.",
        score: 10,
    },
    Officer {
        name: "Close",
        glyph: "閉",
        text: "The almanac marks it for closing: finish, save and rest, and open nothing new.",
        score: -5,
    },
];

/// The officer of a day: its branch counted from the month's.
fn officer(day: Pillar, month: Pillar) -> &'static Officer {
    &OFFICERS[usize::from((day.branch + 12 - month.branch) % 12)]
}

/// What the day's animal does to the member's own, in a sentence, with its
/// weight; none when the two have no tie.
fn day_animal(relation: Relation, yours: &str, today: &str) -> Option<(String, i32)> {
    match relation {
        Relation::Own => Some((
            format!(
                "A {today} day, the day of your own animal: you are noticed more, so act with intention."
            ),
            5,
        )),
        Relation::Clash => Some((
            format!(
                "The {today} clashes with your {yours}: plans can change at short notice, so keep the day loose and leave big decisions for another day."
            ),
            -25,
        )),
        Relation::Secret => Some((
            format!(
                "The {today} is your {yours}’s secret friend: quiet help and good timing are on your side."
            ),
            20,
        )),
        Relation::Trine => Some((
            format!(
                "The {today} is in your {yours}’s harmony group: people and plans fall in step with you."
            ),
            15,
        )),
        Relation::Harm => Some((
            format!(
                "The {today} harms your {yours}: small misunderstandings come easily, so check the details and say plainly what you mean."
            ),
            -10,
        )),
        Relation::Neutral => None,
    }
}

const SELF_CLASH: &str = "It also clashes with your day pillar, the pillar of yourself: look after your health and your closest ties.";

fn day_label(score: i32) -> &'static str {
    match score {
        25.. => "Very good day",
        10..=24 => "Good day",
        -9..=9 => "Neutral day",
        _ => "Difficult day",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GodOut {
    name: &'static str,
    glyph: &'static str,
    short: &'static str,
    text: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OfficerOut {
    name: &'static str,
    glyph: &'static str,
    text: &'static str,
}

/// The member's day.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TodayOut {
    /// The member's civil date, "2026-11-30".
    date: String,
    /// The day's pillar: "Fire Horse".
    pillar: String,
    stem_glyph: &'static str,
    branch_glyph: &'static str,
    animal: &'static str,
    element: &'static str,
    /// The month of the solar calendar the day falls in: "Fire Rat".
    month: String,
    score: i32,
    label: &'static str,
    god: GodOut,
    /// What the day's animal does to the member's own; absent when no tie.
    #[serde(skip_serializing_if = "Option::is_none")]
    with_you: Option<String>,
    /// Said when the day's animal clashes with the day pillar of birth.
    #[serde(skip_serializing_if = "Option::is_none")]
    self_clash: Option<&'static str>,
    officer: OfficerOut,
}

/// The day of `date`, whose noon Sun stands at `sun`, for this chart and
/// zodiac animal.
fn day_reading(c: &Chart, zodiac_branch: u8, date: NaiveDate, sun: f64) -> TodayOut {
    let day = day_pillar(date);
    let (_, _, month) = solar_pillars(date.year(), date.month(), eph::norm(sun));
    let g = god(c.day.stem, day.stem);
    let o = officer(day, month);
    let with_you = day_animal(
        relation(zodiac_branch, day.branch),
        BRANCHES[usize::from(zodiac_branch)].animal,
        day.branch().animal,
    );
    let self_clash = (c.day.branch != zodiac_branch && (day.branch + 12 - c.day.branch) % 12 == 6)
        .then_some(SELF_CLASH);
    let score = g.score
        + o.score
        + with_you.as_ref().map_or(0, |(_, weight)| *weight)
        + if self_clash.is_some() { -10 } else { 0 };
    TodayOut {
        date: date.format("%Y-%m-%d").to_string(),
        pillar: day.label(),
        stem_glyph: day.stem().glyph,
        branch_glyph: day.branch().glyph,
        animal: day.branch().animal,
        element: ELEMENTS[usize::from(day.stem().element)],
        month: month.label(),
        score,
        label: day_label(score),
        god: GodOut {
            name: g.name,
            glyph: g.glyph,
            short: g.short,
            text: g.day,
        },
        with_you: with_you.map(|(text, _)| text),
        self_clash,
        officer: OfficerOut {
            name: o.name,
            glyph: o.glyph,
            text: o.text,
        },
    }
}

// ── The answer ──────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Birth {
    /// The moment of birth, as the natal chart takes it.
    birth_date: String,
    latitude: f64,
    longitude: f64,
    /// The birthplace's offset from UTC at the moment of birth, in hours.
    timezone_offset: f64,
    /// The member's own civil date, "2026-11-30"; the date in UTC when absent.
    today: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PillarOut {
    name: &'static str,
    meaning: &'static str,
    stem: &'static str,
    stem_glyph: &'static str,
    branch: &'static str,
    branch_glyph: &'static str,
    animal: &'static str,
    element: &'static str,
    branch_element: &'static str,
    yang: bool,
    /// The double hour of the hour pillar, in local solar time.
    #[serde(skip_serializing_if = "Option::is_none")]
    hours: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ZodiacOut {
    year: i32,
    animal: &'static str,
    element: &'static str,
    yang: bool,
    stem: &'static str,
    stem_glyph: &'static str,
    branch: &'static str,
    branch_glyph: &'static str,
    /// Lunar New Year of the civil year of birth, when known.
    new_year: Option<String>,
    nature: &'static str,
    strengths: &'static str,
    watch: &'static str,
    love: &'static str,
    element_note: &'static str,
    best_matches: Vec<&'static str>,
    clash: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DayMasterOut {
    stem: &'static str,
    glyph: &'static str,
    element: &'static str,
    yang: bool,
    image: &'static str,
    core: &'static str,
    best: &'static str,
    pressure: &'static str,
}

#[derive(Serialize)]
struct ElementOut {
    element: &'static str,
    count: u8,
}

#[derive(Serialize)]
struct Note {
    element: &'static str,
    text: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct YearOut {
    year: i32,
    animal: &'static str,
    element: &'static str,
    stem_glyph: &'static str,
    branch_glyph: &'static str,
    title: String,
    text: String,
}

#[derive(Serialize)]
struct Caveat {
    title: &'static str,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    success: bool,
    zodiac: ZodiacOut,
    pillars: [PillarOut; 4],
    day_master: DayMasterOut,
    elements: [ElementOut; 5],
    strong: Vec<Note>,
    missing: Vec<Note>,
    this_year: YearOut,
    today: TodayOut,
    /// The local true solar time the day and hour were read at, "13:42".
    solar_time: String,
    /// Minutes the Sun's time ran ahead of the clock (behind when negative).
    solar_minus_clock: i64,
    caveats: Vec<Caveat>,
}

fn pillar_out(index: usize, p: Pillar) -> PillarOut {
    const NAMES: [&str; 4] = ["Year", "Month", "Day", "Hour"];
    PillarOut {
        name: NAMES[index],
        meaning: PILLAR_MEANING[index],
        stem: p.stem().name,
        stem_glyph: p.stem().glyph,
        branch: p.branch().name,
        branch_glyph: p.branch().glyph,
        animal: p.branch().animal,
        element: ELEMENTS[usize::from(p.stem().element)],
        branch_element: ELEMENTS[usize::from(p.branch().element)],
        yang: p.stem().yang,
        hours: (index == 3).then_some(p.branch().hours),
    }
}

fn long_date(d: NaiveDate) -> String {
    d.format("%-d %B %Y").to_string()
}

/// Everything the page shows, for one birth, at the moment `now`, with the
/// member's day `today`, whose noon Sun stands at `today_sun`.
fn reading(
    c: &Chart,
    latitude: f64,
    now: DateTime<Utc>,
    today: NaiveDate,
    today_sun: f64,
) -> Answer {
    let zodiac = Pillar::of_year(c.zodiac_year);
    let animal = &ANIMALS[usize::from(zodiac.branch)];
    let pillars = [c.year, c.month, c.day, c.hour];
    let mut counts = [0u8; 5];
    for p in pillars {
        counts[usize::from(p.stem().element)] += 1;
        counts[usize::from(p.branch().element)] += 1;
    }
    let dm = &DAY_MASTERS[usize::from(c.day.stem)];
    // The year in China now, by Lunar New Year.
    let current_year = zodiac_year_of((now + Duration::hours(8)).date_naive());
    let current = Pillar::of_year(current_year);
    let (title, text) = relation_reading(relation(zodiac.branch, current.branch), current);
    let solar_minus_clock = (c.solar - c.civil).num_minutes();
    Answer {
        success: true,
        zodiac: ZodiacOut {
            year: c.zodiac_year,
            animal: zodiac.branch().animal,
            element: ELEMENTS[usize::from(zodiac.stem().element)],
            yang: zodiac.stem().yang,
            stem: zodiac.stem().name,
            stem_glyph: zodiac.stem().glyph,
            branch: zodiac.branch().name,
            branch_glyph: zodiac.branch().glyph,
            new_year: c.new_year.map(long_date),
            nature: animal.nature,
            strengths: animal.strengths,
            watch: animal.watch,
            love: animal.love,
            element_note: YEAR_ELEMENT[usize::from(zodiac.stem().element)],
            best_matches: best_matches(zodiac.branch),
            clash: BRANCHES[usize::from((zodiac.branch + 6) % 12)].animal,
        },
        pillars: [
            pillar_out(0, c.year),
            pillar_out(1, c.month),
            pillar_out(2, c.day),
            pillar_out(3, c.hour),
        ],
        day_master: DayMasterOut {
            stem: c.day.stem().name,
            glyph: c.day.stem().glyph,
            element: ELEMENTS[usize::from(c.day.stem().element)],
            yang: c.day.stem().yang,
            image: dm.image,
            core: dm.core,
            best: dm.best,
            pressure: dm.pressure,
        },
        elements: std::array::from_fn(|i| ElementOut {
            element: ELEMENTS[i],
            count: counts[i],
        }),
        strong: (0..5)
            .filter(|&i| counts[i] >= 3)
            .map(|i| Note {
                element: ELEMENTS[i],
                text: STRONG[i],
            })
            .collect(),
        missing: (0..5)
            .filter(|&i| counts[i] == 0)
            .map(|i| Note {
                element: ELEMENTS[i],
                text: MISSING[i],
            })
            .collect(),
        this_year: YearOut {
            year: current_year,
            animal: current.branch().animal,
            element: ELEMENTS[usize::from(current.stem().element)],
            stem_glyph: current.stem().glyph,
            branch_glyph: current.branch().glyph,
            title,
            text,
        },
        today: day_reading(c, zodiac.branch, today, today_sun),
        solar_time: c.solar.format("%H:%M").to_string(),
        solar_minus_clock,
        caveats: caveats(c, latitude, solar_minus_clock),
    }
}

/// The caveats that apply to this birth, most important first.
fn caveats(c: &Chart, latitude: f64, solar_minus_clock: i64) -> Vec<Caveat> {
    let mut out = Vec::new();
    let zodiac = Pillar::of_year(c.zodiac_year);
    let solar = Pillar::of_year(c.solar_year);
    // 1. Two calendars for one year.
    let text = match (c.new_year, c.zodiac_year == c.solar_year) {
        (Some(first), false) => format!(
            "Popular zodiac guides start the year at Lunar New Year, which fell on {}. By that count you are a {}. Four Pillars astrology starts the year at Lichun, the start of spring, when the Sun reaches 315 degrees in early February, and by that count your year pillar is the {}. Both are traditional, and the difference is real for births between the two dates. This page shows each where it belongs: the animal by Lunar New Year, the pillars by Lichun.",
            long_date(first),
            zodiac.label(),
            solar.label(),
        ),
        (Some(first), true) => format!(
            "Popular zodiac guides start the year at Lunar New Year, which fell on {}. Four Pillars astrology starts it at Lichun, the start of spring in early February. For your birth both give the {} year, so there is no disagreement to worry about.",
            long_date(first),
            zodiac.label(),
        ),
        (None, _) => "Lunar New Year dates are kept here for 1900 to 2100. For a birth outside those years the animal follows Lichun, the start of spring, as Four Pillars astrology does.".to_owned(),
    };
    out.push(Caveat {
        title: "Which day the year begins",
        text,
    });
    // 2. Solar time.
    let clock_branch = hour_branch(c.civil);
    let solar_branch = c.hour.branch;
    let ahead = if solar_minus_clock >= 0 {
        "ahead of"
    } else {
        "behind"
    };
    let hour_note = if clock_branch == solar_branch {
        "Read by the clock instead, your hour pillar would be the same.".to_owned()
    } else {
        format!(
            "Read by the clock instead, as some practitioners do, your hour would be the {} hour, not the {}.",
            BRANCHES[usize::from(clock_branch)].animal,
            c.hour.branch().animal
        )
    };
    out.push(Caveat {
        title: "Sun time, not clock time",
        text: format!(
            "The day and hour pillars are read in local solar time: where the Sun stood at your birthplace, not what the clock said. At your birth the Sun's time ran {} minutes {ahead} the clock (from your longitude and the time of year), so your hour pillar is read at {}. {hour_note}",
            solar_minus_clock.abs(),
            c.solar.format("%H:%M"),
        ),
    });
    // 3. The Rat hour between 23:00 and midnight.
    if c.solar.hour() == 23 {
        let same_day = day_pillar(c.solar.date());
        out.push(Caveat {
            title: "Born in the late Rat hour",
            text: format!(
                "You were born between 23:00 and midnight, solar time. Most schools begin the next day at 23:00, which is what this reading does, giving a {} {} day. Schools that wait for midnight would read the day as {} {}, and the Day Master would change with it.",
                c.day.stem().name,
                c.day.branch().name,
                same_day.stem().name,
                same_day.branch().name,
            ),
        });
    }
    // 4. Birth time accuracy.
    let minutes = i64::from(c.solar.minute())
        + if c.solar.hour().is_multiple_of(2) {
            60
        } else {
            0
        };
    let to_edge = minutes.min(120 - minutes);
    if to_edge <= 15 {
        out.push(Caveat {
            title: "Close to a change of hour",
            text: format!(
                "Your birth falls {to_edge} minutes from the edge of a double hour. If the recorded time is even a little off, the hour pillar could be the neighbouring one, so treat the hour pillar with care."
            ),
        });
    } else {
        out.push(Caveat {
            title: "Your birth time matters",
            text: "The hour pillar covers a two-hour window, so a birth time remembered roughly can still give the right pillar. If your time is a guess, read the hour pillar lightly.".to_owned(),
        });
    }
    // 5. Close to a solar term.
    let from_term = ((c.sun - 315.).rem_euclid(30.)).min(30. - (c.sun - 315.).rem_euclid(30.));
    if from_term < 0.25 {
        let what =
            if (c.sun - 315.).rem_euclid(360.) < 0.25 || (c.sun - 315.).rem_euclid(360.) > 359.75 {
                "year and month pillars"
            } else {
                "month pillar"
            };
        out.push(Caveat {
            title: "Born on a change of season",
            text: format!(
                "The Sun was within a few hours of a solar term at your birth, so your {what} depend on the exact minute. A small error in the birth time could change them."
            ),
        });
    }
    // 6. The southern hemisphere.
    if latitude < 0. {
        out.push(Caveat {
            title: "Born south of the equator",
            text: "The months of Four Pillars follow the seasons of China. A minority of practitioners turn them by six months for the southern hemisphere. This reading keeps the classical order, as most do.".to_owned(),
        });
    }
    // 7. Early dates.
    if c.civil.year() < 1929 && c.new_year.is_some() {
        out.push(Caveat {
            title: "An early birth date",
            text: "Before 1929 the Chinese calendar was reckoned on Beijing's local time rather than UTC+8. In a few years that moves Lunar New Year by a day, so the animal of a birth on New Year's Day itself can differ.".to_owned(),
        });
    }
    // 8. What is left out.
    out.push(Caveat {
        title: "What this reading leaves out",
        text: "A full Four Pillars consultation also weighs the hidden stems inside each branch, the Ten Gods, the strength of the Day Master and its useful element, and the ten-year luck pillars, whose direction tradition sets by sex. Those need a practitioner's judgement and are not shown here. The element count here uses each branch's main element only.".to_owned(),
    });
    // 9. Names.
    out.push(Caveat {
        title: "Names vary",
        text: "The Goat is also called the Sheep or Ram, and the Pig the Boar. Vietnam's zodiac has the Cat in place of the Rabbit and the Buffalo for the Ox. Transliterations of the stems and branches differ between books too.".to_owned(),
    });
    // 10. What it is.
    out.push(Caveat {
        title: "A tradition, not a science",
        text: "Chinese astrology is a cultural tradition more than two thousand years old, used for reflection and for timing. It is not a science and makes no reliable prediction. Read it as a mirror, not a verdict.".to_owned(),
    });
    out
}

/// The Chinese astrology of a birth. Only the Sun is asked of the ephemeris,
/// through its cache and shared requests; everything else is arithmetic on
/// fixed tables. The birth travels in the body, never in an address.
async fn chinese(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Birth>,
) -> Result<Json<Answer>> {
    let at = date(&b.birth_date)?;
    if !(-90.0..=90.).contains(&b.latitude)
        || !(-180.0..=180.).contains(&b.longitude)
        || !(-14.0..=14.).contains(&b.timezone_offset)
    {
        return Err(Error::Invalid);
    }
    let now = Utc::now();
    // The member's day, within two days of the date in UTC: their own date,
    // whichever side of the date line they are.
    let today = match &b.today {
        Some(text) => NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| Error::Invalid)?,
        None => now.date_naive(),
    };
    if (today - now.date_naive()).num_days().abs() > 2 {
        return Err(Error::Invalid);
    }
    let noon = today.and_hms_opt(12, 0, 0).ok_or(Error::Invalid)?.and_utc();
    let permit = s
        .core
        .cpu
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::Unavailable)?;
    let (sun, sky) = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        eph::charting(|| Ok::<_, anyhow::Error>((eph::position(at, 0)?, eph::position(noon, 0)?)))
    })
    .await
    .map_err(|_| Error::Unavailable)?
    .map_err(|_| Error::Unavailable)?;
    let offset = (b.timezone_offset * 60.).round() as i64;
    let c = chart(at, sun.longitude, b.longitude, offset);
    Ok(Json(reading(&c, b.latitude, now, today, sky.longitude)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0)
            .single()
            .unwrap_or_default()
    }
    fn name(p: Pillar) -> String {
        format!("{} {}", p.stem().name, p.branch().name)
    }

    #[test]
    fn the_day_count_matches_known_days() {
        let day = |y, m, d| {
            name(day_pillar(
                NaiveDate::from_ymd_opt(y, m, d).unwrap_or_default(),
            ))
        };
        assert_eq!(day(1949, 10, 1), "Jia Zi");
        assert_eq!(day(2000, 1, 1), "Wu Wu");
        // Sixty days later the cycle is back where it was.
        assert_eq!(day(1949, 11, 30), "Jia Zi");
        assert_eq!(day(1949, 10, 2), "Yi Chou");
    }

    #[test]
    fn years_months_and_hours_follow_their_rules() {
        assert_eq!(name(Pillar::of_year(1984)), "Jia Zi");
        assert_eq!(name(Pillar::of_year(1990)), "Geng Wu");
        assert_eq!(name(Pillar::of_year(2026)), "Bing Wu");
        assert_eq!(Pillar::of_year(2026).label(), "Fire Horse");
        // 15 June 1990, 10:30 UTC in Warsaw (UTC+2): the Sun at 84°.
        let c = chart(utc(1990, 6, 15, 10, 30), 84.07, 21.0122, 120);
        assert_eq!(name(c.year), "Geng Wu");
        // The Horse month (Mangzhong to Xiaoshu) of a Geng year is Ren Wu.
        assert_eq!(name(c.month), "Ren Wu");
        // Solar time is the clock moved by 84 minutes of longitude and the
        // small June equation of time: just before noon, the Horse hour.
        assert_eq!(c.solar.format("%H").to_string(), "11");
        assert_eq!(c.hour.branch().animal, "Horse");
        // The first solar month of 2026 is Geng Yin ("five tigers": Bing year).
        let spring = chart(utc(2026, 2, 10, 4, 0), 321., 116.4, 480);
        assert_eq!(
            (name(spring.year), name(spring.month)),
            ("Bing Wu".to_owned(), "Geng Yin".to_owned())
        );
        // A Jia day's Zi hour is Jia Zi ("five rats").
        assert_eq!(
            name(hour_pillar(Pillar { stem: 0, branch: 0 }, 0)),
            "Jia Zi"
        );
        assert_eq!(
            name(hour_pillar(Pillar { stem: 1, branch: 1 }, 0)),
            "Bing Zi"
        );
    }

    #[test]
    fn lunar_new_year_and_lichun_are_kept_apart() {
        // 1990: Lunar New Year on 27 January, Lichun on 4 February.
        let before_both = chart(utc(1990, 1, 20, 12, 0), 300., 0., 0);
        assert_eq!(
            (before_both.zodiac_year, before_both.solar_year),
            (1989, 1989)
        );
        let between = chart(utc(1990, 2, 1, 12, 0), 312., 0., 0);
        assert_eq!((between.zodiac_year, between.solar_year), (1990, 1989));
        let after_both = chart(utc(1990, 2, 10, 12, 0), 321., 0., 0);
        assert_eq!(
            (after_both.zodiac_year, after_both.solar_year),
            (1990, 1990)
        );
        // December belongs to its own year in both.
        let december = chart(utc(1990, 12, 30, 12, 0), 278., 0., 0);
        assert_eq!((december.zodiac_year, december.solar_year), (1990, 1990));
        // The civil date decides the animal: 26 January 1990, 20:00 in New
        // York is 27 January in UTC and still the Snake year locally.
        let new_york = chart(utc(1990, 1, 27, 1, 0), 306.6, -74., -300);
        assert_eq!(new_york.zodiac_year, 1989);
        // Outside the table the animal follows Lichun.
        let early = chart(utc(1850, 3, 1, 12, 0), 340., 0., 0);
        assert_eq!((early.new_year, early.zodiac_year), (None, 1850));
    }

    #[test]
    fn the_table_holds_known_new_years_and_nothing_impossible() {
        for (year, month, day) in [
            (1900, 1, 31),
            (1985, 2, 20),
            (1990, 1, 27),
            (2000, 2, 5),
            (2020, 1, 25),
            (2024, 2, 10),
            (2025, 1, 29),
            (2026, 2, 17),
            (2033, 1, 31),
            (2034, 2, 19),
            (2100, 2, 9),
        ] {
            assert_eq!(
                new_year_of(year),
                NaiveDate::from_ymd_opt(year, month, day),
                "{year}"
            );
        }
        for (i, (m, d)) in NEW_YEAR.iter().enumerate() {
            assert!(
                (*m == 1 && *d >= 21) || (*m == 2 && *d <= 20),
                "{}: {m}-{d}",
                1900 + i
            );
        }
        assert_eq!(new_year_of(1899), None);
        assert_eq!(new_year_of(2101), None);
    }

    #[test]
    fn the_rat_hour_starts_the_next_day() {
        // 23:30 solar time on 30 September 1949 is already 1 October, Jia Zi,
        // and its hour is the Jia Zi hour.
        let c = chart(utc(1949, 9, 30, 15, 30), 187., 120., 480);
        assert_eq!(c.solar.format("%d %H").to_string(), "30 23");
        assert_eq!(name(c.day), "Jia Zi");
        assert_eq!(name(c.hour), "Jia Zi");
    }

    #[test]
    fn relations_are_the_classical_ones() {
        let animal = |a: &str| {
            BRANCHES
                .iter()
                .position(|b| b.animal == a)
                .map(|i| i as u8)
                .unwrap_or(99)
        };
        let rel = |a, b| relation(animal(a), animal(b));
        assert_eq!(rel("Horse", "Horse"), Relation::Own);
        assert_eq!(rel("Rat", "Horse"), Relation::Clash);
        assert_eq!(rel("Goat", "Horse"), Relation::Secret);
        assert_eq!(rel("Tiger", "Horse"), Relation::Trine);
        assert_eq!(rel("Dog", "Horse"), Relation::Trine);
        assert_eq!(rel("Ox", "Horse"), Relation::Harm);
        assert_eq!(rel("Rabbit", "Horse"), Relation::Neutral);
        assert_eq!(best_matches(animal("Horse")), vec!["Dog", "Goat", "Tiger"]);
        assert_eq!(best_matches(animal("Rat")), vec!["Dragon", "Monkey", "Ox"]);
    }

    #[test]
    fn the_readings_are_whole_plain_sentences() {
        let mut seen = std::collections::HashSet::new();
        let mut texts: Vec<&str> = Vec::new();
        for a in &ANIMALS {
            texts.extend([a.nature, a.strengths, a.watch, a.love]);
        }
        for d in &DAY_MASTERS {
            texts.extend([d.core, d.best, d.pressure]);
        }
        texts.extend(YEAR_ELEMENT);
        texts.extend(STRONG);
        texts.extend(MISSING);
        texts.extend(GODS.iter().map(|g| g.day));
        texts.extend(OFFICERS.iter().map(|o| o.text));
        texts.push(SELF_CLASH);
        let animals: Vec<String> = [
            Relation::Own,
            Relation::Clash,
            Relation::Secret,
            Relation::Trine,
            Relation::Harm,
        ]
        .into_iter()
        .filter_map(|r| day_animal(r, "Rat", "Horse").map(|(text, _)| text))
        .collect();
        texts.extend(animals.iter().map(String::as_str));
        for text in texts {
            assert!(text.ends_with('.'), "{text}");
            for banned in ['—', '–', '!', ';'] {
                assert!(!text.contains(banned), "{banned} in {text}");
            }
            assert!(seen.insert(text), "said twice: {text}");
        }
    }

    #[test]
    fn a_reading_has_every_part_and_counts_eight_characters() {
        let c = chart(utc(1990, 6, 15, 10, 30), 84.07, 21.0122, 120);
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap_or_default();
        let answer = reading(&c, 52.23, utc(2026, 11, 29, 12, 0), day, 247.4);
        assert_eq!(answer.zodiac.animal, "Horse");
        assert_eq!(answer.zodiac.element, "Metal");
        assert_eq!(answer.this_year.year, 2026);
        assert_eq!(answer.this_year.animal, "Horse");
        assert_eq!(answer.this_year.title, "Your own year, the Horse");
        assert_eq!(
            answer
                .elements
                .iter()
                .map(|e| u32::from(e.count))
                .sum::<u32>(),
            8
        );
        assert!(answer.caveats.len() >= 5);
        let value = serde_json::to_value(&answer).unwrap_or_default();
        for key in [
            "zodiac",
            "pillars",
            "dayMaster",
            "elements",
            "thisYear",
            "today",
            "solarTime",
            "caveats",
        ] {
            assert!(!value[key].is_null(), "{key}");
        }
        assert_eq!(value["pillars"][2]["meaning"], PILLAR_MEANING[2]);
        // Before the year's New Year the year in China is the one before.
        let january = reading(&c, 52.23, utc(2026, 1, 20, 12, 0), day, 247.4);
        assert_eq!(
            (january.this_year.year, january.this_year.animal),
            (2025, "Snake")
        );
    }

    #[test]
    fn the_ten_gods_follow_element_and_polarity() {
        // Jia, yang Wood, against each stem from Jia to Gui.
        let names: Vec<&str> = (0..10u8).map(|stem| god(0, stem).name).collect();
        assert_eq!(
            names,
            [
                "Companion",
                "Rob Wealth",
                "Eating God",
                "Hurting Officer",
                "Indirect Wealth",
                "Direct Wealth",
                "Seven Killings",
                "Direct Officer",
                "Indirect Resource",
                "Direct Resource",
            ]
        );
        // Gui, yin Water: Bing (yang Fire) is the wealth it controls, of the other polarity.
        assert_eq!(god(9, 2).name, "Direct Wealth");
        // Wu, yang Earth, is controlled by Jia (yang Wood).
        assert_eq!(god(4, 0).name, "Seven Killings");
    }

    #[test]
    fn the_officer_counts_from_the_month() {
        let tiger_month = Pillar { stem: 2, branch: 2 };
        let day = |branch| Pillar { stem: 0, branch };
        // The month's own branch establishes, the one opposite destroys.
        assert_eq!(officer(day(2), tiger_month).name, "Establish");
        assert_eq!(officer(day(8), tiger_month).name, "Destruction");
        assert_eq!(officer(day(10), tiger_month).name, "Success");
        assert_eq!(officer(day(1), tiger_month).name, "Close");
    }

    #[test]
    fn a_day_reads_the_gods_the_animals_and_the_almanac() {
        // A Jia Zi Day Master born in a Rat year, on a Jia Zi day itself.
        let c = chart(utc(1984, 6, 15, 10, 30), 84.07, 21.0122, 120);
        assert_eq!(
            (c.day.stem, c.day.branch),
            (
                day_pillar(c.civil.date()).stem,
                day_pillar(c.civil.date()).branch
            )
        );
        let mut date = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap_or_default();
        // Find the next day whose animal clashes with the Rat: a Horse day.
        while day_pillar(date).branch != 6 {
            date = date.succ_opt().unwrap_or(date);
        }
        let day = day_reading(&c, 0, date, 240.);
        assert_eq!(day.animal, "Horse");
        assert!(
            day.with_you
                .as_deref()
                .unwrap_or_default()
                .starts_with("The Horse clashes with your Rat")
        );
        assert_eq!(day.god.name, god(c.day.stem, day_pillar(date).stem).name);
        // The Sun at 240° is in the Pig month (225° to 255°): the officer counts from the Pig.
        // A Horse day counted from the Pig: seven steps, Danger.
        assert_eq!(day.officer.name, "Danger");
        assert_eq!(day.label, day_label(day.score));
        let value = serde_json::to_value(&day).unwrap_or_default();
        for key in [
            "pillar",
            "stemGlyph",
            "branchGlyph",
            "month",
            "score",
            "label",
            "god",
            "officer",
        ] {
            assert!(!value[key].is_null(), "{key}");
        }
    }
}
