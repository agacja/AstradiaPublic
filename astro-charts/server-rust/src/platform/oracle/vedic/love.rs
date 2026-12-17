//! Love, by Vedic astrology: the 7th house of marriage, its lord, Venus the
//! significator of the spouse, Jupiter's protection, and what harms them,
//! Mangal dosha above all (Mars in the 1st, 2nd, 4th, 7th, 8th or 12th house,
//! worst in the 7th and 8th, cancelled by Mars in its own or exaltation sign
//! or by Jupiter). For a chart that leans away from marriage, the signs of
//! renunciation (sannyasa yoga, Ketu, Saturn on the lord of the Moon's sign)
//! against the signs of loneliness (Kemadruma, a weak Moon) decide between the
//! sigma wolf and the lone wolf.
use super::super::love::{self, judged};
use super::super::{Found, Rule, hits, ordinal};
use super::wealth::kemadruma;
use super::{DUSTHANAS, JU, KE, KENDRAS, MA, ME, MO, RA, SA, TRIKONAS, VE, Vedic};
use crate::ephemeris::SIGNS;

fn seventh_lord_strong(v: &Vedic) -> Option<Found> {
    let lord = v.lord(7);
    let house = v.house(lord);
    let dignified = v.own(lord) || v.exalted(lord);
    let placed =
        (KENDRAS.contains(&house) || TRIKONAS.contains(&house)) && !DUSTHANAS.contains(&house);
    (dignified || placed).then(|| Found {
        strength: v.bala(lord) * if dignified && placed { 1.1 } else { 1. },
        detail: format!("{}, lord of your 7th house.", v.placed_house(lord)),
    })
}
fn venus_strong(v: &Vedic) -> Option<Found> {
    ((v.own(VE) || v.exalted(VE)) && !v.combust(VE)).then(|| Found {
        strength: v.bala(VE),
        detail: format!("{}.", v.placed_house(VE)),
    })
}
fn venus_weak(v: &Vedic) -> Option<Found> {
    (v.debilitated(VE) || v.combust(VE)).then(|| Found {
        strength: 1.,
        detail: if v.debilitated(VE) {
            format!("{}, its sign of debilitation.", v.placed(VE))
        } else {
            format!("{}, combust, close to the Sun.", v.placed(VE))
        },
    })
}
/// Jupiter in the 7th house, aspecting it, or aspecting its lord.
fn jupiter_protects(v: &Vedic) -> Option<Found> {
    let seventh = v.sign_of_house(7);
    let lord = v.lord(7);
    let detail = if v.house(JU) == 7 {
        format!("{}.", v.placed_house(JU))
    } else if v.aspects_sign(JU, seventh) {
        format!("{} aspects your 7th house.", v.placed(JU))
    } else if lord != JU && v.aspects(JU, lord) {
        format!(
            "{} aspects {}, lord of your 7th house.",
            v.placed(JU),
            Vedic::named(lord, false)
        )
    } else {
        return None;
    };
    Some(Found {
        strength: v.bala(JU),
        detail,
    })
}
fn benefic_seventh(v: &Vedic) -> Option<Found> {
    super::super::best(
        [VE, ME, MO]
            .into_iter()
            .filter(|&p| v.house(p) == 7)
            .map(|p| Found {
                strength: v.bala(p),
                detail: format!("{}.", v.placed_house(p)),
            }),
    )
}
fn lords(v: &Vedic, a: usize, b: usize) -> Option<Found> {
    let (la, lb) = (v.lord(a), v.lord(b));
    if la == lb {
        return None;
    }
    v.yoga(la, lb).map(|found| Found {
        detail: format!(
            "The lords of your {} and {} houses: {}",
            ordinal(a),
            ordinal(b),
            found.detail
        ),
        ..found
    })
}
fn lagna_seventh(v: &Vedic) -> Option<Found> {
    lords(v, 1, 7)
}
fn love_marriage(v: &Vedic) -> Option<Found> {
    lords(v, 5, 7)
}
fn venus_well_placed(v: &Vedic) -> Option<Found> {
    let house = v.house(VE);
    (KENDRAS.contains(&house) || TRIKONAS.contains(&house)).then(|| Found {
        strength: v.bala(VE),
        detail: format!("{}.", v.placed_house(VE)),
    })
}
/// Mars in the 1st, 2nd, 4th, 7th, 8th or 12th house, unless Mars is in its
/// own or exaltation sign, or Jupiter is with it, aspects it, or protects
/// the 7th house.
fn mangal_dosha(v: &Vedic) -> Option<Found> {
    let house = v.house(MA);
    let strength = match house {
        7 | 8 => 1.,
        1 | 2 | 4 | 12 => 0.7,
        _ => return None,
    };
    let cancelled = v.own(MA)
        || v.exalted(MA)
        || v.sign(JU) == v.sign(MA)
        || v.aspects(JU, MA)
        || jupiter_protects(v).is_some();
    (!cancelled).then(|| Found {
        strength,
        detail: format!("{}.", v.placed_house(MA)),
    })
}
fn seventh_lord_hidden(v: &Vedic) -> Option<Found> {
    let lord = v.lord(7);
    DUSTHANAS.contains(&v.house(lord)).then(|| Found {
        strength: 1. / v.bala(lord).max(0.5),
        detail: format!("{}, lord of your 7th house.", v.placed_house(lord)),
    })
}
fn node_seventh(v: &Vedic) -> Option<Found> {
    [RA, KE]
        .into_iter()
        .find(|&p| v.house(p) == 7)
        .map(|p| Found {
            strength: 1.,
            detail: format!("{}.", v.placed_house(p)),
        })
}
fn saturn_on_seventh(v: &Vedic) -> Option<Found> {
    let seventh = v.sign_of_house(7);
    (v.house(SA) == 7 || v.aspects_sign(SA, seventh)).then(|| Found {
        strength: v.bala(SA).max(0.8),
        detail: if v.house(SA) == 7 {
            format!("{}.", v.placed_house(SA))
        } else {
            format!("{} aspects your 7th house.", v.placed(SA))
        },
    })
}
fn moon_saturn(v: &Vedic) -> Option<Found> {
    (v.sign(MO) == v.sign(SA))
        .then(|| v.yoga(MO, SA))
        .flatten()
        .map(|f| Found {
            strength: f.strength.max(0.8),
            ..f
        })
}
/// Four or more of the seven planets in one sign, one of them strong.
fn sannyasa(v: &Vedic) -> Option<Found> {
    (0..12).find_map(|sign| {
        let there: Vec<usize> = (0..=SA).filter(|&p| v.sign(p) == sign).collect();
        let strongest = there.iter().map(|&p| v.bala(p)).fold(0., f64::max);
        (there.len() >= 4 && strongest >= 1.1).then(|| Found {
            strength: strongest,
            detail: format!("{} planets together in {}.", there.len(), SIGNS[sign]),
        })
    })
}
fn ketu_house(v: &Vedic, house: usize) -> Option<Found> {
    (v.house(KE) == house).then(|| Found {
        strength: 1.,
        detail: format!("{}.", v.placed_house(KE)),
    })
}
fn ketu_twelfth(v: &Vedic) -> Option<Found> {
    ketu_house(v, 12)
}
fn ketu_seventh(v: &Vedic) -> Option<Found> {
    ketu_house(v, 7)
}
/// The dictum Rao quotes for renunciation: Saturn aspects the lord of the
/// Moon's sign.
fn moon_lord_saturn(v: &Vedic) -> Option<Found> {
    let lord = super::LORD[v.sign(MO)];
    (lord != SA && (v.aspects(SA, lord) || v.sign(SA) == v.sign(lord))).then(|| Found {
        strength: v.bala(SA),
        detail: format!(
            "Saturn on {}, lord of your Moon's sign.",
            Vedic::named(lord, false)
        ),
    })
}
fn jupiter_retreat(v: &Vedic) -> Option<Found> {
    let house = v.house(JU);
    ([9, 12].contains(&house) && v.bala(JU) >= 1.).then(|| Found {
        strength: v.bala(JU),
        detail: format!("{}.", v.placed_house(JU)),
    })
}
fn moon_weak(v: &Vedic) -> Option<Found> {
    let eclipsed = [RA, KE].into_iter().find(|&n| v.sign(n) == v.sign(MO));
    if v.debilitated(MO) {
        Some(Found {
            strength: 1.,
            detail: format!("{}, its sign of debilitation.", v.placed(MO)),
        })
    } else {
        eclipsed.map(|n| Found {
            strength: 0.9,
            detail: format!("{} with {}.", v.placed(MO), Vedic::named(n, false)),
        })
    }
}
fn seventh_lord_twelfth(v: &Vedic) -> Option<Found> {
    let lord = v.lord(7);
    (v.house(lord) == 12).then(|| Found {
        strength: 1.,
        detail: format!("{}, lord of your 7th house.", v.placed_house(lord)),
    })
}

fn navamsa(v: &Vedic, p: usize, of: &str) -> Option<Found> {
    v.navamsa_dignified(p).then(|| Found {
        strength: v.bala(p),
        detail: format!("{}{of}, dignified in your navamsa.", v.placed(p)),
    })
}
fn venus_navamsa(v: &Vedic) -> Option<Found> {
    navamsa(v, VE, "")
}
fn seventh_lord_navamsa(v: &Vedic) -> Option<Found> {
    let lord = v.lord(7);
    (lord != VE)
        .then(|| navamsa(v, lord, ", lord of your 7th house,"))
        .flatten()
}
/// The 7th house counted from Venus, which the classics read for the spouse
/// as well as the 7th from the lagna.
fn from_venus(v: &Vedic, good: bool) -> Option<Found> {
    let planets: &[usize] = if good {
        &[JU, ME, MO]
    } else {
        &[SA, MA, RA, KE]
    };
    let there: Vec<usize> = planets
        .iter()
        .copied()
        .filter(|&p| v.house_from(p, VE) == 7)
        .collect();
    (!there.is_empty()).then(|| Found {
        strength: if good {
            there.iter().map(|&p| v.bala(p)).fold(0., f64::max)
        } else {
            1.
        },
        detail: format!(
            "{} in the 7th house from your Venus.",
            there
                .iter()
                .map(|&p| v.placed(p))
                .collect::<Vec<_>>()
                .join(" and ")
        ),
    })
}
fn venus_seventh_good(v: &Vedic) -> Option<Found> {
    from_venus(v, true)
}
fn venus_seventh_hard(v: &Vedic) -> Option<Found> {
    from_venus(v, false)
}
/// The 2nd house from the Upapada: benefics there keep a marriage,
/// malefics strain it (Rao).
fn upapada(v: &Vedic, good: bool) -> Option<Found> {
    let second = (v.upapada() + 1) % 12;
    let planets: &[usize] = if good {
        &[JU, VE, ME, MO]
    } else {
        &[SA, MA, RA, KE]
    };
    let there: Vec<usize> = planets
        .iter()
        .copied()
        .filter(|&p| v.sign(p) == second && (good || !(v.own(p) || v.exalted(p))))
        .collect();
    (!there.is_empty()).then(|| Found {
        strength: 1.,
        detail: format!(
            "{} in {}, the 2nd sign from your Upapada in {}.",
            there
                .iter()
                .map(|&p| Vedic::named(p, true))
                .collect::<Vec<_>>()
                .join(" and "),
            SIGNS[second],
            SIGNS[v.upapada()]
        ),
    })
}
fn upapada_good(v: &Vedic) -> Option<Found> {
    upapada(v, true)
}
fn upapada_hard(v: &Vedic) -> Option<Found> {
    upapada(v, false)
}

pub(in crate::platform::oracle) static LOVE: [Rule<Vedic>; 19] = [
    Rule {
        id: "seventh-lord-strong",
        title: "A strong lord of marriage",
        weight: 8.,
        text: "The lord of your 7th house is strong by sign or by house. The classics read marriage from this planet first.",
        find: seventh_lord_strong,
    },
    Rule {
        id: "venus-strong",
        title: "Venus strong",
        weight: 8.,
        text: "Venus, the significator of the spouse, is in its own or exaltation sign and free of the Sun. Love and marriage are well supported.",
        find: venus_strong,
    },
    Rule {
        id: "jupiter-protects",
        title: "Jupiter protects your marriage",
        weight: 8.,
        text: "Jupiter is in your 7th house or casts its aspect on it or on its lord. The classics hold that Jupiter's aspect guards a marriage.",
        find: jupiter_protects,
    },
    Rule {
        id: "benefic-seventh",
        title: "A benefic in your house of marriage",
        weight: 6.,
        text: "Venus, Mercury or the Moon in your 7th house: a kind and pleasant partner.",
        find: benefic_seventh,
    },
    Rule {
        id: "lagna-seventh",
        title: "You and your partner, joined",
        weight: 6.,
        text: "The lord of your lagna and the lord of your 7th house are joined: you and your partner pull together.",
        find: lagna_seventh,
    },
    Rule {
        id: "love-marriage",
        title: "Romance that turns into marriage",
        weight: 5.,
        text: "The lords of your 5th house of romance and your 7th house of marriage are joined. The classics read it as a love marriage.",
        find: love_marriage,
    },
    Rule {
        id: "venus-placed",
        title: "Venus well placed",
        weight: 4.,
        text: "Venus in a kendra or a trikona of your chart: love has room to grow.",
        find: venus_well_placed,
    },
    Rule {
        id: "venus-navamsa",
        title: "Venus strong in your navamsa",
        weight: 6.,
        text: "Venus in its own or exaltation sign in the navamsa, the divisional chart the classics read married life from.",
        find: venus_navamsa,
    },
    Rule {
        id: "seventh-lord-navamsa",
        title: "The lord of marriage strong in your navamsa",
        weight: 5.,
        text: "The lord of your 7th house is dignified in the navamsa: the promise of marriage holds.",
        find: seventh_lord_navamsa,
    },
    Rule {
        id: "upapada-good",
        title: "Your Upapada supported",
        weight: 5.,
        text: "Benefics in the 2nd sign from your Upapada lagna, the point of marriage in Jaimini astrology: a marriage that is kept.",
        find: upapada_good,
    },
    Rule {
        id: "venus-seventh-good",
        title: "A benefic opposite your Venus",
        weight: 4.,
        text: "A benefic in the 7th house from Venus, the second place the classics read the spouse from.",
        find: venus_seventh_good,
    },
    Rule {
        id: "mangal-dosha",
        title: "Mangal dosha",
        weight: -7.,
        text: "Mars in a house that strains marriage, worst in the 7th and 8th, and nothing cancels it: passion, quarrels and a partner who must be as strong as you.",
        find: mangal_dosha,
    },
    Rule {
        id: "seventh-lord-hidden",
        title: "The lord of marriage in a hidden house",
        weight: -6.,
        text: "The lord of your 7th house falls in the 6th, 8th or 12th house. The classics read it as a marriage that comes late or with trials.",
        find: seventh_lord_hidden,
    },
    Rule {
        id: "node-seventh",
        title: "Rahu or Ketu in your house of marriage",
        weight: -6.,
        text: "A node in your 7th house: an unusual partner or a detached heart. Marriage does not follow the usual path.",
        find: node_seventh,
    },
    Rule {
        id: "venus-weak",
        title: "Venus weak",
        weight: -6.,
        text: "Venus, the significator of the spouse, is debilitated or burnt by the Sun. Love asks for more care.",
        find: venus_weak,
    },
    Rule {
        id: "moon-saturn",
        title: "The Moon with Saturn",
        weight: -5.,
        text: "The Moon and Saturn together, which the classics read as delays and obstacles before marriage.",
        find: moon_saturn,
    },
    Rule {
        id: "upapada-hard",
        title: "Your Upapada under strain",
        weight: -5.,
        text: "Malefics in the 2nd sign from your Upapada lagna: the classics read strain or a break in marriage.",
        find: upapada_hard,
    },
    Rule {
        id: "venus-seventh-hard",
        title: "A malefic opposite your Venus",
        weight: -4.,
        text: "Saturn, Mars, Rahu or Ketu in the 7th house from Venus: love meets delays or friction.",
        find: venus_seventh_hard,
    },
    Rule {
        id: "saturn-seventh",
        title: "Saturn on your house of marriage",
        weight: -4.,
        text: "Saturn in your 7th house or aspecting it: marriage comes later, often to someone older or more serious.",
        find: saturn_on_seventh,
    },
];

pub(in crate::platform::oracle) static ALONE: [Rule<Vedic>; 9] = [
    Rule {
        id: "sannyasa",
        title: "Sannyasa yoga",
        weight: 8.,
        text: "Four or more planets in one sign, one of them strong: the yoga of the renunciate, a life given to one great aim.",
        find: sannyasa,
    },
    Rule {
        id: "ketu-twelfth",
        title: "Ketu in the 12th house",
        weight: 6.,
        text: "Ketu in the house of liberation: peace in solitude and an inner life that fulfils you.",
        find: ketu_twelfth,
    },
    Rule {
        id: "moon-lord-saturn",
        title: "Saturn on the lord of your Moon",
        weight: 6.,
        text: "The classics give Saturn on the lord of the Moon's sign as a sign of renunciation: content with little and with yourself.",
        find: moon_lord_saturn,
    },
    Rule {
        id: "ketu-seventh",
        title: "Ketu in your house of marriage",
        weight: 5.,
        text: "Ketu in the 7th house: detached from partnership, and at peace with it.",
        find: ketu_seventh,
    },
    Rule {
        id: "jupiter-retreat",
        title: "Jupiter in a house of the spirit",
        weight: 4.,
        text: "A strong Jupiter in your 9th or 12th house: wisdom, faith and a life of meaning of your own.",
        find: jupiter_retreat,
    },
    Rule {
        id: "kemadruma",
        title: "Kemadruma yoga",
        weight: -7.,
        text: "Your Moon stands alone, with no planet beside it. The classics read it as loneliness and hardship.",
        find: kemadruma,
    },
    Rule {
        id: "moon-weak",
        title: "A troubled Moon",
        weight: -5.,
        text: "The Moon debilitated or with Rahu or Ketu: feelings that are hard to settle when alone.",
        find: moon_weak,
    },
    Rule {
        id: "venus-weak",
        title: "Venus weak",
        weight: -4.,
        text: "A longing for love that is hard to satisfy.",
        find: venus_weak,
    },
    Rule {
        id: "seventh-lord-twelfth",
        title: "The lord of marriage in the 12th",
        weight: -4.,
        text: "The lord of your 7th house in the house of loss: a longing for a partner who seems far away.",
        find: seventh_lord_twelfth,
    },
];

pub(in crate::platform::oracle) fn read(v: &Vedic) -> love::Reading {
    judged(hits(&LOVE, v), hits(&ALONE, v))
}
