use super::super::foes::{ECHO, HOUND, KNIGHT, MOTH, SENTINEL, SORTS};
use super::*;
use Card::{Ground, Guard, Signature, Strike};

fn kit(avatar: u8) -> Kit {
    Kit {
        avatar,
        ..Kit::default()
    }
}
/// The Stone Sentinel's fourth action is to rest, and its HP is raised so no
/// test ends by accident: an enemy that only stands there.
const RESTS: u8 = 3;
fn quiet(kit: &Kit) -> Fight {
    let mut foe = Foe::new(SENTINEL, 100, 0);
    foe.hp = 900;
    foe.max_hp = 900;
    foe.step = RESTS;
    Fight::open(kit, foe, kit.max_hp(), kit.max_hp(), 0, Boons::default())
}
/// The enemy's next action: a place in the list of one of the realm's sorts.
fn next(fight: &mut Fight, sort: usize, step: u8) {
    fight.foe.sort = sort;
    fight.foe.step = step;
}
fn rest(fight: &mut Fight) {
    next(fight, SENTINEL, RESTS);
}
/// Plays the cards and returns what happened. After a turn the enemy rests
/// again unless a test says otherwise.
fn play(fight: &mut Fight, kit: &Kit, cards: &[Card]) -> Vec<Event> {
    let mut out = Vec::new();
    for card in cards {
        fight.play(kit, *card, &mut out).unwrap();
    }
    out
}
fn sum(events: &[Event], what: What) -> i16 {
    events
        .iter()
        .filter(|e| e.what == what)
        .map(|e| e.amount)
        .sum()
}
fn count(events: &[Event], what: What) -> usize {
    events.iter().filter(|e| e.what == what).count()
}

fn evolved(avatar: u8, evolution: Evolution) -> Kit {
    Kit {
        avatar,
        charms: evolution.recipe().ingredients.to_vec(),
        evolutions: vec![evolution],
        ..Kit::default()
    }
}

#[test]
fn forge_twin_flame_adds_one_prepared_echo_per_turn_and_never_hits_after_death() {
    let k = evolved(TOWER, Evolution::TwinFlame);
    let mut f = quiet(&k);
    f.prepared = 2;
    let preview = f.foresee(&k, Strike).unwrap();
    let mut out = vec![];
    f.act(&k, Strike, &mut out).unwrap();
    assert_eq!(preview.hp_damage, 12);
    assert_eq!(sum(&out, What::Hit), 12);
    assert_eq!(count(&out, What::Hit), 3);
    assert_eq!(count(&out, What::Evolution), 1);
    let event = out
        .iter()
        .find(|event| event.what == What::Evolution)
        .unwrap();
    assert_eq!(event.note, Some("twin-flame"));
    assert_eq!(serde_json::to_value(event).unwrap()["what"], "evolution");
    f.prepared = 2;
    out.clear();
    f.act(&k, Strike, &mut out).unwrap();
    assert_eq!(count(&out, What::Evolution), 0);
    assert_eq!(count(&out, What::Hit), 2);

    for (hero_hp, foe_hp, counter) in [(40, 4, 0), (1, 900, 2)] {
        let mut f = quiet(&k);
        f.hp = hero_hp;
        f.foe.hp = foe_hp;
        f.foe_counter = counter;
        f.prepared = 2;
        let mut out = vec![];
        f.act(&k, Strike, &mut out).unwrap();
        assert_eq!(count(&out, What::Hit), 1);
        assert_eq!(count(&out, What::Evolution), 0);
    }
}

#[test]
fn forge_thorn_mirror_changes_the_counter_build_and_keeps_a_stronger_counter() {
    let k = evolved(TOWER, Evolution::ThornMirror);
    for (before, expected) in [(0, 5), (10, 10)] {
        let mut f = quiet(&k);
        f.counter = before;
        let mut out = vec![];
        f.act(&k, Strike, &mut out).unwrap();
        f.act(&k, Guard, &mut out).unwrap();
        assert_eq!(f.counter, expected);
        assert_eq!(f.prepared, 1);
        assert_eq!(count(&out, What::Evolution), 1);
        assert_eq!(sum(&out, What::Counter), expected - before);
        let changes: Vec<_> = out
            .iter()
            .filter(|event| event.what == What::Counter)
            .map(|event| event.amount)
            .collect();
        assert_eq!(
            changes,
            if before == 0 { vec![3, 2] } else { vec![] },
            "Guard and fusion report increments, never the running total"
        );
    }
}

#[test]
fn signature_counter_reports_the_signed_overwrite_without_changing_its_power() {
    let k = kit(EMPEROR);
    for (before, exalted, expected) in [
        (0, false, 4),
        (4, false, 4),
        (10, false, 4),
        (4, true, 6),
        (8, true, 6),
    ] {
        let mut f = quiet(&k);
        f.counter = before;
        f.grace = if exalted { GRACE_FULL } else { 0 };
        let mut out = vec![];
        f.act(&k, Signature, &mut out).unwrap();
        assert_eq!(
            f.counter, expected,
            "the Emperor still replaces Counter with its Signature's amount"
        );
        assert_eq!(sum(&out, What::Counter), expected - before);
        assert_eq!(count(&out, What::Counter), usize::from(before != expected));
    }
}

#[test]
fn forge_sanctuary_requires_actual_pressure_removal_and_shares_the_heal_cap() {
    let k = evolved(TOWER, Evolution::Sanctuary);
    let mut f = quiet(&k);
    f.hp = 20;
    f.pressure = 3;
    let mut out = vec![];
    f.act(&k, Ground, &mut out).unwrap();
    assert_eq!((f.hp, f.healed, f.grace), (23, 3, 1));
    assert_eq!(count(&out, What::Evolution), 1);
    f.pressure = 2;
    out.clear();
    f.act(&k, Ground, &mut out).unwrap();
    assert_eq!(f.hp, 23);
    assert_eq!(count(&out, What::Evolution), 0, "one pulse per turn");

    f.begin(&k, &mut vec![]);
    f.healed = HEALING_MOST;
    f.pressure = 2;
    f.block = 0;
    f.grace = GRACE_FULL;
    out.clear();
    f.act(&k, Ground, &mut out).unwrap();
    assert_eq!(f.hp, 23);
    assert_eq!(f.healed, HEALING_MOST);
    assert_eq!(f.block, 4, "capped healing becomes one extra Block");
    assert_eq!(f.grace, GRACE_FULL);
    assert_eq!(sum(&out, What::Heal), 0);
}

#[test]
fn forge_crownfire_pays_after_the_exalted_spend_only_once_per_fight() {
    let k = evolved(TOWER, Evolution::Crownfire);
    let mut f = quiet(&k);
    f.grace = GRACE_FULL;
    f.prepared = 2;
    let mut out = vec![];
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!(
        f.prepared, 2,
        "Crown Circuit spends two, evolution returns two"
    );
    assert_eq!(count(&out, What::Evolution), 1);
    assert!(f.block >= 3);
    f.begin(&k, &mut vec![]);
    f.grace = GRACE_FULL;
    f.prepared = 0;
    out.clear();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!(f.prepared, 0);
    assert_eq!(count(&out, What::Evolution), 0);
}

#[test]
fn forge_tidal_archive_rewards_pressure_without_hiding_the_transit_cost() {
    let mut k = evolved(TOWER, Evolution::TidalArchive);
    k.sky.push(Weather::Heat);
    let mut f = quiet(&k);
    f.pressure = 2;
    let mut out = vec![];
    f.sky_presses(&k, Weather::Heat, &mut out);
    assert_eq!((f.pressure, f.prepared, f.grace, f.block), (3, 2, 1, 5));
    assert_eq!(
        sky_effects(&out)[0].delta,
        1,
        "the sky's cost remains truthful"
    );
    assert_eq!(count(&out, What::Evolution), 1);
    f.pressure = 2;
    out.clear();
    f.press(&k, 1, &mut out);
    assert_eq!(count(&out, What::Evolution), 0);
    assert_eq!((f.prepared, f.grace), (2, 1));
}

#[test]
fn forge_stillwater_retains_only_unused_block_and_adds_to_the_real_transit() {
    let mut k = evolved(TOWER, Evolution::Stillwater);
    k.transits.push(transit(6, 6, 3));
    let mut f = quiet(&k);
    f.pressure = 2;
    let out = play(&mut f, &k, &[Ground, Guard]);
    assert_eq!(
        f.block, 9,
        "twelve unused Block: Saturn retains six, Stillwater three"
    );
    assert_eq!(count(&out, What::Evolution), 1);
    assert!(out.iter().any(|event| {
        event
            .transit
            .as_ref()
            .is_some_and(|effect| effect.stat == "block" && effect.delta == 6)
    }));
    rest(&mut f);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(
        count(&out, What::Evolution),
        0,
        "Ground must qualify again each turn"
    );

    let mut f = quiet(&k);
    f.pressure = 2;
    f.act(&k, Ground, &mut vec![]).unwrap();
    f.block = 0;
    let mut out = vec![];
    f.begin(&k, &mut out);
    assert_eq!(
        count(&out, What::Evolution),
        0,
        "spent Block cannot be retained"
    );
}

#[test]
fn forge_upgrades_pay_once_per_fight_after_the_gift_and_respect_caps() {
    for (charm, card, expected_block, expected_prepared, expected_grace) in [
        (Charm::Feather, Signature, 2, 0, 0),
        (Charm::LanternShard, Strike, 0, 1, 0),
        (Charm::ClearWater, Ground, 0, 0, 1),
    ] {
        let base = Kit {
            avatar: TOWER,
            charms: vec![charm],
            ..Kit::default()
        };
        let k = Kit {
            upgrades: vec![charm],
            ..base.clone()
        };
        let mut before = quiet(&base);
        let mut after = quiet(&k);
        before.act(&base, card, &mut vec![]).unwrap();
        after.act(&k, card, &mut vec![]).unwrap();
        assert_eq!(after.block - before.block, expected_block);
        assert_eq!(after.prepared - before.prepared, expected_prepared);
        assert_eq!(after.grace - before.grace, expected_grace);
        assert_eq!(after.upgraded, vec![charm]);
        after.upgrade_gifts(&k, &mut vec![]);
        assert_eq!(after.upgraded.len(), 1);
    }

    let k = Kit {
        avatar: TOWER,
        charms: vec![Charm::DawnThread],
        upgrades: vec![Charm::DawnThread],
        ..Kit::default()
    };
    let mut f = quiet(&k);
    f.grace = GRACE_FULL;
    f.act(&k, Signature, &mut vec![]).unwrap();
    assert_eq!(
        f.grace, 2,
        "upgrade Grace must survive the Exalted Signature's spend"
    );
    let k = Kit {
        charms: vec![Charm::WarmCoal, Charm::Hourglass],
        upgrades: vec![Charm::WarmCoal, Charm::Hourglass],
        ..Kit::default()
    };
    let mut f = quiet(&k);
    assert_eq!(f.grace, 2);
    f.round = FURY_AFTER + 3;
    assert_eq!(f.anger(&k), 0);
    f.round += 1;
    assert_eq!(f.anger(&k), 1);
}

#[test]
fn forge_save_resume_keeps_pulse_budgets_and_old_saves_have_no_growth() {
    let k = evolved(TOWER, Evolution::TwinFlame);
    let mut f = quiet(&k);
    f.prepared = 2;
    f.act(&k, Strike, &mut vec![]).unwrap();
    let restored: Fight = serde_json::from_value(serde_json::to_value(&f).unwrap()).unwrap();
    assert_eq!(restored, f);
    let mut old = serde_json::to_value(quiet(&kit(TOWER))).unwrap();
    for field in ["upgraded", "evolution_round", "evolution_fight"] {
        old.as_object_mut().unwrap().remove(field);
    }
    let restored: Fight = serde_json::from_value(old).unwrap();
    assert_eq!(restored, quiet(&kit(TOWER)));
}

#[test]
fn forge_all_22_avatars_can_finish_sampled_fights_with_each_build_automatically() {
    for avatar in 0..22 {
        for recipe in &gifts::RECIPES {
            let mut k = evolved(avatar, recipe.evolution);
            k.upgrades.push(recipe.ingredients[0]);
            k.transits = vec![transit(4, 1, 2), transit(6, 6, 3)];
            let mut f = Fight::open(&k, Foe::new(HOUND, 100, 0), HP, HP, 0, Boons::default());
            for _ in 0..30 {
                if f.over.is_some() {
                    break;
                }
                let turn = f.auto_turn(&k);
                assert!(!turn.is_empty());
                let round = f.round;
                for card in turn {
                    if f.over.is_some() || f.round != round {
                        break;
                    }
                    f.play(&k, card, &mut vec![]).unwrap();
                }
                if f.over.is_none() && f.round == round {
                    f.pass(&k, &mut vec![]).unwrap();
                }
                assert!(f.block <= BLOCK_MOST && f.prepared <= PREPARED_MOST);
                assert!(
                    f.grace <= GRACE_FULL
                        && f.healed <= HEALING_MOST
                        && f.pressure <= PRESSURE_MOST
                );
                let restored: Fight =
                    serde_json::from_value(serde_json::to_value(&f).unwrap()).unwrap();
                assert_eq!(restored.auto_turn(&k), f.auto_turn(&k));
            }
            assert_eq!(
                f.over,
                Some(true),
                "avatar {avatar}, evolution {:?}",
                recipe.evolution
            );
        }
    }
}

fn sky_effects(events: &[Event]) -> Vec<SkyEffect> {
    events.iter().filter_map(|event| event.sky).collect()
}

fn transit(planet: u8, point: u8, kind: u8) -> super::super::sky::Transit {
    super::super::sky::Transit {
        aspect: super::super::sky::Aspect {
            planet,
            point,
            kind,
            orb: 42,
            applying: true,
        },
    }
}

#[test]
fn composed_mars_moon_has_heat_repeat_risk_and_a_grounded_alternative() {
    let mut k = kit(STRENGTH);
    k.transits = vec![transit(4, 1, 2)];
    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 14);
    assert_eq!(f.pressure, 1);
    let effects: Vec<_> = out.iter().filter_map(|e| e.transit.as_ref()).collect();
    assert_eq!(
        effects
            .iter()
            .filter(|e| e.stat == "damage")
            .map(|e| e.delta)
            .sum::<i16>(),
        2
    );
    assert!(effects.iter().any(|e| e.stat == "pressure" && e.delta == 1));
    assert!(effects.iter().all(|e| e.effect_id == "transit-4-1-2"));

    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Ground, Strike]);
    assert_eq!(thrown(&out), 7);
    assert_eq!(f.pressure, 0);
    assert_eq!(sum(&out, What::Pressure), 0);
}

#[test]
fn saturn_to_saturn_retains_block_but_changing_the_natal_target_changes_the_rule() {
    let mut k = kit(STRENGTH);
    k.transits = vec![transit(6, 6, 3)];
    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(
        f.block, 6,
        "half of thirteen unused Block survives, capped at six"
    );
    assert!(
        out.iter()
            .filter_map(|e| e.transit.as_ref())
            .any(|e| e.stat == "block" && e.delta == 6)
    );
    k.transits = vec![transit(6, 3, 3)];
    let mut f = quiet(&k);
    play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.block, 0);
    assert_eq!(f.grace, 2, "Saturn to natal Venus touches Grace instead");
}

#[test]
fn fog_changes_the_automatic_plan_and_ground_reveals_it_with_one_energy_refund() {
    let mut k = kit(STRENGTH);
    k.transits = vec![transit(8, 2, 2)];
    let mut f = quiet(&k);
    next(&mut f, HOUND, 0);
    assert!(f.intent_obscured(&k));
    assert_eq!(f.auto_turn(&k).first(), Some(&Ground));
    let out = play(&mut f, &k, &[Ground]);
    assert!(!f.intent_obscured(&k));
    assert_eq!(f.energy, 2);
    assert_eq!(sum(&out, What::Energy), 1);
    assert_eq!(f.pressure, 0);
    assert!(
        out.iter()
            .filter_map(|e| e.transit.as_ref())
            .any(|e| e.stat == "visibility" && e.delta == 1)
    );
    play(&mut f, &k, &[Signature]);
    next(&mut f, HOUND, 0);
    assert!(
        !f.intent_obscured(&k),
        "clarity leaves a full following turn for a Signature"
    );
    play(&mut f, &k, &[Strike, Guard]);
    next(&mut f, HOUND, 0);
    assert!(
        f.intent_obscured(&k),
        "fog returns after the following turn"
    );
    let out = play(&mut f, &k, &[Ground]);
    assert_eq!(f.energy, 1);
    assert_eq!(sum(&out, What::Energy), 0, "refund is once per fight");
}

#[test]
fn opposing_planets_change_real_damage_and_ground_cancels_their_bonus() {
    let mut k = kit(STRENGTH);
    k.transits = vec![transit(0, 4, 4)];
    let mut f = quiet(&k);
    next(&mut f, HOUND, 0);
    let baseline = f.coming(&kit(STRENGTH)).1;
    assert_eq!(f.coming(&k).1[0], baseline[0] + 1);
    let mut out = Vec::new();
    f.act(&k, Ground, &mut out).unwrap();
    assert_eq!(f.coming(&k).1, baseline);
    f.pass(&k, &mut out).unwrap();
    assert!(
        out.iter()
            .filter_map(|e| e.transit.as_ref())
            .any(|e| e.stat == "enemyDamage" && e.delta == 0 && e.status == SkyStatus::Mitigated)
    );
}

#[test]
fn conjunction_test_flow_and_opposition_change_different_parts_of_the_exchange() {
    let mut results = Vec::new();
    for kind in [0, 2, 3, 4] {
        let mut k = kit(STRENGTH);
        k.transits = vec![transit(0, 4, kind)];
        let mut f = quiet(&k);
        f.prepared = 2;
        let out = play(&mut f, &k, &[Strike]);
        results.push((thrown(&out), f.pressure));
    }
    assert_eq!(results, [(10, 0), (9, 1), (9, 0), (8, 0)]);
    let mut k = kit(STRENGTH);
    k.transits = vec![transit(0, 1, 2)];
    let mut f = quiet(&k);
    f.pressure = 1;
    play(&mut f, &k, &[Strike]);
    assert_eq!(
        (f.pressure, f.prepared),
        (1, 2),
        "a Moon test can turn Pressure into preparation even when its cost restores Pressure"
    );
}

#[test]
fn transit_healing_cannot_change_the_enemys_advertised_attack_at_a_phase_boundary() {
    let mut k = kit(STRENGTH);
    k.transits = vec![transit(0, 0, 4)];
    for (sort, definition) in SORTS.iter().enumerate() {
        if !matches!(definition.mind, Mind::Turns(..)) {
            continue;
        }
        let mut f = Fight::open(&k, Foe::new(sort, 100, 0), HP, HP, 0, Boons::default());
        f.foe.hp = f.foe.max_hp / 2;
        let (intent, hits) = f.coming(&k);
        let mut out = Vec::new();
        let (struck, _) = f.foe_turn(&k, &mut out);
        assert_eq!(
            struck.thrown,
            hits.iter().sum::<i16>(),
            "{}",
            definition.name
        );
        assert_eq!(
            out.iter().find(|e| e.what == What::FoeActs).unwrap().note,
            Some(intent.name)
        );
        assert_eq!(sum(&out, What::FoeHeal), 1);
    }
}

#[test]
fn an_opposing_neptune_pulse_survives_the_enemy_consuming_its_weak_status() {
    let mut k = kit(STRENGTH);
    k.transits = vec![transit(8, 6, 4)];
    let mut f = quiet(&k);
    next(&mut f, HOUND, 0);
    f.foe.weak = true;
    let mut out = Vec::new();
    f.enemy(&k, &mut out);
    assert!(!f.foe.weak);
    assert_eq!(f.foe.block, 2);
    assert!(
        out.iter()
            .filter_map(|e| e.transit.as_ref())
            .any(|e| e.stat == "foeBlock" && e.delta == 2)
    );
}

#[test]
fn composed_costs_share_one_pressure_budget_and_never_erase_excess_enemy_block() {
    let mut k = kit(STRENGTH);
    k.transits = vec![transit(0, 4, 2), transit(4, 4, 2)];
    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(f.pressure, 1);
    assert_eq!(
        out.iter()
            .filter_map(|e| e.transit.as_ref())
            .filter(|e| e.stat == "pressure")
            .map(|e| e.delta)
            .sum::<i16>(),
        1
    );
    assert!(
        out.iter()
            .filter_map(|e| e.transit.as_ref())
            .any(|e| e.status == SkyStatus::Capped)
    );

    k.transits = vec![transit(0, 6, 4)];
    let mut f = quiet(&k);
    f.foe.block = 25;
    f.transit_enemy_after(
        &k,
        Struck::default(),
        f.transit_opposition_awake(&k),
        &mut Vec::new(),
    );
    assert_eq!(f.foe.block, 25);
}

#[test]
fn every_planet_natal_target_and_aspect_has_bounded_executable_rules() {
    for planet in 0..10 {
        for point in 0..10 {
            for kind in 0..5 {
                let effect = transit(planet, point, kind);
                let mut k = kit(STRENGTH);
                k.transits = vec![effect];
                k.charms = vec![Charm::LanternShard];
                let mut f = quiet(&k);
                next(&mut f, HOUND, 0);
                f.hp = 18;
                f.pressure = 2;
                f.prepared = 2;
                f.foe.hp = 450;
                f.foe.weak = true;
                f.last = vec![Guard, Ground];
                f.before = Some(Guard);
                let card = match point {
                    0 | 2 | 8 => Ground,
                    3 | 6 => Guard,
                    9 => Signature,
                    _ => Strike,
                };
                let mut out = Vec::new();
                f.act(&k, card, &mut out).unwrap();
                if f.over.is_none() {
                    f.pass(&k, &mut out).unwrap();
                }
                assert!(f.hp >= 0 && f.hp <= f.max_hp, "{effect:?}");
                assert!(
                    f.block <= BLOCK_MOST
                        && f.prepared <= PREPARED_MOST
                        && f.pressure <= PRESSURE_MOST
                        && f.grace <= GRACE_FULL
                        && f.energy <= k.energy_cap(),
                    "{effect:?}"
                );
                assert!(!effect.rule().is_empty() && !effect.response().is_empty());
                assert!(
                    out.iter()
                        .filter_map(|e| e.transit.as_ref())
                        .all(|e| e.effect_id == effect.id()),
                    "{effect:?}"
                );
                let bytes = rmp_serde::to_vec_named(&f).unwrap();
                let restored: Fight = rmp_serde::from_slice(&bytes).unwrap();
                assert_eq!(restored, f, "{effect:?}");
            }
        }
    }
}

#[test]
fn forecasts_separate_hp_damage_from_absorbed_and_stripped_block() {
    let k = kit(STRENGTH);
    let mut f = quiet(&k);
    f.foe.block = 4;
    let seen = f.foresee(&k, Strike).unwrap();
    assert_eq!((seen.hit, seen.hp_damage, seen.block_removed), (6, 2, 4));
    let hp = f.foe.hp;
    play(&mut f, &k, &[Strike]);
    assert_eq!(seen.hp_damage, hp - f.foe.hp);

    let k = kit(TOWER);
    let mut f = quiet(&k);
    f.foe.block = 7;
    let seen = f.foresee(&k, Signature).unwrap();
    // Collapse strips six Block, then its eight damage meets the remaining one.
    assert_eq!((seen.hit, seen.hp_damage, seen.block_removed), (14, 7, 7));
    let hp = f.foe.hp;
    play(&mut f, &k, &[Signature]);
    assert_eq!(seen.hp_damage, hp - f.foe.hp);

    let k = kit(STRENGTH);
    let mut f = quiet(&k);
    f.foe.hp = 3;
    let seen = f.foresee(&k, Strike).unwrap();
    assert_eq!((seen.hit, seen.hp_damage, seen.block_removed), (6, 3, 0));
    assert!(seen.wins);
    let wire = serde_json::to_value(seen).unwrap();
    assert_eq!(wire["hpDamage"], 3);
    assert_eq!(wire["blockRemoved"], 0);
}

#[test]
fn weight_provenance_records_reduction_cancellation_clearance_and_round_cap() {
    let mut k = kit(STRENGTH);
    k.sky = vec![Weather::Weight];
    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(thrown(&out), 5);
    assert_eq!(
        sky_effects(&out),
        [SkyEffect {
            effect_id: Weather::Weight,
            stat: SkyStat::Damage,
            delta: -1,
            attempted_delta: -1,
            status: SkyStatus::Applied,
        }]
    );
    assert_eq!(
        sum(&out, What::SkyPresses),
        0,
        "damage penalties are not Pressure"
    );
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(sky_effects(&out)[0].status, SkyStatus::Capped);
    assert_eq!(sky_effects(&out)[0].delta, 0);

    k.sky.push(Weather::Vitality);
    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(thrown(&out), 6);
    let effects = sky_effects(&out);
    assert_eq!(effects.len(), 2);
    assert_eq!(effects.iter().map(|e| e.delta).sum::<i16>(), 0);
    assert!(effects.iter().all(|e| e.status == SkyStatus::Applied));

    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Ground, Strike]);
    assert_eq!(thrown(&out), 7);
    let weight = sky_effects(&out)
        .into_iter()
        .find(|e| e.effect_id == Weather::Weight)
        .unwrap();
    assert_eq!(
        (weight.delta, weight.attempted_delta, weight.status),
        (0, -1, SkyStatus::Mitigated)
    );
    assert!(!f.clearance, "one eligible Strike consumes the clearance");
    let wire = serde_json::to_value(out.iter().find(|e| e.sky == Some(weight)).unwrap()).unwrap();
    assert_eq!(
        wire,
        serde_json::json!({"what":"skyEffect","amount":0,"sky":{
            "effectId":"weight","stat":"damage","delta":0,"attemptedDelta":-1,"status":"mitigated"
        }})
    );
}

#[test]
fn every_weather_names_its_actual_contribution_and_caps_do_not_double_apply() {
    for (weather, card, stat, delta) in [
        (Weather::Vitality, Strike, SkyStat::Damage, 1),
        (Weather::Foundation, Guard, SkyStat::Block, 1),
        (Weather::Shelter, Ground, SkyStat::Block, 1),
        (Weather::Adaptation, Signature, SkyStat::Pressure, -1),
        (Weather::Heat, Signature, SkyStat::Pressure, 1),
        (Weather::Weight, Strike, SkyStat::Damage, -1),
        (Weather::Echo, Signature, SkyStat::Pressure, 1),
    ] {
        let mut k = kit(FOOL);
        k.sky = vec![weather];
        let mut f = quiet(&k);
        if weather == Weather::Adaptation {
            f.pressure = 1;
        }
        if weather == Weather::Echo {
            f.last = vec![Signature];
        }
        let out = play(&mut f, &k, &[card]);
        assert_eq!(
            sky_effects(&out),
            [SkyEffect {
                effect_id: weather,
                stat,
                delta,
                attempted_delta: delta,
                status: SkyStatus::Applied
            }],
            "{weather:?}"
        );
    }
    for (weather, card) in [(Weather::Foundation, Guard), (Weather::Shelter, Ground)] {
        let mut k = kit(STRENGTH);
        k.sky = vec![weather];
        let mut f = quiet(&k);
        f.block = BLOCK_MOST;
        let out = play(&mut f, &k, &[card]);
        assert_eq!(f.block, BLOCK_MOST);
        assert_eq!(sky_effects(&out)[0].delta, 0);
        assert_eq!(sky_effects(&out)[0].status, SkyStatus::Capped);
        assert_eq!(f.energy, 1, "Shelter never discounts Ground's Energy");
    }

    let mut k = kit(FOOL);
    k.sky = vec![Weather::Heat, Weather::Echo, Weather::Sensitivity];
    let mut f = quiet(&k);
    f.last = vec![Signature];
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Signature]);
    let effects = sky_effects(&out);
    assert_eq!(effects.iter().map(|e| e.delta).sum::<i16>(), 1);
    assert_eq!(
        effects
            .iter()
            .map(|e| (e.effect_id, e.delta, e.status))
            .collect::<Vec<_>>(),
        [
            (Weather::Heat, 1, SkyStatus::Applied),
            (Weather::Echo, 0, SkyStatus::Capped),
            (Weather::Sensitivity, 0, SkyStatus::Capped),
        ]
    );
    assert_eq!(
        count(&out, What::SkyPresses),
        1,
        "legacy signals remain once per round"
    );

    let mut f = quiet(&k);
    f.pressure = PRESSURE_MOST;
    let mut out = Vec::new();
    f.sky_presses(&k, Weather::Heat, &mut out);
    assert_eq!(sky_effects(&out)[0].delta, 0);
    assert_eq!(sky_effects(&out)[0].status, SkyStatus::Capped);
    assert_eq!(f.pressure, PRESSURE_MOST);

    let mut k = kit(FOOL);
    k.sky = vec![Weather::Sensitivity];
    let mut f = quiet(&k);
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(
        sky_effects(&out),
        [SkyEffect {
            effect_id: Weather::Sensitivity,
            stat: SkyStat::Pressure,
            delta: 0,
            attempted_delta: 1,
            status: SkyStatus::Mitigated
        }]
    );
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Strike, Strike]);
    assert_eq!(sky_effects(&out)[0].status, SkyStatus::Applied);
    assert_eq!(sky_effects(&out)[0].delta, 1);
}

#[test]
fn new_build_charms_have_real_conditions_and_fire_once_per_fight() {
    let with = |charm| {
        let mut k = kit(STRENGTH);
        k.charms = vec![charm];
        k
    };
    let k = with(Charm::PrismPin);
    let mut f = quiet(&k);
    f.prepared = 1;
    assert_eq!(thrown(&play(&mut f, &k, &[Strike])), 7);
    f.prepared = 2;
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!((thrown(&out), count(&out, What::Charm)), (10, 1));
    f.prepared = 2;
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!((thrown(&out), count(&out, What::Charm)), (8, 0));

    let k = with(Charm::BriarLoop);
    let mut f = quiet(&k);
    play(&mut f, &k, &[Ground]);
    let out = play(&mut f, &k, &[Guard]);
    assert_eq!(sum(&out, What::Counter), 3);
    let out = turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(sum(&out, What::Counter), 0);
    let mut f = quiet(&k);
    turn(&mut f, &k, &[Strike, Ground]);
    let out = play(&mut f, &k, &[Guard]);
    assert_eq!(
        sum(&out, What::Counter),
        0,
        "Ground must be in this same turn"
    );

    let k = with(Charm::AnchorKnot);
    let mut f = quiet(&k);
    f.pressure = 1;
    let out = play(&mut f, &k, &[Ground]);
    assert_eq!(sum(&out, What::Block), 3);
    f.pressure = 2;
    let out = play(&mut f, &k, &[Ground]);
    assert_eq!(sum(&out, What::Block), 6);
    f.pressure = 2;
    let out = play(&mut f, &k, &[Ground]);
    assert_eq!(sum(&out, What::Block), 3);

    let k = with(Charm::DawnThread);
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!(count(&out, What::Charm), 0);
    f.grace = GRACE_FULL;
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!((f.grace, count(&out, What::Charm)), (1, 1));
    f.energy = ENERGY;
    f.grace = GRACE_FULL;
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!((f.grace, count(&out, What::Charm)), (0, 0));
}

#[test]
fn split_seal_breaks_barriers_but_never_attacks_after_either_fighter_falls() {
    let mut k = kit(TOWER);
    k.charms = vec![Charm::SplitSeal];
    let mut f = quiet(&k);
    f.foe.block = 3;
    let seen = f.foresee(&k, Strike).unwrap();
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(sum(&out, What::FoeBlocked), 3);
    assert_eq!(
        sum(&out, What::Hit),
        5,
        "second half gains two after breaking the barrier"
    );
    assert_eq!((seen.hp_damage, seen.block_removed), (5, 3));
    assert_eq!(
        count(&out, What::Passive),
        1,
        "Tower's gift remains once per round"
    );

    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(
        out.iter()
            .filter(|e| e.what == What::Hit)
            .map(|e| e.amount)
            .collect::<Vec<_>>(),
        [3, 3]
    );
    let mut f = quiet(&k);
    f.foe.hp = 2;
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(
        count(&out, What::Hit),
        1,
        "no second hit against a fallen foe"
    );
    assert_eq!(f.over, Some(true));

    let mut f = quiet(&k);
    f.hp = 3;
    f.foe.hp = 4;
    f.foe_counter = 4;
    let seen = f.foresee(&k, Strike).unwrap();
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!((f.over, f.foe.hp, f.hp), (Some(false), 1, 0));
    assert_eq!(
        count(&out, What::Hit),
        1,
        "a fatal counter prevents the finishing half"
    );
    assert_eq!((seen.hp_damage, seen.wins), (3, false));

    // The existing mutual-fall rule still applies if the first hit kills both.
    let mut f = quiet(&k);
    f.hp = 3;
    f.foe.hp = 2;
    f.foe_counter = 4;
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!((f.over, f.hp, count(&out, What::Hit)), (Some(true), 1, 1));
}

#[test]
fn thorn_aegis_converts_guard_and_attributes_foundation_to_the_real_destination() {
    for (avatar, expected_block, expected_counter, sky_stat) in [
        (STRENGTH, 4, 3, SkyStat::Block),
        (EMPEROR, 4, 4, SkyStat::Counter),
    ] {
        let mut k = kit(avatar);
        k.charms = vec![Charm::ThornAegis];
        k.sky = vec![Weather::Foundation];
        let mut f = quiet(&k);
        f.act(&k, Strike, &mut Vec::new()).unwrap();
        let seen = f.foresee(&k, Guard).unwrap();
        let mut out = Vec::new();
        f.act(&k, Guard, &mut out).unwrap();
        assert_eq!((f.block, f.counter), (expected_block, expected_counter));
        assert_eq!(
            (seen.block, seen.counter),
            (expected_block, expected_counter)
        );
        assert_eq!(
            sky_effects(&out),
            [SkyEffect {
                effect_id: Weather::Foundation,
                stat: sky_stat,
                delta: 1,
                attempted_delta: 1,
                status: SkyStatus::Applied
            }]
        );
    }
    let mut k = kit(STRENGTH);
    k.charms = vec![Charm::ThornAegis, Charm::BriarLoop];
    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Ground, Guard]);
    assert_eq!(
        sum(&out, What::Block),
        9,
        "Briar's Ground sequence does not convert Guard"
    );
    assert_eq!(sum(&out, What::Counter), 3);
}

#[test]
fn memory_and_pressure_exchange_create_a_bounded_prepared_build() {
    let mut k = kit(DEVIL);
    k.sky = vec![Weather::Heat];
    k.charms = vec![Charm::EmberBalance, Charm::PrismPin, Charm::MemoryVessel];
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!((f.pressure, f.prepared, f.weak), (0, 3, true));
    assert_eq!(sum(&out, What::Pressure), -2);
    assert_eq!(sum(&out, What::Backlash), 0);
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(thrown(&out), 9, "6 + 3 Prepared + 2 Prism, minus 2 Weak");
    assert_eq!((f.prepared, f.weak), (2, false));
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(thrown(&out), 8);
    assert_eq!(f.prepared, 0, "only the first Strike can retain Prepared");
    f.grace = 0;
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!(f.pressure, 2, "Ember Balance cannot exchange a second time");
    assert!(
        !out.iter()
            .any(|e| e.what == What::Charm && e.amount == Charm::EmberBalance as i16)
    );
}

#[test]
fn crown_circuit_trades_prepared_for_one_bounded_exalted_chain() {
    let mut k = kit(HERMIT);
    k.charms = vec![Charm::CrownCircuit, Charm::DawnThread, Charm::GildedThread];
    let mut f = quiet(&k);
    f.grace = GRACE_FULL;
    f.prepared = 4;
    let seen = f.foresee(&k, Signature).unwrap();
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!(
        (thrown(&out), f.prepared, f.grace, f.foe.weak),
        (18, 0, 2, true)
    );
    assert_eq!(
        (seen.hp_damage, seen.weakens, seen.prepared),
        (18, true, -4)
    );
    assert_eq!(sum(&out, What::Grace), 2);
    assert_eq!(sum(&out, What::Block), 4);
    f.energy = ENERGY;
    f.prepared = 4;
    f.grace = GRACE_FULL;
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!(
        (thrown(&out), f.grace),
        (21, 0),
        "Crown and Dawn are spent, not a repeating refund loop"
    );
}

#[test]
fn quiet_mirror_requires_pressure_and_a_fully_blocked_attack() {
    let mut k = kit(STRENGTH);
    k.charms = vec![Charm::QuietMirror];
    k.sky = vec![Weather::Sensitivity];
    let mut f = quiet(&k);
    f.pressure = 1;
    next(&mut f, HOUND, 0);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!((f.pressure, f.prepared, f.foe.weak), (0, 4, true));
    assert_eq!(sum(&out, What::Pressure), -1);
    assert!(sky_effects(&out).iter().all(|effect| effect.delta == 0));
    f.pressure = 1;
    next(&mut f, HOUND, 0);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.pressure, 1, "the mirror only converts once per fight");
    assert!(
        !out.iter()
            .any(|e| e.what == What::Charm && e.amount == Charm::QuietMirror as i16)
    );
    let mut f = quiet(&k);
    f.pressure = 1;
    next(&mut f, HOUND, 0);
    let out = play(&mut f, &k, &[Strike, Guard]);
    assert!(
        !out.iter()
            .any(|e| e.what == What::Charm && e.amount == Charm::QuietMirror as i16),
        "partial blocks do not trigger it"
    );
}

#[test]
fn three_paths_change_resource_flow_without_breaking_caps_or_opening_rules() {
    let mut k = kit(HERMIT);
    k.charms = vec![Charm::PathMercy];
    let mut f = Fight::open(
        &k,
        Foe::new(HOUND, 100, 0),
        HP,
        HP,
        0,
        Boons {
            block: 6,
            ..Boons::default()
        },
    );
    assert_eq!(f.prepared, 0, "opening Block is not converted");
    f.block = 0;
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(
        (f.block, f.prepared),
        (0, 3),
        "12 Guard minus nine damage leaves three to convert"
    );
    assert_eq!(sum(&out, What::Prepared), 3);
    f.prepared = PREPARED_MOST;
    next(&mut f, HOUND, 0);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.prepared, PREPARED_MOST);
    assert_eq!(sum(&out, What::Prepared), 0);

    let mut k = kit(STRENGTH);
    k.charms = vec![Charm::PathSeverity];
    let mut f = quiet(&k);
    f.grace = 2;
    let mut out = Vec::new();
    f.act(&k, Strike, &mut out).unwrap();
    assert_eq!((thrown(&out), f.grace, sum(&out, What::Grace)), (9, 1, -1));
    let mut out = Vec::new();
    f.act(&k, Strike, &mut out).unwrap();
    assert_eq!((thrown(&out), f.grace, sum(&out, What::Grace)), (6, 1, 0));
    let mut f = quiet(&k);
    f.grace = 0;
    assert_eq!(thrown(&play(&mut f, &k, &[Strike])), 6);

    let mut k = kit(STRENGTH);
    k.charms = vec![Charm::PathMiddle];
    let mut f = quiet(&k);
    f.grace = 1;
    f.pressure = 2;
    let out = play(&mut f, &k, &[Ground]);
    assert_eq!((f.pressure, f.grace, sum(&out, What::Grace)), (0, 2, 1));
    let mut f = quiet(&k);
    f.grace = GRACE_FULL;
    f.pressure = 2;
    let out = play(&mut f, &k, &[Ground]);
    assert_eq!((f.grace, sum(&out, What::Grace)), (GRACE_FULL, 0));
}

#[test]
fn automatic_turns_are_legal_deterministic_and_finish_real_fights_for_every_avatar() {
    let skies: &[&[Weather]] = &[
        &[],
        &[Weather::Heat, Weather::Sensitivity],
        &[Weather::Weight, Weather::Echo],
        &[Weather::Vitality, Weather::Foundation, Weather::Shelter],
    ];
    for avatar in 0..AVATARS {
        for sky in skies {
            let mut k = kit(avatar);
            k.sky = sky.to_vec();
            k.charms = vec![
                Charm::PrismPin,
                Charm::BriarLoop,
                Charm::AnchorKnot,
                Charm::DawnThread,
                Charm::SplitSeal,
                Charm::ThornAegis,
                Charm::MemoryVessel,
                Charm::EmberBalance,
                Charm::CrownCircuit,
                Charm::QuietMirror,
                [Charm::PathMercy, Charm::PathSeverity, Charm::PathMiddle][usize::from(avatar) % 3],
            ];
            for foe in [SENTINEL, MOTH, KNIGHT, super::super::foes::BELLKEEPER] {
                let mut f = Fight::open(&k, Foe::new(foe, 112, 1), HP, HP, 0, Boons::default());
                for _ in 0..64 {
                    if f.over.is_some() {
                        break;
                    }
                    let before = rmp_serde::to_vec_named(&f).unwrap();
                    let restored: Fight = rmp_serde::from_slice(&before).unwrap();
                    let cards = f.auto_turn(&k);
                    assert_eq!(cards, restored.auto_turn(&k));
                    assert_eq!(
                        rmp_serde::to_vec_named(&f).unwrap(),
                        before,
                        "planning is read only"
                    );
                    assert!(!cards.is_empty() && cards.len() <= 2);
                    assert!(cards.iter().map(|card| card.cost()).sum::<u8>() <= f.energy);
                    let round = f.round;
                    let mut events = Vec::new();
                    for card in cards {
                        assert_eq!(f.round, round, "a plan never spills into another turn");
                        f.play(&k, card, &mut events).unwrap();
                        if f.over.is_some() {
                            break;
                        }
                    }
                    assert!(f.over.is_some() || f.round == round + 1);
                }
                assert!(
                    f.over.is_some(),
                    "automatic battle stalled: {avatar} {sky:?} {foe}"
                );
            }
        }
    }
    // A resumed manual save can have one Energy left. Auto preserves it.
    let k = kit(FOOL);
    let mut f = quiet(&k);
    play(&mut f, &k, &[Ground]);
    let cards = f.auto_turn(&k);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].cost(), 1);
}
/// A whole quiet turn: the cards, then the enemy resting. Grace is put away
/// afterwards, so that a test of one rule is not answered by another.
fn turn(fight: &mut Fight, kit: &Kit, cards: &[Card]) -> Vec<Event> {
    let out = flow(fight, kit, cards);
    fight.grace = 0;
    out
}
/// The same, with Grace left to fill.
fn flow(fight: &mut Fight, kit: &Kit, cards: &[Card]) -> Vec<Event> {
    rest(fight);
    let out = play(fight, kit, cards);
    rest(fight);
    out
}
/// The damage the cards threw at the enemy, its Block included.
fn thrown(events: &[Event]) -> i16 {
    sum(events, What::Hit) + sum(events, What::FoeBlocked)
}
fn shadows(events: &[Event]) -> usize {
    count(events, What::Shadow)
}

#[test]
fn the_roster_is_whole_and_every_character_has_the_same_cards() {
    use super::super::roster::AVATARS as ROSTER;
    assert_eq!(ROSTER.len(), usize::from(AVATARS));
    let mut ids: Vec<&str> = ROSTER.iter().map(|a| a.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 22);
    for (at, avatar) in ROSTER.iter().enumerate() {
        for text in [
            avatar.name,
            avatar.numeral,
            avatar.theme,
            avatar.passive,
            avatar.passive_text,
            avatar.signature,
            avatar.signature_text,
            avatar.shadow_text,
            avatar.scene,
        ] {
            assert!(!text.is_empty(), "{}", avatar.id);
            // The product's voice: no dashes, no exclamation, no semicolon.
            assert!(
                !text.contains(['—', '–', '!', ';']),
                "{}: {text}",
                avatar.id
            );
        }
        assert!(avatar.plan.iter().all(|t| usize::from(*t) < TURNS.len()));
        assert!((30..=80).contains(&avatar.duel_hp), "{}", avatar.id);
        assert!((28..=60).contains(&avatar.challenge_hp), "{}", avatar.id);
        // The same 40 HP, 2 Energy and four cards for all, and a Signature
        // that can be played on the first turn of any fight.
        let k = kit(at as u8);
        let mut f = quiet(&k);
        assert_eq!((f.hp, f.max_hp, f.energy), (HP, HP, ENERGY));
        assert!(f.foresee(&k, Signature).is_some(), "{}", avatar.id);
        play(&mut f, &k, &[Signature]);
        assert_eq!(f.round, 2, "{}", avatar.id);
    }
}

#[test]
fn cards_cost_what_they_say_and_the_enemy_acts_when_the_energy_is_spent() {
    let k = kit(FOOL);
    let mut f = quiet(&k);
    assert_eq!(
        Card::ALL.map(Card::cost),
        [1, 1, 1, 2],
        "Strike, Guard, Ground, Signature"
    );
    // One card: the turn is still the player's.
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!((f.energy, f.round, count(&out, What::FoeActs)), (1, 1, 0));
    // A Signature needs both Energy, and a refusal changes nothing.
    let before = f.clone();
    assert_eq!(f.play(&k, Signature, &mut Vec::new()), Err(Refusal::Energy));
    assert_eq!(f, before);
    assert!(f.foresee(&k, Signature).is_none());
    // The second card spends the turn: the enemy acts, and a new turn begins
    // with 2 Energy. None is carried over.
    let out = play(&mut f, &k, &[Guard]);
    assert_eq!(
        (f.energy, f.round, count(&out, What::FoeActs)),
        (ENERGY, 2, 1)
    );
    // Ending the turn early does the same and keeps nothing.
    rest(&mut f);
    play(&mut f, &k, &[Strike]);
    f.pass(&k, &mut Vec::new()).unwrap();
    assert_eq!((f.energy, f.round), (ENERGY, 3));
    // A finished fight takes no card.
    f.foe.hp = 1;
    rest(&mut f);
    play(&mut f, &k, &[Strike]);
    assert_eq!(f.over, Some(true));
    assert_eq!(f.play(&k, Strike, &mut Vec::new()), Err(Refusal::Over));
    assert_eq!(f.pass(&k, &mut Vec::new()), Err(Refusal::Over));
}

#[test]
fn block_is_temporary_for_both_sides_and_capped() {
    let k = kit(STRENGTH);
    let mut f = quiet(&k);
    // The player's Block takes the enemy's hit, then expires when the next
    // player turn begins.
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Blocked), 7);
    assert_eq!(sum(&out, What::Hurt), 0);
    assert_eq!((f.hp, f.block), (HP, 0));
    // The enemy's Block is gained after it acts, takes the player's hits, and
    // expires when its own next turn begins.
    next(&mut f, KNIGHT, 0);
    play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.foe.block, 9);
    let hp = f.foe.hp;
    rest(&mut f);
    play(&mut f, &k, &[Strike]);
    // Strength blocked the Swipe whole, so this Strike was Prepared: 6 + 2.
    assert_eq!((f.foe.block, f.foe.hp), (1, hp));
    play(&mut f, &k, &[Guard]);
    assert_eq!(f.foe.block, 0);
    // No more than 18, whatever is stacked.
    let k = kit(EMPEROR);
    let mut f = quiet(&k);
    f.block = 12;
    play(&mut f, &k, &[Signature]);
    let mut f = quiet(&k);
    f.block = 15;
    play(&mut f, &k, &[Guard]);
    assert_eq!(f.block, 18);
}

#[test]
fn prepared_adds_to_the_next_strike_and_stops_at_four() {
    let k = kit(HANGED);
    let mut f = quiet(&k);
    // The Hanged Man's first Ground gives 4. More cannot be held.
    let out = play(&mut f, &k, &[Ground]);
    assert_eq!((f.prepared, sum(&out, What::Prepared)), (4, 4));
    f.ready(3, &mut Vec::new());
    assert_eq!(f.prepared, 4);
    // The next Strike spends all of it.
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!((thrown(&out), f.prepared), (10, 0));
    // A Signature that does not say so leaves Prepared alone.
    let k = kit(FOOL);
    let mut f = quiet(&k);
    f.prepared = 3;
    let out = play(&mut f, &k, &[Signature]);
    assert_eq!((thrown(&out), f.prepared), (10, 3));
}

#[test]
fn weak_softens_one_attack_and_then_is_gone() {
    // The player, left Weak by the Pierced Heart's ache: the next attack lands
    // 2 softer, the one after it does not.
    let k = kit(FOOL);
    let mut f = quiet(&k);
    next(&mut f, HOUND, 2);
    play(&mut f, &k, &[Guard, Guard]);
    assert!(f.weak);
    rest(&mut f);
    let out = play(&mut f, &k, &[Strike, Strike]);
    assert_eq!(
        out.iter()
            .filter(|e| e.what == What::Hit)
            .map(|e| e.amount)
            .collect::<Vec<_>>(),
        [0, 5],
        "4 of the first Strike and 1 of the second went into the ache's 5 Block"
    );
    assert_eq!(f.foe.hp, 900 - 5);
    // Unused, it is gone after the turn it was for.
    let mut f = quiet(&k);
    next(&mut f, HOUND, 2);
    play(&mut f, &k, &[Guard, Guard]);
    turn(&mut f, &k, &[Guard, Guard]);
    assert!(!f.weak);
    // The enemy, left Weak: the first hit of its next attack lands 2 softer
    // and never below nothing, and it does not stack.
    let k = kit(PRIESTESS);
    let mut f = quiet(&k);
    f.prepared = 1;
    next(&mut f, HOUND, 0);
    let out = play(&mut f, &k, &[Signature]);
    assert_eq!(
        out.iter()
            .filter(|e| e.what == What::Hurt)
            .map(|e| e.amount)
            .collect::<Vec<_>>(),
        [1, 3, 3]
    );
    assert!(!f.foe.weak);
    // The page is shown the softened hits before they land.
    let mut f = quiet(&k);
    f.foe.weak = true;
    next(&mut f, HOUND, 0);
    assert_eq!(f.coming(&k).1, [1, 3, 3]);
    f.foe.weak = true;
    assert_eq!(f.coming(&k).1, [1, 3, 3]);
}

#[test]
fn a_blow_that_ends_the_fight_is_answered_by_nothing() {
    // Justice answers lost HP with Prepared, and a sensitive sky with
    // Pressure. Neither speaks once the blow was the last one.
    let mut k = kit(JUSTICE);
    k.sky = vec![Weather::Sensitivity];
    let mut f = quiet(&k);
    f.hp = 5;
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Strike, Strike]);
    assert_eq!(
        (f.over, f.hp, f.prepared, f.pressure),
        (Some(false), 0, 0, 0)
    );
    assert_eq!(
        (
            count(&out, What::Lost),
            count(&out, What::Passive),
            count(&out, What::SkyPresses)
        ),
        (1, 0, 0),
        "{out:?}"
    );
    // The same blow, survived, is answered by both.
    let mut f = quiet(&k);
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Strike, Strike]);
    assert_eq!((f.over, f.prepared, f.pressure), (None, 1, 1));
    assert_eq!(
        (count(&out, What::Passive), count(&out, What::SkyPresses)),
        (1, 1),
        "{out:?}"
    );
}

#[test]
fn a_counter_answers_the_next_attack_once_and_does_not_wait() {
    let k = kit(EMPEROR);
    let mut f = quiet(&k);
    // Three stabs: the counter answers the first one only.
    next(&mut f, HOUND, 0);
    let out = play(&mut f, &k, &[Signature]);
    assert_eq!(sum(&out, What::Counter), 4);
    assert_eq!((f.foe.hp, f.counter), (900 - 4, 0));
    assert_eq!(f.hp, HP - 1, "8 Block against 9");
    // No attack that turn: the counter is gone with the enemy's turn.
    let mut f = quiet(&k);
    play(&mut f, &k, &[Signature]);
    assert_eq!((f.foe.hp, f.counter), (900, 0));
}

#[test]
fn healing_stops_at_six_a_fight_and_the_rest_becomes_block() {
    let k = kit(EMPRESS);
    let mut f = quiet(&k);
    f.hp = 20;
    // Bloom heals 4 and gives 6 Block.
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!((f.hp, sum(&out, What::Heal), f.block), (24, 4, 6));
    // Growth heals 1 at the start of the second turn.
    f.close(&k, &mut out);
    assert_eq!((f.hp, f.healed), (25, 5));
    // One more HP is all the fight still gives: the other 3 of the next Bloom
    // are Block, on top of its own 6.
    let before = f.clone();
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!((f.hp, f.healed, f.healing_left()), (26, 6, 0));
    assert_eq!(f.block - before.block, 3 + 6);
    // Nothing heals past the most HP: at full, all of it is Block.
    let mut f = quiet(&k);
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!((f.hp, f.healed, f.block), (HP, 0, 10));
    // Death's Ground cannot turn a full cap into more HP either.
    let k = kit(DEATH);
    let mut f = quiet(&k);
    f.hp = 10;
    f.healed = HEALING_MOST;
    f.pressure = 2;
    play(&mut f, &k, &[Ground]);
    assert_eq!((f.hp, f.block), (10, 3 + 1));
}

#[test]
fn pressure_backlashes_at_three_when_the_turn_ends_and_ground_prevents_it() {
    let k = kit(DEVIL);
    let mut f = quiet(&k);
    f.pressure = 2;
    // The Bargain's shadow brings it to 3. The turn ends: 3 HP, and Pressure
    // starts again from nothing. It comes before the enemy acts.
    let out = play(&mut f, &k, &[Signature]);
    assert_eq!((f.hp, f.pressure, f.tally.backlashes), (HP - 3, 0, 1));
    let backlash = out.iter().position(|e| e.what == What::Backlash).unwrap();
    let enemy = out.iter().position(|e| e.what == What::FoeActs).unwrap();
    assert!(backlash < enemy);
    // It never takes the last HP.
    let mut f = quiet(&k);
    f.pressure = 2;
    f.hp = 2;
    play(&mut f, &k, &[Signature]);
    assert_eq!((f.hp, f.over), (1, None));
    // It is not an enemy's hit: nothing that answers lost HP answers it.
    let k = kit(JUSTICE);
    let mut f = quiet(&k);
    f.pressure = 3;
    play(&mut f, &k, &[Strike, Strike]);
    assert_eq!((f.hp, f.prepared, f.hit.lost), (HP - 3, 0, 0));
    // Ground as the second card takes 2 off before the turn ends.
    let k = kit(FOOL);
    let mut f = quiet(&k);
    f.pressure = 3;
    play(&mut f, &k, &[Strike, Ground]);
    assert_eq!((f.hp, f.pressure, f.tally.backlashes), (HP, 1, 0));
    // The page is told a card will end the turn in a backlash, and what a
    // Ground does to that.
    let mut f = quiet(&k);
    f.pressure = 3;
    f.energy = 1;
    assert_eq!(f.foresee(&k, Strike).unwrap().backlash, 3);
    let ground = f.foresee(&k, Ground).unwrap();
    assert_eq!(
        (ground.backlash, ground.pressure, ground.ends),
        (0, -2, true)
    );
}

#[test]
fn a_shadow_and_the_sky_each_press_once_a_round_at_most_and_ground_never_does() {
    // Heat and Echo together are one Pressure a round, beside the shadow's.
    let mut k = kit(DEVIL);
    k.sky = vec![Weather::Heat, Weather::Echo];
    let mut f = quiet(&k);
    f.last = vec![Signature];
    let out = play(&mut f, &k, &[Signature]);
    assert_eq!((shadows(&out), count(&out, What::SkyPresses)), (1, 1));
    assert_eq!(sum(&out, What::Backlash), 0);
    // Sensitivity after a Heat turn adds nothing more that round.
    let mut k = kit(FOOL);
    k.sky = vec![Weather::Heat, Weather::Sensitivity];
    let mut f = quiet(&k);
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Signature]);
    assert_eq!(count(&out, What::SkyPresses), 1);
    assert_eq!(f.pressure, 1);
    assert!(f.hit.lost > 0);
    // Ground under every sky and for every character: never refused with
    // Energy in hand, never the cause of a shadow or of the sky's Pressure.
    for avatar in 0..AVATARS {
        for weather in [
            Weather::Vitality,
            Weather::Foundation,
            Weather::Shelter,
            Weather::Adaptation,
            Weather::Heat,
            Weather::Weight,
            Weather::Sensitivity,
            Weather::Echo,
        ] {
            let mut k = kit(avatar);
            k.sky = vec![weather];
            for pressure in 0..=PRESSURE_MOST {
                let mut f = quiet(&k);
                f.pressure = pressure;
                f.last = vec![Signature];
                let mut out = Vec::new();
                f.act(&k, Ground, &mut out).unwrap();
                f.act(&k, Ground, &mut out).unwrap();
                assert_eq!(
                    (shadows(&out), count(&out, What::SkyPresses)),
                    (0, 0),
                    "{avatar} {weather:?}"
                );
                assert!(f.pressure <= pressure);
            }
        }
    }
}

#[test]
fn both_down_in_one_exchange_leaves_the_player_standing() {
    // The Emperor's counter fells the enemy on the hit that would have felled him.
    let k = kit(EMPEROR);
    let mut f = quiet(&k);
    f.hp = 3;
    f.foe.hp = 4;
    next(&mut f, KNIGHT, 1);
    let out = play(&mut f, &k, &[Signature]);
    assert_eq!((f.over, f.hp, f.foe.hp), (Some(true), 1, 0));
    assert_eq!(count(&out, What::Won), 1);
    assert_eq!(count(&out, What::Lost), 0);
    // Without the counter the same hit ends the adventure.
    let k = kit(FOOL);
    let mut f = quiet(&k);
    f.hp = 3;
    next(&mut f, KNIGHT, 1);
    play(&mut f, &k, &[Strike, Strike]);
    assert_eq!((f.over, f.hp), (Some(false), 0));
}

#[test]
fn enemies_hit_harder_after_the_seventh_round_and_the_page_is_told() {
    let k = kit(FOOL);
    let mut f = quiet(&k);
    let mut seen = Vec::new();
    for _ in 0..19 {
        next(&mut f, ECHO, 0);
        seen.push((f.round, f.anger(&k), f.coming(&k).1[0]));
        f.hp = HP;
        play(&mut f, &k, &[Guard, Guard]);
    }
    assert_eq!(
        seen.iter().map(|s| s.1).collect::<Vec<_>>(),
        [0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10]
    );
    assert!(seen.iter().all(|(_, anger, hit)| *hit == 7 + anger));
    // What is shown is what lands, the two-hit attack included: only the
    // first hit grows.
    let mut f = quiet(&k);
    f.round = 9;
    next(&mut f, ECHO, 1);
    assert_eq!(f.coming(&k).1, [6, 4]);
    let out = play(&mut f, &k, &[Strike, Strike]);
    assert_eq!(sum(&out, What::Hurt) + sum(&out, What::Blocked), 10);
    // The Hourglass holds it back two rounds.
    let mut k = kit(FOOL);
    k.charms = vec![Charm::Hourglass];
    let mut f = quiet(&k);
    f.round = 9;
    assert_eq!(f.anger(&k), 0);
    f.round = 10;
    assert_eq!(f.anger(&k), 1);
}

#[test]
fn every_passive_follows_its_own_rule() {
    // The Fool: the first basic card of a fight, whichever it is.
    let k = kit(FOOL);
    let mut f = quiet(&k);
    play(&mut f, &k, &[Strike]);
    assert_eq!(f.block, 2);
    play(&mut f, &k, &[Guard]);
    assert_eq!(f.block, 0, "a new turn");
    let out = turn(&mut f, &k, &[Guard, Ground]);
    assert_eq!(sum(&out, What::Block), 6 + 3);

    // The Magician: a Strike right after Guard or Ground, across turns too.
    let k = kit(MAGICIAN);
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Strike, Guard]);
    assert_eq!(thrown(&out), 6);
    let out = turn(&mut f, &k, &[Strike, Ground]);
    assert_eq!(
        thrown(&out),
        8,
        "after the Guard that closed the turn before"
    );
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 8 + 6);
    // Once a round.
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 12);

    // The High Priestess: the first Ground of a round.
    let k = kit(PRIESTESS);
    let mut f = quiet(&k);
    turn(&mut f, &k, &[Ground, Ground]);
    assert_eq!(f.prepared, 2);
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(f.prepared, 4);

    // The Empress: turns 2 and 4, and no others.
    let k = kit(EMPRESS);
    let mut f = quiet(&k);
    f.hp = 30;
    let mut hp = vec![f.hp];
    for _ in 0..5 {
        turn(&mut f, &k, &[Guard, Guard]);
        hp.push(f.hp);
    }
    assert_eq!(hp, [30, 31, 31, 32, 32, 32]);

    // The Emperor: the first Guard of a round.
    let k = kit(EMPEROR);
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 7 + 6);

    // The Hierophant: Guard, then Strike. Not the other way round.
    let k = kit(HIEROPHANT);
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Guard, Strike]);
    assert_eq!(sum(&out, What::Block), 6 + 2);
    let out = turn(&mut f, &k, &[Strike, Guard]);
    assert_eq!(sum(&out, What::Block), 6);

    // The Lovers: a finished turn with a Strike and a Guard or Ground.
    let k = kit(LOVERS);
    let mut f = quiet(&k);
    for (cards, block) in [
        (&[Strike, Guard][..], 7),
        (&[Ground, Strike][..], 4),
        (&[Guard, Guard][..], 12),
        (&[Strike, Strike][..], 0),
    ] {
        let out = turn(&mut f, &k, cards);
        assert_eq!(sum(&out, What::Block), block, "{cards:?}");
    }

    // The Chariot: the second Strike of a turn.
    let k = kit(CHARIOT);
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 6 + 9);
    let out = turn(&mut f, &k, &[Guard, Strike]);
    assert_eq!(thrown(&out), 6);

    // Strength: an attack blocked whole. A part-block gives nothing.
    let k = kit(STRENGTH);
    let mut f = quiet(&k);
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.prepared, 2);
    f.prepared = 0;
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Guard, Strike]);
    assert_eq!((f.prepared, f.hp), (0, HP - 1));

    // The Hermit: a turn with a Ground and no Strike.
    let k = kit(HERMIT);
    let mut f = quiet(&k);
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(f.prepared, 3);
    turn(&mut f, &k, &[Ground, Strike]);
    assert_eq!(f.prepared, 0, "the Strike spent it and the turn gave none");

    // The Wheel: Dawn, Zenith, Dusk, and round again.
    let k = kit(WHEEL);
    let mut f = quiet(&k);
    f.pressure = 3;
    let mut seen = Vec::new();
    for _ in 0..6 {
        let hour = f.hour();
        f.pressure = 3;
        let out = turn(&mut f, &k, &[Strike, Ground]);
        seen.push((hour, thrown(&out), sum(&out, What::Pressure)));
    }
    assert_eq!(
        seen,
        [
            (0, 7, -2),
            (1, 6, -2),
            (2, 6, -3),
            (0, 7, -2),
            (1, 6, -2),
            (2, 6, -3)
        ]
    );
    let mut f = quiet(&k);
    turn(&mut f, &k, &[Guard, Guard]);
    let out = turn(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 7 + 6, "Zenith");

    // Justice: an enemy turn that cost HP.
    let k = kit(JUSTICE);
    let mut f = quiet(&k);
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Strike, Strike]);
    assert_eq!((f.hp, f.prepared), (HP - 7, 1));
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.prepared, 1, "blocked whole: nothing new");

    // The Hanged Man: the first Ground of a fight, once.
    let k = kit(HANGED);
    let mut f = quiet(&k);
    turn(&mut f, &k, &[Ground, Strike]);
    assert_eq!(f.prepared, 0);
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(f.prepared, 0);

    // Death: a Ground that takes Pressure off.
    let k = kit(DEATH);
    let mut f = quiet(&k);
    f.hp = 20;
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(f.hp, 20, "no Pressure to take off");
    f.pressure = 1;
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(f.hp, 21);

    // Temperance: a finished turn with a Strike and a Ground.
    let k = kit(TEMPERANCE);
    let mut f = quiet(&k);
    f.hp = 20;
    turn(&mut f, &k, &[Strike, Ground]);
    assert_eq!(f.hp, 21);
    turn(&mut f, &k, &[Strike, Guard]);
    assert_eq!(f.hp, 21);

    // The Devil: the first Strike of a round at 1 or 2 Pressure.
    let k = kit(DEVIL);
    for (pressure, first) in [(0, 6), (1, 7), (2, 7), (3, 6)] {
        let mut f = quiet(&k);
        f.pressure = pressure;
        let mut out = Vec::new();
        f.act(&k, Strike, &mut out).unwrap();
        f.act(&k, Strike, &mut out).unwrap();
        assert_eq!(thrown(&out), first + 6, "{pressure}");
    }

    // The Tower: one card that takes the enemy's Block from something to nothing.
    let k = kit(TOWER);
    let mut f = quiet(&k);
    f.foe.block = 5;
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!((sum(&out, What::Block), f.foe.block), (2, 0));
    let mut f = quiet(&k);
    f.foe.block = 9;
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!((sum(&out, What::Block), f.foe.block), (0, 3));
    let mut f = quiet(&k);
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(sum(&out, What::Block), 0, "there was no Block to break");

    // The Star: the first Ground after an enemy turn that cost HP.
    let k = kit(STAR);
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(sum(&out, What::Block), 3 + 6);
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Strike, Strike]);
    let out = turn(&mut f, &k, &[Ground, Ground]);
    assert_eq!(sum(&out, What::Block), 5 + 3);

    // The Moon: a kind of intent other than the round before.
    let k = kit(MOON);
    let mut f = quiet(&k);
    // First round: nothing to compare with.
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 12);
    // Attack, then attack again: the same kind.
    next(&mut f, ECHO, 0);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 12);
    // Attack, then a turn of hiding: another kind.
    next(&mut f, ECHO, 2);
    let out = play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 8 + 6);

    // The Sun: the first Strike of a fight.
    let k = kit(SUN);
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 8 + 6);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 12);

    // Judgement: a Ground that takes Pressure off, once a round.
    let k = kit(JUDGEMENT);
    let mut f = quiet(&k);
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(f.prepared, 0);
    f.pressure = 3;
    turn(&mut f, &k, &[Ground, Ground]);
    assert_eq!(f.prepared, 2);

    // The World: Strike, Guard and Ground since the last Signature, once
    // each time round.
    let k = kit(WORLD);
    let mut f = quiet(&k);
    turn(&mut f, &k, &[Strike, Guard]);
    assert_eq!((f.set(), f.prepared), (3, 0));
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!((f.set(), f.prepared), (7, 2));
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(f.prepared, 2, "paid once");
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!((thrown(&out), sum(&out, What::Block), f.set()), (10, 4, 0));
    assert_eq!(shadows(&out), 0);
    turn(&mut f, &k, &[Strike, Guard]);
    turn(&mut f, &k, &[Ground, Guard]);
    assert_eq!(
        f.prepared, 2,
        "the Strike spent the first, and the set paid again after the Signature"
    );
}

/// A Signature's effect and whether its shadow answers, from a fight set up
/// by `ready`.
fn signed(avatar: u8, ready: impl Fn(&mut Fight, &Kit)) -> (Fight, Vec<Event>) {
    let k = kit(avatar);
    let mut f = quiet(&k);
    ready(&mut f, &k);
    rest(&mut f);
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    (f, out)
}

#[test]
fn every_signature_does_what_its_card_says() {
    let plain = |avatar| signed(avatar, |_, _| {});
    let (f, out) = plain(FOOL);
    assert_eq!((thrown(&out), f.block), (10, 2));
    let (f, out) = plain(MAGICIAN);
    assert_eq!((thrown(&out), f.block), (8, 4));
    let (_, out) = signed(MAGICIAN, |f, k| {
        f.energy = 3;
        f.act(k, Ground, &mut Vec::new()).unwrap();
    });
    assert_eq!(thrown(&out), 10, "right after a Ground");
    let (f, out) = signed(PRIESTESS, |f, _| f.pressure = 2);
    assert_eq!((thrown(&out), f.foe.weak, f.pressure), (10, true, 1));
    let (f, out) = signed(EMPRESS, |f, _| f.hp = 20);
    assert_eq!((thrown(&out), f.hp, f.block, f.prepared), (0, 24, 6, 2));
    let (f, out) = plain(EMPEROR);
    assert_eq!((thrown(&out), f.block, f.counter), (0, 8, 4));
    let (f, out) = plain(HIEROPHANT);
    assert_eq!((thrown(&out), f.block, f.prepared), (4, 4, 4));
    let (f, out) = plain(LOVERS);
    assert_eq!((thrown(&out), f.block), (6, 6));
    let (_, out) = plain(CHARIOT);
    assert_eq!(thrown(&out), 12);
    let (_, out) = signed(CHARIOT, |f, _| f.last = vec![Strike, Strike]);
    assert_eq!(thrown(&out), 14);
    let (f, out) = plain(STRENGTH);
    assert_eq!((thrown(&out), f.block), (6, 6));
    let (f, out) = signed(HERMIT, |f, _| f.prepared = 4);
    assert_eq!((thrown(&out), f.prepared), (14, 0));
    for (round, hit, block) in [(1, 12, 0), (2, 8, 4), (3, 6, 6), (4, 12, 0)] {
        let (f, out) = signed(WHEEL, |f, _| f.round = round);
        assert_eq!((thrown(&out), f.block), (hit, block), "round {round}");
    }
    for (lost, hit) in [(0, 8), (3, 11), (9, 12)] {
        let (_, out) = signed(JUSTICE, |f, _| f.hit.lost = lost);
        assert_eq!(thrown(&out), hit);
    }
    let (f, out) = plain(HANGED);
    assert_eq!((thrown(&out), f.block, f.prepared), (0, 8, 4));
    for (pressure, hit, left) in [(0, 10, 0), (1, 12, 0), (2, 14, 0), (3, 14, 1)] {
        let (f, out) = signed(DEATH, |f, _| f.pressure = pressure);
        // The shadow of a Transform at no Pressure is laid on afterwards.
        let after = if pressure == 0 { 1 } else { left };
        assert_eq!((thrown(&out), f.pressure), (hit, after), "{pressure}");
    }
    let (f, out) = signed(TEMPERANCE, |f, _| f.pressure = 2);
    assert_eq!((thrown(&out), f.block, f.pressure), (8, 4, 1));
    let (f, out) = plain(DEVIL);
    assert_eq!((thrown(&out), f.pressure), (14, 1));
    // The Tower: 12 into an open enemy. Against Block, up to 6 of it goes
    // first and 8 follows.
    let (_, out) = plain(TOWER);
    assert_eq!(thrown(&out), 12);
    let (f, out) = signed(TOWER, |f, _| f.foe.block = 9);
    assert_eq!((f.foe.block, f.foe.hp), (0, 900 - 5));
    assert_eq!(sum(&out, What::FoeBlocked), 9);
    let (f, _) = signed(TOWER, |f, _| f.foe.block = 4);
    assert_eq!((f.foe.block, f.foe.hp, f.block), (0, 900 - 8, 2));
    let (f, out) = signed(STAR, |f, _| f.hp = 20);
    assert_eq!((thrown(&out), f.hp), (8, 23));
    let (f, out) = plain(MOON);
    assert_eq!((thrown(&out), f.block), (8, 4));
    let (f, out) = signed(SUN, |f, _| f.pressure = 1);
    assert_eq!((thrown(&out), f.pressure), (12, 0));
    let (f, out) = signed(JUDGEMENT, |f, _| f.pressure = 2);
    assert_eq!((thrown(&out), f.pressure), (12, 1));
    let (_, out) = signed(JUDGEMENT, |f, _| f.prepared = 2);
    assert_eq!(thrown(&out), 10, "no Pressure to remove");
    let (f, out) = plain(WORLD);
    assert_eq!((thrown(&out), f.block), (6, 4));
}

#[test]
fn every_shadow_answers_its_own_moment_and_no_other() {
    let again = |f: &mut Fight, _: &Kit| f.last = vec![Signature];
    let after = |cards: &'static [Card]| move |f: &mut Fight, _: &Kit| f.last = cards.to_vec();
    let shadowed = |avatar, ready: &dyn Fn(&mut Fight, &Kit)| {
        let (_, out) = signed(avatar, ready);
        shadows(&out) == 1
    };
    let none = |_: &mut Fight, _: &Kit| {};
    // The same Signature two turns running.
    for avatar in [FOOL, EMPRESS, EMPEROR, TOWER] {
        assert!(shadowed(avatar, &again), "{avatar}");
        assert!(!shadowed(avatar, &none), "{avatar}");
        assert!(!shadowed(avatar, &after(&[Strike, Strike])), "{avatar}");
    }
    // The Magician: no Guard and no Ground the turn before, or no turn before.
    assert!(shadowed(MAGICIAN, &none));
    assert!(shadowed(MAGICIAN, &after(&[Strike, Strike])));
    assert!(!shadowed(MAGICIAN, &after(&[Strike, Guard])));
    assert!(!shadowed(MAGICIAN, &after(&[Ground])));
    // The High Priestess and Judgement: neither Pressure nor Prepared.
    for avatar in [PRIESTESS, JUDGEMENT] {
        assert!(shadowed(avatar, &none));
        assert!(!shadowed(avatar, &|f, _| f.prepared = 1));
        assert!(!shadowed(avatar, &|f, _| f.pressure = 1));
    }
    // The Hierophant: no Guard the turn before, or no turn before.
    assert!(shadowed(HIEROPHANT, &none));
    assert!(shadowed(HIEROPHANT, &after(&[Ground, Strike])));
    assert!(!shadowed(HIEROPHANT, &after(&[Guard, Strike])));
    // The Chariot: a turn of Strikes or Drive alone before it.
    assert!(!shadowed(CHARIOT, &none));
    assert!(shadowed(CHARIOT, &after(&[Strike, Strike])));
    assert!(shadowed(CHARIOT, &after(&[Strike])));
    assert!(shadowed(CHARIOT, &again));
    assert!(!shadowed(CHARIOT, &after(&[Strike, Guard])));
    assert!(!shadowed(CHARIOT, &after(&[Ground, Ground])));
    // Strength and the Sun: 2 Pressure or more before the card.
    for avatar in [STRENGTH, SUN] {
        assert!(!shadowed(avatar, &|f, _| f.pressure = 1), "{avatar}");
        assert!(shadowed(avatar, &|f, _| f.pressure = 2), "{avatar}");
    }
    // The Sun's Radiance still takes 1 off first: 2 comes to 2 again.
    let (f, _) = signed(SUN, |f, _| f.pressure = 2);
    assert_eq!(f.pressure, 2);
    // The Hermit: no Prepared.
    assert!(shadowed(HERMIT, &none));
    assert!(!shadowed(HERMIT, &|f, _| f.prepared = 1));
    // The Wheel: at Dawn, after a Signature turn.
    assert!(!shadowed(WHEEL, &none));
    assert!(shadowed(WHEEL, &|f, _| {
        f.round = 4;
        f.last = vec![Signature];
    }));
    assert!(!shadowed(WHEEL, &|f, _| {
        f.round = 2;
        f.last = vec![Signature];
    }));
    // Justice: an enemy turn that neither cost HP nor was blocked, or none yet.
    assert!(shadowed(JUSTICE, &none));
    assert!(!shadowed(JUSTICE, &|f, _| f.hit.lost = 2));
    assert!(!shadowed(JUSTICE, &|f, _| f.hit.blocked = true));
    // The Hanged Man: Prepared already in hand.
    assert!(!shadowed(HANGED, &none));
    assert!(shadowed(HANGED, &|f, _| f.prepared = 1));
    // Death: no Pressure.
    assert!(shadowed(DEATH, &none));
    assert!(!shadowed(DEATH, &|f, _| f.pressure = 1));
    // Temperance: no Pressure, right after a Blend.
    assert!(!shadowed(TEMPERANCE, &none));
    assert!(shadowed(TEMPERANCE, &again));
    assert!(!shadowed(TEMPERANCE, &|f, _| {
        f.pressure = 1;
        f.last = vec![Signature];
    }));
    // The Devil: always.
    assert!(shadowed(DEVIL, &none));
    assert!(shadowed(DEVIL, &|f, _| f.pressure = 2));
    // The Star: above three quarters of its HP.
    assert!(shadowed(STAR, &none));
    assert!(shadowed(STAR, &|f, _| f.hp = 31));
    assert!(!shadowed(STAR, &|f, _| f.hp = 30));
    // The Moon: an intent with no attack in it. `signed` leaves the enemy resting.
    assert!(shadowed(MOON, &none));
    let k = kit(MOON);
    let mut f = quiet(&k);
    next(&mut f, ECHO, 0);
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!(shadows(&out), 0);
    next(&mut f, MOTH, 2);
    f.energy = 2;
    f.now = 0;
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!(shadows(&out), 1, "a dream alone is no attack");
    // The World: before the three are played.
    assert!(shadowed(WORLD, &none));
    assert!(!shadowed(WORLD, &|f, _| f.set = WHOLE));
    // The Lovers: two finished turns of Strikes alone. A Signature is not one.
    let k = kit(LOVERS);
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(shadows(&out), 0);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!((shadows(&out), f.pressure), (1, 1));
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!(shadows(&out), 0);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(shadows(&out), 0, "the Union broke the run of Strikes");
    // A shadow reads the fight before the card: the Pressure a card removes
    // does not hide the Pressure it was played at.
    let (f, out) = signed(STRENGTH, |f, _| f.pressure = 2);
    assert_eq!((shadows(&out), f.pressure), (1, 3));
    // The page is shown the shadow before the card is played.
    let k = kit(HERMIT);
    let f = quiet(&k);
    let seen = f.foresee(&k, Signature).unwrap();
    assert!(seen.shadow);
    assert_eq!((seen.hit, seen.pressure), (10, 1));
}

#[test]
fn the_sky_moves_a_card_by_one_and_says_so() {
    let under = |avatar, weather| {
        let mut k = kit(avatar);
        k.sky = vec![weather];
        let f = quiet(&k);
        (k, f)
    };
    let (k, mut f) = under(STRENGTH, Weather::Vitality);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!((thrown(&out), count(&out, What::SkyHelps)), (7 + 6, 1));
    let (k, mut f) = under(STRENGTH, Weather::Foundation);
    let out = turn(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 7 + 6);
    let (k, mut f) = under(STRENGTH, Weather::Shelter);
    let out = turn(&mut f, &k, &[Ground, Ground]);
    assert_eq!(sum(&out, What::Block), 4 + 3);
    // Adaptation: the first Signature of a fight takes 1 Pressure off, after
    // everything else the card does.
    let (k, mut f) = under(DEVIL, Weather::Adaptation);
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!((f.pressure, count(&out, What::SkyHelps)), (0, 1));
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!((f.pressure, count(&out, What::SkyHelps)), (1, 0));
    // Heat: every Signature.
    let (k, mut f) = under(FOOL, Weather::Heat);
    turn(&mut f, &k, &[Signature]);
    assert_eq!(f.pressure, 1);
    turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(f.pressure, 1);
    // Weight: the first Strike of a round, unless a Ground cleared the way.
    let (k, mut f) = under(STRENGTH, Weather::Weight);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 5 + 6);
    let out = turn(&mut f, &k, &[Ground, Strike]);
    assert_eq!(thrown(&out), 6, "cleared by the Ground before it");
    assert!(!f.clearance);
    let out = turn(&mut f, &k, &[Strike, Ground]);
    assert_eq!(thrown(&out), 5);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(
        thrown(&out),
        12,
        "the Ground that closed the turn before clears this one"
    );
    // Two Grounds are still one clearance.
    turn(&mut f, &k, &[Ground, Ground]);
    turn(&mut f, &k, &[Strike, Guard]);
    let out = turn(&mut f, &k, &[Strike, Guard]);
    assert_eq!(thrown(&out), 5);
    // Vitality and Weight together come to nothing.
    let mut k = kit(STRENGTH);
    k.sky = vec![Weather::Vitality, Weather::Weight];
    let mut f = quiet(&k);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 12);
    // Sensitivity: HP lost to the enemy, once a round. A blocked hit is none.
    let (k, mut f) = under(FOOL, Weather::Sensitivity);
    next(&mut f, HOUND, 0);
    play(&mut f, &k, &[Strike, Strike]);
    assert_eq!((f.pressure, f.hp), (1, HP - 9 + 2));
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.pressure, 1);
    // Echo: a Signature right after a Signature turn.
    let (k, mut f) = under(STRENGTH, Weather::Echo);
    turn(&mut f, &k, &[Signature]);
    assert_eq!(f.pressure, 0);
    turn(&mut f, &k, &[Signature]);
    assert_eq!(f.pressure, 1);
    turn(&mut f, &k, &[Strike, Guard]);
    turn(&mut f, &k, &[Signature]);
    assert_eq!(f.pressure, 1);
    // No sky takes a card away or changes the Energy of a turn.
    for weather in [
        Weather::Heat,
        Weather::Weight,
        Weather::Sensitivity,
        Weather::Echo,
    ] {
        let (k, f) = under(FOOL, weather);
        assert_eq!(f.energy, ENERGY);
        assert!(Card::ALL.iter().all(|card| f.foresee(&k, *card).is_some()));
    }
}

#[test]
fn charms_work_once_a_fight_where_they_say_so() {
    let with = |avatar, charm| {
        let mut k = kit(avatar);
        k.charms = vec![charm];
        let f = quiet(&k);
        (k, f)
    };
    let (k, mut f) = with(STRENGTH, Charm::Iron);
    let out = turn(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 8 + 6);
    let out = turn(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 12);
    let (k, mut f) = with(STRENGTH, Charm::LanternShard);
    let out = turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(thrown(&out), 8 + 6);
    // Root Stone heals within the fight's limit.
    let (k, mut f) = with(STRENGTH, Charm::RootStone);
    f.hp = 20;
    turn(&mut f, &k, &[Ground, Ground]);
    assert_eq!((f.hp, f.healed), (22, 2));
    // The Mirror answers the first attack blocked whole.
    let (k, mut f) = with(FOOL, Charm::Mirror);
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.foe.hp, 900 - 3);
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.foe.hp, 900 - 3);
    let (k, mut f) = with(STRENGTH, Charm::EmberThread);
    turn(&mut f, &k, &[Ground, Ground]);
    assert_eq!(f.prepared, 2);
    let (k, mut f) = with(STRENGTH, Charm::Feather);
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!(sum(&out, What::Block), 6 + 2);
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!(sum(&out, What::Block), 6);
    // The Quiet Bell softens the first backlash only.
    let (k, mut f) = with(FOOL, Charm::QuietBell);
    f.pressure = 3;
    turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(f.hp, HP - 2);
    f.pressure = 3;
    turn(&mut f, &k, &[Strike, Strike]);
    assert_eq!(f.hp, HP - 2 - 3);
    // The Silver Scale: the first enemy turn that costs HP.
    let (k, mut f) = with(FOOL, Charm::SilverScale);
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Strike, Strike]);
    assert!(f.foe.weak);
    next(&mut f, ECHO, 0);
    assert_eq!(f.coming(&k).1, [5]);
    // Star Seed: the first Signature below half HP.
    let (k, mut f) = with(STRENGTH, Charm::StarSeed);
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!(sum(&out, What::Block), 6);
    f.hp = 19;
    let out = turn(&mut f, &k, &[Signature]);
    assert_eq!(sum(&out, What::Block), 6 + 3);
    // The Sealed Letter: the first Signature that deals damage.
    let (k, mut f) = with(STRENGTH, Charm::SealedLetter);
    f.act(&k, Signature, &mut Vec::new()).unwrap();
    assert!(f.foe.weak);
    let (k, mut f) = with(FOOL, Charm::ClearWater);
    f.pressure = 3;
    play(&mut f, &k, &[Ground]);
    assert_eq!(f.pressure, 0);
    // The game's own six.
    let (k, mut f) = with(STRENGTH, Charm::TwinCoin);
    let out = turn(&mut f, &k, &[Guard, Guard]);
    assert_eq!(sum(&out, What::Block), 6 + 8);
    let (k, mut f) = with(STRENGTH, Charm::Whetstone);
    f.foe.block = 20;
    let out = play(&mut f, &k, &[Strike]);
    assert_eq!(thrown(&out), 8);
    let (k, mut f) = with(FOOL, Charm::TideGlass);
    f.pressure = 2;
    next(&mut f, MOTH, 2);
    play(&mut f, &k, &[Strike, Strike]);
    assert_eq!(
        (f.pressure, f.block),
        (3, 0),
        "its Block was for the turn it came in"
    );
    let (k, f) = with(FOOL, Charm::WarmCoal);
    assert_eq!(f.grace, 1);
    let _ = k;
    // Two charms that work in the same round are remembered as a pair.
    let mut k = kit(STRENGTH);
    k.charms = vec![Charm::TwinCoin, Charm::Iron];
    let mut f = quiet(&k);
    turn(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.tally.pairs, [(Charm::Iron, Charm::TwinCoin)]);
}

#[test]
fn grace_fills_and_an_exalted_signature_is_half_as_strong_again_without_its_shadow() {
    let k = kit(DEVIL);
    let mut f = quiet(&k);
    assert_eq!(f.grace, 0);
    // One at the start of each turn after the first.
    flow(&mut f, &k, &[Strike, Strike]);
    flow(&mut f, &k, &[Strike, Strike]);
    assert_eq!(f.grace, 2);
    // Not yet full: the Bargain is itself, shadow and all.
    let seen = f.foresee(&k, Signature).unwrap();
    assert!(!seen.exalted && seen.shadow);
    flow(&mut f, &k, &[Strike, Strike]);
    assert_eq!(f.grace, GRACE_FULL);
    // Full: 14 comes to 21, the shadow stays quiet, and Grace is spent.
    let seen = f.foresee(&k, Signature).unwrap();
    assert!(seen.exalted && !seen.shadow);
    assert_eq!((seen.hit, seen.pressure), (21, 0));
    let hp = f.foe.hp;
    let out = play(&mut f, &k, &[Signature]);
    assert_eq!((hp - f.foe.hp, f.pressure, f.tally.exalted), (21, 0, 1));
    assert_eq!(count(&out, What::Exalted), 1);
    assert_eq!(f.grace, 1, "spent, then one for the new turn");
    // Blocking does not hurry it, and a backlash empties it.
    let k = kit(FOOL);
    let mut f = quiet(&k);
    next(&mut f, ECHO, 0);
    play(&mut f, &k, &[Guard, Guard]);
    assert_eq!(f.grace, 1);
    f.pressure = 3;
    flow(&mut f, &k, &[Strike, Strike]);
    assert_eq!(
        f.grace, 1,
        "emptied by the backlash, then one for the new turn"
    );
    // Half as much again, rounded up, of everything the card gives.
    assert_eq!([4, 6, 8, 10, 3].map(exalt), [6, 9, 12, 15, 5]);
    let k = kit(EMPEROR);
    let mut f = quiet(&k);
    f.grace = GRACE_FULL;
    play(&mut f, &k, &[Signature]);
    let k = kit(STAR);
    let mut f = quiet(&k);
    f.grace = GRACE_FULL;
    f.hp = 20;
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!((thrown(&out), f.hp), (12, 25));
    // The sky's own Pressure is not the shadow's: Heat still answers.
    let mut k = kit(FOOL);
    k.sky = vec![Weather::Heat];
    let mut f = quiet(&k);
    f.grace = GRACE_FULL;
    f.last = vec![Signature];
    let mut out = Vec::new();
    f.act(&k, Signature, &mut out).unwrap();
    assert_eq!((shadows(&out), count(&out, What::SkyPresses)), (0, 1));
}

#[test]
fn what_a_card_shows_is_what_it_does() {
    // Every card of every character, from many fights in progress: the
    // numbers on the card are the numbers that happen.
    let mut dice = 0x5EED_u64;
    let mut roll = |n: u64| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        dice % n
    };
    let weathers = [
        Weather::Vitality,
        Weather::Foundation,
        Weather::Shelter,
        Weather::Adaptation,
        Weather::Heat,
        Weather::Weight,
        Weather::Sensitivity,
        Weather::Echo,
    ];
    let mut checked = 0;
    for avatar in 0..AVATARS {
        for game in 0..40 {
            let mut k = kit(avatar);
            k.sky = vec![weathers[game % 8], weathers[(game / 8 + 3) % 8]];
            k.charms = vec![Charm::Iron, Charm::QuietBell, Charm::Feather];
            let sort = [ECHO, MOTH, HOUND, KNIGHT][game % 4];
            let mut f = Fight::open(&k, Foe::new(sort, 400, 0), HP, HP, 0, Boons::default());
            for _ in 0..60 {
                if f.over.is_some() {
                    break;
                }
                let card = Card::ALL[roll(4) as usize];
                let Some(seen) = f.foresee(&k, card) else {
                    assert!(f.energy < card.cost());
                    f.pass(&k, &mut Vec::new()).unwrap();
                    continue;
                };
                let before = f.clone();
                let mut out = Vec::new();
                f.act(&k, card, &mut out).unwrap();
                // What reads a finished turn is part of what the card showed.
                let ends = f.over.is_none() && f.energy == 0;
                if ends {
                    f.settle(&k, &mut out);
                }
                assert_eq!(seen.ends, ends);
                assert_eq!(seen.hit, thrown(&out), "{avatar} {card:?}");
                assert_eq!(
                    seen.hp_damage,
                    (before.foe.hp - f.foe.hp).clamp(0, before.foe.hp.max(0))
                );
                assert_eq!(seen.block_removed, sum(&out, What::FoeBlocked));
                assert_eq!(seen.heal, sum(&out, What::Heal));
                assert_eq!(seen.shadow, shadows(&out) > 0);
                assert_eq!(seen.sky_presses, count(&out, What::SkyPresses) > 0);
                assert_eq!(seen.exalted, count(&out, What::Exalted) > 0);
                assert_eq!(seen.wins, f.over == Some(true));
                if f.over.is_none() {
                    assert_eq!(
                        i16::from(seen.pressure),
                        i16::from(f.pressure) - i16::from(before.pressure)
                    );
                    assert_eq!(seen.block, (f.block - before.block).max(0));
                }
                // The limits hold whatever is played.
                assert!(f.block <= BLOCK_MOST && f.prepared <= PREPARED_MOST);
                assert!(f.pressure <= PRESSURE_MOST && f.healed <= HEALING_MOST);
                assert!(f.hp <= f.max_hp && f.grace <= GRACE_FULL);
                assert!(shadows(&out) <= 1 && count(&out, What::SkyPresses) <= 1);
                if ends {
                    let mut out = Vec::new();
                    f.backlash(&k, &mut out);
                    assert_eq!(seen.backlash, sum(&out, What::Backlash));
                    f.enemy(&k, &mut out);
                    if f.over.is_none() {
                        f.begin(&k, &mut out);
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 12_000, "{checked}");
}

#[test]
fn starlit_first_duel_hit_survives_an_interrupt() {
    let me = kit(FOOL);
    let mut f = Fight::duel(&me, HP, kit(CHARIOT), 50, vec![0]);
    f.arena = Some(Box::default());
    f.tarot_delay = true;
    f.action_taken = true;
    play(&mut f, &me, &[Strike, Strike]);
    let wounded = f.foe.hp;
    assert!(wounded < 50);
    play(&mut f, &me, &[Guard, Guard]);
    assert_eq!(f.foe.hp, wounded);
}
#[test]
fn starlit_visitor_can_intercept_a_fatal_counter_only_once() {
    let me = kit(FOOL);
    let mut f = Fight::duel(&me, HP, kit(CHARIOT), 50, vec![0]);
    f.arena = Some(Box::default());
    f.arena.as_mut().unwrap().ghost = true;
    f.hp = 1;
    f.foe_counter = 3;
    let mut out = vec![];
    f.act(&me, Strike, &mut out).unwrap();
    assert_eq!((f.hp, f.over), (1, None));
    assert_eq!(sum(&out, What::Heal), 1);
    f.foe_counter = 3;
    f.act(&me, Strike, &mut out).unwrap();
    assert_eq!(f.over, Some(false));
}
#[test]
fn a_rival_plays_its_plan_by_the_same_rules() {
    // A Chariot that strikes twice, strikes twice, then drives.
    let me = kit(FOOL);
    let plan = vec![0, 0, SIGNATURE_TURN];
    let mut f = Fight::duel(&me, HP, kit(CHARIOT), 50, plan);
    assert_eq!((f.foe.hp, f.foe.max_hp), (50, 50));
    // What is shown is what its turn will come to: 6 and 9, Momentum included.
    let (intent, blows) = f.coming(&me);
    assert_eq!((intent.name, blows.clone()), ("Strike, Strike", vec![15]));
    let out = play(&mut f, &me, &[Guard, Guard]);
    // The Fool's first basic card gave 2 more: 14 Block against 15.
    assert_eq!((f.hp, sum(&out, What::Blocked)), (HP - 1, 14));
    assert_eq!(f.grace, 1, "one for the new turn");
    // The second turn, unguarded: 15 HP.
    let out = play(&mut f, &me, &[Strike, Strike]);
    assert_eq!((f.hp, f.foe.hp), (HP - 1 - 15, 50 - 12));
    assert_eq!(sum(&out, What::Hurt), 15);
    // The third: Drive after a turn of two Strikes deals 14 and wakes its
    // shadow, which the rival carries like any player.
    assert_eq!(f.coming(&me).1, [14]);
    play(&mut f, &me, &[Guard, Guard]);
    let rival = f.rival.as_ref().unwrap();
    assert_eq!((rival.fight.pressure, rival.fight.tally.shadows), (1, 1));
    assert_eq!(f.hp, HP - 1 - 15 - 2);
    // Its Grace fills as a player's does, and its fourth turn starts the plan again.
    assert_eq!(rival.fight.grace, 2);
    assert_eq!(f.coming(&me).0.name, "Strike, Strike");

    // A guarding rival: its Block stands through the player's turn and
    // expires when its own next turn begins.
    let mut f = Fight::duel(&me, HP, kit(EMPEROR), 50, vec![5]);
    play(&mut f, &me, &[Guard, Guard]);
    assert_eq!(f.foe.block, 13, "the Emperor's first Guard gives 7");
    let out = play(&mut f, &me, &[Strike, Strike]);
    assert_eq!((thrown(&out), sum(&out, What::Hit), f.foe.hp), (12, 0, 50));
    assert_eq!(f.foe.block, 13, "raised again on its turn");

    // The Emperor's Bastion answers the player's next attack, once.
    let mut f = Fight::duel(&me, HP, kit(EMPEROR), 50, vec![SIGNATURE_TURN]);
    play(&mut f, &me, &[Guard, Guard]);
    assert_eq!((f.foe.block, f.foe_counter), (8, 4));
    let out = play(&mut f, &me, &[Strike, Strike]);
    assert_eq!(sum(&out, What::FoeCounter), 4);
    assert_eq!(f.hp, HP - 4);

    // Pressure backlashes on a rival too, and never takes its last HP.
    let mut f = Fight::duel(&me, HP, kit(DEVIL), 50, vec![SIGNATURE_TURN]);
    let mut hp = Vec::new();
    for _ in 0..3 {
        f.hp = HP;
        play(&mut f, &me, &[Guard, Guard]);
        hp.push(f.foe.hp);
    }
    assert_eq!(hp, [50, 50, 47], "the third Bargain brings the backlash");

    // The duel ends like any fight, and a fall on both sides leaves the
    // player standing.
    let mut f = Fight::duel(&me, HP, kit(CHARIOT), 6, vec![0]);
    let out = play(&mut f, &me, &[Strike]);
    assert_eq!((f.over, count(&out, What::Won)), (Some(true), 1));
    let mut f = Fight::duel(&me, HP, kit(CHARIOT), 50, vec![0]);
    f.hp = 5;
    play(&mut f, &me, &[Strike, Strike]);
    assert_eq!((f.over, f.hp), (Some(false), 0));
}

#[test]
fn a_duel_ends_on_its_last_round_by_the_share_of_hp_each_kept() {
    let me = kit(FOOL);
    let guards = |f: &mut Fight| {
        let mut last = Vec::new();
        for _ in 0..DUEL_ROUNDS {
            assert_eq!(f.over, None);
            last = play(f, &me, &[Guard, Guard]);
        }
        last
    };
    // Two who only guard: nobody is hurt, and an even duel is the challenger's.
    let mut f = Fight::duel(&me, HP, kit(EMPEROR), 60, vec![5]);
    let out = guards(&mut f);
    assert_eq!((f.over, f.tally.timed), (Some(true), true));
    assert_eq!((f.hp, f.foe.hp, f.round), (HP, 60, DUEL_ROUNDS));
    assert_eq!(
        (count(&out, What::TimeUp), count(&out, What::Won)),
        (1, 1),
        "{out:?}"
    );
    // The smaller share loses, and nobody's HP is emptied by the clock.
    let mut f = Fight::duel(&me, HP, kit(EMPEROR), 60, vec![5]);
    f.hp = HP - 1;
    let out = guards(&mut f);
    assert_eq!((f.over, f.hp, f.foe.hp), (Some(false), HP - 1, 60));
    assert_eq!(count(&out, What::Lost), 1);
    // Shares, not HP: 30 of 40 is more than 44 of 60.
    let mut f = Fight::duel(&me, HP, kit(EMPEROR), 60, vec![5]);
    f.hp = 30;
    f.foe.hp = 44;
    if let Some(rival) = f.rival.as_mut() {
        rival.fight.hp = 44;
    }
    guards(&mut f);
    assert_eq!(f.over, Some(true));
    // A fight on the road has no last round.
    let k = kit(FOOL);
    let mut f = quiet(&k);
    for _ in 0..DUEL_ROUNDS + 3 {
        play(&mut f, &k, &[Guard, Guard]);
    }
    assert_eq!((f.over, f.tally.timed), (None, false));
}

#[test]
fn enemies_do_what_they_showed() {
    // Whatever the player does, the intent on show before a turn is the
    // action taken after it, hit for hit.
    let k = kit(FOOL);
    for (sort, _) in SORTS.iter().enumerate().take(11) {
        let mut f = Fight::open(&k, Foe::new(sort, 300, 1), HP, HP, 0, Boons::default());
        for round in 0..14 {
            f.hp = HP;
            let (intent, blows) = f.coming(&k);
            let cards: &[Card] = if round % 3 == 0 {
                &[Signature]
            } else if round % 3 == 1 {
                &[Strike, Strike]
            } else {
                &[Guard, Ground]
            };
            let mut out = Vec::new();
            for card in cards {
                if f.over.is_none() {
                    f.play(&k, *card, &mut out).unwrap();
                }
            }
            if f.over.is_some() {
                break;
            }
            let acted = out.iter().find(|e| e.what == What::FoeActs).unwrap();
            assert_eq!(acted.note, Some(intent.name), "{}", SORTS[sort].name);
            let landed = sum(&out, What::Hurt) + sum(&out, What::Blocked);
            assert_eq!(
                landed,
                blows.iter().sum::<i16>(),
                "{} round {round}",
                SORTS[sort].name
            );
        }
    }
    // A guardian changes its ways only after it has acted, never between
    // showing and doing.
    let mut f = Fight::open(
        &k,
        Foe::new(super::super::foes::RAM, 100, 0),
        HP,
        HP,
        0,
        Boons::default(),
    );
    f.foe.hp = f.foe.max_hp / 2 + 1;
    let shown = f.coming(&k).0.name;
    let out = play(&mut f, &k, &[Strike, Strike]);
    assert!(f.foe.hp * 2 <= f.foe.max_hp);
    assert_eq!(
        out.iter().find(|e| e.what == What::FoeActs).unwrap().note,
        Some(shown)
    );
    assert!(f.foe.turned);
    assert_eq!(f.coming(&k).0.name, "Trample");
}

#[test]
fn living_equipment_is_once_per_fight_and_refusal_does_not_spend_resources() {
    use super::super::equipment::{Equipment, Loadout, Tactic};
    let mut k = kit(TOWER);
    k.equipment = Loadout {
        attack: Some(Equipment::EmberWand),
        defence: Some(Equipment::MercyVessel),
    };
    let mut f = quiet(&k);
    let mut out = vec![];
    let old = f.clone();
    assert!(f.play_tactic(&k, Tactic::MercyWard, &mut out).is_err());
    assert_eq!(f, old);
    assert!(out.is_empty());
    f.play_tactic(&k, Tactic::Fireball, &mut out).unwrap();
    assert_eq!(sum(&out, What::Hit), 9);
    assert_eq!(f.pressure, 1);
    assert_eq!(count(&out, What::Ability), 1);
    let old = f.clone();
    out.clear();
    assert!(f.play_tactic(&k, Tactic::Fireball, &mut out).is_err());
    assert_eq!(f, old);
    assert!(out.is_empty());
    assert!(f.tactic_reason(&k, Tactic::Strike).is_none());
    let restored: Fight = rmp_serde::from_slice(&rmp_serde::to_vec_named(&f).unwrap()).unwrap();
    assert_eq!(restored, f);
    assert!(restored.tactic_reason(&k, Tactic::Fireball).is_some());
}

#[test]
fn living_drain_heals_only_actual_damage_and_destiny_forecast_is_signed() {
    use super::super::equipment::{Equipment, Loadout, Tactic};
    let mut k = kit(TOWER);
    k.equipment = Loadout {
        attack: Some(Equipment::MoonChalice),
        defence: None,
    };
    for (shield, expected_heal) in [(0, 2), (3, 1), (20, 0)] {
        let mut f = quiet(&k);
        f.hp = 20;
        f.foe.block = shield;
        let mut out = vec![];
        f.play_tactic(&k, Tactic::LifeDrain, &mut out).unwrap();
        assert_eq!(sum(&out, What::Heal), expected_heal);
        assert_eq!(f.hp, 20 + expected_heal);
    }
    k.equipment.attack = Some(Equipment::FateSpindle);
    for (mine, theirs) in [(7, 2), (2, 7), (15, 12)] {
        let mut f = quiet(&k);
        f.block = mine;
        f.foe.block = theirs;
        let preview = f
            .foresee_using(&k, Guard, Some(Equipment::FateSpindle))
            .unwrap();
        let mut out = vec![];
        f.play_tactic(&k, Tactic::DestinySwap, &mut out).unwrap();
        assert_eq!((f.block, f.foe.block), (theirs.min(8), mine.min(8)));
        assert_eq!(preview.block, f.block - mine);
        assert_eq!(preview.block_removed, theirs - f.foe.block);
        assert_eq!(preview.hp_damage, 0);
        assert_eq!(preview.hit, 0);
        assert_eq!(sum(&out, What::Block), f.block - mine);
        assert_eq!(sum(&out, What::FoeBlock), f.foe.block - theirs);
    }
}

fn companion_kit(kind: super::super::companions::Kind, tense: bool, point: Option<u8>) -> Kit {
    let mut k = kit(TOWER);
    k.companion = Some(super::super::companions::Companion {
        kind,
        source: "Explicit unit-test natal transit".into(),
        tense,
        point,
        bonus_xp: 4,
    });
    k
}

#[test]
fn living_companion_mitigation_is_same_round_and_never_charges_twice() {
    use super::super::companions::Kind;
    let k = companion_kit(Kind::FullMoonWolf, true, None);
    for previous_round in [false, true] {
        let mut f = quiet(&k);
        let mut out = vec![];
        f.act(&k, Ground, &mut out).unwrap();
        if previous_round {
            f.pass(&k, &mut out).unwrap();
            rest(&mut f);
        }
        out.clear();
        f.act(&k, Strike, &mut out).unwrap();
        assert_eq!(f.pressure, u8::from(previous_round));
        assert_eq!(count(&out, What::Companion), 1);
        assert_eq!(count(&out, What::EffectEnd), 1);
        assert_eq!(sum(&out, What::Hit), 8);
        assert!(
            out.iter().position(|e| e.what == What::EffectEnd).unwrap()
                < out.iter().position(|e| e.what == What::Hit).unwrap()
        );
        f.energy = 2;
        out.clear();
        f.act(&k, Strike, &mut out).unwrap();
        assert_eq!(count(&out, What::Companion), 0);
        assert_eq!(f.pressure, u8::from(previous_round));
    }
    let mut f = quiet(&k);
    f.now |= R_SKY;
    f.act(&k, Strike, &mut vec![]).unwrap();
    assert_eq!(f.pressure, 0, "companion shares the sky cost cap");
    let k = companion_kit(Kind::NewMoonMoth, true, None);
    let mut f = quiet(&k);
    f.act(&k, Ground, &mut vec![]).unwrap();
    assert_eq!(f.pressure, 0, "the Moth's own Steady mitigates it");
}

#[test]
fn living_companion_natal_channels_change_real_capped_resources() {
    use super::super::companions::Kind;
    for (point, block, charge, energy) in [
        (None, 9, 0, 1),
        (Some(6), 11, 0, 1),
        (Some(3), 9, 1, 1),
        (Some(2), 9, 0, 2),
    ] {
        let k = companion_kit(Kind::SaturnTortoise, false, point);
        let mut f = quiet(&k);
        f.act(&k, Guard, &mut vec![]).unwrap();
        assert_eq!((f.block, f.grace, f.energy), (block, charge, energy));
    }
    let k = companion_kit(Kind::SaturnTortoise, false, Some(2));
    let mut f = quiet(&k);
    f.energy = 4;
    f.act(&k, Guard, &mut vec![]).unwrap();
    assert_eq!(
        f.energy, 3,
        "Mercury never reduces energy already above its refund cap"
    );
}

#[test]
fn living_enemy_drain_is_telegraphed_bounded_blockable_and_legacy_safe() {
    use super::super::foes::CINDER_MOTH;
    let k = kit(TOWER);
    for (living, shield, heal) in [(false, 0, 0), (true, 0, 2), (true, 5, 1), (true, 6, 0)] {
        let mut f = quiet(&k);
        next(&mut f, CINDER_MOTH, 0);
        f.living_enemies = living;
        f.foe.hp = 20;
        f.foe.max_hp = 30;
        f.block = shield;
        let mut out = vec![];
        f.foe_turn(&k, &mut out);
        assert_eq!(sum(&out, What::FoeHeal), heal);
        let event = out.iter().find(|e| e.what == What::FoeActs).unwrap();
        assert_eq!(event.effect.is_some(), living);
        if heal > 0 {
            out.clear();
            f.foe.step = 0;
            f.block = 0;
            f.foe_turn(&k, &mut out);
            assert_eq!(sum(&out, What::FoeHeal), 0);
        }
    }
    let mut f = quiet(&k);
    next(&mut f, CINDER_MOTH, 0);
    f.living_enemies = true;
    f.foe.hp = 1;
    f.counter = 2;
    let mut out = vec![];
    f.foe_turn(&k, &mut out);
    assert!(f.foe.hp <= 0);
    assert_eq!(
        sum(&out, What::FoeHeal),
        0,
        "counter-killed enemies cannot revive by draining"
    );
}

#[test]
fn living_mirror_tradeoff_survives_last_energy_and_uses_only_the_next_attack() {
    use super::super::equipment::{Equipment, Loadout, Tactic};
    let mut k = kit(TOWER);
    k.equipment = Loadout {
        attack: None,
        defence: Some(Equipment::MirrorAegis),
    };
    let mut f = quiet(&k);
    f.energy = 1;
    f.play_tactic(&k, Tactic::MirrorWard, &mut vec![]).unwrap();
    assert_eq!(f.round, 2);
    assert!(f.weak);
    rest(&mut f);
    let mut out = vec![];
    f.act(&k, Strike, &mut out).unwrap();
    assert_eq!(sum(&out, What::Hit), 4);
    assert!(!f.weak);
    out.clear();
    f.act(&k, Strike, &mut out).unwrap();
    assert_eq!(sum(&out, What::Hit), 6);
}

#[test]
fn the_learning_road_limits_mars_and_saturn_but_only_for_new_starter_fights() {
    let hero = kit(MAGICIAN);
    for first in [true, false] {
        let mut f = quiet(&hero);
        f.arena = Some(Box::new(arena::Arena {
            first_light: first,
            locked: true,
            fire: true,
            ..Default::default()
        }));
        f.before = Some(Strike);
        let mut out = vec![];
        f.living_strike(Strike, true, &mut out);
        assert_eq!(f.pressure, 1);
        assert_eq!(f.prepared, if first { 1 } else { 2 });
        f.living_strike(Guard, true, &mut out);
        assert_eq!(f.pressure, if first { 1 } else { 2 });
    }
}
