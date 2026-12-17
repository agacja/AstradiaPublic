//! Real responses for native input tests. Serialize only deterministic test
//! heroes, never a saved profile or a real user's chart.
use super::*;
use crate::platform::arcana::{Act, Move, tarot::Tarot, view};
use serde_json::{Value, json};

#[test]
fn native_actions_use_the_same_requests_and_replies_as_the_game() {
    let mut hero = kit(rules::MAGICIAN);
    hero.tarot = Tarot::ALL.to_vec();
    hero.equipment.attack = Some(Equipment::EmberWand);
    let mut run = Run::moon_journey(hero, 1, living_sky(false), 39, JourneyPath::Arcana);
    let mut pairs = Vec::new();
    for (index, requests) in [
        (1, vec![json!({"weave":"relic.201"})]),
        (
            2,
            vec![
                json!({"mastery":"tarot-high-priestess"}),
                json!({"tactic":"tarot-magician"}),
                json!({"tactic":"guard"}),
                json!({"tactic":"ground"}),
            ],
        ),
        (
            5,
            vec![
                json!({"tactic":"tarot-magician"}),
                json!({"tactic":"guard"}),
                json!({"tactic":"ground"}),
            ],
        ),
        (9, vec![json!({"choice":0}), json!({"choice":1})]),
        (
            11,
            vec![json!({"weave":"twin.wtmd"}), json!({"weave":"twin.tcr"})],
        ),
    ] {
        run.step = index;
        if index == 11 {
            run.memory.preserved = true;
            run.memory.copied = Some(Card::Strike);
        }
        run.arrive();
        for request in requests {
            let mut r = run.clone();
            let mut wire = request.clone();
            wire["revision"] = json!(index);
            wire["runId"] = json!("lake");
            let act: Move = serde_json::from_value(wire.clone()).unwrap();
            let result = match act.action().unwrap() {
                Act::Choice(i) => r.choose(i),
                Act::Tactic(t) => r.tactical_turn(t),
                Act::Mastery(t) => r.master_cast(t),
                Act::Weave(trace) => r.weave(&trace),
                _ => panic!("unexpected move"),
            }
            .unwrap_or_else(|_| panic!("refused {wire}"));
            let after = view::run(&r, "lake", i32::from(index) + 1);
            assert_ne!(after["stage"], Value::Null);
            assert!(result.rewards.is_empty());
            pairs.push(
                json!({"request":wire,"response":{"success":true,"run":after,
                "events":view::events(result.events),"rewards":[]}}),
            );
        }
    }
    if let Some(file) = std::env::var_os("ARCANA_ACTIONS_OUT") {
        serde_json::to_writer(std::fs::File::create_new(file).unwrap(), &pairs).unwrap();
    }
}
