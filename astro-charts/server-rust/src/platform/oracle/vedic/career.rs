//! Career, by Vedic astrology: the paths of work the sidereal chart points
//! to, read the classical way. The 10th house from the lagna and from the
//! Moon, the planets in it and aspecting it, its lord with the sign and house
//! it stands in, and the Amatyakaraka, Jaimini's significator of career (the
//! planet with the second highest degree in its sign). Each is weighed by its
//! strength, and the strongest of the 10th lord and the planets in the 10th
//! counts again, as the main indicator of the profession.
use super::super::career::{
    ARTS, BODY, BUILD, CARE, HEALTH, HOUSE_PATHS, LEAD, MIND, MONEY, PUBLIC, SCIENCE, SIGN_PATHS,
    SPIRIT, STAGE, STYLES, Shares, TEACH, TECH, TRADE, Tally, WORDS, picked,
};
use super::super::{career, ordinal};
use super::{MO, SA, SU, Vedic};
use crate::ephemeris::SIGNS;

/// What each planet gives to work in the classics, Sun to Ketu.
const PLANET_PATHS: [Shares; 9] = [
    &[(PUBLIC, 1.), (LEAD, 0.8), (HEALTH, 0.6)],
    &[(CARE, 1.), (PUBLIC, 0.6), (TRADE, 0.5), (MIND, 0.4)],
    &[(BODY, 1.), (TECH, 0.8), (BUILD, 0.8), (HEALTH, 0.6)],
    &[(WORDS, 1.), (TRADE, 1.), (MONEY, 0.6), (TECH, 0.6)],
    &[(TEACH, 1.), (SPIRIT, 0.8), (MONEY, 0.6), (PUBLIC, 0.4)],
    &[(ARTS, 1.), (STAGE, 0.8), (CARE, 0.5), (TRADE, 0.4)],
    &[(BUILD, 1.), (PUBLIC, 0.5), (TECH, 0.5), (SCIENCE, 0.5)],
    &[(TECH, 1.), (WORDS, 0.6), (TRADE, 0.5), (STAGE, 0.4)],
    &[(SPIRIT, 1.), (SCIENCE, 0.8), (HEALTH, 0.5), (TECH, 0.4)],
];

/// Jaimini's Amatyakaraka: of the seven planets, the one with the second
/// highest degree in its sign.
fn amatyakaraka(v: &Vedic) -> usize {
    let mut by_degree: Vec<usize> = (SU..=SA).collect();
    by_degree.sort_by(|&a, &b| (v.lon[b] % 30.).total_cmp(&(v.lon[a] % 30.)));
    by_degree[1]
}

pub(in crate::platform::oracle) fn read(v: &Vedic) -> career::Reading {
    let mut t = Tally::new();
    let tenth = v.sign_of_house(10);
    t.add(
        3.,
        1.,
        SIGN_PATHS[tenth],
        &format!("Your 10th house of career in {}.", SIGNS[tenth]),
    );
    let in_tenth = v.in_house(10);
    for &p in &in_tenth {
        t.add(
            3.,
            v.bala(p),
            PLANET_PATHS[p],
            &format!("{}, in your 10th house.", v.placed(p)),
        );
    }
    let lord = v.lord(10);
    let where_lord = format!(
        "{} rules your {}10th house and stands in {} in your {} house.",
        Vedic::named(lord, true),
        if in_tenth.is_empty() { "empty " } else { "" },
        SIGNS[v.sign(lord)],
        ordinal(v.house(lord))
    );
    t.add(3., v.bala(lord), PLANET_PATHS[lord], &where_lord);
    t.add(
        1.5,
        v.bala(lord),
        HOUSE_PATHS[v.house(lord) - 1],
        &where_lord,
    );
    t.add(1., v.bala(lord), SIGN_PATHS[v.sign(lord)], &where_lord);
    // The strongest of the 10th lord and the planets in the 10th leads,
    // when there is more than one to choose from.
    let mut candidates = in_tenth.clone();
    if !candidates.contains(&lord) {
        candidates.push(lord);
    }
    if candidates.len() > 1
        && let Some(&strongest) = candidates
            .iter()
            .max_by(|&&a, &&b| v.bala(a).total_cmp(&v.bala(b)))
    {
        t.add(
            1.5,
            v.bala(strongest),
            PLANET_PATHS[strongest],
            &format!(
                "{} is the strongest planet of your 10th house, the main sign of your profession.",
                Vedic::named(strongest, true)
            ),
        );
    }
    for p in (SU..PLANET_PATHS.len()).filter(|&p| v.house_from(p, MO) == 10) {
        t.add(
            1.5,
            v.bala(p),
            PLANET_PATHS[p],
            &format!("{}, in the 10th house from your Moon.", v.placed(p)),
        );
    }
    let amk = amatyakaraka(v);
    t.add(
        2.5,
        v.bala(amk),
        PLANET_PATHS[amk],
        &format!(
            "{} is your Amatyakaraka, Jaimini's planet of career.",
            Vedic::named(amk, true)
        ),
    );
    for p in (SU..PLANET_PATHS.len()).filter(|&p| v.house(p) != 10 && v.aspects_sign(p, tenth)) {
        t.add(
            1.,
            v.bala(p),
            PLANET_PATHS[p],
            &format!("{} aspects your 10th house.", v.placed(p)),
        );
    }
    let moon = v.sign(MO);
    t.add(
        1.,
        1.,
        SIGN_PATHS[moon],
        &format!("Your Moon in {}.", SIGNS[moon]),
    );
    picked(
        t,
        Some(format!(
            "Your 10th house in {}: {}",
            SIGNS[tenth], STYLES[tenth]
        )),
    )
}
