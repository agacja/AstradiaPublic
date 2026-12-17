use super::*;

/// Optional cross-client fixture export uses the real serializer and synthetic skies.
#[test]
fn gameplay_contract_for_all_paths() {
    let mut runs = Vec::new();
    for path in JourneyPath::ALL {
        for chapter in 1..=path.chapter_count() {
            let mut k = kit(rules::MAGICIAN);
            k.tarot = Tarot::ALL.to_vec();
            k.equipment.attack = Some(Equipment::EmberWand);
            let mut r = Run::moon_journey(k, chapter, living_sky(false), 39, path);
            for step in 0..r.road().len() - 1 {
                r.step = step as u8;
                if step == 11 && path == JourneyPath::Arcana && r.has_twin() {
                    r.memory.preserved = true;
                    r.memory.copied = Some(Card::Strike);
                }
                r.arrive();
                let wire = view::run(&r, "lake", step as i32);
                assert_eq!(wire["contentRevision"], 8);
                assert_eq!(wire["discovery"]["bond"], 0);
                assert_eq!(wire["road"].as_array().unwrap().len(), r.road().len() - 1);
                if step == 4 && r.has_twin() {
                    let encounter = wire["encounter"].to_string();
                    assert!(encounter.contains("At the lake"));
                    assert!(!encounter.contains("stop 12"));
                }
                if let Some(door) = wire["discovery"]["opening"].as_object() {
                    assert!(
                        door["id"] == "twin" || !door["options"].as_array().unwrap().is_empty()
                    );
                }
                runs.push(wire);
            }
        }
    }
    if let Some(file) = std::env::var_os("ARCANA_FIXTURES_OUT") {
        let mut out = std::fs::File::create_new(file).unwrap();
        serde_json::to_writer(&mut out, &runs).unwrap();
    }
}
use crate::platform::arcana::{sky::Transit, tarot::Tarot, view};

fn visit(chapter: u8, step: u8) -> Run {
    let mut hero = kit(rules::MAGICIAN);
    hero.tarot = Tarot::ALL.to_vec();
    hero.equipment.attack = Some(Equipment::EmberWand);
    let mut r = Run::moon_journey(hero, chapter, living_sky(false), 39, JourneyPath::Arcana);
    r.step = step;
    r.arrive();
    r
}
fn code(r: &Run, id: &str) -> String {
    let info = r.discovery().unwrap();
    let pattern = info["opening"]["pattern"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.to_string())
        .collect::<String>();
    format!("{id}.{pattern}")
}
fn reload(r: &Run) -> Run {
    rmp_serde::from_slice(&rmp_serde::to_vec_named(r).unwrap()).unwrap()
}
fn fight(r: &Run) -> &Fight {
    let Stage::Fight(f) = &r.stage else { panic!() };
    f
}

/// Every route must still terminate when a player declines every detour.
/// On a second pass take the offers on the same roads, including redirects
/// from the fork to the keeper. No victory or retention target is assumed.
#[test]
fn all_characters_can_finish_or_lose_every_road_with_or_without_discoveries() {
    let mut runs = 0;
    let mut opened = 0;
    for path in JourneyPath::ALL {
        for chapter in 1..=path.chapter_count() {
            for avatar in 0..AVATARS {
                let seed = u64::from(chapter) * 7919 + u64::from(avatar);
                let mut road = Run::moon_journey(
                    kit(avatar),
                    chapter,
                    living_sky(avatar % 2 == 0),
                    seed,
                    path,
                );
                road.choose((avatar % 3).min(if path == JourneyPath::Arcana { 2 } else { 0 }))
                    .unwrap();
                travel_living(road.clone(), 0);
                travel_stops(road, 0, |run| {
                    let discovery = run.discovery().unwrap();
                    let door = &discovery["opening"];
                    let Some(id) = door["id"].as_str() else {
                        return;
                    };
                    let action = match id {
                        "twin" => "twin.tcd".to_owned(),
                        "mirror" | "cascade" | "portrait"
                            if door["options"][1]["id"] == "relic" =>
                        {
                            code(run, "relic")
                        }
                        _ => code(run, door["options"][0]["id"].as_str().unwrap()),
                    };
                    run.weave(&action).unwrap();
                    assert!(run.weave(&action).is_err());
                    opened += 1;
                });
                runs += 2;
            }
        }
    }
    assert!(opened > 0);
    eprintln!("{runs} journeys ended, {opened} optional openings resolved exactly once");
}

#[test]
fn the_three_fragments_survive_real_save_boundaries_without_rerolling_gifts() {
    let mut met = Vec::new();
    for (chapter, id, mask) in [(1, "mirror", 1), (7, "cascade", 3), (13, "portrait", 7)] {
        let mut r = visit(chapter, 1).recall(&met);
        let before = r.clone();
        assert_eq!(r.discovery().unwrap()["opening"]["id"], id);
        assert!(r.weave("spring.111").is_err());
        assert_eq!(r, before);
        let action = code(&r, "spring");
        let s = r.weave(&action).unwrap();
        assert!(s.rewards.is_empty());
        assert_eq!(r.stage, before.stage);
        assert_eq!(r.dice, before.dice);
        assert_eq!(r.discovery().unwrap()["fragments"], mask);
        let mut saved = reload(&r);
        assert!(saved.weave(&action).is_err());
        assert_eq!(saved, r);
        met.extend(r.met.iter().copied().map(i16::from));
    }
    let mut r = visit(1, 14);
    assert!(r.discovery().unwrap()["opening"].is_null());
    r = r.recall(&met);
    assert_eq!(r.discovery().unwrap()["opening"]["id"], "hidden");
    let move_id = code(&r, "descent");
    r.weave(&move_id).unwrap();
    assert_eq!(fight(&r).foe.sort().rank, foes::Rank::Guardian);
    assert_eq!(r.step, 15);
    assert!(r.weave(&move_id).is_err());
}

#[test]
fn thorn_awakens_after_two_wins_and_the_secret_keeper_pays_only_on_victory() {
    let mut r = visit(1, 1);
    let old_hp = r.hp;
    r.weave(&code(&r, "relic")).unwrap();
    assert_eq!(r.hp, old_hp - 2);
    r.step = 5;
    r.won = 1;
    r.arrive();
    assert_eq!(fight(&r).prepared, 0);
    r.step = 8;
    r.won = 2;
    r.arrive();
    assert_eq!(fight(&r).prepared, 1);
    r.step = 14;
    r.arrive();
    r.weave(&code(&r, "descent")).unwrap();
    assert_eq!(r.boons.block, 0);
    if let Stage::Fight(f) = &mut r.stage {
        f.foe.hp = 1;
        f.foe.block = 0
    }
    assert!(r.tactical_turn(Tactic::Strike).unwrap().fought);
    assert_eq!(r.boons.block, 4);
    assert_eq!(r.stage, Stage::Forge);
    let mut low = visit(1, 1);
    low.hp = 2;
    assert!(low.weave(&code(&low, "relic")).is_err());
}

#[test]
fn the_hour_seller_previews_and_delivers_a_usable_boon_after_reload() {
    for (chapter, attack, shield) in [(1, true, 3), (2, false, 5)] {
        let mut r = Run::moon_journey(
            kit(rules::MAGICIAN),
            chapter,
            sky(&[]),
            39,
            JourneyPath::Arcana,
        );
        r.step = 6;
        r.arrive();
        r.grace = 1;
        let door = r.discovery().unwrap();
        let offer = door["opening"]["options"][0]["effect"].as_str().unwrap();
        assert!(offer.contains(&format!("{shield} Shield")));
        assert_eq!(offer.contains("Weaken"), attack);
        r.weave(&code(&r, "hour")).unwrap();
        let mut saved = reload(&r);
        saved.step = 8;
        saved.arrive();
        assert_eq!(fight(&saved).foe.intent(0, false, false).hits > 0, attack);
        assert_eq!(fight(&saved).foe.weak, attack);
        assert_eq!(fight(&saved).block, shield);
        if !attack {
            let mut resumed = reload(&saved);
            resumed.play(None).unwrap();
            assert_eq!(fight(&resumed).round, 2);
            assert_eq!(fight(&resumed).block, 5);
        }
    }
}

#[test]
fn the_merchant_and_the_bond_are_optional_have_real_prices_and_cannot_repeat() {
    let mut r = visit(2, 6);
    r.grace = 0;
    assert!(r.discovery().unwrap()["opening"].is_null());
    r.grace = 1;
    let input = code(&r, "hour");
    r.weave(&input).unwrap();
    assert!(r.weave(&input).is_err());
    assert_eq!(r.grace, 0);
    r.step = 8;
    r.arrive();
    assert!(!fight(&r).foe.weak);
    assert_eq!(fight(&r).block, 5);
    r.step = 13;
    r.arrive();
    r.weave(&code(&r, "trust")).unwrap();
    assert_eq!(r.discovery().unwrap()["bond"], 2);
    r.step = 18;
    r.arrive();
    assert_eq!(fight(&r).block, 1);
    if let Stage::Fight(f) = &mut r.stage {
        f.foe.turned = true;
    }
    let input = code(&r, "rupture");
    r.weave(&input).unwrap();
    // Dread deals Stress but has no hit to counter.
    assert_eq!(fight(&r).counter, 0);
    assert_eq!(fight(&r).block, 7);
    assert!(r.weave(&input).is_err());
}

#[test]
fn non_attacking_world_events_carry_their_shield_without_revealing_hidden_hits() {
    for (planet, point, kind, id, ward) in [
        (8, 2, 2, "fog", 4),
        (6, 1, 2, "chains", 5),
        (7, 4, 4, "storm", 2),
        (0, 0, 0, "rupture", 6),
    ] {
        let mut r = visit(
            if id == "rupture" { 2 } else { 1 },
            if id == "rupture" { 18 } else { 5 },
        );
        r.kit.transits.clear();
        if id == "rupture" {
            if let Stage::Fight(f) = &mut r.stage {
                f.foe.turned = true;
            }
        } else {
            r.won = 1;
            r.kit.transits.push(Transit {
                aspect: Aspect {
                    planet,
                    point,
                    kind,
                    orb: 46,
                    applying: true,
                },
            });
        }
        assert!(fight(&r).coming(&r.kit).1.is_empty());
        let shown = r.discovery().unwrap();
        let offer = shown["opening"]["options"][0]["effect"].as_str().unwrap();
        assert!(
            offer.contains(&format!("Carry up to {ward}")),
            "{id}: {offer}"
        );
        let mut attack = r.clone();
        if let Stage::Fight(f) = &mut attack.stage {
            if id == "rupture" {
                f.foe.step = 1;
            } else {
                f.foe.omen = Some((foes::MASK as u8, false));
            }
        }
        assert!(!fight(&attack).coming(&attack.kit).1.is_empty());
        if id == "fog" {
            assert!(fight(&attack).intent_obscured(&attack.kit));
            assert_eq!(
                attack.discovery().unwrap()["opening"]["options"][0]["effect"],
                offer
            );
            if let Stage::Fight(f) = &mut attack.stage {
                f.played.push(Card::Ground);
            }
        }
        assert!(!fight(&attack).intent_obscured(&attack.kit));
        assert_ne!(
            attack.discovery().unwrap()["opening"]["options"][0]["effect"],
            offer
        );
        attack.weave(&code(&attack, id)).unwrap();
        match id {
            "fog" => assert!(fight(&attack).foe.weak),
            "storm" => assert_eq!(fight(&attack).counter, 2),
            "rupture" => assert_eq!(fight(&attack).counter, 3),
            _ => assert!(fight(&attack).block >= 5),
        }
        r.weave(&code(&r, id)).unwrap();
        assert_eq!(fight(&r).counter, 0);
        assert!(fight(&r).block >= ward);
        let mut saved = reload(&r);
        saved.play(None).unwrap();
        assert_eq!(fight(&saved).round, 2);
        assert!(fight(&saved).block >= ward, "{id}");
    }
}

#[test]
fn only_the_exact_natal_contacts_open_their_world_events() {
    for (planet, point, kind, id) in [
        (8, 2, 2, "fog"),
        (4, 0, 3, "fire"),
        (6, 1, 2, "chains"),
        (9, 3, 0, "visitor"),
        (7, 4, 4, "storm"),
    ] {
        let mut r = visit(3, 5);
        r.won = 1;
        r.kit.transits = vec![Transit {
            aspect: Aspect {
                planet,
                point,
                kind,
                orb: 46,
                applying: true,
            },
        }];
        if id == "fire" {
            assert!(r.discovery().unwrap()["opening"].is_null());
            if let Stage::Fight(f) = &mut r.stage {
                f.played.push(Card::Strike);
            }
        }
        let mut other = r.clone();
        other.kit.transits[0].aspect.point = 9;
        assert!(other.discovery().unwrap()["opening"].is_null());
        let d = r.discovery().unwrap();
        assert_eq!(d["opening"]["id"], id);
        assert!(!d["opening"]["source"].is_null());
        let input = code(&r, id);
        let before = fight(&r).clone();
        r.weave(&input).unwrap();
        assert_ne!(&before, fight(&r));
        assert!(r.weave(&input).is_err());
        if id == "visitor" {
            r.step = 18;
            r.arrive();
            assert_eq!(fight(&r).tarot_veil, 2);
        }
    }
}

#[test]
fn old_saves_do_not_grow_doors_or_new_mastery_actions() {
    let mut old = Run::mirror_journey(kit(rules::MAGICIAN), 1, sky(&[]), 39, JourneyPath::Arcana);
    let mut json = serde_json::to_value(&old).unwrap();
    json.as_object_mut().unwrap().remove("trail");
    assert_eq!(serde_json::from_value::<Run>(json).unwrap(), old);
    old.choose(0).unwrap();
    assert!(old.discovery().is_none());
    assert!(old.weave("relic.012").is_err());
    old.choose(0).unwrap();
    let wire = view::run(&old, "legacy", 2);
    assert!(
        wire["fight"]["tactics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["mastery"].is_null())
    );
}
