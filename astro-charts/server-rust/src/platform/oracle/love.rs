//! Love, by Western astrology: how strongly a birth chart leans toward a
//! lasting relationship or marriage, from the signs the literature reads for
//! it, each counted by how strong the literature holds it to be and how
//! strong it is in this chart. For a chart that leans away from one, a second
//! weighing decides between the sigma wolf, who carries the signs of people
//! content alone, and the lone wolf, who does not.
//!
//! The signs come from the classical rules (Ptolemy, Tetrabiblos IV.5: Venus
//! with Saturn makes "pleasant and firm unions", and with the Moon under the
//! Sun's rays in aspect with Saturn "they do not marry at all"; the ruler of
//! the 7th house and its condition) and from modern astrologers (Venus,
//! Jupiter, Saturn or Pluto in the 7th house binding, Uranus there loving
//! freedom, Libra seldom happy single, the Sun with Venus needing a partner,
//! the Moon with Saturn lonely).
use super::{
    Found, Hit, JUPITER, Kind, MARS, MERCURY, MOON, NEPTUNE, PLUTO, RULERS, Rule, SATURN, SUN,
    Shown, Sky, URANUS, VENUS, aspect, balance, best, between, degrees, elements, hits, in_house,
    named, ordinal, placed, power, sign_of, sum,
};
use crate::ephemeris::{self as eph, PLANETS, SIGNS};
use serde::Serialize;

/// The exaltation of each planet, as a sign, where it has one: the Sun in
/// Aries, the Moon in Taurus, Mercury in Virgo, Venus in Pisces, Mars in
/// Capricorn, Jupiter in Cancer, Saturn in Libra.
const EXALTED: [Option<usize>; 10] = [
    Some(0),
    Some(1),
    Some(5),
    Some(11),
    Some(9),
    Some(3),
    Some(6),
    None,
    None,
    None,
];
const LIBRA: usize = 6;
const SAGITTARIUS: usize = 8;
const AQUARIUS: usize = 10;

/// Several placements in a sentence: "Sun and Venus in Libra".
fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
fn strong(sky: &Sky, planet: usize) -> bool {
    let sign = sky.sign(planet);
    RULERS[sign] == planet || EXALTED[planet] == Some(sign)
}
/// How many of the Sun, the Moon, Venus and the Ascendant stand in these
/// signs, as a sentence.
fn in_signs(sky: &Sky, signs: &[usize]) -> Option<(usize, String)> {
    let mut names: Vec<String> = [SUN, MOON, VENUS]
        .into_iter()
        .filter(|&p| signs.contains(&sky.sign(p)))
        .map(|p| format!("{} in {}", named(p, false), SIGNS[sky.sign(p)]))
        .collect();
    if let Some(asc) = sky.ascendant()
        && signs.contains(&sign_of(asc))
    {
        names.push(format!("your Ascendant in {}", SIGNS[sign_of(asc)]));
    }
    (!names.is_empty()).then(|| (names.len(), list(&names)))
}
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

// ── What is looked for ──────────────────────────────────────────────────────

fn venus_home(sky: &Sky) -> Option<Found> {
    let strength = power(sky, VENUS);
    (strength >= 1.2).then(|| Found {
        strength,
        detail: format!(
            "{}, strong by sign, house and condition.",
            placed(sky, VENUS)
        ),
    })
}
fn venus_weak(sky: &Sky) -> Option<Found> {
    let strength = power(sky, VENUS);
    (strength <= 0.75).then(|| Found {
        strength: 1.5 - strength,
        detail: format!("{}, weak by sign, house or condition.", placed(sky, VENUS)),
    })
}

fn venus_jupiter(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, JUPITER, |k| match k {
        Kind::Conjunction | Kind::Trine => 1.,
        Kind::Sextile => 0.9,
        Kind::Opposition => 0.4,
        Kind::Square => 0.3,
    })
}

fn venus_saturn_bond(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, SATURN, |k| match k {
        Kind::Trine => 1.,
        Kind::Sextile => 0.9,
        // Together but sometimes lonely: the conjunction is the harder one.
        Kind::Conjunction => 0.6,
        Kind::Square | Kind::Opposition => 0.,
    })
}

fn venus_saturn_tense(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, SATURN, |k| match k {
        Kind::Square | Kind::Opposition => 1.,
        _ => 0.,
    })
}
fn jupiter_seventh(sky: &Sky) -> Option<Found> {
    in_house(sky, JUPITER, &[7])
}
fn venus_seventh(sky: &Sky) -> Option<Found> {
    in_house(sky, VENUS, &[7])
}
fn saturn_seventh(sky: &Sky) -> Option<Found> {
    in_house(sky, SATURN, &[7])
}
fn pluto_seventh(sky: &Sky) -> Option<Found> {
    in_house(sky, PLUTO, &[7])
}
fn uranus_seventh(sky: &Sky) -> Option<Found> {
    in_house(sky, URANUS, &[7])
}
fn neptune_seventh(sky: &Sky) -> Option<Found> {
    in_house(sky, NEPTUNE, &[7])
}
fn sun_venus(sky: &Sky) -> Option<Found> {
    between(sky, SUN, VENUS, |k| {
        if k == Kind::Conjunction { 1. } else { 0. }
    })
}
fn sun_in_harmony(sky: &Sky) -> Option<Found> {
    best([MARS, JUPITER].into_iter().filter_map(|p| {
        between(sky, SUN, p, |k| match k {
            Kind::Trine => 1.,
            Kind::Sextile => 0.9,
            _ => 0.,
        })
    }))
}
/// Two planets in trine or sextile, or also conjunct at this share.
fn soft(sky: &Sky, a: usize, b: usize, conjunction: f64) -> Option<Found> {
    let weigh: fn(Kind) -> f64 = match conjunction {
        c if c >= 0.8 => |k| match k {
            Kind::Trine => 1.,
            Kind::Sextile => 0.9,
            Kind::Conjunction => 0.8,
            _ => 0.,
        },
        _ => |k| match k {
            Kind::Trine => 1.,
            Kind::Sextile => 0.9,
            _ => 0.,
        },
    };
    between(sky, a, b, weigh)
}
fn sun_moon(sky: &Sky) -> Option<Found> {
    soft(sky, SUN, MOON, 0.)
}
fn moon_saturn_steady(sky: &Sky) -> Option<Found> {
    soft(sky, MOON, SATURN, 0.)
}
fn moon_jupiter(sky: &Sky) -> Option<Found> {
    soft(sky, MOON, JUPITER, 0.8)
}
fn moon_mercury(sky: &Sky) -> Option<Found> {
    soft(sky, MOON, MERCURY, 0.)
}
/// Mercury with Venus: only the conjunction and the sextile can happen in
/// one chart.
fn mercury_venus(sky: &Sky) -> Option<Found> {
    between(sky, MERCURY, VENUS, |k| match k {
        Kind::Conjunction | Kind::Sextile => 1.,
        _ => 0.,
    })
}
fn venus_mars(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, MARS, |k| match k {
        Kind::Sextile => 1.,
        Kind::Trine => 0.9,
        _ => 0.,
    })
}

fn moon_venus(sky: &Sky) -> Option<Found> {
    between(sky, MOON, VENUS, |k| match k {
        Kind::Trine => 1.,
        Kind::Sextile => 0.9,
        Kind::Conjunction => 0.8,
        _ => 0.,
    })
}

fn libra(sky: &Sky) -> Option<Found> {
    let (count, names) = in_signs(sky, &[LIBRA])?;
    Some(Found {
        strength: if count > 1 { 1. } else { 0.7 },
        detail: format!("{}.", capital(&names)),
    })
}
fn seventh_ruler_strong(sky: &Sky) -> Option<Found> {
    let ruler = sky.ruler(7)?;
    let house = sky.house(ruler)?;
    let angular = [1, 4, 7, 10].contains(&house);
    let dignified = strong(sky, ruler);
    let strength = match (angular, dignified) {
        (true, true) => 1.,
        (true, false) | (false, true) => 0.85,
        (false, false) => return None,
    } * power(sky, ruler);
    Some(Found {
        strength,
        detail: format!(
            "{}, the ruler of your 7th house, in your {} house.",
            placed(sky, ruler),
            ordinal(house)
        ),
    })
}
fn seventh_ruler_hidden(sky: &Sky) -> Option<Found> {
    let ruler = sky.ruler(7)?;
    let house = sky.house(ruler)?;
    [6, 8, 12].contains(&house).then(|| Found {
        strength: 1.,
        detail: format!(
            "{}, the ruler of your 7th house, in your {} house.",
            placed(sky, ruler),
            ordinal(house)
        ),
    })
}
/// Two rulers joined: one standing in the other's house, or in a
/// harmonious aspect.
fn joined(sky: &Sky, a: usize, b: usize, of_a: &str, of_b: &str) -> Option<Found> {
    let (one, other) = (sky.ruler(a)?, sky.ruler(b)?);
    if one == other {
        return Some(Found {
            strength: 0.8,
            detail: format!("{} rules both {of_a} and {of_b}.", named(one, true)),
        });
    }
    let names = format!(
        "{} rules {of_a} and {} {of_b}.",
        named(one, true),
        named(other, false)
    );
    best(
        [
            (sky.house(one) == Some(b)).then(|| Found {
                strength: 1.,
                detail: format!(
                    "{}, the ruler of {of_a}, stands in your {} house.",
                    named(one, true),
                    ordinal(b)
                ),
            }),
            (sky.house(other) == Some(a)).then(|| Found {
                strength: 1.,
                detail: format!(
                    "{}, the ruler of {of_b}, stands in your {} house.",
                    named(other, true),
                    ordinal(a)
                ),
            }),
            between(sky, one, other, |k| match k {
                Kind::Conjunction | Kind::Trine => 0.95,
                Kind::Sextile => 0.85,
                _ => 0.,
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
fn rulers_joined(sky: &Sky) -> Option<Found> {
    joined(sky, 1, 7, "your chart", "your 7th house")
}
fn saturn_strong(sky: &Sky) -> Option<Found> {
    let angle = sky
        .house(SATURN)
        .filter(|h| [1, 4, 10].contains(h))
        .map(|house| Found {
            strength: 0.9,
            detail: format!("{}, in your {} house.", placed(sky, SATURN), ordinal(house)),
        });
    let lights = [SUN, MOON].into_iter().filter_map(|p| {
        between(
            sky,
            p,
            SATURN,
            |k| {
                if k == Kind::Conjunction { 1. } else { 0. }
            },
        )
    });
    let rising = sky.ascendant().and_then(|asc| {
        let off = eph::wrap(asc - sky.lon[SATURN]).abs();
        (off <= 8.).then(|| Found {
            strength: 0.55 + 0.45 * (1. - off / 8.),
            detail: format!(
                "{} on your Ascendant, {} from exact.",
                placed(sky, SATURN),
                degrees(off)
            ),
        })
    });
    best(angle.into_iter().chain(lights).chain(rising))
}
/// Uranus prominent: in the 1st or 10th house, or on the Ascendant.
fn uranus_strong(sky: &Sky) -> Option<Found> {
    let angle = sky
        .house(URANUS)
        .filter(|h| [1, 10].contains(h))
        .map(|house| Found {
            strength: 0.9 * power(sky, URANUS),
            detail: format!("{}, in your {} house.", placed(sky, URANUS), ordinal(house)),
        });
    let rising = sky.ascendant().and_then(|asc| {
        let off = eph::wrap(asc - sky.lon[URANUS]).abs();
        (off <= 8.).then(|| Found {
            strength: 0.55 + 0.45 * (1. - off / 8.),
            detail: format!(
                "{} on your Ascendant, {} from exact.",
                placed(sky, URANUS),
                degrees(off)
            ),
        })
    });
    best(angle.into_iter().chain(rising))
}
/// A personal planet with Uranus by trine or sextile: ease with your own
/// freedom. By conjunction: the need for it, with some restlessness.
fn with_uranus(sky: &Sky, planet: usize, soft: bool) -> Option<Found> {
    let weigh: fn(Kind) -> f64 = if soft {
        |k| match k {
            Kind::Trine => 1.,
            Kind::Sextile => 0.9,
            _ => 0.,
        }
    } else {
        |k| if k == Kind::Conjunction { 1. } else { 0. }
    };
    between(sky, planet, URANUS, weigh)
}
fn venus_uranus_soft(sky: &Sky) -> Option<Found> {
    with_uranus(sky, VENUS, true)
}
fn moon_uranus_soft(sky: &Sky) -> Option<Found> {
    with_uranus(sky, MOON, true)
}
fn sun_uranus_trine(sky: &Sky) -> Option<Found> {
    between(sky, SUN, URANUS, |k| if k == Kind::Trine { 1. } else { 0. })
}
fn venus_uranus_conjunct(sky: &Sky) -> Option<Found> {
    with_uranus(sky, VENUS, false)
}
fn moon_uranus_conjunct(sky: &Sky) -> Option<Found> {
    with_uranus(sky, MOON, false)
}
/// Venus square or opposite Uranus: torn between closeness and freedom.
fn venus_uranus_torn(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, URANUS, |k| match k {
        Kind::Square | Kind::Opposition => 1.,
        _ => 0.,
    })
}
/// Venus with Saturn by conjunction, square or opposition: wanting
/// commitment and fearing rejection.
fn venus_saturn_guarded(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, SATURN, |k| match k {
        Kind::Square | Kind::Opposition => 1.,
        Kind::Conjunction => 0.8,
        _ => 0.,
    })
}
/// The Moon in trine or sextile with Jupiter, Venus or Saturn: warmth,
/// enjoyment and steadiness that do not need a partner.
fn warm_heart(sky: &Sky) -> Option<Found> {
    best([JUPITER, VENUS, SATURN].into_iter().filter_map(|p| {
        between(sky, MOON, p, |k| match k {
            Kind::Trine => 1.,
            Kind::Sextile => 0.9,
            _ => 0.,
        })
    }))
}
fn moon_double(sky: &Sky) -> Option<Found> {
    [2, 5, 8, 11].contains(&sky.sign(MOON)).then(|| Found {
        strength: 1.,
        detail: format!("{}.", placed(sky, MOON)),
    })
}
/// Venus with Uranus against a fixed partnership: the conjunction and the
/// tense aspects. The trine and sextile value freedom inside a couple too.
fn venus_uranus(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, URANUS, |k| match k {
        Kind::Square | Kind::Opposition => 1.,
        Kind::Conjunction => 0.8,
        _ => 0.,
    })
}
fn venus_neptune_tense(sky: &Sky) -> Option<Found> {
    between(sky, VENUS, NEPTUNE, |k| match k {
        Kind::Square | Kind::Opposition => 1.,
        Kind::Conjunction => 0.7,
        _ => 0.,
    })
}
fn mars_seventh(sky: &Sky) -> Option<Found> {
    in_house(sky, MARS, &[7])
}
fn moon_saturn(sky: &Sky) -> Option<Found> {
    between(sky, MOON, SATURN, |k| match k {
        Kind::Conjunction | Kind::Square => 1.,
        Kind::Opposition => 0.9,
        _ => 0.,
    })
}
/// Ptolemy: the Moon under the Sun's rays and in aspect with Saturn.
fn no_marriage(sky: &Sky) -> Option<Found> {
    let off = eph::wrap(sky.lon[MOON] - sky.lon[SUN]).abs();
    if off > 15. {
        return None;
    }
    let (_, word, _, orb, close) = aspect(sky.lon[MOON], sky.lon[SATURN])?;
    Some(Found {
        strength: 0.55 + 0.45 * close,
        detail: format!(
            "The Moon {} from the Sun and {word} Saturn, {} from exact.",
            degrees(off),
            degrees(orb)
        ),
    })
}
fn fire_and_air(sky: &Sky) -> Option<Found> {
    let shares = elements(sky);
    let share = shares[0] + shares[2];
    (share >= 0.7).then(|| Found {
        strength: 0.6 + 0.4 * ((share - 0.7) / 0.3).clamp(0., 1.),
        detail: format!(
            "{}% of your chart in fire and air signs.",
            eph::round(share * 100.)
        ),
    })
}
fn free_signs(sky: &Sky) -> Option<Found> {
    let (count, names) = in_signs(sky, &[SAGITTARIUS, AQUARIUS])?;
    Some(Found {
        strength: match count {
            1 => 0.6,
            2 => 0.85,
            _ => 1.,
        },
        detail: format!("{}.", capital(&names)),
    })
}
fn sun_alone(sky: &Sky) -> Option<Found> {
    (MOON..PLANETS.len())
        .all(|p| aspect(sky.lon[SUN], sky.lon[p]).is_none())
        .then(|| Found {
            strength: 1.,
            detail: format!(
                "Your Sun in {} makes no major aspect to another planet.",
                SIGNS[sky.sign(SUN)]
            ),
        })
}
fn venus_retrograde(sky: &Sky) -> Option<Found> {
    sky.retrograde[VENUS].then(|| Found {
        strength: 1. / power(sky, VENUS).max(0.5),
        detail: format!("{}, retrograde.", placed(sky, VENUS)),
    })
}
fn venus_twelfth(sky: &Sky) -> Option<Found> {
    in_house(sky, VENUS, &[12])
}
/// How many of these planets stand in a house, as a sentence.
fn in_house_of(sky: &Sky, planets: &[usize], house: usize) -> Vec<String> {
    planets
        .iter()
        .filter(|&&p| sky.house(p) == Some(house))
        .map(|&p| named(p, false))
        .collect()
}
fn twelfth(sky: &Sky) -> Option<Found> {
    let names = in_house_of(sky, &[SUN, MOON, VENUS], 12);
    (!names.is_empty()).then(|| Found {
        strength: if names.len() > 1 { 1. } else { 0.8 },
        detail: format!("{} in your 12th house.", capital(&list(&names))),
    })
}
fn first_house(sky: &Sky) -> Option<Found> {
    let names = in_house_of(sky, &(SUN..PLANETS.len()).collect::<Vec<_>>(), 1);
    let sun = sky.house(SUN) == Some(1);
    (sun || names.len() >= 3).then(|| Found {
        strength: if sun && names.len() >= 3 { 1. } else { 0.8 },
        detail: format!("{} in your 1st house.", capital(&list(&names))),
    })
}
fn vocation(sky: &Sky) -> Option<Found> {
    let names = in_house_of(sky, &(SUN..PLANETS.len()).collect::<Vec<_>>(), 10);
    let lead = [SUN, SATURN].iter().any(|&p| sky.house(p) == Some(10));
    (lead || names.len() >= 3).then(|| Found {
        strength: if lead && names.len() >= 2 { 1. } else { 0.8 },
        detail: format!("{} in your 10th house.", capital(&list(&names))),
    })
}
fn moon_partnered(sky: &Sky) -> Option<Found> {
    let house = sky.house(MOON) == Some(7);
    let sign = sky.sign(MOON) == LIBRA;
    (house || sign).then(|| Found {
        strength: if house && sign { 1. } else { 0.85 },
        detail: if house {
            format!("{}, in your 7th house.", placed(sky, MOON))
        } else {
            format!("{}.", placed(sky, MOON))
        },
    })
}

// ── The signs ───────────────────────────────────────────────────────────────

/// The signs of a lasting relationship, and those that get in its way.
pub(super) static LOVE: [Rule<Sky>; 37] = [
    Rule {
        id: "venus-jupiter",
        title: "Venus with Jupiter",
        weight: 8.,
        text: "The two planets of good fortune meet. Generosity, goodwill and pleasure in love.",
        find: venus_jupiter,
    },
    Rule {
        id: "jupiter-seventh",
        title: "Jupiter in your house of marriage",
        weight: 10.,
        text: "Jupiter in the 7th house brings a generous partner and a marriage that protects you.",
        find: jupiter_seventh,
    },
    Rule {
        id: "venus-strong",
        title: "Venus strong in your chart",
        weight: 8.,
        text: "Venus, the planet of love, is strong by sign, house and condition. Astrologers read love from Venus first, after the 7th house.",
        find: venus_home,
    },
    Rule {
        id: "venus-saturn",
        title: "Venus and Saturn in harmony",
        weight: 9.,
        text: "Loyalty, realistic love and promises kept. Ptolemy wrote that Venus with Saturn makes pleasant and firm unions, and astrologers read the trine and sextile as the clearest sign of commitment.",
        find: venus_saturn_bond,
    },
    Rule {
        id: "venus-seventh",
        title: "Venus in your house of marriage",
        weight: 8.,
        text: "Venus in the 7th house: partnership comes easily, and people are drawn to you as a partner.",
        find: venus_seventh,
    },
    Rule {
        id: "sun-venus",
        title: "The Sun with Venus",
        weight: 8.,
        text: "Venus sits close to your Sun. You are made for partnership, and love tends to find you.",
        find: sun_venus,
    },
    Rule {
        id: "saturn-seventh",
        title: "Saturn in your house of marriage",
        weight: 7.,
        text: "Saturn in the 7th house: you take commitment seriously. Love may come later, and it is built to last.",
        find: saturn_seventh,
    },
    Rule {
        id: "libra",
        title: "Libra in your chart",
        weight: 7.,
        text: "Libra is the sign of partnership. People with Libra strong in the chart seldom stay single for long.",
        find: libra,
    },
    Rule {
        id: "seventh-ruler-strong",
        title: "Your partner's planet is strong",
        weight: 8.,
        text: "The ruler of your 7th house, the house of marriage, is strong by sign or by house. Traditional astrology reads the partner and the marriage from this planet.",
        find: seventh_ruler_strong,
    },
    Rule {
        id: "rulers-joined",
        title: "You and your partner, joined",
        weight: 7.,
        text: "The ruler of your chart and the ruler of your 7th house are linked. The self and the partner pull together.",
        find: rulers_joined,
    },
    Rule {
        id: "moon-venus",
        title: "The Moon with Venus",
        weight: 7.,
        text: "Your feelings and your way of loving agree: warmth, affection and ease with closeness.",
        find: moon_venus,
    },
    Rule {
        id: "moon-saturn-steady",
        title: "Steady feelings",
        weight: 6.,
        text: "The Moon in trine or sextile with Saturn: calm under stress and dependable habits, the steadiness a shared life needs.",
        find: moon_saturn_steady,
    },
    Rule {
        id: "sun-moon",
        title: "The Sun and Moon agree",
        weight: 5.,
        text: "What you want and what you need pull the same way, so you know what you want from love.",
        find: sun_moon,
    },
    Rule {
        id: "moon-jupiter",
        title: "A generous heart",
        weight: 4.,
        text: "The Moon with Jupiter: warmth, humour and forgiveness on ordinary days.",
        find: moon_jupiter,
    },
    Rule {
        id: "moon-mercury",
        title: "Feelings put into words",
        weight: 3.,
        text: "The Moon with Mercury: you can talk about what you feel, so problems get talked through.",
        find: moon_mercury,
    },
    Rule {
        id: "mercury-venus",
        title: "Kind words",
        weight: 3.,
        text: "Mercury with Venus: tact and courtesy, and an easy way to agree.",
        find: mercury_venus,
    },
    Rule {
        id: "venus-mars",
        title: "Warmth and attraction",
        weight: 3.,
        text: "Venus in sextile or trine with Mars: attraction turns easily into affection.",
        find: venus_mars,
    },
    Rule {
        id: "sun-harmony",
        title: "A Sun in harmony",
        weight: 4.,
        text: "Your Sun flows with Mars or Jupiter. Astrologers read soft aspects to the Sun as good for relationships.",
        find: sun_in_harmony,
    },
    Rule {
        id: "saturn-strong",
        title: "A lot of Saturn",
        weight: 5.,
        text: "Saturn is prominent in your chart. Astrologers say people with a lot of Saturn are the most likely to marry or keep a long partnership.",
        find: saturn_strong,
    },
    Rule {
        id: "pluto-seventh",
        title: "Pluto in your house of marriage",
        weight: 4.,
        text: "Pluto in the 7th house: deep, all or nothing bonds. Astrologers count it with Jupiter and Saturn there as a placement that binds.",
        find: pluto_seventh,
    },
    Rule {
        id: "uranus-seventh",
        title: "Uranus in your house of marriage",
        weight: -10.,
        text: "Uranus in the 7th house: you need freedom inside any couple, and astrologers say people with it often enjoy being unattached.",
        find: uranus_seventh,
    },
    Rule {
        id: "venus-uranus",
        title: "Venus with Uranus",
        weight: -8.,
        text: "Venus with Uranus by conjunction, square or opposition: love that starts suddenly and wants space. Exciting, and hard to settle.",
        find: venus_uranus,
    },
    Rule {
        id: "no-marriage",
        title: "Ptolemy's sign against marriage",
        weight: -8.,
        text: "Ptolemy wrote that with the Moon under the Sun's rays and in aspect with Saturn they do not marry at all. Read today, marriage is not a given for you.",
        find: no_marriage,
    },
    Rule {
        id: "mars-seventh",
        title: "Mars in your house of marriage",
        weight: -6.,
        text: "Mars in the 7th house: passion, and quarrels in partnership.",
        find: mars_seventh,
    },
    Rule {
        id: "seventh-ruler-hidden",
        title: "Your partner's planet is hidden",
        weight: -6.,
        text: "The ruler of your 7th house falls in the 6th, 8th or 12th house, the hidden houses of tradition: love that comes late or through trials.",
        find: seventh_ruler_hidden,
    },
    Rule {
        id: "venus-saturn-tense",
        title: "Venus against Saturn",
        weight: -5.,
        text: "Venus in tension with Saturn: a fear of rejection that can delay love. Once past it, the loyalty runs deep.",
        find: venus_saturn_tense,
    },
    Rule {
        id: "venus-neptune",
        title: "Venus in a fog",
        weight: -5.,
        text: "Venus with Neptune: you fall for an ideal, and real people can disappoint it.",
        find: venus_neptune_tense,
    },
    Rule {
        id: "moon-saturn",
        title: "The Moon with Saturn",
        weight: -5.,
        text: "Feelings held back. You may hide what you need, and love takes time to feel safe.",
        find: moon_saturn,
    },
    Rule {
        id: "neptune-seventh",
        title: "Neptune in your house of marriage",
        weight: -5.,
        text: "Neptune in the 7th house: you see partners as you wish them to be. Love asks you to see clearly.",
        find: neptune_seventh,
    },
    Rule {
        id: "uranus-strong",
        title: "A lot of Uranus",
        weight: -5.,
        text: "Uranus, the planet of freedom, is strong in your chart. Astrologers say people with a dominant Uranus enjoy being single more than most.",
        find: uranus_strong,
    },
    Rule {
        id: "free-signs",
        title: "Signs of freedom",
        weight: -5.,
        text: "Sagittarius and Aquarius, the signs that value freedom most, are strong in your chart.",
        find: free_signs,
    },
    Rule {
        id: "sun-alone",
        title: "A Sun that stands alone",
        weight: -5.,
        text: "Your Sun makes no major aspect to another planet. Astrologers read it as someone who may prefer being single.",
        find: sun_alone,
    },
    Rule {
        id: "fire-air",
        title: "Fire and air",
        weight: -4.,
        text: "Most of your chart is in fire and air signs. You need space and freedom, and a partner who gives it.",
        find: fire_and_air,
    },
    Rule {
        id: "venus-twelfth",
        title: "Venus in the 12th house",
        weight: -4.,
        text: "Venus hidden in the 12th house: love kept private, and a pull toward people who are not free.",
        find: venus_twelfth,
    },
    Rule {
        id: "venus-weak",
        title: "Venus weak in your chart",
        weight: -5.,
        text: "Venus is weak by sign, house or condition: love asks for more care and patience.",
        find: venus_weak,
    },
    Rule {
        id: "venus-retrograde",
        title: "Venus retrograde",
        weight: -3.,
        text: "Venus was retrograde when you were born: love turned inward, slow to show, and often unusual.",
        find: venus_retrograde,
    },
    Rule {
        id: "moon-double",
        title: "The Moon in a double sign",
        weight: -3.,
        text: "Ptolemy wrote that the Moon in a double sign, Gemini, Virgo, Sagittarius or Pisces, brings more than one marriage.",
        find: moon_double,
    },
];

/// The signs of contentment alone, and the signs of loneliness.
pub(super) static ALONE: [Rule<Sky>; 21] = [
    Rule {
        id: "venus-uranus-soft",
        title: "Free in love",
        weight: 8.,
        text: "Venus in trine or sextile with Uranus: freedom in affection, friends and room to stay yourself. The clearest sign of ease with romantic independence.",
        find: venus_uranus_soft,
    },
    Rule {
        id: "uranus-seventh",
        title: "Uranus in your house of marriage",
        weight: 7.,
        text: "Freedom matters more to you than belonging. Astrologers say people with Uranus here often enjoy being single.",
        find: uranus_seventh,
    },
    Rule {
        id: "moon-uranus-soft",
        title: "At home in your own way",
        weight: 7.,
        text: "The Moon in trine or sextile with Uranus: ease with an unusual life, free of the roles others expect.",
        find: moon_uranus_soft,
    },
    Rule {
        id: "sun-uranus-trine",
        title: "Your own path",
        weight: 6.,
        text: "The Sun in trine with Uranus: confidence in being different, and in choosing your own life whatever others expect.",
        find: sun_uranus_trine,
    },
    Rule {
        id: "venus-uranus-conjunct",
        title: "Love on your own terms",
        weight: 4.,
        text: "Venus with Uranus: a strong need for freedom and truth in love, with some restlessness.",
        find: venus_uranus_conjunct,
    },
    Rule {
        id: "uranus-strong",
        title: "A lot of Uranus",
        weight: 5.,
        text: "Uranus on an angle of your chart: independence is your nature, and time alone feels like freedom.",
        find: uranus_strong,
    },
    Rule {
        id: "free-signs",
        title: "Signs of freedom",
        weight: 5.,
        text: "Sagittarius and Aquarius are at ease alone, and they grow through freedom, travel and friends.",
        find: free_signs,
    },
    Rule {
        id: "twelfth",
        title: "The house of solitude",
        weight: 5.,
        text: "The 12th house is the house of solitude. With your Sun, Moon or Venus there, quiet time alone restores you.",
        find: twelfth,
    },
    Rule {
        id: "moon-uranus-conjunct",
        title: "Room of your own",
        weight: 4.,
        text: "The Moon with Uranus: a strong need for personal space and a home life you control.",
        find: moon_uranus_conjunct,
    },
    Rule {
        id: "fire-air",
        title: "Fire and air",
        weight: 4.,
        text: "Fire and air need room. A full life of your own can fulfil you.",
        find: fire_and_air,
    },
    Rule {
        id: "sun-alone",
        title: "A Sun that stands alone",
        weight: 4.,
        text: "A Sun with no aspects shines on its own. Astrologers read it as someone who may prefer being single.",
        find: sun_alone,
    },
    Rule {
        id: "first-house",
        title: "A strong 1st house",
        weight: 4.,
        text: "Your Sun or several planets in the 1st house: you are your own project, and you follow your own lead.",
        find: first_house,
    },
    Rule {
        id: "vocation",
        title: "Work as a calling",
        weight: 4.,
        text: "Your Sun, Saturn or several planets in the 10th house: your work can be the great love of your life.",
        find: vocation,
    },
    Rule {
        id: "warm-heart",
        title: "A warm heart of your own",
        weight: 3.,
        text: "The Moon in harmony with Jupiter, Venus or Saturn: warmth, enjoyment and steadiness that belong to you, with or without a partner.",
        find: warm_heart,
    },
    Rule {
        id: "venus-uranus-torn",
        title: "Torn between closeness and freedom",
        weight: -6.,
        text: "Venus in square or opposition with Uranus: you want connection, then feel hemmed in, and miss people most when apart.",
        find: venus_uranus_torn,
    },
    Rule {
        id: "venus-saturn-guarded",
        title: "Love held back",
        weight: -6.,
        text: "Venus with Saturn by conjunction, square or opposition: a wish for commitment held back by the fear of rejection.",
        find: venus_saturn_guarded,
    },
    Rule {
        id: "libra",
        title: "Libra in your chart",
        weight: -5.,
        text: "Libra is not happy single, astrologers say. Life feels whole with a partner.",
        find: libra,
    },
    Rule {
        id: "sun-venus",
        title: "The Sun with Venus",
        weight: -5.,
        text: "With Venus on your Sun you are seldom happy without a relationship.",
        find: sun_venus,
    },
    Rule {
        id: "moon-saturn",
        title: "The Moon with Saturn",
        weight: -4.,
        text: "Feelings held in. Astrologers read the Moon with Saturn as a tendency to feel alone, even among people.",
        find: moon_saturn,
    },
    Rule {
        id: "moon-partnered",
        title: "A Moon that needs a partner",
        weight: -4.,
        text: "Your Moon in the 7th house or in Libra: you feel most yourself in a couple.",
        find: moon_partnered,
    },
    Rule {
        id: "venus-neptune",
        title: "Venus in a fog",
        weight: -4.,
        text: "A longing for an ideal partner that real life seldom matches.",
        find: venus_neptune_tense,
    },
];

// ── The reading ─────────────────────────────────────────────────────────────

/// Below this score a chart leans away from a fixed partnership: more of
/// its love signs count against a lasting bond than for it.
const WOLF: u32 = 40;
/// From this score it leans clearly toward one.
const PARTNER: u32 = 60;
/// The least contentment alone a sigma wolf carries: one clear sign of it
/// at ordinary strength, or two weaker ones.
const CONTENT: f64 = 6.;
/// Below this many points for and against together, the chart says too
/// little about a lasting bond for a verdict either way.
const EVIDENCE: f64 = 6.;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Verdict {
    /// `partner`, `patient`, `sigma`, `lone`, or `open` when the chart says
    /// little either way.
    pub(super) id: &'static str,
    pub(super) title: &'static str,
    pub(super) text: &'static str,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Alone {
    /// The signs of contentment alone the chart carries.
    content: Vec<Shown>,
    /// The signs of loneliness it carries.
    lonely: Vec<Shown>,
}
/// A love reading, Western or Vedic.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reading {
    score: u32,
    verdict: Verdict,
    /// What helps a lasting bond, the strongest first.
    helps: Vec<Shown>,
    /// What gets in its way, the strongest first.
    hinders: Vec<Shown>,
    alone: Alone,
}

/// What the score says, and below `WOLF`, which wolf: the sigma wolf when
/// the signs of contentment alone come to at least `CONTENT` points and
/// outweigh the signs of loneliness. With fewer than `EVIDENCE` points for
/// and against together, no verdict is drawn.
pub(super) fn verdict(score: u32, evidence: f64, content: f64, lonely: f64) -> Verdict {
    if evidence < EVIDENCE {
        Verdict {
            id: "open",
            title: "Love, your own way",
            text: "Your chart carries few of the classic signs for or against a lasting bond. How love goes is more in your hands than in your chart.",
        }
    } else if score >= PARTNER {
        Verdict {
            id: "partner",
            title: "Made for lasting love",
            text: "Your chart leans clearly toward a stable relationship or marriage. The signs of commitment outweigh the signs of freedom.",
        }
    } else if score >= WOLF {
        Verdict {
            id: "patient",
            title: "Lasting love, in its own time",
            text: "A stable relationship is in your chart, though it asks for patience or some work. What helps and what gets in the way are below.",
        }
    } else if content >= CONTENT && content > lonely {
        Verdict {
            id: "sigma",
            title: "Sigma wolf",
            text: "Your chart leans away from a fixed partnership, and it carries the signs of people who are happiest on their own: freedom, a rich inner life, or work and ideals that fill you. Alone, by choice, can be your best life.",
        }
    } else {
        Verdict {
            id: "lone",
            title: "Lone wolf",
            text: "Your chart leans away from a fixed partnership, and it lacks the signs of people who are content alone. Love can still come, through the signs below that help, if you go out to meet it.",
        }
    }
}

fn show<T>(hits: Vec<Hit<T>>) -> Vec<Shown> {
    hits.into_iter().map(|h| h.shown(None)).collect()
}

/// A love reading from the signs found for and against a lasting bond, and
/// the signs of contentment alone and of loneliness.
pub(super) fn judged<T>(love: Vec<Hit<T>>, alone: Vec<Hit<T>>) -> Reading {
    let (helps, hinders): (Vec<Hit<T>>, Vec<Hit<T>>) =
        love.into_iter().partition(|h| h.points > 0.);
    let (for_, against) = (sum(&helps), -sum(&hinders));
    let score = balance(for_, against);
    let (content, lonely): (Vec<Hit<T>>, Vec<Hit<T>>) =
        alone.into_iter().partition(|h| h.points > 0.);
    Reading {
        score,
        verdict: verdict(score, for_ + against, sum(&content), -sum(&lonely)),
        helps: show(helps),
        hinders: show(hinders),
        alone: Alone {
            content: show(content),
            lonely: show(lonely),
        },
    }
}

/// The balance of a chart's signs of lasting love, from 1 to 99.
#[cfg(test)]
pub(super) fn score(sky: &Sky) -> u32 {
    let (helps, hinders): (Vec<Hit<Sky>>, Vec<Hit<Sky>>) =
        hits(&LOVE, sky).into_iter().partition(|h| h.points > 0.);
    balance(sum(&helps), -sum(&hinders))
}

/// Whether a chart carries more of contentment alone than of loneliness.
#[cfg(test)]
pub(super) fn content_alone(sky: &Sky) -> bool {
    let (content, lonely): (Vec<Hit<Sky>>, Vec<Hit<Sky>>) =
        hits(&ALONE, sky).into_iter().partition(|h| h.points > 0.);
    verdict(0, EVIDENCE, sum(&content), -sum(&lonely)).id == "sigma"
}

pub(super) fn read(sky: &Sky) -> Reading {
    judged(hits(&LOVE, sky), hits(&ALONE, sky))
}
