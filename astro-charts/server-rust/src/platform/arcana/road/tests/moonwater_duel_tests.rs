//! Replay exactly the roads emitted by the iOS encounter. The fixture is
//! independent of the Rust reducer and includes every terminal client state.
use super::*;
use crate::platform::arcana::{sky::Lunar, tarot::Tarot};

fn win(run: &mut Run) {
    for _ in 0..40 {
        if run.autoplay().unwrap().fought {
            return;
        }
    }
    panic!("the journey stalled before the rematch");
}

fn rematch(wolf: bool, preserve: bool) -> Run {
    let mut hero = kit(rules::MAGICIAN);
    hero.tarot = Tarot::ALL.to_vec();
    let mut snapshot = sky(&[]);
    if wolf {
        snapshot.lunar = Some(Lunar {
            phase: "Full Moon".into(),
            angle_hundredths: 18_000,
            illumination: 100,
            at: snapshot.at,
        });
    }
    let mut run = Run::moon_journey(hero, 1, snapshot, 39, JourneyPath::Arcana);
    assert_eq!(
        run.kit.companion.as_ref().map(|c| c.kind),
        wolf.then_some(companions::Kind::FullMoonWolf)
    );
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    run.tactical_turn(Tactic::TarotMagician).unwrap();
    win(&mut run);
    run.choose(0).unwrap();
    assert_eq!(run.stage, Stage::Echo(false));
    run.choose(u8::from(preserve)).unwrap();
    win(&mut run);
    run.choose(0).unwrap();
    run.choose(run.forge().len() as u8).unwrap();
    win(&mut run);
    assert!(matches!(run.stage, Stage::Trial(_)));
    run.choose(3).unwrap(); // leave the optional trial
    run.choose(3).unwrap(); // close the result
    run.choose(0).unwrap();
    assert_eq!(run.step, 11);
    assert_eq!(fight(&run).foe.sort, foes::TWIN);
    run
}

fn fight(run: &Run) -> &Fight {
    let Stage::Fight(f) = &run.stage else {
        panic!("expected the Twin or guardian");
    };
    f
}

fn refused(run: &mut Run, command: &str) {
    let before = run.clone();
    assert!(run.weave(command).is_err(), "unexpected success: {command}");
    assert_eq!(*run, before, "refusal mutated a save: {command}");
}

// Terminal transcripts from Swift ArcanaMirrorDuel, grouped by the expected
// ending. Keep the two skies separate: a wolf returns a warded miss charged.
const ORDINARY_SHATTER: &str = "
    wtcr wtctcr wtctct wtctmt wtmtcr wtmtct wtmtmtcr wtmtmtct wtmtmtmt
    tcwtcr tcwtct tcwtmt tcr tctcwt tctcr tctct tctmwt tctmt
    tmwtcr tmwtct tmwtmtcr tmwtmtct tmwtmtmt tmtcwt tmtcr tmtct
    tmtmwtcr tmtmwtct tmtmwtmt tmtmtcwt tmtmtcr tmtmtct";
const ORDINARY_ALLY: &str = "
    wtctcd wtcd wtmtcd wtmtmtcd tcwtcd tcwd tctcwd tctcd tcd
    tmwtcd tmwtmtcd tmtcwd tmtcd tmtmwtcd tmtmtcwd tmtmtcd";
const WOLF_SHATTER: &str = "
    wtcr wtctcr wtctct wtctmt wtmtcr wtmtct wtmtmt
    tcwtcr tcwtct tcwtmt tcr tctcwt tctcr tctct tctmwt tctmt
    tmwtcr tmwtct tmwtmt tmtcwt tmtcr tmtct
    tmtmwtcr tmtmwtct tmtmwtmt tmtmtcwt tmtmtcr tmtmtct";
const WOLF_ALLY: &str = "
    wtctcd wtctmd wtcd wtmtcd wtmd tcwtcd tcwtmd tcwd tctcwd tctcd tcd
    tmwtcd tmwtmd tmtcwd tmtcd tmtmwtcd tmtmwtmd tmtmtcwd tmtmtcd";

#[test]
fn all_97_native_endings_resolve_once_and_survive_reconnect() {
    let mut unique = std::collections::BTreeSet::new();
    for (wolf, shatter, ally) in [
        (false, ORDINARY_SHATTER, ORDINARY_ALLY),
        (true, WOLF_SHATTER, WOLF_ALLY),
    ] {
        let start = rematch(wolf, true);
        assert_eq!(start.discovery().unwrap()["opening"]["id"], "twin");
        for (ending, cases) in [("shatter", shatter), ("ally", ally), ("slip", "tmtmtm")] {
            for path in cases.split_whitespace() {
                assert!(unique.insert((wolf, path)));
                let mut run = start.clone();
                let command = format!("twin.{path}");
                let result = run.weave(&command).unwrap();
                assert!(!result.fought && result.rewards.is_empty() && result.unlock.is_none());
                assert_eq!((run.step, run.xp, run.hp), (start.step, start.xp, start.hp));
                let mut expected = fight(&start).clone();
                let mut events = Vec::new();
                if ending != "slip" {
                    expected.foe.interrupted = true;
                }
                if ending == "shatter" {
                    expected.shield(3, &mut events);
                    expected.opening_ward(3);
                }
                assert_eq!(fight(&run), &expected, "{command} (wolf={wolf})");
                assert_eq!(result.events, events, "{command} (wolf={wolf})");
                let shown = run.discovery().unwrap();
                assert_eq!(shown["ally"], ending == "ally");
                assert!(shown["opening"].is_null());
                let bytes = rmp_serde::to_vec_named(&run).unwrap();
                let mut restored: Run = rmp_serde::from_slice(&bytes).unwrap();
                assert_eq!(restored, run);
                refused(&mut restored, &command);
                refused(&mut restored, "twin.tcd");
                if ending == "shatter" {
                    restored.play(None).unwrap();
                    assert_eq!(fight(&restored).round, 2);
                    assert!(fight(&restored).block >= 3);
                }
                // Neither a partial trace nor an action following a valid
                // ending is accepted, even against a fresh unspent visit.
                let mut fresh = start.clone();
                for len in 0..path.len() {
                    refused(&mut fresh, &format!("twin.{}", &path[..len]));
                }
                for trailing in ['w', 't', 'c', 'm', 'r', 'd'] {
                    refused(&mut fresh, &format!("{command}{trailing}"));
                }
            }
        }
    }
    assert_eq!(unique.len(), 97);
}

#[test]
fn malformed_or_unearned_outcomes_do_not_spend_the_opening() {
    for wolf in [false, true] {
        let mut run = rematch(wolf, true);
        for bad in [
            "twin",
            "twin.ally",
            "twin.shatter",
            "twin.slip",
            "twin.012",
            "twin.d",
            "twin.c",
            "twin.m",
            "twin.r",
            "twin.tr",
            "twin.ttcr",
            "twin.tcd.",
            "twin.twtcr",
            "twin.wwtcr",
            "twin.tcwr",
            "twin.wtmr",
            "twin.tccr",
            "twin.tmd",
            "twin.tmr",
            "twin.tcr ",
            "twin.🪞",
            "spring.tcd",
        ] {
            refused(&mut run, bad);
        }
        if wolf {
            refused(&mut run, "twin.wtmtmtmt"); // already ended on the third throw
        } else {
            refused(&mut run, "twin.wtmd"); // ordinary ward does not charge the star
        }
        run.weave("twin.tcr").unwrap();
    }
}

#[test]
fn only_an_unplayed_preserved_twin_on_a_new_road_opens_the_lake() {
    let mut broken = rematch(false, false);
    refused(&mut broken, "twin.tcd");
    let mut original = rematch(false, true);
    let mut old = original.clone();
    old.content_revision = 7;
    refused(&mut old, "twin.tcr");
    original.tactical_turn(Tactic::Ground).unwrap();
    refused(&mut original, "twin.tcr");
}

#[test]
fn the_ally_returns_at_the_guardian_even_after_the_save_is_reloaded() {
    let mut run = rematch(false, true);
    run.weave("twin.tcd").unwrap();
    let bytes = rmp_serde::to_vec_named(&run).unwrap();
    let mut restored: Run = rmp_serde::from_slice(&bytes).unwrap();
    restored.step = restored
        .road()
        .iter()
        .position(|node| *node == Node::Guardian)
        .unwrap() as u8;
    restored.hp = restored.max_hp;
    let mut attacking = restored.clone();
    attacking.cast.guardian = foes::BELLKEEPER as u8;
    attacking.arrive();
    assert_eq!(fight(&attacking).counter, 5);
    assert_eq!(
        attacking.discovery().unwrap()["message"],
        "The Twin returns · Counter 5"
    );
    let hp = fight(&attacking).foe.hp;
    attacking.play(None).unwrap();
    assert_eq!(fight(&attacking).foe.hp, hp - 5);

    // The Ram braces first. A counter here would vanish before a single hit.
    restored.arrive();
    assert_eq!(fight(&restored).counter, 0);
    assert!(fight(&restored).block >= 5);
    assert_eq!(
        restored.discovery().unwrap()["message"],
        "The Twin returns · 5 Shield carries into turn two"
    );
    restored.play(None).unwrap();
    assert_eq!(fight(&restored).round, 2);
    assert!(fight(&restored).block >= 5);
}
