//! Career, by Western astrology: the paths of work a birth chart points to,
//! read the way astrologers read them. The planets that govern a career are
//! found and weighed by their strength in the chart (Lilly's fortitudes and
//! debilities), and each is read through its nature, its sign and its house.
//!
//! What governs a career, the heaviest first: the sign on the Midheaven, the
//! planets in the 10th house and the Midheaven's ruler (modern career
//! astrology), Ptolemy's lord of action (Tetrabiblos IV.4: Mercury, Venus or
//! Mars at the Midheaven or rising before the Sun, with Jupiter or Saturn
//! testifying), the planets on the angles, close aspects to the Midheaven,
//! then the Sun's house, the planets of the 6th house of daily work, the
//! leading element, the Sun's sign and a few telling aspects. Every one of
//! them hands the same share to the paths it points to, so a path leads
//! because more of the chart points to it.
use super::{
    JUPITER, MARS, MERCURY, MOON, NEPTUNE, PLUTO, SATURN, SUN, Sky, URANUS, VENUS, aspect, between,
    elements, named, ordinal, placed, power, sign_of,
};
use crate::ephemeris::{self as eph, SIGNS};
use serde::Serialize;

pub(super) const LEAD: usize = 0;
pub(super) const MONEY: usize = 1;
pub(super) const SCIENCE: usize = 2;
pub(super) const TECH: usize = 3;
pub(super) const HEALTH: usize = 4;
pub(super) const MIND: usize = 5;
pub(super) const ARTS: usize = 6;
pub(super) const STAGE: usize = 7;
pub(super) const WORDS: usize = 8;
pub(super) const TEACH: usize = 9;
pub(super) const PUBLIC: usize = 10;
pub(super) const BODY: usize = 11;
pub(super) const CARE: usize = 12;
pub(super) const BUILD: usize = 13;
pub(super) const SPIRIT: usize = 14;
pub(super) const TRADE: usize = 15;

pub(super) struct Path {
    pub(super) id: &'static str,
    pub(super) title: &'static str,
    roles: [&'static str; 4],
    pub(super) text: &'static str,
}
pub(super) const PATH_COUNT: usize = 16;

pub(super) static PATHS: [Path; PATH_COUNT] = [
    Path {
        id: "lead",
        title: "Leading and founding",
        roles: ["Founder", "Chief executive", "Manager", "Entrepreneur"],
        text: "You are built to decide and to carry responsibility. Charts like yours do well running a company, a team or a venture of their own.",
    },
    Path {
        id: "money",
        title: "Finance and investing",
        roles: ["Banker", "Investor", "Accountant", "Financial adviser"],
        text: "You read value well and you are patient with it. Work that grows, guards or counts money suits you.",
    },
    Path {
        id: "science",
        title: "Research and investigation",
        roles: ["Researcher", "Investigator", "Analyst", "Scientist"],
        text: "You want to find out what is really true, and you have the patience and the nerve to dig. Research, investigation, analysis and science suit you.",
    },
    Path {
        id: "tech",
        title: "Technology and engineering",
        roles: [
            "Software engineer",
            "Engineer",
            "Inventor",
            "Product builder",
        ],
        text: "You think in systems and like to build what did not exist yet. Technology, engineering and invention suit you.",
    },
    Path {
        id: "health",
        title: "Medicine and healing",
        roles: ["Doctor", "Surgeon", "Nurse", "Pharmacist"],
        text: "You stay steady where others are afraid, and you want to be useful. Medicine and care of the body suit you.",
    },
    Path {
        id: "mind",
        title: "Psychology and counselling",
        roles: ["Psychologist", "Therapist", "Coach", "Counsellor"],
        text: "You see what lies under the surface of people. Therapy, counselling and helping people change suit you.",
    },
    Path {
        id: "arts",
        title: "Art and design",
        roles: ["Designer", "Painter", "Photographer", "Stylist"],
        text: "You have an eye for beauty and form. Design, the visual arts and fashion suit you.",
    },
    Path {
        id: "stage",
        title: "Performing and entertainment",
        roles: ["Actor", "Musician", "Presenter", "Creator"],
        text: "You come alive in front of people. The stage, the screen, music and anything performed suit you.",
    },
    Path {
        id: "words",
        title: "Writing and media",
        roles: ["Writer", "Journalist", "Editor", "Marketer"],
        text: "Words and ideas are your tools. Writing, media, publishing and marketing suit you.",
    },
    Path {
        id: "teach",
        title: "Teaching and law",
        roles: ["Teacher", "Lawyer", "Professor", "Judge"],
        text: "You like to explain, to judge fairly and to pass on what you know. Teaching, law and higher learning suit you.",
    },
    Path {
        id: "public",
        title: "Public life and politics",
        roles: ["Politician", "Diplomat", "Civil servant", "Campaigner"],
        text: "You care about the many, and the many notice you. Politics, government and public causes suit you.",
    },
    Path {
        id: "body",
        title: "Sport and action",
        roles: ["Athlete", "Coach", "Soldier", "Firefighter"],
        text: "You need to move, to compete and to act fast. Sport, the armed services and rescue work suit you.",
    },
    Path {
        id: "care",
        title: "Care and hospitality",
        roles: ["Chef", "Hotelier", "Childcare worker", "Social worker"],
        text: "You make people feel at home. Food, hospitality and caring for others suit you.",
    },
    Path {
        id: "build",
        title: "Building and land",
        roles: ["Architect", "Builder", "Property developer", "Farmer"],
        text: "You like what is solid and lasts. Building, property, the land and fine crafts suit you.",
    },
    Path {
        id: "spirit",
        title: "Spirit and healing arts",
        roles: ["Yoga teacher", "Healer", "Astrologer", "Minister"],
        text: "You are drawn to what lies beyond the visible. Spiritual work, the healing arts and retreats suit you.",
    },
    Path {
        id: "trade",
        title: "Sales and commerce",
        roles: ["Salesperson", "Merchant", "Buyer", "Travel agent"],
        text: "You connect people with what they need, and you enjoy the deal. Sales, commerce and travel suit you.",
    },
];

/// The paths a share of each kind of placement feeds, and how much of it.
pub(super) type Shares = &'static [(usize, f64)];

/// What each sign brings to work, Aries first: on the Midheaven and as the
/// Sun's sign.
pub(super) const SIGN_PATHS: [Shares; 12] = [
    &[(LEAD, 1.), (BODY, 1.), (TECH, 0.5)],
    &[(MONEY, 1.), (ARTS, 0.9), (BUILD, 0.6), (CARE, 0.5)],
    &[(WORDS, 1.), (TRADE, 1.), (TEACH, 0.6), (TECH, 0.4)],
    &[(CARE, 1.), (BUILD, 0.6), (MIND, 0.6), (PUBLIC, 0.4)],
    &[(STAGE, 1.), (LEAD, 1.), (ARTS, 0.6)],
    &[(HEALTH, 1.), (SCIENCE, 0.8), (WORDS, 0.6), (TECH, 0.5)],
    &[(ARTS, 1.), (TEACH, 0.9), (PUBLIC, 0.6), (MIND, 0.4)],
    &[(MIND, 1.), (SCIENCE, 0.8), (HEALTH, 0.8), (MONEY, 0.8)],
    &[(TEACH, 1.), (TRADE, 0.6), (SPIRIT, 0.6), (WORDS, 0.6)],
    &[(LEAD, 1.), (PUBLIC, 0.9), (BUILD, 0.8), (MONEY, 0.6)],
    &[(TECH, 1.), (SCIENCE, 1.), (PUBLIC, 0.5), (MIND, 0.4)],
    &[(ARTS, 1.), (SPIRIT, 1.), (HEALTH, 0.6), (STAGE, 0.6)],
];

/// What each planet brings to work, in `PLANETS`' order: in the 10th house,
/// in the 6th, or as the Midheaven's ruler's nature.
pub(super) const PLANET_PATHS: [Shares; 10] = [
    &[(LEAD, 1.), (STAGE, 0.8), (PUBLIC, 0.8)],
    &[(CARE, 1.), (PUBLIC, 0.9), (MIND, 0.5)],
    &[(WORDS, 1.), (TRADE, 1.), (TEACH, 0.6), (TECH, 0.5)],
    &[(ARTS, 1.), (STAGE, 0.6), (MONEY, 0.4), (CARE, 0.4)],
    &[(BODY, 1.), (LEAD, 0.8), (TECH, 0.6), (HEALTH, 0.5)],
    &[(TEACH, 1.), (PUBLIC, 0.8), (LEAD, 0.6), (SPIRIT, 0.5)],
    &[(SCIENCE, 0.8), (LEAD, 0.8), (PUBLIC, 0.8), (BUILD, 0.7)],
    &[(TECH, 1.), (SCIENCE, 0.8)],
    &[(SPIRIT, 1.), (ARTS, 0.8), (STAGE, 0.8), (HEALTH, 0.4)],
    &[(MIND, 1.), (SCIENCE, 0.8), (MONEY, 0.8), (HEALTH, 0.5)],
];

/// What each house brings to work, the 1st first: as the house of the
/// Midheaven's ruler, and as the Sun's.
pub(super) const HOUSE_PATHS: [Shares; 12] = [
    &[(LEAD, 0.8), (BODY, 0.6), (STAGE, 0.5)],
    &[(MONEY, 1.), (BUILD, 0.5), (ARTS, 0.4)],
    &[(WORDS, 1.), (TRADE, 0.8), (TEACH, 0.5)],
    &[(CARE, 1.), (BUILD, 0.8)],
    &[(STAGE, 1.), (ARTS, 0.8), (BODY, 0.4)],
    &[(HEALTH, 1.), (CARE, 0.5), (TECH, 0.4)],
    &[(TEACH, 0.8), (MIND, 0.6), (PUBLIC, 0.6), (ARTS, 0.4)],
    &[(MONEY, 0.8), (MIND, 0.8), (SCIENCE, 0.6), (HEALTH, 0.5)],
    &[(TEACH, 1.), (TRADE, 0.6), (SPIRIT, 0.6), (WORDS, 0.6)],
    &[(LEAD, 1.), (PUBLIC, 0.8)],
    &[(TECH, 0.8), (PUBLIC, 0.8), (SCIENCE, 0.6)],
    &[(SPIRIT, 1.), (HEALTH, 0.8), (ARTS, 0.6), (MIND, 0.5)],
];

/// The leading element, fire first.
pub(super) const ELEMENT_PATHS: [Shares; 4] = [
    &[(LEAD, 0.8), (BODY, 0.8), (STAGE, 0.6)],
    &[(MONEY, 0.8), (BUILD, 0.8), (SCIENCE, 0.4), (HEALTH, 0.4)],
    &[(WORDS, 0.8), (TEACH, 0.6), (TECH, 0.6), (TRADE, 0.6)],
    &[(MIND, 0.8), (CARE, 0.6), (ARTS, 0.6), (SPIRIT, 0.6)],
];
const ELEMENTS: [&str; 4] = ["fire", "earth", "air", "water"];

/// Aspects astrologers read as a gift for a kind of work, whatever their kind.
const TELLING: [(usize, usize, Shares); 13] = [
    (MERCURY, URANUS, &[(TECH, 1.), (SCIENCE, 0.6)]),
    (MERCURY, SATURN, &[(SCIENCE, 0.8), (TEACH, 0.6)]),
    (MERCURY, NEPTUNE, &[(WORDS, 0.8), (ARTS, 0.6)]),
    (MERCURY, PLUTO, &[(SCIENCE, 1.), (MIND, 0.6)]),
    (VENUS, NEPTUNE, &[(ARTS, 1.), (STAGE, 0.8)]),
    (VENUS, SATURN, &[(BUILD, 0.6), (ARTS, 0.6)]),
    (MARS, SATURN, &[(TECH, 0.8), (BUILD, 0.8), (BODY, 0.4)]),
    (MARS, URANUS, &[(TECH, 0.8), (BODY, 0.6)]),
    (MARS, PLUTO, &[(HEALTH, 0.8), (BODY, 0.8), (MIND, 0.4)]),
    (SUN, JUPITER, &[(LEAD, 0.6), (TEACH, 0.6), (PUBLIC, 0.6)]),
    (SUN, NEPTUNE, &[(ARTS, 0.8), (SPIRIT, 0.8), (STAGE, 0.6)]),
    (MOON, NEPTUNE, &[(SPIRIT, 0.8), (ARTS, 0.6), (CARE, 0.4)]),
    (MOON, PLUTO, &[(MIND, 1.)]),
];

/// How someone works best, by the sign at the top of the chart.
pub(super) const STYLES: [&str; 12] = [
    "you do best where you can start things, lead and move fast.",
    "you do best building something of value, slowly and well.",
    "you do best with variety, ideas and many people to talk to.",
    "you do best where you care for people and feel at home.",
    "you do best where you are seen, create and lead.",
    "you do best where skill, detail and being useful count.",
    "you do best with people, beauty and fairness.",
    "you do best with depth, research and power behind the scenes.",
    "you do best with freedom, travel and big ideas.",
    "you do best climbing a structure and carrying authority.",
    "you do best inventing, serving a cause and working on your own terms.",
    "you do best where imagination, art or compassion lead.",
];

/// A career: a blend of the paths, each with its share. The chart rates it
/// by how much of the chart points to those paths.
pub(super) struct Job {
    pub(super) title: &'static str,
    pub(super) shares: Shares,
}

/// Careers named by the blend of paths an astrologer reads in them.
pub(super) static JOBS: [Job; 77] = [
    Job {
        title: "Founder",
        shares: &[(LEAD, 0.7), (MONEY, 0.3)],
    },
    Job {
        title: "Chief executive",
        shares: &[(LEAD, 0.7), (PUBLIC, 0.15), (MONEY, 0.15)],
    },
    Job {
        title: "Management consultant",
        shares: &[(LEAD, 0.4), (SCIENCE, 0.3), (TRADE, 0.3)],
    },
    Job {
        title: "Project director",
        shares: &[(LEAD, 0.5), (BUILD, 0.3), (TECH, 0.2)],
    },
    Job {
        title: "Investment banker",
        shares: &[(MONEY, 0.7), (LEAD, 0.3)],
    },
    Job {
        title: "Accountant",
        shares: &[(MONEY, 0.7), (SCIENCE, 0.3)],
    },
    Job {
        title: "Financial adviser",
        shares: &[(MONEY, 0.6), (MIND, 0.2), (TRADE, 0.2)],
    },
    Job {
        title: "Economist",
        shares: &[(MONEY, 0.5), (SCIENCE, 0.5)],
    },
    Job {
        title: "Fund manager",
        shares: &[(MONEY, 0.7), (SCIENCE, 0.3)],
    },
    Job {
        title: "Research scientist",
        shares: &[(SCIENCE, 0.8), (TECH, 0.2)],
    },
    Job {
        title: "Investigative journalist",
        shares: &[(SCIENCE, 0.5), (WORDS, 0.5)],
    },
    Job {
        title: "Policy researcher",
        shares: &[(SCIENCE, 0.5), (PUBLIC, 0.5)],
    },
    Job {
        title: "Intelligence analyst",
        shares: &[(SCIENCE, 0.6), (MIND, 0.2), (PUBLIC, 0.2)],
    },
    Job {
        title: "Detective",
        shares: &[(SCIENCE, 0.5), (MIND, 0.25), (BODY, 0.25)],
    },
    Job {
        title: "Data analyst",
        shares: &[(SCIENCE, 0.5), (TECH, 0.5)],
    },
    Job {
        title: "Archaeologist",
        shares: &[(SCIENCE, 0.6), (BUILD, 0.2), (TRADE, 0.2)],
    },
    Job {
        title: "Software engineer",
        shares: &[(TECH, 0.8), (SCIENCE, 0.2)],
    },
    Job {
        title: "Engineer",
        shares: &[(TECH, 0.6), (BUILD, 0.4)],
    },
    Job {
        title: "Inventor",
        shares: &[(TECH, 0.7), (ARTS, 0.3)],
    },
    Job {
        title: "Pilot",
        shares: &[(TECH, 0.4), (BODY, 0.3), (TRADE, 0.3)],
    },
    Job {
        title: "Game designer",
        shares: &[(TECH, 0.5), (ARTS, 0.3), (STAGE, 0.2)],
    },
    Job {
        title: "Doctor",
        shares: &[(HEALTH, 0.8), (CARE, 0.2)],
    },
    Job {
        title: "Surgeon",
        shares: &[(HEALTH, 0.6), (BODY, 0.2), (SCIENCE, 0.2)],
    },
    Job {
        title: "Nurse",
        shares: &[(HEALTH, 0.5), (CARE, 0.5)],
    },
    Job {
        title: "Pharmacist",
        shares: &[(HEALTH, 0.6), (SCIENCE, 0.4)],
    },
    Job {
        title: "Psychiatrist",
        shares: &[(HEALTH, 0.5), (MIND, 0.5)],
    },
    Job {
        title: "Veterinarian",
        shares: &[(HEALTH, 0.6), (CARE, 0.4)],
    },
    Job {
        title: "Physiotherapist",
        shares: &[(HEALTH, 0.6), (BODY, 0.4)],
    },
    Job {
        title: "Psychologist",
        shares: &[(MIND, 0.8), (SCIENCE, 0.2)],
    },
    Job {
        title: "Therapist",
        shares: &[(MIND, 0.7), (CARE, 0.3)],
    },
    Job {
        title: "Coach",
        shares: &[(MIND, 0.5), (TEACH, 0.3), (BODY, 0.2)],
    },
    Job {
        title: "Social worker",
        shares: &[(CARE, 0.6), (MIND, 0.4)],
    },
    Job {
        title: "Recruiter",
        shares: &[(MIND, 0.4), (TRADE, 0.3), (PUBLIC, 0.3)],
    },
    Job {
        title: "Designer",
        shares: &[(ARTS, 0.8), (TECH, 0.2)],
    },
    Job {
        title: "Architect",
        shares: &[(ARTS, 0.5), (BUILD, 0.5)],
    },
    Job {
        title: "Fashion designer",
        shares: &[(ARTS, 0.7), (TRADE, 0.3)],
    },
    Job {
        title: "Photographer",
        shares: &[(ARTS, 0.7), (TRADE, 0.15), (WORDS, 0.15)],
    },
    Job {
        title: "Interior designer",
        shares: &[(ARTS, 0.6), (BUILD, 0.4)],
    },
    Job {
        title: "Painter",
        shares: &[(ARTS, 0.8), (SPIRIT, 0.2)],
    },
    Job {
        title: "Actor",
        shares: &[(STAGE, 0.9), (ARTS, 0.1)],
    },
    Job {
        title: "Musician",
        shares: &[(STAGE, 0.6), (ARTS, 0.4)],
    },
    Job {
        title: "Film director",
        shares: &[(STAGE, 0.5), (ARTS, 0.3), (LEAD, 0.2)],
    },
    Job {
        title: "Presenter",
        shares: &[(STAGE, 0.5), (WORDS, 0.3), (PUBLIC, 0.2)],
    },
    Job {
        title: "Content creator",
        shares: &[(STAGE, 0.5), (WORDS, 0.3), (TRADE, 0.2)],
    },
    Job {
        title: "Writer",
        shares: &[(WORDS, 0.8), (ARTS, 0.2)],
    },
    Job {
        title: "Journalist",
        shares: &[(WORDS, 0.7), (PUBLIC, 0.3)],
    },
    Job {
        title: "Editor",
        shares: &[(WORDS, 0.7), (TEACH, 0.3)],
    },
    Job {
        title: "Marketer",
        shares: &[(WORDS, 0.4), (TRADE, 0.4), (ARTS, 0.2)],
    },
    Job {
        title: "Translator",
        shares: &[(WORDS, 0.6), (TEACH, 0.2), (TRADE, 0.2)],
    },
    Job {
        title: "Teacher",
        shares: &[(TEACH, 0.8), (CARE, 0.2)],
    },
    Job {
        title: "Lawyer",
        shares: &[(TEACH, 0.6), (WORDS, 0.2), (PUBLIC, 0.2)],
    },
    Job {
        title: "Judge",
        shares: &[(TEACH, 0.6), (PUBLIC, 0.4)],
    },
    Job {
        title: "Professor",
        shares: &[(TEACH, 0.6), (SCIENCE, 0.4)],
    },
    Job {
        title: "Politician",
        shares: &[(PUBLIC, 0.8), (LEAD, 0.2)],
    },
    Job {
        title: "Diplomat",
        shares: &[(PUBLIC, 0.5), (TEACH, 0.3), (TRADE, 0.2)],
    },
    Job {
        title: "Civil servant",
        shares: &[(PUBLIC, 0.7), (TEACH, 0.3)],
    },
    Job {
        title: "Campaigner",
        shares: &[(PUBLIC, 0.6), (WORDS, 0.2), (CARE, 0.2)],
    },
    Job {
        title: "Athlete",
        shares: &[(BODY, 1.)],
    },
    Job {
        title: "Military officer",
        shares: &[(BODY, 0.5), (LEAD, 0.3), (PUBLIC, 0.2)],
    },
    Job {
        title: "Firefighter",
        shares: &[(BODY, 0.6), (CARE, 0.4)],
    },
    Job {
        title: "Personal trainer",
        shares: &[(BODY, 0.6), (HEALTH, 0.2), (TEACH, 0.2)],
    },
    Job {
        title: "Chef",
        shares: &[(CARE, 0.6), (ARTS, 0.4)],
    },
    Job {
        title: "Hotelier",
        shares: &[(CARE, 0.6), (LEAD, 0.2), (TRADE, 0.2)],
    },
    Job {
        title: "Childcare worker",
        shares: &[(CARE, 0.8), (TEACH, 0.2)],
    },
    Job {
        title: "Builder",
        shares: &[(BUILD, 0.8), (BODY, 0.2)],
    },
    Job {
        title: "Property developer",
        shares: &[(BUILD, 0.6), (MONEY, 0.4)],
    },
    Job {
        title: "Farmer",
        shares: &[(BUILD, 0.7), (CARE, 0.3)],
    },
    Job {
        title: "Craftsperson",
        shares: &[(BUILD, 0.6), (ARTS, 0.4)],
    },
    Job {
        title: "Yoga teacher",
        shares: &[(SPIRIT, 0.5), (BODY, 0.3), (TEACH, 0.2)],
    },
    Job {
        title: "Healer",
        shares: &[(SPIRIT, 0.6), (HEALTH, 0.4)],
    },
    Job {
        title: "Astrologer",
        shares: &[(SPIRIT, 0.6), (MIND, 0.2), (WORDS, 0.2)],
    },
    Job {
        title: "Minister",
        shares: &[(SPIRIT, 0.7), (TEACH, 0.3)],
    },
    Job {
        title: "Salesperson",
        shares: &[(TRADE, 0.8), (WORDS, 0.2)],
    },
    Job {
        title: "Merchant",
        shares: &[(TRADE, 0.7), (MONEY, 0.3)],
    },
    Job {
        title: "Buyer",
        shares: &[(TRADE, 0.6), (ARTS, 0.4)],
    },
    Job {
        title: "Travel agent",
        shares: &[(TRADE, 0.7), (CARE, 0.3)],
    },
    Job {
        title: "Event planner",
        shares: &[(CARE, 0.4), (STAGE, 0.3), (TRADE, 0.3)],
    },
];

/// How many careers a reading rates, and how many of them may come from
/// one field, so the list is varied.
const CAREERS: usize = 12;
const PER_FIELD: usize = 3;

// ── The tally ───────────────────────────────────────────────────────────────

/// Every path's points and the placements they came from.
pub(super) struct Tally {
    pub(super) scores: [f64; PATH_COUNT],
    pub(super) reasons: [Vec<(f64, String)>; PATH_COUNT],
}
impl Tally {
    pub(super) fn new() -> Self {
        Self {
            scores: [0.; PATH_COUNT],
            reasons: std::array::from_fn(|_| Vec::new()),
        }
    }
    /// One placement's vote: its weight times its strength, handed to the
    /// paths it points to in their proportions, so every vote is the same
    /// size whatever the number of paths.
    pub(super) fn add(&mut self, weight: f64, strength: f64, shares: Shares, detail: &str) {
        let whole: f64 = shares.iter().map(|&(_, share)| share).sum();
        if whole <= 0. {
            return;
        }
        for &(path, share) in shares {
            let points = weight * strength.clamp(0., 2.) * share / whole;
            self.scores[path] += points;
            self.reasons[path].push((points, detail.to_string()));
        }
    }
}

/// Ptolemy's rulers of action, read on Mercury, Venus and Mars: the one in
/// the 10th house nearest the Midheaven, and the one that rose before the
/// Sun nearest to it, out of its rays.
fn action(sky: &Sky) -> Option<(Vec<usize>, Shares, &'static str)> {
    const ACTORS: [usize; 3] = [MERCURY, VENUS, MARS];
    let top = sky.midheaven().and_then(|mc| {
        ACTORS
            .into_iter()
            .filter(|&p| sky.house(p) == Some(10))
            .min_by(|&a, &b| eph::norm(sky.lon[a] - mc).total_cmp(&eph::norm(sky.lon[b] - mc)))
    });
    let morning = ACTORS
        .into_iter()
        .filter_map(|p| {
            let ahead = eph::norm(sky.lon[SUN] - sky.lon[p]);
            (15.0..180.).contains(&ahead).then_some((p, ahead))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p);
    let mut rulers: Vec<usize> = top.into_iter().chain(morning).collect();
    rulers.sort_unstable();
    rulers.dedup();
    let (shares, what): (Shares, &str) = match rulers.as_slice() {
        [MERCURY] => (
            &[(WORDS, 1.), (TRADE, 1.), (MONEY, 0.6), (TEACH, 0.5)],
            "writing, numbers, teaching and business",
        ),
        [VENUS] => (
            &[(ARTS, 1.), (CARE, 0.6), (TRADE, 0.4)],
            "beauty, colours, flavours and adornment",
        ),
        [MARS] => (
            &[(BUILD, 0.8), (TECH, 0.8), (BODY, 0.8)],
            "fire, metal, tools and building",
        ),
        [MERCURY, VENUS] => (
            &[(STAGE, 1.), (ARTS, 1.), (WORDS, 0.5)],
            "the arts of the Muses, music, poetry, theatre and painting",
        ),
        [MERCURY, MARS] => (
            &[(HEALTH, 1.), (BODY, 0.6), (TECH, 0.6), (ARTS, 0.5)],
            "surgery, sculpture, making and sport",
        ),
        [VENUS, MARS] => (
            &[(HEALTH, 0.8), (ARTS, 0.6), (BUILD, 0.6), (CARE, 0.4)],
            "remedies, precious metals, dyes and the land",
        ),
        _ => return None,
    };
    Some((rulers, shares, what))
}

/// How close a planet is to the Ascendant or the Midheaven, within 8°
/// either side: a planet on an angle leads the chart. Its word, and how
/// close, from half at 8° to whole when exact.
pub(super) fn on_angle(sky: &Sky, planet: usize) -> Option<(&'static str, f64)> {
    let (asc, mc) = (sky.ascendant()?, sky.midheaven()?);
    [(asc, "rising"), (mc, "at the top of the sky")]
        .into_iter()
        .filter_map(|(angle, word)| {
            let off = eph::wrap(sky.lon[planet] - angle).abs();
            (off <= 8.).then(|| (word, 0.5 + 0.5 * (1. - off / 8.)))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The element most of the chart is in, when it leads clearly, and how
/// clearly.
fn leading_element(sky: &Sky) -> Option<(usize, f64)> {
    let shares = elements(sky);
    let (element, &share) = shares
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    (share >= 0.4).then(|| (element, ((share - 0.25) / 0.35).clamp(0., 1.)))
}

pub(super) fn tally(sky: &Sky) -> Tally {
    let mut t = Tally::new();
    if let Some(mc) = sky.midheaven() {
        let sign = sign_of(mc);
        t.add(
            3.,
            1.,
            SIGN_PATHS[sign],
            &format!(
                "Your Midheaven, the peak of your chart, in {}.",
                SIGNS[sign]
            ),
        );
        for (planet, &shares) in PLANET_PATHS.iter().enumerate() {
            if sky.house(planet) == Some(10) {
                let near = eph::wrap(sky.lon[planet] - mc).abs() <= 8.;
                t.add(
                    3.,
                    power(sky, planet) * if near { 1.15 } else { 1. },
                    shares,
                    &format!("{}, in your 10th house of career.", placed(sky, planet)),
                );
            }
        }
        // Close aspects to the Midheaven, other than the conjunction.
        for (planet, &shares) in PLANET_PATHS.iter().enumerate() {
            if let Some((_, word, angle, orb, _)) = aspect(sky.lon[planet], mc)
                && angle > 0.
                && orb <= 4.
            {
                t.add(
                    1.5,
                    power(sky, planet) * (0.5 + 0.5 * (1. - orb / 4.)),
                    shares,
                    &format!(
                        "{} {word} your Midheaven, {} from exact.",
                        placed(sky, planet),
                        super::degrees(orb)
                    ),
                );
            }
        }
    }
    if let Some(ruler) = sky.ruler(10)
        && let Some(house) = sky.house(ruler)
    {
        let detail = format!(
            "{} rules your Midheaven and stands in {} in your {} house.",
            named(ruler, true),
            SIGNS[sky.sign(ruler)],
            ordinal(house)
        );
        t.add(3., power(sky, ruler), PLANET_PATHS[ruler], &detail);
        t.add(1.5, power(sky, ruler), HOUSE_PATHS[house - 1], &detail);
    }
    if let Some((rulers, shares, what)) = action(sky) {
        let names = rulers
            .iter()
            .map(|&p| named(p, true))
            .collect::<Vec<_>>()
            .join(" and ");
        let rule = if rulers.len() == 1 { "rules" } else { "rule" };
        let strength = rulers.iter().map(|&p| power(sky, p)).sum::<f64>() / rulers.len() as f64;
        t.add(
            2.5,
            strength,
            shares,
            &format!("{names} {rule} your action, by Ptolemy's rule: {what}."),
        );
        let testifies = |witness: usize| {
            rulers
                .iter()
                .any(|&r| aspect(sky.lon[r], sky.lon[witness]).is_some())
        };
        if testifies(JUPITER) {
            t.add(
                1.,
                power(sky, JUPITER),
                &[(TEACH, 0.8), (PUBLIC, 0.8)],
                "Jupiter testifies to your ruler of action, by Ptolemy's rule: law, speech and public office.",
            );
        }
        if testifies(SATURN) {
            t.add(
                1.,
                power(sky, SATURN),
                &[(MONEY, 0.6), (SPIRIT, 0.6)],
                "Saturn testifies to your ruler of action, by Ptolemy's rule: care of what belongs to others, and of the sacred.",
            );
        }
    }
    for (planet, &shares) in PLANET_PATHS.iter().enumerate() {
        // A planet in the 10th near the Midheaven has its vote already.
        if sky.house(planet) == Some(10) {
            continue;
        }
        if let Some((place, closeness)) = on_angle(sky, planet) {
            t.add(
                2.5,
                closeness * power(sky, planet),
                shares,
                &format!(
                    "{} {place} at your birth: a planet on an angle leads the chart.",
                    named(planet, true)
                ),
            );
        }
    }
    // The Sun's house, unless the Sun has its vote there already as a
    // planet of the 10th or the 6th house.
    if let Some(house) = sky.house(SUN).filter(|h| ![6, 10].contains(h)) {
        t.add(
            1.5,
            power(sky, SUN),
            HOUSE_PATHS[house - 1],
            &format!("Your Sun in your {} house.", ordinal(house)),
        );
    }
    for (planet, &shares) in PLANET_PATHS.iter().enumerate() {
        if sky.house(planet) == Some(6) {
            t.add(
                1.,
                power(sky, planet),
                shares,
                &format!("{}, in your 6th house of daily work.", placed(sky, planet)),
            );
        }
    }
    if let Some((element, strength)) = leading_element(sky) {
        t.add(
            1.,
            strength,
            ELEMENT_PATHS[element],
            &format!("Most of your chart in {} signs.", ELEMENTS[element]),
        );
    }
    let sun = sky.sign(SUN);
    t.add(
        1.,
        1.,
        SIGN_PATHS[sun],
        &format!("Your Sun in {}.", SIGNS[sun]),
    );
    for (a, b, shares) in TELLING {
        if let Some(found) = between(sky, a, b, |_| 1.) {
            t.add(1.5, found.strength, shares, &found.detail);
        }
    }
    t
}

// ── The reading ─────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pick {
    id: &'static str,
    title: &'static str,
    /// How much of the chart points here, in words.
    fit: &'static str,
    roles: [&'static str; 4],
    text: &'static str,
    /// The placements behind it, the weightiest first.
    reasons: Vec<String>,
}
/// A career reading, Western or Vedic.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reading {
    lead: String,
    /// How the member works best, from the sign at the top of the chart.
    style: Option<String>,
    /// The three paths that fit best, the best first.
    paths: Vec<Pick>,
    /// Paths close behind the third, worth knowing about.
    close: Vec<&'static str>,
    /// Careers the chart rates highest, the best first.
    careers: Vec<Rated>,
}
/// A career as a reading shows it: its rating from one to five and the
/// placement behind it, never its blend or its points.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rated {
    title: &'static str,
    /// From 1 to 5.
    rating: u8,
    fit: &'static str,
    /// The field it belongs to.
    field: &'static str,
    /// The placement that leads to it.
    why: String,
}

/// A path within this share of the third's points is close behind it.
const CLOSE: f64 = 0.85;

const PICKED: usize = 3;

/// The share of the chart's career signs that point to a path, in words.
fn fit(share: f64) -> &'static str {
    if share >= 0.18 {
        "Very strong fit"
    } else if share >= 0.12 {
        "Strong fit"
    } else if share >= 0.08 {
        "Good fit"
    } else {
        "Light fit"
    }
}

/// A career's rating from the share of the chart pointing to its blend.
fn rating(share: f64) -> u8 {
    match share {
        s if s >= 0.15 => 5,
        s if s >= 0.11 => 4,
        s if s >= 0.08 => 3,
        s if s >= 0.055 => 2,
        _ => 1,
    }
}
fn rating_word(rating: u8) -> &'static str {
    match rating {
        5 => "Excellent fit",
        4 => "Very good fit",
        3 => "Good fit",
        2 => "Fair fit",
        _ => "Light fit",
    }
}

/// The careers a tally rates highest, varied across fields, each with the
/// strongest placement behind its main field.
fn rated(shares: &[f64; PATH_COUNT], top: &[Option<String>; PATH_COUNT]) -> Vec<Rated> {
    let mut scored: Vec<(f64, &Job)> = JOBS
        .iter()
        .map(|job| {
            let share = job
                .shares
                .iter()
                .map(|&(p, part)| part * shares[p])
                .sum::<f64>();
            (share, job)
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut per_field = [0_usize; PATH_COUNT];
    let mut careers = Vec::new();
    for (share, job) in scored {
        let Some(&(field, _)) = job
            .shares
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        else {
            continue;
        };
        if per_field[field] >= PER_FIELD {
            continue;
        }
        let Some(why) = top[field].clone() else {
            continue;
        };
        per_field[field] += 1;
        let rating = rating(share);
        careers.push(Rated {
            title: job.title,
            rating,
            fit: rating_word(rating),
            field: PATHS[field].title,
            why,
        });
        if careers.len() == CAREERS {
            break;
        }
    }
    careers
}

/// The three paths a tally points to most, with the placements behind them.
pub(super) fn picked(tally: Tally, style: Option<String>) -> Reading {
    let Tally {
        scores,
        mut reasons,
    } = tally;
    let whole: f64 = scores.iter().sum();
    let shares: [f64; PATH_COUNT] =
        std::array::from_fn(|i| if whole > 0. { scores[i] / whole } else { 0. });
    let top: [Option<String>; PATH_COUNT] = std::array::from_fn(|i| {
        reasons[i]
            .iter()
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, detail)| detail.clone())
    });
    let careers = rated(&shares, &top);
    let mut ranked: Vec<usize> = (0..PATH_COUNT).collect();
    ranked.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
    let third = ranked.get(PICKED - 1).map_or(0., |&i| scores[i]);
    let close = ranked
        .iter()
        .skip(PICKED)
        .take_while(|&&i| third > 0. && scores[i] >= third * CLOSE)
        .take(3)
        .map(|&i| PATHS[i].title)
        .collect();
    let paths: Vec<Pick> = ranked
        .into_iter()
        .take(PICKED)
        .map(|i| {
            let mut why = std::mem::take(&mut reasons[i]);
            why.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut details: Vec<String> = Vec::new();
            for (_, detail) in why {
                if !details.contains(&detail) {
                    details.push(detail);
                }
            }
            details.truncate(4);
            Pick {
                id: PATHS[i].id,
                title: PATHS[i].title,
                fit: fit(if whole > 0. { scores[i] / whole } else { 0. }),
                roles: PATHS[i].roles,
                text: PATHS[i].text,
                reasons: details,
            }
        })
        .collect();
    let lower = |i: usize| paths.get(i).map(|p| p.title.to_lowercase());
    let lead = match (lower(0), lower(1), lower(2)) {
        (Some(first), Some(second), Some(third)) => {
            format!("Your chart points most to {first}, then to {second} and to {third}.")
        }
        _ => "Your chart points to no path clearly.".into(),
    };
    Reading {
        lead,
        style,
        paths,
        close,
        careers,
    }
}

pub(super) fn read(sky: &Sky) -> Reading {
    let style = sky.midheaven().map(|mc| {
        let sign = sign_of(mc);
        format!("Your Midheaven in {}: {}", SIGNS[sign], STYLES[sign])
    });
    picked(tally(sky), style)
}
