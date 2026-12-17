use super::*;
use crate::platform::arcana::view;

fn bout(me: u8, them: u8) -> Run {
    Run::duel(
        kit(me),
        kit(them),
        Opponent {
            id: "test".into(),
            name: "Maya".into(),
            avatar: them,
            level: 4,
        },
    )
}

fn fight(r: &Run) -> &Fight {
    let Stage::Fight(f) = &r.stage else {
        panic!("fight expected")
    };
    f
}

#[test]
fn mirror_duel_opens_the_same_temporary_hand_for_both_sides() {
    let original = bout(rules::MAGICIAN, rules::EMPRESS);
    let responsive = original.clone().responsive();
    for mut early in [original.clone(), responsive] {
        let before = early.clone();
        assert!(!early.shared_hand());
        assert!(early.interact("spell.fireball.cast").is_err());
        assert!(early.tactical_turn(Tactic::Strike).is_err());
        assert_eq!(early, before);
        let wire = view::run(&early, "legacy", 0);
        assert_eq!(wire["controls"]["tarotCards"], false);
        assert_eq!(wire["fight"]["tactics"].as_array().unwrap().len(), 0);
    }
    let run = original.shared_duel();
    let rival = fight(&run).rival.as_ref().unwrap();
    assert_eq!(run.kit.tarot, rival.kit.tarot);
    assert_eq!(run.kit.equipment, rival.kit.equipment);
    assert!(run.kit.sky.is_empty() && run.kit.charms.is_empty() && run.kit.companion.is_none());
    let wire = view::run(&run, "new", 0);
    assert_eq!(wire["kind"], "duel");
    assert_eq!(wire["controls"]["tarotCards"], true);
    assert_eq!(wire["controls"]["tacticalTurn"], true);
    assert_eq!(wire["rival"]["name"], "Maya");
    assert_eq!(wire["arena"]["respond"], true);
    assert_eq!(wire["fight"]["roundsMost"], 12);
    let options = wire["fight"]["tactics"].as_array().unwrap();
    assert_eq!(options.len(), 11);
    assert_eq!(
        options.iter().filter(|o| o["mastery"].is_string()).count(),
        5
    );
    assert!(wire["sorcery"]["forecasts"]["fireball"].is_object());
}

// Ordered pairs, including mirrors. No purchased levels or talents.
// 0 = legacy Auto, 1 = mirror Auto, 2 = Reflect whenever available,
// 3 = three planned techniques and responses, 4 and 5 = a single dodge
// and Fireball then only Attack/Guard or assisted actions respectively.
fn contest(me: u8, them: u8, mode: u8) -> (bool, u8) {
    let run = bout(me, them);
    let mut r = if mode == 0 {
        run.responsive()
    } else {
        run.shared_duel()
    };
    let mut rounds = 0;
    while r.outcome.is_none() {
        let turn = fight(&r).round;
        rounds += 1;
        assert_eq!(rounds, turn);
        assert!(turn <= rules::DUEL_ROUNDS);
        if (2..=3).contains(&mode) && fight(&r).arena.as_ref().unwrap().reactions != Some(0) {
            let hits = fight(&r).coming(&r.kit).1.iter().sum::<i16>();
            if mode == 3 && (hits >= 14 || turn >= 4) && !fight(&r).arena.as_ref().unwrap().severed
            {
                r.interact("pulse.sever").unwrap();
            } else {
                r.interact("pulse.reflect").unwrap();
            }
        }
        if mode == 4 || mode == 5 {
            if turn == 1 {
                r.interact("pulse.evade").unwrap();
                r.interact("spell.fireball.cast").unwrap();
            }
            if mode == 4 && r.outcome.is_none() {
                let hits = fight(&r).coming(&r.kit).1.iter().sum::<i16>();
                if turn > 1 && hits >= 9 {
                    r.tactical_turn(Tactic::Guard).unwrap();
                }
                while r.outcome.is_none() && fight(&r).round == turn {
                    r.tactical_turn(Tactic::Strike).unwrap();
                }
            }
        }
        if mode == 3 {
            match turn {
                1 => {
                    r.interact("spell.fireball.cast").unwrap();
                }
                2 => {
                    r.tactical_turn(Tactic::TarotStrength).unwrap();
                }
                3 => {
                    r.interact("spell.tarot-tower.cast").unwrap();
                }
                _ => {}
            }
        }
        if r.outcome.is_none() && fight(&r).round == turn {
            r.autoplay().unwrap();
        }
    }
    let win = r.outcome == Some(Outcome::Won);
    assert_eq!(r.xp, if win { DUEL_XP } else { 0 });
    (win, rounds)
}

#[test]
fn mirror_duel_matchups_finish_for_every_avatar_from_either_side() {
    let mut totals = [0; 6];
    for (mode, count) in totals.iter_mut().enumerate() {
        let mode = mode as u8;
        let mut wins = 0;
        let mut rounds = 0;
        let mut attack = [0; AVATARS as usize];
        let mut defend = [0; AVATARS as usize];
        for me in 0..AVATARS {
            for them in 0..AVATARS {
                let (win, n) = contest(me, them, mode);
                wins += i32::from(win);
                rounds += i32::from(n);
                attack[usize::from(me)] += i32::from(win);
                defend[usize::from(them)] += i32::from(!win);
            }
        }
        *count = wins;
        if mode == 2 || mode == 5 {
            assert!(attack.iter().all(|n| *n > 0 && *n < i32::from(AVATARS)));
        }
        eprintln!("mode {mode} wins {wins} rounds {rounds}, attack {attack:?}, defense {defend:?}");
    }
    let [legacy, unattended, reactive, active, simple, assisted] = totals;
    assert!(simple > 0 && simple < assisted);
    assert!(unattended > 0 && unattended < legacy && assisted > unattended && assisted < active);
    assert!(unattended < reactive && reactive < active && active < i32::from(AVATARS).pow(2));
}

#[test]
fn the_mirror_keeps_turn_charges_on_reconnect_and_refuses_borrowed_road_actions() {
    let mut r = bout(rules::MAGICIAN, rules::EMPRESS).shared_duel();
    for input in [
        "pulse.wolf",
        "secret.water",
        "rites.0",
        "spell.life-drain.cast",
        "spell.tarot-hanged-man.cast",
        "spell.release",
    ] {
        let before = r.clone();
        assert!(r.interact(input).is_err(), "{input}");
        assert_eq!(r, before);
    }
    assert!(r.tactical_turn(Tactic::TarotWorld).is_err());
    let left = |r: &Run| r.arena_view().unwrap()["reactionsLeft"].as_u64().unwrap();
    assert_eq!(left(&r), 3);
    r.interact("pulse.miss").unwrap();
    assert_eq!(left(&r), 3);
    assert!(r.interact("pulse.catch").is_err());
    r.interact("spell.fireball.cast").unwrap();
    assert_eq!(fight(&r).energy, 1);
    let s = serde_json::to_string(&r).unwrap();
    let mut resumed = serde_json::from_str::<Run>(&s).unwrap();
    assert_eq!(resumed, r);
    assert!(resumed.interact("spell.fireball.cast").is_err());
    assert!(resumed.tactical_turn(Tactic::Fireball).is_err());
    resumed.tactical_turn(Tactic::Guard).unwrap();
    for (input, remaining) in [("pulse.sever", 2), ("pulse.reflect", 1), ("pulse.evade", 0)] {
        resumed.interact(input).unwrap();
        assert_eq!(left(&resumed), remaining);
        assert!(resumed.interact("pulse.catch").is_err());
        resumed.tactical_turn(Tactic::Guard).unwrap();
        resumed.tactical_turn(Tactic::Guard).unwrap();
    }
    let before = resumed.clone();
    assert_eq!(resumed.arena_view().unwrap()["respond"], false);
    assert!(resumed.interact("pulse.catch").is_err());
    assert_eq!(resumed, before);
    assert!(resumed.interact("spell.tarot-tower.cast").is_ok());
}

#[test]
fn mirrored_responses_do_not_offer_an_extra_shield_to_steal() {
    let mut run = bout(rules::HERMIT, rules::EMPEROR).shared_duel();
    let expected = fight(&run).coming(&run.kit).1.iter().sum::<i16>();
    run.interact("pulse.evade").unwrap();
    assert_eq!(fight(&run).block, 0);
    assert_eq!(
        fight(&run).coming(&run.kit).1.iter().sum::<i16>(),
        (expected - 4).max(0)
    );
    let before = fight(&run).hp;
    run.play(None).unwrap();
    assert_eq!(fight(&run).hp, before - (expected - 4).max(0));
    assert_eq!(fight(&run).coming(&run.kit).0.name, "Fireball + Attack");
    run.interact("pulse.sever").unwrap();
    let hp = fight(&run).hp;
    run.play(None).unwrap();
    assert_eq!(fight(&run).hp, hp);
    assert_eq!(fight(&run).foe_counter, 3);
    assert_eq!(fight(&run).foe.block, 2);
    assert_eq!(
        fight(&run).coming(&run.kit).0.name,
        "Return the Blow + Attack"
    );
}
