use super::*;
use crate::platform::arcana::tarot::Tarot;

fn target(kind: usize, health: i16) -> Foe {
    let mut foe = Foe::new(kind, 100, 0);
    foe.hp = health;
    foe.max_hp = health;
    foe
}

fn battle(item: Equipment) -> Run {
    let mut hero = Kit {
        avatar: rules::MAGICIAN,
        tarot: Tarot::ALL.to_vec(),
        ..Default::default()
    };
    hero.equipment.attack = Some(item);
    let mut run = Run::new(Kind::Journey, hero, 19);
    run.content_revision = 9;
    let mut f = Fight::open(
        &run.kit,
        target(foes::HOUND, 96),
        25,
        40,
        0,
        Boons::default(),
    );
    f.mirror_rules = true;
    run.stage = Stage::Fight(Box::new(f));
    run
}

fn state(run: &Run) -> &Fight {
    let Stage::Fight(f) = &run.stage else {
        panic!("fight ended")
    };
    f
}

fn reject(run: &mut Run, command: &str) {
    let before = run.clone();
    assert!(run.spellcraft(command).is_err(), "{command}");
    assert_eq!(*run, before);
}

#[test]
fn destiny_swap_removes_the_pending_move_and_preserves_a_single_replay_across_saves() {
    let mut run = battle(Equipment::FateSpindle);
    let (intent, hits) = state(&run).coming(&run.kit);
    assert!(!hits.is_empty());
    let hp = state(&run).hp;
    run.spellcraft("destiny-swap.cast").unwrap();
    assert_eq!(run.sorcery_view().unwrap()["stolen"]["title"], intent.name);
    assert!(state(&run).coming(&run.kit).1.is_empty());
    run.play(None).unwrap();
    assert_eq!(state(&run).foe.step, 1);
    assert_eq!(state(&run).hp, hp);
    let mut run: Run = rmp_serde::from_slice(&rmp_serde::to_vec_named(&run).unwrap()).unwrap();
    let before = state(&run).foe.hp;
    let energy = state(&run).energy;
    run.spellcraft("release").unwrap();
    assert_eq!(state(&run).energy, energy);
    assert_eq!(state(&run).foe.hp, before - hits.iter().sum::<i16>());
    assert!(run.sorcery_view().unwrap()["stolen"].is_null());
    reject(&mut run, "release");
    reject(&mut run, "destiny-swap.cast");
}

#[test]
fn hanged_man_returns_the_hit_instead_of_deferring_it() {
    let mut run = battle(Equipment::EmberWand);
    let (_, hits) = state(&run).coming(&run.kit);
    let foe = state(&run).foe.hp;
    run.spellcraft("tarot-hanged-man.cast").unwrap();
    assert_eq!(state(&run).foe.hp, foe - hits.iter().sum::<i16>());
    if state(&run).round == 1 {
        run.play(None).unwrap();
    }
    assert_eq!(state(&run).foe.step, 1);
    assert!(!state(&run).action_taken);
    reject(&mut run, "release");
}

#[test]
fn release_position_changes_the_wheel_result_and_cannot_be_forged() {
    let run = battle(Equipment::MoonChalice);
    let mut ward = run.clone();
    let mut flame = run.clone();
    let mut tide = run.clone();
    reject(&mut ward, "tarot-wheel.damage");
    ward.spellcraft("tarot-wheel.guard").unwrap();
    flame.spellcraft("tarot-wheel.flame").unwrap();
    tide.spellcraft("tarot-wheel.tide").unwrap();
    assert_eq!(state(&ward).block, state(&flame).block + 5);
    assert_eq!(state(&flame).prepared, state(&ward).prepared + 3);
    assert!(state(&tide).grace > state(&flame).grace);
}

#[test]
fn each_tool_or_card_can_be_empowered_once_only_when_available() {
    for spell in SPELLS {
        let mut run = battle(spell.item().unwrap_or(Equipment::EmberWand));
        let mut options = state(&run).tactics(&run.kit);
        run.sorcery_options(&mut options);
        assert!(
            options
                .as_array()
                .unwrap()
                .iter()
                .any(|o| o["id"] == spell.id() && o["mastery"].is_string())
        );
        let reflection = run.reflection(state(&run));
        let variant = match spell {
            Tactic::TarotHighPriestess => {
                reject(
                    &mut run,
                    &format!("tarot-high-priestess.{}", (reflection + 1) % 3),
                );
                reflection.to_string()
            }
            Tactic::TarotWheel => "guard".into(),
            _ => "cast".into(),
        };
        let request = format!("{}.{variant}", spell.id());
        let reply = run.spellcraft(&request).unwrap();
        assert!(reply.rewards.is_empty());
        reject(&mut run, &request);
        assert!(run.sorcery.used.count_ones() == 1);
        assert!(state(&run).energy > 0);
        let another = if spell == Tactic::TarotWheel {
            "fireball.cast"
        } else {
            "tarot-wheel.tide"
        };
        run.spellcraft(another).unwrap();
        assert_eq!(run.sorcery.used.count_ones(), 2);
    }
    let mut locked = battle(Equipment::EmberWand);
    reject(&mut locked, "destiny-swap.cast");
    reject(&mut locked, "release");
    reject(&mut locked, "fireball.100");
    locked.content_revision = 8;
    reject(&mut locked, "fireball.cast");
}

#[test]
fn tower_splits_real_damage_between_enemy_actors() {
    let mut run = battle(Equipment::EmberWand);
    if let Stage::Fight(f) = &mut run.stage {
        let arena = rules::arena::Arena {
            wings: vec![target(foes::MOTH, 3), target(foes::WISP, 7)],
            ..Default::default()
        };
        f.arena = Some(Box::new(arena));
    }
    assert_eq!(run.extra_foes(), 2);
    run.spellcraft("tarot-tower.cast").unwrap();
    assert_eq!(run.extra_foes(), 1);
    assert_eq!(state(&run).arena.as_ref().unwrap().wings[0].hp, 3);
    assert!(state(&run).foe.hp < 96);
}

#[test]
fn empowered_forecasts_include_cancellation_but_never_consume_the_move() {
    let mut run = battle(Equipment::FateSpindle);
    if let Stage::Fight(f) = &mut run.stage {
        f.hp = 1;
        f.energy = 1;
    }
    let original = run.clone();
    let view = run.sorcery_view().unwrap();
    assert_eq!(view["forecasts"]["destiny-swap"]["fatal"], false);
    assert_eq!(view["forecasts"]["destiny-swap"]["hp"], 1);
    assert_eq!(run, original);
    run.spellcraft("destiny-swap.cast").unwrap();
    assert_eq!(state(&run).hp, 1);
}
