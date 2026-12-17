//! The player's optional response and any fighting companions of the opponent
//! belong to this particular fight. Forecasts use exactly these same methods.
use super::*;
use crate::platform::arcana::foes;
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::platform::arcana) struct Arena {
    pub(in crate::platform::arcana) wings: Vec<Foe>,
    pub(in crate::platform::arcana) answered: u8,
    /// Only a new mirror duel limits successful responses across rounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::platform::arcana) reactions: Option<u8>,
    pub(in crate::platform::arcana) severed: bool,
    pub(in crate::platform::arcana) wolf: bool,
    pub(in crate::platform::arcana) wolf_spent: bool,
    pub(in crate::platform::arcana) moth: bool,
    pub(in crate::platform::arcana) fire: bool,
    pub(in crate::platform::arcana) burning: bool,
    pub(in crate::platform::arcana) fog: bool,
    pub(in crate::platform::arcana) locked: bool,
    pub(in crate::platform::arcana) storm: bool,
    pub(in crate::platform::arcana) storm_spent: u8,
    pub(in crate::platform::arcana) veil: bool,
    pub(in crate::platform::arcana) seed: u8,
    pub(in crate::platform::arcana) guest: bool,
    pub(in crate::platform::arcana) gift: bool,
    pub(in crate::platform::arcana) ghost: bool,
    pub(in crate::platform::arcana) dodge: i16,
    pub(in crate::platform::arcana) message: Option<String>,
    pub(in crate::platform::arcana) transformed: bool,
    #[serde(default)]
    pub(in crate::platform::arcana) first_light: bool,
    #[serde(default)]
    pub(in crate::platform::arcana) arrival: Option<u8>,
    #[serde(default)]
    pub(in crate::platform::arcana) promoted: bool,
    // Used only between resolving a reply and constructing its loss report.
    #[serde(skip)]
    pub(in crate::platform::arcana) fatal_reply: bool,
    #[serde(default)]
    pub(in crate::platform::arcana) strained: bool,
}
impl Arena {
    pub(in crate::platform::arcana) fn formation(&self, round: u8) -> u8 {
        if self.storm {
            (round.wrapping_add(self.seed)) % 3
        } else {
            0
        }
    }
    fn strength(&self, wing: &Foe, round: u8, warded: bool) -> i16 {
        let beat = usize::from(round) + wing.sort + usize::from(self.seed);
        if warded || self.arrival == Some(round) {
            0
        } else if beat.is_multiple_of(3) {
            2
        } else {
            1
        }
    }
    pub(in crate::platform::arcana) fn impact(&mut self, index: usize, amount: i16) {
        if let Some(wing) = self.wings.get_mut(index) {
            wing.hp = (wing.hp - amount).max(0);
            let name = wing.sort().name;
            self.message = Some(if wing.hp == 0 {
                format!("{name} falls")
            } else {
                format!("{name} · −{amount} Health")
            });
        }
        self.wings.retain(|wing| wing.hp > 0);
    }
    pub(in crate::platform::arcana) fn reflection(&self, round: u8) -> u8 {
        (self.seed.wrapping_add(round)) % 2
    }
}
impl Fight {
    pub(in crate::platform::arcana) fn field_wire(&self, kit: &Kit) -> Option<Value> {
        let a = self.arena.as_deref()?;
        let hidden = self.intent_obscured(kit);
        let wings = a
            .wings
            .iter()
            .map(|w| {
                json!({"id":w.sort().id,"name":w.sort().name,"hp":w.hp,"maxHP":w.max_hp,
                   "damage": (!hidden).then(|| a.strength(w,self.round,self.tarot_veil>0))})
            })
            .collect::<Vec<_>>();
        let moving = a.formation(self.round);
        let mut field = json!({
           "foes":wings, "round":self.round,
           "arriving":a.first_light.then_some(!a.wings.is_empty() && a.arrival==Some(self.round)),
           "respond": a.answered != self.round && a.reactions != Some(0),
           "sever": !a.severed && !self.tarot_delay && !self.foe.interrupted,
           "attacking": self.coming(kit).0.hits > 0,
           "wolf":a.wolf && !a.wolf_spent,"moth":a.moth && a.veil,
           "fog":a.fog,"shadow":a.reflection(self.round),"fire":a.fire,
           "ignited":a.burning,"chains":a.locked,
           "storm":a.storm, "wind":moving,
           "opening":a.storm && a.storm_spent!=self.round && moving!=0,
           "visitor":a.guest && !a.gift && self.hp>3,"spirit":a.ghost,
           "message":a.message,"second":a.transformed
        });
        if let Some(left) = a.reactions {
            field["reactionsLeft"] = left.into();
        }
        Some(field)
    }
    pub(in crate::platform::arcana) fn promote_survivor(&mut self) -> bool {
        let Some(arena) = self.arena.as_deref_mut() else {
            return false;
        };
        if arena.wings.is_empty() {
            return false;
        }
        self.foe = arena.wings.remove(0);
        arena.promoted = true;
        self.foe_counter = 0;
        self.tarot_delay = arena.arrival == Some(self.round);
        self.action_taken = false;
        self.over = None;
        arena.message = Some(format!("{} takes the lead", self.foe.sort().name));
        true
    }
    pub(super) fn arrival_delay(&self) -> bool {
        self.arena
            .as_ref()
            .is_some_and(|a| a.promoted && a.arrival == Some(self.round))
    }

    /// Attribute the finishing attack to a side enemy, even if it has
    /// already taken the lead. A full-size enemy never gets this hint.
    pub(in crate::platform::arcana) fn flank_loss(&self) -> Option<(&'static str, i16)> {
        let a = self.arena.as_ref()?;
        if !a.fatal_reply {
            return None;
        }
        let blow = self.tally.last_blow.as_deref()?;
        if let Some(wing) = a.wings.iter().find(|w| w.sort().name == blow) {
            return Some((wing.sort().name, wing.hp));
        }
        let was_lead = a.promoted && self.foe.max_hp <= 4 && self.foe.hp > 0;
        was_lead.then(|| (self.foe.sort().name, self.foe.hp))
    }

    pub(in crate::platform::arcana) fn reveal_shadow(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        self.transit_reveal(kit, true, out);
    }
    pub(super) fn evade(&self, blows: &mut [i16]) {
        let mut left = self.arena.as_ref().map_or(0, |a| a.dodge);
        for n in blows {
            let saved = left.min(*n);
            *n -= saved;
            left -= saved;
        }
    }
    pub(in crate::platform::arcana) fn company_hits(&self) -> Vec<i16> {
        let Some(a) = self.arena.as_deref() else {
            return Vec::new();
        };
        a.wings
            .iter()
            .map(|w| a.strength(w, self.round, self.tarot_veil > 0))
            .collect()
    }
    pub(super) fn flank(&mut self, mut struck: Struck, out: &mut Vec<Event>) -> Struck {
        let Some(arena) = self.arena.as_deref() else {
            return struck;
        };
        for w in &arena.wings {
            let n = arena.strength(w, self.round, self.tarot_veil > 0);
            if self.hp <= 0 {
                break;
            }
            if n == 0 {
                continue;
            }
            name(out, What::FoeActs, w.sort().name);
            self.tally.last_blow = Some(w.sort().name.into());
            let kept = n.min(self.block);
            self.block -= kept;
            self.hp -= n - kept;
            struck.attacked = true;
            struck.blocked |= kept > 0;
            struck.thrown += n;
            struck.lost += n - kept;
            if kept > 0 {
                tell(out, What::Blocked, kept);
            }
            tell(out, What::Hurt, n - kept);
        }
        if let Some(a) = &mut self.arena {
            a.dodge = 0;
            a.message = None;
        }
        self.rescue(out);
        if let Some(a) = &mut self.arena {
            a.fatal_reply = self.hp <= 0;
        }
        struck
    }
    pub(super) fn rescue(&mut self, out: &mut Vec<Event>) -> bool {
        if self.hp > 0 {
            return false;
        }
        let Some(a) = self.arena.as_deref_mut() else {
            return false;
        };
        if !a.ghost {
            return false;
        }
        a.ghost = false;
        self.hp = 1;
        a.message = Some("The visitor gives her last breath · 1 Health".into());
        tell(out, What::Heal, 1);
        true
    }
    pub(super) fn living_strike(&mut self, card: Card, spell: bool, out: &mut Vec<Event>) {
        let Some(a) = &mut self.arena else { return };
        let ignite = a.fire && card == Card::Strike && self.before == Some(Card::Strike);
        a.burning = ignite;
        // On the learning road Saturn can catch the player once per fight.
        // Breaking the links still works after a mistake and never costs Energy.
        let shackled = a.locked && spell && (!a.first_light || !a.strained);
        if shackled {
            a.strained = true;
        }
        let first = a.first_light;
        if ignite {
            let boost = if first { 1 } else { 2 };
            a.message = Some(format!("Mars ignites · +{boost} Attack"));
            self.ready(boost, out);
        }
        if shackled {
            let change = (PRESSURE_MOST.saturating_sub(self.pressure)).min(1);
            self.pressure += change;
            if change > 0 {
                tell(out, What::Pressure, i16::from(change));
            }
        }
    }
    pub(super) fn check_guardian_form(&mut self, out: &mut Vec<Event>) {
        if self.foe.sort().rank != foes::Rank::Guardian || self.foe.hp * 2 > self.foe.max_hp {
            return;
        }
        let Some(a) = self.arena.as_mut() else { return };
        if a.transformed {
            return;
        }
        a.transformed = true;
        self.foe.hp = self.foe.hp.max(1);
        self.foe.turned = true;
        self.foe.step = 0;
        let mut echo = Foe::new(
            if self.foe.sort == foes::MASK {
                foes::MOTH
            } else {
                foes::WISP
            },
            100,
            0,
        );
        echo.hp = 4;
        echo.max_hp = 4;
        // A player can cross half health with their last Energy. In the first
        // chapter the newcomer then waits through this reply, leaving a fresh
        // reaction at the start of the next round. No extra casts are minted.
        if a.first_light {
            a.arrival = Some(self.round);
        }
        a.wings.push(echo);
        a.message = Some("The second face awakens · a shadow joins".into());
        name(out, What::FoeActs, "The second face awakens");
    }
}
