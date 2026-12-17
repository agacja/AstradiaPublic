//! The defending avatar follows its own plan between casts. Each side
//! receives the same one-use hand, independent of collection or chapter.
use super::*;

pub(super) struct Reply {
    pub title: &'static str,
    pub opening: Option<Tactic>,
    pub rest: &'static [Card],
}

impl Fight {
    pub(in crate::platform::arcana) fn lend_duel_hand(&mut self, kit: &mut Kit) {
        let Some(rival) = &mut self.rival else { return };
        for side in [kit, &mut rival.kit] {
            side.tarot = vec![
                Tarot::Tower,
                Tarot::Justice,
                Tarot::HighPriestess,
                Tarot::Strength,
                Tarot::Star,
                Tarot::Wheel,
            ];
            side.equipment.attack = Some(Equipment::EmberWand);
        }
        if let Some(arena) = &mut self.arena {
            arena.reactions = Some(3);
        }
        // The original defender HP was balanced before loaned techniques
        // and reactions. Keep the talent bonus while softening the outliers
        // in the 22×22 opening-spell benchmark (see mirror_duel_tests).
        let adjustment = match rival.kit.avatar {
            MAGICIAN | LOVERS | STRENGTH | TEMPERANCE | TOWER => -4,
            EMPEROR | CHARIOT | WHEEL => 4,
            _ => 0,
        };
        self.foe.max_hp += adjustment;
        self.foe.hp = self.foe.max_hp;
        rival.fight.hp = self.foe.hp;
        rival.fight.max_hp = self.foe.max_hp;
        self.mirror_rules = true;
        rival.fight.mirror_rules = true;
        self.rival_ward();
    }

    /// The mirror spends its three reactions on rounds one, three and five.
    /// Both Shield and Counter are already visible when the player chooses.
    pub(super) fn rival_ward(&mut self) {
        if self.rival.is_some() && self.mirror_rules && matches!(self.round, 1 | 3 | 5) {
            self.foe.block = (self.foe.block + 2).min(BLOCK_MOST);
            self.foe_counter = self.foe_counter.max(3);
        }
    }

    /// The upcoming cast is fixed before the player acts. Skipping a turn
    /// advances the bout clock, so a severed spell cannot immediately repeat.
    /// No choice here reads the challenger's current play, hand or shield.
    pub(super) fn duel_reply(&self, kit: &Kit, plan: &[u8], round: u8) -> Reply {
        let step = usize::from(self.round.saturating_sub(1)) % plan.len().max(1);
        let turn = TURNS[usize::from(plan.get(step).copied().unwrap_or(0)) % TURNS.len()];
        let ordinary = Reply {
            title: turn.0,
            opening: None,
            rest: turn.1,
        };
        if !self.mirror_rules {
            return ordinary;
        }
        // Charged signatures take priority. Their names are shown before
        // the challenger moves, just like the uncharged opening signature.
        if self.grace == GRACE_FULL || (round == 1 && turn.1 == [Card::Signature]) {
            return Reply {
                title: super::super::roster::of(kit.avatar).signature,
                opening: None,
                rest: &[Card::Signature],
            };
        }
        let (cast, title) = match round {
            1 => (Tactic::TarotStrength, "Tame the Lion + Attack"),
            2 if kit.avatar.is_multiple_of(2) => (Tactic::Fireball, "Fireball + Attack"),
            2 => (Tactic::TarotTower, "Shatter + Attack"),
            3 => (Tactic::TarotJustice, "Return the Blow + Attack"),
            4 | 5 if self.pressure >= 2 => (Tactic::TarotHighPriestess, "Unveil + Attack"),
            4 | 5 if kit.avatar.is_multiple_of(2) => (Tactic::TarotTower, "Shatter + Attack"),
            4 | 5 => (Tactic::Fireball, "Fireball + Attack"),
            6 => (Tactic::TarotWheel, "Turn of Fortune + Attack"),
            7 => (Tactic::TarotStar, "Renewal"),
            _ => return ordinary,
        };
        if self.tactic_reason(kit, cast).is_some() {
            return ordinary;
        }
        Reply {
            title,
            opening: Some(cast),
            rest: if cast.cost() == ENERGY {
                &[]
            } else {
                &[Card::Strike]
            },
        }
    }

    pub(super) fn cast_reply(
        &mut self,
        kit: &Kit,
        spell: Tactic,
        out: &mut Vec<Event>,
    ) -> Result<(), Refusal> {
        self.open_spell(spell, false, out);
        self.act_technique(kit, spell.card(), spell.item(), spell.tarot(), out)?;
        if spell == Tactic::TarotWheel {
            self.ready(3, out); // Flame sector, while the rival still has Energy.
        }
        Ok(())
    }
}
