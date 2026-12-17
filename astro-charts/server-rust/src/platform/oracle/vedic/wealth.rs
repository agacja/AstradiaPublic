//! Wealth, by Vedic astrology: the yogas of riches and of poverty as P.V.R.
//! Narasimha Rao defines them after Parashara (Vedic Astrology: An Integrated
//! Approach, chapter 11), found in the sidereal chart and counted by how
//! strong the classics hold each to be and how strong it is in this chart:
//! the strength of its planets, how closely they are joined, and their
//! dignity in the divisional charts.
use super::super::{Found, Rule, best, hits, ordinal, sum, wealth};
use super::{DUSTHANAS, JU, KE, KENDRAS, MA, ME, MO, RA, SA, SU, UPACHAYAS, VE, Vedic};
use crate::ephemeris::SIGNS;

/// The lords of two groups of houses joined, the strongest pair.
fn lords_joined(v: &Vedic, ones: &[usize], others: &[usize]) -> Option<Found> {
    best(ones.iter().flat_map(|&a| {
        others.iter().filter_map(move |&b| {
            let (la, lb) = (v.lord(a), v.lord(b));
            if la == lb {
                return Some(Found {
                    strength: 0.9 * v.bala(la),
                    detail: format!(
                        "{} is lord of both your {} and {} houses.",
                        Vedic::named(la, true),
                        ordinal(a),
                        ordinal(b)
                    ),
                });
            }
            v.yoga(la, lb).map(|found| Found {
                detail: format!(
                    "{}, lord of your {}, and {}, lord of your {}: {}",
                    Vedic::named(la, true),
                    ordinal(a),
                    Vedic::named(lb, false),
                    ordinal(b),
                    lower_first(&found.detail)
                ),
                ..found
            })
        })
    }))
}
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if text.starts_with("The ") => first.to_lowercase().chain(chars).collect(),
        _ => text.to_string(),
    }
}

/// Rao §11.9: the 5th and 9th lords give money, with the 2nd and 11th.
fn dhana(v: &Vedic) -> Option<Found> {
    lords_joined(v, &[2, 11], &[5, 9])
}
/// Rao §11.6: the 9th lord in its own or exaltation sign in a kendra, and
/// the lagna's lord strong.
fn lakshmi(v: &Vedic) -> Option<Found> {
    let ninth = v.lord(9);
    let first = v.lord(1);
    (KENDRAS.contains(&v.house(ninth))
        && (v.own(ninth) || v.exalted(ninth))
        && v.bala(first) >= 1.1)
        .then(|| Found {
            strength: (v.bala(ninth) * v.bala(first)).sqrt(),
            detail: format!(
                "{}, lord of your 9th house, strong in {} in your {} house, and {}, lord of your lagna, strong too.",
                Vedic::named(ninth, true),
                SIGNS[v.sign(ninth)],
                ordinal(v.house(ninth)),
                Vedic::named(first, false)
            ),
        })
}
/// Rao §11.6: Jupiter in a kendra from the Moon, a benefic with it or
/// aspecting it, and Jupiter neither debilitated, combust nor in an enemy's
/// sign.
fn gaja_kesari(v: &Vedic) -> Option<Found> {
    let from_moon = v.house_from(JU, MO);
    if !KENDRAS.contains(&from_moon) || v.debilitated(JU) || v.combust(JU) || v.in_enemy_sign(JU) {
        return None;
    }
    let helper = [VE, ME, MO]
        .into_iter()
        .find(|&b| v.sign(b) == v.sign(JU) || v.aspects(b, JU))?;
    Some(Found {
        strength: v.bala(JU),
        detail: format!(
            "{}, in the {} house from your Moon, with {} on it.",
            v.placed(JU),
            ordinal(from_moon),
            Vedic::named(helper, false)
        ),
    })
}
/// Rao §11.9: the Moon, Mercury, Jupiter or Venus exalted in the 2nd house.
fn exalted_second(v: &Vedic) -> Option<Found> {
    best(
        [MO, ME, JU, VE]
            .into_iter()
            .filter(|&p| v.house(p) == 2 && v.exalted(p))
            .map(|p| Found {
                strength: v.bala(p),
                detail: format!("{}, exalted in your 2nd house.", v.placed(p)),
            }),
    )
}
/// Rao §11.4: the great person's yogas of Venus and Jupiter, in their own or
/// exaltation sign in a kendra.
fn mahapurusha(v: &Vedic, p: usize) -> Option<Found> {
    (KENDRAS.contains(&v.house(p)) && (v.own(p) || v.exalted(p))).then(|| Found {
        strength: v.bala(p),
        detail: format!("{}.", v.placed_house(p)),
    })
}
fn malavya(v: &Vedic) -> Option<Found> {
    mahapurusha(v, VE)
}
fn hamsa(v: &Vedic) -> Option<Found> {
    mahapurusha(v, JU)
}
/// Rao §11.6: benefics in the upachayas, the 3rd, 6th, 10th and 11th houses,
/// fullest when they are strong and no malefic shares those houses.
fn vasumati(v: &Vedic) -> Option<Found> {
    let there: Vec<usize> = [JU, VE, ME]
        .into_iter()
        .filter(|&p| UPACHAYAS.contains(&v.house(p)))
        .collect();
    if there.len() < 2 {
        return None;
    }
    let shared = [MA, SA, RA, KE]
        .iter()
        .any(|&m| UPACHAYAS.contains(&v.house(m)));
    let mean = there.iter().map(|&p| v.bala(p)).sum::<f64>() / there.len() as f64;
    Some(Found {
        strength: mean * if there.len() > 2 { 1. } else { 0.8 } * if shared { 0.85 } else { 1. },
        detail: format!("{} in your houses of growth.", listed(v, &there)),
    })
}
/// Rao §11.3.5: the Moon and Mars together in one sign.
fn chandra_mangala(v: &Vedic) -> Option<Found> {
    (v.sign(MO) == v.sign(MA)).then(|| v.yoga(MO, MA)).flatten()
}
/// Rao §11.3.6: the natural benefics in the 6th, 7th and 8th from the Moon.
fn adhi(v: &Vedic) -> Option<Found> {
    let there: Vec<usize> = [JU, VE, ME]
        .into_iter()
        .filter(|&p| [6, 7, 8].contains(&v.house_from(p, MO)))
        .collect();
    (there.len() >= 2).then(|| Found {
        strength: there.iter().map(|&p| v.bala(p)).sum::<f64>() / there.len() as f64
            * if there.len() > 2 { 1. } else { 0.85 },
        detail: format!(
            "{} in the 6th, 7th and 8th houses from your Moon.",
            listed(v, &there)
        ),
    })
}
/// Rao §11.7: a kendra lord joined to a trikona lord, the 9th and 10th
/// lords best of all.
fn raja(v: &Vedic) -> Option<Found> {
    let dharma_karma = lords_joined(v, &[10], &[9]).map(|f| Found {
        strength: f.strength * 1.15,
        ..f
    });
    best(
        dharma_karma
            .into_iter()
            .chain(lords_joined(v, &[1, 4, 7, 10], &[5, 9])),
    )
}
/// Rao §11.9: the 11th house of gains strong.
fn eleventh_strong(v: &Vedic) -> Option<Found> {
    let lord = v.lord(11);
    let benefics: Vec<usize> = [JU, VE, ME]
        .into_iter()
        .filter(|&p| v.house(p) == 11)
        .collect();
    let strength = v.bala(lord);
    if strength < 1.15 && benefics.is_empty() {
        return None;
    }
    Some(Found {
        strength: strength.max(if benefics.is_empty() { 0. } else { 1. }),
        detail: if benefics.is_empty() {
            format!(
                "{}, lord of your 11th house, strong in {} in your {} house.",
                Vedic::named(lord, true),
                SIGNS[v.sign(lord)],
                ordinal(v.house(lord))
            )
        } else {
            format!("{} in your 11th house of gains.", listed(v, &benefics))
        },
    })
}
/// The 2nd house of wealth strong: its lord strong, or a benefic in it.
fn second_strong(v: &Vedic) -> Option<Found> {
    let lord = v.lord(2);
    let benefics: Vec<usize> = [JU, VE, ME]
        .into_iter()
        .filter(|&p| v.house(p) == 2)
        .collect();
    let strength = v.bala(lord);
    if strength < 1.15 && benefics.is_empty() {
        return None;
    }
    Some(Found {
        strength: strength.max(if benefics.is_empty() { 0. } else { 1. }),
        detail: if benefics.is_empty() {
            format!(
                "{}, lord of your 2nd house, strong in {} in your {} house.",
                Vedic::named(lord, true),
                SIGNS[v.sign(lord)],
                ordinal(v.house(lord))
            )
        } else {
            format!("{} in your 2nd house of wealth.", listed(v, &benefics))
        },
    })
}
/// Rao §11.3.4: no planet but the Sun in the Moon's sign or either side of
/// it, and none but the Moon in the kendras from the lagna.
pub(in crate::platform::oracle) fn kemadruma(v: &Vedic) -> Option<Found> {
    let near_moon = [MA, ME, JU, VE, SA]
        .into_iter()
        .any(|p| [1, 2, 12].contains(&v.house_from(p, MO)));
    let in_kendras = [MA, ME, JU, VE, SA, SU]
        .into_iter()
        .any(|p| KENDRAS.contains(&v.house(p)));
    (!near_moon && !in_kendras).then(|| Found {
        strength: 1.,
        detail: format!(
            "{} with no planet beside it, and none in your kendras.",
            v.placed(MO)
        ),
    })
}
/// Rao §11.10: the lagna lord with a malefic in a dusthana and the 2nd lord
/// debilitated or in an enemy's sign, Mars and Saturn in the 2nd without
/// Mercury's aspect, or the Sun in the 2nd aspected by Saturn.
fn daridra(v: &Vedic) -> Option<Found> {
    let first = v.lord(1);
    let second = v.lord(2);
    let lagna_lord = DUSTHANAS.contains(&v.house(first))
        && [MA, SA, RA, KE, SU]
            .iter()
            .any(|&m| m != first && v.sign(m) == v.sign(first))
        && (v.debilitated(second) || v.in_enemy_sign(second));
    if lagna_lord {
        return Some(Found {
            strength: 1.,
            detail: format!(
                "{}, lord of your lagna, with a malefic in a hidden house, and {}, lord of your 2nd, weak.",
                v.placed_house(first),
                Vedic::named(second, false)
            ),
        });
    }
    if v.house(MA) == 2 && v.house(SA) == 2 && !v.aspects(ME, MA) {
        return Some(Found {
            strength: 0.9,
            detail: "Mars and Saturn in your 2nd house, without Mercury's aspect.".into(),
        });
    }
    (v.house(SU) == 2 && v.aspects(SA, SU)).then(|| Found {
        strength: 0.8,
        detail: "The Sun in your 2nd house, aspected by Saturn.".into(),
    })
}
/// The 11th lord in a dusthana: gains lost (Rao §11.10, general principle).
fn gains_lost(v: &Vedic) -> Option<Found> {
    let lord = v.lord(11);
    DUSTHANAS.contains(&v.house(lord)).then(|| Found {
        strength: 1. / v.bala(lord).max(0.5),
        detail: format!("{}, lord of your 11th house.", v.placed_house(lord)),
    })
}

fn listed(v: &Vedic, planets: &[usize]) -> String {
    let names: Vec<String> = planets.iter().map(|&p| v.placed(p)).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

pub(in crate::platform::oracle) static YOGAS: [Rule<Vedic>; 15] = [
    Rule {
        id: "dhana-yoga",
        title: "Dhana yoga",
        weight: 10.,
        text: "The lords of your houses of wealth and gains are joined to the lords of fortune, the 5th and 9th. Parashara's own combination for riches: the stronger the planets, the larger the wealth.",
        find: dhana,
    },
    Rule {
        id: "lakshmi-yoga",
        title: "Lakshmi yoga",
        weight: 10.,
        text: "The lord of your 9th house, the house of fortune, is strong in a kendra, and the lord of your chart is strong. Named for the goddess of prosperity: wealth, good name and a blessed family.",
        find: lakshmi,
    },
    Rule {
        id: "gaja-kesari",
        title: "Gaja Kesari yoga",
        weight: 9.,
        text: "Jupiter stands in a kendra from your Moon, helped by a benefic and free of harm. The elephant and the lion: wealth, fame and influence that last.",
        find: gaja_kesari,
    },
    Rule {
        id: "exalted-second",
        title: "An exalted planet in your house of wealth",
        weight: 9.,
        text: "A benefic exalted in your 2nd house. Rao writes that it makes one very rich.",
        find: exalted_second,
    },
    Rule {
        id: "malavya",
        title: "Malavya yoga",
        weight: 7.,
        text: "Venus in its own or exaltation sign in a kendra: one of the five yogas of the great person. Beauty, comfort, luxury and the means to enjoy them.",
        find: malavya,
    },
    Rule {
        id: "hamsa",
        title: "Hamsa yoga",
        weight: 7.,
        text: "Jupiter in its own or exaltation sign in a kendra: the swan among the five great persons. Wisdom that is respected and rewarded.",
        find: hamsa,
    },
    Rule {
        id: "vasumati",
        title: "Vasumati yoga",
        weight: 7.,
        text: "The benefics stand in your houses of growth, the 3rd, 6th, 10th and 11th. Rao writes that it gives abundant wealth that keeps growing.",
        find: vasumati,
    },
    Rule {
        id: "chandra-mangala",
        title: "Chandra Mangala yoga",
        weight: 6.,
        text: "The Moon and Mars together: worldly wisdom and material success, money made through your own drive.",
        find: chandra_mangala,
    },
    Rule {
        id: "adhi",
        title: "Adhi yoga",
        weight: 6.,
        text: "The benefics stand in the 6th, 7th and 8th houses from your Moon. Authority and the wealth that comes with it.",
        find: adhi,
    },
    Rule {
        id: "raja-yoga",
        title: "Raja yoga",
        weight: 6.,
        text: "The lord of a kendra is joined to the lord of a trikona: power and prosperity together. With the 9th and 10th lords it is the best of them.",
        find: raja,
    },
    Rule {
        id: "gains-strong",
        title: "A strong house of gains",
        weight: 5.,
        text: "Your 11th house of gains is strong. Rao writes that it must be, for material gains to come.",
        find: eleventh_strong,
    },
    Rule {
        id: "wealth-strong",
        title: "A strong house of wealth",
        weight: 5.,
        text: "Your 2nd house of wealth is strong: savings, family money and what you keep.",
        find: second_strong,
    },
    Rule {
        id: "kemadruma",
        title: "Kemadruma yoga",
        weight: -7.,
        text: "Your Moon stands alone, with no planet beside it and none in your kendras. The classics read it as a life where success takes great effort.",
        find: kemadruma,
    },
    Rule {
        id: "daridra",
        title: "Daridra yoga",
        weight: -6.,
        text: "One of Parashara's combinations against wealth: money comes and goes unless it is guarded.",
        find: daridra,
    },
    Rule {
        id: "gains-lost",
        title: "Gains that slip away",
        weight: -5.,
        text: "The lord of your 11th house of gains falls in a hidden house. The classics read it as gains that are hard to hold.",
        find: gains_lost,
    },
];

/// From this weight a yoga is one of the great yogas of wealth.
const GREAT: f64 = 9.;

pub(in crate::platform::oracle) fn read(v: &Vedic) -> wealth::Reading {
    let found = hits(&YOGAS, v);
    let points = sum(&found);
    let (good, against): (Vec<_>, Vec<_>) = found.into_iter().partition(|h| h.points > 0.);
    let tag = |weight: f64| {
        if weight >= GREAT {
            "Great wealth yoga"
        } else if weight > 0. {
            "Wealth yoga"
        } else {
            "Yoga against wealth"
        }
    };
    let show = |hits: Vec<super::super::Hit<Vedic>>| -> Vec<super::super::Shown> {
        hits.into_iter()
            .map(|hit| {
                let tag = tag(hit.rule.weight);
                hit.shown(Some(tag))
            })
            .collect()
    };
    wealth::scored(
        points,
        show(good),
        show(against),
        "Your chart has none of the classic yogas of wealth. Plenty of fortunes were made without them.",
    )
}
