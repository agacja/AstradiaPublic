//! Compositional sky hooks. Ordinary events mutate the presentation; the
//! attributed event explains the same mutation and never applies it twice.
use super::*;
use crate::platform::arcana::sky::{Arrival, Transit};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::platform::arcana) struct TransitEffect {
    pub effect_id: String,
    pub stat: &'static str,
    pub delta: i16,
    pub attempted_delta: i16,
    pub status: SkyStatus,
}

fn report(
    out: &mut Vec<Event>,
    transit: Transit,
    stat: &'static str,
    delta: i16,
    attempted: i16,
    mitigated: bool,
) {
    out.push(Event {
        what: What::TransitEffect,
        effect: None,
        amount: 0,
        note: None,
        sky: None,
        transit: Some(TransitEffect {
            effect_id: transit.id(),
            stat,
            delta,
            attempted_delta: attempted,
            status: if delta != 0 {
                SkyStatus::Applied
            } else if mitigated {
                SkyStatus::Mitigated
            } else {
                SkyStatus::Capped
            },
        }),
    });
}

impl Kit {
    pub(in crate::platform::arcana) fn energy_cap(&self) -> u8 {
        if self
            .transits
            .iter()
            .any(|t| t.aspect.point == 2 && t.arrival() != Arrival::Face)
        {
            3
        } else {
            ENERGY
        }
    }
}

impl Fight {
    fn transit_pulse(&self, transit: Transit, card: Option<Card>, previous: Option<Card>) -> bool {
        let holds =
            |want| card == Some(want) || self.played.contains(&want) || self.last.contains(&want);
        transit.pulse(
            self.round,
            holds(Card::Guard),
            holds(Card::Ground),
            card.is_some() && card != previous,
            self.foe.weak,
            self.hp * 2 <= self.max_hp || self.pressure > 0,
        )
    }
    pub(super) fn transit_awake(&self, kit: &Kit, card: Card) -> u8 {
        kit.transits
            .iter()
            .take(3)
            .enumerate()
            .fold(0, |mask, (index, transit)| {
                if transit.valid() && self.transit_pulse(*transit, Some(card), self.before) {
                    mask | (1 << index)
                } else {
                    mask
                }
            })
    }
    fn opposing_pulse(&self, transit: Transit) -> bool {
        let card = self.played.last().copied();
        let previous = if self.played.len() > 1 {
            self.played.get(self.played.len() - 2).copied()
        } else {
            self.last.last().copied()
        };
        self.transit_pulse(transit, card, previous)
    }
    pub(super) fn transit_opposition_awake(&self, kit: &Kit) -> u8 {
        kit.transits
            .iter()
            .take(3)
            .enumerate()
            .fold(0, |mask, (index, transit)| {
                if transit.valid()
                    && transit.arrival() == Arrival::Face
                    && self.opposing_pulse(*transit)
                {
                    mask | (1 << index)
                } else {
                    mask
                }
            })
    }
    pub(in crate::platform::arcana) fn intent_obscured(&self, kit: &Kit) -> bool {
        !(self.mirror_rules && self.tarot_delay)
            && self.intent().hits > 0
            && self.transit_clarity == 0
            && !self.played.contains(&Card::Ground)
            && kit.transits.iter().any(|t| t.valid() && t.fog())
    }
    pub(super) fn transit_visibility(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        if self.transit_fog_reported || !self.intent_obscured(kit) {
            return;
        }
        self.transit_fog_reported = true;
        for &transit in kit.transits.iter().filter(|t| t.valid() && t.fog()) {
            report(out, transit, "visibility", -1, -1, false);
        }
    }
    /// Steady, the High Priestess and Lantern Ray all lift the same fog.
    /// Extending an already clear view must not report a second reveal.
    pub(super) fn transit_reveal(&mut self, kit: &Kit, spell: bool, out: &mut Vec<Event>) {
        let revealed = self.intent_obscured(kit);
        if spell {
            self.transit_clarity = 2;
        }
        for &transit in kit.transits.iter().filter(|t| t.valid() && t.fog()) {
            self.transit_clarity = 2;
            if revealed {
                report(out, transit, "visibility", 1, 1, false);
            }
        }
    }
    fn transit_pressure(
        &mut self,
        kit: &Kit,
        transit: Transit,
        mitigate: bool,
        out: &mut Vec<Event>,
    ) {
        if mitigate {
            report(out, transit, "pressure", 0, 1, true);
            return;
        }
        if self.now & R_SKY != 0 {
            report(out, transit, "pressure", 0, 1, false);
            return;
        }
        self.now |= R_SKY;
        let before = self.pressure;
        self.press(kit, 1, out);
        let delta = i16::from(self.pressure - before);
        if delta > 0 {
            self.tally.sky_pressed = self.tally.sky_pressed.saturating_add(1);
            tell(out, What::Pressure, delta);
        }
        report(out, transit, "pressure", delta, 1, false);
    }
    /// Conjunction channels a held resource, never an unavailable one.
    fn transit_strength(&mut self, transit: Transit, out: &mut Vec<Event>) -> i16 {
        let mut amount = transit.magnitude();
        if transit.arrival() == Arrival::Meet && self.prepared > 0 {
            self.prepared -= 1;
            tell(out, What::Prepared, -1);
            report(out, transit, "prepared", -1, -1, false);
            amount += 2;
        }
        amount
    }
    pub(super) fn transit_strike(
        &mut self,
        kit: &Kit,
        first: bool,
        second: bool,
        out: &mut Vec<Event>,
    ) -> i16 {
        let mut bonus = 0;
        for (index, &transit) in kit.transits.iter().take(3).enumerate() {
            if !transit.valid() || transit.arrival() == Arrival::Face {
                continue;
            }
            let hot_moon = transit.aspect.planet == 4
                && transit.aspect.point == 1
                && transit.arrival() == Arrival::Test;
            // Mars has a visible force of its own; its natal target still
            // controls the resource. The Moon test is deliberately rhythmic.
            if transit.aspect.planet == 4 && (first || hot_moon) {
                bonus += 1;
                self.tally.sky_helped = self.tally.sky_helped.saturating_add(1);
                report(out, transit, "damage", 1, 1, false);
            }
            if hot_moon {
                if second {
                    self.transit_pressure(kit, transit, self.played.contains(&Card::Ground), out);
                }
                continue;
            }
            if transit.aspect.point != 4
                || !first
                || !self.transit_pulse(transit, Some(Card::Strike), self.before)
            {
                continue;
            }
            self.transit_used |= 1 << index;
            let amount = self.transit_strength(transit, out);
            bonus += amount;
            self.tally.sky_helped = self.tally.sky_helped.saturating_add(1);
            report(out, transit, "damage", amount, amount, false);
            if transit.arrival() == Arrival::Test {
                self.transit_pressure(kit, transit, self.played.contains(&Card::Ground), out);
            }
        }
        bonus
    }

    pub(super) fn transit_after_action(
        &mut self,
        kit: &Kit,
        card: Card,
        previous: Option<Card>,
        fired_before: usize,
        awake: u8,
        out: &mut Vec<Event>,
    ) {
        for (index, &transit) in kit.transits.iter().take(3).enumerate() {
            if !transit.valid() || transit.arrival() == Arrival::Face {
                continue;
            }
            if transit.aspect.planet == 4
                && transit.aspect.point == 1
                && transit.arrival() == Arrival::Test
            {
                continue;
            }
            let already = self.transit_used & (1 << index) != 0;
            let trigger = match transit.aspect.point {
                0 | 2 | 8 => card == Card::Ground,
                1 => card == Card::Strike,
                3 | 6 => card == Card::Guard,
                4 => false, // part of the damage calculation, not after it
                5 => self.fired.len() > fired_before,
                7 => card == Card::Strike && matches!(previous, Some(Card::Guard | Card::Ground)),
                _ => card == Card::Signature && self.pressure > 0,
            };
            if !trigger || already || awake & (1 << index) == 0 {
                continue;
            }
            if transit.aspect.point == 2 && self.transit_energy & (1 << index) != 0 {
                continue;
            }
            self.transit_used |= 1 << index;
            let amount = self.transit_strength(transit, out);
            let mut received = 0;
            match transit.aspect.point {
                0 => {
                    let (hp, block) = (self.hp, self.block);
                    self.mend(amount, out);
                    received = self.hp - hp + self.block - block;
                    report(out, transit, "heal", self.hp - hp, amount, false);
                    if self.block > block {
                        report(
                            out,
                            transit,
                            "block",
                            self.block - block,
                            amount - (self.hp - hp),
                            false,
                        );
                    }
                }
                1 => {
                    let eased = self.ease(amount as u8, out);
                    received = i16::from(eased);
                    report(out, transit, "pressure", -received, -amount, false);
                    if transit.arrival() == Arrival::Test && eased > 0 {
                        let before = self.prepared;
                        self.ready(eased.saturating_mul(2), out);
                        let gained = i16::from(self.prepared - before);
                        received += gained;
                        report(
                            out,
                            transit,
                            "prepared",
                            gained,
                            i16::from(eased) * 2,
                            false,
                        );
                    }
                }
                2 => {
                    self.transit_energy |= 1 << index;
                    let before = self.energy;
                    self.energy = self
                        .energy
                        .saturating_add(amount as u8)
                        .min(kit.energy_cap());
                    received = i16::from(self.energy - before);
                    if received > 0 {
                        tell(out, What::Energy, received);
                    }
                    report(out, transit, "energy", received, amount, false);
                }
                3 => {
                    let before = self.grace;
                    self.grace = self.grace.saturating_add(amount as u8).min(GRACE_FULL);
                    received = i16::from(self.grace - before);
                    if received > 0 {
                        tell(out, What::Grace, received);
                    }
                    report(out, transit, "grace", received, amount, false);
                }
                5 => {
                    let before = self.prepared;
                    self.ready(amount as u8, out);
                    received = i16::from(self.prepared - before);
                    report(out, transit, "prepared", received, amount, false);
                }
                6 | 8 => {
                    let before = self.block;
                    self.shield(amount, out);
                    received = self.block - before;
                    report(out, transit, "block", received, amount, false);
                }
                7 => {
                    let before = self.counter;
                    self.counter = self.counter.max((amount * 2).min(6));
                    received = self.counter - before;
                    if received > 0 {
                        tell(out, What::Counter, received);
                    }
                    report(out, transit, "counter", received, amount * 2, false);
                }
                9 => {
                    let eased = self.ease(amount as u8, out);
                    let before = self.prepared;
                    self.ready(eased.saturating_mul(2), out);
                    received = i16::from(eased) + i16::from(self.prepared - before);
                    report(out, transit, "pressure", -i16::from(eased), -amount, false);
                    report(
                        out,
                        transit,
                        "prepared",
                        i16::from(self.prepared - before),
                        i16::from(eased) * 2,
                        false,
                    );
                }
                _ => {}
            }
            if received > 0 {
                self.tally.sky_helped = self.tally.sky_helped.saturating_add(1);
                if transit.arrival() == Arrival::Test {
                    self.transit_pressure(kit, transit, self.played.contains(&Card::Ground), out);
                }
            }
        }
    }

    pub(super) fn transit_enemy_damage(&self, kit: &Kit) -> i16 {
        if self.played.contains(&Card::Ground) {
            return 0;
        }
        kit.transits
            .iter()
            .take(3)
            .filter(|t| t.valid() && t.arrival() == Arrival::Face && self.opposing_pulse(**t))
            .filter(|t| t.empowers_enemy_hit())
            .map(|t| t.magnitude())
            .sum::<i16>()
            .min(3)
    }
    pub(super) fn transit_enemy_start(&mut self, kit: &Kit, attacking: bool, out: &mut Vec<Event>) {
        let grounded = self.played.contains(&Card::Ground);
        let mut remaining_damage = 3;
        for &transit in kit.transits.iter().take(3) {
            if !transit.valid()
                || transit.arrival() != Arrival::Face
                || !self.opposing_pulse(transit)
            {
                continue;
            }
            let amount = transit.magnitude();
            if transit.empowers_enemy_hit() && attacking {
                let delta = if grounded {
                    0
                } else {
                    amount.min(remaining_damage)
                };
                remaining_damage -= delta;
                report(out, transit, "enemyDamage", delta, amount, grounded);
            }
            if transit.aspect.point == 0
                || (transit.aspect.point == 9 && self.foe.hp * 2 <= self.foe.max_hp)
            {
                let before = self.foe.hp;
                if !grounded {
                    self.foe.hp = (self.foe.hp + amount).min(self.foe.max_hp);
                }
                let delta = self.foe.hp - before;
                if delta > 0 {
                    tell(out, What::FoeHeal, delta);
                }
                report(out, transit, "foeHeal", delta, amount, grounded);
            }
        }
    }
    pub(super) fn transit_enemy_after(
        &mut self,
        kit: &Kit,
        struck: Struck,
        awake: u8,
        out: &mut Vec<Event>,
    ) {
        let grounded = self.played.contains(&Card::Ground);
        for (index, &transit) in kit.transits.iter().take(3).enumerate() {
            if !transit.valid() || transit.arrival() != Arrival::Face || awake & (1 << index) == 0 {
                continue;
            }
            let amount = transit.magnitude();
            match transit.aspect.point {
                1 if struck.attacked => {
                    self.transit_pressure(kit, transit, grounded || struck.lost == 0, out)
                }
                3 | 6 | 5 if transit.aspect.point != 5 || !self.fired.is_empty() => {
                    let wanted = amount * if transit.aspect.point == 6 { 2 } else { 1 };
                    let before = self.foe.block;
                    if !grounded {
                        self.foe.block += wanted.min((BLOCK_MOST - self.foe.block).max(0));
                    }
                    let delta = self.foe.block - before;
                    if delta > 0 {
                        tell(out, What::FoeBlock, delta);
                    }
                    report(out, transit, "foeBlock", delta, wanted, grounded);
                }
                7 => {
                    let before = self.foe_counter;
                    if !grounded {
                        self.foe_counter = self.foe_counter.max(amount);
                    }
                    report(
                        out,
                        transit,
                        "enemyCounter",
                        self.foe_counter - before,
                        amount,
                        grounded,
                    );
                }
                _ => {}
            }
        }
    }
    pub(super) fn transit_retained_block(&self, kit: &Kit) -> (i16, Option<Transit>) {
        let transit = kit
            .transits
            .iter()
            .find(|t| {
                t.valid()
                    && t.aspect.planet == 6
                    && t.aspect.point == 6
                    && t.arrival() == Arrival::Flow
            })
            .copied();
        (
            if transit.is_some() {
                (self.block / 2).clamp(0, 6)
            } else {
                0
            },
            transit,
        )
    }
    pub(super) fn transit_begin(
        &mut self,
        kept: i16,
        source: Option<Transit>,
        out: &mut Vec<Event>,
    ) {
        self.transit_used = 0;
        self.transit_fog_reported = false;
        self.transit_clarity = self.transit_clarity.saturating_sub(1);
        if let Some(transit) = source {
            self.shield(kept, out);
            if kept > 0 {
                self.tally.sky_helped = self.tally.sky_helped.saturating_add(1);
            }
            report(out, transit, "block", kept, kept, false);
        }
    }
}
