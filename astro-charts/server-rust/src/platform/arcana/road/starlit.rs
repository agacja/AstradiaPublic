//! A twelve stop journey. Every detour, reaction and fight is bound to the
//! original sky and serialized with the run. No client supplies effect values.
use super::*;
#[cfg(test)]
mod tests;
use crate::platform::arcana::rules::{What, arena::Arena};
use serde_json::Value;

pub(super) const STOPS: [Node; 13] = [
    Node::Battle(0),
    Node::Offer,
    Node::Echo(false),
    Node::Battle(1),
    Node::Camp,
    Node::Trial,
    Node::Elite,
    Node::Route,
    Node::Forge,
    Node::Battle(0),
    Node::Chance,
    Node::Guardian,
    Node::End,
];

const fn route(story: bool, early_tree: bool) -> [Node; 13] {
    let mut result = STOPS;
    if story {
        result[2] = Node::Tale;
    }
    if early_tree {
        result[4] = Node::Trial;
        result[5] = Node::Camp;
    }
    result
}
const ROADS: [[Node; 13]; 4] = [
    STOPS,
    route(true, false),
    route(false, true),
    route(true, true),
];

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Fate {
    pub(super) keepsake: bool,
    pledged: bool,
    pub(super) armed: bool,
    seed: u8,
    /// Opt in at creation. A resumed journey must keep its original tuning.
    #[serde(default)]
    first_light: bool,
}
impl Run {
    pub(in crate::platform::arcana) fn starlit_journey(
        kit: Kit,
        chapter: u8,
        sky: Sky,
        seed: u64,
        path: JourneyPath,
        met: &[i16],
    ) -> Self {
        let mut r = Self::moon_journey(kit, chapter, sky, seed, path);
        r.content_revision = 9;
        r.fate.seed = (seed % 113) as u8;
        r.fate.first_light = chapter == 1 && path == JourneyPath::Arcana;
        r = r.recall(met);
        r.arrive();
        r
    }
    pub(in crate::platform::arcana) fn responsive(mut self) -> Self {
        if self.kind != Kind::Journey {
            self.content_revision = 9;
            if let Stage::Fight(f) = &mut self.stage {
                f.arena = Some(Box::default());
            }
        }
        self
    }
    pub(super) fn starlit_road(&self) -> &'static [Node] {
        // A recorded spell needs its mirror before the Tree. Elsewhere the
        // seed can bring forward the puzzle and draw a road tale instead.
        if self.has_twin() {
            return &STOPS;
        }
        let story = usize::from(!self.fate.seed.is_multiple_of(3));
        let early_tree = usize::from(self.fate.seed.is_multiple_of(2));
        &ROADS[story + 2 * early_tree]
    }
    pub(super) fn first_encounter(&self) -> bool {
        self.step == if self.content_revision == 9 { 0 } else { 2 }
    }
    pub(super) fn rematch(&self) -> bool {
        self.step == if self.content_revision == 9 { 9 } else { 11 }
    }
    fn chart_has(&self, contact: (u8, u8, u8)) -> bool {
        self.kit.transits.iter().any(|t| {
            let a = t.aspect;
            t.valid() && (a.planet, a.point, a.kind) == contact
        })
    }
    pub(super) fn first_light(&self) -> bool {
        self.content_revision == 9
            && self.fate.first_light
            && self.modern_road()
            && self.chapter == 1
    }
    pub(super) fn field_opening(&self, f: &mut Fight) {
        if self.content_revision != 9 {
            return;
        }
        if self.kind != Kind::Journey {
            f.arena = Some(Box::default());
            return;
        }
        let pet = self.kit.companion.as_ref().map(|p| p.kind);
        let seed = self.fate.seed.wrapping_add(self.step);
        let mut a = Arena {
            first_light: self.first_light(),
            wolf: pet == Some(companions::Kind::FullMoonWolf),
            moth: pet == Some(companions::Kind::NewMoonMoth),
            seed,
            fire: self.chart_has((4, 0, 3)),
            fog: self.chart_has((8, 2, 2)),
            locked: self.chart_has((6, 1, 2)),
            storm: self.chart_has((7, 4, 4)),
            guest: self.chart_has((9, 3, 0)) && !self.fate.pledged,
            ghost: self.fate.armed,
            ..Default::default()
        };
        let arc = self.modern_road();
        let mut quiet = vec![];
        // The second battle is a pair and the elite has two distinct escorts.
        let count = if arc && self.step == 6 {
            2
        } else if arc && self.step == 3 || !arc && self.step == 6 {
            1
        } else {
            0
        };
        for i in 0..count {
            let candidates = [foes::MOTH, foes::WISP, foes::ECHO, foes::DOUBT, foes::SHADE];
            let Some(sort) = candidates
                .iter()
                .copied()
                .cycle()
                .skip(usize::from(seed) + i)
                .take(candidates.len())
                .find(|&id| id != f.foe.sort && !a.wings.iter().any(|w| w.sort == id))
            else {
                break;
            };
            let mut enemy = Foe::new(sort, 100, 0);
            enemy.hp = if count == 1 { 4 } else { 3 };
            enemy.max_hp = enemy.hp;
            a.wings.push(enemy);
        }
        if a.first_light && count == 1 && !a.wings.is_empty() {
            a.arrival = Some(f.round);
        }
        a.veil = a.moth && !a.wings.is_empty();
        if arc && self.step == 9 && !self.has_twin() {
            if self.node_at(2) == Node::Tale {
                if self.fate.keepsake {
                    f.shield(4, &mut quiet);
                    a.message = Some("The silver thread weaves 4 Shield".into());
                } else {
                    f.ready(2, &mut quiet);
                    a.message = Some("The red thread sparks · +2 Attack".into());
                }
            } else if self.fate.keepsake {
                f.shield(5, &mut quiet);
                f.ready(2, &mut quiet);
                a.message = Some("The bird returns your kindness · 5 Shield and +2 Attack".into());
            } else {
                f.foe.block = (f.foe.block + 3).min(14);
                a.message = Some("The keeper wears your broken key · 3 Shield".into());
            }
        }
        f.arena = Some(Box::new(a));
    }
    pub(in crate::platform::arcana) fn arena_view(&self) -> Option<Value> {
        if let Stage::Fight(f) = &self.stage {
            f.field_wire(&self.kit)
        } else {
            None
        }
    }
    pub(super) fn extra_foes(&self) -> usize {
        if let Stage::Fight(f) = &self.stage {
            f.arena.as_ref().map_or(0, |a| a.wings.len())
        } else {
            0
        }
    }
    pub(super) fn chain_lightning(&mut self, damage: i16, _events: &mut Vec<Event>) {
        if let Stage::Fight(f) = &mut self.stage
            && let Some(a) = &mut f.arena
        {
            for i in (0..a.wings.len()).rev() {
                a.impact(i, damage);
            }
            a.message = Some("Lightning forks through the whole formation".into());
        }
    }
    pub(in crate::platform::arcana) fn interact(&mut self, s: &str) -> Result<Step, Refused> {
        if self.outcome.is_some() {
            return Err(Refused::Over);
        }
        if self.content_revision != 9 {
            return self.weave(s);
        }
        if self.kind != Kind::Journey
            && !s.starts_with("pulse.")
            && !(self.shared_hand() && s.starts_with("spell."))
        {
            return Err(Refused::NotNow);
        }
        let mut next = self.clone();
        let action = match s.split_once('.') {
            Some(("pulse", v)) => next.pulse(v),
            Some(("rites", v)) => next.rite(v),
            Some(("spell", v)) => next.spellcraft(v),
            Some(("secret", v)) => next.secret(v),
            _ => next.weave(s),
        }?;
        *self = next;
        Ok(action)
    }
    fn pulse(&mut self, command: &str) -> Result<Step, Refused> {
        let Stage::Fight(f) = &mut self.stage else {
            return Err(Refused::NotNow);
        };
        if f.over.is_some() {
            return Err(Refused::Over);
        }
        let mut result = Step::default();
        let attacking = f.coming(&self.kit).0.hits > 0;
        let mut a = f.arena.take().ok_or(Refused::NotNow)?;
        let out = &mut result.events;
        let mut reaction = false;
        let note = match command {
            "chains" if a.locked => {
                a.locked = false;
                let before = f.block;
                f.shield(3, out);
                f.opening_ward(3);
                let eased = f.ease(1, out);
                a.message = Some(format!(
                    "Chains broken · +{} Shield{}",
                    f.block - before,
                    if eased > 0 { " · −1 Stress" } else { "" }
                ));
                ""
            }
            "storm" if a.storm && a.formation(f.round) != 0 && a.storm_spent != f.round => {
                a.storm_spent = f.round;
                f.ready(2, out);
                "Caught the opening · +2 Attack"
            }
            "moth" if a.veil && a.moth => {
                a.veil = false;
                f.companion_used = true;
                if !a.wings.is_empty() {
                    a.impact(0, 2);
                }
                "The moth reveals the ambush · 2 damage"
            }
            "visitor" if a.guest && !a.gift && f.hp > 3 && !self.fate.pledged => {
                f.hp -= 3;
                rules::tell(out, What::Hurt, 3);
                a.gift = true;
                a.ghost = true;
                self.fate.pledged = true;
                self.fate.armed = true;
                "The visitor will catch one fatal blow"
            }
            "glass0" | "glass1" if a.fog => {
                let real = command
                    == if a.reflection(f.round) == 0 {
                        "glass0"
                    } else {
                        "glass1"
                    };
                a.fog = false;
                if real {
                    f.reveal_shadow(&self.kit, out);
                    f.foe.weak = true;
                    f.shield(3, out);
                    f.opening_ward(3);
                    rules::tell(out, What::FoeWeak, 1);
                    "Fog lifted · Enemy weakened · 3 Shield"
                } else {
                    "The phantom melts away"
                }
            }
            _ if a.answered == f.round || a.reactions == Some(0) => {
                return Err(Refused::NoSuchChoice);
            }
            other => {
                reaction = true;
                match other {
                    "catch" => {
                        f.ready(2, out);
                        a.dodge = 1;
                        "Star caught · +2 Attack"
                    }
                    "evade" if !attacking => {
                        f.shield(3, out);
                        f.opening_ward(3);
                        "Ward · 3 Shield that can carry over"
                    }
                    "reflect" if !attacking => {
                        f.gain_grace(1, out);
                        f.ready(1, out);
                        "Charged · +1 Special and +1 Attack"
                    }
                    "evade" => {
                        a.dodge = 4;
                        "Sidestep · evade up to 4 damage"
                    }
                    "wolf" if a.wolf && attacking && !a.wolf_spent => {
                        a.wolf_spent = true;
                        a.dodge = 99;
                        f.companion_used = true;
                        "The wolf intercepts the lead spell"
                    }
                    "reflect" => {
                        a.dodge = 2;
                        f.tarot_counter(3, out);
                        "Reflected · evade 2 and counter for 3"
                    }
                    "sever" if !f.tarot_delay && !f.foe.interrupted && !a.severed => {
                        a.severed = true;
                        f.tarot_delay = true;
                        f.action_taken = true;
                        "Interrupted · the lead foe loses this move"
                    }
                    "miss" => "The star slips away · your turn continues",
                    "wing0" | "wing1" if !a.veil => {
                        let i = usize::from(other == "wing1");
                        if i >= a.wings.len() {
                            return Err(Refused::NoSuchChoice);
                        }
                        a.impact(i, 4);
                        ""
                    }
                    _ => return Err(Refused::NoSuchChoice),
                }
            }
        };
        if reaction {
            a.answered = f.round;
            if command != "miss"
                && let Some(left) = a.reactions.as_mut()
            {
                *left = left.saturating_sub(1);
            }
        }
        // Original responsive duels translated dodges to Shield. The shared
        // hand consumes dodge per hit, independently of Shield swaps.
        if f.rival.is_some() && !f.mirror_rules && a.dodge > 0 {
            f.shield(a.dodge, out);
            a.dodge = 0;
        }
        if !note.is_empty() {
            a.message = Some(note.into());
        }
        f.arena = Some(a);
        Ok(result)
    }
    pub(super) fn starlit_scene(&self) -> Option<RoadEncounter> {
        if self.content_revision != 9 || !self.modern_road() {
            return None;
        }
        let row = |title, text: &str| RoadChoice {
            title,
            text: text.into(),
            enabled: true,
            odds: None,
        };
        let scene = match self.stage {
            Stage::Echo(false) if !self.has_twin() => RoadEncounter {
                title: "A bird in brass",
                text: "A tiny brass bird is wound so tight its wings tremble.",
                choices: vec![
                    row("Turn the key", "Free the bird. It may remember you."),
                    row(
                        "Break the key",
                        "Gain 2 Special charges. The keeper takes the pieces.",
                    ),
                ],
            },
            Stage::Route => RoadEncounter {
                title: "The hour seller",
                text: "A woman counts your footsteps. Her shadow points downstairs.",
                choices: vec![
                    row("Take the stairs", "Find an ingredient for the forge."),
                    row("Rest by the clock", "Recover up to 5 Health."),
                ],
            },
            Stage::Chance => {
                let hard = self
                    .kit
                    .transits
                    .iter()
                    .any(|t| t.valid() && matches!(t.aspect.kind, 2 | 4));
                let (title, text) = if hard {
                    (
                        "The black halo",
                        "A crack opens in the sky. A second crown waits inside.",
                    )
                } else if self.fate.seed.is_multiple_of(2) {
                    (
                        "The falling crown",
                        "Two stars fall. You can catch only one.",
                    )
                } else {
                    (
                        "The last constellation",
                        "The lanterns go dark. Two stars stay lit.",
                    )
                };
                RoadEncounter {
                    title,
                    text,
                    choices: vec![
                        row(
                            "Catch the red star",
                            if hard {
                                "Difficult sky · start with 4 Attack and 1 Special charge."
                            } else {
                                "Start with 3 stored Attack."
                            },
                        ),
                        row(
                            "Catch the blue star",
                            if hard {
                                "Difficult sky · restore 5 Health and start with 5 Shield."
                            } else {
                                "Restore 3 Health and start with 4 Shield."
                            },
                        ),
                    ],
                }
            }
            _ => return None,
        };
        Some(scene)
    }
    pub(super) fn crossroads(&mut self, pick: u8) -> Result<Step, Refused> {
        let shown = self.starlit_scene().ok_or(Refused::NotNow)?;
        let c = shown
            .choices
            .get(usize::from(pick))
            .ok_or(Refused::NoSuchChoice)?;
        let note = match self.stage {
            Stage::Echo(false) => {
                self.fate.keepsake = pick == 0;
                if pick == 1 {
                    self.take(Gain::Grace(2));
                }
                c.text.clone()
            }
            Stage::Route if pick == 0 => {
                if let Some(charm) = self.ingredient() {
                    self.take(Gain::Charm(charm));
                    format!("The clock drops {}.", trinket_of(charm).name)
                } else {
                    self.take(Gain::Block(3));
                    "The clock gives you 3 Shield.".into()
                }
            }
            Stage::Route => {
                self.take(Gain::Heal(5));
                c.text.clone()
            }
            Stage::Chance => {
                let difficult = self
                    .kit
                    .transits
                    .iter()
                    .any(|t| t.valid() && matches!(t.aspect.kind, 2 | 4));
                if pick == 0 {
                    self.take(Gain::Prepared(if difficult { 4 } else { 3 }));
                    if difficult {
                        self.take(Gain::Grace(1));
                    }
                } else {
                    self.take(Gain::Heal(if difficult { 5 } else { 3 }));
                    self.take(Gain::Block(if difficult { 5 } else { 4 }));
                }
                c.text.clone()
            }
            _ => return Err(Refused::NotNow),
        };
        self.finish_event(shown.title, note)
    }
}
