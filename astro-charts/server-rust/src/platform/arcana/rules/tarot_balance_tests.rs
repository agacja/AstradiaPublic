use super::*;
use crate::platform::arcana::{
    campaigns::JourneyPath,
    road::{Outcome, Run, Stage},
    sky::{Lunar, Sky},
    view,
};
fn test_sky(mode: u8) -> Sky {
    let at = 1_800_000_000;
    Sky {
        at,
        hash: format!("explicit-balance-fixture-{mode}"),
        influences: vec![],
        others: vec![],
        stale: false,
        transit_revision: 1,
        transits: match mode {
            0 => vec![transit(1, 4, 3), transit(6, 6, 3)],
            1 => vec![transit(1, 1, 2), transit(4, 4, 2)],
            _ => vec![transit(8, 2, 2), transit(6, 1, 4)],
        },
        lunar: Some(Lunar {
            phase: "Full Moon".into(),
            angle_hundredths: 18000,
            illumination: 100,
            at,
        }),
    }
}
fn pick_tactic(run: &Run) -> Tactic {
    let Stage::Fight(f) = &run.stage else {
        panic!()
    };
    let incoming = if f.intent_obscured(&run.kit) {
        6
    } else {
        f.coming(&run.kit).1.iter().sum::<i16>()
    };
    let mut best = (i32::MIN, Tactic::Ground);
    for tactic in run
        .kit
        .tarot
        .iter()
        .copied()
        .map(Tactic::from_tarot)
        .chain(Tactic::BASIC)
        .chain(
            [run.kit.equipment.attack, run.kit.equipment.defence]
                .into_iter()
                .flatten()
                .map(Equipment::tactic),
        )
    {
        if f.tactic_reason(&run.kit, tactic).is_some() {
            continue;
        }
        let preview = f
            .foresee_technique(&run.kit, tactic.card(), tactic.item(), tactic.tarot())
            .unwrap();
        let shield = preview.block.clamp(0, (incoming - f.block).max(0));
        let score =
            i32::from(preview.hp_damage) * 4 + i32::from(shield) * 3 + i32::from(preview.heal) * 5
                - i32::from(preview.pressure) * 3
                + i32::from(preview.prepared) * 3
                + i32::from(preview.counter) * 2
                + i32::from(preview.energy) * 4
                + i32::from(preview.grace) * 2
                + i32::from(preview.reveals) * 5
                + i32::from(preview.delays) * i32::from(incoming) * 2
                + i32::from(preview.wins) * 1000
                + i32::from(tactic.tarot().is_some());
        if score > best.0 {
            best = (score, tactic);
        }
    }
    best.1
}
fn travel(mut run: Run, policy: u8) -> (bool, u64, u64, u64, u64, u64, u64) {
    let (mut decisions, mut rounds, mut lost, mut fights, mut techniques) = (0, 0, 0, 0, 0);
    while run.outcome.is_none() {
        decisions += 1;
        assert!(decisions < 500);
        let step = match run.stage.clone() {
            Stage::Fight(_) => {
                let selected = if policy == 2 {
                    Tactic::Strike
                } else {
                    pick_tactic(&run)
                };
                if policy == 0 {
                    run.autoplay().unwrap()
                } else {
                    run.tactical_turn(selected).unwrap()
                }
            }
            Stage::CampaignStory(branch) => run.choose(u8::from(branch)).unwrap(),
            Stage::CampaignTrial(trial) => run.choose(trial_choice(&trial, policy)).unwrap(),
            Stage::Trial(_) => run.choose(3).unwrap(),
            Stage::Offer(_) | Stage::Tale(_) => run.choose(0).unwrap(),
            Stage::Forge => {
                let last = crate::platform::arcana::gifts::choices(&run.kit).len() as u8;
                run.choose(if last > 0 { 0 } else { last }).unwrap()
            }
            Stage::Fork(_) => run.choose(u8::from(run.hp * 2 < run.max_hp)).unwrap(),
            Stage::Camp => run.choose(u8::from(run.hp + 8 > run.max_hp)).unwrap(),
            Stage::Route => run.choose(1).unwrap(),
            Stage::Chance | Stage::Bargain => run.choose(1).unwrap(),
            Stage::Sanctuary => run.choose(u8::from(run.hp + 10 > run.max_hp)).unwrap(),
            Stage::Echo(false) => run.choose(u8::from(run.hp <= 10)).unwrap(),
            Stage::Echo(true) => run.choose(u8::from(run.hp + 8 > run.max_hp)).unwrap(),
            Stage::Done => unreachable!(),
        };
        for e in step.events {
            if e.what == What::FoeActs {
                rounds += 1;
            }
            if e.what == What::Hurt || e.what == What::Backlash || e.what == What::FoeCounter {
                lost += u64::try_from(e.amount.max(0)).unwrap();
            }
            if e.what == What::Ability
                && e.effect
                    .as_ref()
                    .is_some_and(|e| e.id.starts_with("tarot-"))
            {
                techniques += 1;
            }
        }
        fights += u64::from(step.fought);
    }
    (
        run.outcome == Some(Outcome::Won),
        rounds,
        lost,
        fights,
        techniques,
        u64::try_from(run.hp.max(0)).unwrap(),
        u64::from(run.xp),
    )
}
#[test]
#[ignore = "all-avatar tarot campaigns balance report"]
fn tarot_campaign_balance() {
    let seeds = std::env::var("ARCANA_ROADS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(2);
    let mut report = vec![];
    for path in JourneyPath::ALL {
        for chapter in [1, path.chapter_count()] {
            let xp = u32::from(chapter - 1) * 110;
            let level = view::level(xp).0;
            for sky in 0..3 {
                for policy in 0..3 {
                    let mut total = [0u64; 8];
                    let mut min_wins = u64::MAX;
                    for avatar in 0..AVATARS {
                        let mut wins = 0;
                        for seed in 0..seeds {
                            let mut k = kit();
                            k.avatar = avatar;
                            k.tarot = Tarot::ALL.into_iter().filter(|t| t.open(xp)).collect();
                            k.third = (level >= 3).then_some(Third::Hp);
                            k.sixth = (level >= 6).then_some(Sixth::Guard);
                            k.equipment = Loadout {
                                attack: Some(Equipment::EmberWand),
                                defence: Equipment::MirrorAegis
                                    .open(xp, &[])
                                    .then_some(Equipment::MirrorAegis),
                            };
                            let result = travel(
                                Run::tarot_journey(
                                    k,
                                    chapter,
                                    test_sky(sky),
                                    seed * 7919 + u64::from(avatar),
                                    path,
                                ),
                                policy,
                            );
                            total[0] += 1;
                            total[1] += u64::from(result.0);
                            total[2] += result.1;
                            total[3] += result.2;
                            total[4] += result.3 + u64::from(!result.0);
                            total[5] += result.4;
                            total[6] += result.5;
                            total[7] += result.6;
                            wins += u64::from(result.0);
                        }
                        min_wins = min_wins.min(wins);
                    }
                    let row = serde_json::json!({"path":path.id(),"chapter":chapter,"startingXP":xp,"level":level,"sky":sky,"policy":(["auto","visibleTarot","strikeOnly"][policy as usize]),"runs":total[0],"wins":total[1],"winRate":100.*total[1]as f64/total[0]as f64,"minHeroWins":min_wins,"seeds":seeds,"roundsPerFight":total[2]as f64/total[4].max(1)as f64,"healthLostPerRun":total[3]as f64/total[0]as f64,"tarotUses":total[5],"finalHealthPerRun":total[6]as f64/total[0]as f64,"xpPerRun":total[7]as f64/total[0]as f64});
                    println!("{row}");
                    report.push(row);
                }
            }
        }
    }
    std::fs::write(
        "/private/tmp/arcana-tarot-balance.json",
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

fn trial_choice(start: &crate::platform::arcana::campaigns::Trial, policy: u8) -> u8 {
    if start.finished() || policy == 0 {
        return 3;
    }
    if policy == 2 {
        return start
            .choices()
            .iter()
            .position(|v| v["enabled"] == true)
            .unwrap() as u8;
    }
    let mut queue = std::collections::VecDeque::from([(start.clone(), None)]);
    let mut seen = std::collections::HashSet::new();
    while let Some((trial, first)) = queue.pop_front() {
        if trial.won() {
            return first.unwrap_or(3);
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
            queue.push_back((next, first.or(Some(choice))));
        }
    }
    3
}
#[test]
#[ignore = "sequential earned-XP progression across both new campaigns"]
fn tarot_campaign_sequential_progression() {
    let seeds = std::env::var("ARCANA_ROADS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(2);
    let mut report = vec![];
    for path in [JourneyPath::Kabbalah, JourneyPath::Kybalion] {
        for sky in 0..3 {
            for policy in 0..3 {
                let mut total = [0u64; 9];
                let mut levels = vec![0u64; path.chapter_count() as usize];
                let mut starts = levels.clone();
                for avatar in 0..AVATARS {
                    for seed in 0..seeds {
                        let (mut xp, mut cleared) = (0u32, 0);
                        let mut earned = vec![];
                        for chapter in 1..=path.chapter_count() {
                            let mut won = false;
                            for retry in 0..3 {
                                let level = view::level(xp).0;
                                levels[chapter as usize - 1] += u64::from(level);
                                starts[chapter as usize - 1] += 1;
                                let mut k = kit();
                                k.avatar = avatar;
                                k.tarot = Tarot::ALL.into_iter().filter(|t| t.open(xp)).collect();
                                k.third = (level >= 3).then_some(Third::Hp);
                                k.sixth = (level >= 6).then_some(Sixth::Guard);
                                k.equipment = Loadout {
                                    attack: Some(
                                        if earned.contains(&(Equipment::TreeLantern as i16)) {
                                            Equipment::TreeLantern
                                        } else if earned.contains(&(Equipment::HermeticLens as i16))
                                        {
                                            Equipment::HermeticLens
                                        } else {
                                            Equipment::EmberWand
                                        },
                                    ),
                                    defence: if earned.contains(&(Equipment::BalanceMantle as i16))
                                    {
                                        Some(Equipment::BalanceMantle)
                                    } else if earned.contains(&(Equipment::RhythmDrum as i16)) {
                                        Some(Equipment::RhythmDrum)
                                    } else {
                                        Equipment::MirrorAegis
                                            .open(xp, &earned)
                                            .then_some(Equipment::MirrorAegis)
                                    },
                                };
                                let result = travel(
                                    Run::tarot_journey(
                                        k,
                                        chapter,
                                        test_sky(sky),
                                        seed * 7919 + u64::from(avatar) + retry * 103,
                                        path,
                                    ),
                                    policy,
                                );
                                total[0] += 1;
                                total[1] += u64::from(result.0);
                                total[2] += result.1;
                                total[3] += result.2;
                                total[4] += result.3 + u64::from(!result.0);
                                total[5] += result.4;
                                xp += result.6 as u32;
                                if result.0 {
                                    won = true;
                                    cleared += 1;
                                    if let Some(item) = path.chapter(chapter).unlock {
                                        earned.push(item as i16);
                                    }
                                    break;
                                }
                            }
                            if !won {
                                break;
                            }
                        }
                        total[6] += u64::from(cleared == path.chapter_count());
                        total[7] += u64::from(cleared);
                        total[8] += u64::from(xp);
                    }
                }
                let campaigns = u64::from(AVATARS) * seeds;
                let row = serde_json::json!({"path":path.id(),"sky":sky,"policy":(["auto_skipTrial","visibleTarot_winTrial","strikeOnly_firstLegalTrial"][policy as usize]),"campaigns":campaigns,"completed":total[6],"meanChaptersCleared":total[7]as f64/campaigns as f64,"attempts":total[0],"wonRoads":total[1],"winRate":100.*total[1]as f64/total[0]as f64,"roundsPerFight":total[2]as f64/total[4].max(1)as f64,"healthLostPerRun":total[3]as f64/total[0]as f64,"tarotUses":total[5],"finalXPMean":total[8]as f64/campaigns as f64,"meanStartLevelByChapter":levels.iter().zip(&starts).map(|(level,n)|*level as f64/(*n).max(1)as f64).collect::<Vec<_>>(),"startsByChapter":starts});
                println!("{row}");
                report.push(row);
            }
        }
    }
    std::fs::write(
        "/private/tmp/arcana-tarot-sequential.json",
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}
