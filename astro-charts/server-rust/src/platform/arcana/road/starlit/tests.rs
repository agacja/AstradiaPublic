//! End-to-end traversal across the saved twelve-stop route and both
//! campaign routes. The optional exporter uses only synthetic charts.
use super::*;
use crate::platform::arcana::{
    rules::AVATARS,
    sky::{Aspect, Lunar, Transit},
    tarot::Tarot,
    view,
};

const CONTACTS: [(u8, u8, u8); 5] = [
    (8, 2, 2), // Neptune square Mercury
    (4, 0, 3), // Mars trine Sun
    (6, 1, 2), // Saturn square Moon
    (9, 3, 0), // Pluto conjunct Venus
    (7, 4, 4), // Uranus opposite Mars
];

fn sky(contact: usize, new_moon: bool) -> Sky {
    let at = 1_800_000_000;
    let (planet, point, kind) = CONTACTS[contact % CONTACTS.len()];
    let transit = Transit {
        aspect: Aspect {
            planet,
            point,
            kind,
            orb: 42,
            applying: true,
        },
    };
    assert!(transit.valid());
    Sky {
        at,
        hash: "test".into(),
        stale: false,
        lunar: Some(Lunar {
            at,
            phase: if new_moon { "New Moon" } else { "Full Moon" }.into(),
            illumination: if new_moon { 0 } else { 100 },
            angle_hundredths: if new_moon { 0 } else { 18_000 },
        }),
        influences: vec![],
        others: vec![],
        transit_revision: 1,
        transits: vec![transit],
    }
}

fn hero(avatar: u8, attack: Equipment) -> Kit {
    let mut hero = Kit {
        avatar,
        tarot: Tarot::ALL.to_vec(),
        ..Kit::default()
    };
    hero.equipment.attack = Some(attack);
    hero
}

fn scene(path: JourneyPath, chapter: u8, step: u8, chart: Sky, attack: Equipment) -> Run {
    let mut r = Run::starlit_journey(hero(rules::MAGICIAN, attack), chapter, chart, 39, path, &[]);
    r.step = step;
    if path == JourneyPath::Arcana {
        r.won = [0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4][usize::from(step)];
        if step >= 3 && r.has_twin() {
            r.memory.preserved = true;
            r.memory.copied = Some(Card::Strike);
            r.memory.technique = Some("Fourfold Spark".into());
        }
    }
    r.arrive();
    r
}

fn wire(r: &Run) -> Value {
    let snapshot = view::run(r, "star", i32::from(r.step));
    assert_eq!(snapshot["contentRevision"], 9);
    assert_eq!(
        snapshot["road"].as_array().unwrap().len(),
        if r.journey_path == JourneyPath::Arcana {
            12
        } else {
            10
        }
    );
    assert_eq!(
        snapshot["road"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["done"] == true)
            .count(),
        usize::from(r.step)
    );
    if let Stage::Fight(_) = r.stage {
        assert!(r.arena_view().is_some());
        assert!(!snapshot["fight"]["tactics"].as_array().unwrap().is_empty());
    }
    snapshot
}

#[test]
fn starlit_native_inputs() {
    let mut pairs = Vec::new();
    for (index, contact, new, command) in [
        (0, 1, false, "pulse.wolf"),
        (0, 1, false, "pulse.catch"),
        (0, 1, false, "pulse.reflect"),
        (0, 1, false, "pulse.sever"),
        (0, 1, false, "pulse.miss"),
        (6, 1, false, "pulse.wing0"),
        (6, 1, false, "pulse.wing1"),
        (3, 1, true, "pulse.evade"),
        (3, 1, true, "pulse.moth"),
        (0, 2, false, "pulse.chains"),
        (0, 3, false, "pulse.visitor"),
        (1, 1, false, "hermit"),
        (7, 1, false, "ability"),
    ] {
        let mut r = scene(
            JourneyPath::Arcana,
            1,
            index,
            sky(contact, new),
            Equipment::EmberWand,
        );
        let input = if command.contains('.') {
            command.to_owned()
        } else {
            let keys = r
                .pattern()
                .map(|n| char::from(b'0' + n))
                .into_iter()
                .collect::<String>();
            format!("secret.{command}.{keys}")
        };
        let step = r
            .interact(&input)
            .unwrap_or_else(|_| panic!("rejected {input}"));
        let response = view::run(&r, "star", i32::from(index) + 1);
        assert!(step.rewards.is_empty());
        let key = if command.contains('.') {
            "arena"
        } else {
            "discovery"
        };
        assert_ne!(
            wire(&scene(
                JourneyPath::Arcana,
                1,
                index,
                sky(contact, new),
                Equipment::EmberWand
            ))[key],
            response[key],
            "no change for {input}"
        );
        pairs.push(serde_json::json!({"request":{"runId":"star","revision":index,"weave":input},"response":{"success":true,"events":view::events(step.events),"rewards":[],"run":response}}));
    }
    for (index, equipment, trace) in [
        (
            0,
            Equipment::FateSpindle,
            "spell.destiny-swap.cast spell.release",
        ),
        (0, Equipment::EmberWand, "spell.tarot-high-priestess.0"),
        (6, Equipment::EmberWand, "spell.tarot-tower.cast"),
        (6, Equipment::EmberWand, "spell.tarot-wheel.flame"),
    ] {
        let mut r = scene(JourneyPath::Arcana, 1, index, sky(1, false), equipment);
        for (offset, input) in trace.split_whitespace().enumerate() {
            let revision = i32::from(index) + offset as i32;
            let step = r.interact(input).unwrap();
            let run = view::run(&r, "star", revision + 1);
            if input == "spell.tarot-tower.cast" {
                assert_eq!(r.extra_foes(), 0);
            }
            if input == "spell.release" {
                assert!(run["sorcery"]["stolen"].is_null());
            }
            pairs.push(serde_json::json!({"request":{"runId":"star","revision":revision,"weave":input},"response":{"success":true,"events":view::events(step.events),"rewards":[],"run":run}}));
        }
    }
    for (path, chapter, trace) in [
        (JourneyPath::Kabbalah, 1, "lrjlrxlrj"),
        (JourneyPath::Kybalion, 1, "lrrl"),
        (JourneyPath::Kybalion, 2, "rml"),
        (JourneyPath::Kybalion, 3, "jujddj"),
        (JourneyPath::Kybalion, 4, "xjxjxj"),
        (JourneyPath::Kybalion, 5, "262"),
        (JourneyPath::Kybalion, 6, "rrl1"),
        (JourneyPath::Kybalion, 7, "lrjrlj"),
    ] {
        let mut r = scene(path, chapter, 3, sky(1, false), Equipment::EmberWand);
        let input = format!("rites.{trace}");
        let step = r.interact(&input).unwrap();
        let rewards = step
            .rewards
            .iter()
            .map(|x| serde_json::json!({"xp":x.xp, "why":x.why}))
            .collect::<Vec<_>>();
        let run = view::run(&r, "star", 4);
        assert!(run["rites"].is_null());
        assert_eq!(rewards.is_empty(), path == JourneyPath::Kabbalah);
        assert!(r.interact(&input).is_err());
        pairs.push(serde_json::json!({
            "request":{"runId":"star","revision":3,"weave":input},
            "response":{"success":true,"events":view::events(step.events),"rewards":rewards,"run":run}
        }));
    }
    if let Some(file) = std::env::var_os("ARCANA_STAR_MOVES_OUT") {
        serde_json::to_writer(std::fs::File::create_new(file).unwrap(), &pairs).unwrap();
    }
}

#[test]
fn starlit_native_fixtures() {
    let mut states = Vec::new();
    for path in JourneyPath::ALL {
        let stops = if path == JourneyPath::Arcana { 12 } else { 10 };
        for chapter in 1..=path.chapter_count() {
            for step in 0..stops {
                let r = scene(path, chapter, step, sky(1, false), Equipment::EmberWand);
                states.push(wire(&r));
            }
        }
    }
    // A three-actor fight under every chart, plus both skies and tools.
    for index in 0..CONTACTS.len() {
        for new_moon in [false, true] {
            for step in [0, 3, 6, 9, 11] {
                for tool in [
                    Equipment::EmberWand,
                    Equipment::MoonChalice,
                    Equipment::FateSpindle,
                ] {
                    let r = scene(JourneyPath::Arcana, 1, step, sky(index, new_moon), tool);
                    let a = r.arena_view().unwrap();
                    assert_eq!(
                        a[["fog", "fire", "chains", "visitor", "storm"][index]],
                        true
                    );
                    assert_eq!(
                        a["foes"].as_array().unwrap().len(),
                        match step {
                            3 => 1,
                            6 => 2,
                            _ => 0,
                        }
                    );
                    states.push(wire(&r));
                }
            }
        }
    }
    if let Some(file) = std::env::var_os("ARCANA_STAR_OUT") {
        serde_json::to_writer(std::fs::File::create_new(file).unwrap(), &states).unwrap();
    }
}

fn extra(run: &mut Run) -> bool {
    if let Some(door) = run.secret_door() {
        let choice = match door["id"].as_str().unwrap() {
            "mirror" | "cascade" | "portrait" => "hermit",
            "bond" => "seek",
            "hidden" => "descent",
            "merchant" if door["options"][0]["id"] == "descent" => "descent",
            "merchant" => "ability",
            _ => return false,
        };
        let keys = run
            .pattern()
            .map(|n| char::from(b'0' + n))
            .into_iter()
            .collect::<String>();
        run.interact(&format!("secret.{choice}.{keys}")).unwrap();
        return true;
    }
    if !matches!(run.stage, Stage::Fight(_)) {
        return false;
    }
    if run.rematch() && run.has_twin() && run.discovery().unwrap()["opening"]["id"] == "twin" {
        run.interact("twin.tcd").unwrap();
        return true;
    }
    let arena = run.arena_view().unwrap();
    let pulse = if arena["chains"] == true {
        "chains"
    } else if arena["moth"] == true {
        "moth"
    } else if arena["visitor"] == true {
        "visitor"
    } else if arena["fog"] == true {
        if arena["shadow"] == 0 {
            "glass0"
        } else {
            "glass1"
        }
    } else if arena["opening"] == true {
        "storm"
    } else if arena["respond"] != true {
        return false;
    } else if !arena["foes"].as_array().unwrap().is_empty() {
        "wing0"
    } else if arena["wolf"] == true && arena["attacking"] == true {
        "wolf"
    } else {
        "reflect"
    };
    run.interact(&format!("pulse.{pulse}")).unwrap();
    true
}

#[test]
fn paired_walks_have_no_blocked_stage_or_unbounded_reaction() {
    let mut counts = [0usize; 2];
    let mut wins = [0usize; 2];
    let mut reactions = 0;
    for path in JourneyPath::ALL {
        for chapter in 1..=path.chapter_count() {
            for avatar in 0..AVATARS {
                let seed = u64::from(chapter) * 7919 + u64::from(avatar);
                let r = Run::starlit_journey(
                    hero(avatar, Equipment::EmberWand),
                    chapter,
                    sky(
                        usize::from(chapter) + usize::from(avatar),
                        avatar.is_multiple_of(2),
                    ),
                    seed,
                    path,
                    &[],
                );
                for mode in 0..2 {
                    let mut run = r.clone();
                    let mut turns = 0;
                    while run.outcome.is_none() {
                        turns += 1;
                        assert!(
                            turns < 500,
                            "{path:?} {chapter} {avatar} {mode} at {}",
                            run.step
                        );
                        if mode == 1 && extra(&mut run) {
                            reactions += 1;
                            continue;
                        }
                        let result = match &run.stage {
                            Stage::Fight(_) => run.autoplay(),
                            Stage::CampaignTrial(_) | Stage::Trial(_) => run.choose(3),
                            Stage::Echo(false) if run.has_twin() => run.choose(1),
                            Stage::Camp => run.choose(u8::from(run.hp + 8 > run.max_hp)),
                            Stage::Chance => run.choose(1),
                            Stage::Done => panic!("done without outcome"),
                            _ => run.choose(0),
                        };
                        assert!(
                            result.is_ok(),
                            "failed {path:?} chapter {chapter}, avatar {avatar}, mode {mode} step {}",
                            run.step
                        );
                    }
                    assert!(matches!(run.outcome, Some(Outcome::Won | Outcome::Lost)));
                    counts[mode] += 1;
                    wins[mode] += usize::from(run.outcome == Some(Outcome::Won));
                }
            }
        }
    }
    assert_eq!(counts, [770, 770]);
    assert!(reactions > 0);
    eprintln!(
        "{} paired avatar/chapter setups. Auto wins {}, assisted wins {}, optional actions {reactions}",
        counts[0], wins[0], wins[1]
    );
}

#[test]
fn starlit_tales_and_trial_order_vary_and_reload_with_the_same_consequence() {
    let mut tales = std::collections::BTreeSet::new();
    let mut layouts = std::collections::BTreeSet::new();
    for seed in 0..400 {
        let mut r = Run::starlit_journey(
            hero(rules::MAGICIAN, Equipment::EmberWand),
            2,
            sky(3, true),
            seed,
            JourneyPath::Arcana,
            &[],
        );
        layouts.insert((r.node_at(2) == Node::Tale, r.node_at(4) == Node::Trial));
        r.step = 2;
        r.arrive();
        if let Stage::Tale(number) = r.stage {
            tales.insert(number);
            for pick in [0, 1] {
                let mut played = r.clone();
                played.choose(pick).unwrap();
                let mut restored: Run =
                    rmp_serde::from_slice(&rmp_serde::to_vec_named(&played).unwrap()).unwrap();
                assert_eq!(restored.road(), played.road());
                restored.step = 9;
                restored.arrive();
                assert!(
                    restored.arena_view().unwrap()["message"]
                        .as_str()
                        .unwrap()
                        .contains(if pick == 0 { "silver" } else { "red" })
                );
            }
        }
    }
    assert_eq!(layouts.len(), 4);
    assert_eq!(tales.len(), RANDOM_TALES);
}

#[test]
fn lessons_gate_and_duel_accept_interceptions_each_round_but_no_journey_powers() {
    let hero = Kit {
        avatar: rules::MAGICIAN,
        ..Default::default()
    };
    let visitor = Opponent {
        id: "test".into(),
        name: "Other".into(),
        avatar: rules::FOOL,
        level: 1,
    };
    for mut r in [
        Run::training(rules::MAGICIAN).responsive(),
        Run::gate(hero.clone(), sky(1, false), 123).responsive(),
        Run::duel(
            hero,
            Kit {
                avatar: rules::FOOL,
                ..Default::default()
            },
            visitor,
        )
        .responsive(),
    ] {
        let mut turns = 0;
        while r.outcome.is_none() {
            turns += 1;
            assert!(turns < 120);
            if matches!(r.stage, Stage::Fight(_)) {
                let before = r.clone();
                assert!(r.interact("spell.fireball.cast").is_err());
                assert_eq!(r, before);
                let a = r.arena_view().unwrap();
                if a["respond"] == true {
                    r.interact(if a["sever"] == true {
                        "pulse.sever"
                    } else {
                        "pulse.catch"
                    })
                    .unwrap();
                    assert!(r.interact("pulse.evade").is_err());
                }
                r.autoplay().unwrap();
            } else {
                r.choose(0).unwrap();
            }
        }
        assert!(turns > 1);
    }
}

#[test]
fn a_surviving_escort_keeps_the_battle_open_and_the_guardian_changes_once() {
    let mut r = scene(
        JourneyPath::Arcana,
        1,
        6,
        sky(1, false),
        Equipment::EmberWand,
    );
    let Stage::Fight(f) = &mut r.stage else {
        panic!()
    };
    f.foe.hp = 1;
    f.foe.block = 0;
    let next = f.arena.as_ref().unwrap().wings[0].sort;
    r.play(Some(Card::Strike)).unwrap();
    assert_eq!(r.step, 6);
    assert_eq!(r.extra_foes(), 1);
    let Stage::Fight(f) = &r.stage else { panic!() };
    assert_eq!(f.foe.sort, next);
    assert_eq!(f.over, None);
    let mut boss = scene(
        JourneyPath::Arcana,
        1,
        11,
        sky(1, false),
        Equipment::EmberWand,
    );
    let Stage::Fight(f) = &mut boss.stage else {
        panic!()
    };
    f.foe.hp = f.foe.max_hp / 2 + 1;
    f.foe.block = 0;
    boss.play(Some(Card::Strike)).unwrap();
    assert_eq!(boss.arena_view().unwrap()["second"], true);
    assert_eq!(boss.extra_foes(), 1);
    boss.interact("pulse.wing0").unwrap();
    boss.play(Some(Card::Guard)).unwrap();
    assert_eq!(boss.extra_foes(), 0);
    assert_eq!(boss.arena_view().unwrap()["second"], true);
}

#[test]
fn the_true_neptune_reflection_restores_intent_and_the_star_wards_all_attackers() {
    let mut hidden = scene(
        JourneyPath::Arcana,
        1,
        0,
        sky(0, false),
        Equipment::EmberWand,
    );
    let at = hidden.arena_view().unwrap()["shadow"].as_u64().unwrap();
    assert_eq!(wire(&hidden)["fight"]["foe"]["intent"]["obscured"], true);
    hidden.interact(&format!("pulse.glass{at}")).unwrap();
    assert_eq!(wire(&hidden)["fight"]["foe"]["intent"]["obscured"], false);
    let mut crowded = scene(
        JourneyPath::Arcana,
        1,
        6,
        sky(1, false),
        Equipment::EmberWand,
    );
    crowded.interact("spell.tarot-star.cast").unwrap();
    let Stage::Fight(f) = &crowded.stage else {
        panic!()
    };
    assert_eq!(f.company_hits(), vec![0, 0]);
    // The lead can still hurt us. Resolve the same turn without escorts
    // and require both damage totals to match while the ward holds.
    let mut alone = crowded.clone();
    let Stage::Fight(lead) = &mut alone.stage else {
        panic!()
    };
    lead.arena.as_mut().unwrap().wings.clear();
    alone.play(None).unwrap();
    crowded.play(None).unwrap();
    let Stage::Fight(f) = &crowded.stage else {
        panic!()
    };
    let Stage::Fight(lead) = &alone.stage else {
        panic!()
    };
    assert_eq!(f.hp, lead.hp);
}
#[test]
fn one_attack_can_be_avoided_reflected_or_interrupted_with_different_results() {
    let r = scene(
        JourneyPath::Arcana,
        1,
        0,
        sky(1, false),
        Equipment::EmberWand,
    );
    let resolve = |command: &str| {
        let mut run = r.clone();
        if !command.is_empty() {
            run.interact(command).unwrap();
        }
        run.play(None).unwrap();
        let Stage::Fight(f) = run.stage else { panic!() };
        (f.hp, f.foe.hp)
    };
    let full = resolve("");
    let evade = resolve("pulse.evade");
    let reflect = resolve("pulse.reflect");
    assert_eq!(evade, (full.0 + 4, full.1));
    assert_eq!(reflect, (full.0 + 2, full.1 - 3));
    assert_eq!(resolve("pulse.wolf").0, r.max_hp);
    assert_eq!(resolve("pulse.sever").0, r.max_hp);
    assert_eq!(resolve("pulse.miss"), full);
}

#[test]
fn every_fight_accepts_one_reaction_and_rejects_reuse_after_reload() {
    for step in [0, 3, 6, 9, 11] {
        let mut r = scene(
            JourneyPath::Arcana,
            1,
            step,
            sky(1, false),
            Equipment::EmberWand,
        );
        assert!(r.interact("pulse.reflect").unwrap().rewards.is_empty());
        let mut resumed: Run =
            rmp_serde::from_slice(&rmp_serde::to_vec_named(&r).unwrap()).unwrap();
        assert!(resumed.interact("pulse.reflect").is_err());
        assert!(resumed.interact("pulse.evade").is_err());
        assert_eq!(r, resumed);
        assert_eq!(r.arena_view().unwrap()["respond"], false);
    }
}

#[test]
fn the_first_escort_waits_for_one_reply_and_old_saves_keep_the_old_damage() {
    let mut r = scene(
        JourneyPath::Arcana,
        1,
        3,
        sky(1, false),
        Equipment::EmberWand,
    );
    assert!(r.first_light());
    let first = r.arena_view().unwrap();
    assert_eq!(first["foes"][0]["damage"], 0);
    assert_eq!(first["arriving"], true);
    let mut saved = serde_json::to_value(&r).unwrap();
    saved["fate"].as_object_mut().unwrap().remove("first_light");
    let mut old: Run = serde_json::from_value(saved).unwrap();
    assert!(!old.first_light());
    old.arrive();
    let before = old.arena_view().unwrap();
    assert!(before["foes"][0]["damage"].as_i64().unwrap() > 0);
    assert!(before["arriving"].is_null());
    let saved = rmp_serde::to_vec_named(&r).unwrap();
    r = rmp_serde::from_slice(&saved).unwrap();
    r.play(None).unwrap();
    let after = r.arena_view().unwrap();
    assert_eq!(after["arriving"], false);
    assert!(after["foes"][0]["damage"].as_i64().unwrap() > 0);
    assert!(
        !scene(
            JourneyPath::Arcana,
            2,
            3,
            sky(1, false),
            Equipment::EmberWand
        )
        .first_light()
    );
    assert!(
        !scene(
            JourneyPath::Kabbalah,
            1,
            0,
            sky(1, false),
            Equipment::EmberWand
        )
        .first_light()
    );
}

#[test]
fn guardian_phase_spends_no_extra_star_and_last_energy_leaves_a_target() {
    let mut r = scene(
        JourneyPath::Arcana,
        1,
        11,
        sky(1, false),
        Equipment::EmberWand,
    );
    r.interact("pulse.catch").unwrap();
    let Stage::Fight(f) = &mut r.stage else {
        panic!()
    };
    f.foe.hp = f.foe.max_hp / 2 + 1;
    f.foe.block = 0;
    f.energy = 1;
    r.play(Some(Card::Strike)).unwrap();
    let a = r.arena_view().unwrap();
    assert_eq!(a["second"], true);
    assert_eq!(a["respond"], true);
    assert_eq!(a["round"], 2);
    assert_eq!(a["foes"].as_array().unwrap().len(), 1);
    let saved = rmp_serde::to_vec_named(&r).unwrap();
    let mut resumed: Run = rmp_serde::from_slice(&saved).unwrap();
    resumed.interact("pulse.wing0").unwrap();
    assert_eq!(resumed.extra_foes(), 0);
    assert!(resumed.interact("pulse.catch").is_err());
}

#[test]
fn a_flank_kill_explains_the_star_while_a_lead_kill_does_not_blame_the_flank() {
    let mut r = scene(
        JourneyPath::Arcana,
        1,
        3,
        sky(1, false),
        Equipment::EmberWand,
    );
    let Stage::Fight(f) = &mut r.stage else {
        panic!()
    };
    f.round = 2;
    f.hp = 1;
    f.block = 0;
    f.tarot_delay = true;
    let who = f.arena.as_ref().unwrap().wings[0].sort().name;
    let mut lead = r.clone();
    r.play(None).unwrap();
    assert_eq!(r.outcome, Some(Outcome::Lost));
    assert!(r.cause.as_ref().unwrap().starts_with(who));
    assert!(r.advice.as_ref().unwrap().contains("4 damage"));
    let Stage::Fight(f) = &mut lead.stage else {
        panic!()
    };
    f.foe = Foe::new(foes::RAM, 100, 0);
    f.foe.step = 1;
    f.tarot_delay = false;
    lead.play(None).unwrap();
    assert_eq!(lead.outcome, Some(Outcome::Lost));
    assert!(!lead.advice.as_ref().unwrap().contains("tap it"));
}

#[test]
fn a_broken_chain_pays_only_available_shield_and_cannot_be_farmed() {
    let mut r = scene(
        JourneyPath::Arcana,
        1,
        0,
        sky(2, false),
        Equipment::EmberWand,
    );
    let Stage::Fight(f) = &mut r.stage else {
        panic!()
    };
    f.pressure = 1;
    f.shield(100, &mut Vec::new());
    let full = f.block;
    r.interact("pulse.chains").unwrap();
    let Stage::Fight(f) = &r.stage else { panic!() };
    assert_eq!((f.block, f.pressure), (full, 0));
    assert_eq!(
        r.arena_view().unwrap()["message"],
        "Chains broken · +0 Shield · −1 Stress"
    );
    let pending = r.clone();
    assert!(r.interact("pulse.chains").is_err());
    assert_eq!(r, pending);
}
