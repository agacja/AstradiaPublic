//! Technique regressions exercise actual combat, previews and saved masks.
use super::*;
use crate::platform::arcana::{
    equipment::{Loadout, Tactic},
    foes::{HOUND, SENTINEL},
    sky::{Aspect, Transit},
};
fn kit() -> Kit {
    Kit {
        avatar: TOWER,
        tarot: Tarot::ALL.to_vec(),
        ..Kit::default()
    }
}
fn quiet(k: &Kit) -> Fight {
    let mut foe = Foe::new(SENTINEL, 100, 0);
    foe.hp = 900;
    foe.max_hp = 900;
    foe.step = 3;
    Fight::open(k, foe, k.max_hp(), k.max_hp(), 0, Boons::default())
}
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
fn sum(out: &[Event], what: What) -> i16 {
    out.iter()
        .filter(|e| e.what == what)
        .map(|e| e.amount)
        .sum()
}
fn cast(f: &mut Fight, k: &Kit, t: Tarot) -> Vec<Event> {
    let mut out = vec![];
    assert!(f.tactic_reason(k, Tactic::from_tarot(t)).is_none(), "{t:?}");
    f.act_technique(k, t.card(), None, Some(t), &mut out)
        .unwrap();
    out
}
#[test]
fn eight_starter_techniques_are_immediately_legal_distinct_and_not_avatar_swaps() {
    for avatar in 0..AVATARS {
        let mut k = kit();
        k.avatar = avatar;
        k.tarot = Tarot::ALL.into_iter().filter(|t| t.open(0)).collect();
        assert_eq!(k.tarot.len(), 8);
        let f = quiet(&k);
        let cards = f.tactics(&k);
        let cards = cards.as_array().unwrap();
        assert_eq!(
            cards
                .iter()
                .filter(|c| c["tarot"].is_string() && c["enabled"] == true)
                .count(),
            8
        );
        assert_eq!(k.avatar, avatar);
    }
    let k = kit();
    let mut states = std::collections::BTreeSet::new();
    for t in Tarot::ALL.into_iter().take(8) {
        let mut f = quiet(&k);
        f.hp = 20;
        f.pressure = 2;
        f.foe.block = 4;
        cast(&mut f, &k, t);
        states.insert((
            f.hp,
            f.block,
            f.foe.hp,
            f.foe.block,
            f.pressure,
            f.prepared,
            f.grace,
            f.energy,
            f.foe.weak,
            f.weak,
            f.transit_clarity,
        ));
    }
    assert_eq!(states.len(), 8);
}
#[test]
fn every_tarot_preview_matches_actual_action_across_all_heroes_and_skies() {
    for avatar in 0..AVATARS {
        for sky in 0..3 {
            let mut k = kit();
            k.avatar = avatar;
            k.transits = match sky {
                1 => vec![transit(4, 1, 2), transit(6, 6, 3)],
                2 => vec![transit(8, 2, 2), transit(0, 4, 4)],
                _ => vec![],
            };
            for t in Tarot::ALL {
                let mut f = quiet(&k);
                f.hp = 20;
                f.pressure = 2;
                f.energy = 4;
                f.block = 3;
                f.foe.block = 4;
                f.foe.sort = HOUND;
                f.foe.step = 0;
                if matches!(t, Tarot::World | Tarot::Judgement) {
                    f.tarot_used = (1 << Tarot::Fool as u8) | (1 << Tarot::Lovers as u8);
                    f.tarot_last = Some(Tarot::Lovers);
                }
                let before = f.clone();
                let seen = f.foresee_technique(&k, t.card(), None, Some(t)).unwrap();
                let out = cast(&mut f, &k, t);
                let label = format!("avatar{avatar} sky{sky} {t:?}");
                assert_eq!(seen.hp_damage, (before.foe.hp - f.foe.hp).max(0), "{label}");
                assert_eq!(seen.block, f.block - before.block, "{label}");
                assert_eq!(seen.heal, sum(&out, What::Heal), "{label}");
                assert_eq!(
                    seen.energy,
                    i8::try_from(i16::from(f.energy) - i16::from(before.energy)).unwrap(),
                    "{label}"
                );
                assert_eq!(
                    seen.grace,
                    i8::try_from(i16::from(f.grace) - i16::from(before.grace)).unwrap(),
                    "{label}"
                );
                assert_eq!(
                    seen.prepared,
                    i8::try_from(i16::from(f.prepared) - i16::from(before.prepared)).unwrap(),
                    "{label}"
                );
                assert_eq!(seen.counter, (f.counter - before.counter).max(0), "{label}");
                let card_at = out.iter().position(|e| e.what == What::Card).unwrap();
                let ability_at = out.iter().position(|e| e.what == What::Ability).unwrap();
                assert!(card_at < ability_at);
                assert_eq!(
                    out[ability_at].effect.as_ref().unwrap().id,
                    Tactic::from_tarot(t).id()
                );
                assert_eq!(k.avatar, avatar);
            }
        }
    }
}
#[test]
fn tarot_masks_costs_refusals_and_recall_survive_roundtrip() {
    let k = kit();
    let mut f = quiet(&k);
    let before = f.clone();
    assert!(
        f.play_tactic(&k, Tactic::TarotJudgement, &mut vec![])
            .is_err()
    );
    assert!(f.play_tactic(&k, Tactic::TarotWorld, &mut vec![]).is_err());
    assert_eq!(f, before);
    cast(&mut f, &k, Tarot::Magician);
    assert_eq!(f.energy, 2);
    let mut f: Fight = rmp_serde::from_slice(&rmp_serde::to_vec_named(&f).unwrap()).unwrap();
    let before = f.clone();
    let mut out = vec![];
    assert!(f.play_tactic(&k, Tactic::TarotMagician, &mut out).is_err());
    assert_eq!(f, before);
    assert!(out.is_empty());
    cast(&mut f, &k, Tarot::Judgement);
    assert_eq!(f.energy, 0);
    f.energy = 2;
    assert!(f.tactic_reason(&k, Tactic::TarotMagician).is_none());
    cast(&mut f, &k, Tarot::Magician);
    assert!(f.tactic_reason(&k, Tactic::TarotJudgement).is_some());
    assert!(f.tactic_reason(&k, Tactic::TarotMagician).is_some());
    let mut old = serde_json::to_value(&f).unwrap();
    for key in [
        "tarot_used",
        "tarot_last",
        "tarot_delay",
        "tarot_retains",
        "tarot_veil",
    ] {
        old.as_object_mut().unwrap().remove(key);
    }
    let _: Fight = serde_json::from_value(old).unwrap();
}
#[test]
fn tarot_delay_veil_retention_and_counter_have_bounded_lifetimes() {
    let k = kit();
    let mut f = quiet(&k);
    f.foe.sort = HOUND;
    f.foe.step = 0;
    cast(&mut f, &k, Tarot::HangedMan);
    let step = f.foe.step;
    let hp = f.hp;
    f.foe_turn(&k, &mut vec![]);
    assert_eq!((f.foe.step, f.hp), (step, hp));
    f.foe_turn(&k, &mut vec![]);
    assert_ne!(f.foe.step, step);
    let mut f = quiet(&k);
    f.foe.sort = HOUND;
    f.foe.step = 0;
    let hit = f.blows(&k);
    cast(&mut f, &k, Tarot::Moon);
    assert_eq!(
        f.blows(&k),
        hit.into_iter().map(|n| (n - 2).max(0)).collect::<Vec<_>>()
    );
    for remaining in [1, 0] {
        f.foe_turn(&k, &mut vec![]);
        assert_eq!(f.tarot_veil, remaining);
    }
    let mut f = quiet(&k);
    cast(&mut f, &k, Tarot::Hermit);
    assert!(f.block >= 6);
    f.pass(&k, &mut vec![]).unwrap();
    assert_eq!(f.block, 4);
    f.pass(&k, &mut vec![]).unwrap();
    assert_eq!(f.block, 0);
    let mut f = quiet(&k);
    f.counter = 7;
    cast(&mut f, &k, Tarot::Justice);
    assert_eq!(f.counter, 7, "Justice never lowers a stronger counter");
}
#[test]
fn tarot_heals_are_capped_and_drain_cannot_resurrect_a_lethal_counter() {
    let k = kit();
    let mut f = quiet(&k);
    f.hp = 10;
    f.energy = 8;
    for t in [Tarot::Empress, Tarot::Star, Tarot::Sun] {
        cast(&mut f, &k, t);
    }
    assert_eq!(f.hp, 16);
    assert_eq!(f.healing_left(), 0);
    for shield in [0, 20] {
        let mut f = quiet(&k);
        f.hp = 20;
        f.foe.block = shield;
        let before = f.foe.hp;
        let out = cast(&mut f, &k, Tarot::Devil);
        assert_eq!(sum(&out, What::Heal), (before - f.foe.hp).clamp(0, 3));
    }
    let mut f = quiet(&k);
    f.hp = 1;
    f.foe_counter = 8;
    let out = cast(&mut f, &k, Tarot::Devil);
    assert_eq!(f.hp, 0);
    assert_eq!(sum(&out, What::Heal), 0);
    assert_eq!(f.over, Some(false));
}
#[test]
fn tarot_uses_actual_transits_and_gifts_once_not_a_second_stat_engine() {
    let mut k = kit();
    k.transits = vec![transit(4, 1, 2)];
    k.charms = vec![Charm::LanternShard];
    let mut f = quiet(&k);
    let out = cast(&mut f, &k, Tarot::Fool);
    assert_eq!(sum(&out, What::Hit), 9);
    assert_eq!(out.iter().filter(|e| e.what == What::Charm).count(), 1);
    assert!(
        out.iter()
            .filter_map(|e| e.transit.as_ref())
            .any(|t| t.effect_id == "transit-4-1-2" && t.stat == "damage" && t.delta == 1)
    );
    k.transits = vec![transit(8, 2, 2)];
    let mut f = quiet(&k);
    f.foe.sort = HOUND;
    f.foe.step = 0;
    assert!(f.intent_obscured(&k));
    let seen = f
        .foresee_technique(&k, Card::Ground, None, Some(Tarot::HighPriestess))
        .unwrap();
    assert!(seen.reveals);
    cast(&mut f, &k, Tarot::HighPriestess);
    assert!(!f.intent_obscured(&k));
    assert!(f.foe.weak);
}
#[test]
fn new_campaign_equipment_changes_combat_and_is_once_per_fight() {
    for item in [
        Equipment::TreeLantern,
        Equipment::BalanceMantle,
        Equipment::HermeticLens,
        Equipment::RhythmDrum,
    ] {
        let mut k = kit();
        k.equipment = if item.attack() {
            Loadout {
                attack: Some(item),
                defence: None,
            }
        } else {
            Loadout {
                attack: None,
                defence: Some(item),
            }
        };
        let mut f = quiet(&k);
        f.hp = 20;
        f.pressure = 2;
        f.grace = 1;
        let mut out = vec![];
        f.play_tactic(&k, item.tactic(), &mut out).unwrap();
        assert_eq!(out.iter().filter(|e| e.what == What::Ability).count(), 1);
        match item {
            Equipment::TreeLantern => {
                assert_eq!(sum(&out, What::Heal), 1);
                assert!(f.transit_clarity > 0);
            }
            Equipment::BalanceMantle => {
                assert_eq!(f.pressure, 0);
                assert_eq!(f.grace, 2);
                assert_eq!(f.block, 5);
            }
            Equipment::HermeticLens => assert_eq!(f.counter, 2),
            Equipment::RhythmDrum => {
                assert_eq!(f.grace, 0);
                assert_eq!(f.tarot_retains, 4);
            }
            _ => unreachable!(),
        }
        f.energy = 2;
        assert!(f.play_tactic(&k, item.tactic(), &mut vec![]).is_err());
    }
}
#[path = "tarot_balance_tests.rs"]
mod balance;
