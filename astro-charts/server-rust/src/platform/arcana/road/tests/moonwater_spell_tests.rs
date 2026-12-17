//! The regular action remains legal even while an empowered cast is offered.
//! A saved run owns the one-use budget, including when a client reconnects.
use super::*;
use crate::platform::arcana::{Act, Move, sky::Transit, tarot::Tarot, view};
use serde_json::{Value, json};

const SPELLS: [Tactic; 8] = [
    Tactic::Fireball,
    Tactic::LifeDrain,
    Tactic::DestinySwap,
    Tactic::TarotTower,
    Tactic::TarotHighPriestess,
    Tactic::TarotWheel,
    Tactic::TarotStar,
    Tactic::TarotHangedMan,
];

fn opening() -> Run {
    let mut hero = kit(rules::MAGICIAN);
    hero.tarot = Tarot::ALL.to_vec();
    hero.equipment.attack = Some(Equipment::EmberWand);
    Run::moon_journey(hero, 1, sky(&[]), 39, JourneyPath::Arcana)
}

fn battle() -> Run {
    let mut run = opening();
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    // A repeatable three-hit opponent, without gift or pillar interference.
    run.kit.charms.clear();
    let Stage::Fight(f) = &mut run.stage else {
        panic!("no first fight")
    };
    f.foe = Foe::new(foes::HOUND, 100, 0);
    run
}

fn fight(run: &Run) -> &Fight {
    let Stage::Fight(f) = &run.stage else {
        panic!("expected ongoing fight")
    };
    f
}

fn refused(run: &mut Run, spell: Tactic) {
    let before = run.clone();
    assert!(
        run.master_cast(spell).is_err(),
        "unexpected cast of {spell:?}"
    );
    assert_eq!(*run, before, "a refusal must consume nothing");
}

fn offers(run: &Run) -> Vec<Value> {
    view::run(run, "test-run", 7)["fight"]["tactics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["mastery"].is_string())
        .cloned()
        .collect()
}

#[test]
fn server_offers_only_the_eight_learned_or_equipped_spells_and_preserves_the_base_cast() {
    for spell in SPELLS {
        let mut run = battle();
        if let Some(item) = spell.item() {
            run.kit.equipment.attack = Some(item);
        }
        let rows = offers(&run);
        assert_eq!(rows.len(), 6, "five techniques and one equipped tool");
        for row in &rows {
            let id = row["id"].as_str().unwrap();
            assert!(SPELLS.iter().any(|t| t.id() == id));
            assert_eq!(row["enabled"], true);
            assert_eq!(row["mastery"], format!("mastery:{id}"));
            assert!(row["masteryText"].as_str().is_some_and(|s| !s.is_empty()));
        }
        assert!(rows.iter().any(|row| row["id"] == spell.id()));
        let mut plain = run.clone();
        let base = plain.tactical_turn(spell).unwrap();
        let active = run.master_cast(spell).unwrap();
        assert_eq!(active.rewards, base.rewards);
        assert_eq!(run.xp, plain.xp);
        let mut expected = fight(&plain).clone();
        expected.ready(1, &mut Vec::new());
        if spell == Tactic::DestinySwap {
            let hit = expected.coming(&plain.kit).1[0];
            expected.counter = expected.counter.max(hit.clamp(0, 5));
        }
        assert_eq!(
            fight(&run),
            &expected,
            "unrelated combat effects changed for {spell:?}"
        );
        assert!(offers(&run).is_empty());
        assert!(
            !offers(&plain).is_empty(),
            "ordinary casts do not spend the bonus"
        );
    }
}

#[test]
fn mastery_is_once_per_battle_not_once_per_move_or_once_per_chapter() {
    let mut run = battle();
    let first = run.master_cast(Tactic::TarotHighPriestess).unwrap();
    assert!(first.rewards.is_empty());
    assert!(
        first
            .events
            .iter()
            .any(|e| e.what == rules::What::Prepared && e.amount == 1)
    );
    let bytes = rmp_serde::to_vec_named(&run).unwrap();
    let mut resumed: Run = rmp_serde::from_slice(&bytes).unwrap();
    assert_eq!(run, resumed);
    assert!(
        fight(&resumed)
            .tactic_reason(&resumed.kit, Tactic::Fireball)
            .is_none()
    );
    refused(&mut resumed, Tactic::Fireball);
    resumed.play(None).unwrap();
    assert!(offers(&resumed).is_empty());
    refused(&mut resumed, Tactic::TarotTower);

    let Stage::Fight(f) = &mut resumed.stage else {
        panic!()
    };
    f.foe.hp = 1;
    f.foe.block = 0;
    assert!(resumed.tactical_turn(Tactic::Fireball).unwrap().fought);
    refused(&mut resumed, Tactic::Fireball);
    resumed.choose(0).unwrap();
    resumed.choose(0).unwrap();
    assert_ne!(resumed.step, run.step);
    assert!(!offers(&resumed).is_empty());
    resumed.master_cast(Tactic::Fireball).unwrap();
}

#[test]
fn a_finishing_cast_cannot_award_stored_attack_to_a_later_fight() {
    let mut active = battle();
    let Stage::Fight(f) = &mut active.stage else {
        panic!()
    };
    f.foe.hp = 1;
    let mut plain = active.clone();
    let a = active.master_cast(Tactic::Fireball).unwrap();
    let b = plain.tactical_turn(Tactic::Fireball).unwrap();
    assert!(a.fought && b.fought);
    assert_eq!(a.events, b.events);
    assert_eq!(a.rewards, b.rewards);
    assert_eq!(active.boons, plain.boons);
}

#[test]
fn destiny_swap_copies_one_visible_hit_only_and_respects_both_caps() {
    // Includes an attack hidden by Neptune, an intent with no hit, and a
    // stronger counter already stored by another technique.
    for (lift, index, fog, prior, expected) in [
        (0, 0, false, 0, 3),
        (9, 0, false, 0, 5),
        (9, 0, false, 7, 7),
        (9, 2, false, 0, 0),
        (9, 0, true, 0, 0),
    ] {
        let mut run = battle();
        run.kit.equipment.attack = Some(Equipment::FateSpindle);
        if fog {
            run.kit.transits.push(Transit {
                aspect: Aspect {
                    planet: 8,
                    point: 2,
                    kind: 2,
                    orb: 42,
                    applying: true,
                },
            });
        }
        let Stage::Fight(f) = &mut run.stage else {
            panic!()
        };
        f.foe.lift = lift;
        f.foe.step = index;
        f.foe.block = 13;
        f.block = 2;
        f.counter = prior;
        f.prepared = 4;
        assert_eq!(f.intent_obscured(&run.kit), fog);
        let step = run.master_cast(Tactic::DestinySwap).unwrap();
        let counters = step
            .events
            .iter()
            .filter(|e| e.what == rules::What::Counter)
            .map(|e| e.amount)
            .collect::<Vec<_>>();
        assert_eq!(
            counters,
            if expected > prior {
                vec![expected - prior]
            } else {
                vec![]
            }
        );
        let after = fight(&run);
        assert_eq!((after.block, after.foe.block), (8, 2));
        assert_eq!(after.counter, expected);
        assert_eq!(after.prepared, 4);
        if fog {
            assert!(run.discovery().unwrap()["message"].is_null());
        }
    }
}

#[test]
fn unavailable_or_unlearned_moves_never_consume_the_bonus() {
    let mut run = battle();
    for spell in [
        Tactic::Strike,
        Tactic::Guard,
        Tactic::Signature,
        Tactic::TarotMagician,
        Tactic::TarotFool,
        Tactic::LifeDrain,
        Tactic::DestinySwap,
    ] {
        refused(&mut run, spell);
    }
    run.kit.tarot.retain(|t| *t != Tarot::Tower);
    refused(&mut run, Tactic::TarotTower);
    run.tactical_turn(Tactic::TarotHighPriestess).unwrap();
    refused(&mut run, Tactic::TarotHighPriestess);
    refused(&mut run, Tactic::TarotHangedMan);
    assert!(
        offers(&run)
            .iter()
            .all(|t| t["id"] != "tarot-hanged-man" && t["id"] != "tarot-high-priestess")
    );
    run.master_cast(Tactic::Fireball).unwrap();
}

#[test]
fn legacy_runs_daily_gate_duels_lessons_and_noncombat_steps_reject_mastery() {
    let mut run = battle();
    run.content_revision = 7;
    let duel = Run::duel(
        kit(rules::MAGICIAN),
        kit(rules::STRENGTH),
        Opponent {
            id: "friend".into(),
            name: "Rival".into(),
            avatar: rules::STRENGTH,
            level: 2,
        },
    );
    for mut blocked in [
        run,
        Run::training(rules::MAGICIAN),
        Run::gate(kit(rules::MAGICIAN), sky(&[]), 1),
        duel,
        opening(),
    ] {
        refused(&mut blocked, Tactic::Fireball);
        let mut list = json!([{"id":"fireball","enabled":true}]);
        blocked.mastery_options(&mut list);
        assert!(list[0]["mastery"].is_null());
        let before = blocked.clone();
        assert!(blocked.weave("spring.012").is_err());
        assert_eq!(blocked, before);
    }
}

#[test]
fn mastery_and_transcript_requests_are_exclusive_and_have_distinct_replay_keys() {
    let mut bodies = Vec::new();
    for spell in SPELLS {
        let body = json!({"runId":"lake","revision":4,"mastery":spell.id()});
        let action = serde_json::from_value::<Move>(body.clone())
            .unwrap()
            .action()
            .unwrap();
        assert_eq!(action, Act::Mastery(spell));
        assert_eq!(action.bytes(), [6, spell as u8]);
        assert_ne!(action.bytes(), Act::Tactic(spell).bytes());
        bodies.push(body);
    }
    let mut keys = std::collections::BTreeSet::new();
    for transcript in ["twin.tcr", "twin.tcd", "spring.012", "spring.210"] {
        let body = json!({"runId":"lake","revision":4, "weave":transcript});
        let action = serde_json::from_value::<Move>(body.clone())
            .unwrap()
            .action()
            .unwrap();
        assert_eq!(action, Act::Weave(transcript.into()));
        assert_eq!(action.bytes().first(), Some(&7));
        assert!(keys.insert(action.bytes()));
        bodies.push(body);
    }
    for body in bodies {
        let mut stale = body.clone();
        stale.as_object_mut().unwrap().remove("runId");
        assert!(
            serde_json::from_value::<Move>(stale)
                .unwrap()
                .action()
                .is_none()
        );
        for (key, extra) in [
            ("auto", json!(false)),
            ("pass", json!(false)),
            ("choice", json!(0)),
            ("holdSpecial", json!(true)),
            ("card", json!("strike")),
            ("tactic", json!("fireball")),
            ("mastery", json!("tarot-star")),
            ("weave", json!("twin.tcd")),
        ] {
            if body.get(key).is_some() {
                continue;
            }
            let mut mixed = body.clone();
            mixed[key] = extra;
            assert_eq!(
                serde_json::from_value::<Move>(mixed).unwrap().action(),
                None
            );
        }
    }
    for invalid in ["", "é", "123456789012345678901234567890123"] {
        let body = json!({"runId":"lake","revision":4,"weave":invalid});
        assert!(
            serde_json::from_value::<Move>(body)
                .unwrap()
                .action()
                .is_none()
        );
    }
    for forged in [
        json!({"revision":4, "mastery":"mastery:fireball"}),
        json!({"revision":4, "mastery":"fireball", "damage":200}),
        json!({"revision":4, "weave":"twin.tcd", "ally":true}),
    ] {
        assert!(serde_json::from_value::<Move>(forged).is_err());
    }
}
