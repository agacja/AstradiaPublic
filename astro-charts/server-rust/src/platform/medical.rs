//! Medical astrology: the body read through the birth chart, as the tradition
//! read it from Manilius and Ptolemy to the almanac makers and Lilly.
//!
//! - The body map lays the zodiac over the body from the head (Aries) to the
//!   feet (Pisces). Each sign takes the planets standing in it, the Ascendant
//!   (the body itself) and the cusp of the sixth house (daily health), and
//!   squares or oppositions from Mars or Saturn to the planets in it. A sign is
//!   Sensitive when Mars or Saturn stands in it (unless strong there) or
//!   presses on a planet in it, Supported when Venus or Jupiter stands in it
//!   (unless weak there), Emphasised when the Ascendant, the sixth house or a
//!   personal planet is there, and Quiet otherwise. The outer planets stay
//!   years in a sign, so they change a sign's tone only on the Ascendant or in
//!   the first or sixth house.
//! - Each planet rules a system of the body; its sign says where that system
//!   works, its essential dignity how well, and the first, sixth, eighth and
//!   twelfth houses add what tradition watches there.
//! - The temperament is tallied as Lilly tallied it, quality by quality: the
//!   Ascendant, its ruler by nature and by sign, planets in the first house
//!   or within 5 degrees of an aspect to the Ascendant, the Moon by sign and
//!   by phase, planets within 5 degrees of an aspect to the Moon, and the
//!   season of the Sun each count one of hot or cold and one of moist or dry.
//!   The leading heat and moisture name the temperament, ties going to the
//!   factor counted first. The simple count beside it gives one vote to a
//!   finished temperament from the Ascendant, its ruler's sign, the planets in
//!   the first house, the Moon's sign and phase and the Sun's season.
//! - The rulers of the Ascendant (the body) and of the sixth house (daily
//!   health): their signs, dignity and houses, and how they meet: mutual
//!   reception, one receiving the other, an aspect, or not at all.
//! - The contacts on the Sun, the Moon and the Ascendant: Mars and Saturn by
//!   conjunction, square and opposition, Saturn by trine and sextile, Venus
//!   and Jupiter, a light on the Ascendant, the Midheaven or the Descendant,
//!   and Uranus by conjunction, square and opposition as modern astrology
//!   reads it.
//! - The body now reads the sky of the hour against the chart: the Moon's sign
//!   (the part of the body the almanacs' Zodiac Man lit that day), transits of
//!   Mars to Pluto to the Sun, the Moon and the Ascendant within 2 or 3 degrees,
//!   building or easing by the planet's motion, and Mars, Jupiter and Saturn
//!   crossing the first, sixth, eighth and twelfth houses.
//! - Chiron, a modern addition (found in 1977), is read as the wounded healer:
//!   its sign marks an old tender spot on the body map and its house the part
//!   of life it touches, and its return, squares and opposition to its own
//!   place, or its touching the Sun, the Moon or the Ascendant, join the body
//!   now. It never changes a sign's tone, which follows the tradition.
//!
//! Everything is read from the natal chart, so the ephemeris is asked only for
//! that chart, through its cache: a member who has opened their chart costs no
//! new request. The texts are fixed tables; the member's own reading is put
//! together from them.
use super::{Error, Platform, Result, charts::date};
use crate::{ephemeris as eph, security::strict};
use axum::{Json, Router, extract::State, routing::post};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub fn router() -> Router<Platform> {
    Router::new().route("/api/astrology/medical", post(medical))
}

// Planets, in the order of `eph::PLANETS`.
const SUN: usize = 0;
const MOON: usize = 1;
const VENUS: usize = 3;
const MARS: usize = 4;
const JUPITER: usize = 5;
const SATURN: usize = 6;
const URANUS: usize = 7;
/// Uranus, Neptune and Pluto: generational, years in each sign.
const fn is_outer(planet: usize) -> bool {
    planet >= 7
}
const PLANET_SYMBOLS: [&str; 10] = ["☉", "☽", "☿", "♀", "♂", "♃", "♄", "♅", "♆", "♇"];
/// The signs' glyphs as text, not emoji.
const SIGN_SYMBOLS: [&str; 12] = [
    "♈\u{fe0e}",
    "♉\u{fe0e}",
    "♊\u{fe0e}",
    "♋\u{fe0e}",
    "♌\u{fe0e}",
    "♍\u{fe0e}",
    "♎\u{fe0e}",
    "♏\u{fe0e}",
    "♐\u{fe0e}",
    "♑\u{fe0e}",
    "♒\u{fe0e}",
    "♓\u{fe0e}",
];
const ORDINALS: [&str; 13] = [
    "", "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
    "tenth", "eleventh", "twelfth",
];

/// The traditional ruler of each sign, which medical astrology keeps.
const RULER: [usize; 12] = [
    MARS, VENUS, 2, MOON, SUN, 2, VENUS, MARS, JUPITER, SATURN, SATURN, JUPITER,
];

/// Fire, earth, air and water, in the order the signs repeat them.
const fn element(sign: usize) -> usize {
    sign % 4
}

// ── Essential dignity ───────────────────────────────────────────────────────

struct Dignity {
    home: &'static [usize],
    exalted: usize,
    detriment: &'static [usize],
    fall: usize,
}

/// The seven classical planets, at home and exalted, and opposite both.
const DIGNITY: [Dignity; 7] = [
    Dignity {
        home: &[4],
        exalted: 0,
        detriment: &[10],
        fall: 6,
    },
    Dignity {
        home: &[3],
        exalted: 1,
        detriment: &[9],
        fall: 7,
    },
    Dignity {
        home: &[2, 5],
        exalted: 5,
        detriment: &[8, 11],
        fall: 11,
    },
    Dignity {
        home: &[1, 6],
        exalted: 11,
        detriment: &[7, 0],
        fall: 5,
    },
    Dignity {
        home: &[0, 7],
        exalted: 9,
        detriment: &[6, 1],
        fall: 3,
    },
    Dignity {
        home: &[8, 11],
        exalted: 3,
        detriment: &[2, 5],
        fall: 9,
    },
    Dignity {
        home: &[9, 10],
        exalted: 6,
        detriment: &[3, 4],
        fall: 0,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Condition {
    Strong,
    Weak,
    Neutral,
}

/// How a planet stands in a sign, and the clause that says so.
fn condition(planet: usize, sign: usize) -> (Condition, &'static str) {
    let Some(d) = DIGNITY.get(planet) else {
        return (Condition::Neutral, "");
    };
    if d.home.contains(&sign) {
        (Condition::Strong, "It is strong there, in its own sign")
    } else if d.exalted == sign {
        (Condition::Strong, "It is exalted there, at its best")
    } else if d.detriment.contains(&sign) {
        (
            Condition::Weak,
            "It is weak there, in the sign opposite its own",
        )
    } else if d.fall == sign {
        (Condition::Weak, "It is in its fall there, at its weakest")
    } else {
        (Condition::Neutral, "")
    }
}

// ── The body, sign by sign ──────────────────────────────────────────────────

struct Zone {
    area: &'static str,
    parts: &'static str,
    /// The area as it reads inside a sentence.
    phrase: &'static str,
    governs: &'static str,
    care: &'static str,
}

const ZONES: [Zone; 12] = [
    Zone {
        area: "Head and face",
        parts: "Head, face, brain, eyes and upper jaw",
        phrase: "the head and face",
        governs: "Aries rules the head: the skull, the face, the eyes and the brain behind them. Tradition gives it heat and speed, so what goes wrong here comes fast and runs hot: headaches, fevers, sinus pressure, eye strain and knocks to the head.",
        care: "Cool the head and slow the pace. Regular meals, enough water, breaks from screens and real sleep do more here than anything else. Protect the head in sport and on the road.",
    },
    Zone {
        area: "Neck and throat",
        parts: "Neck, throat, voice, thyroid, ears and lower jaw",
        phrase: "the neck and throat",
        governs: "Taurus rules the neck and throat: the voice, the thyroid, the tonsils and the muscles that hold the head up. It is a slow, steady sign, so its troubles build quietly: sore throats, a stiff neck, a clenched jaw, a voice that goes when you are tired.",
        care: "Keep the neck warm and loose. Stretch it, unclench the jaw, and rest the voice after long talking. Taurus also rules the appetite, so simple, regular meals suit it better than rich ones.",
    },
    Zone {
        area: "Shoulders, arms and lungs",
        parts: "Shoulders, arms, hands, lungs, breath and nerves",
        phrase: "the shoulders, arms and lungs",
        governs: "Gemini rules the paired parts: the shoulders, the arms and hands, and the two lungs. It also rules the nerves and the breath, so it reacts to a busy mind: shallow breathing, tight shoulders, restless hands, coughs and colds.",
        care: "Breathe slowly and fully, and give the shoulders and wrists a break from the desk. Fresh air, walking and less time on screens calm what tradition gives to this sign.",
    },
    Zone {
        area: "Chest and stomach",
        parts: "Chest, breasts, ribs, stomach and digestion",
        phrase: "the chest and stomach",
        governs: "Cancer rules the chest and the stomach: the breasts, the ribs and the first stage of digestion. It is the sign most tied to mood, so feelings show up here: a knot in the stomach, heartburn, an appetite that comes and goes with worry.",
        care: "Eat at regular times, slowly, and not when upset. Warm, simple food and calm evenings settle what tradition gives to this sign.",
    },
    Zone {
        area: "Heart and upper back",
        parts: "Heart, upper back, spine and circulation",
        phrase: "the heart and upper back",
        governs: "Leo rules the heart and the upper back: the spine that holds you up and the blood the heart drives. It is the sign of vitality, so it tires from overwork and from too little joy, and strain shows as back pain, palpitations and low energy.",
        care: "Look after the heart and the spine: regular exercise that raises the pulse, good posture and time for what you enjoy. Tradition says this sign recovers with warmth, praise and rest, not by pushing harder.",
    },
    Zone {
        area: "Gut and digestion",
        parts: "Intestines, digestion, abdomen and the nerves of the gut",
        phrase: "the gut",
        governs: "Virgo rules the intestines, where food is sorted, taken in and let go. It is a careful, nervous sign, so the gut reacts to stress: an unsettled belly, sensitivity to certain foods, and the habit of eating while working.",
        care: "Simple, regular food, eaten without hurry, and some order in the day. Tradition gives this sign the health of daily habits, so small routines help it more than big efforts.",
    },
    Zone {
        area: "Kidneys and lower back",
        parts: "Kidneys, lower back, skin and the body’s balance",
        phrase: "the kidneys and lower back",
        governs: "Libra rules the kidneys and the small of the back, the organs that keep the body’s fluids in balance. It is the sign of balance, so it suffers from excess: lower back pain, skin that shows when you overdo it, and tiredness after too much of anything.",
        care: "Drink enough water, keep sugar and alcohol in proportion, and look after the lower back when you lift and sit. Tradition says this sign is restored by balance: work against rest, company against quiet.",
    },
    Zone {
        area: "Pelvis and elimination",
        parts: "Reproductive organs, bladder, colon and pelvis",
        phrase: "the pelvis and the organs of elimination",
        governs: "Scorpio rules the organs of reproduction and elimination: the bladder, the colon and the pelvis. Tradition calls it the sign of what is hidden and let go, so its troubles are often private and slow to show.",
        care: "Do not put off what this area asks for: regular check-ups, enough water and fibre, and letting go of what you hold in, in the body and in the mind.",
    },
    Zone {
        area: "Hips, thighs and liver",
        parts: "Hips, thighs, liver and the sciatic nerve",
        phrase: "the hips, thighs and liver",
        governs: "Sagittarius rules the hips and thighs, the body’s largest muscles, and through its ruler Jupiter the liver. It is the sign of movement and excess, so it suffers from too much: rich food, too much drink, and hips that stiffen from sitting.",
        care: "Move every day, walking above all, and keep food and drink moderate. Tradition gives the liver to this sign, so whatever spares the liver helps it.",
    },
    Zone {
        area: "Knees, bones and skin",
        parts: "Knees, bones, joints, teeth and skin",
        phrase: "the knees, bones and skin",
        governs: "Capricorn rules the knees and, through its ruler Saturn, the whole frame: the bones, joints, teeth and skin. It is the slow sign of structure, so its troubles come with time: stiff joints, sore knees, dry skin and teeth that need care.",
        care: "Keep the joints moving and the bones loaded: walking, strength work, and food that feeds the bones. Tradition says this sign ages well when it is looked after early.",
    },
    Zone {
        area: "Calves, ankles and circulation",
        parts: "Calves, shins, ankles and circulation",
        phrase: "the calves, ankles and circulation",
        governs: "Aquarius rules the lower legs and ankles, and the circulation that has to climb back up from them. It is an airy, electric sign, so it reacts with cramps, cold feet, swollen ankles and nerves that run high.",
        care: "Keep the blood moving: walk, stretch the calves, and do not sit for hours. Tradition gives this sign the nerves as well, so regular breaks and real rest calm it.",
    },
    Zone {
        area: "Feet and lymph",
        parts: "Feet, toes, lymph and the immune system",
        phrase: "the feet and lymph",
        governs: "Pisces rules the feet and the body’s slow fluids, the lymph that clears what the body does not need. It is the most sensitive sign, so it absorbs: tiredness from crowds, colds caught easily, and feet that carry the day’s weight.",
        care: "Look after the feet, sleep enough, and keep away from what you know drains you. Tradition says this sign recovers through rest, water and quiet more than through effort.",
    },
];

/// Each sign faces another across the zodiac, and tradition reads the two
/// parts as a pair.
const AXES: [&str; 6] = [
    "the head and the kidneys, so tension in one is often felt in the other",
    "the throat and the organs of elimination, so what is held in one is often held in the other",
    "the arms and lungs with the hips and liver, so overdoing in one tires the other",
    "the stomach with the bones and skin, so worry held in the body can show in both",
    "the heart with the circulation of the legs, so what helps the heart helps the calves and ankles too",
    "the gut with the feet and lymph, the body’s two systems of sorting and clearing",
];

fn partner(sign: usize) -> String {
    let other = (sign + 6) % 12;
    format!(
        "{} faces {} across the zodiac. Tradition pairs {}.",
        eph::SIGNS[sign],
        eph::SIGNS[other],
        AXES[sign % 6]
    )
}

// ── The planets in the body ─────────────────────────────────────────────────

struct Rules {
    short: &'static str,
    sentence: &'static str,
    /// What the planet does to the part of the body it stands in; `{area}`
    /// takes the zone's phrase.
    here: &'static str,
}

const RULES: [Rules; 10] = [
    Rules {
        short: "Heart, spine and vitality",
        sentence: "The Sun rules the heart, the spine and the body’s vitality.",
        here: "Your Sun is here, so vitality runs through {area}: this area is strong when you are well and the first to tire when you are not.",
    },
    Rules {
        short: "Stomach, fluids and sleep",
        sentence: "The Moon rules the stomach, the body’s fluids, sleep and its monthly rhythms.",
        here: "Your Moon is here, so {area} follow your mood and your sleep: this is where you feel it first when life is unsettled.",
    },
    Rules {
        short: "Nerves, breath and hands",
        sentence: "Mercury rules the nerves, the breath, the hands and speech.",
        here: "Mercury here ties {area} to the nerves: they tighten when you overthink and settle when your mind does.",
    },
    Rules {
        short: "Throat, kidneys, skin and veins",
        sentence: "Venus rules the throat, the kidneys, the skin and the veins.",
        here: "Venus here protects {area}: comfort, pleasure and good company help them recover, though too much of a good thing shows here first.",
    },
    Rules {
        short: "Muscles, heat and inflammation",
        sentence: "Mars rules the muscles, the body’s heat, fevers, cuts and inflammation.",
        here: "Mars here brings heat to {area}: tradition expects strain, inflammation or small injuries here when you rush or push too hard.",
    },
    Rules {
        short: "Liver, growth and reserves",
        sentence: "Jupiter rules the liver, growth and the body’s reserves.",
        here: "Jupiter here enlarges and protects {area}: they recover well, but excess of food, drink or effort settles here.",
    },
    Rules {
        short: "Bones, teeth, skin and age",
        sentence: "Saturn rules the bones, the teeth, the skin and the slow wear of time.",
        here: "Saturn here is the slow one: {area} tend to stiffen, cool and wear with time, and they repay steady care more than any other part of you.",
    },
    Rules {
        short: "Sudden change and the nerves",
        sentence: "Uranus rules sudden change and the electric side of the nerves.",
        here: "Uranus stays seven years in a sign, so it marks your generation more than you: it adds sudden, nervous swings to {area}.",
    },
    Rules {
        short: "Sensitivity, sleep and immunity",
        sentence: "Neptune rules sensitivity, sleep and the body’s defences.",
        here: "Neptune stays fourteen years in a sign: for your generation it makes {area} sensitive, quick to react to what others shrug off.",
    },
    Rules {
        short: "Elimination and regeneration",
        sentence: "Pluto rules elimination, regeneration and the body’s deep reserves.",
        here: "Pluto stays many years in a sign: for your generation it gives {area} deep reserves and slow, thorough healing.",
    },
];

/// What a planet's dignity adds where it stands in the body.
fn dignity_in_zone(planet: usize, sign: usize, condition: Condition) -> String {
    let name = eph::PLANETS[planet];
    let sign = eph::SIGNS[sign];
    match (planet, condition) {
        (_, Condition::Neutral) => String::new(),
        (MARS, Condition::Strong) => format!(
            "Mars is strong in {sign}, so it gives stamina and quick recovery more than trouble."
        ),
        (MARS, Condition::Weak) => format!(
            "Mars is weak in {sign}, so its heat turns inward: frustration held in the body shows here."
        ),
        (SATURN, Condition::Strong) => format!(
            "Saturn is strong in {sign}, so it gives endurance and a solid frame more than wear."
        ),
        (SATURN, Condition::Weak) => format!(
            "Saturn is weak in {sign}, so it presses harder: this area needs warmth and patience."
        ),
        (VENUS | JUPITER, Condition::Strong) => {
            format!("{name} is strong in {sign}, which makes its protection here reliable.")
        }
        (VENUS | JUPITER, Condition::Weak) => format!(
            "{name} is weak in {sign}, so its protection here depends on how you look after yourself."
        ),
        (_, Condition::Strong) => format!("{name} is strong in {sign}, which steadies this area."),
        (_, Condition::Weak) => {
            format!("{name} is weak in {sign}, so this area asks for more care.")
        }
    }
}

/// What a planet's house adds to the system it rules.
fn house_note(house: usize) -> Option<&'static str> {
    match house {
        1 => Some("In your first house it shapes the body itself."),
        6 => Some("In your sixth house it is part of your daily health."),
        8 => Some(
            "In your eighth house tradition ties it to the body’s deep reserves and to recovery.",
        ),
        12 => Some("In your twelfth house it works out of sight: rest and time alone restore it."),
        _ => None,
    }
}

// ── Temperament ─────────────────────────────────────────────────────────────

struct Temperament {
    name: &'static str,
    qualities: &'static str,
    text: &'static str,
    strain: &'static str,
    restore: &'static str,
}

const CHOLERIC: usize = 0;
const SANGUINE: usize = 1;
const MELANCHOLIC: usize = 2;
const PHLEGMATIC: usize = 3;

const TEMPERAMENTS: [Temperament; 4] = [
    Temperament {
        name: "Choleric",
        qualities: "hot and dry",
        text: "Hot and dry, the temperament of fire and summer. Choleric people are driven, quick and decisive, with a lean, active body that burns energy fast. You get a lot done and rarely notice you are tired until you stop.",
        strain: "Heat with nothing to cool it: anger, rushing, skipped meals, too much coffee. Tradition says it shows as inflammation, an acid stomach, headaches, poor sleep and a short temper.",
        restore: "Cooling and moistening: water, fresh food, shade in summer, and exercise that spends energy without burning you out. Above all, rest before you are forced to.",
    },
    Temperament {
        name: "Sanguine",
        qualities: "hot and moist",
        text: "Hot and moist, the temperament of air and spring. Sanguine people are warm, social and quick to recover, with energy that rises with company and good food. The body tends to run warm and full: good colour, a healthy appetite, and a habit of overdoing it.",
        strain: "Too much of everything: late nights, rich food, drink. Tradition says excess heat and fullness show as flushing, headaches, weight that creeps up and skin that breaks out.",
        restore: "Lighter food, exercise that makes you sweat, and evenings that end on time. Moderation suits you, not restriction.",
    },
    Temperament {
        name: "Melancholic",
        qualities: "cold and dry",
        text: "Cold and dry, the temperament of earth and autumn. Melancholic people are careful, thorough and deep, with a body that is slow to warm up and built for endurance rather than bursts. You notice everything, including what is wrong.",
        strain: "Cold and dryness: worry, too much time alone, irregular meals, too little movement. Tradition says it shows as stiffness, a slow gut, dry skin, low mood and sleep broken by thinking.",
        restore: "Warmth and moisture: warm cooked food, baths, gentle daily movement, sunlight and good company. Routine helps this temperament more than any other.",
    },
    Temperament {
        name: "Phlegmatic",
        qualities: "cold and moist",
        text: "Cold and moist, the temperament of water and winter. Phlegmatic people are calm, patient and steady, with a body that holds on to things: water, weight, feelings. You rarely burn out, but you can stall.",
        strain: "Cold and damp with too little movement: heavy food, long sitting, low drive. Tradition says it shows as slow digestion, puffiness, colds that linger and tiredness that sleep does not fix.",
        restore: "Warmth and dryness: movement every day, lighter warm food with spice, fresh air and goals that get you going. Activity is what keeps this temperament well.",
    },
];

/// The temperament of each element: fire, earth, air, water.
const OF_ELEMENT: [usize; 4] = [CHOLERIC, MELANCHOLIC, SANGUINE, PHLEGMATIC];
/// The seven classical planets' own natures, after Ptolemy and Lilly.
const OF_PLANET: [usize; 7] = [
    CHOLERIC,
    PHLEGMATIC,
    MELANCHOLIC,
    PHLEGMATIC,
    CHOLERIC,
    SANGUINE,
    MELANCHOLIC,
];
/// The Moon's quarters from the Sun, with their temperaments.
const PHASES: [(&str, usize); 4] = [
    ("waxing, new to first quarter", SANGUINE),
    ("waxing, first quarter to full", CHOLERIC),
    ("waning, full to last quarter", MELANCHOLIC),
    ("waning, last quarter to new", PHLEGMATIC),
];
/// The Sun's season by the zodiac, from Aries.
const SEASONS: [(&str, usize); 4] = [
    ("spring", SANGUINE),
    ("summer", CHOLERIC),
    ("autumn", MELANCHOLIC),
    ("winter", PHLEGMATIC),
];

// The four qualities, in two pairs: hot or cold, moist or dry.
const HOT: usize = 0;
const COLD: usize = 1;
const MOIST: usize = 2;
const DRY: usize = 3;
const QUALITIES: [&str; 4] = ["Hot", "Cold", "Moist", "Dry"];
/// Each temperament's heat and moisture, in the order of `TEMPERAMENTS`.
const PAIRS: [[usize; 2]; 4] = [[HOT, DRY], [HOT, MOIST], [COLD, DRY], [COLD, MOIST]];
/// A temperament within this many qualities of the leading one shows as its streak.
const STREAK: usize = 2;
/// How close an aspect to the Ascendant or the Moon must be to temper the body.
const CLOSE: f64 = 5.;
/// The five aspects of the tradition, and the three hard ones.
const ASPECTS: [f64; 5] = [0., 60., 90., 120., 180.];
const HARD: [f64; 3] = [0., 90., 180.];

// ── Energy, the sixth house and the contacts ────────────────────────────────

/// The Sun's element: fire, earth, air, water.
const ENERGY: [(&str, &str); 4] = [
    (
        "Quick to rise, quick to burn out",
        "With the Sun in a fire sign your energy comes in strong bursts. You recover fast and push hard, and you tend to notice tiredness only when it stops you. Short, intense effort followed by real rest suits you better than a steady grind.",
    ),
    (
        "Slow to start, built to last",
        "With the Sun in an earth sign your energy is steady and physical. You warm up slowly and keep going long after others stop, and you recover through sleep, food and routine. Sudden changes of pace tire you more than hard work does.",
    ),
    (
        "Nervous energy, fed by ideas",
        "With the Sun in an air sign your energy runs through the nerves and the mind. Company, talk and new ideas lift you, and too much input drains you before you notice. Fresh air and switching off are your real rest.",
    ),
    (
        "Energy that follows feeling",
        "With the Sun in a water sign your energy rises and falls with your mood and with the people around you. When you feel safe you have deep reserves, and when you are upset the body feels it at once. Protecting your peace is how you protect your strength.",
    ),
];

/// What keeps a member well, by the sign on the cusp of the sixth house.
const SIXTH: [&str; 12] = [
    "Health comes from action: short, hard exercise, time outdoors, and dealing with problems as they come rather than letting them build.",
    "Health comes from steadiness: regular meals, enough sleep, time in nature and a body that is never rushed.",
    "Health comes from variety and breath: walking, talking things through, and changing activity before boredom sets in.",
    "Health comes from home: cooking for yourself, regular meals, and feeling safe where you sleep.",
    "Health comes from joy: exercise you enjoy, sunlight, play, and work you are proud of.",
    "Health comes from order: simple food, tidy routines, and small daily habits kept up.",
    "Health comes from balance: work against rest, company against quiet, and surroundings that feel calm.",
    "Health comes from release: exercise that clears tension, honest feelings, and not keeping things in.",
    "Health comes from movement and space: long walks, travel, the outdoors and a sense of purpose.",
    "Health comes from structure: a fixed routine, strength work, and goals with a timeline.",
    "Health comes from freedom and friends: your own way of training, people to move with, and fresh air.",
    "Health comes from rest and water: sleep, swimming, music, quiet, and limits on what you take on from others.",
];

/// Each planet in the sixth house.
const IN_SIXTH: [&str; 10] = [
    "The Sun in the sixth makes health a theme of your life: you feel best when your work and your routine look after your body.",
    "The Moon in the sixth ties your health to your feelings: routines that soothe you keep you well.",
    "Mercury in the sixth links health and the mind: worry about your health can itself wear you down, so keep it practical.",
    "Venus in the sixth protects: a pleasant routine and work you like are good for your body.",
    "Mars in the sixth gives energy for work but runs hot: watch for overwork, strain and injuries from rushing.",
    "Jupiter in the sixth protects and recovers well, but excess at the table or at work catches up here.",
    "Saturn in the sixth asks for discipline: problems tend to be slow and long, and steady habits pay back more than anything.",
    "Uranus in the sixth dislikes routine: you stay well when your habits change before they bore you.",
    "Neptune in the sixth makes you sensitive to food, drink and surroundings: notice what affects you and keep it simple.",
    "Pluto in the sixth gives deep reserves: when you change a habit, you change it completely.",
];

/// The three points of the body: the Sun, the Moon and the Ascendant.
const POINTS: [&str; 3] = ["the Sun", "the Moon", "the Ascendant"];
/// Mars and Saturn on each point, then Jupiter and Venus.
const MARS_ON: [&str; 3] = [
    "Plenty of drive and heat, and a body that runs hot. Tradition expects fevers, inflammation and injuries from haste. Cool down before you burn out.",
    "Feelings turn to heat in the body: anger and stress go straight to the stomach and to sleep. Calm evenings matter for you.",
    "A strong, active body that is prone to cuts, burns and knocks. Slow down around tools, sport and traffic.",
];
const SATURN_ON: [&str; 3] = [
    "You can work long and hard, but your reserves refill slowly, and tradition watches the bones, the teeth and the heart’s rhythm. Rest is not optional for you.",
    "Feelings held in. Tradition links it to low mood, a cold stomach and tiredness that comes from worry. Warmth, routine and company help.",
    "A lean, enduring frame that stiffens if neglected. Keep the joints moving and look after the skin and teeth.",
];
const JUPITER_ON: [&str; 3] = [
    "Good reserves and quick recovery. The only risk is excess.",
    "Digestion and mood recover well, and your optimism helps you heal.",
    "A robust body that recovers well, with a tendency to put on weight.",
];
const VENUS_ON: [&str; 3] = [
    "Pleasure, comfort and good company are genuinely good for your health.",
    "A calm stomach and sound sleep come easily when life is pleasant, so make it pleasant.",
    "A body that responds well to care: rest, beauty and kindness show in how you look and feel.",
];
const MARS_SATURN: &str = "Drive that meets resistance. Tradition reads strain in the muscles and joints, and injuries from pushing through pain. Build up slowly and warm up properly.";
const SUN_MOON: &str = "What you want and what you need pull apart, and the body feels it as tension and uneven energy. Rhythm helps you most: the same bedtime, the same mealtimes.";
const NO_HARD_TITLE: &str = "No hard contact from Mars or Saturn";
const NO_HARD_CONTACTS: &str = "Mars and Saturn make no conjunction, square or opposition to your Sun, your Moon or your Ascendant, or to each other. Tradition reads that as a body that is easier to keep in balance.";
/// Saturn's trine or sextile on each point: steadiness rather than strain.
const SATURN_STEADY: [&str; 3] = [
    "Staying power: you pace yourself and keep good habits once they are set. Recovery is slow but sure, and the body holds up over the long run.",
    "Steady feelings and steady habits: routine settles your stomach and your sleep, and you cope well under pressure. Keep a fixed rhythm and the body thanks you.",
    "A durable frame that ages well. Bones, teeth and skin respond to steady care, and the body rewards routine more than bursts of effort.",
];
/// Uranus on each point, as modern astrology reads it.
const URANUS_ON: [&str; 3] = [
    "Modern astrology reads Uranus here as vitality that comes in sudden bursts and drops just as suddenly. Regular sleep and breaks taken before you crash keep it even.",
    "Modern astrology reads Uranus here as nerves that react fast: sleep, the stomach and moods can change without warning. A calm routine and real rest keep the nervous system steady.",
    "Modern astrology reads Uranus here as a quick, restless body that dislikes routine and meets sudden knocks. Slow down around speed and give the nerves time off.",
];
/// A light within this many degrees of an angle stands on it.
const ON_ANGLE: f64 = 5.;
/// The Sun and the Moon on an angle; `{angle}` takes the angle's phrase.
const LIGHT_ON: [&str; 2] = [
    "Your Sun stands on {angle}. A light on an angle holds one of the strongest places in a chart, and tradition reads it as good vitality and quick recovery. Spend that strength, then rest it.",
    "Your Moon stands on {angle}. A light on an angle holds one of the strongest places in a chart, and tradition reads a strong Moon as a body that runs on rhythm: sleep, meals and the body’s fluids set your health more than for most.",
];
/// The angles a light can stand on, by name and as a phrase.
const ANGLES: [(&str, &str); 3] = [
    ("Ascendant", "the Ascendant, the point of the body itself"),
    (
        "Midheaven",
        "the Midheaven, the highest point of your chart",
    ),
    ("Descendant", "the Descendant, opposite your Ascendant"),
];

// ── The rulers of the body and of daily health ──────────────────────────────

const ONE_RULER: &str = "With one planet ruling both, how it stands counts twice for you.";
const MUTUAL_SIGNS: &str = "Each stands in the other’s sign, so each looks after the other. Tradition reads it as body and daily habits that work together: what you do for your routine shows in your body, and the other way round.";
const MUTUAL_EXALTED: &str = "Each stands in a sign where the other is strong, so each looks after the other. Tradition reads it as body and daily habits that work together: what you do for your routine shows in your body, and the other way round.";
/// The rulers meeting by aspect alone: together, easy, tense.
const JOINED: &str =
    "They stand together, so body and daily health move as one, for better and for worse.";
const EASY_LINK: &str =
    "An easy link: body and daily health support each other, so good habits pay back quickly.";
const TENSE_LINK: &str = "A tense link: what the body wants and what your routine gives pull apart. Fix the routine first and the body follows.";
const NO_LINK: &str = "Your two rulers meet neither by sign nor by aspect, so body and daily health run on separate tracks. Keep them in step on purpose, with habits made for the body you have.";
/// An aspect on top of a reception, by angle: 0, 60, 90, 120, 180.
const ALSO: [&str; 5] = [
    "They also stand together, which binds the two even closer.",
    "They also make a sextile, so the link is easy to use.",
    "They also make a square, so the help comes with some friction.",
    "They also make a trine, so the link is easy to use.",
    "They also stand opposite each other, so the help comes with some friction.",
];
/// A ruler on an angle that is not the first house.
const ON_AN_ANGLE: &str = "On an angle of your chart it acts with force.";
/// The orb for the rulers' aspect to each other.
const LINK_ORB: f64 = 8.;

// ── The body now ────────────────────────────────────────────────────────────

/// What helps the part of the body the Moon is passing through, by its sign.
const MOON_DAY: [&str; 12] = [
    "Go easy on the head: fewer screens, more water, and an early night if a headache starts.",
    "Keep the throat and neck warm, and save your voice.",
    "Breathe slowly, roll the shoulders, and give your hands a rest.",
    "Eat simply and on time, and keep worry away from the table.",
    "Mind your posture and your pulse: move, but do not strain.",
    "Keep meals plain and regular, and do not eat while you work.",
    "Drink water, go easy on sugar and alcohol, and lift with care.",
    "Drink water, and let go of what you have been holding in.",
    "Walk, stretch the hips, and keep food and drink moderate.",
    "Warm up before effort, and be gentle with the knees and joints.",
    "Keep moving and keep warm: calves and ankles stiffen fast.",
    "Rest the feet, sleep well, and keep away from what drains you.",
];

/// The Sun, the Moon and the Ascendant, as a transit to them reads.
const POINT_NAMES: [&str; 3] = ["Sun", "Moon", "Ascendant"];
const POINT_PHRASES: [&str; 3] = [
    "your vitality",
    "your moods, sleep and digestion",
    "your body",
];

/// A slow planet on one of the three points, hard (conjunction, square,
/// opposition; for Jupiter square and opposition) and soft (trine, sextile;
/// for Jupiter the conjunction too). `{point}` takes the point's phrase.
/// Mars to Pluto, in the order of `eph::PLANETS`.
const TRANSITS: [(&str, &str); 6] = [
    (
        "Mars is stirring up {point}: more energy and more heat, with a higher chance of strain, inflammation, cuts and knocks. Warm up, slow down around tools and traffic, and let anger out through exercise.",
        "Mars is feeding {point}: a good stretch for training, physical work and getting things done. Use the energy, then rest.",
    ),
    (
        "Jupiter is enlarging {point}: good spirits and a big appetite. Excess of food, drink and commitments is the risk now, and the liver feels it.",
        "Jupiter is protecting {point}: recovery is quick and your reserves are good. A good time to start a healthier habit, since it is likely to stick.",
    ),
    (
        "Saturn is pressing on {point}: reserves run lower and recovery takes longer. Sleep, a steady routine and less overtime pay back now. Tradition watches the bones, joints and teeth under Saturn.",
        "Saturn is steadying {point}: discipline comes easier. A good time to fix a routine, build strength slowly and book the check-up you have been putting off.",
    ),
    (
        "Uranus is jolting {point}: nerves run high, sleep can break, and the body reacts to sudden change. Keep routines simple and give the nervous system real rest.",
        "Uranus is freshening {point}: a good time to change a habit or try a new kind of exercise.",
    ),
    (
        "Neptune is dissolving {point}: energy is lower and harder to read, and you are more sensitive to food, alcohol and people. Sleep more, keep things simple, and notice what drains you.",
        "Neptune is softening {point}: rest, water, music and quiet restore you more than usual.",
    ),
    (
        "Pluto is pressing deep on {point}: a slow, thorough change in how your body works. Let go of habits that no longer serve you, and do not ignore what the body asks for.",
        "Pluto is renewing {point}: deep reserves are there to rebuild your health from the ground up.",
    ),
];
/// Orbs for transits, tighter than at birth: Mars to Pluto.
const TRANSIT_ORBS: [f64; 6] = [2., 3., 3., 2., 2., 2.];

/// Mars, Jupiter and Saturn crossing the houses tradition watches for health:
/// the first, sixth, eighth and twelfth.
const HOUSE_NOW: [[&str; 4]; 3] = [
    [
        "Mars is crossing your first house for a few weeks: more energy and drive, a shorter fuse, and more cuts and knocks than usual. Spend it on exercise.",
        "Mars is crossing your sixth house for a few weeks: work and training run hot. Push, but watch for strain and overwork.",
        "Mars is crossing your eighth house for a few weeks: energy turns inward and recovery matters more. Do not skip rest days.",
        "Mars is crossing your twelfth house for a few weeks: energy dips and frustration builds out of sight. Sleep more and move gently.",
    ],
    [
        "Jupiter is crossing your first house this year: good health and a good appetite, and a body that tends to gain. Enjoy it, in proportion.",
        "Jupiter is crossing your sixth house this year: the best time in a decade to build healthy routines, and help comes easily.",
        "Jupiter is crossing your eighth house this year: strong recovery and deep reserves, a good time to heal what has been lingering.",
        "Jupiter is crossing your twelfth house this year: rest, retreat and quiet do you more good than usual.",
    ],
    [
        "Saturn is crossing your first house, a stretch of about two and a half years: the body asks for structure. Less excess, more sleep, and strength work for the bones and joints.",
        "Saturn is crossing your sixth house, a stretch of about two and a half years: health habits harden into structure. What you build now lasts, and what you neglect shows.",
        "Saturn is crossing your eighth house, a stretch of about two and a half years: reserves are tested and recovery is slower. Pace yourself and do not put off check-ups.",
        "Saturn is crossing your twelfth house, a stretch of about two and a half years: tiredness can build quietly. Rest is the work of this period.",
    ],
];
const QUIET_NOW: &str = "No slow planet is touching your Sun, your Moon or your Ascendant right now. Tradition reads that as a steady stretch for the body.";

// ── Chiron, the wounded healer of modern astrology ─────────────────────────

const CHIRON_SYMBOL: &str = "⚷";
const CHIRON_INTRO: &str = "Chiron is a small body between Saturn and Uranus, found in 1977, and a modern addition to medical astrology. Astrologers call it the wounded healer: where it stands is an old tender spot, and the place where you learn to heal, yourself first and then others.";
/// Chiron in a part of the body map; `{area}` takes the zone's phrase.
const CHIRON_ZONE: &str = "Chiron, the wounded healer of modern astrology, stands here: {area} carry an old tender spot, and they heal best with patience rather than force.";
/// Chiron by sign: the tender spot in the body, and the healing.
const CHIRON_SIGN: [&str; 12] = [
    "A tender spot around the head and around standing up for yourself. Tension gathers in the head when you hold back, and you tend to push through pain instead of asking for help. Healing comes from acting first and resting without guilt.",
    "A tender spot around the throat and neck, and around comfort and security. Worry about having enough settles in the jaw and the appetite. Healing comes from slow routines, good food and trusting your body’s pace.",
    "A tender spot around the breath, the hands and the nerves, and around being heard. A racing mind tightens the chest and shoulders. Healing comes from breathing slowly and saying what you think.",
    "A tender spot around the stomach and chest, and around feeling safe and cared for. Old hurts from home show up in digestion. Healing comes from regular meals, a calm home and letting others look after you.",
    "A tender spot around the heart and back, and around being seen. Holding back your warmth weighs on the heart and the posture. Healing comes from play, praise and doing what you love in front of others.",
    "A tender spot around the gut, and around being good enough. Worry and self-criticism go straight to digestion. Healing comes from simple routines kept with kindness rather than perfection.",
    "A tender spot around the kidneys and lower back, and around balance with other people. Giving too much tips the body out of balance. Healing comes from fair limits, rest and saying no.",
    "A tender spot around the pelvis and the organs of elimination, and around trust. What you keep hidden is held in the body. Healing comes from letting go, honest talk and time to recover.",
    "A tender spot around the hips, thighs and liver, and around meaning and faith. Restlessness and excess wear the body down. Healing comes from long walks, moderation and a purpose you believe in.",
    "A tender spot around the knees, bones and skin, and around duty and success. Carrying too much stiffens the joints. Healing comes from easing the load, steady strength work and pride in small steps.",
    "A tender spot around the circulation, the calves and the nerves, and around belonging. Feeling like an outsider runs the nerves high. Healing comes from friends who accept you, movement and real rest.",
    "A tender spot around the feet and lymph, and around boundaries. You absorb other people’s pain and tire from it. Healing comes from sleep, water, quiet and clear limits.",
];
/// Chiron by house, first to twelfth: the part of life the wound touches.
const CHIRON_HOUSE: [&str; 12] = [
    "In the first house the wound sits in the body and the self-image, in how you feel in your own skin. Gentle, regular care of the body is your healing work.",
    "In the second house it touches self-worth and security, money included. Healing comes from valuing yourself apart from what you have.",
    "In the third house it touches learning, speaking and siblings. Healing comes from finding your own voice.",
    "In the fourth house it touches home and family roots. Healing comes from making a home that feels safe.",
    "In the fifth house it touches joy, creativity and children. Healing comes from play and from creating for its own sake.",
    "In the sixth house it sits in daily health itself: routines, work and the body’s small complaints. You may also be drawn to healing others. Healing comes from habits that are kind, not punishing.",
    "In the seventh house it touches partnership. Healing comes from relationships between equals.",
    "In the eighth house it touches intimacy, loss and deep change. Healing comes from letting go and learning to trust again.",
    "In the ninth house it touches belief and the search for meaning. Healing comes from a philosophy that holds you, from travel and from teaching.",
    "In the tenth house it touches career and reputation. Healing comes from work that uses what you have been through.",
    "In the eleventh house it touches friendship and belonging. Healing comes from finding your people.",
    "In the twelfth house the wound is hidden, even from you: tiredness without a clear cause, old sorrow. Healing comes from rest, retreat and gentle inner work.",
];
const CHIRON_RETURN: &str = "Chiron is back where it was when you were born, the return that comes around the age of fifty. Old hurts come up to be healed for good. Astrologers read it as a turning point for health, so listen to the body and give it time.";
const CHIRON_SQUARE: &str = "Chiron squares its place at your birth: an old tender spot is pressed again. Treat what flares up as a message, not a defeat, and give it care early.";
const CHIRON_OPPOSITION: &str = "Chiron opposes its place at your birth: other people show you where you hurt, and help is easier to accept. A good time to start healing what you have carried.";
/// Chiron touching the Sun, the Moon or the Ascendant; `{point}` takes the point's phrase.
const CHIRON_ON: &str = "Chiron is touching {point}: an old hurt comes to the surface so it can heal. Expect tender spots rather than new ones, and choose gentle care over pushing through.";

static SOURCES: [&str; 7] = [
    "Manilius, Astronomica, book II (first century): the zodiac laid on the body from the head (Aries) to the feet (Pisces).",
    "Ptolemy, Tetrabiblos, book III (second century): the qualities of the planets, hot, cold, moist and dry, the angles and the two lights, and how they act on the body.",
    "The Zodiac Man of medieval and early modern almanacs, which showed the part of the body each sign governs and where the Moon stood in it day by day.",
    "William Lilly, Christian Astrology (1647): the natures of the planets, how they receive each other, the sixth house and the temperament.",
    "H. L. Cornell, Encyclopaedia of Medical Astrology (1933): the modern reference for the correspondences of signs and planets.",
    "Dorian Greenbaum, Temperament: Astrology’s Forgotten Key (2005): the traditional way of counting the temperament.",
    "Eileen Nauman, Medical Astrology (1982), and Judith A. Hill, Medical Astrology: A Guide to Planetary Pathology (2004): the modern planets, and transits read for the timing of health themes.",
];

// ── The answer ──────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Birth {
    /// The moment of birth, as the natal chart takes it.
    birth_date: String,
    latitude: f64,
    longitude: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Tone {
    Sensitive,
    Supported,
    Emphasised,
    Quiet,
}

impl Tone {
    const fn label(self) -> &'static str {
        match self {
            Self::Sensitive => "Sensitive",
            Self::Supported => "Supported",
            Self::Emphasised => "Emphasised",
            Self::Quiet => "Quiet",
        }
    }
}

#[derive(Serialize)]
struct SignOut {
    sign: &'static str,
    symbol: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ZoneOut {
    sign: &'static str,
    symbol: &'static str,
    area: &'static str,
    parts: &'static str,
    tone: Tone,
    tone_label: &'static str,
    /// What in the chart falls here, in a word each: "Ascendant", "Mars".
    factors: Vec<&'static str>,
    governs: &'static str,
    /// What the chart puts here, one sentence each, never empty.
    chart: Vec<String>,
    care: &'static str,
    partner: String,
    /// Why the part needs care, a clause each: "Mars sits here". Read by the summary.
    #[serde(skip)]
    weak: Vec<String>,
    /// Why the chart backs the part, a clause each: "Jupiter sits here". Read by the summary.
    #[serde(skip)]
    strong: Vec<String>,
}

/// The reading said straight: the parts of the body that need care and why,
/// the parts the chart backs and why, and what helps most.
#[derive(Serialize)]
struct SummaryOut {
    /// At most three, the most pressed first. Empty when nothing presses.
    weaker: Vec<PartOut>,
    /// At most three, the best backed first.
    stronger: Vec<PartOut>,
    /// What helps most: the temperament's remedy, then the sixth house's habit.
    advice: [&'static str; 2],
}

#[derive(Serialize)]
struct PartOut {
    sign: &'static str,
    area: &'static str,
    parts: &'static str,
    /// Why, in one short sentence: "Saturn sits here and Mars squares your Moon here."
    why: String,
    /// What to do for a part that needs care; absent on a strong one.
    #[serde(skip_serializing_if = "Option::is_none")]
    care: Option<&'static str>,
}

/// Up to two reasons as one sentence: "Saturn sits here and Mars squares your Moon here."
fn because(reasons: &[String]) -> String {
    let joined = reasons
        .iter()
        .take(2)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" and ");
    let mut chars = joined.chars();
    chars.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), chars.as_str())
    })
}

/// The summary of a body map: the pressed parts and the backed ones, each
/// list strongest reason first, then in the order of the signs.
fn summary(zones: &[ZoneOut], temperament: usize, sixth: usize) -> SummaryOut {
    let lights = |z: &ZoneOut| {
        z.factors
            .iter()
            .filter(|f| matches!(**f, "Sun" | "Moon" | "Ascendant"))
            .count()
    };
    let mut weaker: Vec<&ZoneOut> = zones.iter().filter(|z| !z.weak.is_empty()).collect();
    weaker.sort_by_key(|z| std::cmp::Reverse((z.weak.len(), lights(z))));
    let mut stronger: Vec<&ZoneOut> = zones
        .iter()
        .filter(|z| z.weak.is_empty() && !z.strong.is_empty())
        .collect();
    stronger.sort_by_key(|z| std::cmp::Reverse((z.strong.len(), lights(z))));
    let part = |z: &ZoneOut, reasons: &[String], care: Option<&'static str>| PartOut {
        sign: z.sign,
        area: z.area,
        parts: z.parts,
        why: because(reasons),
        care,
    };
    SummaryOut {
        weaker: weaker
            .iter()
            .take(3)
            .map(|z| part(z, &z.weak, Some(z.care)))
            .collect(),
        stronger: stronger
            .iter()
            .take(3)
            .map(|z| part(z, &z.strong, None))
            .collect(),
        advice: [TEMPERAMENTS[temperament].restore, SIXTH[sixth]],
    }
}

#[derive(Serialize)]
struct Score {
    name: &'static str,
    count: u8,
    qualities: &'static str,
}

/// One thing in the chart that tempers the body, with its two qualities.
#[derive(Serialize)]
struct Vote {
    factor: String,
    /// "hot and dry"
    qualities: &'static str,
    /// The temperament of those two qualities.
    temperament: &'static str,
}

#[derive(Serialize)]
struct Quality {
    name: &'static str,
    count: u8,
}

/// The temperament by the four qualities, with the simple count beside it.
#[derive(Serialize)]
struct TemperamentOut {
    name: &'static str,
    secondary: Option<&'static str>,
    qualities: &'static str,
    /// Hot, cold, moist and dry: how many factors give each.
    tally: [Quality; 4],
    /// The factors tallied; hot and cold, and moist and dry, each add up to it.
    testimonies: u8,
    /// The simple count: one vote per factor for a finished temperament.
    scores: [Score; 4],
    total: u8,
    text: &'static str,
    strain: &'static str,
    restore: &'static str,
    factors: Vec<Vote>,
}

/// The ruler of the body or of daily health.
#[derive(Serialize)]
struct RulerOut {
    role: &'static str,
    name: &'static str,
    symbol: &'static str,
    placement: String,
    condition: Condition,
    text: String,
}

/// The rulers of the Ascendant and of the sixth house, and how they meet.
#[derive(Serialize)]
struct RulersOut {
    /// One planet when it rules both, otherwise the body's ruler first.
    planets: Vec<RulerOut>,
    title: String,
    text: String,
}

#[derive(Serialize)]
struct EnergyOut {
    title: &'static str,
    text: &'static str,
    reserves: String,
}

#[derive(Serialize)]
struct PlanetOut {
    name: &'static str,
    symbol: &'static str,
    placement: String,
    rules: &'static str,
    text: String,
    condition: Condition,
}

#[derive(Serialize)]
struct PlanetNote {
    name: &'static str,
    text: &'static str,
}

#[derive(Serialize)]
struct SixthOut {
    sign: &'static str,
    symbol: &'static str,
    text: &'static str,
    ruler: String,
    planets: Vec<PlanetNote>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum ContactKind {
    Pressure,
    Support,
}

#[derive(Serialize)]
struct Contact {
    title: String,
    kind: ContactKind,
    text: String,
}

/// Where a transit stands: closing in, exact, or moving off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Building,
    Peak,
    Easing,
}

impl Phase {
    const fn label(self) -> &'static str {
        match self {
            Self::Building => "Building",
            Self::Peak => "At its peak",
            Self::Easing => "Easing",
        }
    }
}

#[derive(Serialize)]
struct MoonNow {
    sign: &'static str,
    symbol: &'static str,
    area: &'static str,
    /// How long the Moon stays in the sign: "for about 2 more days".
    until: String,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Transit {
    title: String,
    planet: &'static str,
    symbol: &'static str,
    kind: ContactKind,
    phase: Phase,
    phase_label: &'static str,
    text: String,
}

#[derive(Serialize)]
struct HouseNow {
    planet: &'static str,
    symbol: &'static str,
    house: usize,
    title: String,
    text: &'static str,
}

#[derive(Serialize)]
struct NowOut {
    moon: MoonNow,
    transits: Vec<Transit>,
    houses: Vec<HouseNow>,
    /// Said when no slow planet touches the three points.
    quiet: Option<&'static str>,
}

/// A planet in the sky of the hour: its longitude and its speed in degrees a day.
#[derive(Clone, Copy, Default)]
struct Sky {
    longitude: f64,
    speed: f64,
}

/// Chiron at birth and in the sky of the hour, when the astronomy service has it.
#[derive(Clone, Copy, Default)]
struct ChironAt {
    natal: Option<f64>,
    now: Option<Sky>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChironOut {
    sign: &'static str,
    sign_symbol: &'static str,
    symbol: &'static str,
    house: usize,
    placement: String,
    area: &'static str,
    intro: &'static str,
    text: &'static str,
    house_text: &'static str,
}

#[derive(Serialize)]
struct Answer {
    success: bool,
    ascendant: SignOut,
    title: String,
    lead: String,
    /// The sign whose part of the body to show first.
    focus: &'static str,
    summary: SummaryOut,
    zones: Vec<ZoneOut>,
    temperament: TemperamentOut,
    energy: EnergyOut,
    planets: Vec<PlanetOut>,
    sixth: SixthOut,
    /// Absent when the chart has no houses.
    rulers: Option<RulersOut>,
    contacts: Vec<Contact>,
    /// The sky of the hour against the chart.
    now: NowOut,
    /// Chiron, the modern wounded healer; absent when the service has no Chiron.
    chiron: Option<ChironOut>,
    sources: &'static [&'static str],
}

/// A planet of the chart: where it stands and in which house.
#[derive(Clone, Copy)]
struct Body {
    planet: usize,
    longitude: f64,
    sign: usize,
    house: usize,
}

fn sign_of(longitude: f64) -> usize {
    ((eph::norm(longitude) / 30.) as usize).min(11)
}

/// The nearest of `angles` the two longitudes make, within `orb` degrees.
fn aspect(a: f64, b: f64, angles: &[f64], orb: f64) -> Option<(f64, f64)> {
    let d = eph::wrap(a - b).abs();
    angles
        .iter()
        .map(|&angle| (angle, (d - angle).abs()))
        .filter(|&(_, off)| off <= orb)
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

fn aspect_word(angle: f64) -> &'static str {
    match angle as u16 {
        0 => "with",
        60 => "sextile",
        90 => "square",
        120 => "trine",
        _ => "opposite",
    }
}

/// How a planet standing in a sign is received by the planet that rules
/// the sign, or is exalted in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reception {
    Sign,
    Exaltation,
}

impl Reception {
    /// The host's welcome, said of the sign: "a sign of Venus".
    fn of(self, host: usize) -> String {
        match self {
            Self::Sign => format!("a sign of {}", eph::PLANETS[host]),
            Self::Exaltation => format!("the sign where {} is exalted", eph::PLANETS[host]),
        }
    }
}

/// Whether `host` receives a planet standing in `sign`, and how.
fn reception(host: usize, sign: usize) -> Option<Reception> {
    let d = DIGNITY.get(host)?;
    if d.home.contains(&sign) {
        Some(Reception::Sign)
    } else if d.exalted == sign {
        Some(Reception::Exaltation)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
enum Role {
    Body,
    Health,
    Both,
}

/// A ruler as its card reads: what it rules, where it stands and how strong
/// it is there.
fn ruler_out(b: &Body, role: Role) -> RulerOut {
    let name = eph::PLANETS[b.planet];
    let sign = eph::SIGNS[b.sign];
    let house = ORDINALS.get(b.house).copied().filter(|n| !n.is_empty());
    let place = house.map_or_else(String::new, |n| format!(" in your {n} house"));
    let area = ZONES[b.sign].phrase;
    let (role, mut text) = match role {
        Role::Body => (
            "Ruler of your body",
            format!(
                "{name} rules your Ascendant, so it speaks for the body itself. It stands in {sign}{place}, which brings {area} into the picture."
            ),
        ),
        Role::Health => (
            "Ruler of your daily health",
            format!(
                "{name} rules your sixth house, the house of daily health. It stands in {sign}{place}, which puts {area} in your health picture too."
            ),
        ),
        Role::Both => (
            "Ruler of your body and daily health",
            format!(
                "{name} rules both your Ascendant and your sixth house, so it speaks for your body and your daily health at once. It stands in {sign}{place}, which brings {area} into the picture."
            ),
        ),
    };
    let (standing, clause) = condition(b.planet, b.sign);
    text.push(' ');
    text.push_str(if clause.is_empty() {
        "It is neither strong nor weak there by sign"
    } else {
        clause
    });
    text.push('.');
    if let Some(note) =
        house_note(b.house).or_else(|| matches!(b.house, 4 | 7 | 10).then_some(ON_AN_ANGLE))
    {
        text.push(' ');
        text.push_str(note);
    }
    RulerOut {
        role,
        name,
        symbol: PLANET_SYMBOLS[b.planet],
        placement: house.map_or_else(|| sign.to_owned(), |n| format!("{sign}, {n} house")),
        condition: standing,
        text,
    }
}

/// The rulers of the Ascendant and of the sixth house, and how they meet:
/// in each other's signs, one in the other's, by aspect, or not at all.
fn rulers(bodies: &[Body], asc_sign: usize, sixth_sign: usize) -> Option<RulersOut> {
    let find = |planet: usize| bodies.iter().find(|b| b.planet == planet);
    let (body_lord, health_lord) = (RULER[asc_sign], RULER[sixth_sign]);
    let body = find(body_lord)?;
    if body_lord == health_lord {
        return Some(RulersOut {
            planets: vec![ruler_out(body, Role::Both)],
            title: "One planet rules both".to_owned(),
            text: ONE_RULER.to_owned(),
        });
    }
    let health = find(health_lord)?;
    let (b, h) = (eph::PLANETS[body_lord], eph::PLANETS[health_lord]);
    let by_health = reception(health_lord, body.sign);
    let by_body = reception(body_lord, health.sign);
    let link = aspect(body.longitude, health.longitude, &ASPECTS, LINK_ORB).map(|(angle, _)| angle);
    let (title, mut text) = match (by_health, by_body) {
        (Some(x), Some(y)) => (
            format!("{b} and {h} in mutual reception"),
            if x == Reception::Sign && y == Reception::Sign {
                MUTUAL_SIGNS
            } else {
                MUTUAL_EXALTED
            }
            .to_owned(),
        ),
        (Some(x), None) => (
            format!("{h} receives {b}"),
            format!(
                "{b} stands in {}, so {h} receives it: good daily habits go straight into your body.",
                x.of(health_lord)
            ),
        ),
        (None, Some(y)) => (
            format!("{b} receives {h}"),
            format!(
                "{h} stands in {}, so {b} receives it: a strong body carries your daily health when habits slip.",
                y.of(body_lord)
            ),
        ),
        (None, None) => match link {
            Some(angle) => (
                format!("{b} {} {h}", aspect_word(angle)),
                match angle as u16 {
                    0 => JOINED,
                    60 | 120 => EASY_LINK,
                    _ => TENSE_LINK,
                }
                .to_owned(),
            ),
            None => ("No link between them".to_owned(), NO_LINK.to_owned()),
        },
    };
    if (by_health.is_some() || by_body.is_some())
        && let Some(angle) = link
    {
        let also = match angle as u16 {
            0 => ALSO[0],
            60 => ALSO[1],
            90 => ALSO[2],
            120 => ALSO[3],
            _ => ALSO[4],
        };
        text.push(' ');
        text.push_str(also);
    }
    Some(RulersOut {
        planets: vec![ruler_out(body, Role::Body), ruler_out(health, Role::Health)],
        title,
        text,
    })
}

/// The medical reading of one natal chart, with the sky of the hour.
fn reading(chart: &eph::Chart, sky: &[Sky; 10], chiron: ChironAt) -> Answer {
    let bodies: Vec<Body> = eph::PLANETS
        .iter()
        .enumerate()
        .filter_map(|(planet, name)| {
            let p = chart.planet(name)?;
            p.longitude.is_finite().then(|| Body {
                planet,
                longitude: eph::norm(p.longitude),
                sign: sign_of(p.longitude),
                house: p.house,
            })
        })
        .collect();
    let body = |planet: usize| bodies.iter().find(|b| b.planet == planet);
    let asc = eph::norm(chart.ascendant);
    let asc_sign = sign_of(asc);
    let sixth_sign = chart.house_cusps.get(5).map(|&cusp| sign_of(cusp));

    // Squares and oppositions from Mars or Saturn to the other planets; Saturn
    // is kept where both press, as the heavier.
    let mut pressed: [Option<(usize, f64)>; 10] = [None; 10];
    for malefic in [MARS, SATURN] {
        let Some(m) = body(malefic) else { continue };
        for b in &bodies {
            if b.planet == malefic || is_outer(b.planet) {
                continue;
            }
            if let Some((angle, _)) = aspect(m.longitude, b.longitude, &[90., 180.], 6.) {
                pressed[b.planet] = Some((malefic, angle));
            }
        }
    }

    let zones: Vec<ZoneOut> = (0..12)
        .map(|sign| {
            let zone = &ZONES[sign];
            let here: Vec<&Body> = bodies.iter().filter(|b| b.sign == sign).collect();
            let is_asc = asc_sign == sign;
            let is_sixth = sixth_sign == Some(sign);
            let mut factors = Vec::new();
            let mut lines = Vec::new();
            let (mut weak, mut strong) = (Vec::new(), Vec::new());
            let (mut sensitive, mut supported, mut personal) = (false, false, false);
            if is_asc {
                factors.push("Ascendant");
                lines.push(format!(
                    "Your Ascendant is in {}, the sign of the body itself: {} are your signature area, where tradition expects you to feel things first and where your build shows.",
                    eph::SIGNS[sign],
                    zone.phrase
                ));
            }
            for b in here {
                factors.push(eph::PLANETS[b.planet]);
                let (standing, _) = condition(b.planet, sign);
                let mut line = RULES[b.planet].here.replace("{area}", zone.phrase);
                let dignity = dignity_in_zone(b.planet, sign, standing);
                if !dignity.is_empty() {
                    line.push(' ');
                    line.push_str(&dignity);
                }
                let malefic = b.planet == MARS || b.planet == SATURN;
                if malefic && matches!(b.house, 6 | 8 | 12) {
                    line.push_str(&format!(
                        " It also sits in your {} house, one of the three houses tradition watches for health, so give this area early attention.",
                        ORDINALS[b.house]
                    ));
                }
                lines.push(line);
                if malefic && standing != Condition::Strong {
                    sensitive = true;
                    weak.push(format!("{} sits here", eph::PLANETS[b.planet]));
                }
                if (b.planet == VENUS || b.planet == JUPITER) && standing != Condition::Weak {
                    supported = true;
                    strong.push(format!("{} sits here", eph::PLANETS[b.planet]));
                } else if standing == Condition::Strong {
                    strong.push(format!("your {} is at its best here", eph::PLANETS[b.planet]));
                }
                if !is_outer(b.planet)
                    || matches!(b.house, 1 | 6)
                    || eph::wrap(b.longitude - asc).abs() <= 8.
                {
                    personal = true;
                }
                if let Some((by, angle)) = pressed[b.planet] {
                    sensitive = true;
                    weak.push(format!(
                        "{} {} your {} here",
                        eph::PLANETS[by],
                        if angle < 135. { "squares" } else { "opposes" },
                        eph::PLANETS[b.planet]
                    ));
                    lines.push(format!(
                        "Your {} here {} {}, which adds pressure: {} tend to settle in {}.",
                        eph::PLANETS[b.planet],
                        if angle < 135. { "squares" } else { "opposes" },
                        eph::PLANETS[by],
                        if by == MARS {
                            "heat and haste"
                        } else {
                            "tension and tiredness"
                        },
                        zone.phrase
                    ));
                }
            }
            if chiron.natal.is_some_and(|c| sign_of(c) == sign) {
                factors.push("Chiron");
                lines.push(CHIRON_ZONE.replace("{area}", zone.phrase));
            }
            if is_sixth {
                factors.push("Sixth house");
                lines.push(format!(
                    "Your sixth house, the house of daily health, begins in {}: the habits that look after {} are the ones that keep you well.",
                    eph::SIGNS[sign],
                    zone.phrase
                ));
            }
            if lines.is_empty() {
                lines.push(format!(
                    "Nothing in your chart stands in {}, so tradition reads {} as quiet for you: they follow your general health rather than lead it.",
                    eph::SIGNS[sign],
                    zone.phrase
                ));
            }
            let tone = if sensitive {
                Tone::Sensitive
            } else if supported {
                Tone::Supported
            } else if is_asc || is_sixth || personal {
                Tone::Emphasised
            } else {
                Tone::Quiet
            };
            ZoneOut {
                sign: eph::SIGNS[sign],
                symbol: SIGN_SYMBOLS[sign],
                area: zone.area,
                parts: zone.parts,
                tone,
                tone_label: tone.label(),
                factors,
                governs: zone.governs,
                chart: lines,
                care: zone.care,
                partner: partner(sign),
                weak,
                strong,
            }
        })
        .collect();

    // The part of the body to open on: the Ascendant's, unless another weighs more.
    let weight = |z: &ZoneOut| {
        let asc = if z.factors.contains(&"Ascendant") {
            3
        } else {
            0
        };
        let tone = match z.tone {
            Tone::Sensitive => 3,
            Tone::Supported => 1,
            _ => 0,
        };
        let lights = z
            .factors
            .iter()
            .filter(|f| **f == "Sun" || **f == "Moon")
            .count()
            * 2;
        asc + tone + lights + z.factors.len()
    };
    let mut focus = asc_sign;
    for (sign, z) in zones.iter().enumerate() {
        if weight(z) > weight(&zones[focus]) {
            focus = sign;
        }
    }

    // ── Temperament: each factor as the temperament of its two qualities, and
    // whether the simple count takes it too.
    let sun = body(SUN);
    let moon = body(MOON);
    let ruler = RULER[asc_sign];
    let nature = |planet: usize| OF_PLANET.get(planet).copied();
    let close = |longitude: f64, to: f64| aspect(longitude, to, &ASPECTS, CLOSE).map(|(a, _)| a);
    let mut factors: Vec<(String, usize, bool)> = vec![(
        format!("Ascendant in {}", eph::SIGNS[asc_sign]),
        OF_ELEMENT[element(asc_sign)],
        true,
    )];
    if let Some(r) = body(ruler) {
        if let Some(n) = nature(ruler) {
            factors.push((
                format!("{}, ruler of the Ascendant", eph::PLANETS[ruler]),
                n,
                false,
            ));
        }
        factors.push((
            format!(
                "{}, ruler of the Ascendant, in {}",
                eph::PLANETS[ruler],
                eph::SIGNS[r.sign]
            ),
            OF_ELEMENT[element(r.sign)],
            true,
        ));
    }
    for b in bodies.iter().filter(|b| b.house == 1) {
        if let Some(n) = nature(b.planet) {
            factors.push((
                format!("{} in the first house", eph::PLANETS[b.planet]),
                n,
                true,
            ));
        }
    }
    for b in bodies.iter().filter(|b| b.house != 1) {
        if let (Some(n), Some(angle)) = (nature(b.planet), close(b.longitude, asc)) {
            factors.push((
                format!(
                    "{} {} the Ascendant",
                    eph::PLANETS[b.planet],
                    aspect_word(angle)
                ),
                n,
                false,
            ));
        }
    }
    if let Some(m) = moon {
        factors.push((
            format!("Moon in {}", eph::SIGNS[m.sign]),
            OF_ELEMENT[element(m.sign)],
            true,
        ));
        if let Some(s) = sun {
            let elongation = eph::norm(m.longitude - s.longitude);
            let (phase, n) = PHASES[((elongation / 90.) as usize).min(3)];
            factors.push((format!("Moon’s phase, {phase}"), n, true));
        }
        for b in bodies.iter().filter(|b| b.planet != MOON) {
            if let (Some(n), Some(angle)) = (nature(b.planet), close(b.longitude, m.longitude)) {
                factors.push((
                    format!("{} {} the Moon", eph::PLANETS[b.planet], aspect_word(angle)),
                    n,
                    false,
                ));
            }
        }
    }
    if let Some(s) = sun {
        let (season, n) = SEASONS[s.sign / 3];
        factors.push((format!("Sun in {}, {season}", eph::SIGNS[s.sign]), n, true));
    }
    // Lilly's tally: hot against cold and moist against dry over every
    // factor. A temperament weighs what its two qualities weigh together, so
    // the heaviest is the leading heat with the leading moisture.
    let tally = [HOT, COLD, MOIST, DRY].map(|q| {
        factors
            .iter()
            .filter(|(_, t, _)| PAIRS[*t].contains(&q))
            .count()
    });
    let weight = |t: usize| tally[PAIRS[t][0]] + tally[PAIRS[t][1]];
    let first = |t: usize| {
        factors
            .iter()
            .position(|(_, v, _)| *v == t)
            .unwrap_or(usize::MAX)
    };
    let mut ranked = [CHOLERIC, SANGUINE, MELANCHOLIC, PHLEGMATIC];
    ranked.sort_by(|&a, &b| weight(b).cmp(&weight(a)).then(first(a).cmp(&first(b))));
    let primary = ranked[0];
    let runner_up = ranked[1];
    let secondary = (weight(primary) - weight(runner_up) <= STREAK).then_some(runner_up);
    let count = |t: usize| {
        factors
            .iter()
            .filter(|(_, v, simple)| *simple && *v == t)
            .count() as u8
    };
    let temperament = TemperamentOut {
        name: TEMPERAMENTS[primary].name,
        secondary: secondary.map(|t| TEMPERAMENTS[t].name),
        qualities: TEMPERAMENTS[primary].qualities,
        tally: [HOT, COLD, MOIST, DRY].map(|q| Quality {
            name: QUALITIES[q],
            count: tally[q] as u8,
        }),
        testimonies: factors.len() as u8,
        scores: [CHOLERIC, SANGUINE, MELANCHOLIC, PHLEGMATIC].map(|t| Score {
            name: TEMPERAMENTS[t].name,
            count: count(t),
            qualities: TEMPERAMENTS[t].qualities,
        }),
        total: factors.iter().filter(|(_, _, simple)| *simple).count() as u8,
        text: TEMPERAMENTS[primary].text,
        strain: TEMPERAMENTS[primary].strain,
        restore: TEMPERAMENTS[primary].restore,
        factors: factors
            .iter()
            .map(|(factor, t, _)| Vote {
                factor: factor.clone(),
                qualities: TEMPERAMENTS[*t].qualities,
                temperament: TEMPERAMENTS[*t].name,
            })
            .collect(),
    };

    // ── Energy
    let sun_sign = sun.map_or(asc_sign, |s| s.sign);
    let (energy_title, energy_text) = ENERGY[element(sun_sign)];
    let mut reserves = Vec::new();
    if let Some(s) = sun.filter(|s| (1..=12).contains(&s.house)) {
        let n = ORDINALS[s.house];
        reserves.push(match s.house % 3 {
            1 => format!("Your Sun sits in the {n} house, an angle, which tradition reads as strong reserves."),
            2 => format!("Your Sun sits in the {n} house, which tradition reads as steady reserves that build over time."),
            _ => format!("Your Sun sits in the {n} house, a cadent house, so your reserves refill through rest rather than willpower."),
        });
        match condition(SUN, s.sign).0 {
            Condition::Strong => reserves.push(format!(
                "In {} the Sun is strong, a good sign for vitality in the tradition.",
                eph::SIGNS[s.sign]
            )),
            Condition::Weak => reserves.push(format!(
                "In {} the Sun is weak by tradition, so rhythm and rest matter more for you than for most.",
                eph::SIGNS[s.sign]
            )),
            Condition::Neutral => {}
        }
    }

    // ── Planets
    let planets = bodies
        .iter()
        .map(|b| {
            let (standing, note) = condition(b.planet, b.sign);
            let mut text = format!(
                "{} In {} it works through {}.",
                RULES[b.planet].sentence,
                eph::SIGNS[b.sign],
                ZONES[b.sign].phrase
            );
            if !note.is_empty() {
                text.push_str(&format!(
                    " {note}, so this system {}.",
                    if standing == Condition::Strong {
                        "is a source of strength for you"
                    } else {
                        "needs more care"
                    }
                ));
            }
            if let Some(house) = house_note(b.house) {
                text.push(' ');
                text.push_str(house);
            }
            PlanetOut {
                name: eph::PLANETS[b.planet],
                symbol: PLANET_SYMBOLS[b.planet],
                placement: match ORDINALS.get(b.house).filter(|n| !n.is_empty()) {
                    Some(n) => format!("{}, {n} house", eph::SIGNS[b.sign]),
                    None => eph::SIGNS[b.sign].to_owned(),
                },
                rules: RULES[b.planet].short,
                text,
                condition: standing,
            }
        })
        .collect();

    // ── The sixth house
    let sixth = {
        let sign = sixth_sign.unwrap_or(asc_sign);
        let lord = RULER[sign];
        let ruler = body(lord).map_or_else(String::new, |l| {
            let house = ORDINALS
                .get(l.house)
                .filter(|n| !n.is_empty())
                .map_or_else(String::new, |n| format!(" in your {n} house"));
            format!(
                "Its ruler, {}, sits in {}{house}, so {} belong to this picture too.",
                eph::PLANETS[lord],
                eph::SIGNS[l.sign],
                ZONES[l.sign].phrase
            )
        });
        SixthOut {
            sign: eph::SIGNS[sign],
            symbol: SIGN_SYMBOLS[sign],
            text: SIXTH[sign],
            ruler,
            planets: bodies
                .iter()
                .filter(|b| b.house == 6)
                .map(|b| PlanetNote {
                    name: eph::PLANETS[b.planet],
                    text: IN_SIXTH[b.planet],
                })
                .collect(),
        }
    };

    // ── The rulers of the body and of daily health
    let rulers = sixth_sign.and_then(|sixth| rulers(&bodies, asc_sign, sixth));

    // ── Contacts with the Sun, the Moon and the Ascendant
    let points: Vec<(usize, f64, f64)> = [
        sun.map(|s| (0, s.longitude, 8.)),
        moon.map(|m| (1, m.longitude, 8.)),
        Some((2, asc, 6.)),
    ]
    .into_iter()
    .flatten()
    .collect();
    // Each planet on the three points by the given aspects, closest first.
    let on_points = |planet: usize, angles: &[f64], kind: ContactKind, texts: &[&str; 3]| {
        let mut found: Vec<(f64, Contact)> = Vec::new();
        let Some(p) = body(planet) else {
            return found;
        };
        for &(point, longitude, orb) in &points {
            if let Some((angle, off)) = aspect(p.longitude, longitude, angles, orb) {
                found.push((
                    off,
                    Contact {
                        title: format!(
                            "{} {} {}",
                            eph::PLANETS[planet],
                            aspect_word(angle),
                            POINTS[point]
                        ),
                        kind,
                        text: texts[point].to_owned(),
                    },
                ));
            }
        }
        found
    };
    let mut pressure = on_points(MARS, &HARD, ContactKind::Pressure, &MARS_ON);
    pressure.extend(on_points(SATURN, &HARD, ContactKind::Pressure, &SATURN_ON));
    if let (Some(m), Some(s)) = (body(MARS), body(SATURN))
        && let Some((angle, off)) = aspect(m.longitude, s.longitude, &HARD, 8.)
    {
        pressure.push((
            off,
            Contact {
                title: format!("Mars {} Saturn", aspect_word(angle)),
                kind: ContactKind::Pressure,
                text: MARS_SATURN.to_owned(),
            },
        ));
    }
    let clear = pressure.is_empty();
    if let (Some(s), Some(m)) = (sun, moon)
        && let Some((angle, off)) = aspect(s.longitude, m.longitude, &[90., 180.], 8.)
    {
        pressure.push((
            off,
            Contact {
                title: format!("The Sun {} the Moon", aspect_word(angle)),
                kind: ContactKind::Pressure,
                text: SUN_MOON.to_owned(),
            },
        ));
    }
    // A light on the Ascendant, the Midheaven or the Descendant.
    let mut lights: Vec<(f64, Contact)> = Vec::new();
    for (light, name, template) in [(sun, "Sun", LIGHT_ON[0]), (moon, "Moon", LIGHT_ON[1])] {
        let Some(l) = light else { continue };
        let angles = [asc, eph::norm(chart.midheaven), eph::norm(asc + 180.)];
        for ((angle, phrase), at) in ANGLES.iter().zip(angles) {
            if let Some((_, off)) = aspect(l.longitude, at, &[0.], ON_ANGLE) {
                lights.push((
                    off,
                    Contact {
                        title: format!("The {name} on the {angle}"),
                        kind: ContactKind::Support,
                        text: template.replace("{angle}", phrase),
                    },
                ));
            }
        }
    }
    let mut support = on_points(JUPITER, &[0., 60., 120.], ContactKind::Support, &JUPITER_ON);
    support.extend(on_points(
        VENUS,
        &[0., 60., 120.],
        ContactKind::Support,
        &VENUS_ON,
    ));
    support.extend(on_points(
        SATURN,
        &[60., 120.],
        ContactKind::Support,
        &SATURN_STEADY,
    ));
    let mut modern = on_points(URANUS, &HARD, ContactKind::Pressure, &URANUS_ON);
    for list in [&mut pressure, &mut lights, &mut support, &mut modern] {
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let mut contacts: Vec<Contact> = Vec::new();
    if clear {
        contacts.push(Contact {
            title: NO_HARD_TITLE.to_owned(),
            kind: ContactKind::Support,
            text: NO_HARD_CONTACTS.to_owned(),
        });
    }
    contacts.extend(pressure.into_iter().map(|(_, c)| c));
    contacts.extend(lights.into_iter().map(|(_, c)| c));
    contacts.extend(support.into_iter().take(3).map(|(_, c)| c));
    contacts.extend(modern.into_iter().map(|(_, c)| c));

    let primary_name = TEMPERAMENTS[primary].name;
    let title = match secondary {
        Some(t) => format!(
            "{primary_name}, with a {} streak.",
            TEMPERAMENTS[t].name.to_lowercase()
        ),
        None => format!("The {} temperament.", primary_name.to_lowercase()),
    };
    let lights = match (sun, moon) {
        (Some(s), Some(m)) if s.sign == m.sign => {
            format!(", with the Sun and the Moon in {}", eph::SIGNS[s.sign])
        }
        (Some(s), Some(m)) => format!(
            ", with the Sun in {} and the Moon in {}",
            eph::SIGNS[s.sign],
            eph::SIGNS[m.sign]
        ),
        (Some(s), None) => format!(", with the Sun in {}", eph::SIGNS[s.sign]),
        (None, Some(m)) => format!(", with the Moon in {}", eph::SIGNS[m.sign]),
        (None, None) => String::new(),
    };
    let lead = format!(
        "{} rising{lights}. Medical astrology reads the body through these and through the sixth house, the house of daily health.",
        eph::SIGNS[asc_sign]
    );

    let now = body_now(chart, &bodies, asc, &zones, sky, chiron);
    Answer {
        success: true,
        ascendant: SignOut {
            sign: eph::SIGNS[asc_sign],
            symbol: SIGN_SYMBOLS[asc_sign],
        },
        title,
        lead,
        focus: eph::SIGNS[focus],
        summary: summary(&zones, primary, sixth_sign.unwrap_or(asc_sign)),
        zones,
        temperament,
        energy: EnergyOut {
            title: energy_title,
            text: energy_text,
            reserves: reserves.join(" "),
        },
        planets,
        sixth,
        rulers,
        now,
        chiron: chiron.natal.map(|longitude| chiron_out(chart, longitude)),
        contacts,
        sources: &SOURCES,
    }
}

/// Where a transit stands a day on: closer to exact, exact, or moving off.
fn phase_of(now: Sky, longitude: f64, angle: f64, off: f64) -> Phase {
    let later = (eph::wrap(now.longitude + now.speed - longitude).abs() - angle).abs();
    if off <= 0.5 {
        Phase::Peak
    } else if later < off {
        Phase::Building
    } else {
        Phase::Easing
    }
}

/// Chiron at birth: its sign's tender spot and its house.
fn chiron_out(chart: &eph::Chart, longitude: f64) -> ChironOut {
    let sign = sign_of(longitude);
    let house = chart.house(longitude);
    ChironOut {
        sign: eph::SIGNS[sign],
        sign_symbol: SIGN_SYMBOLS[sign],
        symbol: CHIRON_SYMBOL,
        house,
        placement: format!(
            "{}, {} house",
            eph::SIGNS[sign],
            ORDINALS.get(house).copied().unwrap_or("")
        ),
        area: ZONES[sign].area,
        intro: CHIRON_INTRO,
        text: CHIRON_SIGN[sign],
        house_text: CHIRON_HOUSE
            .get(house.wrapping_sub(1))
            .copied()
            .unwrap_or(""),
    }
}

/// The sky of the hour against the chart: the Moon's pass through the body,
/// the slow planets on the Sun, the Moon and the Ascendant, and Mars, Jupiter
/// and Saturn in the houses tradition watches for health.
fn body_now(
    chart: &eph::Chart,
    natal: &[Body],
    asc: f64,
    zones: &[ZoneOut],
    sky: &[Sky; 10],
    chiron: ChironAt,
) -> NowOut {
    let moon = sky[MOON];
    let sign = sign_of(moon.longitude);
    let hours = if moon.speed > 0. {
        (30. - eph::norm(moon.longitude) % 30.) / moon.speed * 24.
    } else {
        0.
    };
    let until = if hours < 2. {
        "for less than two more hours".to_owned()
    } else if hours < 24. {
        format!("for about {} more hours", hours.round() as u32)
    } else {
        match (hours / 24.).round() as u32 {
            0 | 1 => "for about one more day".to_owned(),
            days => format!("for about {days} more days"),
        }
    };
    let mut text = format!(
        "Tradition says {} are more sensitive while the Moon passes through their sign. {}",
        ZONES[sign].phrase, MOON_DAY[sign]
    );
    if zones.get(sign).is_some_and(|z| z.tone == Tone::Sensitive) {
        text.push_str(" It is one of the sensitive parts of your chart, so it counts twice today.");
    }
    if chart.house(moon.longitude) == 6 {
        text.push_str(" The Moon is also crossing your sixth house, the house of daily health: a good day to reset a routine.");
    }

    let natal_at = |planet: usize| {
        natal
            .iter()
            .find(|b| b.planet == planet)
            .map(|b| b.longitude)
    };
    let points: Vec<(usize, f64)> = [natal_at(SUN), natal_at(MOON), Some(asc)]
        .into_iter()
        .enumerate()
        .filter_map(|(point, longitude)| longitude.map(|l| (point, l)))
        .collect();
    let mut transits: Vec<(f64, Transit)> = Vec::new();
    for planet in MARS..=9 {
        let now = sky[planet];
        let (hard, soft): (&[f64], &[f64]) = if planet == JUPITER {
            (&[90., 180.], &[0., 60., 120.])
        } else {
            (&[0., 90., 180.], &[60., 120.])
        };
        let (texts, orb) = (TRANSITS[planet - MARS], TRANSIT_ORBS[planet - MARS]);
        for &(point, longitude) in &points {
            let found = aspect(now.longitude, longitude, hard, orb)
                .map(|(angle, off)| (angle, off, ContactKind::Pressure, texts.0))
                .or_else(|| {
                    aspect(now.longitude, longitude, soft, orb)
                        .map(|(angle, off)| (angle, off, ContactKind::Support, texts.1))
                });
            let Some((angle, off, kind, template)) = found else {
                continue;
            };
            let phase = phase_of(now, longitude, angle, off);
            transits.push((
                off,
                Transit {
                    title: format!(
                        "{} {} your {}",
                        eph::PLANETS[planet],
                        aspect_word(angle),
                        POINT_NAMES[point]
                    ),
                    planet: eph::PLANETS[planet],
                    symbol: PLANET_SYMBOLS[planet],
                    kind,
                    phase,
                    phase_label: phase.label(),
                    text: template.replace("{point}", POINT_PHRASES[point]),
                },
            ));
        }
    }
    if let Some(now) = chiron.now {
        // Chiron on its own place: the return, the squares and the opposition.
        if let Some(natal) = chiron.natal
            && let Some((angle, off)) = aspect(now.longitude, natal, &[0., 90., 180.], 3.)
        {
            let (title, text) = match angle as u16 {
                0 => ("Your Chiron return", CHIRON_RETURN),
                90 => ("Chiron square your Chiron", CHIRON_SQUARE),
                _ => ("Chiron opposite your Chiron", CHIRON_OPPOSITION),
            };
            let phase = phase_of(now, natal, angle, off);
            transits.push((
                off,
                Transit {
                    title: title.to_owned(),
                    planet: "Chiron",
                    symbol: CHIRON_SYMBOL,
                    kind: ContactKind::Pressure,
                    phase,
                    phase_label: phase.label(),
                    text: text.to_owned(),
                },
            ));
        }
        for &(point, longitude) in &points {
            if let Some((angle, off)) = aspect(now.longitude, longitude, &[0., 90., 180.], 2.) {
                let phase = phase_of(now, longitude, angle, off);
                transits.push((
                    off,
                    Transit {
                        title: format!("Chiron {} your {}", aspect_word(angle), POINT_NAMES[point]),
                        planet: "Chiron",
                        symbol: CHIRON_SYMBOL,
                        kind: ContactKind::Pressure,
                        phase,
                        phase_label: phase.label(),
                        text: CHIRON_ON.replace("{point}", POINT_PHRASES[point]),
                    },
                ));
            }
        }
    }
    transits.sort_by(|a, b| a.0.total_cmp(&b.0));

    let houses = [MARS, JUPITER, SATURN]
        .into_iter()
        .enumerate()
        .filter_map(|(row, planet)| {
            let house = chart.house(sky[planet].longitude);
            let column = match house {
                1 => 0,
                6 => 1,
                8 => 2,
                12 => 3,
                _ => return None,
            };
            Some(HouseNow {
                planet: eph::PLANETS[planet],
                symbol: PLANET_SYMBOLS[planet],
                house,
                title: format!("{} in your {} house", eph::PLANETS[planet], ORDINALS[house]),
                text: HOUSE_NOW[row][column],
            })
        })
        .collect();

    NowOut {
        moon: MoonNow {
            sign: eph::SIGNS[sign],
            symbol: SIGN_SYMBOLS[sign],
            area: ZONES[sign].area,
            until,
            text,
        },
        quiet: transits.is_empty().then_some(QUIET_NOW),
        transits: transits.into_iter().map(|(_, t)| t).collect(),
        houses,
    }
}

/// The medical astrology of a birth, read from its natal chart and the sky
/// of the hour. Both come through the ephemeris cache and its shared requests
/// (the sky of the hour is one request for every member in that hour), and
/// count against the same allowance as the chart itself. The birth travels in
/// the body, never in an address.
async fn medical(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Birth>,
) -> Result<Json<Answer>> {
    let at = date(&b.birth_date)?;
    let (latitude, longitude) = (b.latitude, b.longitude);
    if !(-90.0..=90.).contains(&latitude) || !(-180.0..=180.).contains(&longitude) {
        return Err(Error::Invalid);
    }
    let permit = s
        .core
        .cpu
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::Unavailable)?;
    let now = Utc::now();
    let hour = DateTime::from_timestamp(now.timestamp().div_euclid(3600) * 3600, 0).unwrap_or(now);
    let (chart, sky, chiron) = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        eph::charting(|| -> anyhow::Result<(eph::Chart, [Sky; 10], ChironAt)> {
            let chart = eph::chart(at, latitude, longitude)?;
            let mut sky = [Sky::default(); 10];
            for (index, slot) in sky.iter_mut().enumerate() {
                let p = eph::position(hour, index)?;
                *slot = Sky {
                    longitude: eph::norm(p.longitude),
                    speed: p.speed_longitude,
                };
            }
            // Chiron rides on the same two cached requests.
            let chiron = ChironAt {
                natal: eph::chiron(at)?.map(|c| c.longitude),
                now: eph::chiron(hour)?.map(|c| Sky {
                    longitude: c.longitude,
                    speed: c.speed_longitude,
                }),
            };
            Ok((chart, sky, chiron))
        })
    })
    .await
    .map_err(|_| Error::Unavailable)?
    .map_err(|_| Error::Unavailable)?;
    Ok(Json(reading(&chart, &sky, chiron)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A chart with the planets at the given longitudes and equal houses from
    /// the Ascendant.
    fn chart(ascendant: f64, longitudes: [f64; 10]) -> eph::Chart {
        let cusps: Vec<f64> = (0..12)
            .map(|i| eph::norm(ascendant + 30. * f64::from(i)))
            .collect();
        let planets = eph::PLANETS
            .iter()
            .zip(longitudes)
            .map(|(name, longitude)| {
                (
                    name.to_lowercase(),
                    eph::Planet {
                        name: (*name).to_owned(),
                        symbol: String::new(),
                        longitude,
                        sign: eph::sign(longitude).to_owned(),
                        sign_symbol: String::new(),
                        degree: (longitude % 30.).floor(),
                        minute: 0.,
                        house: eph::house(longitude, &cusps),
                        retrograde: false,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        eph::Chart {
            planets,
            ascendant,
            midheaven: eph::norm(ascendant + 270.),
            house_cusps: cusps,
            aspects: Vec::new(),
            houses: Vec::new(),
            birth_latitude: 0.,
            birth_longitude: 0.,
            true_node: None,
        }
    }

    /// The sky of the hour at the given longitudes, each planet at a typical speed.
    fn sky(longitudes: [f64; 10]) -> [Sky; 10] {
        const SPEEDS: [f64; 10] = [1., 13., 1.2, 1.2, 0.6, 0.1, 0.05, 0.03, 0.02, 0.01];
        let mut sky = [Sky::default(); 10];
        for (i, slot) in sky.iter_mut().enumerate() {
            *slot = Sky {
                longitude: longitudes[i],
                speed: SPEEDS[i],
            };
        }
        sky
    }

    // The Moon at 5 Leo; Mars at 15 Capricorn, opposite the natal Sun and in
    // the sixth house; Jupiter at 11 Gemini, trine the natal Moon and sextile
    // the Ascendant; Saturn at 16 Libra, a degree past a square to the Sun.
    const NOW: [f64; 10] = [240., 125., 230., 250., 285., 71., 196., 60., 359., 300.];
    // Nothing slow within orb of the Sun, the Moon or the Ascendant.
    const CALM_SKY: [f64; 10] = [240., 125., 230., 250., 20., 160., 240., 60., 359., 300.];

    fn zone<'a>(answer: &'a Answer, sign: &str) -> &'a ZoneOut {
        answer
            .zones
            .iter()
            .find(|z| z.sign == sign)
            .unwrap_or(&answer.zones[0])
    }

    // Sun 15 Cancer, Moon 10 Libra, Mercury 5 Cancer, Venus 20 Taurus, Mars 12
    // Gemini, Jupiter 15 Leo, Saturn 25 Capricorn, Uranus 5 Capricorn, Neptune
    // 12 Capricorn, Pluto 16 Scorpio; Ascendant 10 Leo, so Jupiter stands in
    // the first house and the Sun in the twelfth.
    const SAMPLE: [f64; 10] = [105., 190., 95., 50., 72., 135., 295., 275., 282., 226.];

    #[test]
    fn the_body_map_reads_each_sign_by_its_rules() {
        let answer = reading(&chart(130., SAMPLE), &sky(NOW), ChironAt::default());
        assert_eq!(answer.zones.len(), 12);
        // Mars in Gemini, neither strong nor pressed off: the arms are sensitive.
        assert_eq!(zone(&answer, "Gemini").tone, Tone::Sensitive);
        // Venus at home in Taurus protects the throat.
        assert_eq!(zone(&answer, "Taurus").tone, Tone::Supported);
        // Saturn at home in Capricorn gives a frame, not wear.
        assert_eq!(zone(&answer, "Capricorn").tone, Tone::Emphasised);
        // Jupiter in Leo with the Ascendant: supported.
        assert_eq!(zone(&answer, "Leo").tone, Tone::Supported);
        assert!(zone(&answer, "Leo").factors.contains(&"Ascendant"));
        // Pluto alone in Scorpio, far from the Ascendant and in the fourth
        // house, leaves the sign quiet for this member.
        assert_eq!(zone(&answer, "Scorpio").tone, Tone::Quiet);
        // The sixth house of an Ascendant at 10 Leo begins at 10 Capricorn.
        assert_eq!(answer.sixth.sign, "Capricorn");
        assert!(zone(&answer, "Capricorn").factors.contains(&"Sixth house"));
        // A sign with nothing in it still says so.
        let aries = zone(&answer, "Aries");
        assert_eq!(aries.tone, Tone::Quiet);
        assert_eq!(aries.chart.len(), 1);
        assert_eq!(answer.ascendant.sign, "Leo");
    }

    #[test]
    fn the_summary_names_the_weaker_and_the_stronger_parts() {
        let answer = reading(&chart(130., SAMPLE), &sky(NOW), ChironAt::default());
        let summary = &answer.summary;
        let signs = |parts: &[PartOut]| parts.iter().map(|p| p.sign).collect::<Vec<_>>();
        // Mars in Gemini presses on the arms and lungs, and on nothing else.
        assert_eq!(signs(&summary.weaker), ["Gemini"]);
        assert_eq!(summary.weaker[0].why, "Mars sits here.");
        assert_eq!(summary.weaker[0].care, Some(ZONES[2].care));
        // Jupiter with the Ascendant in Leo comes first, then Venus at home in
        // Taurus and Saturn at home in Capricorn, in the order of the signs.
        assert_eq!(signs(&summary.stronger), ["Leo", "Taurus", "Capricorn"]);
        assert_eq!(summary.stronger[0].why, "Jupiter sits here.");
        assert_eq!(summary.stronger[2].why, "Your Saturn is at its best here.");
        assert!(summary.stronger.iter().all(|p| p.care.is_none()));
        assert_eq!(summary.advice, [answer.temperament.restore, SIXTH[9]]);
    }

    #[test]
    fn a_square_from_saturn_makes_the_sign_sensitive() {
        let mut longitudes = SAMPLE;
        // The Moon at 25 Aries squares Saturn at 25 Capricorn.
        longitudes[1] = 25.;
        let answer = reading(&chart(130., longitudes), &sky(NOW), ChironAt::default());
        let aries = zone(&answer, "Aries");
        assert_eq!(aries.tone, Tone::Sensitive);
        assert!(aries.chart.iter().any(|l| l.contains("squares Saturn")));
        // A pressed Moon outranks Mars alone in Gemini.
        assert_eq!(answer.summary.weaker[0].sign, "Aries");
        assert_eq!(
            answer.summary.weaker[0].why,
            "Saturn squares your Moon here."
        );
        assert!(
            answer
                .contacts
                .iter()
                .any(|c| c.title == "Saturn square the Moon")
        );
    }

    #[test]
    fn the_temperament_tallies_the_four_qualities() {
        let answer = reading(&chart(130., SAMPLE), &sky(NOW), ChironAt::default());
        let t = &answer.temperament;
        // Leo rising, its ruler the Sun by nature and in Cancer, Jupiter in
        // the first house, the Moon and Mars sextile the Ascendant, the Moon
        // in Libra 85 degrees past the Sun, the Sun, Mercury, Mars and
        // Jupiter within 5 degrees of an aspect to the Moon, and the Sun in
        // summer.
        let factors: Vec<(&str, &str)> = t
            .factors
            .iter()
            .map(|v| (v.factor.as_str(), v.temperament))
            .collect();
        assert_eq!(
            factors,
            [
                ("Ascendant in Leo", "Choleric"),
                ("Sun, ruler of the Ascendant", "Choleric"),
                ("Sun, ruler of the Ascendant, in Cancer", "Phlegmatic"),
                ("Jupiter in the first house", "Sanguine"),
                ("Moon sextile the Ascendant", "Phlegmatic"),
                ("Mars sextile the Ascendant", "Choleric"),
                ("Moon in Libra", "Sanguine"),
                ("Moon’s phase, waxing, new to first quarter", "Sanguine"),
                ("Sun square the Moon", "Choleric"),
                ("Mercury square the Moon", "Melancholic"),
                ("Mars trine the Moon", "Choleric"),
                ("Jupiter sextile the Moon", "Sanguine"),
                ("Sun in Cancer, summer", "Choleric"),
            ]
        );
        assert_eq!(t.factors[9].qualities, "cold and dry");
        // Hot 10 against cold 3 and dry 7 against moist 6: choleric, with
        // the sanguine a single quality behind.
        let tally: Vec<u8> = t.tally.iter().map(|q| q.count).collect();
        assert_eq!(tally, [10, 3, 6, 7]);
        assert_eq!(t.testimonies, 13);
        assert_eq!((t.name, t.secondary), ("Choleric", Some("Sanguine")));
        assert_eq!(answer.title, "Choleric, with a sanguine streak.");
        // The simple count keeps its six factors, one vote each, and there
        // the sanguine leads.
        let scores: Vec<u8> = t.scores.iter().map(|s| s.count).collect();
        assert_eq!(scores, [2, 3, 0, 1]);
        assert_eq!(t.total, 6);
    }

    // The owner's chart as the audit read it: Sagittarius rising, Taurus on
    // the sixth, Jupiter at 8.5 Libra and Venus at 5.7 Sagittarius in each
    // other's signs and sextile, the Moon at 11.5 Libra on the Midheaven,
    // Saturn at 11.5 Aquarius trine the Moon and sextile the Ascendant, and
    // Uranus at 14.5 Capricorn square the Moon.
    const OWNER: [f64; 10] = [
        211., 191.5, 215., 245.7, 110., 188.5, 311.5, 284.5, 286.5, 231.5,
    ];
    fn owner() -> eph::Chart {
        let mut c = chart(251.5, OWNER);
        c.midheaven = 191.5;
        c
    }

    #[test]
    fn the_rulers_of_body_and_health_meet_in_mutual_reception() {
        let answer = reading(&owner(), &sky(CALM_SKY), ChironAt::default());
        let rulers = answer.rulers.as_ref().expect("houses give rulers");
        let names: Vec<(&str, &str, &str)> = rulers
            .planets
            .iter()
            .map(|p| (p.role, p.name, p.placement.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("Ruler of your body", "Jupiter", "Libra, tenth house"),
                (
                    "Ruler of your daily health",
                    "Venus",
                    "Sagittarius, twelfth house"
                ),
            ]
        );
        assert_eq!(rulers.title, "Jupiter and Venus in mutual reception");
        assert_eq!(rulers.text, format!("{MUTUAL_SIGNS} {}", ALSO[1]));
        assert!(
            rulers.planets[1]
                .text
                .contains("twelfth house it works out of sight")
        );
        // Scorpio rising puts Aries on the sixth: Mars rules both.
        let one = reading(&chart(220., SAMPLE), &sky(NOW), ChironAt::default());
        let one = one.rulers.as_ref().expect("houses give rulers");
        assert_eq!(one.planets.len(), 1);
        assert_eq!(one.planets[0].role, "Ruler of your body and daily health");
        assert_eq!(one.title, "One planet rules both");
        // Leo rising and Capricorn on the sixth: the Sun and Saturn, in
        // neither's sign and not in aspect.
        let apart = reading(&chart(130., SAMPLE), &sky(NOW), ChironAt::default());
        assert_eq!(
            apart.rulers.as_ref().map(|r| r.title.as_str()),
            Some("No link between them")
        );
    }

    #[test]
    fn contacts_show_saturns_trine_a_light_on_an_angle_and_uranus_as_modern() {
        let answer = reading(&owner(), &sky(CALM_SKY), ChironAt::default());
        let titles: Vec<&str> = answer.contacts.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                NO_HARD_TITLE,
                "The Moon on the Midheaven",
                "Saturn trine the Moon",
                "Saturn sextile the Ascendant",
                "Jupiter with the Moon",
                "Uranus square the Moon",
            ]
        );
        let uranus = answer.contacts.last().map(|c| (c.kind, c.text.as_str()));
        assert_eq!(uranus, Some((ContactKind::Pressure, URANUS_ON[1])));
        // Lilly's tally finds Saturn through the Moon and the Ascendant: hot
        // 6 against cold 5 and moist 7 against dry 4, sanguine with a
        // phlegmatic streak, while the simple count splits 2, 1, 1, 1.
        let t = &answer.temperament;
        assert!(
            t.factors
                .iter()
                .any(|v| v.factor == "Saturn trine the Moon")
        );
        assert!(
            t.factors
                .iter()
                .any(|v| v.factor == "Saturn sextile the Ascendant")
        );
        let tally: Vec<u8> = t.tally.iter().map(|q| q.count).collect();
        assert_eq!(tally, [6, 5, 7, 4]);
        assert_eq!((t.name, t.secondary), ("Sanguine", Some("Phlegmatic")));
        let scores: Vec<u8> = t.scores.iter().map(|s| s.count).collect();
        assert_eq!(scores, [1, 2, 1, 1]);
    }

    #[test]
    fn contacts_name_mars_and_saturn_on_the_points() {
        let mut longitudes = SAMPLE;
        // Mars on the Ascendant.
        longitudes[4] = 132.;
        let answer = reading(&chart(130., longitudes), &sky(NOW), ChironAt::default());
        assert_eq!(answer.contacts[0].title, "Mars with the Ascendant");
        assert_eq!(answer.contacts[0].kind, ContactKind::Pressure);
        // Without any, the reading says so first.
        let calm = reading(
            &chart(
                130.,
                [105., 165., 95., 50., 30., 135., 60., 275., 282., 226.],
            ),
            &sky(NOW),
            ChironAt::default(),
        );
        assert_eq!(calm.contacts[0].title, NO_HARD_TITLE);
    }

    #[test]
    fn the_answer_has_every_part() {
        let answer = reading(&chart(130., SAMPLE), &sky(NOW), ChironAt::default());
        let value = serde_json::to_value(&answer).unwrap_or_default();
        for key in [
            "ascendant",
            "title",
            "lead",
            "focus",
            "summary",
            "zones",
            "temperament",
            "energy",
            "planets",
            "sixth",
            "rulers",
            "contacts",
            "now",
            "sources",
        ] {
            assert!(!value[key].is_null(), "{key}");
        }
        assert_eq!(value["zones"][0]["toneLabel"], "Quiet");
        assert_eq!(value["planets"].as_array().map(Vec::len), Some(10));
        assert_eq!(
            value["temperament"]["scores"].as_array().map(Vec::len),
            Some(4)
        );
        assert_eq!(
            answer.lead,
            "Leo rising, with the Sun in Cancer and the Moon in Libra. Medical astrology reads the body through these and through the sixth house, the house of daily health."
        );
    }

    #[test]
    fn the_body_now_reads_the_sky_of_the_hour() {
        let answer = reading(&chart(130., SAMPLE), &sky(NOW), ChironAt::default());
        let now = &answer.now;
        assert_eq!(now.moon.sign, "Leo");
        // 25 degrees to go at 13 a day: about two days.
        assert_eq!(now.moon.until, "for about 2 more days");
        let titles: Vec<&str> = now.transits.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles[0], "Mars opposite your Sun");
        assert_eq!(now.transits[0].phase, Phase::Peak);
        assert!(titles.contains(&"Saturn square your Sun"));
        assert!(titles.contains(&"Jupiter trine your Moon"));
        assert!(titles.contains(&"Jupiter sextile your Ascendant"));
        let saturn = now.transits.iter().find(|t| t.planet == "Saturn");
        assert_eq!(
            saturn.map(|t| (t.kind, t.phase)),
            Some((ContactKind::Pressure, Phase::Easing))
        );
        let jupiter = now.transits.iter().find(|t| t.planet == "Jupiter");
        assert_eq!(jupiter.map(|t| t.kind), Some(ContactKind::Support));
        assert_eq!(now.houses.len(), 1);
        assert_eq!(now.houses[0].title, "Mars in your sixth house");
        assert_eq!(now.quiet, None);
        let calm = reading(&chart(130., SAMPLE), &sky(CALM_SKY), ChironAt::default());
        assert!(calm.now.transits.is_empty());
        assert_eq!(calm.now.quiet, Some(QUIET_NOW));
    }

    #[test]
    fn chiron_marks_its_part_of_the_body_and_its_return() {
        // Natal Chiron at 10 Virgo, in the second house of a Leo Ascendant at
        // 10 degrees; Chiron in the sky a degree on, moving off its return.
        let chiron = ChironAt {
            natal: Some(160.),
            now: Some(Sky {
                longitude: 161.,
                speed: 0.05,
            }),
        };
        let answer = reading(&chart(130., SAMPLE), &sky(CALM_SKY), chiron);
        let out = answer.chiron.as_ref();
        assert_eq!(out.map(|c| (c.sign, c.house)), Some(("Virgo", 2)));
        assert_eq!(out.map(|c| c.text), Some(CHIRON_SIGN[5]));
        assert!(zone(&answer, "Virgo").factors.contains(&"Chiron"));
        let ret = answer.now.transits.iter().find(|t| t.planet == "Chiron");
        assert_eq!(
            ret.map(|t| (t.title.as_str(), t.phase)),
            Some(("Your Chiron return", Phase::Easing))
        );
        // A transit means the sky is no longer quiet.
        assert_eq!(answer.now.quiet, None);
        // Without Chiron from the service the reading has none.
        let none = reading(&chart(130., SAMPLE), &sky(NOW), ChironAt::default());
        assert!(none.chiron.is_none());
    }

    #[test]
    fn every_text_is_a_whole_plain_sentence() {
        let mut texts: Vec<String> = Vec::new();
        for z in &ZONES {
            texts.extend([z.governs, z.care].map(str::to_owned));
        }
        for r in &RULES {
            texts.push(r.sentence.to_owned());
            texts.push(r.here.replace("{area}", "the gut"));
        }
        for t in &TEMPERAMENTS {
            texts.extend([t.text, t.strain, t.restore].map(str::to_owned));
        }
        for (_, text) in ENERGY {
            texts.push(text.to_owned());
        }
        for list in [
            &SIXTH[..],
            &IN_SIXTH,
            &MARS_ON,
            &SATURN_ON,
            &JUPITER_ON,
            &VENUS_ON,
            &SATURN_STEADY,
            &URANUS_ON,
            &ALSO,
            &SOURCES,
        ] {
            texts.extend(list.iter().map(|t| (*t).to_owned()));
        }
        texts.extend(
            [
                MARS_SATURN,
                SUN_MOON,
                NO_HARD_CONTACTS,
                ONE_RULER,
                MUTUAL_SIGNS,
                MUTUAL_EXALTED,
                JOINED,
                EASY_LINK,
                TENSE_LINK,
                NO_LINK,
                ON_AN_ANGLE,
            ]
            .map(str::to_owned),
        );
        for (template, (_, phrase)) in LIGHT_ON.iter().zip(ANGLES) {
            texts.push(template.replace("{angle}", phrase));
        }
        for chart in [owner(), chart(220., SAMPLE)] {
            let answer = reading(&chart, &sky(NOW), ChironAt::default());
            if let Some(r) = answer.rulers {
                texts.extend(r.planets.into_iter().map(|p| p.text));
                if r.text != ONE_RULER {
                    texts.push(r.text);
                }
            }
        }
        texts.extend(MOON_DAY.map(str::to_owned));
        for (hard, soft) in TRANSITS {
            texts.extend([hard, soft].map(|t| t.replace("{point}", "your body")));
        }
        for row in HOUSE_NOW {
            texts.extend(row.map(str::to_owned));
        }
        texts.push(QUIET_NOW.to_owned());
        texts.extend(CHIRON_SIGN.map(str::to_owned));
        texts.extend(CHIRON_HOUSE.map(str::to_owned));
        texts.extend(
            [
                CHIRON_INTRO,
                CHIRON_RETURN,
                CHIRON_SQUARE,
                CHIRON_OPPOSITION,
            ]
            .map(str::to_owned),
        );
        texts.push(CHIRON_ON.replace("{point}", "your body"));
        texts.push(CHIRON_ZONE.replace("{area}", "the gut"));
        texts.extend((0..12).map(partner));
        let answer = reading(&chart(130., SAMPLE), &sky(NOW), ChironAt::default());
        for z in &answer.zones {
            texts.extend(z.chart.iter().cloned());
        }
        texts.extend(answer.planets.iter().map(|p| p.text.clone()));
        texts.push(answer.now.moon.text.clone());
        let summary = &answer.summary;
        texts.extend(
            summary
                .weaker
                .iter()
                .chain(&summary.stronger)
                .map(|p| p.why.clone()),
        );
        let mut seen = std::collections::HashSet::new();
        for text in &texts {
            assert!(text.ends_with('.'), "{text}");
            for banned in ['—', '–', '!', ';', '{'] {
                assert!(!text.contains(banned), "{banned} in {text}");
            }
            if !text.contains("faces") {
                assert!(seen.insert(text.clone()), "said twice: {text}");
            }
        }
    }
}
