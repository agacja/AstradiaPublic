//! The Vedic chart the Vedic readings are made from: the same moment in the
//! sidereal zodiac (Lahiri's ayanamsa), whole-sign houses counted from the
//! rising sign, the seven planets with Rahu and Ketu, and Parashara's aspects
//! (every planet on the 7th sign from it, Mars also on the 4th and 8th,
//! Jupiter on the 5th and 9th, Saturn on the 3rd and 10th).
//!
//! A planet's strength follows the rules P.V.R. Narasimha Rao sets out in
//! Vedic Astrology: An Integrated Approach: its sign (exaltation,
//! moolatrikona, own sign, a friend's or an enemy's, debilitation), its house,
//! its direction (dig bala), its distance from the Sun (combustion), its
//! motion, and how often it is in its own, exaltation or moolatrikona sign
//! across the ten divisional charts, the count Parashara uses for the
//! magnitude of a yoga (§11.7.2). Two planets are joined as Rao defines it
//! (§11.7.1): in one sign, aspecting each other, or in each other's signs,
//! and the closer in degrees, the fuller the yoga.
use super::{Found, JUPITER, MARS, MERCURY, MOON, SATURN, SUN, Sky, VENUS, degrees, sign_of};
use crate::ephemeris::{self as eph, SIGNS};

pub(super) mod career;
pub(super) mod love;
pub(super) mod wealth;

pub(super) const SU: usize = 0;
pub(super) const MO: usize = 1;
pub(super) const MA: usize = 2;
pub(super) const ME: usize = 3;
pub(super) const JU: usize = 4;
pub(super) const VE: usize = 5;
pub(super) const SA: usize = 6;
pub(super) const RA: usize = 7;
pub(super) const KE: usize = 8;
pub(super) const NAMES: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];

/// The lord of each sign, Aries first.
const LORD: [usize; 12] = [MA, VE, ME, MO, SU, ME, VE, MA, JU, SA, SA, JU];
const EXALTED: [Option<usize>; 9] = [
    Some(0),
    Some(1),
    Some(9),
    Some(5),
    Some(3),
    Some(11),
    Some(6),
    None,
    None,
];
const MOOLATRIKONA: [Option<usize>; 9] = [
    Some(4),
    Some(1),
    Some(0),
    Some(5),
    Some(8),
    Some(6),
    Some(10),
    None,
    None,
];
/// The natural friends and enemies of the seven planets (Parashara).
const FRIENDS: [&[usize]; 7] = [
    &[MO, MA, JU],
    &[SU, ME],
    &[SU, MO, JU],
    &[SU, VE],
    &[SU, MO, MA],
    &[ME, SA],
    &[ME, VE],
];
const ENEMIES: [&[usize]; 7] = [
    &[VE, SA],
    &[],
    &[ME],
    &[MO],
    &[ME, VE],
    &[SU, MO],
    &[SU, MO, MA],
];
/// Within this many degrees of the Sun a planet is combust, when direct and
/// when retrograde.
const COMBUST: [(f64, f64); 7] = [
    (0., 0.),
    (12., 12.),
    (17., 17.),
    (14., 12.),
    (11., 11.),
    (10., 8.),
    (15., 15.),
];
/// The house of each planet's directional strength.
const DIG: [usize; 7] = [10, 4, 10, 1, 1, 4, 7];

pub(super) const KENDRAS: [usize; 4] = [1, 4, 7, 10];
pub(super) const TRIKONAS: [usize; 3] = [1, 5, 9];
pub(super) const DUSTHANAS: [usize; 3] = [6, 8, 12];
pub(super) const UPACHAYAS: [usize; 4] = [3, 6, 10, 11];
const MALEFICS: [usize; 4] = [MA, SA, RA, KE];

/// The ten divisional charts of Parashara's dasa varga.
const VARGAS: [u32; 10] = [1, 2, 3, 7, 9, 10, 12, 16, 30, 60];

pub(super) struct Vedic {
    lon: [f64; 9],
    retrograde: [bool; 9],
    lagna: usize,
}

impl Vedic {
    /// The Vedic chart of a sky; none without the rising sign and the nodes.
    pub(super) fn of(sky: &Sky) -> Option<Self> {
        let houses = sky.houses.as_ref()?;
        let node = houses.node?;
        let sidereal = |lon: f64| eph::norm(lon - sky.ayanamsa);
        let from = [SUN, MOON, MARS, MERCURY, JUPITER, VENUS, SATURN];
        let mut lon = [0.; 9];
        let mut retrograde = [true; 9];
        for (i, &p) in from.iter().enumerate() {
            lon[i] = sidereal(sky.lon[p]);
            retrograde[i] = sky.retrograde[p];
        }
        lon[RA] = sidereal(node);
        lon[KE] = eph::norm(lon[RA] + 180.);
        Some(Self {
            lon,
            retrograde,
            lagna: sign_of(sidereal(houses.ascendant)),
        })
    }

    pub(super) fn sign(&self, p: usize) -> usize {
        sign_of(self.lon[p])
    }
    /// A planet's whole-sign house, counted from the rising sign.
    pub(super) fn house(&self, p: usize) -> usize {
        (self.sign(p) + 12 - self.lagna) % 12 + 1
    }
    /// A planet's house counted from another's sign, the Moon's for one.
    pub(super) fn house_from(&self, p: usize, base: usize) -> usize {
        (self.sign(p) + 12 - self.sign(base)) % 12 + 1
    }
    pub(super) fn sign_of_house(&self, house: usize) -> usize {
        (self.lagna + house - 1) % 12
    }
    /// The lord of a house: the lord of its sign.
    pub(super) fn lord(&self, house: usize) -> usize {
        LORD[self.sign_of_house(house)]
    }
    /// The planets in a house, Rahu and Ketu among them.
    pub(super) fn in_house(&self, house: usize) -> Vec<usize> {
        (SU..=KE).filter(|&p| self.house(p) == house).collect()
    }
    /// Whether a planet casts its aspect on a sign (graha drishti).
    pub(super) fn aspects_sign(&self, p: usize, sign: usize) -> bool {
        let count = (sign + 12 - self.sign(p)) % 12 + 1;
        count == 7 || matches!((p, count), (MA, 4 | 8) | (JU, 5 | 9) | (SA, 3 | 10))
    }
    pub(super) fn aspects(&self, p: usize, q: usize) -> bool {
        self.aspects_sign(p, self.sign(q))
    }
    /// The angle of each of a planet's aspects, for how close one is.
    fn aspect_angles(p: usize) -> &'static [f64] {
        match p {
            MA => &[90., 180., 210.],
            JU => &[120., 180., 240.],
            SA => &[60., 180., 270.],
            _ => &[180.],
        }
    }

    pub(super) fn exalted(&self, p: usize) -> bool {
        EXALTED[p] == Some(self.sign(p))
    }
    pub(super) fn debilitated(&self, p: usize) -> bool {
        EXALTED[p].is_some_and(|e| (e + 6) % 12 == self.sign(p))
    }
    /// In its own sign or its moolatrikona.
    pub(super) fn own(&self, p: usize) -> bool {
        p <= SA && (LORD[self.sign(p)] == p || MOOLATRIKONA[p] == Some(self.sign(p)))
    }
    pub(super) fn in_enemy_sign(&self, p: usize) -> bool {
        p <= SA && ENEMIES[p].contains(&LORD[self.sign(p)])
    }
    pub(super) fn combust(&self, p: usize) -> bool {
        if p == SU || p > SA {
            return false;
        }
        let (direct, back) = COMBUST[p];
        let limit = if self.retrograde[p] { back } else { direct };
        eph::wrap(self.lon[p] - self.lon[SU]).abs() <= limit
    }
    /// A natural malefic within 6° in the same sign.
    pub(super) fn afflicted(&self, p: usize) -> bool {
        MALEFICS.iter().any(|&m| {
            m != p
                && self.sign(m) == self.sign(p)
                && eph::wrap(self.lon[m] - self.lon[p]).abs() <= 6.
        })
    }

    /// A planet's sign in one divisional chart.
    fn varga(&self, p: usize, n: u32) -> usize {
        let lon = self.lon[p];
        let sign = sign_of(lon);
        let deg = lon % 30.;
        // Aries, the first sign, is odd.
        let odd = sign.is_multiple_of(2);
        let part = |size: f64| (deg / size) as usize;
        match n {
            2 => {
                if odd == (deg < 15.) {
                    4
                } else {
                    3
                }
            }
            3 => (sign + 4 * part(10.)) % 12,
            7 => (if odd { sign } else { sign + 6 } + part(30. / 7.)) % 12,
            9 => (lon / (30. / 9.)) as usize % 12,
            10 => (if odd { sign } else { sign + 8 } + part(3.)) % 12,
            12 => (sign + part(2.5)) % 12,
            16 => ([0, 4, 8][sign % 3] + part(30. / 16.)) % 12,
            30 => {
                let bounds: [(f64, usize); 5] = if odd {
                    [(5., 0), (10., 10), (18., 8), (25., 2), (30., 6)]
                } else {
                    [(5., 1), (12., 5), (20., 11), (25., 9), (30., 7)]
                };
                bounds
                    .iter()
                    .find(|&&(end, _)| deg < end)
                    .map_or(bounds[4].1, |&(_, s)| s)
            }
            60 => (sign + part(0.5)) % 12,
            _ => sign,
        }
    }
    /// Whether a planet is in its own, exaltation or moolatrikona sign in the
    /// navamsa, the chart the classics read marriage from.
    pub(super) fn navamsa_dignified(&self, p: usize) -> bool {
        let s = self.varga(p, 9);
        p <= SA && (LORD[s] == p || EXALTED[p] == Some(s) || MOOLATRIKONA[p] == Some(s))
    }
    /// The Upapada lagna, the arudha of the 12th house (Rao, chapter 8):
    /// counted from the 12th sign to its lord, the same count again from
    /// the lord. A pada on the house itself or opposite it moves to the 10th
    /// from there.
    pub(super) fn upapada(&self) -> usize {
        let twelfth = self.sign_of_house(12);
        let lord = self.sign(LORD[twelfth]);
        let count = (lord + 12 - twelfth) % 12;
        let pada = (lord + count) % 12;
        if pada == twelfth || pada == (twelfth + 6) % 12 {
            (pada + 9) % 12
        } else {
            pada
        }
    }

    /// In how many of the ten divisional charts a planet stands in its own,
    /// exaltation or moolatrikona sign.
    pub(super) fn varga_count(&self, p: usize) -> usize {
        if p > SA {
            return 0;
        }
        VARGAS
            .iter()
            .filter(|&&n| {
                let s = self.varga(p, n);
                LORD[s] == p || EXALTED[p] == Some(s) || MOOLATRIKONA[p] == Some(s)
            })
            .count()
    }

    /// A planet's dignity and condition, in points.
    fn points(&self, p: usize) -> f64 {
        let mut points = 0.;
        if p <= SA {
            let lord = LORD[self.sign(p)];
            points += if self.exalted(p) {
                4.
            } else if self.debilitated(p) {
                -4.
            } else if self.own(p) {
                3.
            } else if FRIENDS[p].contains(&lord) {
                1.
            } else if ENEMIES[p].contains(&lord) {
                -1.
            } else {
                0.
            };
            if DIG[p] == self.house(p) {
                points += 2.;
            }
            if self.combust(p) {
                points -= 3.;
            }
            if (MA..=SA).contains(&p) && self.retrograde[p] {
                points += 1.;
            }
        }
        let house = self.house(p);
        points += if KENDRAS.contains(&house) || TRIKONAS.contains(&house) {
            2.
        } else if house == 11 || (house == 6 && (MALEFICS.contains(&p) || p == SU)) {
            // The 11th house of gains, and the 6th for a malefic, which
            // overcomes enemies there.
            1.
        } else if DUSTHANAS.contains(&house) {
            -2.
        } else {
            0.
        };
        if self.varga(p, 9) == self.sign(p) {
            points += 2.;
        }
        points
    }
    /// A planet's strength as a multiplier: 1 when it is neither helped nor
    /// harmed, from 0.5 to 1.5 by its points, raised a little for each
    /// divisional chart past the first where it is dignified.
    pub(super) fn bala(&self, p: usize) -> f64 {
        let lifted = 1. + 0.05 * self.varga_count(p).saturating_sub(1) as f64;
        (1. + self.points(p) / 12.).clamp(0.5, 1.5) * lifted.min(1.3)
    }

    /// "the Moon", "Jupiter".
    pub(super) fn named(p: usize, start: bool) -> String {
        match (p, start) {
            (SU | MO, true) => format!("The {}", NAMES[p]),
            (SU | MO, false) => format!("the {}", NAMES[p]),
            _ => NAMES[p].to_string(),
        }
    }
    /// "Jupiter in Cancer".
    pub(super) fn placed(&self, p: usize) -> String {
        format!("{} in {}", NAMES[p], SIGNS[self.sign(p)])
    }
    /// "Jupiter in Cancer, in your 4th house".
    pub(super) fn placed_house(&self, p: usize) -> String {
        format!(
            "{}, in your {} house",
            self.placed(p),
            super::ordinal(self.house(p))
        )
    }

    /// How closely two planets are joined, as Rao counts an association: in
    /// one sign, in each other's signs, or aspecting each other. Full within
    /// 6°, half at 30°. A one-way aspect counts at most two thirds.
    pub(super) fn joined(&self, a: usize, b: usize) -> Option<(f64, String)> {
        if a == b {
            return None;
        }
        let close = |off: f64| {
            if off <= 6. {
                1.
            } else {
                (1. - 0.5 * (off - 6.) / 24.).max(0.5)
            }
        };
        let apart = eph::norm(self.lon[b] - self.lon[a]);
        let off_for = |p: usize, angle_to: f64| {
            Self::aspect_angles(p)
                .iter()
                .map(|&angle| (eph::wrap(angle_to - angle)).abs())
                .fold(f64::MAX, f64::min)
        };
        let names = (Self::named(a, true), Self::named(b, false));
        if self.sign(a) == self.sign(b) {
            let off = eph::wrap(apart).abs();
            return Some((
                close(off),
                format!(
                    "{} and {} together in {}, {} apart.",
                    names.0,
                    names.1,
                    SIGNS[self.sign(a)],
                    degrees(off)
                ),
            ));
        }
        if LORD[self.sign(a)] == b && LORD[self.sign(b)] == a {
            return Some((
                1.,
                format!(
                    "{} in {} and {} in {}, each in the other's sign.",
                    names.0,
                    SIGNS[self.sign(a)],
                    names.1,
                    SIGNS[self.sign(b)]
                ),
            ));
        }
        let (ab, ba) = (self.aspects(a, b), self.aspects(b, a));
        let off = |from: usize, angle_to: f64| close(off_for(from, angle_to));
        match (ab, ba) {
            (true, true) => Some((
                off(a, apart).max(off(b, eph::norm(-apart))),
                format!(
                    "{} in {} and {} in {} aspect each other.",
                    names.0,
                    SIGNS[self.sign(a)],
                    names.1,
                    SIGNS[self.sign(b)]
                ),
            )),
            (true, false) => Some((
                off(a, apart) * 2. / 3.,
                format!(
                    "{} in {} aspects {} in {}.",
                    names.0,
                    SIGNS[self.sign(a)],
                    names.1,
                    SIGNS[self.sign(b)]
                ),
            )),
            (false, true) => Some((
                off(b, eph::norm(-apart)) * 2. / 3.,
                format!(
                    "{} in {} aspects {} in {}.",
                    Self::named(b, true),
                    SIGNS[self.sign(b)],
                    Self::named(a, false),
                    SIGNS[self.sign(a)]
                ),
            )),
            (false, false) => None,
        }
    }
    /// Two planets joined, as a finding: its closeness times their strength,
    /// less when a malefic sits on either.
    pub(super) fn yoga(&self, a: usize, b: usize) -> Option<Found> {
        let (close, detail) = self.joined(a, b)?;
        let afflicted = if self.afflicted(a) || self.afflicted(b) {
            0.85
        } else {
            1.
        };
        Some(Found {
            strength: close * (self.bala(a) * self.bala(b)).sqrt() * afflicted,
            detail,
        })
    }
}
