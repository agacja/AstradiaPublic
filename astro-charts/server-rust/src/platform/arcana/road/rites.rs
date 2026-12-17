//! New trial actions play locally at input speed. Only a terminal, ordered
//! transcript reaches the server. The game never accepts client XP, outcomes,
//! damage, clocks or a choice of chapter. The classic board remains playable.
use super::*;
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Rites {
    echo: Option<Echo>,
    attuned: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Echo {
    Crown,
    Frost,
    Ember,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Tree,
    Theatre,
    Worlds,
    Chimes,
    Gate,
    Pendulum,
    History,
    Forge,
}

impl Scene {
    fn id(self) -> &'static str {
        match self {
            Self::Tree => "tree",
            Self::Theatre => "theatre",
            Self::Worlds => "worlds",
            Self::Chimes => "chimes",
            Self::Gate => "gate",
            Self::Pendulum => "pendulum",
            Self::History => "history",
            Self::Forge => "forge",
        }
    }

    /// The pendulum sends a sampled position on the nine-notch dial.
    /// The step controls used by Switch Control have identical hit windows.
    fn judge(self, mirror: bool, input: &str) -> Option<(u8, Option<Echo>)> {
        if input.is_empty() || input.len() > 24 || !input.is_ascii() {
            return None;
        }
        let (mut progress, mut injuries) = (0u8, 0u8);
        let mut sides = if self == Self::Worlds {
            [2i8, 2]
        } else {
            [0, 0]
        };
        let mut shadow = 3;
        let mut switched = false;
        let mut note = 2;
        let mut seeds = [false; 3];
        let mut echo = None;
        let mut won = false;
        for key in input.bytes() {
            if won || injuries >= 3 {
                return None;
            }
            let other = mirror ^ (progress % 2 == 1);
            let side = usize::from(key == b'r');
            let hand = matches!(key, b'l' | b'r');
            match self {
                Self::Tree => {
                    let target = if other { 2 } else { 1 };
                    match key {
                        b'l' | b'r' => {
                            sides[side] += 1;
                            if sides[side] > 2 {
                                sides[side] = 0;
                                injuries += 1;
                            }
                            shadow -= 1;
                            if shadow == 0 {
                                let stolen = usize::from(sides[1] > sides[0]);
                                sides[stolen] = (sides[stolen] - 1).max(0);
                                injuries += 1;
                                shadow = 3;
                            }
                        }
                        b'x' if shadow == 1 => shadow = 3,
                        b'j' if sides == [target, target] => {
                            sides = [0, 0];
                            progress += 1;
                            shadow = 3;
                            won = progress == 2;
                            echo = Some(Echo::Crown);
                        }
                        _ => return None,
                    }
                }
                Self::Theatre if hand => {
                    if (side == 1) == (other ^ switched) {
                        if switched {
                            progress += 1;
                        }
                        switched = !switched;
                    } else {
                        injuries += 1;
                    }
                    won = progress == 2;
                }
                Self::Worlds => {
                    if key == b'm' {
                        switched = !switched;
                        continue;
                    }
                    if !hand {
                        return None;
                    }
                    let dx = if side == 1 { 1 } else { -1 };
                    sides[0] += dx;
                    sides[1] += if switched { dx } else { -dx };
                    if !sides.iter().all(|n| (0..=4).contains(n)) {
                        return None;
                    }
                    let target = match (mirror, progress) {
                        (false, 0) => [1, 3],
                        (true, 0) => [3, 1],
                        (false, _) => [2, 4],
                        (true, _) => [2, 0],
                    };
                    if sides == target {
                        progress += 1;
                    }
                    won = progress == 2;
                }
                Self::Chimes => {
                    let melody = if mirror { [3, 2, 4] } else { [2, 3, 1] };
                    match key {
                        b'u' if note < 4 => note += 1,
                        b'd' if note > 1 => note -= 1,
                        b'j' if note == melody[usize::from(progress)] => progress += 1,
                        b'j' => injuries += 1,
                        _ => return None,
                    }
                    won = progress == 3;
                }
                Self::Gate => {
                    match key {
                        b'x' => switched = !switched,
                        b'j' if switched == other => progress += 1,
                        b'j' => injuries += 1,
                        _ => return None,
                    }
                    won = progress == 3;
                }
                Self::Pendulum if (b'0'..=b'8').contains(&key) => {
                    let target = if other { 6 } else { 2 };
                    if (key - b'0').abs_diff(target) <= 1 {
                        progress += 1;
                    } else {
                        injuries += 1;
                    }
                    won = progress == 3;
                }
                Self::History if progress < 3 && hand => {
                    seeds[usize::from(progress)] = side == 1;
                    progress += 1;
                }
                Self::History if progress == 3 && (b'0'..=b'2').contains(&key) => {
                    let at = usize::from(key - b'0');
                    seeds[at] = !seeds[at];
                    echo = Some(if seeds.into_iter().filter(|s| *s).count() >= 2 {
                        Echo::Ember
                    } else {
                        Echo::Frost
                    });
                    won = true;
                }
                Self::Forge => {
                    match key {
                        b'j' if sides == [1, 1] => {
                            progress += 1;
                            sides = [0, 0];
                        }
                        b'l' | b'r' if sides[side] == 0 => sides[side] = 1,
                        b'l' | b'r' => {
                            injuries += 1;
                            sides = [0, 0];
                        }
                        _ => return None,
                    }
                    won = progress == 2;
                }
                _ => return None,
            }
        }
        (won && injuries < 3).then_some((injuries, echo))
    }
}

impl Run {
    fn rite_scene(&self) -> Option<Scene> {
        if self.content_revision != 9 || self.kind != Kind::Journey || self.outcome.is_some() {
            return None;
        }
        match &self.stage {
            Stage::Trial(t) if !t.finished() && t.moves == 0 => Some(Scene::Tree),
            Stage::CampaignTrial(t) if !t.finished() && t.moves == 0 => match t.path {
                JourneyPath::Kabbalah if !self.rites.attuned && !self.practicing() => {
                    Some(Scene::Tree)
                }
                JourneyPath::Kybalion => Some(
                    *[
                        Scene::Theatre,
                        Scene::Worlds,
                        Scene::Chimes,
                        Scene::Gate,
                        Scene::Pendulum,
                        Scene::History,
                        Scene::Forge,
                    ]
                    .get(usize::from(t.chapter.checked_sub(1)?))?,
                ),
                _ => None,
            },
            _ => None,
        }
    }

    fn reversed_rite(&self) -> bool {
        (self.chapter ^ self.road_variant ^ self.kit.avatar) & 1 == 1
    }

    pub(in crate::platform::arcana) fn rites_view(&self) -> Option<Value> {
        let scene = self.rite_scene()?;
        Some(json!({
            "kind":scene.id(),
            "mirrored":self.reversed_rite(),
            "prelude":self.journey_path==JourneyPath::Kabbalah,
        }))
    }

    pub(in crate::platform::arcana) fn rite(&mut self, input: &str) -> Result<Step, Refused> {
        let scene = self.rite_scene().ok_or(Refused::NotNow)?;
        let (injuries, echo) = scene
            .judge(self.reversed_rite(), input)
            .ok_or(Refused::NoSuchChoice)?;
        if !self.practicing()
            && let Some(echo) = echo
        {
            self.rites.echo = Some(echo);
        }
        let story = match echo {
            Some(Echo::Crown) => "The pillars become a crown. It carries 3 Shield to the guardian.",
            Some(Echo::Frost) => {
                "You changed the past. A frost wall brings 5 Shield to the guardian."
            }
            Some(Echo::Ember) => {
                "You changed the past. Embers bring 2 stored Attack to the guardian."
            }
            _ => match scene {
                Scene::Theatre => "The last decoy slips away. The real gate opens.",
                Scene::Worlds => "The two crossings become one bridge.",
                Scene::Chimes => "The final note reveals the hidden temple.",
                Scene::Gate => "Steam clears. The last gate is open.",
                Scene::Pendulum => "Three strikes break the pendulum’s spell.",
                _ => "The vessel holds the second flame.",
            },
        };
        let narration = if self.practicing() {
            "Practice complete. The original reward stands."
        } else {
            story
        };
        match self.stage.clone() {
            Stage::CampaignTrial(mut t) if t.path == JourneyPath::Kabbalah => {
                self.rites.attuned = true;
                t.moves_most += 1;
                t.last_move =
                    Some("The crown grants an extra move and 3 Shield at the guardian.".into());
                self.stage = Stage::CampaignTrial(t);
                self.memory.before = None;
                Ok(Step::default())
            }
            Stage::CampaignTrial(mut t) => {
                let result = t.clear_rite(injuries == 0, narration.into());
                self.record_campaign_trial(t, result)
            }
            Stage::Trial(mut t) => {
                let result = t.clear_rite(injuries, narration.into());
                self.record_tree_trial(t, result)
            }
            _ => Err(Refused::NotNow),
        }
    }

    pub(super) fn rite_opening(&self, f: &mut Fight) {
        if self.content_revision != 9 || self.node() != Node::Guardian {
            return;
        }
        let Some(echo) = self.rites.echo else { return };
        let mut quiet = Vec::new();
        let line = match echo {
            Echo::Ember => {
                let before = f.prepared;
                f.ready(2, &mut quiet);
                format!("Your rewritten past · +{} Attack", f.prepared - before)
            }
            Echo::Crown | Echo::Frost => {
                let before = f.block;
                let ward = if echo == Echo::Crown { 3 } else { 5 };
                f.shield(i16::from(ward), &mut quiet);
                f.opening_ward(ward);
                let source = if echo == Echo::Crown {
                    "The living crown"
                } else {
                    "Your rewritten past"
                };
                format!("{source} · +{} Shield", f.block - before)
            }
        };
        if let Some(arena) = &mut f.arena {
            arena.message.get_or_insert(line);
        }
    }
    pub(super) fn record_campaign_trial(
        &mut self,
        trial: campaigns::Trial,
        result: trials::Resolution,
    ) -> Result<Step, Refused> {
        self.remember_trial(result.finished);
        if self.memory.practicing {
            self.stage = Stage::CampaignTrial(trial);
            return Ok(Step::default());
        }
        let mut step = Step::default();
        if let Some(xp) = result.xp.filter(|xp| *xp > 0) {
            self.reward(
                &mut step,
                xp,
                if result.won {
                    "Campaign trial cleared"
                } else {
                    "Campaign trial attempted"
                },
            );
        }
        if result.won {
            if self.content_revision >= 7 {
                self.met
                    .push(mirror::mastery(self.journey_path, self.chapter));
            }
            self.take(if self.journey_path == JourneyPath::Kabbalah {
                Gain::Block(4)
            } else {
                Gain::Prepared(2)
            });
            self.take(Gain::Grace(1));
        }
        self.event_told = Some(EventTold {
            title: campaigns::chapter(self.journey_path, self.chapter)
                .title
                .into(),
            text: result.narration,
        });
        self.stage = Stage::CampaignTrial(trial);
        Ok(step)
    }
    pub(super) fn record_tree_trial(
        &mut self,
        trial: trials::Trial,
        result: trials::Resolution,
    ) -> Result<Step, Refused> {
        self.remember_trial(result.finished);
        if self.memory.practicing {
            self.stage = Stage::Trial(trial);
            return Ok(Step::default());
        }
        let mut step = Step::default();
        if let Some(xp) = result.xp
            && xp > 0
        {
            self.xp += xp;
            step.rewards.push(Reward {
                node: self.step,
                xp,
                why: if result.won {
                    "Living Tree cleared"
                } else {
                    "Living Tree practiced"
                },
            });
        }
        if result.won {
            self.memory.reflection = self.has_twin() && self.memory.preserved;
            step.unlock = Equipment::named(trial.unlock());
        }
        self.event_told = Some(EventTold {
            title: "The Living Tree".into(),
            text: result.narration,
        });
        self.stage = Stage::Trial(trial);
        Ok(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::arcana::rules::{Kit, MAGICIAN};
    use crate::platform::arcana::sky::Sky;

    #[test]
    fn client_gestures_finish_once_and_only_in_order() {
        for (scene, normal, reversed) in [
            (Scene::Tree, "lrjlrxlrj", "lrxlrjlrj"),
            (Scene::Theatre, "lrrl", "rllr"),
            (Scene::Worlds, "lmr", "rml"),
            (Scene::Chimes, "jujddj", "ujdjuuj"),
            (Scene::Gate, "jxjxj", "xjxjxj"),
            (Scene::Pendulum, "262", "626"),
            (Scene::History, "llr0", "rrl1"),
            (Scene::Forge, "lrjrlj", "rljlrj"),
        ] {
            for (flipped, trace) in [(false, normal), (true, reversed)] {
                assert_eq!(scene.judge(flipped, trace).unwrap().0, 0, "{scene:?}");
                for i in 0..trace.len() {
                    assert!(scene.judge(flipped, &trace[..i]).is_none());
                }
                assert!(scene.judge(flipped, &format!("{trace}l")).is_none());
                assert!(scene.judge(flipped, "claim").is_none());
            }
        }
        assert!(Scene::Pendulum.judge(false, "888262").is_none());
        assert_eq!(Scene::Pendulum.judge(false, "8262").unwrap().0, 1);
        assert!(Scene::Tree.judge(false, "lllxj").is_none());
    }

    fn chapter(path: JourneyPath, number: u8) -> Run {
        let sky = Sky {
            lunar: None,
            at: 1_800_000_000,
            hash: "test".into(),
            stale: false,
            influences: Vec::new(),
            others: Vec::new(),
            transit_revision: 0,
            transits: Vec::new(),
        };
        let mut r = Run::moon_journey(
            Kit {
                avatar: MAGICIAN,
                ..Kit::default()
            },
            number,
            sky,
            101,
            path,
        );
        r.content_revision = 9;
        r.step = 3;
        r.stage = Stage::CampaignTrial(campaigns::Trial::new(path, number, false));
        r
    }

    #[test]
    fn protected_by_revision_and_trial_state() {
        let mut r = chapter(JourneyPath::Kabbalah, 1);
        r.content_revision = 8;
        assert!(r.rites_view().is_none());
        assert!(r.rite("lrjlrxlrj").is_err());
        r.content_revision = 9;
        let s = if r.reversed_rite() {
            "lrxlrjlrj"
        } else {
            "lrjlrxlrj"
        };
        assert!(r.rite(s).unwrap().rewards.is_empty());
        let Stage::CampaignTrial(ref t) = r.stage else {
            panic!()
        };
        assert_eq!(t.moves_most, 9);
        assert!(r.rite(s).is_err());
        assert_eq!(r.xp, 0);
        let mut crossing = chapter(JourneyPath::Arcana, 1);
        crossing.stage = Stage::Trial(trials::Trial::new(1));
        let s = if crossing.reversed_rite() {
            "lrxlrjlrj"
        } else {
            "lrjlrxlrj"
        };
        let first = crossing.rite(s).unwrap();
        assert_eq!(first.rewards[0].xp, 12);
        assert!(first.unlock.is_some());
        assert!(crossing.rite(s).is_err());
        crossing.practice_trial().unwrap();
        assert!(crossing.rite(s).unwrap().rewards.is_empty());
        assert_eq!(crossing.xp, 12);
    }

    #[test]
    fn changing_the_past_changes_the_guardian_even_after_reload() {
        for (trace, ward, attack) in [("lrl0", 0, 2), ("lrl1", 5, 0)] {
            let mut r = chapter(JourneyPath::Kybalion, 6);
            let before = r.clone();
            assert!(r.rite("lrl4").is_err());
            assert_eq!(r, before);
            assert_eq!(r.rite(trace).unwrap().rewards[0].xp, 16);
            assert!(r.rite(trace).is_err());
            r.practice_trial().unwrap();
            assert!(r.rite("rrr0").unwrap().rewards.is_empty());
            assert_eq!(r.xp, 16);
            let mut saved: Run =
                rmp_serde::from_slice(&rmp_serde::to_vec_named(&r).unwrap()).unwrap();
            saved.step = saved
                .road()
                .iter()
                .position(|node| *node == Node::Guardian)
                .unwrap() as u8;
            saved.boons = Boons::default();
            saved.arrive();
            let Stage::Fight(f) = saved.stage else {
                panic!()
            };
            assert_eq!(f.block, ward);
            assert_eq!(f.prepared, attack);
        }
    }
}
