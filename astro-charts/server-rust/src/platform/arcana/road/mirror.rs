//! Content revision seven. All persistent additions have defaults so a saved
//! road never rerolls its cast, route, choices or current fight after an update.
use super::super::gifts;
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Memory {
    pub(super) technique: Option<String>,
    pub(super) copied: Option<Card>,
    pub(super) preserved: bool,
    pub(super) reflection: bool,
    pub(super) before: Option<Box<Stage>>,
    pub(super) rewound: bool,
    #[serde(default)]
    pub(super) practicing: bool,
    pub(super) adverse: Vec<(String, u16)>,
}

pub(in crate::platform::arcana) fn mastery(path: JourneyPath, chapter: u8) -> u8 {
    (match path {
        JourneyPath::Kabbalah => 200,
        JourneyPath::Kybalion => 220,
        JourneyPath::Arcana => 180,
    }) + chapter
}

impl Run {
    pub(in crate::platform::arcana) fn mirror_journey(
        kit: Kit,
        chapter: u8,
        sky: Sky,
        seed: u64,
        path: JourneyPath,
    ) -> Self {
        let mut run = Self::tarot_journey(kit, chapter, sky, seed, path);
        run.content_revision = 7;
        if path == JourneyPath::Arcana {
            // The second and third realms still end with their own guardian.
            if run.chapter > 6 && !run.chapter.is_multiple_of(3) {
                run.cast.guardian =
                    foes::GUARDIANS_EXTENDED[usize::from(run.chapter - 1) % 4] as u8;
            }
            if run.has_twin() && usize::from(run.cast.elite) == foes::TWIN {
                run.cast.elite = foes::SENTINEL as u8;
            }
        }
        run.arrive();
        run
    }
    pub(in crate::platform::arcana) fn modern_road(&self) -> bool {
        self.content_revision >= 7
            && self.kind == Kind::Journey
            && self.journey_path == JourneyPath::Arcana
    }
    pub(super) fn has_twin(&self) -> bool {
        self.modern_road() && self.chapter % 6 == 1
    }
    pub(super) fn node_at(&self, at: usize) -> Node {
        let base = self.road().get(at).copied().unwrap_or(Node::End);
        if self.content_revision == 9 && self.modern_road() && at == 7 && self.trail.secret {
            return Node::Third;
        }
        if !self.modern_road() || self.content_revision == 9 {
            return base;
        }
        match at {
            4 if self.has_twin() => Node::Echo(false),
            17 if self.has_twin() => Node::Tale,
            // Keep the traveler's two linked encounters intact. On other
            // routes, alternate a rediscovered tale with the early gamble.
            4 if self.road_variant != 2 && self.chapter.is_multiple_of(2) => Node::Tale,
            17 if self.road_variant != 2 && !self.chapter.is_multiple_of(2) => Node::Tale,
            _ => base,
        }
    }
    pub(super) fn guest(&self, index: usize) -> usize {
        foes::COMMON_EXTENDED
            .iter()
            .copied()
            .cycle()
            .skip(usize::from(self.chapter) + usize::from(self.road_variant))
            .filter(|id| !self.cast.foes.contains(&(*id as u8)))
            .nth(index)
            .unwrap_or(foes::ECHO)
    }
    pub(super) fn ordinary_fork(&self) -> usize {
        if self.modern_road() {
            self.guest(1)
        } else {
            usize::from(self.cast.foes[2])
        }
    }
    pub(super) fn configure_fight(&self, fight: &mut Fight) {
        fight.mirror_rules = self.content_revision >= 7;
        if self.content_revision != 9 && self.modern_road() && matches!(self.step, 5 | 8) {
            fight.foe.omen = Some((self.cast.guardian, self.step == 8));
        }
        if !self.has_twin() {
            return;
        }
        if self.first_encounter() {
            fight.foe.recording = true;
        }
        if self.rematch() && self.memory.preserved {
            fight.foe.recorded = self.memory.copied;
            fight.foe.reflection = self.memory.reflection;
        }
    }
    pub(in crate::platform::arcana) fn mirror_note(&self) -> Option<String> {
        if let Stage::Fight(f) = &self.stage
            && f.foe.step == 0
            && let Some((guardian, second)) = f.foe.omen
        {
            let name = foes::SORTS.get(usize::from(guardian))?.name;
            return Some(if second {
                format!("{name} repeats this move at half Health.")
            } else {
                format!("{name} opens with this move.")
            });
        }
        if !self.has_twin() {
            return None;
        }
        let name = self
            .memory
            .technique
            .as_deref()
            .unwrap_or("your first move");
        if self.step == (if self.content_revision == 9 { 5 } else { 9 })
            && self.memory.preserved
            && !self.practicing()
        {
            return Some("Solve this trial to reflect the Twin’s first hit for 5.".into());
        }
        let Stage::Fight(f) = &self.stage else {
            return None;
        };
        if self.first_encounter() {
            return Some(if f.foe.recorded.is_some() {
                format!("The Twin caught {name} in the glass.")
            } else {
                "The apprentice remembers your opening move.".into()
            });
        }
        if !self.rematch() || !self.memory.preserved || f.foe.step != 0 {
            return None;
        }
        Some(if f.foe.interrupted {
            "The reflection broke. No reply this turn.".into()
        } else if f.foe.reflecting {
            "Reflection armed · Counter 5".into()
        } else if f.foe.reflection {
            format!("{name} returns · Your trial grants Counter 5.")
        } else if f.energy < self.kit.energy_cap() {
            format!("The Twin will echo {name}.")
        } else {
            format!("Echo of {name} · Guard counters for 5. Open with another family to cancel.")
        })
    }
    pub(in crate::platform::arcana) fn practicing(&self) -> bool {
        self.memory.practicing
    }
    pub(super) fn practice_trial(&mut self) -> Result<Step, Refused> {
        if self.content_revision < 7 {
            return Err(Refused::NoSuchChoice);
        }
        self.stage = match &self.stage {
            Stage::CampaignTrial(t) if t.finished() => Stage::CampaignTrial(t.fresh()),
            Stage::Trial(t) if t.finished() => Stage::Trial(t.fresh()),
            _ => return Err(Refused::NoSuchChoice),
        };
        self.memory.practicing = true;
        self.memory.before = None;
        self.memory.rewound = false;
        self.event_told = None;
        Ok(Step::default())
    }
    pub(super) fn remember_trial(&mut self, finished: bool) {
        if self.content_revision >= 7 && !finished && !self.memory.rewound {
            self.memory.before = Some(Box::new(self.stage.clone()));
        } else {
            self.memory.before = None;
        }
    }
    pub(in crate::platform::arcana) fn can_rewind(&self) -> bool {
        self.content_revision >= 7
            && !self.memory.rewound
            && self.memory.before.is_some()
            && self.outcome.is_none()
            && match &self.stage {
                Stage::Trial(t) => !t.finished(),
                Stage::CampaignTrial(t) => !t.finished(),
                _ => false,
            }
    }
    pub(super) fn record_transit(&mut self, effect: &rules::TransitEffect) {
        if effect.status != rules::SkyStatus::Applied || effect.delta == 0 {
            return;
        }
        let adverse = match effect.stat {
            "pressure" | "enemyCounter" | "enemyDamage" | "foeBlock" | "foeHeal" => {
                effect.delta > 0
            }
            _ => effect.delta < 0,
        };
        if !adverse {
            return;
        }
        if let Some((_, count)) = self
            .memory
            .adverse
            .iter_mut()
            .find(|(id, _)| *id == effect.effect_id)
        {
            *count = count.saturating_add(1);
        } else {
            self.memory.adverse.push((effect.effect_id.clone(), 1));
        }
    }
    pub(super) fn adverse_hint(&self) -> Option<String> {
        let (id, count) = self.memory.adverse.iter().max_by_key(|(_, n)| *n)?;
        let transit = self.kit.transits.iter().find(|t| t.id() == *id)?;
        Some(format!(
            "{} affected you {}×. {}",
            transit.name(),
            count,
            transit.response()
        ))
    }
    pub(in crate::platform::arcana) fn ingredient(&self) -> Option<Charm> {
        let pool = self.on_offer();
        pool.iter()
            .copied()
            .find(|c| gifts::completes(*c, &self.kit))
            .or_else(|| {
                pool.into_iter()
                    .find(|c| gifts::RECIPES.iter().any(|r| r.ingredients.contains(c)))
            })
    }
    pub(in crate::platform::arcana) fn recipe_hint(&self) -> Option<String> {
        if self.content_revision < 7 || !matches!(self.stage, Stage::Forge | Stage::Offer(_)) {
            return None;
        }
        let mut closest = None;
        for recipe in &gifts::RECIPES {
            if self.kit.evolutions.contains(&recipe.evolution) {
                continue;
            }
            let [a, b] = recipe.ingredients;
            match (self.kit.has(a), self.kit.has(b)) {
                (true, true) => return Some(format!("{} ready at the forge", recipe.name)),
                (true, false) | (false, true) if closest.is_none() => {
                    let missing = if self.kit.has(a) { b } else { a };
                    closest = Some(format!(
                        "{} needs {}",
                        recipe.name,
                        trinket_of(missing).name
                    ));
                }
                _ => {}
            }
        }
        closest
    }
    /// Both display and commit read this exact list. Original indices still
    /// identify upgrades even if a useless post-camp option has been removed.
    pub(in crate::platform::arcana) fn forge(&self) -> Vec<(usize, gifts::Choice)> {
        let mut choices: Vec<_> = gifts::choices(&self.kit)
            .into_iter()
            .enumerate()
            .filter(|(_, c)| {
                self.content_revision < 7
                    || c.ingredients != [Charm::RestingCup]
                    || self
                        .road()
                        .iter()
                        .skip(usize::from(self.step) + 1)
                        .any(|n| *n == Node::Camp)
            })
            .collect();
        if self.content_revision >= 7
            && self.hp > 4
            && !choices.iter().any(|(_, c)| c.kind == "evolution")
            && let Some(recipe) = gifts::RECIPES
                .iter()
                .filter(|r| !self.kit.evolutions.contains(&r.evolution))
                .max_by_key(|r| r.ingredients.iter().filter(|c| self.kit.has(**c)).count())
        {
            let needed: Vec<_> = recipe
                .ingredients
                .iter()
                .copied()
                .filter(|c| !self.kit.has(*c))
                .collect();
            let price = if needed.len() == 1 { 4 } else { 7 };
            if self.hp > price {
                choices.push((
                    usize::MAX,
                    gifts::Choice {
                        kind: "bind",
                        id: recipe.id.into(),
                        name: format!("Bind {}", recipe.name),
                        text: format!(
                            "Pay {price} Health to gain the missing gifts and evolve now. {}",
                            recipe.text
                        ),
                        ingredients: needed,
                    },
                ));
            }
        }
        choices
    }
    pub(super) fn apply_forge(&mut self, index: usize, gift: &gifts::Choice) -> bool {
        if gift.kind != "bind" {
            return gifts::apply(&mut self.kit, index);
        }
        let Some(recipe) = gifts::RECIPES.iter().find(|r| r.id == gift.id) else {
            return false;
        };
        let price = if gift.ingredients.len() == 1 { 4 } else { 7 };
        if self.hp <= price || self.kit.evolutions.contains(&recipe.evolution) {
            return false;
        }
        self.hp -= price;
        self.kit.charms.extend_from_slice(&gift.ingredients);
        self.kit.evolutions.push(recipe.evolution);
        true
    }
}
