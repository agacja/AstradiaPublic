//! The optional actions on revision eight roads. Encounters run locally at
//! input speed. Only the server replays the inputs and applies their effects.
use super::*;
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Trail {
    pub(super) found: u32,
    mastered: u32,
    pub(super) bond: u8,
    pub(super) relic: bool,
    ally: bool,
    pub(super) secret: bool,
    messenger: bool,
    pub(super) rune: u8,
    #[serde(default)]
    pub(super) fragments: u8,
    pub(super) note: Option<(u8, String)>,
}

const SPELLS: [Tactic; 8] = [
    Tactic::Fireball,
    Tactic::LifeDrain,
    Tactic::DestinySwap,
    Tactic::TarotTower,
    Tactic::TarotHighPriestess,
    Tactic::TarotWheel,
    Tactic::TarotStar,
    Tactic::TarotHangedMan,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ending {
    Shatter,
    Ally,
    Slip,
}

fn duel(trace: &str, wolf: bool) -> Option<Ending> {
    let (mut ward, mut seals, mut lives) = (0, 4i8, 3);
    let (mut incoming, mut charged, mut rebound) = (false, false, false);
    let mut result = None;
    for action in trace.bytes() {
        if result.is_some() {
            return None;
        }
        match (incoming, action) {
            (false, b'w') if ward == 0 => {
                ward = 1;
                rebound = false;
            }
            (false, b'd') if charged => result = Some(Ending::Ally),
            (false, b't' | b'r') if action == b't' || rebound => {
                seals -= if action == b'r' {
                    3
                } else if charged {
                    2
                } else {
                    1
                };
                charged = false;
                rebound = false;
                incoming = true;
                if seals <= 0 {
                    result = Some(Ending::Shatter)
                }
            }
            (true, b'c') => {
                incoming = false;
                charged = true;
                rebound = true;
            }
            (true, b'm') => {
                incoming = false;
                if ward == 1 {
                    ward = 2;
                    charged = wolf
                } else {
                    lives -= 1;
                    if lives == 0 {
                        result = Some(Ending::Slip)
                    }
                }
            }
            _ => return None,
        }
    }
    result
}

type OptionRow = (&'static str, &'static str, &'static str);
struct Door {
    id: &'static str,
    title: &'static str,
    clue: &'static str,
    options: Vec<OptionRow>,
}

impl Run {
    pub(in crate::platform::arcana) fn moon_journey(
        kit: Kit,
        chapter: u8,
        sky: Sky,
        seed: u64,
        path: JourneyPath,
    ) -> Self {
        let mut r = Self::mirror_journey(kit, chapter, sky, seed, path);
        r.content_revision = 8;
        r.trail.rune = (seed % 6) as u8;
        r
    }
    fn active_trail(&self) -> bool {
        matches!(self.content_revision, 8 | 9)
            && self.kind == Kind::Journey
            && self.outcome.is_none()
            && self.step < 32
    }
    // Codes 150–152 are distinct from bestiary, tales, trials and charm pairs.
    // The existing codex commit merges these once, when a road ends.
    pub(in crate::platform::arcana) fn recall(mut self, codex: &[i16]) -> Self {
        self.recall_secrets(codex);
        for index in 0..3 {
            if codex.contains(&(150 + index)) {
                self.trail.fragments |= 1 << index;
            }
        }
        self
    }

    pub(super) fn find_fragment(&mut self) {
        if self.journey_path != JourneyPath::Arcana {
            return;
        }
        let index = (self.chapter.saturating_sub(1) / 6).min(2);
        self.trail.fragments |= 1 << index;
        if !self.met.contains(&(150 + index)) {
            self.met.push(150 + index);
        }
    }
    pub(super) fn slot(&self) -> u32 {
        1u32.checked_shl(u32::from(self.step)).unwrap_or_default()
    }
    // The enemy after the merchant echoes the guardian's second phase.
    // Weak and Counter expire on a non-attacking move, so preview the same
    // opening as the foe and carry a ward into turn two instead.
    fn guardian_attacks(&self, second: bool) -> bool {
        let Some(foes::Sort {
            mind: foes::Mind::Turns(first, last),
            ..
        }) = foes::SORTS.get(usize::from(self.cast.guardian))
        else {
            return false;
        };
        (if second { last } else { first })
            .first()
            .is_some_and(|intent| intent.hits > 0)
    }
    fn hour_ward(&self) -> bool {
        self.content_revision == 8
            && self.modern_road()
            && self.step == 8
            && self.trail.found & (1 << 6) != 0
            && !self.guardian_attacks(true)
    }
    pub(super) fn trail_opening(&self, f: &mut Fight) {
        if !self.active_trail() {
            return;
        }
        let mut quiet = Vec::new();
        if self.kit.companion.is_some() {
            if self.trail.bond >= 2 {
                f.shield(1, &mut quiet)
            }
            if self.trail.bond >= 4 {
                f.ready(1, &mut quiet)
            }
        }
        if self.content_revision == 9 {
            self.secret_opening(f);
        } else if self.trail.relic && self.won >= 2 {
            f.ready(1, &mut quiet)
        }
        if self.hour_ward() {
            f.opening_ward(5);
        }
        if self.node() == Node::Guardian {
            if self.trail.ally {
                if self.guardian_attacks(false) {
                    f.counter = f.counter.max(5);
                } else {
                    f.shield(5, &mut quiet);
                    f.opening_ward(5);
                }
            }
            if self.trail.messenger {
                f.tarot_veil = 2
            }
        }
    }
    fn can_master(&self) -> bool {
        self.content_revision == 8
            && self.active_trail()
            && matches!(self.stage, Stage::Fight(_))
            && self.trail.mastered & self.slot() == 0
    }
    pub(in crate::platform::arcana) fn mastery_options(&self, options: &mut Value) {
        if !self.can_master() {
            return;
        }
        let Some(list) = options.as_array_mut() else {
            return;
        };
        for item in list {
            if item["enabled"] == true
                && let Some(spell) = SPELLS.iter().find(|t| item["id"] == t.id())
            {
                item["mastery"] = format!("mastery:{}", spell.id()).into();
                let effect = if *spell == Tactic::DestinySwap {
                    "Store 1 Attack and copy the next visible enemy hit as Counter (up to 5) if combat continues."
                } else {
                    "Store 1 Attack if combat continues. Up to 4 stored."
                };
                item["masteryText"] = effect.into();
            }
        }
    }
    pub(in crate::platform::arcana) fn master_cast(
        &mut self,
        spell: Tactic,
    ) -> Result<Step, Refused> {
        if !self.can_master() || !SPELLS.contains(&spell) {
            return Err(Refused::NoSuchChoice);
        }
        let slot = self.slot();
        let mut result = self.tactical_turn(spell)?;
        self.trail.mastered |= slot;
        if self.slot() == slot
            && self.outcome.is_none()
            && let Stage::Fight(f) = &mut self.stage
        {
            f.ready(1, &mut result.events);
            if spell == Tactic::DestinySwap && !f.intent_obscured(&self.kit) {
                let (_, hits) = f.coming(&self.kit);
                let stolen = hits.first().copied().unwrap_or_default().clamp(0, 5);
                f.tarot_counter(stolen, &mut result.events);
                if stolen > 0 {
                    self.trail.note = Some((
                        self.step,
                        format!("Destiny Swap · Counter {} ready", f.counter),
                    ))
                }
            }
        }
        Ok(result)
    }
    fn sky_door(&self) -> Option<(&'static str, &'static str)> {
        self.kit
            .transits
            .iter()
            .filter(|t| t.valid())
            .find_map(|t| {
                let a = t.aspect;
                Some(match (a.planet, a.point, a.kind) {
                    (8, 2, 2) => ("fog", "Neptune square Mercury"),
                    (4, 0, 3) => ("fire", "Mars trine Sun"),
                    (6, 1, 2) => ("chains", "Saturn square Moon"),
                    (9, 3, 0) => ("visitor", "Pluto conjunct Venus"),
                    (7, 4, 4) => ("storm", "Uranus opposite Mars"),
                    _ => return None,
                })
            })
    }
    // Offer a ward whenever there is no visible attack. Never base the
    // displayed reward on a hidden damage amount or an obscured forecast.
    fn offer_ward(&self) -> bool {
        matches!(&self.stage, Stage::Fight(f) if f.intent_obscured(&self.kit) || f.coming(&self.kit).1.is_empty())
    }
    fn door(&self) -> Option<Door> {
        if !self.active_trail() || self.trail.found & self.slot() != 0 {
            return None;
        }
        if self.content_revision == 9 && !matches!(&self.stage, Stage::Fight(_)) {
            return None;
        }
        let arc = self.journey_path == JourneyPath::Arcana;
        let moth = self
            .kit
            .companion
            .as_ref()
            .is_some_and(|p| p.kind == companions::Kind::NewMoonMoth);
        let (id, title, clue, options) = match &self.stage {
            Stage::Offer(_) if self.step == 1 => {
                let (id, title, clue) = match self.chapter {
                    1..=6 => (
                        "mirror",
                        "The drowned door",
                        "Your reflection knocks from the other side.",
                    ),
                    7..=12 => (
                        "cascade",
                        "Behind the falls",
                        "The water runs upwards here.",
                    ),
                    _ => (
                        "portrait",
                        "The empty frame",
                        "Someone inside the painting taps the glass.",
                    ),
                };
                let mut options = vec![("spring", "Drink", "Heal up to 2 · Start with 2 Shield")];
                if self.hp > 2 {
                    options.push((
                        "relic",
                        "Take the thorn",
                        "Pay 2 Health · After two wins, start fights with +1 Attack",
                    ));
                }
                (id, title, clue, options)
            }
            Stage::Offer(_) if arc && self.step == 6 && self.grace > 0 => (
                "merchant",
                "The hour seller",
                "She buys time in bottles.",
                vec![(
                    "hour",
                    "Sell a charge",
                    if self.guardian_attacks(true) {
                        "Spend 1 Special charge · Weaken the next enemy and start with 3 Shield"
                    } else {
                        "Spend 1 Special charge · Start the next fight with 5 Shield that carries into turn two"
                    },
                )],
            ),
            Stage::Camp if self.kit.companion.is_some() => (
                "bond",
                "A familiar footfall",
                "Your companion has something to show you.",
                vec![(
                    "trust",
                    "Follow",
                    if self.trail.bond >= 4 {
                        "Full bond · Find 3 Shield for the next fight"
                    } else {
                        "Gain up to 2 bond · At 2, start with 1 Shield. At 4, add 1 Attack."
                    },
                )],
            ),
            Stage::Route
                if arc
                    && (self.trail.relic
                        || self.trail.ally
                        || moth
                        || self.trail.fragments == 7) =>
            {
                let clue = if self.trail.fragments == 7 {
                    "Three shards fit. The voice behind the door is yours."
                } else if moth {
                    "The moth settles on a third door."
                } else {
                    "A staircase winds down beneath the fork."
                };
                (
                    "hidden",
                    "The third gate",
                    clue,
                    vec![(
                        "descent",
                        "Descend",
                        "Fight the hidden guardian · Win an available forge ingredient and 4 Shield for the final battle",
                    )],
                )
            }
            Stage::Fight(f)
                if self.has_twin()
                    && self.step == if self.content_revision == 9 { 9 } else { 11 }
                    && self.memory.preserved
                    && f.round == 1
                    && f.played.is_empty() =>
            {
                (
                    "twin",
                    "The Mirror Below",
                    "She casts your spell before you do.",
                    vec![],
                )
            }
            Stage::Fight(f) if f.foe.turned && f.foe.sort().rank == foes::Rank::Guardian => (
                "rupture",
                "The second face",
                "A seam of light splits the guardian’s mask.",
                vec![(
                    "rupture",
                    "Break the seal",
                    if self.offer_ward() {
                        "Gain 6 Shield · Carry up to 6 into your next turn"
                    } else {
                        "Gain 3 Shield and ready Counter 3"
                    },
                )],
            ),
            Stage::Fight(f) if self.content_revision == 8 && self.won == 1 && f.round == 1 => {
                match self.sky_door().map(|x| x.0) {
                    Some("fog") => (
                        "fog",
                        "The false face",
                        "Only one reflection has a shadow.",
                        vec![(
                            "fog",
                            "Unmask",
                            if self.offer_ward() {
                                "Gain 4 Shield · Carry up to 4 into your next turn"
                            } else {
                                "Weaken the enemy and gain 2 Shield"
                            },
                        )],
                    ),
                    Some("chains") => (
                        "chains",
                        "Saturn’s chains",
                        "The links crack where moonlight touches them.",
                        vec![(
                            "chains",
                            "Break free",
                            if self.offer_ward() {
                                "Clear 1 Stress and gain 5 Shield · Carry up to 5 into your next turn"
                            } else {
                                "Gain 5 Shield and clear 1 Stress"
                            },
                        )],
                    ),
                    Some("storm") => (
                        "storm",
                        "The moving floor",
                        "The stones shift. Three sparks dance above them.",
                        vec![(
                            "storm",
                            "Ground the storm",
                            if self.offer_ward() {
                                "Gain 2 stored Attack and 2 Shield · Carry up to 2 Shield into your next turn"
                            } else {
                                "Gain 2 stored Attack and Counter 2"
                            },
                        )],
                    ),
                    Some("visitor") if f.hp > 3 => (
                        "visitor",
                        "The veiled guest",
                        "She asks for three drops of your blood.",
                        vec![(
                            "visitor",
                            "Invite her",
                            "Pay 3 Health · Take 2 less per hit for two guardian turns",
                        )],
                    ),
                    Some("fire") if f.played.contains(&Card::Strike) => (
                        "fire",
                        "A second sun",
                        "The first strike leaves a trail of fire.",
                        vec![("fire", "Ignite", "Gain 2 stored Attack")],
                    ),
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(Door {
            id,
            title,
            clue,
            options,
        })
    }
    pub(super) fn pattern(&self) -> [u8; 3] {
        const KEYS: [[u8; 3]; 6] = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        KEYS[(usize::from(self.trail.rune) + usize::from(self.step)) % KEYS.len()]
    }
    pub(in crate::platform::arcana) fn discovery(&self) -> Option<Value> {
        if self.kind != Kind::Journey || !matches!(self.content_revision, 8 | 9) {
            return None;
        }
        let sky = (self.content_revision == 8)
            .then(|| self.sky_door())
            .flatten();
        let opening = self.door().map(|door| {
            let source = sky
                .filter(|(id, _)| *id == door.id)
                .map(|(_, source)| source);
            let options = door
                .options
                .into_iter()
                .map(|(id, title, effect)| json!({"id": id, "title": title, "effect": effect}))
                .collect::<Vec<_>>();
            json!({
                "id": door.id,
                "title": door.title,
                "clue": door.clue,
                "pattern": self.pattern(),
                "source": source,
                "options": options,
            })
        });
        let opening = opening.or_else(|| self.secret_door());
        let message = self
            .trail
            .note
            .as_ref()
            .filter(|(at, _)| *at == self.step)
            .map(|(_, text)| text.as_str())
            .or_else(|| match self.node() {
                Node::Guardian if self.trail.ally => Some(if self.guardian_attacks(false) {
                    "The Twin returns · Counter 5"
                } else {
                    "The Twin returns · 5 Shield carries into turn two"
                }),
                Node::Battle(_) if self.hour_ward() => {
                    Some("A stolen hour · 5 Shield carries into turn two")
                }
                Node::Guardian if self.trail.messenger => {
                    Some("The guest returns · Two turns of protection")
                }
                Node::Battle(_)
                    if self.content_revision == 8 && self.trail.relic && self.won == 2 =>
                {
                    Some("The thorn blooms · +1 stored Attack each battle")
                }
                Node::Third if self.trail.secret => Some("Defeat the keeper to take its ward"),
                _ => self.secret_message(),
            });
        Some(json!({
            "secrets": self.secret_view(),
            "opening": opening,
            "ally": self.trail.ally,
            "relic": self.trail.relic,
            "bond": self.trail.bond,
            "fragments": self.trail.fragments,
            "message": message,
            "skyID": sky.map(|p| p.0),
            "sky": sky.map(|p| p.1),
        }))
    }
    pub(in crate::platform::arcana) fn weave(&mut self, trace: &str) -> Result<Step, Refused> {
        let d = self.door().ok_or(Refused::NotNow)?;
        let (action, path) = trace.split_once('.').ok_or(Refused::NoSuchChoice)?;
        let mut result = Step::default();
        let slot = self.slot();
        let note = if d.id == "twin" && action == "twin" {
            let wolf = self
                .kit
                .companion
                .as_ref()
                .is_some_and(|p| p.kind == companions::Kind::FullMoonWolf);
            let ending = duel(path, wolf).ok_or(Refused::NoSuchChoice)?;
            let Stage::Fight(f) = &mut self.stage else {
                return Err(Refused::NotNow);
            };
            if ending != Ending::Slip {
                f.foe.interrupted = true;
            }
            match ending {
                Ending::Shatter => {
                    f.shield(3, &mut result.events);
                    f.opening_ward(3);
                    "First cast cancelled · 3 Shield carries into turn two"
                }
                Ending::Ally => {
                    self.trail.ally = true;
                    "First cast cancelled · The Twin will help at the guardian"
                }
                Ending::Slip => "The lake goes still · The duel resumes",
            }
        } else {
            let valid = self.pattern().map(|i| b'0' + i);
            if path.as_bytes() != valid || !d.options.iter().any(|o| o.0 == action) {
                return Err(Refused::NoSuchChoice);
            }
            match action {
                "spring" => {
                    self.hp = (self.hp + 2).min(self.max_hp);
                    self.boons.block += 2;
                    "The spring leaves a ward · 2 Shield"
                }
                "relic" => {
                    self.hp -= 2;
                    self.trail.relic = true;
                    "The thorn stirs · It wakes after two victories"
                }
                "hour" => {
                    self.grace -= 1;
                    if self.guardian_attacks(true) {
                        self.boons.foe_weak = true;
                        self.boons.block += 3;
                        "A stolen hour · 3 Shield and a weakened foe"
                    } else {
                        self.boons.block += 5;
                        "A stolen hour · 5 Shield carries into turn two"
                    }
                }
                "trust" if self.trail.bond >= 4 => {
                    self.boons.block += 3;
                    "Your companion returns with 3 Shield"
                }
                "trust" => {
                    self.trail.bond = (self.trail.bond + 2).min(4);
                    "Your companion draws closer"
                }
                "descent" => {
                    self.trail.secret = true;
                    self.elite = true;
                    let boss = if self.trail.fragments == 7 {
                        foes::MASK
                    } else {
                        foes::TIDEBOUND
                    };
                    self.cast.elite = if usize::from(self.cast.guardian) == boss {
                        foes::BELLKEEPER
                    } else {
                        boss
                    } as u8;
                    self.step += 1;
                    self.arrive();
                    "The hidden keeper · Defeat it to take its ward"
                }
                _ => {
                    let ward = self.offer_ward();
                    let Stage::Fight(f) = &mut self.stage else {
                        return Err(Refused::NotNow);
                    };
                    match action {
                        "chains" => {
                            f.shield(5, &mut result.events);
                            if ward {
                                f.opening_ward(5);
                            }
                            f.ease(1, &mut result.events);
                        }
                        "storm" => {
                            f.ready(2, &mut result.events);
                            if ward {
                                f.shield(2, &mut result.events);
                                f.opening_ward(2);
                            } else {
                                f.tarot_counter(2, &mut result.events);
                            }
                        }
                        "visitor" => {
                            f.hp -= 3;
                            rules::tell(&mut result.events, rules::What::Hurt, 3);
                            self.trail.messenger = true;
                        }
                        "fire" => f.ready(2, &mut result.events),
                        "fog" if ward => {
                            f.shield(4, &mut result.events);
                            f.opening_ward(4);
                        }
                        "fog" => {
                            f.foe.weak = true;
                            rules::tell(&mut result.events, rules::What::FoeWeak, 1);
                            f.shield(2, &mut result.events);
                        }
                        "rupture" if ward => {
                            f.shield(6, &mut result.events);
                            f.opening_ward(6);
                        }
                        "rupture" => {
                            f.shield(3, &mut result.events);
                            f.tarot_counter(3, &mut result.events);
                        }
                        _ => return Err(Refused::NoSuchChoice),
                    }
                    d.options[0].2
                }
            }
        };
        if matches!(action, "spring" | "relic") {
            self.find_fragment();
        }
        self.trail.found |= slot;
        self.trail.note = Some((self.step, note.into()));
        Ok(result)
    }
}
