//! Game interpretations of real transit identities. Planet = rhythm/force,
//! natal point = resource, aspect = who receives it and at what cost.
//! These are declared game rules, not predictions about a member's health.
use super::Aspect;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Transit {
    pub aspect: Aspect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    Flow,
    Test,
    Face,
    Meet,
}

impl Transit {
    pub(crate) fn valid(self) -> bool {
        self.aspect.planet < 10 && self.aspect.point < 10 && self.aspect.kind < 5
    }
    pub(crate) fn id(self) -> String {
        format!(
            "transit-{}-{}-{}",
            self.aspect.planet, self.aspect.point, self.aspect.kind
        )
    }
    pub(crate) fn arrival(self) -> Arrival {
        match self.aspect.kind {
            1 | 3 => Arrival::Flow,
            2 => Arrival::Test,
            4 => Arrival::Face,
            _ => Arrival::Meet,
        }
    }
    pub(crate) fn word(self) -> &'static str {
        match self.arrival() {
            Arrival::Flow => "flows to",
            Arrival::Test => "tests",
            Arrival::Face => "faces",
            Arrival::Meet => "meets",
        }
    }
    pub(crate) fn challenging(self) -> bool {
        matches!(self.arrival(), Arrival::Test | Arrival::Face)
    }
    pub(crate) fn name(self) -> String {
        let names = crate::ephemeris::PLANETS;
        format!(
            "{} {} your {}",
            names[usize::from(self.aspect.planet)],
            self.word(),
            names[usize::from(self.aspect.point)]
        )
    }
    pub(crate) fn domain(self) -> &'static str {
        match self.aspect.point {
            0 => "Vitality",
            1 => "Pressure",
            2 => "Energy and intent",
            3 => "Grace",
            4 => "Strike",
            5 => "Gifts",
            6 => "Guard and Block",
            7 => "Counter",
            8 => "Wards and intent",
            _ => "Transformation",
        }
    }
    /// The planet's rhythm is independent of the natal resource it touches.
    pub(crate) fn pulse(
        self,
        round: u8,
        guarded: bool,
        grounded: bool,
        changed: bool,
        weak_foe: bool,
        strained: bool,
    ) -> bool {
        match self.aspect.planet {
            0 | 4 => true,             // sunlight and heat are steady
            1 => round % 2 == 1,       // a lunar ebb and flow
            2 => round <= 3,           // quick opening, then quiet
            3 => guarded || grounded,  // ease follows a defensive beat
            5 => round % 3 == 1,       // a larger, slower pulse
            6 => guarded,              // weight is held by structure
            7 => changed,              // a changed pattern releases it
            8 => grounded || weak_foe, // clarity or a softened opponent
            _ => strained,             // transformation needs something to change
        }
    }
    pub(crate) fn magnitude(self) -> i16 {
        if self.aspect.planet == 5 { 2 } else { 1 }
    }
    pub(crate) fn cadence(self) -> &'static str {
        match self.aspect.planet {
            0 => "The Sun's force is available every round.",
            1 => "The Moon's force rises on odd-numbered rounds.",
            2 => "Mercury quickens the first three rounds.",
            3 => "Venus opens after Guard or Ground in this or the previous round.",
            4 if self.arrival() == Arrival::Face => "Mars gives the enemy this force every round.",
            4 => "Mars adds 1 damage to your first Attack each round.",
            5 => "Jupiter doubles the resource pulse on rounds 1, 4, 7 and so on.",
            6 => "Saturn opens after Guard in this or the previous round.",
            7 => "Uranus opens when an action changes the preceding action.",
            8 => {
                "Neptune opens after Ground in this or the previous round, or against a Weak enemy."
            }
            _ => "Pluto opens while you hold Pressure or have half HP or less.",
        }
    }
    pub(crate) fn fog(self) -> bool {
        (self.aspect.planet == 8 && self.aspect.point == 2 && self.arrival() == Arrival::Test)
            || (self.aspect.point == 8 && self.arrival() == Arrival::Face)
    }
    pub(crate) fn empowers_enemy_hit(self) -> bool {
        self.arrival() == Arrival::Face
            && (matches!(self.aspect.point, 2 | 4) || self.aspect.planet == 4)
    }
    pub(crate) fn rule(self) -> String {
        if self.aspect.planet == 4 && self.aspect.point == 1 && self.arrival() == Arrival::Test {
            return "The heart runs hot. Each Strike gains 1 damage; the second Strike of a round attempts 1 Pressure. A turn containing Ground and Strike has no repeated-Strike cost.".into();
        }
        if self.aspect.planet == 6 && self.aspect.point == 6 && self.arrival() == Arrival::Flow {
            return "Your walls hold. Half of unused Block survives into the next round, up to 6. Your first Guard also gains 1 Block.".into();
        }
        if self.fog() {
            if self.aspect.point == 2 {
                return "Fog on the road. The enemy's action remains visible, but its exact damage is hidden until Ground is used. Clarity lasts through this round and the next. The automatic hero grounds first to reveal it. The first Ground of the fight refunds 1 Energy, allowing a following Signature; later rounds receive no refund.".into();
            }
            let bonus = if self.empowers_enemy_hit() {
                " The enemy’s first hit each round also gains 1 damage. Steady cancels that bonus for this round only."
            } else {
                ""
            };
            return format!(
                "Fog hides the enemy’s damage. Steady reveals it through the next round.{bonus}"
            );
        }
        let resource = if self.arrival() == Arrival::Face {
            match self.aspect.point {
                0 => "The enemy recovers up to 1 HP before acting.",
                1 => "An enemy hit that gets through attempts 1 Pressure.",
                2 | 4 => "The enemy's first hit gains 1 damage.",
                3 => "The enemy gains 1 Block after acting.",
                5 => "After one of your gifts fires, the enemy gains 1 Block when it acts.",
                6 => "The enemy gains 2 Block after acting.",
                7 => "The enemy readies a 1-damage counter for your next attack.",
                8 => "Exact enemy damage is veiled; Ground reveals this round and the next.",
                _ => "At half HP or less, the enemy recovers up to 1 HP before acting.",
            }
        } else {
            match self.aspect.point {
                0 => {
                    "Your first Ground each round restores up to 1 HP; healing above the fight limit becomes Block."
                }
                1 if self.arrival() == Arrival::Test => {
                    "Your first Strike each round converts up to 1 Pressure into 2 Prepared."
                }
                1 => "Your first Strike each round releases 1 Pressure.",
                2 => {
                    "Your first Ground in the fight refunds 1 Energy, allowing a following Signature in the same turn."
                }
                3 => "Your first Guard each round builds 1 Grace.",
                4 => "Your first Strike each round gains 1 damage.",
                5 => "The first action each round on which a gift fires builds 1 Prepared.",
                6 => "Your first Guard each round adds 1 Block.",
                7 => {
                    "Your first Strike after Guard or Ground each round readies a 2-damage counter."
                }
                8 => "Your first Ground each round adds 1 Block and clears the round's fog.",
                _ => "Your first Signature each round converts up to 1 Pressure into 2 Prepared.",
            }
        };
        let arrival = match self.arrival() {
            Arrival::Flow => "The resource arrives freely.",
            Arrival::Test => {
                "Receiving the resource attempts 1 Pressure unless Ground has already been used this round. All sky costs share a cap of 1 Pressure per round."
            }
            Arrival::Face => {
                "The force is on the other side. Ground in this round prevents its resource gain and extra damage."
            }
            Arrival::Meet => {
                "If available, 1 Prepared is consumed to strengthen the resource pulse by 2. Without it, the normal pulse still works."
            }
        };
        let bonus = if self.empowers_enemy_hit() && !matches!(self.aspect.point, 2 | 4) {
            " The enemy’s first hit each round also gains 1 damage."
        } else {
            ""
        };
        format!("{resource}{bonus} {} {arrival}", self.cadence())
    }
    pub(crate) fn response(self) -> &'static str {
        if self.fog() {
            "Ground reveals exact intent through this round and the next. The automatic fighter grounds first while intent is veiled, then chooses its remaining action from the revealed state. No transit changes the stored birthchart."
        } else if self.challenging() {
            "Ground can quiet the cost or the opposing force. Block, preparation and gifts still work under a difficult sky. The snapshot remains fixed for this adventure."
        } else {
            "Resource caps still apply. The actual gain and its named transit appear in the journal. The snapshot remains fixed for this adventure."
        }
    }
}

/// A bounded, deterministic selection of distinct real aspects. Duplicate
/// conditions are allowed: Mars to Moon and Mars to Saturn are different.
pub(crate) fn choose(aspects: impl IntoIterator<Item = Aspect>) -> Vec<Transit> {
    let mut aspects: Vec<_> = aspects
        .into_iter()
        .map(|aspect| Transit { aspect })
        .filter(|t| t.valid())
        .collect();
    aspects.sort_by_key(|t| (t.aspect.orb, t.aspect.planet, t.aspect.point, t.aspect.kind));
    let mut chosen: Vec<Transit> = Vec::new();
    for transit in aspects {
        if chosen.len() == 3 {
            break;
        }
        if chosen.iter().any(|t| t.id() == transit.id()) {
            continue;
        }
        if transit.challenging() && chosen.iter().filter(|t| t.challenging()).count() >= 2 {
            continue;
        }
        chosen.push(transit);
    }
    chosen
}
