mod mirror_duel_tests;
mod moonwater_duel_tests;
mod moonwater_roundtrip_tests;
mod moonwater_spell_tests;
mod moonwater_tests;
use super::super::rules::{AVATARS, Refusal, TURNS, Third, Weather};
use super::super::sky::{Aspect, Influence};
use super::*;

fn kit(avatar: u8) -> Kit {
    Kit {
        avatar,
        ..Kit::default()
    }
}
/// A sky with these conditions. The aspects are explicit fixture inputs,
/// including the natal Sun channel used by revision-two gift resonance.
fn sky(weather: &[Weather]) -> Sky {
    Sky {
        lunar: None,
        at: 1_800_000_000,
        hash: "test".into(),
        stale: false,
        influences: weather
            .iter()
            .map(|weather| Influence {
                weather: *weather,
                aspect: Aspect {
                    planet: 4,
                    point: 0,
                    kind: 2,
                    orb: 40,
                    applying: true,
                },
            })
            .collect(),
        others: Vec::new(),
        transit_revision: 0,
        transits: Vec::new(),
    }
}

fn journey_revision(avatar: u8, chapter: u8, sky: Sky, seed: u64, revision: u8) -> Run {
    let mut kit = kit(avatar);
    kit.sky = sky.weather();
    let mut run = Run::new(Kind::Journey, kit, seed);
    run.content_revision = revision;
    run.chapter = chapter;
    run.sky = Some(sky);
    run.cast();
    run.arrive();
    run
}

#[test]
fn new_runs_use_composition_and_keepsakes_while_saved_legacy_runs_keep_weather() {
    let sky = sky(&[Weather::Heat]);
    let old = journey_revision(rules::STRENGTH, 1, sky.clone(), 42, 2);
    assert_eq!(old.kit.sky, [Weather::Heat]);
    assert!(old.kit.transits.is_empty());
    let restored: Run = rmp_serde::from_slice(&rmp_serde::to_vec_named(&old).unwrap()).unwrap();
    assert_eq!(restored, old);
    let mut k = kit(rules::STRENGTH);
    k.charms = vec![Charm::LanternShard];
    let new = Run::journey(k.clone(), 1, sky.clone(), 42);
    assert!(new.kit.sky.is_empty());
    assert_eq!(new.kit.transits.len(), 1);
    assert_eq!(new.kit.charms, [Charm::LanternShard]);
    assert_eq!(new.sky.as_ref().unwrap().transit_revision, 1);
    let gate = Run::gate(k, sky, 740_000);
    assert!(
        gate.kit.charms.is_empty(),
        "persistent keepsakes stay out of the Daily Gate"
    );
    let wire = serde_json::to_value(&old).unwrap();
    let mut absent = wire;
    absent["kit"].as_object_mut().unwrap().remove("transits");
    let old: Run = serde_json::from_value(absent).unwrap();
    assert!(old.kit.transits.is_empty());
    assert_eq!(old.kit.sky, [Weather::Heat]);
}

/// How a simulated player chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Policy {
    /// The production automatic battle policy, through the road command.
    Automatic,
    /// The most damage every turn. Ground only when a backlash is one card away.
    Aggressive,
    /// Blocks what is shown first, attacks with what is left.
    Defensive,
    /// Looks at what each turn leads to, the enemy's answer included.
    Adaptive,
    /// The same, two turns deep.
    Planner,
}

/// What a fight is worth to the player as it stands. HP is the scarce thing
/// on a road of four fights, so a point of it counts for three of the
/// enemy's. What the enemy still has counts more the longer the fight has
/// run: every round it stands is another of its turns to answer.
fn worth(f: &Fight, kit: &Kit) -> i32 {
    match f.over {
        Some(true) => return 1_000_000 + i32::from(f.hp) * 30,
        Some(false) => return -1_000_000,
        None => {}
    }
    let pressure = [0, 8, 25, 80][usize::from(f.pressure.min(3))];
    i32::from(f.hp) * 30 - i32::from(f.foe.hp) * (25 + 5 * i32::from(f.anger(kit))) - pressure
        + i32::from(f.prepared) * 12
        + i32::from(f.grace) * 8
        + i32::from(f.foe.weak) * 20
        - i32::from(f.weak) * 20
}
/// Plays a turn of `TURNS` on a copy and returns the fight after the enemy
/// has answered.
fn after(f: &Fight, kit: &Kit, turn: usize) -> Fight {
    let mut then = f.clone();
    let mut out = Vec::new();
    for card in TURNS[turn].1 {
        if then.over.is_none() && then.round == f.round {
            let _ = then.play(kit, *card, &mut out);
        }
    }
    if then.over.is_none() && then.round == f.round {
        let _ = then.pass(kit, &mut out);
    }
    then
}
fn best(f: &Fight, kit: &Kit, deep: bool) -> usize {
    let mut pick = (i32::MIN, 0);
    for turn in 0..TURNS.len() {
        let then = after(f, kit, turn);
        let mut value = worth(&then, kit);
        if deep && then.over.is_none() {
            value = (0..TURNS.len())
                .map(|next| worth(&after(&then, kit, next), kit))
                .max()
                .unwrap_or(value);
        }
        if value > pick.0 {
            pick = (value, turn);
        }
    }
    pick.1
}
fn choose_turn(policy: Policy, f: &Fight, kit: &Kit) -> usize {
    let coming: i16 = f.coming(kit).1.iter().sum();
    match policy {
        Policy::Automatic => unreachable!("automatic turns use Run::autoplay"),
        Policy::Adaptive => best(f, kit, false),
        Policy::Planner => best(f, kit, true),
        Policy::Aggressive => {
            if f.pressure >= 3 {
                3
            } else if f.pressure == 2 || f.grace < rules::GRACE_FULL {
                // A Signature that would wake a backlash waits for Grace.
                let signature = f.foresee(kit, Card::Signature);
                match signature {
                    Some(seen) if seen.hit > 14 && f.pressure < 2 => 9,
                    _ => 0,
                }
            } else {
                9
            }
        }
        Policy::Defensive => {
            if f.pressure >= 2 {
                if coming > 3 { 7 } else { 3 }
            } else if coming >= 10 {
                5
            } else if coming > 0 {
                1
            } else if f.grace >= rules::GRACE_FULL {
                9
            } else {
                0
            }
        }
    }
}

/// What a finished road came to.
#[derive(Clone, Debug, Default)]
struct Told {
    won: bool,
    fights: u8,
    rounds: u16,
    xp: u32,
    upgrades: usize,
    evolutions: usize,
    lost: u32,
}

/// Plays a whole road by a policy.
fn travel(run: Run, policy: Policy) -> Told {
    travel_with_special(run, policy, false)
}

fn travel_with_special(mut run: Run, policy: Policy, hold: bool) -> Told {
    let mut moves = 0;
    while run.outcome.is_none() {
        moves += 1;
        assert!(moves < 4_000, "a road that never ends");
        match run.stage.clone() {
            Stage::CampaignStory(_) => {
                run.choose(0).unwrap();
            }
            Stage::CampaignTrial(_) => {
                run.choose(3).unwrap();
            }
            Stage::Fight(fight) => {
                if policy == Policy::Automatic {
                    if hold
                        && fight.grace == rules::GRACE_FULL
                        && fight.foresee(&run.kit, Card::Signature).is_some()
                    {
                        run.play(Some(Card::Signature)).unwrap();
                    } else if hold {
                        run.autoplay_holding_special().unwrap();
                    } else {
                        run.autoplay()
                            .expect("the character completes a legal automatic turn");
                    }
                    continue;
                }
                let turn = choose_turn(policy, &fight, &run.kit);
                let round = fight.round;
                for card in TURNS[turn].1 {
                    let Stage::Fight(now) = &run.stage else { break };
                    if now.round != round || run.outcome.is_some() {
                        break;
                    }
                    match run.play(Some(*card)) {
                        Ok(_) | Err(Refused::Energy) => {}
                        Err(refused) => panic!("{refused:?}"),
                    }
                }
                if let Stage::Fight(now) = &run.stage
                    && now.round == round
                    && run.outcome.is_none()
                {
                    run.play(None).unwrap();
                }
            }
            Stage::Offer(_) | Stage::Tale(_) => {
                run.choose(u8::from(policy == Policy::Defensive)).unwrap();
            }
            Stage::Fork(_) => {
                // A discovery when hurt, a story otherwise.
                run.choose(u8::from(run.hp * 2 < run.max_hp)).unwrap();
            }
            Stage::Camp => {
                run.choose(u8::from(run.hp + 8 > run.max_hp)).unwrap();
            }
            Stage::Route => {
                let elite = match policy {
                    Policy::Aggressive => true,
                    Policy::Defensive => false,
                    Policy::Adaptive | Policy::Planner | Policy::Automatic => {
                        run.hp * 10 >= run.max_hp * 7
                    }
                };
                run.choose(u8::from(!elite)).unwrap();
            }
            Stage::Forge => {
                run.choose(0).unwrap();
            }
            Stage::Chance => {
                run.choose(u8::from(policy == Policy::Defensive)).unwrap();
            }
            Stage::Bargain => {
                let sign = policy == Policy::Aggressive && run.hp > 12 && run.max_hp > 16;
                run.choose(u8::from(!sign)).unwrap();
            }
            Stage::Sanctuary => {
                run.choose(u8::from(run.hp + 10 > run.max_hp)).unwrap();
            }
            Stage::Echo(false) => {
                run.choose(u8::from(run.hp <= 10)).unwrap();
            }
            Stage::Echo(true) => {
                run.choose(u8::from(run.hp + 8 > run.max_hp)).unwrap();
            }
            Stage::Trial(_) => {
                run.choose(3).unwrap();
            }
            Stage::Done => unreachable!("a finished road has an outcome"),
        }
    }
    Told {
        won: run.outcome == Some(Outcome::Won),
        fights: run.won,
        rounds: run.totals.rounds,
        xp: run.xp,
        upgrades: run.kit.upgrades.len(),
        evolutions: run.kit.evolutions.len(),
        lost: u32::try_from(run.totals.lost).unwrap(),
    }
}

const NEUTRAL: &[Weather] = &[];
const KIND: &[Weather] = &[Weather::Vitality, Weather::Foundation, Weather::Shelter];
const MIXED: &[Weather] = &[Weather::Adaptation, Weather::Heat, Weather::Weight];
const HARSH: [&[Weather]; 6] = [
    &[Weather::Heat, Weather::Weight],
    &[Weather::Heat, Weather::Sensitivity],
    &[Weather::Heat, Weather::Echo],
    &[Weather::Weight, Weather::Sensitivity],
    &[Weather::Weight, Weather::Echo],
    &[Weather::Sensitivity, Weather::Echo],
];

/// Wins in a hundred over `roads` adventures.
fn rate(avatar: u8, chapter: u8, weather: &[Weather], policy: Policy, roads: u64) -> u32 {
    let won = (0..roads)
        .filter(|seed| {
            let mut run = Run::journey(
                kit(avatar),
                chapter,
                sky(weather),
                seed.wrapping_mul(7919) + u64::from(avatar),
            );
            if policy == Policy::Automatic {
                // Rotate all three build engines instead of measuring Mercy alone.
                run.choose((seed % 3) as u8).unwrap();
            }
            travel(run, policy).won
        })
        .count();
    u32::try_from(won * 100 / usize::try_from(roads).unwrap()).unwrap()
}

#[test]
fn revision_one_road_keeps_its_original_places_and_rewards() {
    let mut run = journey_revision(rules::CHARIOT, 1, sky(KIND), 42, 1);
    assert_eq!(run.rules, rules::RULES);
    assert_eq!((run.hp, run.max_hp, run.step), (40, 40, 0));
    assert_eq!(run.kit.sky, KIND);
    // Three different ordinary enemies, and the guardian of an odd chapter.
    let mut cast = run.cast.foes.to_vec();
    cast.sort_unstable();
    cast.dedup();
    assert_eq!(cast.len(), 3);
    assert!(
        cast.iter()
            .all(|sort| foes::COMMON_EXTENDED.contains(&usize::from(*sort)))
    );
    assert_eq!(usize::from(run.cast.guardian), foes::RAM);
    assert_eq!(
        usize::from(Run::journey(kit(0), 2, sky(NEUTRAL), 42).cast.guardian),
        foes::MASK
    );
    assert_eq!(
        run.places().iter().map(|p| p.0).collect::<Vec<_>>(),
        ["battle", "tale", "battle", "camp", "route", "guardian"]
    );
    // Nothing but a card can be played in a fight, and nothing but a choice
    // made outside one.
    assert_eq!(run.choose(0).unwrap_err(), Refused::NotNow);
    let win = |run: &mut Run| {
        let mut rewards = Vec::new();
        for _ in 0..200 {
            let Stage::Fight(fight) = &mut run.stage else {
                break;
            };
            // The test's own strength: the enemy falls to the next Strike.
            fight.foe.hp = 1;
            let step = run.play(Some(Card::Strike)).unwrap();
            rewards.extend(step.rewards);
            if step.fought {
                break;
            }
        }
        rewards
    };
    // The first fight secures 10 XP and leads to three charms, all different.
    let rewards = win(&mut run);
    assert_eq!(
        rewards.iter().map(|r| (r.node, r.xp)).collect::<Vec<_>>(),
        [(0, 10)]
    );
    let Stage::Offer(offer) = run.stage.clone() else {
        panic!("{:?}", run.stage)
    };
    assert_eq!(offer.len(), 3);
    assert!(offer[0] != offer[1] && offer[1] != offer[2] && offer[0] != offer[2]);
    assert_eq!(run.play(Some(Card::Strike)).unwrap_err(), Refused::NotNow);
    assert_eq!(run.choose(3).unwrap_err(), Refused::NoSuchChoice);
    run.choose(1).unwrap();
    assert_eq!(run.kit.charms, [offer[1]]);
    // A story or a discovery, the player's choice.
    let Stage::Fork([story, discovery]) = run.stage else {
        panic!("{:?}", run.stage)
    };
    assert!(!TALES[usize::from(story)].discovery && TALES[usize::from(discovery)].discovery);
    run.choose(1).unwrap();
    assert_eq!(run.stage, Stage::Tale(discovery));
    run.hp = 30;
    let before = (
        run.hp,
        run.max_hp,
        run.grace,
        run.boons,
        run.kit.charms.len(),
    );
    run.choose(0).unwrap();
    assert_eq!(run.told, Some((discovery, 0)));
    assert_ne!(
        before,
        (
            run.hp,
            run.max_hp,
            run.grace,
            run.boons,
            run.kit.charms.len()
        ),
        "a discovery always gives something"
    );
    // The second fight, its charm, then the camp.
    assert!(matches!(run.stage, Stage::Fight(_)));
    assert!(run.told.is_some(), "shown until the next move");
    let rewards = win(&mut run);
    assert_eq!(rewards.iter().map(|r| r.xp).sum::<u32>(), 10);
    assert!(run.told.is_some());
    let Stage::Offer(second) = run.stage.clone() else {
        panic!("{:?}", run.stage)
    };
    assert!(!second.contains(&offer[1]), "never one already carried");
    run.choose(0).unwrap();
    assert_eq!(run.told, None);
    assert_eq!(run.stage, Stage::Camp);
    run.hp = 20;
    let mut rested = run.clone();
    rested.choose(0).unwrap();
    assert_eq!((rested.hp, rested.boons.block), (28, 0));
    run.choose(1).unwrap();
    assert_eq!((run.hp, run.boons.block), (20, 4));
    // The harder way: an elite, worth 20 XP and a third charm.
    assert_eq!(run.stage, Stage::Route);
    let mut safe = run.clone();
    safe.choose(1).unwrap();
    run.choose(0).unwrap();
    let Stage::Fight(fight) = &run.stage else {
        panic!("{:?}", run.stage)
    };
    assert_eq!(fight.foe.sort, usize::from(run.cast.elite));
    assert_eq!(
        fight.block, 4,
        "the camp's Block, there from the first turn"
    );
    let rewards = win(&mut run);
    assert_eq!(rewards.iter().map(|r| r.xp).sum::<u32>(), 20);
    assert!(matches!(run.stage, Stage::Offer(_)));
    run.choose(0).unwrap();
    assert_eq!(run.kit.charms.len(), 3);
    // The safer way: an ordinary enemy, 10 XP, and straight on to the guardian.
    let Stage::Fight(fight) = &safe.stage else {
        panic!("{:?}", safe.stage)
    };
    assert_eq!(fight.foe.sort, usize::from(safe.cast.foes[2]));
    assert_eq!(win(&mut safe).iter().map(|r| r.xp).sum::<u32>(), 10);
    let Stage::Fight(fight) = &safe.stage else {
        panic!("{:?}", safe.stage)
    };
    assert_eq!(fight.foe.sort, foes::RAM);
    // The guardian: 30 XP, and 40 more for the road.
    let Stage::Fight(fight) = &run.stage else {
        panic!("{:?}", run.stage)
    };
    assert_eq!(fight.foe.sort, foes::RAM);
    let rewards = win(&mut run);
    assert_eq!(
        rewards.iter().map(|r| (r.xp, r.why)).collect::<Vec<_>>(),
        [(30, "Guardian defeated"), (40, "Adventure completed")]
    );
    assert_ne!(
        rewards[0].node, rewards[1].node,
        "each paid at its own place"
    );
    assert_eq!((run.outcome, run.xp, run.won), (Some(Outcome::Won), 110, 4));
    assert_eq!(run.stage, Stage::Done);
    assert!(run.places().iter().all(|p| p.1));
    assert!(!run.carried().is_empty());
    // A finished road takes nothing more.
    assert_eq!(run.play(Some(Card::Strike)).unwrap_err(), Refused::Over);
    assert_eq!(run.choose(0).unwrap_err(), Refused::Over);
    assert_eq!(run.leave().unwrap_err(), Refused::Over);
}

#[test]
fn a_fight_carries_hp_and_grace_on_and_starts_everything_else_anew() {
    let mut run = journey_revision(rules::DEVIL, 1, sky(NEUTRAL), 7, 1);
    {
        let Stage::Fight(fight) = &mut run.stage else {
            panic!()
        };
        fight.hp = 23;
        fight.grace = 2;
        fight.pressure = 2;
        fight.prepared = 3;
        fight.healed = 5;
        fight.foe.hp = 1;
    }
    run.play(Some(Card::Strike)).unwrap();
    assert_eq!((run.hp, run.grace), (23, 2));
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    run.choose(1).unwrap();
    let Stage::Fight(fight) = &run.stage else {
        panic!("{:?}", run.stage)
    };
    // A charm may add to the Grace a fight opens with. It never takes any.
    assert_eq!(fight.hp, run.hp);
    assert!(fight.grace >= 2);
    assert_eq!(
        (fight.pressure, fight.healed, fight.round, fight.energy),
        (0, 0, 1, 2)
    );
}

#[test]
fn a_defeat_ends_the_road_and_keeps_what_was_secured() {
    let mut run = journey_revision(rules::FOOL, 1, sky(&[Weather::Heat]), 3, 1);
    {
        let Stage::Fight(fight) = &mut run.stage else {
            panic!()
        };
        fight.foe.hp = 1;
    }
    let step = run.play(Some(Card::Strike)).unwrap();
    assert_eq!(step.rewards.len(), 1);
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    let foe = {
        let Stage::Fight(fight) = &mut run.stage else {
            panic!("{:?}", run.stage)
        };
        fight.hp = 1;
        fight.block = 0;
        // Make sure the enemy's next action is a hit.
        fight.foe.sort = foes::ECHO;
        fight.foe.step = 0;
        fight.foe.sort().name
    };
    let step = run.play(Some(Card::Signature)).unwrap();
    assert!(step.rewards.is_empty() && !step.fought);
    assert_eq!((run.outcome, run.hp, run.xp), (Some(Outcome::Lost), 0, 10));
    assert_eq!(run.stage, Stage::Done);
    // What ended it is named, with one thing to try.
    let cause = run.cause.clone().unwrap();
    assert!(cause.contains(foe) && cause.contains("Swipe"), "{cause}");
    assert!(
        run.advice
            .as_deref()
            .is_some_and(|advice| !advice.is_empty())
    );
    assert_eq!(run.play(Some(Card::Strike)).unwrap_err(), Refused::Over);
    // Leaving a road keeps what was secured too.
    let mut run = Run::journey(kit(rules::FOOL), 1, sky(NEUTRAL), 3);
    run.xp = 10;
    run.leave().unwrap();
    assert_eq!((run.outcome, run.xp), (Some(Outcome::Left), 10));
}

#[test]
fn a_saved_road_goes_on_exactly_as_it_would_have() {
    // Two copies of one road: one is written out and read back before every
    // move, as the database does, and both end alike.
    for (seed, avatar) in [(11, rules::HERMIT), (12, rules::WORLD), (13, rules::TOWER)] {
        let mut kept = Run::journey(kit(avatar), 3, sky(MIXED), seed);
        let mut saved = kept.clone();
        let mut moves = 0;
        while kept.outcome.is_none() {
            let bytes = rmp_serde::to_vec_named(&saved).unwrap();
            saved = rmp_serde::from_slice(&bytes).unwrap();
            assert_eq!(saved, kept);
            let next = |run: &mut Run| match run.stage.clone() {
                Stage::Fight(fight) => {
                    let turn = choose_turn(Policy::Adaptive, &fight, &run.kit);
                    let card = TURNS[turn].1[0];
                    match run.play(Some(card)) {
                        Err(Refused::Energy) => run.play(None).map(|_| ()),
                        other => other.map(|_| ()),
                    }
                }
                _ => {
                    let choice = run.encounter().map_or(0, |event| {
                        event.choices.iter().position(|c| c.enabled).unwrap() as u8
                    });
                    run.choose(choice).map(|_| ())
                }
            };
            next(&mut kept).unwrap();
            next(&mut saved).unwrap();
            moves += 1;
            assert!(moves < 2_000);
        }
        assert_eq!(saved, kept);
    }
    // The same seed casts the same road. Another seed, another.
    let cast = |seed| Run::journey(kit(0), 1, sky(NEUTRAL), seed).cast;
    assert_eq!(cast(5), cast(5));
    assert!(
        (0..40)
            .map(cast)
            .collect::<Vec<_>>()
            .windows(2)
            .any(|w| w[0] != w[1])
    );
}

#[test]
fn offers_never_repeat_and_never_hold_what_cannot_work() {
    for avatar in 0..AVATARS {
        for seed in 0..60 {
            let mut run = Run::journey(kit(avatar), 1, sky(NEUTRAL), seed);
            let mut seen_offers = 0;
            let mut moves = 0;
            while run.outcome.is_none() {
                moves += 1;
                assert!(moves < 500);
                match run.stage.clone() {
                    Stage::Fight(_) => {
                        let Stage::Fight(fight) = &mut run.stage else {
                            unreachable!()
                        };
                        fight.foe.hp = 1;
                        run.play(Some(Card::Strike)).unwrap();
                    }
                    Stage::Offer(offer) => {
                        seen_offers += 1;
                        let mut unique = offer.clone();
                        unique.sort_unstable();
                        unique.dedup();
                        assert_eq!(unique.len(), 3);
                        assert!(offer.iter().all(|charm| !run.kit.has(*charm)));
                        // A letter that weakens through a damaging Signature
                        // is nothing to a character whose Signature deals none.
                        if matches!(avatar, rules::EMPRESS | rules::EMPEROR | rules::HANGED) {
                            assert!(!offer.contains(&Charm::SealedLetter));
                        }
                        // The cup is for the camp: not offered once it is behind.
                        if !run.road()[usize::from(run.step)..].contains(&Node::Camp) {
                            assert!(!offer.contains(&Charm::RestingCup));
                        }
                        run.choose(u8::try_from(seed % 3).unwrap()).unwrap();
                    }
                    Stage::Route => {
                        run.choose(0).unwrap();
                    }
                    _ => {
                        run.choose(u8::try_from(seed % 2).unwrap()).unwrap();
                    }
                }
            }
            assert_eq!(seen_offers, 5);
            let mut carried = run.kit.charms.clone();
            carried.sort_unstable();
            carried.dedup();
            assert_eq!(carried.len(), run.kit.charms.len(), "no charm twice");
        }
    }
}

#[test]
fn the_tales_are_written_whole_and_every_gain_is_bounded() {
    assert!(TALES.len() >= 12);
    assert_eq!(TALES.iter().filter(|t| !t.discovery).count(), 9);
    for tale in &TALES {
        assert_eq!(
            tale.choices.len(),
            if tale.id == "three-pillars" { 3 } else { 2 },
            "{}",
            tale.id
        );
        for text in [tale.title, tale.text] {
            assert!(
                !text.is_empty() && !text.contains(['—', '–', '!', ';']),
                "{text}"
            );
        }
        for choice in tale.choices {
            assert!(!choice.gains.is_empty());
            assert!(
                !choice.told.contains(['—', '–', '!', ';']),
                "{}",
                choice.told
            );
            // A discovery costs nothing.
            if tale.discovery {
                assert!(
                    !choice
                        .gains
                        .iter()
                        .any(|g| matches!(g, Gain::Hurt(_) | Gain::FoeBlock(_))),
                    "{}",
                    tale.id
                );
            }
            // No story can end an adventure.
            let mut run = Run::journey(kit(0), 1, sky(NEUTRAL), 1);
            run.hp = 1;
            for gain in choice.gains {
                run.take(*gain);
                assert!(!gain.text(&run.kit).is_empty());
            }
            assert!(run.hp >= 1 && run.hp <= run.max_hp);
            assert!(run.grace <= rules::GRACE_FULL);
        }
    }
    // A charm the player already carries mends instead.
    let mut run = Run::journey(kit(0), 1, sky(NEUTRAL), 1);
    run.hp = 10;
    run.take(Gain::Charm(Charm::Whetstone));
    run.take(Gain::Charm(Charm::Whetstone));
    assert_eq!((run.kit.charms.len(), run.hp), (1, 14));
    assert_eq!(Gain::Charm(Charm::Whetstone).text(&run.kit), "Heal 4 HP");
    // Every charm is named and explained once.
    for (at, trinket) in CHARMS.iter().enumerate() {
        assert_eq!(trinket.charm as usize, at);
        assert!(!trinket.text.contains(['—', '–', '!', ';']));
    }
    assert_eq!(STORY.len(), usize::from(CHAPTERS));
    assert_eq!(REALMS_AHEAD.len(), 9);
}

#[test]
fn legacy_saves_keep_the_original_cast_and_future_reward_pools() {
    let mut legacy = Run::new(Kind::Journey, kit(rules::TOWER), 42);
    legacy.content_revision = 0;
    legacy.chapter = 3;
    legacy.cast();
    legacy.arrive();
    // This fixture is the original SplitMix64 draw from the old 6/2/7/6
    // pools. Inserting a new enemy, tale or reward must not change it.
    assert_eq!(
        legacy.cast,
        Cast {
            foes: [1, 5, 2],
            elite: 6,
            guardian: foes::RAM as u8,
            story: 6,
            discovery: 7,
        }
    );
    assert_eq!(legacy.dice, Dice(13_064_056_694_810_536_104));
    let mut encoded = serde_json::to_value(&legacy).unwrap();
    let object = encoded.as_object_mut().unwrap();
    object.remove("content_revision");
    object.remove("sky_pressures");
    let mut saved: Run = serde_json::from_value(encoded).unwrap();
    assert_eq!(saved, legacy);
    for _ in 0..40 {
        assert_eq!(saved, legacy);
        match &saved.stage {
            Stage::Offer(charms) => {
                assert!(charms.iter().all(|charm| (*charm as usize) < LEGACY_CHARMS))
            }
            Stage::Fork(tales) => {
                assert!(tales.iter().all(|tale| usize::from(*tale) < LEGACY_TALES))
            }
            Stage::Tale(tale) => assert!(usize::from(*tale) < LEGACY_TALES),
            _ => {}
        }
        if saved.outcome.is_some() {
            break;
        }
        let advance = |run: &mut Run| {
            if let Stage::Fight(fight) = &mut run.stage {
                fight.foe.hp = 1;
                run.play(Some(Card::Strike)).unwrap();
            } else {
                run.choose(0).unwrap();
            }
        };
        advance(&mut legacy);
        let bytes = rmp_serde::to_vec_named(&saved).unwrap();
        saved = rmp_serde::from_slice(&bytes).unwrap();
        advance(&mut saved);
    }
    assert_eq!(saved.outcome, Some(Outcome::Won));
    assert_eq!(saved, legacy);
}

#[test]
fn revision_one_saves_keep_their_road_and_future_pools_after_the_tree_extension() {
    let mut run = journey_revision(rules::TOWER, 3, sky(MIXED), 42, 1);
    assert_eq!(run.road(), JOURNEY);
    assert_eq!(run.places().len(), 6);
    assert_eq!(run.on_offer().len(), FIRST_EXTENSION_CHARMS);
    let bytes = rmp_serde::to_vec_named(&run).unwrap();
    let mut saved: Run = rmp_serde::from_slice(&bytes).unwrap();
    for _ in 0..40 {
        assert_eq!(saved, run);
        match &run.stage {
            Stage::Offer(charms) => assert!(
                charms
                    .iter()
                    .all(|c| (*c as usize) < FIRST_EXTENSION_CHARMS)
            ),
            Stage::Tale(at) => assert!((*at as usize) < RANDOM_TALES),
            _ => {}
        }
        if run.outcome.is_some() {
            break;
        }
        let advance = |run: &mut Run| {
            if let Stage::Fight(fight) = &mut run.stage {
                fight.foe.hp = 1;
                run.play(Some(Card::Strike)).unwrap();
            } else {
                run.choose(0).unwrap();
            }
        };
        advance(&mut run);
        let bytes = rmp_serde::to_vec_named(&saved).unwrap();
        saved = rmp_serde::from_slice(&bytes).unwrap();
        advance(&mut saved);
    }
    assert_eq!(run.outcome, Some(Outcome::Won));
    assert_eq!(saved, run);
}

#[test]
fn every_pillar_is_available_once_and_does_not_change_the_locked_character_or_sky() {
    let paths = [Charm::PathMercy, Charm::PathSeverity, Charm::PathMiddle];
    for (choice, path) in paths.into_iter().enumerate() {
        let mut run = Run::journey(kit(rules::MOON), 3, sky(MIXED), 7);
        assert_eq!(run.stage, Stage::Tale(THREE_PILLARS));
        assert_eq!(run.places().len(), 18);
        let places = run.places();
        assert_eq!(
            &places[..3],
            &[("tale", false), ("gift", false), ("battle", false)]
        );
        assert_eq!(places.iter().filter(|p| p.0 == "gift").count(), 5);
        assert_eq!(places.last(), Some(&("guardian", false)));
        let unchanged = run.clone();
        assert_eq!(run.autoplay().unwrap_err(), Refused::NotNow);
        assert_eq!(run.choose(3).unwrap_err(), Refused::NoSuchChoice);
        assert_eq!(run, unchanged);
        assert!(run.on_offer().iter().all(|c| !paths.contains(c)));
        run.choose(choice as u8).unwrap();
        assert_eq!(run.kit.charms, [path]);
        assert_eq!(run.kit.avatar, unchanged.kit.avatar);
        assert_eq!(run.sky, unchanged.sky);
        assert_eq!(run.kit.sky, unchanged.kit.sky);
        assert!(matches!(run.stage, Stage::Offer(_)));
        run.choose(0).unwrap();
        assert!(matches!(run.stage, Stage::Fight(_)));
        assert_eq!(run.choose(choice as u8).unwrap_err(), Refused::NotNow);
        let bytes = rmp_serde::to_vec_named(&run).unwrap();
        assert_eq!(rmp_serde::from_slice::<Run>(&bytes).unwrap(), run);
    }
}

#[test]
fn both_revision_two_routes_give_three_gift_choices_with_exactly_four_fight_rewards() {
    for elite in [false, true] {
        let mut run = journey_revision(rules::CHARIOT, 1, sky(NEUTRAL), 42, 2);
        let mut offers = 0;
        let mut rewards = Vec::new();
        while run.outcome.is_none() {
            match &mut run.stage {
                Stage::Fight(fight) => {
                    fight.foe.hp = 1;
                    rewards.extend(run.play(Some(Card::Strike)).unwrap().rewards);
                }
                Stage::Offer(_) => {
                    offers += 1;
                    assert_eq!(run.autoplay().unwrap_err(), Refused::NotNow);
                    run.choose(0).unwrap();
                }
                Stage::Route => {
                    run.choose(u8::from(!elite)).unwrap();
                }
                _ => {
                    run.choose(0).unwrap();
                }
            }
        }
        assert_eq!(offers, 3);
        assert_eq!(run.won, 4);
        assert_eq!(run.xp, if elite { 110 } else { 100 });
        assert_eq!(rewards.len(), 5, "four fight rewards plus completion");
        assert_eq!(
            rewards
                .iter()
                .map(|r| r.node)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            rewards.len()
        );
        assert_eq!(run.places().len(), 12);
        assert!(run.places().iter().all(|p| p.1));
        assert_eq!(
            run.kit
                .charms
                .iter()
                .filter(|c| (**c as usize) >= RANDOM_CHARMS)
                .count(),
            1
        );
    }
}

#[test]
fn one_journey_gift_uses_a_real_selected_channel_and_reload_never_redraws_it() {
    for seed in 0..40 {
        let mut run = Run::journey(kit(0), 1, sky(MIXED), seed);
        run.choose((seed % 3) as u8).unwrap();
        run.choose(0).unwrap();
        let Stage::Fight(fight) = &mut run.stage else {
            panic!()
        };
        fight.foe.hp = 1;
        let bytes = rmp_serde::to_vec_named(&run).unwrap();
        let mut saved: Run = rmp_serde::from_slice(&bytes).unwrap();
        run.play(Some(Card::Strike)).unwrap();
        saved.play(Some(Card::Strike)).unwrap();
        assert_eq!(saved, run);
        let Stage::Offer(offer) = &run.stage else {
            panic!()
        };
        assert_eq!(offer.len(), 3);
        assert!(super::super::tree::resonates(
            offer[0],
            run.sky.as_ref().unwrap()
        ));
        assert_eq!(
            offer
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            3
        );
        assert!(offer.iter().all(|c| (*c as usize) < RANDOM_CHARMS));
    }
    let mut unsupported = sky(NEUTRAL);
    unsupported.influences = sky(MIXED).influences;
    for influence in &mut unsupported.influences {
        influence.aspect.point = 255;
    }
    let mut run = Run::journey(kit(0), 1, unsupported, 7);
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    let Stage::Fight(fight) = &mut run.stage else {
        panic!()
    };
    fight.foe.hp = 1;
    run.play(Some(Card::Strike)).unwrap();
    let Stage::Offer(offer) = &run.stage else {
        panic!()
    };
    assert_eq!(
        offer.len(),
        3,
        "unsupported channels still receive normal gifts"
    );
    assert!(
        offer
            .iter()
            .all(|c| !super::super::tree::resonates(*c, run.sky.as_ref().unwrap()))
    );
}

#[test]
fn extended_casts_reach_the_new_content_without_duplicate_encounters() {
    let mut seen_foes = std::collections::BTreeSet::new();
    let mut seen_tales = std::collections::BTreeSet::new();
    for seed in 0..150 {
        let run = Run::journey(kit(0), 1, sky(NEUTRAL), seed);
        assert_eq!(run.content_revision, CONTENT_REVISION);
        let distinct: std::collections::BTreeSet<_> = run.cast.foes.into_iter().collect();
        assert_eq!(distinct.len(), 3);
        seen_foes.extend(distinct);
        assert_ne!(run.cast.story, run.cast.discovery);
        assert!(!TALES[usize::from(run.cast.story)].discovery);
        assert!(TALES[usize::from(run.cast.discovery)].discovery);
        seen_tales.extend([run.cast.story, run.cast.discovery]);
        let choices = run.on_offer();
        assert_eq!(
            choices.len(),
            choices
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        );
        for charm in [
            Charm::PrismPin,
            Charm::BriarLoop,
            Charm::AnchorKnot,
            Charm::DawnThread,
        ] {
            assert!(choices.contains(&charm));
        }
    }
    for sort in foes::COMMON_EXTENDED {
        assert!(seen_foes.contains(&(sort as u8)));
    }
    for tale in LEGACY_TALES..RANDOM_TALES {
        assert!(seen_tales.contains(&(tale as u8)));
    }
    assert_eq!(
        usize::from(Run::journey(kit(0), 3, sky(NEUTRAL), 1).cast.guardian),
        foes::BELLKEEPER
    );
    assert_eq!(
        usize::from(Run::journey(kit(0), 4, sky(NEUTRAL), 1).cast.guardian),
        foes::TIDEBOUND
    );
}

#[test]
fn new_story_prices_and_preparation_are_paid_once_and_match_the_choice() {
    let at_forge = || {
        let mut run = journey_revision(0, 1, sky(NEUTRAL), 1, 2);
        run.hp = 10;
        run.step = 4;
        run.stage = Stage::Tale(13);
        run
    };
    let mut paid = at_forge();
    paid.choose(0).unwrap();
    assert_eq!(paid.hp, 5);
    assert_eq!(paid.kit.charms, [Charm::PrismPin]);
    assert_eq!(paid.told, Some((13, 0)));
    assert_eq!(paid.choose(0).unwrap_err(), Refused::NotNow);
    assert_eq!(paid.hp, 5);
    let mut prepared = at_forge();
    prepared.choose(1).unwrap();
    assert_eq!(prepared.hp, 13);
    let Stage::Fight(fight) = &prepared.stage else {
        panic!("the next battle begins")
    };
    assert_eq!(fight.prepared, 2);
    assert_eq!(
        prepared.boons,
        Boons::default(),
        "preparation is consumed once"
    );
    assert!(prepared.kit.charms.is_empty());
    assert!(Gain::Hurt(5).text(&kit(0)).contains("leaving at least 1"));
}

#[test]
fn both_route_previews_are_the_exact_encounter_that_follows() {
    for elite in [false, true] {
        let mut run = journey_revision(rules::MOON, 4, sky(MIXED), 7, 2);
        run.step = 8;
        run.stage = Stage::Route;
        run.boons = Boons {
            block: 4,
            prepared: 2,
            foe_block: 3,
            foe_down: 7,
            foe_weak: true,
        };
        let before = run.clone();
        let preview = run.route_encounter(elite);
        assert_eq!(
            run, before,
            "viewing a route spends nothing and draws nothing"
        );
        run.choose(u8::from(!elite)).unwrap();
        let Stage::Fight(actual) = &run.stage else {
            panic!("a route starts its battle")
        };
        assert_eq!(actual.as_ref(), &preview);
        assert_eq!(actual.coming(&run.kit), preview.coming(&run.kit));
        assert_eq!(run.boons, Boons::default());
    }
}

#[test]
fn new_guardians_telegraph_their_phase_change_and_recovery_window() {
    let mut bell = Foe::new(foes::BELLKEEPER, 100, 0);
    assert_eq!(bell.intent(0, false, false).name, "First toll");
    bell.hp = bell.max_hp / 2;
    assert_eq!(
        bell.intent(0, false, false).name,
        "First toll",
        "a visible intent does not change mid-turn"
    );
    bell.advance();
    assert_eq!(bell.intent(0, false, false).pressure, 2);
    bell.advance();
    assert_eq!(bell.intent(0, false, false).hit, 16);
    bell.advance();
    assert_eq!(
        bell.intent(0, false, false).category(),
        foes::Category::Rest
    );
    let mut tide = Foe::new(foes::TIDEBOUND, 100, 0);
    let mut sequence = Vec::new();
    for _ in 0..4 {
        sequence.push(tide.intent(0, false, false).name);
        tide.advance();
    }
    assert_eq!(
        sequence,
        ["Gather the tide", "Rising tide", "Wave crest", "Low tide"]
    );
    tide.hp = tide.max_hp / 2;
    tide.advance();
    assert!(tide.turned);
    assert_eq!(tide.intent(0, false, false).pressure, 1);
    tide.advance();
    assert!(tide.intent(0, false, false).weak);
}

#[test]
fn defeat_advice_uses_actual_effect_attribution_and_keeps_old_counts_uncertain() {
    use super::super::rules::{SkyEffect, SkyStat, SkyStatus, What};
    let mut run = Run::journey(kit(0), 1, sky(&[Weather::Heat, Weather::Weight]), 1);
    let effect = |weather, delta, status| Event {
        what: What::SkyEffect,
        amount: 0,
        note: None,
        sky: Some(SkyEffect {
            effect_id: weather,
            stat: SkyStat::Damage,
            delta,
            attempted_delta: -1,
            status,
        }),
        transit: None,
        effect: None,
    };
    run.observe_sky(&[
        effect(Weather::Weight, -1, SkyStatus::Applied),
        effect(Weather::Heat, 0, SkyStatus::Capped),
        effect(Weather::Weight, -1, SkyStatus::Applied),
        effect(Weather::Echo, 0, SkyStatus::Mitigated),
        effect(Weather::Vitality, 1, SkyStatus::Applied),
    ]);
    assert_eq!(run.sky_pressures, [(Weather::Weight, 2)]);
    run.totals.sky_pressed = 9;
    let advice = run.suggestion(&foes::SORTS[foes::ECHO]);
    assert!(
        advice.starts_with(&format!("{} pressed 2 times.", Weather::Weight.name())),
        "{advice}"
    );
    assert!(!advice.contains("9 times") && !advice.starts_with(Weather::Heat.name()));
    let bytes = rmp_serde::to_vec_named(&run).unwrap();
    let saved: Run = rmp_serde::from_slice(&bytes).unwrap();
    assert_eq!(saved.sky_pressures, run.sky_pressures);
    run.sky_pressures.clear();
    let old = run.suggestion(&foes::SORTS[foes::ECHO]);
    assert!(old.starts_with("This adventure had challenging sky effects."));
    assert!(!old.contains("Heat") && !old.contains("Weight") && !old.contains("9 times"));
}

#[test]
fn autoplay_resolves_one_turn_and_keeps_road_choices_for_the_player() {
    let mut run = Run::journey(kit(rules::TOWER), 1, sky(MIXED), 7);
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    let Stage::Fight(fight) = &mut run.stage else {
        panic!()
    };
    fight.foe.hp = 150;
    fight.foe.max_hp = 150;
    let round = fight.round;
    let encoded = rmp_serde::to_vec_named(&run).unwrap();
    let mut copy: Run = rmp_serde::from_slice(&encoded).unwrap();
    let step = run.autoplay().unwrap();
    let copied = copy.autoplay().unwrap();
    assert_eq!(copy, run);
    assert_eq!(copied.events, step.events);
    assert!(!step.fought && step.rewards.is_empty());
    let Stage::Fight(fight) = &mut run.stage else {
        panic!("one turn does not resolve the whole fight")
    };
    assert_eq!(fight.round, round + 1);
    assert!(
        (1..=2).contains(
            &step
                .events
                .iter()
                .filter(|event| event.what == rules::What::Card)
                .count()
        )
    );
    fight.foe.hp = 1;
    let won = run.autoplay().unwrap();
    assert!(won.fought);
    assert_eq!(
        won.rewards.iter().map(|reward| reward.xp).sum::<u32>(),
        run.battle_xp(false)
    );
    assert!(matches!(run.stage, Stage::Offer(_)));
    let offered = run.clone();
    assert_eq!(run.autoplay().unwrap_err(), Refused::NotNow);
    assert_eq!(
        run, offered,
        "automatic combat never takes a gift or pays a second reward"
    );
}

#[test]
fn autoplay_resumes_a_partial_manual_turn_without_replaying_the_first_card() {
    let mut run = Run::journey(kit(rules::HERMIT), 1, sky(NEUTRAL), 5);
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    run.play(Some(Card::Guard)).unwrap();
    let Stage::Fight(fight) = &run.stage else {
        panic!()
    };
    let round = fight.round;
    assert_eq!(fight.energy, 1);
    let step = run.autoplay().unwrap();
    assert_eq!(
        step.events
            .iter()
            .filter(|event| event.what == rules::What::Card)
            .count(),
        1
    );
    let Stage::Fight(fight) = &run.stage else {
        panic!()
    };
    assert_eq!(fight.round, round + 1);
}

#[test]
fn every_character_completes_the_automatic_lesson_without_card_input() {
    for avatar in 0..AVATARS {
        let mut run = Run::training(avatar);
        for expected in [1, 2, 3] {
            run.autoplay().unwrap();
            assert_eq!(run.lesson, expected);
        }
        for _ in 0..64 {
            if run.outcome.is_some() {
                break;
            }
            run.autoplay().unwrap();
        }
        assert_eq!(run.outcome, Some(Outcome::Won), "avatar {avatar}");
        assert_eq!(run.xp, 0);
        assert!(run.kit.sky.is_empty());
        let finished = run.clone();
        assert_eq!(run.autoplay().unwrap_err(), Refused::Over);
        assert_eq!(run, finished);
    }
}

/// A report using the production autoplay command, with the same simple
/// route/gift choices for every character. These are playtest seeds, not a
/// promise of a human retention rate.
#[test]
#[ignore = "an automatic-combat balance report, not a check"]
fn autoplay_balance() {
    let roads: u64 = std::env::var("ARCANA_ROADS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(12);
    let weather = [
        NEUTRAL, KIND, MIXED, HARSH[0], HARSH[1], HARSH[2], HARSH[3], HARSH[4], HARSH[5],
    ];
    println!(
        "Automatic journey wins %, {roads} seeds per cell, columns neutral/kind/mixed/HeatWeight/HeatSensitivity/HeatEcho/WeightSensitivity/WeightEcho/SensitivityEcho"
    );
    for avatar in 0..AVATARS {
        for chapter in [1, 3, 4, CHAPTERS] {
            let rates: Vec<_> = weather
                .iter()
                .map(|sky| rate(avatar, chapter, sky, Policy::Automatic, roads))
                .collect();
            println!(
                "{:<18} chapter {chapter}: {rates:?}",
                super::super::roster::of(avatar).name
            );
        }
    }
}

/// Separate the three build engines so a strong path cannot conceal a weak
/// one. Uses real automatic turns and identical simple choices after the path.
#[test]
#[ignore = "an automatic-combat pillar balance report, not a check"]
fn autoplay_pillar_balance() {
    let roads: u64 = std::env::var("ARCANA_ROADS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(6);
    assert!(roads > 0);
    let selected = |name: &str| -> Option<usize> {
        std::env::var(name)
            .ok()
            .map(|value| value.parse().expect("numeric report filter"))
    };
    let avatar_filter = selected("ARCANA_AVATAR");
    let path_filter = selected("ARCANA_PATH");
    let chapter_filter = selected("ARCANA_CHAPTER");
    let skies = [
        NEUTRAL, KIND, MIXED, HARSH[0], HARSH[1], HARSH[2], HARSH[3], HARSH[4], HARSH[5],
    ];
    for (path, name) in ["Mercy", "Severity", "Middle"].into_iter().enumerate() {
        if path_filter.is_some_and(|selected| selected != path) {
            continue;
        }
        for chapter in [1, 3, 4, CHAPTERS] {
            if chapter_filter.is_some_and(|selected| selected != usize::from(chapter)) {
                continue;
            }
            let mut wins = 0u64;
            let mut attempts = 0u64;
            let mut rounds = 0u64;
            let mut low = 100u64;
            let mut high = 0u64;
            let mut zeros = 0;
            let mut lowest = String::new();
            for avatar in 0..AVATARS {
                if avatar_filter.is_some_and(|selected| selected != usize::from(avatar)) {
                    continue;
                }
                for (sky_index, weather) in skies.iter().enumerate() {
                    let mut cell_wins = 0;
                    for seed in 0..roads {
                        let mut run = Run::journey(
                            kit(avatar),
                            chapter,
                            sky(weather),
                            seed.wrapping_mul(7919) + u64::from(avatar),
                        );
                        run.choose(path as u8).unwrap();
                        let result = travel(run, Policy::Automatic);
                        cell_wins += u64::from(result.won);
                        rounds += u64::from(result.rounds);
                        attempts += 1;
                    }
                    let rate = cell_wins * 100 / roads;
                    if avatar_filter.is_some() {
                        println!(
                            "{name} chapter{chapter} avatar{avatar} sky{sky_index}: {cell_wins}/{roads} wins"
                        );
                    }
                    if rate < low {
                        lowest =
                            format!("{} sky{sky_index}", super::super::roster::of(avatar).name);
                        low = rate;
                    }
                    high = high.max(rate);
                    zeros += usize::from(cell_wins == 0);
                    wins += cell_wins;
                }
            }
            println!(
                "{name} chapter{chapter}: {}wins/{attempts} ({:.1}%), cellrange {low}..{high}%, zero cells {zeros}, lowest {lowest}, meanjourneyrounds {:.1}",
                wins,
                wins as f64 * 100. / attempts as f64,
                rounds as f64 / attempts as f64
            );
        }
    }
}

#[test]
fn the_lesson_teaches_one_card_at_a_time_and_cannot_be_skipped_through() {
    for avatar in 0..AVATARS {
        let mut run = Run::training(avatar);
        assert_eq!((run.kind, run.lesson), (Kind::Training, 0));
        assert!(
            run.kit.sky.is_empty() && run.sky.is_none(),
            "no sky is made up"
        );
        // First: Strike and Guard, nothing else, and no ending the turn.
        assert_eq!(run.lesson_cards(), Some(&[Card::Strike, Card::Guard][..]));
        assert_eq!(
            run.play(Some(Card::Signature)).unwrap_err(),
            Refused::Lesson
        );
        assert_eq!(run.play(Some(Card::Ground)).unwrap_err(), Refused::Lesson);
        assert_eq!(run.play(None).unwrap_err(), Refused::Lesson);
        run.play(Some(Card::Strike)).unwrap();
        run.play(Some(Card::Guard)).unwrap();
        // Second: the practice shape has put 2 Pressure on, and says so.
        assert_eq!(run.lesson, 1);
        let Stage::Fight(fight) = &run.stage else {
            panic!()
        };
        assert_eq!(fight.pressure, 2, "{avatar}");
        assert_eq!(run.play(Some(Card::Strike)).unwrap_err(), Refused::Lesson);
        run.play(Some(Card::Ground)).unwrap();
        assert_eq!(run.lesson_cards().map(<[Card]>::len), Some(3));
        run.play(Some(Card::Guard)).unwrap();
        // Third: the Signature, plain, with its shadow as the card shows it.
        assert_eq!(run.lesson, 2);
        let Stage::Fight(fight) = &run.stage else {
            panic!()
        };
        assert_eq!(fight.grace, 0);
        assert!(!fight.foresee(&run.kit, Card::Signature).unwrap().exalted);
        assert_eq!(run.play(Some(Card::Strike)).unwrap_err(), Refused::Lesson);
        run.play(Some(Card::Signature)).unwrap();
        // Then the shape is the player's to finish, and it cannot win.
        assert_eq!(run.lesson, 3);
        assert_eq!(run.lesson_cards().map(<[Card]>::len), Some(4));
        assert!(
            run.outcome.is_none(),
            "{avatar}: the shape outlasts the lessons"
        );
        let told = travel(run, Policy::Adaptive);
        assert!(told.won, "{avatar}");
        assert_eq!(told.xp, 0, "a lesson pays nothing");
    }
}

#[test]
fn the_daily_gate_is_the_same_road_for_everyone_that_day() {
    let gate = |avatar, day| Run::gate(kit(avatar), sky(NEUTRAL), day);
    let (a, b) = (gate(rules::SUN, 740_000), gate(rules::MOON, 740_000));
    assert_eq!(a.cast, b.cast);
    assert_eq!(a.day, Some(740_000));
    assert!((0..30).any(|n| gate(0, 740_001 + n).cast != a.cast));
    // The same three charms on offer after the first fight, whoever plays.
    let offer = |mut run: Run| {
        let Stage::Fight(fight) = &mut run.stage else {
            panic!()
        };
        fight.foe.hp = 1;
        run.play(Some(Card::Strike)).unwrap();
        run.stage
    };
    assert_eq!(offer(a.clone()), offer(b));
    assert_eq!(
        offer(a.clone()),
        offer(Run::gate(kit(rules::SUN), sky(MIXED), 740_000)),
        "personal transit resonance does not bias the shared Daily Gate gifts"
    );
    assert_eq!(
        a.places().iter().map(|p| p.0).collect::<Vec<_>>(),
        ["battle", "elite", "camp", "guardian"]
    );
    // A cleared Gate pays its XP at the end, and scores by fights, HP and speed.
    let mut run = a;
    let mut rewards = Vec::new();
    let mut moves = 0;
    while run.outcome.is_none() {
        moves += 1;
        assert!(moves < 100);
        if let Stage::Fight(fight) = &mut run.stage {
            fight.foe.hp = 1;
            rewards.extend(run.play(Some(Card::Strike)).unwrap().rewards);
        } else {
            run.choose(0).unwrap();
        }
    }
    assert_eq!(rewards.iter().map(|r| r.xp).collect::<Vec<_>>(), [GATE_XP]);
    assert_eq!(run.score, 300 + 200 + 40 * 5 + (45 - 3) * 4);
    // A Gate lost on the way still scores its fights.
    let mut run = gate(0, 740_000);
    run.won = 2;
    assert_eq!(run.gate_score(), 200);
}

#[test]
fn a_duel_is_fought_against_the_friends_plan_and_pays_at_its_end() {
    let rival = Opponent {
        id: "friend".into(),
        name: "maya".into(),
        avatar: rules::EMPEROR,
        level: 4,
    };
    let mut mine = kit(rules::CHARIOT);
    mine.charms = vec![Charm::Iron];
    mine.sky = vec![Weather::Vitality];
    let mut theirs = kit(rules::EMPEROR);
    theirs.third = Some(Third::Hp);
    let mut run = Run::duel(mine, theirs, rival);
    // Charms and sky stay outside: only the characters and their mastery.
    assert!(run.kit.charms.is_empty() && run.kit.sky.is_empty() && run.sky.is_none());
    let Stage::Fight(fight) = &run.stage else {
        panic!()
    };
    // The Emperor's own duel HP, and 2 more for its talent.
    assert_eq!(fight.foe.hp, 68 + 2);
    assert_eq!(fight.coming(&run.kit).0.name, "Strike, Strike");
    assert_eq!(
        run.places().iter().map(|p| p.0).collect::<Vec<_>>(),
        ["battle"]
    );
    let told = travel(run.clone(), Policy::Planner);
    assert!(told.fights <= 1);
    // The reward is named at the end. Whether it is paid is the ledger's to say.
    let Stage::Fight(fight) = &mut run.stage else {
        panic!()
    };
    fight.foe.hp = 1;
    let step = run.play(Some(Card::Strike)).unwrap();
    assert_eq!(
        step.rewards.iter().map(|r| r.xp).collect::<Vec<_>>(),
        [DUEL_XP]
    );
    assert_eq!(run.outcome, Some(Outcome::Won));
}

#[test]
fn a_card_refused_by_the_rules_changes_nothing() {
    let mut run = Run::journey(kit(rules::FOOL), 1, sky(NEUTRAL), 9);
    run.choose(0).unwrap();
    run.choose(0).unwrap();
    run.play(Some(Card::Strike)).unwrap();
    let before = run.clone();
    assert_eq!(
        run.play(Some(Card::Signature)).unwrap_err(),
        Refused::Energy
    );
    assert_eq!(run, before);
    let Stage::Fight(fight) = &mut run.stage else {
        panic!()
    };
    assert_eq!(
        fight.play(&before.kit, Card::Signature, &mut Vec::new()),
        Err(Refusal::Energy)
    );
}

/// The bounds the balance report must stay inside. A character is for life,
/// so none may be a dead end: the first chapter under any sky, and the last
/// one under a plain sky.
#[test]
fn no_character_is_a_dead_end() {
    for avatar in 0..AVATARS {
        let name = super::super::roster::of(avatar).name;
        let first = rate(avatar, 1, NEUTRAL, Policy::Adaptive, 20);
        assert!(first >= 75, "{name} wins {first} in a hundred in chapter 1");
        for weather in HARSH {
            let hard = rate(avatar, 1, weather, Policy::Adaptive, 12);
            assert!(hard >= 50, "{name} wins {hard} under {weather:?}");
        }
        let last = rate(avatar, CHAPTERS, NEUTRAL, Policy::Adaptive, 20).max(rate(
            avatar,
            CHAPTERS,
            NEUTRAL,
            Policy::Planner,
            20,
        ));
        assert!(
            last >= 35,
            "{name} wins {last} in a hundred in the last chapter"
        );
    }
}

/// In a duel every character can win some and lose some, whichever side of it
/// it stands on.
#[test]
fn every_character_wins_and_loses_duels_on_both_sides() {
    let roster = &super::super::roster::AVATARS;
    let won = |mine: u8, theirs: u8| {
        let (me, them) = (&roster[usize::from(mine)], &roster[usize::from(theirs)]);
        [Policy::Adaptive, Policy::Planner]
            .iter()
            .filter(|policy| {
                duel_from(
                    mine,
                    me.challenge_hp,
                    theirs,
                    &them.plan,
                    them.duel_hp,
                    **policy,
                )
            })
            .count()
    };
    for avatar in 0..AVATARS {
        let name = roster[usize::from(avatar)].name;
        let challenging: usize = (0..AVATARS).map(|other| won(avatar, other)).sum();
        let defending: usize = (0..AVATARS).map(|other| won(other, avatar)).sum();
        assert!(
            (10..=36).contains(&challenging),
            "{name} wins {challenging} of 44"
        );
        assert!(
            (8..=38).contains(&defending),
            "{name} is beaten in {defending} of 44"
        );
    }
}

/// One line of the report: wins in a hundred at chapters 1, 3 and 6, and the
/// rounds a fight took.
fn line(avatar: u8, weather: &[Weather], policy: Policy, roads: u64) -> (String, f64) {
    let (mut rounds, mut fights) = (0u32, 0u32);
    let rates: Vec<u32> = [1u8, 3, 6]
        .iter()
        .map(|chapter| {
            let won = (0..roads)
                .filter(|seed| {
                    let run = Run::journey(
                        kit(avatar),
                        *chapter,
                        sky(weather),
                        seed * 7919 + u64::from(avatar),
                    );
                    let told = travel(run, policy);
                    rounds += u32::from(told.rounds);
                    fights += u32::from(told.fights) + u32::from(!told.won);
                    told.won
                })
                .count();
            u32::try_from(won * 100 / usize::try_from(roads).unwrap()).unwrap()
        })
        .collect();
    (
        format!("{:>3}/{:>3}/{:>3}", rates[0], rates[1], rates[2]),
        f64::from(rounds) / f64::from(fights.max(1)),
    )
}

/// The numbers behind the balance report. Not run with the suite:
/// `ARCANA_ROADS=200 cargo test arcana::road::tests::balance -- --ignored --nocapture`.
/// `ARCANA_PART=core` prints the first table only.
#[test]
#[ignore = "a report, not a check"]
fn balance() {
    let size: u64 = std::env::var("ARCANA_ROADS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(200);
    let part = std::env::var("ARCANA_PART").unwrap_or_default();
    if part == "duels" {
        return duels();
    }
    let names = super::super::roster::AVATARS.map(|a| a.name);
    println!(
        "\nAdventures won in a hundred at chapters 1 / 3 / 6, neutral sky, and rounds a fight."
    );
    println!(
        "{:<18} {:>12} {:>6} {:>12} {:>6}",
        "", "adaptive", "rounds", "careful", "rounds"
    );
    let only: Vec<u8> = std::env::var("ARCANA_ONLY")
        .unwrap_or_default()
        .split(',')
        .filter_map(|n| n.parse().ok())
        .collect();
    for avatar in (0..AVATARS).filter(|a| only.is_empty() || only.contains(a)) {
        let (adaptive, a) = line(avatar, NEUTRAL, Policy::Adaptive, size);
        let (planner, p) = line(avatar, NEUTRAL, Policy::Planner, (size / 3).max(10));
        println!(
            "{:<18} {:>12} {:>6.1} {:>12} {:>6.1}",
            names[usize::from(avatar)],
            adaptive,
            a,
            planner,
            p
        );
    }
    if part == "core" {
        return;
    }
    println!("\nBy sky (adaptive), and the two simple policies under a neutral sky.");
    println!(
        "{:<18} {:>12} {:>12} {:>12} {:>12} {:>12}",
        "", "kind", "mixed", "harsh", "aggressive", "defensive"
    );
    let mut lowest = (100, "");
    for avatar in 0..AVATARS {
        let name = names[usize::from(avatar)];
        let harsh: Vec<u32> = [1, 3, 6]
            .iter()
            .map(|chapter| {
                HARSH
                    .iter()
                    .map(|weather| {
                        rate(
                            avatar,
                            *chapter,
                            weather,
                            Policy::Adaptive,
                            (size / 4).max(10),
                        )
                    })
                    .sum::<u32>()
                    / 6
            })
            .collect();
        if harsh[0] < lowest.0 {
            lowest = (harsh[0], name);
        }
        println!(
            "{:<18} {:>12} {:>12} {:>12} {:>12} {:>12}",
            name,
            line(avatar, KIND, Policy::Adaptive, size).0,
            line(avatar, MIXED, Policy::Adaptive, size).0,
            format!("{:>3}/{:>3}/{:>3}", harsh[0], harsh[1], harsh[2]),
            line(avatar, NEUTRAL, Policy::Aggressive, size).0,
            line(avatar, NEUTRAL, Policy::Defensive, size).0,
        );
    }
    println!(
        "Lowest under two hard conditions, chapter 1: {} ({}).",
        lowest.1, lowest.0
    );

    duels();
}

/// The duel table of the report: who beats whom, each character with its own
/// plan and its own duel HP.
fn duels() {
    let roster = &super::super::roster::AVATARS;
    let won = |mine: u8, theirs: u8, policy: Policy| {
        let (me, them) = (&roster[usize::from(mine)], &roster[usize::from(theirs)]);
        duel_from(
            mine,
            me.challenge_hp,
            theirs,
            &them.plan,
            them.duel_hp,
            policy,
        )
    };
    println!(
        "\nDuels. Defending: challengers of 22 who beat it, adaptive/careful. Challenging: characters of 22 it beats."
    );
    for avatar in 0..AVATARS {
        let count = |policy: Policy, defending: bool| {
            (0..AVATARS)
                .filter(|other| {
                    if defending {
                        won(*other, avatar, policy)
                    } else {
                        won(avatar, *other, policy)
                    }
                })
                .count()
        };
        println!(
            "{:<18} {:>3} HP   defending {:>2}/{:>2}   {:>3} HP   challenging {:>2}/{:>2}",
            roster[usize::from(avatar)].name,
            roster[usize::from(avatar)].duel_hp,
            count(Policy::Adaptive, true),
            count(Policy::Planner, true),
            roster[usize::from(avatar)].challenge_hp,
            count(Policy::Adaptive, false),
            count(Policy::Planner, false),
        );
    }
}

/// Whether the challenger wins a duel against `theirs` playing `plan` with
/// `their_hp` HP.
fn duel_won(mine: u8, theirs: u8, plan: &[u8], their_hp: i16, policy: Policy) -> bool {
    duel_from(mine, rules::HP, theirs, plan, their_hp, policy)
}
fn duel_from(mine: u8, hp: i16, theirs: u8, plan: &[u8], their_hp: i16, policy: Policy) -> bool {
    let me = kit(mine);
    let mut f = Fight::duel(&me, hp, kit(theirs), their_hp, plan.to_vec());
    let mut out = Vec::new();
    while f.over.is_none() {
        let turn = choose_turn(policy, &f, &me);
        let round = f.round;
        for card in TURNS[turn].1 {
            if f.over.is_none() && f.round == round {
                let _ = f.play(&me, *card, &mut out);
            }
        }
        if f.over.is_none() && f.round == round {
            let _ = f.pass(&me, &mut out);
        }
        out.clear();
    }
    f.over == Some(true)
}

/// The search behind each character's duel plan and duel HP: for each HP
/// on a grid, the plan of the thousand that the fewest challengers beat.
/// `cargo test arcana::road::tests::plans -- --ignored --nocapture`.
#[test]
#[ignore = "a search, not a check"]
fn plans() {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let grid: Vec<i16> = (7..=19).map(|n| n * 4).collect();
    let jobs: Vec<(u8, i16)> = (0..AVATARS)
        .flat_map(|theirs| grid.iter().map(move |hp| (theirs, *hp)))
        .collect();
    let next = AtomicUsize::new(0);
    let found = Mutex::new(Vec::new());
    let beaten = |theirs: u8, plan: [u8; 3], hp: i16, policy: Policy| {
        (0..AVATARS)
            .filter(|mine| duel_won(*mine, theirs, &plan, hp, policy))
            .count()
    };
    std::thread::scope(|scope| {
        let hands = std::thread::available_parallelism().map_or(4, usize::from);
        for _ in 0..hands {
            scope.spawn(|| {
                loop {
                    let Some((theirs, hp)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        break;
                    };
                    let mut best = (usize::MAX, [0u8; 3]);
                    for plan in 0..1000u16 {
                        let plan = [plan / 100, plan / 10 % 10, plan % 10].map(|n| n as u8);
                        let lost = beaten(*theirs, plan, *hp, Policy::Adaptive);
                        if lost < best.0 {
                            best = (lost, plan);
                        }
                    }
                    let careful = beaten(*theirs, best.1, *hp, Policy::Planner);
                    found
                        .lock()
                        .unwrap()
                        .push((*theirs, *hp, best.1, best.0, careful));
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap();
    found.sort_unstable();
    println!("\nBest plan by HP: challengers of 22 who win, adaptive/careful.");
    for theirs in 0..AVATARS {
        println!("{}", super::super::roster::of(theirs).name);
        for (_, hp, plan, adaptive, careful) in found.iter().filter(|row| row.0 == theirs) {
            println!("  {hp:>3} {plan:?} {adaptive:>2}/{careful:>2}");
        }
    }
}

/// The search behind each character's HP as a challenger: how many of the 22
/// it beats, adaptive/careful, at each HP on a grid.
#[test]
#[ignore = "a search, not a check"]
fn challengers() {
    let roster = &super::super::roster::AVATARS;
    println!(
        "\nCharacters of 22 a challenger beats, adaptive+careful of 44, by its own HP from 24 in steps of 4."
    );
    for mine in 0..AVATARS {
        let row: Vec<String> = (6..=15)
            .map(|n| {
                let hp = n * 4;
                let won = |policy: Policy| {
                    (0..AVATARS)
                        .filter(|theirs| {
                            let them = &roster[usize::from(*theirs)];
                            duel_from(mine, hp, *theirs, &them.plan, them.duel_hp, policy)
                        })
                        .count()
                };
                format!("{:>2}", won(Policy::Adaptive) + won(Policy::Planner))
            })
            .collect();
        println!("{:<18} {}", roster[usize::from(mine)].name, row.join(" "));
    }
}

/// Representative full-road samples, not a claim of exhaustive human balance.
#[test]
#[ignore]
fn composed_transit_balance() {
    let source = |planet, point, kind| super::super::sky::Transit {
        aspect: Aspect {
            planet,
            point,
            kind,
            orb: 42,
            applying: true,
        },
    };
    let skies = [
        vec![],
        vec![source(5, 0, 3), source(6, 6, 3), source(3, 3, 1)],
        vec![source(4, 1, 2), source(8, 2, 2), source(6, 6, 3)],
        vec![source(6, 4, 4), source(9, 1, 2), source(5, 3, 3)],
        vec![source(0, 4, 4), source(4, 3, 2), source(1, 0, 3)],
        vec![source(7, 8, 4), source(5, 6, 2), source(9, 9, 0)],
    ];
    let builds = [
        vec![],
        vec![Charm::LanternShard, Charm::RootStone, Charm::EmberThread],
        vec![Charm::SplitSeal, Charm::MemoryVessel, Charm::QuietMirror],
    ];
    let max_level_xp: u32 = (1..30).map(|at| 100 + 25 * (at - 1)).sum();
    for build in &builds {
        assert_eq!(
            super::super::progression::validate(max_level_xp, build),
            Ok(())
        );
    }
    let selected_chapter: Option<u8> = std::env::var("ARCANA_CHAPTER")
        .ok()
        .and_then(|v| v.parse().ok());
    let (mut all_upgrades, mut all_evolutions) = (0, 0);
    for chapter in 1..=CHAPTERS {
        if selected_chapter.is_some_and(|selected| selected != chapter) {
            continue;
        }
        let (mut rounds, mut fights) = (0u64, 0u64);
        let mut attempts = 0;
        let mut wins = 0;
        let mut zeros = Vec::new();
        let mut starter_zeros = Vec::new();
        let mut starter_wins = 0;
        let mut starter_attempts = 0;
        for avatar in 0..AVATARS {
            for (sky_index, effects) in skies.iter().enumerate() {
                let mut cell_wins = 0;
                let mut starter_cell_wins = 0;
                for build in &builds {
                    for seed in 0..9 {
                        let mut k = kit(avatar);
                        k.charms = build.clone();
                        let mut snapshot = sky(NEUTRAL);
                        snapshot.transit_revision = 1;
                        snapshot.transits = effects.clone();
                        let mut run =
                            Run::journey(k, chapter, snapshot, seed * 7919 + u64::from(avatar));
                        run.choose((seed % 3) as u8).unwrap();
                        let result = travel(run, Policy::Automatic);
                        rounds += u64::from(result.rounds);
                        fights += u64::from(result.fights);
                        all_upgrades += result.upgrades;
                        all_evolutions += result.evolutions;
                        cell_wins += usize::from(result.won);
                        if build.is_empty() {
                            starter_cell_wins += usize::from(result.won);
                            starter_wins += usize::from(result.won);
                            starter_attempts += 1;
                        }
                        attempts += 1;
                    }
                }
                if cell_wins == 0 {
                    zeros.push(format!(
                        "{} sky{sky_index}",
                        super::super::roster::of(avatar).name
                    ));
                }
                if starter_cell_wins == 0 {
                    starter_zeros.push(format!(
                        "{} sky{sky_index}",
                        super::super::roster::of(avatar).name
                    ));
                }
                wins += cell_wins;
            }
        }
        println!(
            "Composed chapter{chapter}: {wins}/{attempts} wins ({:.1}%), zero avatar/sky cells: {:?}",
            wins as f64 * 100. / attempts as f64,
            zeros
        );
        println!(
            "Starter only chapter{chapter}: {starter_wins}/{starter_attempts} wins ({:.1}%), zero avatar/sky cells: {:?}",
            starter_wins as f64 * 100. / starter_attempts as f64,
            starter_zeros
        );
        println!(
            "Average completed fight rounds chapter{chapter}: {:.2}",
            rounds as f64 / fights.max(1) as f64
        );
        assert!(
            zeros.is_empty(),
            "every locked hero/sky has a winning legal build in chapter {chapter}"
        );
        if chapter == 1 {
            assert!(
                starter_zeros.is_empty(),
                "no starter hero relies on locked keepsakes to win across nine seeds and three paths"
            );
        }
    }
    println!(
        "Actual Forge decisions in report: {all_upgrades} upgrades, {all_evolutions} evolutions"
    );
    assert!(all_upgrades > 0 && all_evolutions > 0);
}

fn at_new_event(stage: Stage, node: Node, seed: u64) -> Run {
    // These event fixtures deliberately cover the deployed revision-three saves.
    let mut run = journey_revision(rules::CHARIOT, 7, sky(NEUTRAL), seed, 3);
    run.road_variant = 0;
    run.step = run.road().iter().position(|at| *at == node).unwrap() as u8;
    run.stage = stage;
    run
}

#[test]
fn revision_two_roundtrips_keep_twelve_places_cast_and_future_pools() {
    let mut run = journey_revision(rules::MOON, 6, sky(MIXED), 42, 2);
    assert_eq!(run.road(), JOURNEY_EXTENDED);
    assert_eq!(run.places().len(), 12);
    let mut value = serde_json::to_value(&run).unwrap();
    for key in ["road_variant", "story_helped", "event_told"] {
        value.as_object_mut().unwrap().remove(key);
    }
    let mut restored: Run = serde_json::from_value(value).unwrap();
    let mut offers = 0;
    while run.outcome.is_none() {
        assert_eq!(run, restored);
        assert!(
            run.cast
                .foes
                .iter()
                .all(|id| foes::COMMON_EXTENDED.contains(&usize::from(*id)))
        );
        if matches!(run.stage, Stage::Offer(_)) {
            offers += 1;
        }
        let advance = |run: &mut Run| {
            if let Stage::Fight(fight) = &mut run.stage {
                fight.foe.hp = 1;
                run.play(Some(Card::Strike)).unwrap();
            } else {
                run.choose(0).unwrap();
            }
        };
        advance(&mut run);
        restored = rmp_serde::from_slice(&rmp_serde::to_vec_named(&restored).unwrap()).unwrap();
        advance(&mut restored);
    }
    assert_eq!(run, restored);
    assert_eq!(offers, 3);
    assert_eq!(run.xp, 110);
    assert!(run.kit.upgrades.is_empty() && run.kit.evolutions.is_empty());
}

#[test]
fn all_three_saved_roads_have_five_gifts_a_forge_and_unique_reward_nodes() {
    let mut variants = std::collections::BTreeSet::new();
    for seed in 0..30 {
        let generated = journey_revision(rules::CHARIOT, 1, sky(NEUTRAL), seed, 3);
        variants.insert(generated.road_variant);
    }
    assert_eq!(variants.len(), 3);
    for variant in variants {
        for elite in [false, true] {
            let mut run = journey_revision(rules::CHARIOT, 13, sky(NEUTRAL), 42, 3);
            run.road_variant = variant;
            let mut restored = run.clone();
            let mut offers = 0;
            let mut forges = 0;
            let mut rewards = Vec::new();
            let shape = run.road().to_vec();
            assert_eq!(run.places().len(), 18);
            while run.outcome.is_none() {
                assert_eq!(run, restored);
                assert_eq!(run.road(), shape);
                if matches!(run.stage, Stage::Offer(_)) {
                    offers += 1;
                }
                if matches!(run.stage, Stage::Forge) {
                    forges += 1;
                }
                let advance = |run: &mut Run| {
                    if let Stage::Fight(fight) = &mut run.stage {
                        fight.foe.hp = 1;
                        run.play(Some(Card::Strike)).unwrap()
                    } else {
                        let choice = if matches!(run.stage, Stage::Route) {
                            u8::from(!elite)
                        } else {
                            run.encounter().map_or(0, |event| {
                                event.choices.iter().position(|c| c.enabled).unwrap() as u8
                            })
                        };
                        run.choose(choice).unwrap()
                    }
                };
                let step = advance(&mut run);
                rewards.extend(step.rewards);
                restored =
                    rmp_serde::from_slice(&rmp_serde::to_vec_named(&restored).unwrap()).unwrap();
                advance(&mut restored);
            }
            assert_eq!(run, restored);
            assert_eq!((offers, forges, run.won), (5, 1, 4));
            assert_eq!(run.xp, if elite { 110 } else { 100 });
            assert_eq!(rewards.len(), 5);
            assert_eq!(
                rewards
                    .iter()
                    .map(|r| r.node)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                5
            );
            assert!(run.places().iter().all(|p| p.1));
            let ended = run.clone();
            assert_eq!(run.choose(0).unwrap_err(), Refused::Over);
            assert_eq!(run.autoplay().unwrap_err(), Refused::Over);
            assert_eq!(run, ended);
        }
    }
}

#[test]
fn realms_use_separate_enemy_pools_and_bosses_with_visible_phase_windows() {
    for chapter in 1..=CHAPTERS {
        let run = Run::journey(kit(0), chapter, sky(NEUTRAL), 42);
        let r = realm(chapter);
        assert!((r.first..=r.last).contains(&chapter));
        let (pool, elite, guardian): (&[usize], &[usize], &[usize]) = match chapter {
            1..=6 => (
                &foes::COMMON_EXTENDED,
                &foes::ELITES,
                &foes::GUARDIANS_EXTENDED,
            ),
            7..=12 => (
                &foes::VAULT_COMMON,
                &[foes::VAULT_TREASURER],
                &[foes::SCALES_OF_WORTH],
            ),
            _ => (
                &foes::WHISPER_COMMON,
                &[foes::WORD_EATER],
                &[foes::UNSPOKEN_NAME],
            ),
        };
        assert!(
            run.cast
                .foes
                .iter()
                .all(|id| pool.contains(&usize::from(*id)))
        );
        assert!(elite.contains(&usize::from(run.cast.elite)));
        assert!(guardian.contains(&usize::from(run.cast.guardian)));
        let opening = run.opening(usize::from(run.cast.guardian));
        assert!(opening.foe.hp <= 96, "bounded chapter scaling");
    }
    for id in [
        foes::VAULT_TREASURER,
        foes::SCALES_OF_WORTH,
        foes::WORD_EATER,
        foes::UNSPOKEN_NAME,
    ] {
        let mut foe = Foe::new(id, 100, 0);
        let before = foe.intent(0, false, false);
        foe.hp = foe.max_hp / 2;
        assert_eq!(
            foe.intent(0, false, false),
            before,
            "a shown intent is never swapped mid-turn"
        );
        foe.advance();
        assert!(foe.turned);
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(foe.intent(0, false, false));
            foe.advance();
        }
        assert!(seen.iter().any(|i| i.category() == foes::Category::Rest));
        assert!(seen.iter().any(|i| i.hit > 0));
    }
    assert_eq!(
        &foes::SORTS[0..16].iter().map(|s| s.id).collect::<Vec<_>>(),
        &[
            "echo",
            "moth",
            "hound",
            "knight",
            "doubt",
            "wisp",
            "sentinel",
            "twin",
            "ram",
            "mask",
            "shade",
            "rival",
            "warden",
            "cinder-moth",
            "bellkeeper",
            "tidebound"
        ]
    );
}

#[test]
fn chance_odds_are_exact_and_invalid_choices_or_reload_never_redraw() {
    let mut wins = 0;
    for seed in 0..100 {
        let mut run = at_new_event(Stage::Chance, Node::Chance, seed);
        let before = run.clone();
        let preview = run.encounter().unwrap();
        assert_eq!(
            preview.choices[0].odds,
            Some(Odds {
                numerator: 3,
                denominator: 4
            })
        );
        assert_eq!(run, before, "preview does not draw");
        assert_eq!(run.choose(2).unwrap_err(), Refused::NoSuchChoice);
        assert_eq!(run, before, "rejected choice does not consume randomness");
        let mut predicted = run.dice;
        let win = predicted.roll() % 4 < 3;
        let mut restored: Run =
            rmp_serde::from_slice(&rmp_serde::to_vec_named(&run).unwrap()).unwrap();
        run.choose(0).unwrap();
        restored.choose(0).unwrap();
        assert_eq!(run, restored);
        assert_eq!(run.dice, predicted);
        assert_eq!(run.max_hp, before.max_hp + if win { 4 } else { 0 });
        assert!(
            run.event_told
                .as_ref()
                .unwrap()
                .text
                .contains(if win { "star" } else { "thorn" })
        );
        assert!(matches!(run.stage, Stage::Fight(_)));
        let resolved = run.clone();
        assert_eq!(run.choose(0).unwrap_err(), Refused::NotNow);
        assert_eq!(run, resolved);
        wins += usize::from(win);
    }
    assert!(wins > 0 && wins < 100, "both documented outcomes exist");
    let mut safe = at_new_event(Stage::Chance, Node::Chance, 8);
    let dice = safe.dice;
    safe.choose(1).unwrap();
    assert_eq!(safe.dice, dice);
    let Stage::Fight(fight) = &safe.stage else {
        panic!()
    };
    assert_eq!(fight.prepared, 2);
}

#[test]
fn bargain_costs_and_chained_story_choices_are_saved_and_bounded() {
    let mut run = at_new_event(Stage::Bargain, Node::Bargain, 42);
    run.kit.charms.push(Charm::WarmCoal);
    let before = run.clone();
    let event = run.encounter().unwrap();
    assert!(event.choices[0].text.contains("4 current HP and 4 Max HP"));
    assert!(event.choices[0].text.contains("Warm Coal"));
    assert!(event.choices[0].text.contains("2 extra Grace instead of 1"));
    assert!(
        !event.choices[0]
            .text
            .contains("start each fight with 1 more Grace")
    );
    assert_eq!(run, before, "preview never adds the advertised upgrade");
    run.choose(0).unwrap();
    assert_eq!((run.hp, run.max_hp), (before.hp - 4, before.max_hp - 4));
    assert_eq!(run.kit.charms, before.kit.charms);
    assert_eq!(run.kit.upgrades, [Charm::WarmCoal]);
    assert_eq!((run.boons.block, run.boons.prepared), (8, 4));
    for (hp, max_hp) in [(4, 40), (10, 12)] {
        let mut denied = before.clone();
        denied.hp = hp;
        denied.max_hp = max_hp;
        let unchanged = denied.clone();
        assert!(!denied.encounter().unwrap().choices[0].enabled);
        assert_eq!(denied.choose(0).unwrap_err(), Refused::NoSuchChoice);
        assert_eq!(denied, unchanged);
        denied.choose(1).unwrap();
        assert_eq!((denied.hp, denied.max_hp), (hp, max_hp));
    }
    let mut helped = at_new_event(Stage::Echo(false), Node::Echo(false), 42);
    helped.hp = 20;
    helped.choose(0).unwrap();
    assert!(helped.story_helped);
    assert_eq!(helped.hp, 17);
    helped = rmp_serde::from_slice(&rmp_serde::to_vec_named(&helped).unwrap()).unwrap();
    helped.step = helped
        .road()
        .iter()
        .position(|n| *n == Node::Echo(true))
        .unwrap() as u8;
    helped.arrive();
    helped.choose(1).unwrap();
    assert_eq!(helped.boons.prepared, 4);
    let mut poor = at_new_event(Stage::Echo(false), Node::Echo(false), 42);
    poor.hp = 3;
    let unchanged = poor.clone();
    assert_eq!(poor.choose(0).unwrap_err(), Refused::NoSuchChoice);
    assert_eq!(poor, unchanged);
}

#[test]
fn forge_resolves_once_or_can_be_left_without_changing_the_build() {
    let mut run = at_new_event(Stage::Forge, Node::Forge, 42);
    run.kit.charms = vec![Charm::Iron, Charm::Mirror];
    let original = run.clone();
    assert_eq!(run.choose(255).unwrap_err(), Refused::NoSuchChoice);
    assert_eq!(run, original);
    run.choose(0).unwrap();
    assert_eq!(run.kit.upgrades, [Charm::Iron]);
    assert_eq!(run.kit.charms, original.kit.charms);
    assert_eq!(run.stage, Stage::Route);
    let mut leaving = original.clone();
    let count = super::super::gifts::choices(&leaving.kit).len();
    leaving.choose(count as u8).unwrap();
    assert_eq!(leaving.kit, original.kit);
    let restored: Run = rmp_serde::from_slice(&rmp_serde::to_vec_named(&run).unwrap()).unwrap();
    assert_eq!(restored, run);
}

#[test]
fn all_new_realms_are_reachable_with_automatic_turns_for_every_locked_avatar() {
    for chapter in [7, 12, 13, 18] {
        for avatar in 0..AVATARS {
            let wins = (0..8)
                .filter(|seed| {
                    travel(
                        Run::journey(kit(avatar), chapter, sky(NEUTRAL), *seed),
                        Policy::Automatic,
                    )
                    .won
                })
                .count();
            assert!(wins > 0, "avatar {avatar} is blocked in chapter {chapter}");
        }
    }
}

#[test]
fn journey_forge_power_cannot_leak_into_daily_gates_or_either_duelist() {
    let mut powered = kit(rules::CHARIOT);
    powered.charms = vec![Charm::SplitSeal, Charm::PrismPin];
    powered.upgrades = powered.charms.clone();
    powered.evolutions = vec![super::super::gifts::RECIPES[0].evolution];
    let gate = Run::gate(powered.clone(), sky(NEUTRAL), 740000);
    assert!(
        gate.kit.charms.is_empty()
            && gate.kit.upgrades.is_empty()
            && gate.kit.evolutions.is_empty()
    );
    let rival = Opponent {
        id: "friend".into(),
        name: "Friend".into(),
        avatar: rules::CHARIOT,
        level: 1,
    };
    let plain = Run::duel(kit(rules::CHARIOT), kit(rules::CHARIOT), rival.clone());
    let duel = Run::duel(powered.clone(), powered, rival);
    assert_eq!(duel, plain);
}

#[test]
fn quick_roads_keep_all_gifts_before_the_final_forge_and_pay_the_same_total() {
    for variant in 0..3 {
        for elite in [false, true] {
            let mut run = Run::journey(kit(rules::CHARIOT), 13, sky(NEUTRAL), 42);
            run.road_variant = variant;
            let road = run.road().to_vec();
            let fights: Vec<_> = road
                .iter()
                .enumerate()
                .filter_map(|(i, n)| {
                    matches!(n, Node::Battle(_) | Node::Third | Node::Guardian).then_some(i + 1)
                })
                .collect();
            assert_eq!(fights, [3, 6, 9, 12, 15, 18]);
            assert_eq!(road.iter().filter(|n| **n == Node::Offer).count(), 5);
            assert_eq!(road.iter().filter(|n| **n == Node::Forge).count(), 2);
            assert_eq!(road[1], Node::Offer);
            let forge = road.iter().rposition(|n| *n == Node::Forge).unwrap();
            assert!(road.iter().rposition(|n| *n == Node::Offer).unwrap() < forge);
            assert!(
                !road[forge + 1..]
                    .iter()
                    .any(|n| matches!(n, Node::Offer | Node::Bargain | Node::Spoils))
            );
            let mut rewards = Vec::new();
            while run.outcome.is_none() {
                let mut copy: Run =
                    rmp_serde::from_slice(&rmp_serde::to_vec_named(&run).unwrap()).unwrap();
                assert_eq!(copy, run);
                let advance = |r: &mut Run| {
                    if let Stage::Fight(f) = &mut r.stage {
                        f.foe.hp = 1;
                        r.play(Some(Card::Strike)).unwrap()
                    } else {
                        let choice = if r.stage == Stage::Route {
                            u8::from(!elite)
                        } else {
                            r.encounter().map_or(0, |event| {
                                event.choices.iter().position(|c| c.enabled).unwrap() as u8
                            })
                        };
                        r.choose(choice).unwrap()
                    }
                };
                rewards.extend(advance(&mut run).rewards);
                advance(&mut copy);
                assert_eq!(copy, run);
                assert_eq!(run.road(), road);
            }
            assert_eq!(run.won, 6);
            assert_eq!(run.xp, if elite { 110 } else { 100 });
            assert_eq!(rewards.len(), 7);
            assert_eq!(
                rewards
                    .iter()
                    .map(|r| r.node)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                7
            );
        }
    }
}

#[test]
fn saved_revision_three_keeps_its_enemy_health_and_all_future_forge_indices() {
    for variant in 0..3 {
        let mut old = journey_revision(rules::MAGICIAN, 7, sky(NEUTRAL), 42, 3);
        old.road_variant = variant;
        let old_shape = old.road().to_vec();
        assert_eq!(old_shape, JOURNEY_ROADS[usize::from(variant)]);
        old.choose(0).unwrap();
        let Stage::Fight(f) = &old.stage else {
            panic!("legacy opening battle")
        };
        let expected = Foe::new(f.foe.sort, 108, 1);
        assert_eq!(f.foe.max_hp, expected.max_hp);
        let restored: Run = rmp_serde::from_slice(&rmp_serde::to_vec_named(&old).unwrap()).unwrap();
        assert_eq!(restored, old);
        assert_eq!(restored.road(), old_shape);
        assert_eq!(restored.battle_xp(false), BATTLE_XP);
        assert_eq!(restored.battle_xp(true), ELITE_XP);
    }
}

#[test]
fn held_special_never_spends_signature_even_when_ground_fills_grace_midturn() {
    for avatar in 0..AVATARS {
        let mut run = Run::journey(kit(avatar), 1, sky(NEUTRAL), 42);
        run.choose(2).unwrap(); // Middle path gives Grace when Ground removes Pressure.
        run.choose(0).unwrap(); // Starter gift.
        let Stage::Fight(f) = &mut run.stage else {
            panic!()
        };
        f.foe.hp = 500;
        f.foe.max_hp = 500;
        f.hp = 200;
        f.max_hp = 200;
        f.grace = 2;
        f.pressure = 3;
        let plan = f.auto_turn_holding_special(&run.kit);
        assert!(!plan.contains(&Card::Signature), "avatar {avatar}");
        // Neptune testing natal Mercury forces Ground first and refunds its
        // Energy. Middle fills Grace during that same automatic turn, leaving
        // enough Energy for Signature: holding must still exclude it.
        let mut fogged = run.clone();
        fogged.kit.transits = vec![super::super::sky::Transit {
            aspect: Aspect {
                planet: 8,
                point: 2,
                kind: 2,
                orb: 42,
                applying: true,
            },
        }];
        let Stage::Fight(f) = &fogged.stage else {
            panic!()
        };
        assert_eq!(
            f.auto_turn_holding_special(&fogged.kit).first(),
            Some(&Card::Ground)
        );
        fogged.autoplay_holding_special().unwrap();
        let Stage::Fight(f) = &fogged.stage else {
            panic!()
        };
        assert_eq!(f.tally.signatures, 0, "avatar {avatar}");
        assert_eq!(f.grace, rules::GRACE_FULL);
        assert!(f.tally.grounds > 0);
        // Force the charge-building half of a partial turn through the real engine.
        run.play(Some(Card::Ground)).unwrap();
        let Stage::Fight(f) = &run.stage else {
            panic!()
        };
        assert_eq!(f.grace, rules::GRACE_FULL);
        assert_eq!(f.energy, 1);
        let before = f.tally.signatures;
        let encoded = rmp_serde::to_vec_named(&run).unwrap();
        let mut copy: Run = rmp_serde::from_slice(&encoded).unwrap();
        let held = run.autoplay_holding_special().unwrap();
        let retried = copy.autoplay_holding_special().unwrap();
        assert_eq!(copy, run);
        assert_eq!(held.events, retried.events);
        let Stage::Fight(f) = &run.stage else {
            panic!()
        };
        assert_eq!(f.tally.signatures, before);
        assert_eq!(f.grace, rules::GRACE_FULL);
        // Explicit charged input remains the same authoritative card action.
        run.play(Some(Card::Signature)).unwrap();
        let Stage::Fight(f) = &run.stage else {
            panic!()
        };
        assert_eq!(f.tally.signatures, before + 1);
        let round = f.round;
        run.autoplay_holding_special().unwrap();
        let Stage::Fight(f) = &run.stage else {
            panic!()
        };
        assert_eq!(f.round, round + 1);
        assert_eq!(f.tally.signatures, before + 1);
    }
    let mut training = Run::training(rules::MAGICIAN);
    let before = training.clone();
    assert_eq!(
        training.autoplay_holding_special().unwrap_err(),
        Refused::NotNow
    );
    assert_eq!(training, before);
    let mut choosing = Run::journey(kit(0), 1, sky(NEUTRAL), 4);
    let before = choosing.clone();
    assert_eq!(
        choosing.autoplay_holding_special().unwrap_err(),
        Refused::NotNow
    );
    assert_eq!(choosing, before);
}

/// Paired deterministic report: identical heroes, birth-sky snapshots, paths
/// and seeds; only road content/balance revision changes.
#[test]
#[ignore = "paired production-combat balance report"]
fn quick_road_balance() {
    use super::super::sky::Transit;
    let t = |planet, point, kind| Transit {
        aspect: Aspect {
            planet,
            point,
            kind,
            orb: 42,
            applying: true,
        },
    };
    let skies = [
        vec![],
        vec![t(5, 0, 3), t(6, 6, 3), t(3, 3, 1)],
        vec![t(4, 1, 2), t(8, 2, 2), t(6, 4, 4)],
    ];
    let roads: u64 = std::env::var("ARCANA_ROADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(9);
    for chapter in [1, 7, 13, 18] {
        for (revision, hold) in [(3, false), (4, false), (4, true)] {
            let mut total_wins = 0;
            let mut total_rounds = 0u64;
            let mut won_rounds = 0u64;
            let mut total_lost = 0u64;
            let mut total_fights = 0u64;
            let mut total_attempts = 0;
            let mut min_wins = usize::MAX;
            for avatar in 0..AVATARS {
                let mut hero_wins = 0;
                for effects in &skies {
                    for seed in 0..roads {
                        let mut snapshot = sky(NEUTRAL);
                        snapshot.transit_revision = 1;
                        snapshot.transits = effects.clone();
                        // Both use the current real transit constructor; explicitly
                        // select content before casting so route RNG stays paired.
                        let mut k = kit(avatar);
                        k.transits = snapshot.transits.clone();
                        let mut run = Run::new(Kind::Journey, k, seed * 7919 + u64::from(avatar));
                        run.content_revision = revision;
                        run.chapter = chapter;
                        run.sky = Some(snapshot);
                        run.cast();
                        run.arrive();
                        run.choose((seed % 3) as u8).unwrap();
                        let result = travel_with_special(run, Policy::Automatic, hold);
                        total_lost += u64::from(result.lost);
                        hero_wins += usize::from(result.won);
                        total_rounds += u64::from(result.rounds);
                        total_fights += u64::from(result.fights) + u64::from(!result.won);
                        if result.won {
                            won_rounds += u64::from(result.rounds);
                        }
                        total_attempts += 1;
                    }
                }
                min_wins = min_wins.min(hero_wins);
                total_wins += hero_wins;
            }
            println!(
                "chapter={chapter} revision={revision} held={hold}: wins={total_wins}/{total_attempts} ({:.1}%), min hero wins={min_wins}/{}, rounds/attempt={:.2}, rounds/cleared run={:.2}, HP lost/attempt={:.2}, rounds/fight={:.2}",
                100.0 * total_wins as f64 / total_attempts as f64,
                roads * skies.len() as u64,
                total_rounds as f64 / total_attempts as f64,
                won_rounds as f64 / total_wins.max(1) as f64,
                total_lost as f64 / total_attempts as f64,
                total_rounds as f64 / total_fights.max(1) as f64
            );
            assert!(
                min_wins > 0,
                "no locked hero may have zero clears in this sample"
            );
        }
    }
}

fn living_sky(challenging: bool) -> Sky {
    use super::super::sky::{Lunar, Transit};
    let mut snapshot = sky(NEUTRAL);
    snapshot.transit_revision = 1;
    snapshot.lunar = Some(Lunar {
        phase: "Full Moon".into(),
        angle_hundredths: 18000,
        illumination: 100,
        at: snapshot.at,
    });
    let identities = if challenging {
        [(1, 1, 2), (4, 1, 2), (6, 6, 3)]
    } else {
        [(1, 4, 3), (5, 0, 3), (6, 6, 3)]
    };
    snapshot.transits = identities
        .into_iter()
        .map(|(planet, point, kind)| Transit {
            aspect: Aspect {
                planet,
                point,
                kind,
                orb: 42,
                applying: true,
            },
        })
        .collect();
    snapshot
}

#[test]
fn living_roads_opt_in_preserve_legacy_schedule_and_keep_terminal_trial_until_continue() {
    for variant in 0..3 {
        let old = &JOURNEY_QUICK[variant];
        let new = &JOURNEY_LIVING[variant];
        assert_eq!(
            new.iter()
                .copied()
                .filter(|n| *n != Node::Trial)
                .collect::<Vec<_>>(),
            old
        );
        assert_eq!(new[9], Node::Trial);
    }
    let old = Run::journey(kit(rules::MAGICIAN), 1, sky(NEUTRAL), 31);
    assert_eq!(old.content_revision, 4);
    assert!(old.kit.companion.is_none());
    let mut serialized = serde_json::to_value(&old).unwrap();
    serialized.as_object_mut().unwrap().remove("sky_bonus_xp");
    serialized["kit"]
        .as_object_mut()
        .unwrap()
        .remove("equipment");
    serialized["kit"]
        .as_object_mut()
        .unwrap()
        .remove("companion");
    serialized["sky"].as_object_mut().unwrap().remove("lunar");
    let restored: Run = serde_json::from_value(serialized).unwrap();
    assert_eq!(restored, old);
    assert_eq!(restored.places(), old.places());
    let mut run = Run::living_journey(kit(rules::MAGICIAN), 1, living_sky(true), 31);
    run.road_variant = 0;
    run.step = 9;
    run.arrive();
    assert_eq!(run.sky_bonus_xp, 8);
    for choice in [1, 1, 2] {
        assert!(run.choose(choice).unwrap().rewards.is_empty());
    }
    let result = run.choose(2).unwrap();
    assert_eq!(result.rewards.iter().map(|r| r.xp).sum::<u32>(), 12);
    assert_eq!(result.unlock, Some(Equipment::MercyVessel));
    assert_eq!(run.step, 9);
    let Stage::Trial(ref board) = run.stage else {
        panic!("terminal board vanished")
    };
    assert!(board.won());
    assert_eq!(
        board
            .choices()
            .iter()
            .filter(|c| c.enabled)
            .map(|c| c.choice)
            .collect::<Vec<_>>(),
        [3]
    );
    let saved = rmp_serde::to_vec_named(&run).unwrap();
    let mut run: Run = rmp_serde::from_slice(&saved).unwrap();
    let before = run.clone();
    assert!(run.choose(2).is_err());
    assert_eq!(run, before);
    let continued = run.choose(3).unwrap();
    assert_eq!(run.step, 10);
    assert!(continued.rewards.is_empty());
    assert!(continued.unlock.is_none());
    assert_eq!(run.xp, 12);
}

#[test]
fn living_tactical_turn_is_atomic_one_round_and_special_requires_full_charge() {
    use super::super::equipment::{Equipment, Loadout, Tactic};
    let mut k = kit(rules::MAGICIAN);
    k.equipment = Loadout {
        attack: Some(Equipment::EmberWand),
        defence: None,
    };
    let mut run = Run::living_journey(k, 1, living_sky(true), 23);
    run.step = 2;
    run.arrive();
    let Stage::Fight(f) = &mut run.stage else {
        panic!()
    };
    f.foe.hp = 200;
    f.foe.max_hp = 200;
    let before = run.clone();
    assert!(run.tactical_turn(Tactic::Signature).is_err());
    assert_eq!(run, before);
    let result = run.tactical_turn(Tactic::Fireball).unwrap();
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| e.what == rules::What::FoeActs)
            .count(),
        1
    );
    assert!(result.events.iter().any(|e| e.what == rules::What::Ability));
    let Stage::Fight(f) = &mut run.stage else {
        panic!()
    };
    assert_eq!(f.round, 2);
    f.grace = 3;
    let result = run.tactical_turn(Tactic::Signature).unwrap();
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| e.what == rules::What::Card && e.amount == Card::Signature as i16)
            .count(),
        1
    );
    let before = run.clone();
    assert!(run.tactical_turn(Tactic::Fireball).is_err());
    assert_eq!(run, before);
    let old = Run::journey(kit(rules::MAGICIAN), 1, sky(NEUTRAL), 23);
    let mut old = old.clone();
    assert!(old.tactical_turn(Tactic::Strike).is_err());
}

#[test]
fn living_contract_fixtures_use_real_server_serializers() {
    use super::super::{equipment::Loadout, view};
    let mut k = kit(rules::MAGICIAN);
    k.equipment = Loadout {
        attack: Some(Equipment::EmberWand),
        defence: Some(Equipment::MirrorAegis),
    };
    let mut run = Run::living_journey(k, 1, living_sky(true), 23);
    run.step = 2;
    run.arrive();
    let before = view::run(&run, "contract-run", 1);
    assert_eq!(before["controls"]["tacticalTurn"], true);
    assert_eq!(before["sky"]["lunar"]["angleHundredths"], 18000);
    assert_eq!(before["fight"]["tactics"].as_array().unwrap().len(), 6);
    let step = run.tactical_turn(Tactic::Fireball).unwrap();
    let act = serde_json::json!({"run":view::run(&run,"contract-run",2),"events":view::events(step.events),"earned":step.rewards.iter().map(|r|r.xp).sum::<u32>()});
    assert!(
        act["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| event["what"] == "companion")
    );
    run.step = 9;
    run.arrive();
    let trial = view::run(&run, "contract-run", 3);
    assert_eq!(trial["stage"], "echo");
    assert!(trial["trial"].is_object());
    if std::env::var_os("ARCANA_EXPORT_CONTRACT").is_some() {
        for (name, value) in [("run", before), ("act", act), ("trial", trial)] {
            std::fs::write(
                format!("/private/tmp/arcana-living-contract-{name}.json"),
                serde_json::to_vec_pretty(&value).unwrap(),
            )
            .unwrap();
        }
    }
}

/// One deliberate choice based on the visible one-turn result; remaining moves
/// use the production held-Special planner. This is a bounded test player, not
/// an assertion about human play or long-term retention.
fn living_tactical_choice(run: &Run) -> Tactic {
    let Stage::Fight(f) = &run.stage else {
        panic!()
    };
    let options = Tactic::BASIC.into_iter().chain(
        [run.kit.equipment.attack, run.kit.equipment.defence]
            .into_iter()
            .flatten()
            .map(Equipment::tactic),
    );
    let mut best = (i32::MIN, Tactic::Ground);
    for tactic in options {
        if f.tactic_reason(&run.kit, tactic).is_some() {
            continue;
        }
        let mut next = run.clone();
        next.tactical_turn(tactic).unwrap();
        let score = if next.outcome == Some(Outcome::Lost) {
            -1_000_000
        } else if next.step != run.step {
            1_000_000 + i32::from(next.hp) * 30
        } else if let Stage::Fight(f) = &next.stage {
            worth(f, &next.kit)
        } else {
            0
        };
        if score > best.0 {
            best = (score, tactic);
        }
    }
    best.1
}

fn travel_living(run: Run, policy: u8) -> (Told, u32, u32) {
    travel_stops(run, policy, |_| {})
}

fn travel_stops(
    mut run: Run,
    policy: u8,
    mut before_step: impl FnMut(&mut Run),
) -> (Told, u32, u32) {
    let mut moves = 0;
    let mut abilities = 0;
    let mut steadies = 0;
    while run.outcome.is_none() {
        moves += 1;
        assert!(moves < 400);
        before_step(&mut run);
        match run.stage.clone() {
            Stage::CampaignStory(_) => {
                run.choose(0).unwrap();
            }
            Stage::CampaignTrial(_) => {
                run.choose(3).unwrap();
            }
            Stage::Fight(_) => {
                let result = if policy > 0 {
                    let tactic = if policy == 2 {
                        Tactic::Strike
                    } else {
                        living_tactical_choice(&run)
                    };
                    steadies += u32::from(tactic == Tactic::Ground);
                    run.tactical_turn(tactic).unwrap()
                } else {
                    run.autoplay().unwrap()
                };
                abilities += result
                    .events
                    .iter()
                    .filter(|e| e.what == rules::What::Ability)
                    .count() as u32;
            }
            Stage::Offer(_) | Stage::Tale(_) | Stage::Forge => {
                run.choose(0).unwrap();
            }
            Stage::Fork(_) => {
                run.choose(u8::from(run.hp * 2 < run.max_hp)).unwrap();
            }
            Stage::Camp => {
                run.choose(u8::from(run.hp + 8 > run.max_hp)).unwrap();
            }
            Stage::Route => {
                run.choose(u8::from(run.hp * 10 < run.max_hp * 7)).unwrap();
            }
            Stage::Chance => {
                run.choose(1).unwrap();
            }
            Stage::Bargain => {
                run.choose(1).unwrap();
            }
            Stage::Sanctuary => {
                run.choose(u8::from(run.hp + 10 > run.max_hp)).unwrap();
            }
            Stage::Echo(false) => {
                run.choose(u8::from(run.hp <= 10)).unwrap();
            }
            Stage::Echo(true) => {
                run.choose(u8::from(run.hp + 8 > run.max_hp)).unwrap();
            }
            Stage::Trial(_) => {
                run.choose(3).unwrap();
            }
            Stage::Done => unreachable!(),
        }
    }
    (
        Told {
            won: run.outcome == Some(Outcome::Won),
            fights: run.won,
            rounds: run.totals.rounds,
            xp: run.xp,
            upgrades: run.kit.upgrades.len(),
            evolutions: run.kit.evolutions.len(),
            lost: u32::try_from(run.totals.lost).unwrap(),
        },
        abilities,
        steadies,
    )
}

#[test]
#[ignore = "all-avatar living-journey combat balance report"]
fn living_journey_balance() {
    use super::super::equipment::Loadout;
    let roads: u64 = std::env::var("ARCANA_ROADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    for chapter in [1, 7, 13, 18] {
        let xp = u32::from(chapter - 1) * 110;
        let level = super::super::view::level(xp).0;
        let earned = if chapter > 3 {
            vec![
                Equipment::FateSpindle as i16,
                Equipment::MercyVessel as i16,
                Equipment::BoundarySeal as i16,
            ]
        } else {
            vec![]
        };
        for challenging in [false, true] {
            for policy in [0, 1, 2] {
                let mut totals = [0u64; 8];
                let mut min_wins = usize::MAX;
                for avatar in 0..AVATARS {
                    let mut hero_wins = 0;
                    for seed in 0..roads {
                        let mut k = kit(avatar);
                        k.third = (level >= 3).then_some(if seed % 2 == 0 {
                            Third::Hp
                        } else {
                            Third::Strike
                        });
                        k.sixth = (level >= 6).then_some(if seed % 2 == 0 {
                            rules::Sixth::Guard
                        } else {
                            rules::Sixth::Ground
                        });
                        let attack = [
                            Equipment::EmberWand,
                            Equipment::MoonChalice,
                            Equipment::FateSpindle,
                        ][seed as usize % 3];
                        let defence = [
                            Equipment::MirrorAegis,
                            Equipment::MercyVessel,
                            Equipment::BoundarySeal,
                        ][seed as usize % 3];
                        k.equipment = Loadout {
                            attack: Some(if attack.open(xp, &earned) {
                                attack
                            } else {
                                Equipment::EmberWand
                            }),
                            defence: defence.open(xp, &earned).then_some(defence),
                        };
                        assert!(super::super::equipment::valid(k.equipment, xp, &earned));
                        let mut run = Run::living_journey(
                            k,
                            chapter,
                            living_sky(challenging),
                            seed * 7919 + u64::from(avatar),
                        );
                        run.choose((seed % 3) as u8).unwrap();
                        let (result, abilities, steadies) = travel_living(run, policy);
                        hero_wins += usize::from(result.won);
                        totals[0] += 1;
                        totals[1] += u64::from(result.won);
                        totals[2] += u64::from(result.rounds);
                        totals[3] += u64::from(result.fights) + u64::from(!result.won);
                        totals[4] += u64::from(result.lost);
                        totals[5] += u64::from(abilities);
                        totals[6] += u64::from(steadies);
                        totals[7] += u64::from(result.xp);
                    }
                    min_wins = min_wins.min(hero_wins);
                }
                println!(
                    "living chapter={chapter} challenging={challenging} policy={policy} startingXP={xp} level={level}: wins={}/{} ({:.1}%) minHero={min_wins}/{roads} rounds/fight={:.2} HealthLost/run={:.2} XP/run={:.2} equipmentUses={} SteadyChoices={}",
                    totals[1],
                    totals[0],
                    100. * totals[1] as f64 / totals[0] as f64,
                    totals[2] as f64 / totals[3].max(1) as f64,
                    totals[4] as f64 / totals[0] as f64,
                    totals[7] as f64 / totals[0] as f64,
                    totals[5],
                    totals[6]
                );
                if policy != 2 {
                    assert!(
                        totals[1] * 100 >= totals[0] * 60,
                        "the representative sky must remain playable"
                    );
                }
            }
        }
    }
}

fn campaign_solution(start: &campaigns::Trial) -> Vec<u8> {
    let mut queue = std::collections::VecDeque::from([(start.clone(), Vec::<u8>::new())]);
    let mut seen = std::collections::HashSet::new();
    while let Some((trial, choices)) = queue.pop_front() {
        if trial.won() {
            return choices;
        }
        if trial.finished() {
            continue;
        }
        for choice in 0..3 {
            let mut next = trial.clone();
            if next.play(choice).is_err() {
                continue;
            }
            if !seen.insert((next.moves, next.values)) {
                continue;
            }
            let mut moves = choices.clone();
            moves.push(choice);
            queue.push_back((next, moves));
        }
    }
    panic!("campaign has no playable solution");
}

fn export_campaign(name: &str, run: &Run) {
    if std::env::var_os("ARCANA_EXPORT_CONTRACT").is_some() {
        std::fs::write(
            format!("/private/tmp/arcana-tarot-contract-{name}.json"),
            serde_json::to_vec_pretty(
                &serde_json::json!({"run":super::super::view::run(run,"campaign-contract",1)}),
            )
            .unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn campaign_roads_mix_real_encounters_and_keep_terminal_puzzles_until_continue() {
    for path in [JourneyPath::Kabbalah, JourneyPath::Kybalion] {
        for chapter in 1..=path.chapter_count() {
            let mut k = kit(rules::MAGICIAN);
            k.tarot = super::super::tarot::Tarot::ALL.to_vec();
            let mut run = Run::tarot_journey(k, chapter, sky(&[]), 42, path);
            assert_eq!(run.places().len(), 10);
            assert!(matches!(run.stage, Stage::CampaignStory(false)));
            if chapter == 1 {
                export_campaign(&format!("{}-start", path.id()), &run);
            }
            let mut fights = 0;
            let mut trials = 0;
            let mut offers = 0;
            let mut forge = false;
            let mut camp = false;
            while run.outcome.is_none() {
                let mut restored: Run =
                    rmp_serde::from_slice(&rmp_serde::to_vec_named(&run).unwrap()).unwrap();
                assert_eq!(restored, run);
                std::mem::swap(&mut restored, &mut run);
                match run.stage.clone() {
                    Stage::CampaignStory(_) => {
                        run.choose(0).unwrap();
                    }
                    Stage::Offer(_) => {
                        offers += 1;
                        run.choose(0).unwrap();
                    }
                    Stage::Fight(_) => {
                        fights += 1;
                        if fights == 1 && chapter == 1 {
                            export_campaign(&format!("{}-fight", path.id()), &run);
                        }
                        // This traversal isolates route/reward wiring; the combat suite separately
                        // executes the actual fight rules across heroes, skies and techniques.
                        if let Stage::Fight(fight) = &mut run.stage {
                            fight.foe.hp = 0;
                            fight.over = Some(true);
                        }
                        let guardian = run.node() == Node::Guardian;
                        let mut step = Step::default();
                        run.fight_won(&mut step);
                        assert!(!step.rewards.is_empty());
                        assert_eq!(
                            step.unlock,
                            if guardian {
                                campaigns::chapter(path, chapter).unlock
                            } else {
                                None
                            }
                        );
                    }
                    Stage::CampaignTrial(trial) => {
                        assert!(!trial.finished());
                        trials += 1;
                        if chapter == 1 {
                            export_campaign(path.id(), &run);
                        }
                        export_campaign(&format!("{}-chapter-{chapter}", path.id()), &run);
                        let moves = campaign_solution(&trial);
                        let mut earned = 0;
                        for choice in moves {
                            let step = run.choose(choice).unwrap();
                            earned += step.rewards.iter().map(|r| r.xp).sum::<u32>();
                        }
                        assert!(earned == 12 || earned == 16);
                        let Stage::CampaignTrial(complete) = &run.stage else {
                            panic!("terminal board vanished")
                        };
                        assert!(complete.won());
                        assert!(
                            complete.view()["reward"]
                                .as_str()
                                .unwrap()
                                .contains(&format!("{earned} XP earned"))
                        );
                        if chapter == 1 {
                            export_campaign(&format!("{}-complete", path.id()), &run);
                        }
                        let before = run.clone();
                        assert_eq!(run.choose(0).unwrap_err(), Refused::NoSuchChoice);
                        assert_eq!(run, before);
                        let step = run.choose(3).unwrap();
                        assert!(step.rewards.is_empty());
                    }
                    Stage::Camp => {
                        camp = true;
                        run.choose(0).unwrap();
                    }
                    Stage::Forge => {
                        forge = true;
                        let options = super::super::gifts::choices(&run.kit);
                        run.choose(options.len() as u8).unwrap();
                    }
                    _ => panic!("unexpected campaign stage {:?}", run.stage),
                }
            }
            assert_eq!((fights, trials, offers, forge, camp), (3, 1, 2, true, true));
            assert_eq!(run.outcome, Some(Outcome::Won));
            assert_eq!(run.won, 3);
        }
    }
}

#[test]
fn campaign_branch_changes_the_next_enemy_and_gear_only_adds_one_trial_move() {
    for path in [JourneyPath::Kabbalah, JourneyPath::Kybalion] {
        let mut run = Run::tarot_journey(kit(rules::MAGICIAN), 1, sky(&[]), 42, path);
        run.step = run
            .road()
            .iter()
            .position(|node| *node == Node::CampaignBranch)
            .unwrap() as u8;
        run.arrive();
        run.hp = 15;
        let mut safe = run.clone();
        run.choose(0).unwrap();
        safe.choose(1).unwrap();
        assert!(run.elite);
        assert!(!safe.elite);
        assert_eq!(safe.hp, 19);
        let (Stage::Fight(elite), Stage::Fight(ordinary)) = (&run.stage, &safe.stage) else {
            panic!()
        };
        assert_eq!(elite.prepared, 2);
        assert_ne!(elite.foe.sort().name, ordinary.foe.sort().name);
        let mut run = Run::tarot_journey(kit(rules::MAGICIAN), 1, sky(&[]), 42, path);
        run.step = run
            .road()
            .iter()
            .position(|node| *node == Node::CampaignTrial)
            .unwrap() as u8;
        run.arrive();
        let Stage::CampaignTrial(trial) = &run.stage else {
            panic!()
        };
        assert_eq!(trial.moves_most, 8);
        run.kit.equipment.attack = Some(if path == JourneyPath::Kabbalah {
            Equipment::TreeLantern
        } else {
            Equipment::HermeticLens
        });
        run.arrive();
        let Stage::CampaignTrial(trial) = &run.stage else {
            panic!()
        };
        assert_eq!(trial.moves_most, 9);
    }
}

#[test]
fn old_journeys_default_to_arcana_and_never_receive_campaign_stages() {
    let old = Run::living_journey(kit(rules::MAGICIAN), 1, sky(&[]), 42);
    let mut wire = serde_json::to_value(&old).unwrap();
    wire.as_object_mut().unwrap().remove("journey_path");
    let restored: Run = serde_json::from_value(wire).unwrap();
    assert_eq!(restored, old);
    assert_eq!(restored.journey_path, JourneyPath::Arcana);
    assert!(!restored.road().iter().any(|node| matches!(
        node,
        Node::CampaignOpening | Node::CampaignTrial | Node::CampaignBranch
    )));
    let new = Run::tarot_journey(kit(rules::MAGICIAN), 1, sky(&[]), 42, JourneyPath::Arcana);
    assert_eq!(new.road(), old.road());
    assert_eq!(new.places(), old.places());
}

#[test]
fn tarot_journeys_leave_each_remaining_action_to_the_player_without_locking_auto_or_pass() {
    use super::super::{equipment::Tactic, tarot::Tarot};
    let mut k = kit(rules::MAGICIAN);
    k.tarot = Tarot::ALL.to_vec();
    let mut run = Run::tarot_journey(k, 1, sky(&[]), 42, JourneyPath::Kabbalah);
    while !matches!(run.stage, Stage::Fight(_)) {
        run.choose(0).unwrap();
    }
    let Stage::Fight(fight) = &mut run.stage else {
        panic!()
    };
    fight.foe.hp = 90;
    fight.foe.max_hp = 90;
    let original = run.clone();
    let Stage::Fight(fight) = &run.stage else {
        panic!()
    };
    let round = fight.round;
    let first = run.tactical_turn(Tactic::Guard).unwrap();
    let Stage::Fight(fight) = &run.stage else {
        panic!()
    };
    assert_eq!(fight.energy, 1);
    assert_eq!(fight.round, round);
    assert!(!first.events.iter().any(|e| e.what == rules::What::FoeActs));
    let restored: Run = rmp_serde::from_slice(&rmp_serde::to_vec_named(&run).unwrap()).unwrap();
    assert_eq!(restored, run);
    let second = run.tactical_turn(Tactic::Strike).unwrap();
    let Stage::Fight(fight) = &run.stage else {
        panic!()
    };
    assert_eq!(fight.round, round + 1);
    assert_eq!(fight.energy, rules::ENERGY);
    assert_eq!(
        second
            .events
            .iter()
            .filter(|e| e.what == rules::What::FoeActs)
            .count(),
        1
    );
    let mut magic = original.clone();
    let step = magic.tactical_turn(Tactic::TarotMagician).unwrap();
    let Stage::Fight(fight) = &magic.stage else {
        panic!()
    };
    assert_eq!(fight.energy, rules::ENERGY);
    assert_eq!(fight.round, round);
    assert!(!step.events.iter().any(|e| e.what == rules::What::FoeActs));
    assert_eq!(
        fight.tactic_reason(&magic.kit, Tactic::TarotMagician),
        Some("Used in this fight")
    );
    let passed = magic.play(None).unwrap();
    assert_eq!(
        passed
            .events
            .iter()
            .filter(|e| e.what == rules::What::FoeActs)
            .count(),
        1
    );
    let mut auto = original.clone();
    auto.tactical_turn(Tactic::Guard).unwrap();
    auto.autoplay_holding_special().unwrap();
    let Stage::Fight(fight) = &auto.stage else {
        panic!()
    };
    assert_eq!(fight.round, round + 1);
    let mut old = original;
    old.content_revision = 5;
    old.kit.tarot.clear();
    let step = old.tactical_turn(Tactic::Guard).unwrap();
    let Stage::Fight(fight) = &old.stage else {
        panic!()
    };
    assert_eq!(fight.round, round + 1);
    assert_eq!(
        step.events
            .iter()
            .filter(|e| e.what == rules::What::FoeActs)
            .count(),
        1
    );
}

mod mirror_revision {
    use super::*;
    use crate::platform::arcana::{gifts, sky::Transit, tarot::Tarot, view};
    use std::collections::BTreeSet;

    fn start(path: JourneyPath, chapter: u8, seed: u64) -> Run {
        let mut hero = kit(rules::MAGICIAN);
        hero.tarot = Tarot::ALL.to_vec();
        Run::mirror_journey(hero, chapter, sky(&[]), seed, path)
    }

    fn resumed(run: &Run) -> Run {
        let bytes = rmp_serde::to_vec_named(run).unwrap();
        let again: Run = rmp_serde::from_slice(&bytes).unwrap();
        assert_eq!(&again, run);
        again
    }

    fn no_payout(step: Step) {
        assert!(step.rewards.is_empty());
        assert!(step.unlock.is_none());
    }

    fn win_fight(run: &mut Run) {
        let step = run.step;
        for _ in 0..40 {
            assert!(matches!(run.stage, Stage::Fight(_)));
            let result = run.autoplay().unwrap();
            if result.fought {
                assert!(!result.rewards.is_empty());
                assert!(run.step > step);
                return;
            }
        }
        panic!("fight failed to finish at {step}");
    }

    fn check_rewind(run: &mut Run, first: u8) {
        let original = run.clone();
        assert_eq!(run.choose(4).unwrap_err(), Refused::NoSuchChoice);
        assert_eq!(run.choose(5).unwrap_err(), Refused::NoSuchChoice);
        assert_eq!(run, &original);
        no_payout(run.choose(first).unwrap());
        *run = resumed(run);
        assert!(run.can_rewind());
        assert_eq!(view::run(run, "trial", 1)["canRewind"], true);
        no_payout(run.choose(4).unwrap());
        assert_eq!(run.stage, original.stage);
        assert_eq!(run.dice, original.dice);
        assert_eq!(run.xp, original.xp);
        assert!(!run.can_rewind());
        *run = resumed(run);
        assert_eq!(run.choose(4).unwrap_err(), Refused::NoSuchChoice);
    }

    fn practice(run: &mut Run, moves: &[u8]) {
        let before = run.clone();
        assert!(!run.can_rewind());
        assert_eq!(run.choose(4).unwrap_err(), Refused::NoSuchChoice);
        no_payout(run.choose(5).unwrap());
        assert!(run.practicing());
        let shown = view::run(run, "practice", 3);
        assert_eq!(shown["practicing"], true);
        let key = if run.journey_path == JourneyPath::Arcana {
            "trial"
        } else {
            "campaignTrial"
        };
        assert!(shown[key]["reward"].as_str().unwrap().contains("Practice"));
        assert_eq!(shown[key]["move"], 0);
        check_rewind(run, moves[0]);
        for &pick in moves {
            no_payout(run.choose(pick).unwrap());
            assert!(!run.can_rewind());
        }
        *run = resumed(run);
        assert!(match &run.stage {
            Stage::CampaignTrial(t) => t.won(),
            Stage::Trial(t) => t.won(),
            _ => false,
        });
        assert_eq!(run.xp, before.xp);
        assert_eq!(run.boons, before.boons);
        assert_eq!(run.grace, before.grace);
        assert_eq!(run.met, before.met);
        assert_eq!(run.memory.reflection, before.memory.reflection);
        assert_eq!(run.kit, before.kit);
        assert_eq!(run.dice, before.dice);
        no_payout(run.choose(3).unwrap());
        assert_eq!(run.step, before.step + 1);
        assert!(!run.practicing() && !run.can_rewind());
    }

    #[test]
    fn trial_mastery_survives_saves_and_practice_never_pays_twice() {
        let mut codes = BTreeSet::new();
        for path in [JourneyPath::Kabbalah, JourneyPath::Kybalion] {
            for chapter in 1..=path.chapter_count() {
                let mut run = start(path, chapter, 42);
                run.kit.equipment.attack = Some(if path == JourneyPath::Kabbalah {
                    Equipment::TreeLantern
                } else {
                    Equipment::HermeticLens
                });
                run.step = (0..run.road().len())
                    .find(|&at| run.node_at(at) == Node::CampaignTrial)
                    .unwrap() as u8;
                run.arrive();
                let Stage::CampaignTrial(board) = &run.stage else {
                    panic!()
                };
                assert_eq!(board.moves_most, 9);
                let moves = campaign_solution(board);
                check_rewind(&mut run, moves[0]);
                let mut extra = run.clone();
                no_payout(extra.choose(3).unwrap());
                practice(&mut extra, &moves);
                assert!(extra.met.is_empty());
                let code = mirror::mastery(path, chapter);
                assert!(codes.insert(code));
                let mut earned = 0;
                for &pick in &moves {
                    let step = run.choose(pick).unwrap();
                    assert!(!run.can_rewind());
                    earned += step.rewards.iter().map(|r| r.xp).sum::<u32>();
                }
                assert!(matches!(earned, 12 | 16));
                assert_eq!(run.xp, earned);
                assert_eq!(run.met, [code]);
                practice(&mut resumed(&run), &moves);
            }
        }
        assert_eq!(codes.len(), 17);
    }

    #[test]
    fn revision_six_save_keeps_its_schedule_and_rejects_rewind_and_practice() {
        let legacy = Run::tarot_journey(kit(rules::MAGICIAN), 1, sky(&[]), 18, JourneyPath::Arcana);
        let mut saved = serde_json::to_value(&legacy).unwrap();
        for field in ["memory", "fell_to"] {
            saved.as_object_mut().unwrap().remove(field);
        }
        let mut run: Run = serde_json::from_value(saved).unwrap();
        assert_eq!(run, legacy);
        assert_eq!(run.node_at(11), Node::Camp);
        run.step = 9;
        run.arrive();
        no_payout(run.choose(1).unwrap());
        assert!(!run.can_rewind());
        assert_eq!(run.choose(4).unwrap_err(), Refused::NoSuchChoice);
        no_payout(run.choose(3).unwrap());
        assert_eq!(run.choose(5).unwrap_err(), Refused::NoSuchChoice);
    }

    #[test]
    fn forge_display_indices_survive_filtering_and_binding_charges_once() {
        let mut run = start(JourneyPath::Arcana, 2, 63);
        run.kit.charms = vec![Charm::RestingCup, Charm::SplitSeal];
        let forges: Vec<_> = (0..run.road().len())
            .filter(|&at| run.node_at(at) == Node::Forge)
            .collect();
        assert_eq!(forges.len(), 2);
        run.step = forges[0] as u8;
        run.arrive();
        assert!(
            run.forge()
                .iter()
                .any(|(_, c)| c.ingredients == [Charm::RestingCup])
        );
        run.step = forges[1] as u8;
        run.arrive();
        let options = run.forge();
        let view = view::run(&run, "forge", 1);
        let shown = view["encounter"]["choices"].as_array().unwrap();
        assert_eq!(shown.len(), options.len() + 1);
        for (i, (_, choice)) in options.iter().enumerate() {
            assert_eq!(shown[i]["title"], choice.name);
            assert_ne!(choice.ingredients, [Charm::RestingCup]);
        }
        let upgrade = options
            .iter()
            .position(|(_, c)| c.ingredients == [Charm::SplitSeal])
            .unwrap();
        assert_ne!(upgrade, options[upgrade].0);
        let mut raised = resumed(&run);
        raised.choose(upgrade as u8).unwrap();
        assert_eq!(raised.kit.upgrades, [Charm::SplitSeal]);
        for (ingredients, price) in [(1, 4), (2, 7)] {
            let mut bind = run.clone();
            if ingredients == 2 {
                bind.kit.charms = vec![Charm::RestingCup];
            }
            bind.hp = price;
            assert!(bind.forge().iter().all(|(_, c)| c.kind != "bind"));
            bind.hp += 1;
            let offers = bind.forge();
            let index = offers.iter().position(|(_, c)| c.kind == "bind").unwrap();
            let gift = &offers[index].1;
            assert_eq!(gift.ingredients.len(), ingredients);
            let recipe = gifts::RECIPES.iter().find(|r| r.id == gift.id).unwrap();
            bind = resumed(&bind);
            no_payout(bind.choose(index as u8).unwrap());
            assert_eq!(bind.hp, 1);
            assert!(bind.kit.evolved(recipe.evolution));
            assert_eq!(bind.kit.evolutions.len(), 1);
            assert_ne!(bind.stage, Stage::Forge);
        }
    }

    fn rematch(pillar: u8, keep: bool, solve: bool) -> Run {
        let mut run = start(JourneyPath::Arcana, 1, 39);
        assert_eq!(run.content_revision, 7);
        run.choose(pillar).unwrap();
        run.choose(0).unwrap();
        let Stage::Fight(first) = &run.stage else {
            panic!()
        };
        assert!(first.mirror_rules && first.foe.recording);
        assert_eq!(first.foe.sort, foes::TWIN);
        run.tactical_turn(Tactic::TarotMagician).unwrap();
        run = resumed(&run);
        let Stage::Fight(first) = &run.stage else {
            panic!()
        };
        assert_eq!(first.foe.recorded, Some(Card::Strike));
        assert_eq!(
            run.memory.technique.as_deref(),
            Some(Tarot::Magician.name())
        );
        win_fight(&mut run);
        assert_eq!(run.memory.copied, Some(Card::Strike));
        run.choose(0).unwrap();
        assert_eq!(run.stage, Stage::Echo(false));
        run.choose(u8::from(keep)).unwrap();
        if !keep {
            let Stage::Fight(f) = &run.stage else {
                panic!()
            };
            assert_eq!(f.block, 5);
        }
        win_fight(&mut run);
        run.choose(0).unwrap();
        assert_eq!(run.stage, Stage::Forge);
        run.choose(run.forge().len() as u8).unwrap();
        win_fight(&mut run);
        let Stage::Trial(board) = &run.stage else {
            panic!()
        };
        assert_eq!(board.pattern, trials::Pattern::of(pillar));
        let unlock = Equipment::named(board.unlock());
        let moves = match pillar {
            0 => [1, 1, 2, 2],
            1 => [0, 0, 2, 2],
            _ => [0, 1, 2, 2],
        };
        check_rewind(&mut run, moves[0]);
        if solve {
            let before = run.xp;
            for &pick in &moves[..3] {
                no_payout(run.choose(pick).unwrap());
            }
            let done = run.choose(moves[3]).unwrap();
            assert!(run.xp > before);
            assert_eq!(done.unlock, unlock);
        } else {
            no_payout(run.choose(3).unwrap());
        }
        practice(&mut run, &moves);
        run.choose(0).unwrap();
        assert_eq!(run.node(), Node::Battle(0));
        assert_eq!(run.places()[usize::from(run.step)].0, "battle");
        resumed(&run)
    }

    #[test]
    fn pillar_and_mirror_choices_change_the_actual_rematch_and_its_reward() {
        for (pillar, keep, solve) in [(0, true, false), (1, true, true), (2, false, true)] {
            let mut run = rematch(pillar, keep, solve);
            let Stage::Fight(f) = &run.stage else {
                panic!()
            };
            assert_eq!(f.foe.sort, foes::TWIN);
            assert_eq!(f.foe.recorded, keep.then_some(Card::Strike));
            assert_eq!(f.foe.reflection, keep && solve);
            let prize = run.ingredient().unwrap();
            let count = run.kit.charms.len();
            run.tactical_turn(Tactic::Ground).unwrap();
            run = resumed(&run);
            let Stage::Fight(f) = &run.stage else {
                panic!()
            };
            assert_eq!(f.foe.interrupted, keep && !solve);
            assert_eq!(f.foe.reflecting, keep && solve);
            if f.foe.interrupted {
                assert!(f.coming(&run.kit).1.is_empty());
            }
            if f.foe.reflecting {
                assert_eq!(f.counter, 5);
            }
            win_fight(&mut run);
            assert_eq!(run.kit.charms.len(), count + usize::from(keep));
            assert_eq!(run.kit.has(prize), keep);
            assert!(matches!(run.stage, Stage::Offer(_)));
            run.choose(0).unwrap();
            assert_eq!(run.stage, Stage::Camp);
        }
    }

    #[test]
    fn loss_records_the_actual_repeated_enemy_and_only_applied_adverse_effects() {
        let mut run = rematch(0, true, false);
        let contact = Transit {
            aspect: Aspect {
                planet: 0,
                point: 4,
                kind: 4,
                orb: 42,
                applying: true,
            },
        };
        run.kit.transits = vec![contact];
        let Stage::Fight(f) = &mut run.stage else {
            panic!()
        };
        f.hp = 1;
        f.block = 0;
        assert_ne!(run.met.last().copied(), Some(foes::TWIN as u8));
        let before = run.clone();
        let mut shielded = run.clone();
        shielded.tactical_turn(Tactic::Ground).unwrap();
        shielded.play(None).unwrap();
        assert!(shielded.memory.adverse.is_empty());
        let command = run.play(None).unwrap();
        assert!(
            command
                .events
                .iter()
                .filter_map(|e| e.transit.as_ref())
                .any(|t| t.stat == "enemyDamage" && t.delta > 0)
        );
        assert_eq!(run.outcome, Some(Outcome::Lost));
        assert_eq!(run.fell_to, Some(foes::TWIN as u8));
        assert_eq!(run.memory.adverse, [(contact.id(), 1)]);
        assert!(run.advice.as_deref().unwrap().contains(&contact.name()));
        assert_eq!(run.met, before.met);
        assert_eq!(resumed(&run), run);
    }

    #[test]
    fn every_normal_tale_can_be_reached_and_saved_on_a_live_road() {
        let mut seen = BTreeSet::new();
        for seed in 1..=512 {
            let mut run = start(JourneyPath::Arcana, 2, seed);
            if run.node_at(4) != Node::Tale {
                continue;
            }
            run.choose(0).unwrap();
            run.choose(0).unwrap();
            win_fight(&mut run);
            run.choose(0).unwrap();
            let Stage::Tale(tale) = run.stage else {
                panic!()
            };
            assert_ne!(tale, THREE_PILLARS);
            if seen.insert(tale) {
                let mut saved = resumed(&run);
                saved.choose(0).unwrap();
                assert!(saved.met.contains(&(100 + tale)));
            }
            if seen.len() == RANDOM_TALES {
                break;
            }
        }
        assert_eq!(seen, (0..17).collect::<BTreeSet<_>>());
    }
}
