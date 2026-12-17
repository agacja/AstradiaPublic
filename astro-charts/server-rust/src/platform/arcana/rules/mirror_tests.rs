//! Revision seven regressions. Use the same entry points as a live turn.
use super::*;
use crate::platform::arcana::{
    foes::WISP,
    sky::{Aspect, Transit},
};

fn transit(planet: u8, point: u8, kind: u8) -> Transit {
    Transit {
        aspect: Aspect {
            planet,
            point,
            kind,
            orb: 42,
            applying: true,
        },
    }
}

fn kit() -> Kit {
    Kit {
        avatar: MAGICIAN,
        tarot: Tarot::ALL.to_vec(),
        ..Kit::default()
    }
}

fn fight(k: &Kit) -> Fight {
    let mut f = Fight::open(k, Foe::new(WISP, 300, 0), HP, HP, 0, Boons::default());
    f.mirror_rules = true;
    f
}

fn preview(f: &Fight, k: &Kit, t: Tactic) -> Foreseen {
    assert_eq!(f.tactic_reason(k, t), None);
    f.foresee_technique(k, t.card(), t.item(), t.tarot())
        .unwrap()
}

#[test]
fn active_opposition_counter_predicts_death_shield_and_mutual_knockout() {
    let mut k = kit();
    k.transits = vec![transit(0, 7, 4)];
    let mut f = fight(&k);
    f.hp = 1;
    for _ in 0..2 {
        f.play_tactic(&k, Tactic::Guard, &mut vec![]).unwrap();
    }
    assert_eq!((f.foe_counter, f.block, f.hp), (1, 0, 1));
    let before = f.clone();
    let seen = preview(&f, &k, Tactic::Strike);
    assert_eq!(seen.incoming_counter, 1);
    assert_eq!(seen.self_hp_after, 0);
    assert!(seen.loses && !seen.wins);
    assert_eq!(f, before);
    f.play_tactic(&k, Tactic::Strike, &mut vec![]).unwrap();
    assert_eq!((f.over, f.hp), (Some(false), seen.self_hp_after));
    let mut f = before;
    f.block = 1;
    let seen = preview(&f, &k, Tactic::Strike);
    assert_eq!(
        (seen.incoming_counter, seen.self_hp_after, seen.block),
        (0, 1, -1)
    );
    assert!(!seen.loses);
    f.block = 0;
    f.foe.hp = 1;
    let seen = preview(&f, &k, Tactic::Strike);
    assert!(seen.wins && !seen.loses);
    assert_eq!(seen.self_hp_after, 1);
}

#[test]
fn early_and_full_special_share_one_engine_and_old_saves_keep_their_lock() {
    let k = kit();
    let mut f = fight(&k);
    let mut legacy = serde_json::to_value(&f).unwrap();
    legacy.as_object_mut().unwrap().remove("mirror_rules");
    let old: Fight = serde_json::from_value(legacy).unwrap();
    assert!(old.tactic_reason(&k, Tactic::Signature).is_some());
    for charge in 0..=GRACE_FULL {
        f.grace = charge;
        let seen = preview(&f, &k, Tactic::Signature);
        assert_eq!(seen.shadow, charge < GRACE_FULL);
        assert_eq!(seen.exalted, charge == GRACE_FULL);
        assert_eq!(seen.charge_spent, if seen.exalted { 3 } else { 0 });
        let (mut manual, mut auto) = (f.clone(), f.clone());
        manual
            .play_tactic(&k, Tactic::Signature, &mut vec![])
            .unwrap();
        auto.play(&k, Card::Signature, &mut vec![]).unwrap();
        assert_eq!(manual, auto);
        assert!(!f.auto_turn_holding_special(&k).contains(&Card::Signature));
    }
}

#[test]
fn prepared_charge_and_lasting_effects_are_typed_and_do_not_double_count() {
    let mut k = kit();
    k.charms = vec![Charm::MemoryVessel];
    k.equipment.defence = Some(Equipment::MirrorAegis);
    k.equipment.attack = Some(Equipment::FateSpindle);
    let mut f = fight(&k);
    f.prepared = 3;
    let seen = preview(&f, &k, Tactic::Strike);
    assert_eq!(
        (seen.boost_spent, seen.boost_gained, seen.boost_after),
        (3, 2, 2)
    );
    assert_eq!(seen.prepared, -1);
    for card in [Tactic::MirrorWard, Tactic::TarotEmperor] {
        assert_eq!(preview(&f, &k, card).next_attack_penalty, 2);
    }
    assert_eq!(preview(&f, &k, Tactic::TarotHermit).retain_shield, 4);
    assert_eq!(preview(&f, &k, Tactic::TarotMoon).veil_turns, 2);
    f.block = 10;
    f.foe.block = 2;
    let swap = preview(&f, &k, Tactic::DestinySwap);
    assert_eq!(Tactic::DestinySwap.category(), "defend");
    assert_eq!(
        (swap.block, swap.block_removed, swap.hp_damage),
        (-8, -6, 0)
    );
    f.hp = 1;
    f.grace = 2;
    f.pressure = 2;
    let seen = preview(&f, &k, Tactic::Signature);
    assert!(seen.backlash_triggered);
    assert_eq!(
        (seen.backlash, seen.self_hp_after, seen.charge_after),
        (0, 1, 0)
    );
}

#[test]
fn fog_does_not_leak_in_previews_and_mars_opposition_is_explained() {
    let mut k = kit();
    let sky = transit(4, 8, 4);
    assert!(sky.rule().contains("first hit"));
    assert!(!sky.rule().contains("your first Attack"));
    k.transits = vec![sky];
    k.equipment.attack = Some(Equipment::TreeLantern);
    let mut f = fight(&k);
    assert_eq!(f.transit_enemy_damage(&k), 1);
    assert_eq!(f.auto_turn(&k).first(), Some(&Card::Ground));
    assert_eq!(preview(&f, &k, Tactic::Strike).incoming_hits, None);
    for card in [
        Tactic::Ground,
        Tactic::LanternRay,
        Tactic::TarotHighPriestess,
    ] {
        let seen = preview(&f, &k, card);
        assert!(seen.reveals);
        assert_eq!(seen.incoming_hits, None);
        assert_eq!(seen.transits.len(), 1);
        assert_eq!(seen.transits[0].stat, "visibility");
        assert_eq!(seen.transits[0].delta, 1);
    }
    f.play_tactic(&k, Tactic::Ground, &mut vec![]).unwrap();
    assert_eq!(f.transit_enemy_damage(&k), 0);
    let second = preview(&f, &k, Tactic::Ground);
    assert!(!second.reveals);
    assert!(second.transits.is_empty());
    assert_eq!(second.incoming_hits, Some(f.blows(&k)));
}

#[test]
fn mirror_records_once_and_the_first_reply_decides_the_echo() {
    let k = kit();
    let mut f = fight(&k);
    f.foe.recording = true;
    f.play_tactic(&k, Tactic::Strike, &mut vec![]).unwrap();
    f.play_tactic(&k, Tactic::Guard, &mut vec![]).unwrap();
    assert_eq!(f.foe.recorded, Some(Card::Strike));
    let mut f = fight(&k);
    f.foe.recorded = Some(Card::Strike);
    let answer = preview(&f, &k, Tactic::Ground);
    assert!(answer.interrupts);
    assert_eq!(answer.incoming_hits, Some(vec![]));
    let reflect = preview(&f, &k, Tactic::Guard);
    assert!(reflect.reflects);
    assert_eq!(
        (reflect.counter, reflect.incoming_hits),
        (5, Some(vec![4, 4]))
    );
    assert!(!f.foe.reflecting && !f.foe.interrupted);
    let mut protect = f.clone();
    protect
        .play_tactic(&k, Tactic::TarotJustice, &mut vec![])
        .unwrap();
    assert_eq!(protect.counter, 5);
    f.play_tactic(&k, Tactic::Strike, &mut vec![]).unwrap();
    let second = preview(&f, &k, Tactic::Guard);
    assert!(!second.reflects && !second.interrupts);
}

#[test]
fn tense_moth_steadies_once_and_delay_prevents_opposition_actions() {
    let mut k = kit();
    k.companion = Some(companions::Companion {
        kind: companions::Kind::NewMoonMoth,
        source: "New moon".into(),
        point: Some(2),
        tense: true,
        bonus_xp: 4,
    });
    k.transits = vec![transit(0, 7, 4)];
    let mut f = fight(&k);
    let seen = preview(&f, &k, Tactic::TarotHangedMan);
    assert_eq!(
        (seen.pressure, seen.charge_gained, seen.energy_gained),
        (0, 1, 1)
    );
    assert!(seen.delays);
    assert_eq!(seen.incoming_hits, Some(vec![]));
    f.play_tactic(&k, Tactic::TarotHangedMan, &mut vec![])
        .unwrap();
    assert_eq!(f.coming(&k).0.category(), Category::Rest);
    assert_eq!(preview(&f, &k, Tactic::Ground).charge_gained, 0);
    f.pass(&k, &mut vec![]).unwrap();
    assert_eq!(f.foe_counter, 0);
}

#[test]
fn star_cannot_heal_after_a_fatal_counter() {
    let k = Kit {
        avatar: STAR,
        ..kit()
    };
    let mut f = fight(&k);
    f.hp = 1;
    f.foe_counter = 2;
    let seen = preview(&f, &k, Tactic::Signature);
    assert_eq!(
        (seen.self_hp_after, seen.incoming_counter, seen.heal),
        (0, 1, 0)
    );
    assert!(seen.loses);
    f.play_tactic(&k, Tactic::Signature, &mut vec![]).unwrap();
    assert_eq!(f.over, Some(false));
}

#[test]
fn forecasts_match_live_pre_enemy_state_for_all_heroes_cards_and_tools() {
    for avatar in 0..AVATARS {
        for pressure in 0..=PRESSURE_MOST {
            let mut k = Kit {
                avatar,
                transits: vec![transit(4, 1, 2), transit(3, 3, 3), transit(2, 4, 0)],
                charms: vec![Charm::QuietBell, Charm::MemoryVessel, Charm::CrownCircuit],
                upgrades: vec![Charm::QuietBell],
                ..kit()
            };
            for t in Tactic::BASIC
                .into_iter()
                .chain(Tarot::ALL.map(Tactic::from_tarot))
                .chain(Equipment::ALL.map(Equipment::tactic))
            {
                if let Some(item) = t.item() {
                    if item.attack() {
                        k.equipment.attack = Some(item);
                    } else {
                        k.equipment.defence = Some(item);
                    }
                }
                let mut f = fight(&k);
                f.hp = 3;
                f.foe_counter = 2;
                f.prepared = pressure;
                f.grace = pressure;
                f.pressure = pressure;
                f.energy = t.cost();
                if matches!(t, Tactic::TarotJudgement | Tactic::TarotWorld) {
                    f.tarot_used = (1 << Tarot::Fool as u8) | (1 << Tarot::Lovers as u8);
                    f.tarot_last = Some(Tarot::Lovers);
                }
                if f.tactic_reason(&k, t).is_some() {
                    continue;
                }
                let seen = preview(&f, &k, t);
                let mut events = vec![];
                f.act_technique(&k, t.card(), t.item(), t.tarot(), &mut events)
                    .unwrap();
                if f.over.is_none() && f.energy == 0 {
                    f.settle(&k, &mut events);
                    f.backlash(&k, &mut events);
                    f.upgrade_gifts(&k, &mut events);
                }
                assert_eq!(
                    (seen.self_hp_after, seen.boost_after, seen.charge_after),
                    (f.hp, f.prepared, f.grace),
                    "avatar {avatar} {t:?}"
                );
                assert_eq!(
                    i16::from(pressure) + seen.boost_gained - seen.boost_spent,
                    i16::from(f.prepared)
                );
                if !seen.backlash_triggered {
                    assert_eq!(
                        i16::from(pressure) + seen.charge_gained - seen.charge_spent,
                        i16::from(f.grace)
                    );
                }
                assert_eq!(
                    seen.transits,
                    events
                        .into_iter()
                        .filter_map(|e| e.transit)
                        .collect::<Vec<_>>()
                );
                if !seen.loses && !seen.wins {
                    assert_eq!(seen.incoming_hits, Some(f.coming(&k).1));
                }
            }
        }
    }
}
