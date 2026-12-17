//! Wealth, by Western astrology: the aspects and placements the literature
//! calls the signs of great fortunes, found in the tropical chart and counted
//! by how strong the literature holds each to be and how strong it is in this
//! chart.
//!
//! The strongest are the Magi Society's "super success" contacts, Jupiter
//! with Pluto above all and Venus with Pluto after it, counted by
//! conjunction, trine, parallel and contra-parallel (Astrology Really Works!,
//! 1995), and the traditional significators of substance: Jupiter in or
//! ruling the 2nd house (William Lilly), the Lot of Fortune and its ruler (Öner
//! Döşer, Financial Significators in Traditional Astrology), the 2nd house's
//! ruler strong and joined to the houses of career, gains and other people's
//! money (Frank Clifford, Lois Rodden). Weaker ones follow: Jupiter with the
//! Sun, Uranus or Saturn, Mars with Saturn, Neptune's imagination.
//!
//! The famous born with a sign a date alone shows come from
//! `data/wealth-famous.json`, made by the ignored test `famous`.
use super::{
    Found, JUPITER, Kind, MARS, MERCURY, MOON, NEPTUNE, PLUTO, Rule, SATURN, SUN, Shown, Sky,
    URANUS, VENUS, aspect, best, between, degrees, hits, in_house, named, ordinal, parallel,
    placed, power, rising, sign_of, sum,
};
use crate::ephemeris::{self as eph, SIGNS};
use serde::Serialize;
use std::{collections::BTreeMap, sync::LazyLock};

// ── What is looked for ──────────────────────────────────────────────────────

/// An aspect, or a parallel in declination, whichever is stronger.
fn contact(sky: &Sky, a: usize, b: usize, weigh: fn(Kind) -> f64) -> Option<Found> {
    best(
        between(sky, a, b, weigh)
            .into_iter()
            .chain(parallel(sky, a, b)),
    )
}
/// Two house rulers joined: one standing in the other's house, or in aspect.
fn rulers_joined(sky: &Sky, a: usize, b: usize) -> Option<Found> {
    let (one, other) = (sky.ruler(a)?, sky.ruler(b)?);
    if one == other {
        return Some(Found {
            strength: 0.9 * power(sky, one),
            detail: format!(
                "{} rules both your {} and {} houses.",
                named(one, true),
                ordinal(a),
                ordinal(b)
            ),
        });
    }
    let names = format!(
        "{} rules your {} house and {} your {}.",
        named(one, true),
        ordinal(a),
        named(other, false),
        ordinal(b)
    );
    best(
        [
            (sky.house(one) == Some(b)).then(|| Found {
                strength: power(sky, one),
                detail: format!(
                    "{}, the ruler of your {} house, stands in your {}.",
                    placed(sky, one),
                    ordinal(a),
                    ordinal(b)
                ),
            }),
            (sky.house(other) == Some(a)).then(|| Found {
                strength: power(sky, other),
                detail: format!(
                    "{}, the ruler of your {} house, stands in your {}.",
                    placed(sky, other),
                    ordinal(b),
                    ordinal(a)
                ),
            }),
            between(sky, one, other, |k| match k {
                Kind::Conjunction | Kind::Trine => 0.95,
                Kind::Sextile => 0.85,
                Kind::Square | Kind::Opposition => 0.65,
            })
            .map(|found| Found {
                detail: format!("{names} {}", found.detail),
                ..found
            }),
        ]
        .into_iter()
        .flatten(),
    )
}

fn jupiter_pluto(sky: &Sky) -> Option<Found> {
    contact(sky, JUPITER, PLUTO, |k| match k {
        Kind::Conjunction | Kind::Trine => 1.,
        Kind::Opposition => 0.8,
        Kind::Square | Kind::Sextile => 0.7,
    })
}
fn venus_pluto(sky: &Sky) -> Option<Found> {
    contact(sky, VENUS, PLUTO, |k| match k {
        Kind::Conjunction | Kind::Trine => 1.,
        Kind::Sextile => 0.8,
        Kind::Square | Kind::Opposition => 0.6,
    })
}
fn sun_pluto(sky: &Sky) -> Option<Found> {
    contact(sky, SUN, PLUTO, |k| match k {
        Kind::Conjunction | Kind::Trine => 1.,
        Kind::Sextile => 0.8,
        Kind::Square | Kind::Opposition => 0.7,
    })
}
/// Lilly: Jupiter in the 2nd house, or ruling it, gives substance.
fn jupiter_second(sky: &Sky) -> Option<Found> {
    if let Some(found) = in_house(sky, JUPITER, &[2]) {
        return Some(found);
    }
    let house = sky.house(JUPITER)?;
    (sky.ruler(2)? == JUPITER).then(|| Found {
        strength: 0.75 * power(sky, JUPITER),
        detail: format!(
            "Jupiter rules your 2nd house, from {} in your {} house.",
            SIGNS[sky.sign(JUPITER)],
            ordinal(house)
        ),
    })
}
fn fortune_benefic(sky: &Sky) -> Option<Found> {
    let fortune = sky.fortune()?;
    best(
        [(JUPITER, 1.), (VENUS, 0.85)]
            .into_iter()
            .filter_map(|(planet, counts)| {
                let orb = eph::wrap(fortune - sky.lon[planet]).abs();
                (orb <= 8.).then(|| Found {
                    strength: counts * (0.5 + 0.5 * (1. - orb / 8.)) * power(sky, planet),
                    detail: format!(
                        "Your Lot of Fortune in {}, {} from {}.",
                        SIGNS[sign_of(fortune)],
                        degrees(orb),
                        named(planet, false)
                    ),
                })
            }),
    )
}
/// Döşer: the ruler of the Lot of Fortune, strong by sign or by house.
fn fortune_ruler(sky: &Sky) -> Option<Found> {
    let fortune = sky.fortune()?;
    let ruler = super::RULERS[sign_of(fortune)];
    let strength = power(sky, ruler);
    (strength >= 1.15).then(|| Found {
        strength,
        detail: format!(
            "{} rules your Lot of Fortune and stands strong in {} in your {} house.",
            named(ruler, true),
            SIGNS[sky.sign(ruler)],
            ordinal(sky.house(ruler).unwrap_or(1))
        ),
    })
}
fn pluto_money(sky: &Sky) -> Option<Found> {
    in_house(sky, PLUTO, &[2, 8])
}
fn jupiter_eighth(sky: &Sky) -> Option<Found> {
    in_house(sky, JUPITER, &[8])
}
fn venus_jupiter(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, JUPITER, |k| match k {
        Kind::Conjunction => 1.,
        Kind::Trine => 0.95,
        Kind::Sextile => 0.85,
        Kind::Opposition => 0.6,
        Kind::Square => 0.55,
    })
}
/// The ruler of the 2nd house strong, or in harmony with Jupiter or Venus.
fn second_ruler(sky: &Sky) -> Option<Found> {
    let ruler = sky.ruler(2)?;
    let strength = power(sky, ruler);
    let benefic = [JUPITER, VENUS]
        .into_iter()
        .filter(|&b| b != ruler)
        .find(|&b| {
            aspect(sky.lon[ruler], sky.lon[b])
                .is_some_and(|(k, ..)| matches!(k, Kind::Conjunction | Kind::Trine | Kind::Sextile))
        });
    if strength < 1.15 && benefic.is_none() {
        return None;
    }
    let with = benefic.map_or(String::new(), |b| {
        format!(", in harmony with {}", named(b, false))
    });
    Some(Found {
        strength: strength * if benefic.is_some() { 1.1 } else { 1. },
        detail: format!(
            "{} rules your 2nd house and stands in {} in your {} house{with}.",
            named(ruler, true),
            SIGNS[sky.sign(ruler)],
            ordinal(sky.house(ruler)?)
        ),
    })
}
fn money_career(sky: &Sky) -> Option<Found> {
    rulers_joined(sky, 2, 10)
}
fn money_shared(sky: &Sky) -> Option<Found> {
    rulers_joined(sky, 2, 8)
}
fn money_gains(sky: &Sky) -> Option<Found> {
    rulers_joined(sky, 2, 11)
}
fn venus_money(sky: &Sky) -> Option<Found> {
    in_house(sky, VENUS, &[2, 8])
}
fn jupiter_career(sky: &Sky) -> Option<Found> {
    in_house(sky, JUPITER, &[10, 11])
}
/// Saturn on a money significator: in the 2nd or 8th house, or in harmony
/// with the 2nd house's ruler. Not when Saturn rules the 2nd itself: the
/// strong ruler of money says that already.
fn saturn_money(sky: &Sky) -> Option<Found> {
    if sky.ruler(2) == Some(SATURN) {
        return None;
    }
    in_house(sky, SATURN, &[2, 8]).or_else(|| {
        let ruler = sky.ruler(2).filter(|&r| r != SATURN)?;
        between(sky, SATURN, ruler, |k| match k {
            Kind::Trine | Kind::Conjunction => 1.,
            Kind::Sextile => 0.9,
            _ => 0.,
        })
        .map(|found| Found {
            detail: format!(
                "{} rules your 2nd house. {}",
                named(ruler, true),
                found.detail
            ),
            ..found
        })
    })
}
fn sun_jupiter(sky: &Sky) -> Option<Found> {
    between(sky, SUN, JUPITER, |k| match k {
        Kind::Conjunction => 1.,
        Kind::Trine => 0.95,
        Kind::Sextile => 0.85,
        Kind::Square | Kind::Opposition => 0.65,
    })
}
fn jupiter_uranus(sky: &Sky) -> Option<Found> {
    between(sky, JUPITER, URANUS, |k| match k {
        Kind::Conjunction => 1.,
        Kind::Trine => 0.9,
        Kind::Sextile => 0.8,
        Kind::Square | Kind::Opposition => 0.6,
    })
}
fn jupiter_saturn(sky: &Sky) -> Option<Found> {
    between(sky, JUPITER, SATURN, |k| match k {
        Kind::Trine => 1.,
        Kind::Sextile => 0.9,
        Kind::Conjunction => 0.8,
        Kind::Square => 0.7,
        Kind::Opposition => 0.6,
    })
}
fn sun_tenth(sky: &Sky) -> Option<Found> {
    in_house(sky, SUN, &[10])
}
fn mars_saturn(sky: &Sky) -> Option<Found> {
    between(sky, MARS, SATURN, |k| match k {
        Kind::Conjunction => 1.,
        Kind::Trine => 0.9,
        Kind::Sextile | Kind::Square => 0.8,
        Kind::Opposition => 0.7,
    })
}
fn moon_jupiter(sky: &Sky) -> Option<Found> {
    between(sky, MOON, JUPITER, |k| match k {
        Kind::Conjunction | Kind::Trine => 1.,
        Kind::Sextile => 0.85,
        Kind::Square | Kind::Opposition => 0.65,
    })
}
fn mercury_jupiter(sky: &Sky) -> Option<Found> {
    between(sky, MERCURY, JUPITER, |k| match k {
        Kind::Conjunction => 1.,
        Kind::Trine => 0.95,
        Kind::Sextile => 0.85,
        _ => 0.,
    })
}
fn fortune_house(sky: &Sky) -> Option<Found> {
    let fortune = sky.fortune()?;
    let house = eph::house(fortune, &sky.houses.as_ref()?.cusps);
    let strength = match house {
        2 => 1.,
        10 | 11 => 0.9,
        _ => return None,
    };
    Some(Found {
        strength,
        detail: format!(
            "Your Lot of Fortune in {}, in your {} house.",
            SIGNS[sign_of(fortune)],
            ordinal(house)
        ),
    })
}
/// Neptune in harmony with Jupiter or Venus: the tense contacts are read as
/// money slipping away, so only the soft ones count.
fn neptune_dream(sky: &Sky) -> Option<Found> {
    best([JUPITER, VENUS].into_iter().filter_map(|p| {
        between(sky, p, NEPTUNE, |k| match k {
            Kind::Trine => 1.,
            Kind::Sextile => 0.9,
            Kind::Conjunction => 0.7,
            _ => 0.,
        })
    }))
}
fn neptune_lights(sky: &Sky) -> Option<Found> {
    best([SUN, MOON].into_iter().filter_map(|light| {
        between(sky, light, NEPTUNE, |k| match k {
            Kind::Conjunction | Kind::Trine => 1.,
            Kind::Sextile => 0.85,
            Kind::Square | Kind::Opposition => 0.6,
        })
    }))
}
fn mars_drive(sky: &Sky) -> Option<Found> {
    in_house(sky, MARS, &[2, 10]).or_else(|| {
        (sky.sign(MARS) == 9).then(|| Found {
            strength: 0.8 * power(sky, MARS),
            detail: "Mars in Capricorn.".into(),
        })
    })
}
fn saturn_career(sky: &Sky) -> Option<Found> {
    in_house(sky, SATURN, &[10])
}
fn node_money(sky: &Sky) -> Option<Found> {
    let houses = sky.houses.as_ref()?;
    let node = houses.node?;
    let house = eph::house(node, &houses.cusps);
    [2, 8].contains(&house).then(|| Found {
        strength: 1.,
        detail: format!(
            "Your North Node in {}, in your {} house.",
            SIGNS[sign_of(node)],
            ordinal(house)
        ),
    })
}
fn strong_benefic(sky: &Sky) -> Option<Found> {
    best([VENUS, JUPITER].into_iter().filter_map(|p| {
        let strength = power(sky, p);
        (strength >= 1.2).then(|| Found {
            strength,
            detail: format!("{}, strong by sign and house.", placed(sky, p)),
        })
    }))
}

// ── The signs ───────────────────────────────────────────────────────────────

/// From this weight a sign is one the literature names for great fortunes.
const BILLIONAIRE: f64 = 8.;

pub(super) static SIGNATURES: [Rule<Sky>; 30] = [
    Rule {
        id: "jupiter-pluto",
        title: "Jupiter meets Pluto",
        weight: 12.,
        text: "Jupiter, which makes things grow, meets Pluto, which concentrates power. The Magi Society found it in seven of the eight richest self-made Americans of its day: money that comes with influence and keeps compounding, and big reversals too.",
        find: jupiter_pluto,
    },
    Rule {
        id: "venus-pluto",
        title: "Venus meets Pluto",
        weight: 10.,
        text: "A deep sense of what is valuable and the power to take hold of it. The Magi Society ranks it right behind Jupiter with Pluto among the contacts of great fortunes.",
        find: venus_pluto,
    },
    Rule {
        id: "jupiter-second",
        title: "Jupiter in the house of money",
        weight: 10.,
        text: "Jupiter in your 2nd house, or ruling it. William Lilly wrote that Jupiter there gives substance: money tends to come to you, and to grow once it does.",
        find: jupiter_second,
    },
    Rule {
        id: "fortune-benefic",
        title: "Your Lot of Fortune with a lucky planet",
        weight: 8.,
        text: "The Lot of Fortune, the point of luck in the chart, sits on Jupiter or Venus. Traditional astrology reads it as wealth that comes easily and is enjoyed.",
        find: fortune_benefic,
    },
    Rule {
        id: "pluto-money",
        title: "Pluto in a house of money",
        weight: 8.,
        text: "Pluto in your 2nd or 8th house: an all or nothing bond with money, and the drive to build fortunes on a large scale. In the 8th it works through investors, deals and other people's capital.",
        find: pluto_money,
    },
    Rule {
        id: "jupiter-eighth",
        title: "Jupiter in the house of shared money",
        weight: 8.,
        text: "Jupiter in your 8th house: luck through investors, partners, loans and inheritance.",
        find: jupiter_eighth,
    },
    Rule {
        id: "venus-jupiter",
        title: "Venus with Jupiter",
        weight: 8.,
        text: "The two planets of good fortune touch. Ease with money: what you value finds you, and you know how to enjoy it and make it more.",
        find: venus_jupiter,
    },
    Rule {
        id: "second-ruler",
        title: "A strong ruler of your money",
        weight: 8.,
        text: "The planet that rules your 2nd house is strong, or works with Jupiter or Venus. Traditional astrology reads your money from this planet first.",
        find: second_ruler,
    },
    Rule {
        id: "sun-pluto",
        title: "The Sun meets Pluto",
        weight: 7.,
        text: "A strong will, influence over others and the stamina to rise again after a fall. One of the Magi Society's contacts of great success.",
        find: sun_pluto,
    },
    Rule {
        id: "money-career",
        title: "Money through your career",
        weight: 7.,
        text: "The rulers of your house of money and your house of career are joined. What you earn grows from your work and your name.",
        find: money_career,
    },
    Rule {
        id: "jupiter-uranus",
        title: "Jupiter meets Uranus",
        weight: 6.,
        text: "Sudden chances and unusual success. Astrologers call it the contact of windfalls and breakthroughs.",
        find: jupiter_uranus,
    },
    Rule {
        id: "sun-jupiter",
        title: "Jupiter lifts your Sun",
        weight: 6.,
        text: "Confidence, generosity and a knack for being in the right place. Even the tense contacts count, as a hunger for more that pays once mastered.",
        find: sun_jupiter,
    },
    Rule {
        id: "jupiter-saturn",
        title: "Jupiter and Saturn",
        weight: 6.,
        text: "Growth and structure work together in you: the vision to make it big and the patience to build it. The tense contacts count too, as pressure that drives achievement.",
        find: jupiter_saturn,
    },
    Rule {
        id: "money-shared",
        title: "Your money and other people's",
        weight: 6.,
        text: "The rulers of your 2nd and 8th houses are joined: your own money grows through partners, investors, loans or inheritance.",
        find: money_shared,
    },
    Rule {
        id: "money-gains",
        title: "Earnings and gains linked",
        weight: 6.,
        text: "The rulers of your house of money and your house of gains are joined. What you earn and what comes to you through your networks feed each other.",
        find: money_gains,
    },
    Rule {
        id: "fortune-ruler",
        title: "A strong ruler of your Fortune",
        weight: 6.,
        text: "The planet that rules your Lot of Fortune is strong. Traditional astrology reads it as luck that lasts and can be used.",
        find: fortune_ruler,
    },
    Rule {
        id: "venus-money",
        title: "Venus in a house of money",
        weight: 6.,
        text: "Venus in your 2nd or 8th house: you attract resources and the people who bring them, and you spend with taste.",
        find: venus_money,
    },
    Rule {
        id: "jupiter-career",
        title: "Jupiter at the top of the chart",
        weight: 6.,
        text: "Jupiter in your 10th or 11th house: success in public life and income from your networks.",
        find: jupiter_career,
    },
    Rule {
        id: "saturn-money",
        title: "Saturn guards your money",
        weight: 5.,
        text: "Saturn on your money, in the 2nd or 8th house or with the ruler of your 2nd. Wealth that is built slowly, kept and made to last.",
        find: saturn_money,
    },
    Rule {
        id: "mars-saturn",
        title: "Mars and Saturn",
        weight: 4.,
        text: "Effort that does not give up. Astrologers find it behind self-made success: drive held to a long aim.",
        find: mars_saturn,
    },
    Rule {
        id: "sun-tenth",
        title: "The Sun at the top",
        weight: 4.,
        text: "Your Sun in the 10th house: you are meant to be seen at work, and leading brings rewards.",
        find: sun_tenth,
    },
    Rule {
        id: "moon-jupiter",
        title: "A sense of plenty",
        weight: 4.,
        text: "Jupiter touches your Moon: an inner sense of abundance, and the goodwill of the public.",
        find: moon_jupiter,
    },
    Rule {
        id: "fortune-house",
        title: "Your Lot of Fortune in a house of gain",
        weight: 4.,
        text: "Your Lot of Fortune falls in your 2nd, 10th or 11th house: luck that shows up as income, through work or through friends.",
        find: fortune_house,
    },
    Rule {
        id: "mercury-jupiter",
        title: "A head for business",
        weight: 3.,
        text: "Mercury works with Jupiter: ideas that sell, deals that grow and a gift for the big picture.",
        find: mercury_jupiter,
    },
    Rule {
        id: "neptune-dream",
        title: "Imagination that pays",
        weight: 3.,
        text: "Neptune in harmony with Jupiter or Venus: faith and imagination that draw opportunities to you.",
        find: neptune_dream,
    },
    Rule {
        id: "neptune-lights",
        title: "A dream people buy into",
        weight: 3.,
        text: "Neptune touches your Sun or Moon: a feel for what the crowd dreams of, behind fortunes made in media, design and brands.",
        find: neptune_lights,
    },
    Rule {
        id: "mars-drive",
        title: "Drive aimed at money",
        weight: 3.,
        text: "Mars in your 2nd or 10th house, or in Capricorn, where it is strongest: you work hard for money and compete well for it.",
        find: mars_drive,
    },
    Rule {
        id: "saturn-career",
        title: "Saturn at the top",
        weight: 3.,
        text: "Saturn in your 10th house: success that comes slowly, through discipline, and stays.",
        find: saturn_career,
    },
    Rule {
        id: "node-money",
        title: "Growth pointed at money",
        weight: 3.,
        text: "Your North Node falls in your 2nd or 8th house: learning to build and handle money is part of your path.",
        find: node_money,
    },
    Rule {
        id: "strong-benefic",
        title: "A lucky planet at its best",
        weight: 3.,
        text: "Venus or Jupiter strong by sign and house: the planets of good fortune can give fully.",
        find: strong_benefic,
    },
];

/// The signs a date alone shows, so that the famous may be named with them.
pub(super) const DATED: [&str; 11] = [
    "jupiter-pluto",
    "venus-pluto",
    "sun-pluto",
    "venus-jupiter",
    "sun-jupiter",
    "jupiter-uranus",
    "jupiter-saturn",
    "mars-saturn",
    "mercury-jupiter",
    "neptune-dream",
    "strong-benefic",
];

/// Famous people born with each dated sign.
#[expect(
    clippy::expect_used,
    reason = "the list is embedded at compile time and a test reads it"
)]
pub(super) fn famous() -> &'static BTreeMap<String, Vec<String>> {
    static FAMOUS: LazyLock<BTreeMap<String, Vec<String>>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../data/wealth-famous.json"))
            .expect("wealth famous")
    });
    &FAMOUS
}

// ── The reading ─────────────────────────────────────────────────────────────

/// A wealth reading, Western or Vedic: the score, what it means, and the
/// signs found, the strongest first.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reading {
    score: u32,
    label: &'static str,
    lead: String,
    signs: Vec<Shown>,
}

fn label(score: u32) -> &'static str {
    match score {
        80.. => "Rare wealth signatures",
        60..=79 => "Strong wealth signatures",
        40..=59 => "Good wealth signatures",
        20..=39 => "Some wealth signatures",
        _ => "A quiet money chart",
    }
}

/// A wealth reading from the points of its signs: those for wealth first,
/// the strongest first, then those against. The lead names the strongest
/// sign for wealth, never one against it.
pub(super) fn scored(points: f64, good: Vec<Shown>, against: Vec<Shown>, none: &str) -> Reading {
    let score = rising(points, 30.);
    let lead = match good.first() {
        Some(top) => format!("Your strongest wealth sign: {}.", top.title),
        None => none.to_string(),
    };
    Reading {
        score,
        label: label(score),
        lead,
        signs: good.into_iter().chain(against).collect(),
    }
}

/// The total of a chart's wealth signs.
#[cfg(test)]
pub(super) fn total(sky: &Sky) -> f64 {
    sum(&hits(&SIGNATURES, sky))
}

pub(super) fn read(sky: &Sky) -> Reading {
    let found = hits(&SIGNATURES, sky);
    let points = sum(&found);
    let famous = famous();
    let signs = found
        .into_iter()
        .map(|hit| {
            let id = hit.rule.id;
            let tag = if hit.rule.weight >= BILLIONAIRE {
                "Billionaire aspect"
            } else {
                "Wealth aspect"
            };
            let mut shown = hit.shown(Some(tag));
            if DATED.contains(&id) {
                shown.famous = famous.get(id).cloned().unwrap_or_default();
            }
            shown
        })
        .collect();
    scored(
        points,
        signs,
        Vec::new(),
        "Your chart has none of the classic wealth signs. Plenty of fortunes were made without them.",
    )
}

#[cfg(test)]
mod tests;
