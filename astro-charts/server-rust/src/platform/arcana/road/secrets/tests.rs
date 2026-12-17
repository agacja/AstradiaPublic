//! Save and replay invariants for the drowned temple and its keepers.
use super::*;
use crate::platform::arcana::tarot::Tarot;

fn start(chapter: u8, seen: &[i16], full: bool) -> Run {
    let sky = Sky {
        lunar: full.then(|| crate::platform::arcana::sky::Lunar {
            phase: "Full Moon".into(),
            angle_hundredths: 18_000,
            illumination: 100,
            at: 1_800_000_000,
        }),
        at: 1_800_000_000,
        hash: "test".into(),
        stale: false,
        influences: Vec::new(),
        others: Vec::new(),
        transit_revision: 0,
        transits: Vec::new(),
    };
    let kit = Kit {
        avatar: rules::MAGICIAN,
        tarot: vec![Tarot::Magician, Tarot::Star],
        ..Kit::default()
    };
    Run::starlit_journey(kit, chapter, sky, 39, JourneyPath::Arcana, seen)
}

fn visit(chapter: u8, seen: &[i16]) -> Run {
    let mut run = start(chapter, seen, false);
    run.step = 1;
    run.won = 1;
    run.stage = Stage::Offer(vec![Charm::Iron]);
    run
}

fn act(run: &mut Run, id: &str) {
    let pattern = run
        .pattern()
        .map(|n| char::from(b'0' + n))
        .into_iter()
        .collect::<String>();
    let command = format!("secret.{id}.{pattern}");
    let result = run.interact(&command).unwrap();
    assert!(result.rewards.is_empty());
    let saved = run.clone();
    *run = rmp_serde::from_slice(&rmp_serde::to_vec_named(run).unwrap()).unwrap();
    assert!(run.interact(&command).is_err());
    assert_eq!(saved, *run);
}

#[test]
fn keeper_and_twin_can_both_join_one_real_road_without_losing_the_forge() {
    fn finish(r: &mut Run) {
        // This is a route test. Lower encounter HP to make the sequence independent of tuning.
        let Stage::Fight(f) = &mut r.stage else {
            panic!("fight expected at {}: {:?}", r.step, r.stage)
        };
        f.foe.hp = 1;
        f.foe.block = 0;
        if let Some(arena) = f.arena.as_mut() {
            arena.wings.clear();
        }
        r.tactical_turn(Tactic::Strike).unwrap();
        for _ in 0..10 {
            if !matches!(r.stage, Stage::Fight(_)) {
                return;
            }
            r.autoplay().unwrap();
        }
        panic!("fight did not end at {}", r.step);
    }
    let mut r = start(1, &[], true);
    assert_eq!(
        r.kit.companion.as_ref().map(|c| c.kind),
        Some(Familiar::FullMoonWolf)
    );
    finish(&mut r);
    act(&mut r, "hermit");
    r.choose(0).unwrap();
    r.choose(1).unwrap();
    finish(&mut r);
    act(&mut r, "shelter");
    assert_eq!(r.trail.bond, 4);
    r.choose(0).unwrap();
    r.choose(3).unwrap();
    r.choose(3).unwrap();
    finish(&mut r);
    assert_eq!(r.step, 7);
    act(&mut r, "descent");
    assert!(r.secrets.hermit);
    assert_eq!(r.secrets.crests, 0);
    finish(&mut r);
    assert_eq!(r.secrets.crests, 1);
    assert_eq!(r.boons.block, 4);
    assert!(matches!(r.stage, Stage::Forge));
    r.choose(r.forge().len() as u8).unwrap();
    assert_eq!(r.step, 9);
    assert_eq!(r.discovery().unwrap()["opening"]["id"], "twin");
    r.interact("twin.tcd").unwrap();
    assert_eq!(r.discovery().unwrap()["ally"], true);
    finish(&mut r);
    r.choose(1).unwrap();
    finish(&mut r);
    assert_eq!(r.outcome, Some(Outcome::Won));
    let saved: Vec<_> = r.met.iter().copied().map(i16::from).collect();
    let next = start(2, &saved, true);
    assert!(next.secrets.remembers);
    assert!(!next.secrets.hermit);
    assert_eq!(next.secrets.crests, 1);
}

fn familiar(id: Familiar) -> companions::Companion {
    companions::Companion {
        kind: id,
        tense: false,
        source: "test".into(),
        bonus_xp: 0,
        point: None,
    }
}

#[test]
fn three_worlds_return_the_name_and_a_real_ally() {
    let mut seen: Vec<i16> = Vec::new();
    for (chapter, id) in [(1, "mirror"), (7, "cascade"), (13, "portrait")] {
        let mut r = visit(chapter, &seen);
        assert_eq!(r.secret_door().unwrap()["id"], id);
        let before = r.clone();
        assert!(r.secret("name.201").is_err());
        assert!(r.secret("hermit.222").is_err());
        assert_eq!(r, before);
        act(&mut r, "hermit");
        assert_eq!(r.opening(foes::HOUND).block, 2);
        r.step = 7;
        r.stage = Stage::Route;
        act(&mut r, "blood");
        assert!(r.hidden_gate());
        assert_eq!(r.secret_door().unwrap()["id"], "hidden");
        act(&mut r, "descent");
        assert!(matches!(r.stage, Stage::Fight(_)));
        assert!(r.trail.secret);
        assert_eq!(r.secrets.crests.count_ones(), u32::from((chapter - 1) / 6));
        r.secret_victory();
        seen.extend(r.met.into_iter().map(i16::from));
    }
    let mut r = visit(1, &seen);
    assert_eq!(r.secrets.crests, 7);
    act(&mut r, "name");
    assert_eq!(r.opening(foes::HOUND).prepared, 1);
    assert!(r.met.contains(&RETURNED_NAME));
}

#[test]
fn all_five_companions_respond_to_promises_and_can_remember_them() {
    for pet in [
        Familiar::FullMoonWolf,
        Familiar::NewMoonMoth,
        Familiar::JupiterStag,
        Familiar::SaturnTortoise,
        Familiar::VenusDove,
    ] {
        let mut r = visit(1, &[]);
        r.step = 4;
        r.stage = Stage::Camp;
        r.kit.companion = Some(familiar(pet));
        r.trail.bond = 1;
        let mut other = r.clone();
        let shelter = personality(pet).2 == Vow::Shelter;
        act(&mut r, if shelter { "shelter" } else { "seek" });
        act(&mut other, if shelter { "seek" } else { "shelter" });
        assert_eq!(r.trail.bond, 4);
        assert_eq!(other.trail.bond, 3);
        assert!(r.met.contains(&companion_code(pet)));
        let remembered = other.recall(&[i16::from(companion_code(pet))]);
        assert!(remembered.secrets.remembers);
        let f = r.opening(foes::HOUND);
        assert_eq!(f.block, if shelter { 3 } else { 1 });
        assert_eq!(f.prepared, if shelter { 1 } else { 2 });
        r.step = 7;
        r.stage = Stage::Route;
        act(&mut r, "memory");
        assert!(r.secrets.vow.is_none());
        assert_eq!(r.trail.bond, 0);
        assert_eq!(r.opening(foes::HOUND).grace, 1);
    }
}

#[test]
fn merchant_and_cursed_thorn_never_spend_the_last_heart_or_global_unlocks() {
    let mut r = visit(1, &[]);
    let mut legacy = r.clone();
    legacy.content_revision = 8;
    assert!(legacy.secret_door().is_none());
    assert!(legacy.secret("relic.201").is_err());
    r.hp = 2;
    assert!(r.secret("relic.201").is_err());
    r.hp = 12;
    act(&mut r, "relic");
    assert_eq!(r.hp, 10);
    r.won += 1;
    assert!(!r.thorn_wakes());
    r.won += 1;
    assert!(r.thorn_wakes());
    r.step = 7;
    r.stage = Stage::Route;
    r.hp = 3;
    let before = r.clone();
    let code = r
        .pattern()
        .map(|n| char::from(b'0' + n))
        .into_iter()
        .collect::<String>();
    assert!(r.secret(&format!("blood.{code}")).is_err());
    assert_eq!(r, before);
    act(&mut r, "ability");
    assert_eq!(r.kit.tarot, vec![Tarot::Magician]);
    assert!(r.opening(foes::HOUND).block >= 4);
    assert_eq!(visit(1, &[]).kit.tarot, before.kit.tarot);
    let mut paid = before;
    paid.hp = 4;
    act(&mut paid, "blood");
    assert_eq!(paid.hp, 1);
    assert!(paid.hidden_gate());
}
