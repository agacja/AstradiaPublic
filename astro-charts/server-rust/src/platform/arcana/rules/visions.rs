//! A journey binds one seal to a run. In a shared duel the mirror borrows
//! exactly the same seal, with separate progress and one use for each side.
//! Only the engine resolves effects, so Auto, previews and taps all agree.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(in crate::platform::arcana) enum Vision {
    Wolf,
    Moth,
    Garden,
    Chains,
    Reflection,
    Flame,
    Crown,
    Storm,
}

impl Vision {
    pub(in crate::platform::arcana) fn named(id: &str) -> Option<Self> {
        [
            Self::Wolf,
            Self::Moth,
            Self::Garden,
            Self::Chains,
            Self::Reflection,
            Self::Flame,
            Self::Crown,
            Self::Storm,
        ]
        .into_iter()
        .find(|seal| seal.id() == id)
    }

    pub(in crate::platform::arcana) fn id(self) -> &'static str {
        match self {
            Self::Wolf => "wolf",
            Self::Moth => "moth",
            Self::Garden => "garden",
            Self::Chains => "chains",
            Self::Reflection => "reflection",
            Self::Flame => "flame",
            Self::Crown => "crown",
            Self::Storm => "storm",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Wolf => "Moonbound Wolf",
            Self::Moth => "Midnight Flight",
            Self::Garden => "Golden Bloom",
            Self::Chains => "Saturn’s Halo",
            Self::Reflection => "Twin Mirror",
            Self::Flame => "Solar Ember",
            Self::Crown => "Astral Crown",
            Self::Storm => "Starfall",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Seal {
    vision: Vision,
    used: bool,
    card_types: u8,
    guarded: bool,
}

impl Fight {
    pub(in crate::platform::arcana) fn lend_vision(&mut self, vision: Vision) {
        self.vision.get_or_insert(Seal {
            vision,
            used: false,
            card_types: 0,
            guarded: false,
        });
        if let Some(rival) = &mut self.rival {
            rival.fight.lend_vision(vision);
        }
    }

    pub(in crate::platform::arcana) fn vision_used(&self) -> bool {
        self.vision.is_some_and(|seal| seal.used)
    }

    /// Negative codes are presentation markers, never charm inventory IDs.
    /// The standard stat events that follow account for the actual changes.
    pub(super) fn fire_vision(&mut self, vision: Vision, out: &mut Vec<Event>) -> bool {
        let Some(seal) = &mut self.vision else {
            return false;
        };
        if seal.used || seal.vision != vision || self.hp <= 0 {
            return false;
        }
        seal.used = true;
        out.push(Event {
            what: What::Charm,
            amount: -1,
            note: Some(vision.title()),
            effect: Some(Effect {
                id: vision.id(),
                name: vision.title(),
                motif: "vision",
            }),
            sky: None,
            transit: None,
        });
        true
    }

    /// The rival's private script is normally projected as aggregate hits
    /// and final Shield. Preserve its seal cue and any Garden healing too.
    pub(super) fn show_rival_vision(theirs: &[Event], out: &mut Vec<Event>) {
        if let Some(i) = theirs.iter().position(|event| {
            event.what == What::Charm && event.effect.is_some_and(|fx| fx.motif == "vision")
        }) {
            let mut cue = theirs[i].clone();
            cue.amount = -2;
            let garden = cue.effect.is_some_and(|fx| fx.id == "garden");
            out.push(cue);
            if garden && let Some(heal) = theirs.get(i + 1).filter(|e| e.what == What::Heal) {
                tell(out, What::FoeHeal, heal.amount);
            }
        }
    }

    pub(super) fn vision_block(&mut self, blocked: bool, out: &mut Vec<Event>) {
        if blocked && self.fire_vision(Vision::Wolf, out) {
            self.ready(2, out);
        }
    }

    /// Called after the engine has accepted the base card of a move, so a
    /// multi-hit technique counts once. `played` resets at each round.
    pub(super) fn vision_after_card(&mut self, card: Card, out: &mut Vec<Event>) {
        let Some(seal) = &mut self.vision else { return };
        if seal.used {
            return;
        }
        let vision = seal.vision;
        let triggered = match vision {
            Vision::Wolf | Vision::Flame => false,
            Vision::Moth => card == Card::Ground,
            Vision::Garden => {
                seal.card_types |= 1 << (card as u8);
                seal.card_types.count_ones() >= 3
            }
            Vision::Chains => card == Card::Guard && std::mem::replace(&mut seal.guarded, true),
            Vision::Reflection => card == Card::Strike && self.played.contains(&Card::Guard),
            Vision::Crown => card == Card::Signature,
            Vision::Storm => self.played.iter().any(|&prior| prior != card),
        };
        if !triggered || !self.fire_vision(vision, out) {
            return;
        }
        match vision {
            Vision::Moth => self.shield(2, out),
            Vision::Garden => self.mend(2, out),
            Vision::Chains => self.gain_grace(1, out),
            Vision::Reflection => self.tarot_counter(2, out),
            Vision::Crown => self.shield(3, out),
            Vision::Storm => {
                self.shield(1, out);
                self.ready(1, out);
            }
            Vision::Wolf | Vision::Flame => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::arcana::{
        foes::SENTINEL,
        road::{Opponent, Run, Stage},
        sky::Sky,
        view,
    };
    use Card::{Ground, Guard, Signature, Strike};
    use Vision::*;

    fn blank() -> (Kit, Fight) {
        let kit = Kit {
            avatar: MAGICIAN,
            ..Kit::default()
        };
        let mut foe = Foe::new(SENTINEL, 100, 0);
        foe.max_hp = 300;
        foe.hp = 300;
        let f = Fight::open(&kit, foe, HP - 4, HP, 0, Boons::default());
        (kit, f)
    }

    fn casts(events: &[Event], code: i16) -> usize {
        events
            .iter()
            .filter(|e| e.amount == code && e.effect.is_some_and(|v| v.motif == "vision"))
            .count()
    }

    #[test]
    fn all_eight_effects_are_actual_state_changes_and_only_happen_once() {
        for vision in [Wolf, Moth, Garden, Chains, Reflection, Flame, Crown, Storm] {
            let (kit, mut f) = blank();
            let mut out = vec![];
            f.lend_vision(vision);
            let cards: &[Card] = match vision {
                Wolf => &[],
                Moth => &[Ground],
                Garden => &[Strike, Guard, Ground],
                Chains => &[Guard, Guard],
                Reflection => &[Guard, Strike],
                Flame => &[Strike, Strike],
                Crown => &[Signature],
                Storm => &[Strike, Guard],
            };
            for _ in 0..2 {
                f.energy = 3;
                f.played.clear();
                let mut control = f.clone();
                control.vision = None;
                for card in cards {
                    f.act(&kit, *card, &mut out).unwrap();
                    control.act(&kit, *card, &mut vec![]).unwrap();
                }
                if vision == Wolf {
                    f.respond(
                        &kit,
                        Struck {
                            blocked: true,
                            attacked: true,
                            thrown: 2,
                            ..Default::default()
                        },
                        &mut out,
                    );
                }
                assert_eq!(casts(&out, -1), 1);
                if f.round == 1 {
                    match vision {
                        Wolf => assert_eq!(f.prepared, 2),
                        Moth => assert_eq!(f.block, control.block + 2),
                        Garden => assert_eq!(f.hp, control.hp + 2),
                        Chains => assert_eq!(f.grace, control.grace + 1),
                        Reflection => assert_eq!(f.counter, 2),
                        Flame => assert_eq!(f.foe.hp, control.foe.hp - 2),
                        Crown => assert_eq!(f.block, control.block + 3),
                        Storm => {
                            assert_eq!(f.prepared, control.prepared + 1);
                            assert_eq!(f.block, control.block + 1);
                        }
                    }
                }
                f.begin(&kit, &mut out);
            }
            assert!(f.vision_used());
            let saved = serde_json::to_string(&f).unwrap();
            let loaded: Fight = serde_json::from_str(&saved).unwrap();
            assert_eq!(f, loaded);
            assert!(loaded.vision_used());
            assert!(
                view::events(out)
                    .iter()
                    .any(|e| e.note == Some(vision.title())
                        && e.effect.is_some_and(|fx| fx.id == vision.id()))
            );
        }
    }

    #[test]
    fn previews_never_spend_the_charge_and_round_combos_reset() {
        let (kit, mut fight) = blank();
        fight.lend_vision(Flame);
        let mut out = vec![];
        fight.act(&kit, Strike, &mut out).unwrap();
        let preview = fight.foresee(&kit, Strike).unwrap();
        assert_eq!(preview.hit, STRIKE + 2);
        assert!(!fight.vision_used());
        fight.begin(&kit, &mut out);
        assert_eq!(fight.foresee(&kit, Strike).unwrap().hit, STRIKE);
        fight.act(&kit, Strike, &mut out).unwrap();
        assert!(!fight.vision_used());
        assert_eq!(fight.act(&kit, Signature, &mut out), Err(Refusal::Energy));
        assert!(!fight.vision_used());
        let before = fight.foe.hp;
        fight.act(&kit, Strike, &mut out).unwrap();
        assert_eq!(before - fight.foe.hp, preview.hit);
        assert_eq!(casts(&out, -1), 1);
    }

    #[test]
    fn duel_mirror_borrows_identical_independent_seal_and_forecast_is_honest() {
        let (kit, _) = blank();
        let mut run = Run::duel(
            kit.clone(),
            kit.clone(),
            Opponent {
                id: "friend".into(),
                name: "Rival".into(),
                avatar: MAGICIAN,
                level: 4,
            },
        )
        .shared_duel();
        run.equip_vision("flame");
        run.equip_vision("storm");
        assert_eq!(run.vision_id(), Some("flame"));
        let Stage::Fight(f) = &mut run.stage else {
            panic!()
        };
        // Round one is Strength + Attack, unless the opener is a Special.
        f.rival.as_mut().unwrap().plan = vec![0];
        let mut out = vec![];
        f.act(&kit, Strike, &mut out).unwrap();
        f.act(&kit, Strike, &mut out).unwrap();
        assert!(f.vision_used());
        assert!(!f.rival.as_ref().unwrap().fight.vision_used());
        let (_, hits) = f.rival_coming(&kit);
        assert!(!f.rival.as_ref().unwrap().fight.vision_used());
        let (struck, _) = f.rival_turn(&mut out);
        assert_eq!(hits.iter().sum::<i16>(), struck.thrown);
        assert!(f.rival.as_ref().unwrap().fight.vision_used());
        assert_eq!((casts(&out, -1), casts(&out, -2)), (1, 1));
        assert!(run.vision_used());
    }

    fn sky() -> Sky {
        Sky {
            lunar: None,
            at: 1_800_000_000,
            hash: "test".into(),
            stale: false,
            influences: vec![],
            others: vec![],
            transit_revision: 0,
            transits: vec![],
        }
    }

    #[test]
    fn run_snapshot_locks_choice_rearms_new_fights_and_excludes_training_gate_and_old_saves() {
        let (kit, _) = blank();
        for mut run in [Run::training(MAGICIAN), Run::gate(kit.clone(), sky(), 1)] {
            run.equip_vision("crown");
            assert!(run.vision_id().is_none());
        }
        let mut run = Run::journey(kit.clone(), 1, sky(), 42);
        let old = serde_json::to_string(&run).unwrap();
        assert!(!old.contains("\"vision\""));
        run = serde_json::from_str(&old).unwrap();
        assert!(run.vision_id().is_none());
        run.equip_vision("unknown");
        assert!(run.vision_id().is_none());
        run.equip_vision("chains");
        run.stage = Stage::Fight(Box::new(run.route_encounter(false)));
        let Stage::Fight(f) = &mut run.stage else {
            panic!()
        };
        f.act(&kit, Guard, &mut vec![]).unwrap();
        let mut resumed: Run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
        let Stage::Fight(f) = &mut resumed.stage else {
            panic!()
        };
        f.act(&kit, Guard, &mut vec![]).unwrap();
        assert!(resumed.vision_used());
        let next = resumed.route_encounter(false);
        assert!(!next.vision_used());
        assert_eq!(next.vision.unwrap().vision, Chains);
    }
}
