//! What the app is shown: a character, a run and a fight as JSON. The page
//! draws these and holds no rule of its own, so every number and every
//! sentence it shows comes from here.
use super::{
    foes::{self, Rank},
    gifts,
    road::{self, Kind, Outcome, Run, Stage},
    roster,
    rules::{self, Card, Charm, Fight, Kit, Sixth, Third},
    sky, tree,
};
use serde_json::{Value, json};

/// The levels at which a character chooses a talent, and the one at which it
/// is mastered.
pub(super) const THIRD_AT: u8 = 3;
pub(super) const SIXTH_AT: u8 = 6;
pub(super) const MASTERY_AT: u8 = 9;
const LEVEL_MOST: u8 = 30;

/// A character's level from its XP: the level, the XP into it, and the XP the
/// next one takes. The second level takes 100, and each one after 25 more.
pub(super) fn level(xp: u32) -> (u8, u32, u32) {
    let (mut level, mut into, mut next) = (1u8, xp, 100u32);
    while into >= next && level < LEVEL_MOST {
        into -= next;
        level += 1;
        next += 25;
    }
    (level, into.min(next), next)
}

fn trinket(charm: Charm, sky: Option<&sky::Sky>, kit: Option<&Kit>) -> Value {
    let trinket = road::trinket_of(charm);
    let resonance = sky.and_then(|sky| tree::resonance(charm, sky));
    let base = kit.map_or_else(
        || trinket.text.to_owned(),
        |kit| gifts::description(charm, kit),
    );
    let text = resonance
        .as_ref()
        .map_or_else(|| base.clone(), |resonance| format!("{base} {resonance}"));
    json!({"id": charm, "name": trinket.name, "text": text, "family": tree::family(charm).name(),
        "rank": kit.map_or(1, |kit| gifts::rank(charm, kit)),
        "synergies": kit.map(|kit| gifts::synergies(charm, kit)).unwrap_or_default()})
}

/// A card's name and what it says, for this character.
fn card_text(card: Card, avatar: &roster::Avatar) -> (&'static str, &'static str) {
    match card {
        Card::Strike => ("Strike", "Deal 6 damage."),
        Card::Guard => ("Guard", "Gain 6 Block until your next turn."),
        Card::Ground => ("Ground", "Gain 3 Block and remove 2 Pressure."),
        Card::Signature => (avatar.signature, avatar.signature_text),
    }
}

/// What the character keeps count of, in a sentence the page can show as it is.
fn notes(f: &Fight, kit: &Kit) -> Vec<String> {
    let mut notes = f.technique_notes();
    match kit.avatar {
        rules::WHEEL => notes.push(
            [
                "Dawn. Your first Strike deals 1 more.",
                "Zenith. Your first Guard gives 1 more Block.",
                "Dusk. Your first Ground removes 1 more Pressure.",
            ][usize::from(f.hour() % 3)]
            .to_owned(),
        ),
        rules::WORLD => {
            let set = f.set();
            let (played, missing): (Vec<_>, Vec<_>) = [(1, "Strike"), (2, "Guard"), (4, "Ground")]
                .into_iter()
                .partition(|(bit, _)| set & bit != 0);
            let names = |cards: &[(u8, &str)]| {
                cards
                    .iter()
                    .map(|(_, name)| *name)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            notes.push(if missing.is_empty() {
                "All three played. Completion is at full strength.".to_owned()
            } else if played.is_empty() {
                format!("Still to play before Completion: {}.", names(&missing))
            } else {
                format!(
                    "Played: {}. Still to play: {}.",
                    names(&played),
                    names(&missing)
                )
            });
        }
        rules::LOVERS if f.streak >= 1 => {
            notes.push("One turn of Strikes alone. A second in a row wakes the shadow.".to_owned())
        }
        _ => {}
    }
    let anger = f.anger(kit);
    if anger > 0 {
        notes.push(format!(
            "The fight has run long. The enemy hits {anger} harder, and 1 more each round."
        ));
    }
    notes
}

/// A fight as the page draws it: both sides, what the enemy does next, and
/// what each card would do if it were played now.
fn fight(f: &Fight, run: &Run) -> Value {
    let kit = &run.kit;
    let me = roster::of(kit.avatar);
    let (intent, mut hits) = f.coming(kit);
    hits.extend(f.company_hits());
    let obscured = f.intent_obscured(kit) && !hits.is_empty();
    let sort = f.foe.sort();
    let allowed = run.lesson_cards();
    let cards: Vec<Value> = Card::ALL
        .iter()
        .map(|card| {
            let (name, text) = card_text(*card, me);
            let sees = f.foresee(kit, *card);
            let held = allowed.is_some_and(|allowed| !allowed.contains(card));
            json!({
                "card": card,
                "name": name,
                "cost": card.cost(),
                "text": text,
                "playable": sees.is_some() && !held,
                "sees": sees,
            })
        })
        .collect();
    let mut foe = json!({
        "id": sort.id,
        "name": sort.name,
        "rank": sort.rank,
        "about": if f.living_enemies && f.foe.sort == super::foes::CINDER_MOTH { "Its first attack that reaches your Health restores up to 2 Health to it. Shield the whole hit to stop the drain." } else {sort.about},
        "hp": f.foe.hp,
        "maxHp": f.foe.max_hp,
        "block": f.foe.block,
        "weak": f.foe.weak,
        "turned": f.foe.turned,
        "counter": f.foe_counter,
        "phasePreview": match sort.mind {
            foes::Mind::Turns(_, second) if !f.foe.turned => second.first().map(|next|next.name),
            _=>None,
        },
        "intent": {
            "name": intent.name,
            "drain": if intent.hits>0 && f.drain_waits() {2} else {0},
            "kind": intent.category(),
            "hits": if obscured { Vec::<i16>::new() } else { hits },
            "obscured": obscured,
            "block": intent.block,
            "pressure": intent.pressure,
            "weak": intent.weak,
            "anger": if obscured {0} else {f.anger(kit)},
        },
    });
    let mut rounds_most = None;
    if let (Some(rival), Some(theirs)) = (&run.rival, &f.rival) {
        let them = roster::of(rival.avatar);
        foe["id"] = them.id.into();
        foe["name"] = them.name.into();
        foe["about"] = if run.shared_hand() {
            format!("{}’s character follows a battle plan. You both borrow six tarot techniques and an Ember Wand for this duel. Each can be used once.", rival.name)
        } else {
            format!("The character of {}. It plays its three strongest turns, over and over, by the same rules as you.", rival.name)
        }.into();
        foe["pressure"] = theirs.fight.pressure.into();
        foe["prepared"] = theirs.fight.prepared.into();
        foe["grace"] = theirs.fight.grace.into();
        rounds_most = Some(rules::DUEL_ROUNDS);
    }
    json!({
        "round": f.round,
        "roundsMost": rounds_most,
        "hp": f.hp,
        "maxHp": f.max_hp,
        "block": f.block,
        "energy": f.energy,
        "energyMost": kit.energy_cap(),
        "pressure": f.pressure,
        "pressureMost": rules::PRESSURE_MOST,
        "prepared": f.prepared,
        "weak": f.weak,
        "counter": f.counter,
        "grace": f.grace,
        "graceFull": rules::GRACE_FULL,
        "healingLeft": f.healing_left(),
        "backlash": f.backlash_waits(),
        "foe": foe,
        "cards": cards,
        "tactics": if run.tactics_open() { f.tactics(kit) } else {json!([])},
        "passive": {"name": me.passive, "text": me.passive_text, "used": f.gifted()},
        "notes": notes(f, kit),
    })
}

fn tale(at: u8, kit: &Kit) -> Value {
    let tale = &road::TALES[usize::from(at) % road::TALES.len()];
    let choices: Vec<Value> = tale
        .choices
        .iter()
        .map(|choice| {
            json!({
                "label": choice.label,
                "gains": choice.gains.iter().map(|gain| {
                    let text = gain.text(kit);
                    match gain {
                        road::Gain::Charm(charm) if !kit.has(*charm) => {
                            format!("{text}. {}", road::trinket_of(*charm).text)
                        }
                        _ => text,
                    }
                }).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({"id": tale.id, "title": tale.title, "text": tale.text, "discovery": tale.discovery, "choices": choices})
}

/// A run as the page draws it. `earned` is the XP the ledger has paid for it.
pub(super) fn run(run: &Run, id: &str, revision: i32) -> Value {
    let me = roster::of(run.kit.avatar);
    let mut view = json!({
        "id": id,
        "revision": revision,
        "canRewind":run.can_rewind(),
        "practicing":run.practicing(),
        "contentRevision":run.content_revision,
        "vision":run.vision_id(),
        "visionStatus":run.vision_status,
        "visionUsed":run.vision_used(),
        "mirrorNote":run.mirror_note(),
        "discovery":run.discovery(),
        "arena": run.arena_view(),
        "rites": run.rites_view(),
        "sorcery": run.sorcery_view(),
        "recipeHint":run.recipe_hint(),
        "kind": run.kind,
        "controls": { "holdSpecial": run.kind != Kind::Training, "tacticalTurn": run.tactics_open(), "tarotCards": run.tactics_open() && run.content_revision >= 6 },
        "skyBonusXp": run.sky_bonus_xp,
        "companion": run.kit.companion.as_ref().map(|ally|ally.view()),
        "equipment": ([run.kit.equipment.attack,run.kit.equipment.defence].into_iter().flatten().map(|item|json!({"id":item,"name":item.name(),"text":item.tactic().text(),"slot":if item.attack(){"attack"}else{"defence"}})).collect::<Vec<_>>()),
        "avatar": me.id,
        "hp": run.hp,
        "maxHp": run.max_hp,
        "grace": run.grace,
        "graceFull": rules::GRACE_FULL,
        "charms": run.kit.charms.iter().map(|charm| trinket(*charm, run.sky.as_ref(), Some(&run.kit))).collect::<Vec<_>>(),
        "evolutions": gifts::evolutions(&run.kit),
        "sky": run.sky.as_ref().map(|sky| sky::view(sky, sky.stale)),
        "road": run
            .places()
            .into_iter()
            .map(|(place, done)| json!({"place": place, "done": done}))
            .collect::<Vec<_>>(),
        "earned": run.xp,
    });
    if matches!(run.kind, Kind::Journey) {
        let chapter = &road::STORY[usize::from(run.chapter.clamp(1, road::CHAPTERS) - 1)];
        view["chapter"] =
            json!({"number": run.chapter, "title": chapter.title, "scene": chapter.scene});
    }
    if run.kind == Kind::Journey && run.content_revision >= 6 {
        let chapter = run.journey_path.chapter(run.chapter);
        view["journeyPath"] = run.journey_path.id().into();
        view["campaign"] = super::campaigns::run_view(run.journey_path, run.chapter);
        view["chapter"]["title"] = chapter.title.into();
        view["chapter"]["scene"] = chapter.text.into();
    }
    if let Some(rival) = &run.rival {
        let them = roster::of(rival.avatar);
        view["rival"] = json!({
            "id": rival.id,
            "name": rival.name,
            "avatar": them.id,
            "avatarName": them.name,
            "level": rival.level,
        });
    }
    if let Some((at, choice)) = run.told {
        let told = &road::TALES[usize::from(at) % road::TALES.len()];
        if let Some(chosen) = told.choices.get(usize::from(choice)) {
            view["told"] = json!({"title": told.title, "text": chosen.told});
        }
    }
    if let Some(told) = &run.event_told {
        view["told"] = json!({"title": told.title, "text": told.text});
    }
    let stage = match &run.stage {
        Stage::Fight(f) => {
            // A fight carries the fight's own HP and Grace, not the road's.
            view["hp"] = f.hp.into();
            view["maxHp"] = f.max_hp.into();
            view["grace"] = f.grace.into();
            view["fight"] = fight(f, run);
            run.mastery_options(&mut view["fight"]["tactics"]);
            if run.content_revision == 9 {
                run.sorcery_options(&mut view["fight"]["tactics"]);
            }
            if run.kind == Kind::Training {
                let at = usize::from(run.lesson).min(road::LESSONS.len() - 1);
                let lesson = &road::LESSONS[at];
                view["lesson"] = json!({
                    "step": at + 1,
                    "of": road::LESSONS.len(),
                    "title": lesson.title,
                    "text": lesson.text,
                    "allowed": run.lesson_cards(),
                });
            }
            "fight"
        }
        Stage::Offer(charms) => {
            view["offer"] = charms
                .iter()
                .map(|charm| trinket(*charm, run.sky.as_ref(), Some(&run.kit)))
                .collect::<Vec<_>>()
                .into();
            "offer"
        }
        Stage::Fork(ways) => {
            view["fork"] = ways
                .iter()
                .map(|at| {
                    let tale = &road::TALES[usize::from(*at) % road::TALES.len()];
                    json!({
                        "title": tale.title,
                        "discovery": tale.discovery,
                        "text": if tale.discovery {
                            "A discovery. Something to find, and nothing to pay."
                        } else {
                            "A story. Something to gain, and a price to weigh."
                        },
                    })
                })
                .collect::<Vec<_>>()
                .into();
            "fork"
        }
        Stage::Tale(at) => {
            view["tale"] = tale(*at, &run.kit);
            if run.content_revision == 9 && run.modern_road() && run.step == 2 {
                let choices = &mut view["tale"]["choices"];
                for (i, thread) in [
                    "Silver thread · 4 Shield at stop 10",
                    "Red thread · 2 Attack at stop 10",
                ]
                .iter()
                .enumerate()
                {
                    if let Some(gains) = choices.get_mut(i).and_then(|c| c["gains"].as_array_mut())
                    {
                        gains.push(json!(thread));
                    }
                }
            }
            "tale"
        }
        Stage::Camp => {
            let cup = if run.kit.has(Charm::RestingCup) {
                road::CUP_HEALS
                    + if gifts::rank(Charm::RestingCup, &run.kit) == 2 {
                        2
                    } else {
                        0
                    }
            } else {
                0
            };
            view["camp"] = json!([
                {"label": "Rest", "text": format!("Heal {} HP.", road::CAMP_HEALS + cup)},
                {"label": "Keep watch", "text": format!("Start the next fight with {} Block.", road::CAMP_BLOCK)},
            ]);
            "camp"
        }
        Stage::Route if run.content_revision == 9 && run.modern_road() => {
            if let Some(encounter) = run.encounter() {
                view["encounter"] = json!({"title":encounter.title,"text":encounter.text,
                    "choices":encounter.choices.into_iter().map(|c| json!({"title":c.title,"label":c.title,"enabled":true,"text":c.text})).collect::<Vec<_>>()});
            }
            "echo"
        }
        Stage::Route => {
            let choices: Vec<Value> = [true, false].into_iter().map(|elite| {
                let encounter = run.route_encounter(elite);
                let (intent, hits) = encounter.coming(&run.kit);
                let mut effects = Vec::new();
                if encounter.intent_obscured(&run.kit) && !hits.is_empty() {
                    effects.push("an attack, damage veiled".to_owned());
                } else if !hits.is_empty() {
                    effects.push(format!("{} damage", hits.iter().map(i16::to_string).collect::<Vec<_>>().join(" + ")));
                }
                if intent.block > 0 { effects.push(format!("{} Block", intent.block)); }
                if intent.pressure > 0 { effects.push(format!("{} Pressure", intent.pressure)); }
                if intent.weak { effects.push("applies Weak".to_owned()); }
                if effects.is_empty() { effects.push("rests".to_owned()); }
                let has_charm = run.content_revision < 4 && (elite || run.content_revision >= 2);
                let xp = run.battle_xp(elite);
                let ingredient=if run.modern_road() && elite {run.ingredient().map(|charm|road::trinket_of(charm).name)} else {None};
                let reward = if let Some(gift)=ingredient {
                    format!("{xp} XP and {gift}")
                } else if run.modern_road() && !elite {
                    format!("{xp} XP. Start with +2 Boost")
                } else if has_charm {
                    format!("{xp} XP and a choice of one charm")
                } else {
                    format!("{xp} XP")
                };
                json!({
                    "label": if elite { "The harder way" } else { "The plain way" },
                    "text": format!("{} has {} HP. Opens with {}: {}. Win: {}.",
                        encounter.foe.sort().name, encounter.foe.hp, intent.name, effects.join(", "), reward),
                    "foe": fight(&encounter, run)["foe"],
                    "reward": { "xp": xp, "charm": has_charm, "ingredient":ingredient, "boost":if run.modern_road() && !elite {2}else{0} },
                })
            }).collect();
            view["route"] = choices.into();
            "route"
        }
        Stage::Trial(trial) => {
            view["trial"] = trial.view();
            if run.practicing() {
                view["trial"]["reward"] = "Practice only. Your original rewards are safe.".into();
            }
            view["encounter"] = json!({"title":"The Living Tree","text":"Move light, raise a ward, and carry the lantern through four pulses. You can leave safely.","choices":view["trial"]["choices"]});
            "echo"
        }
        Stage::Forge => {
            let mut options = run
                .forge()
                .into_iter()
                .map(|(_, choice)| {
                    let names = choice
                        .ingredients
                        .iter()
                        .map(|charm| road::trinket_of(*charm).name)
                        .collect::<Vec<_>>()
                        .join(" + ");
                    let text = if choice.kind == "bind" {
                        format!("{} Gain {}.", choice.text, names)
                    } else {
                        format!("{} Uses: {}. Your original gifts stay.", choice.text, names)
                    };
                    json!({"title": choice.name, "text":text, "enabled": true})
                })
                .collect::<Vec<_>>();
            options.push(json!({"title": "Keep walking", "text": "Keep your gifts as they are.", "enabled": true}));
            view["encounter"] = json!({"title": "The Planetary Forge", "text": "Evolve a compatible pair or strengthen one gift for this journey. Choose one; the forge closes behind you.", "choices": options});
            "forge"
        }
        Stage::CampaignTrial(trial) => {
            view["campaignTrial"] = trial.view();
            if run.practicing() {
                view["campaignTrial"]["reward"] =
                    "Practice only. Your original rewards are safe.".into();
            }
            let chapter = super::campaigns::chapter(run.journey_path, run.chapter);
            view["encounter"] = json!({"title":chapter.title,"text":chapter.objective,"choices":view["campaignTrial"]["choices"]});
            "echo"
        }
        Stage::Chance
        | Stage::Bargain
        | Stage::Sanctuary
        | Stage::Echo(_)
        | Stage::CampaignStory(_) => {
            if let Some(encounter) = run.encounter() {
                view["encounter"] = json!({"title": encounter.title, "text": encounter.text,
                    "choices": encounter.choices.into_iter().map(|choice| json!({
                        "title": choice.title, "text": choice.text, "enabled": choice.enabled,
                        "odds": choice.odds.map(|odds| json!({"numerator": odds.numerator, "denominator": odds.denominator}))
                    })).collect::<Vec<_>>()});
            }
            match run.stage {
                Stage::Chance => "chance",
                Stage::Bargain => "bargain",
                Stage::Sanctuary => "sanctuary",
                _ => "echo",
            }
        }
        Stage::Done => "done",
    };
    view["stage"] = stage.into();
    if let Some(outcome) = run.outcome {
        let mut result = json!({"outcome": outcome, "earned": run.xp});
        match outcome {
            Outcome::Won => result["lines"] = run.carried().into(),
            Outcome::Lost => {
                result["cause"] = run.cause.clone().into();
                result["advice"] = run.advice.clone().into();
            }
            Outcome::Left | Outcome::Retired => {}
        }
        if run.kind == Kind::Gate {
            result["score"] = run.score.into();
        }
        view["result"] = result;
    }
    view
}

/// The talents a character has chosen and may choose, by its level.
fn talents(level: u8, third: Option<Third>, sixth: Option<Sixth>) -> Value {
    json!([
        {
            "level": THIRD_AT,
            "open": level >= THIRD_AT,
            "chosen": third,
            "choices": [
                {"id": Third::Hp, "name": "Deep Roots", "text": "2 more HP."},
                {"id": Third::Strike, "name": "First Blood", "text": "Your first Strike each fight deals 1 more."},
            ],
        },
        {
            "level": SIXTH_AT,
            "open": level >= SIXTH_AT,
            "chosen": sixth,
            "choices": [
                {"id": Sixth::Guard, "name": "Raised Shield", "text": "Your first Guard each fight gives 1 more Block."},
                {"id": Sixth::Ground, "name": "Still Water", "text": "Your first Ground each fight removes 1 more Pressure."},
            ],
        },
    ])
}

/// What the page shows of a character.
pub(super) struct Shown {
    pub avatar: u8,
    pub xp: u32,
    pub third: Option<Third>,
    pub sixth: Option<Sixth>,
    pub trained: bool,
    pub runs: u32,
    pub wins: u32,
}

pub(super) fn character(p: &Shown) -> Value {
    let me = roster::of(p.avatar);
    let (level, into, next) = level(p.xp);
    json!({
        "avatar": me,
        "level": level,
        "xp": p.xp,
        "into": into,
        "next": next,
        "talents": talents(level, p.third, p.sixth),
        "mastery": {
            "level": MASTERY_AT,
            "reached": level >= MASTERY_AT,
            "scene": (level >= MASTERY_AT).then_some(me.scene),
        },
        "maxHp": Kit { avatar: p.avatar, third: p.third, ..Kit::default() }.max_hp(),
        "trained": p.trained,
        "adventures": p.runs,
        "won": p.wins,
    })
}

/// The realm: its chapters, which are open and which are done, and the
/// realms still to come.
pub(super) fn realm(open: u8) -> Value {
    let chapters: Vec<Value> = road::STORY
        .iter()
        .enumerate()
        .map(|(at, chapter)| {
            let number = u8::try_from(at + 1).unwrap_or(u8::MAX);
            json!({
                "number": number,
                "title": chapter.title,
                "open": number <= open.max(1),
                "done": number < open,
                "realm": road::realm(number).title,
                "realmFirst": road::realm(number).first,
                "realmLast": road::realm(number).last,
            })
        })
        .collect();
    json!({
        "name": road::realm(open).title,
        "about": road::realm(open).about,
        "chapters": chapters,
        "complete": open > road::CHAPTERS,
        "ahead": road::REALMS_AHEAD,
    })
}

/// A charm's name from the number the rules know it by.
fn charm_name(code: i16) -> Option<&'static str> {
    road::CHARMS
        .iter()
        .find(|trinket| trinket.charm as i16 == code)
        .map(|trinket| trinket.name)
}

/// What a move did, as the page is told it: a charm that worked is named.
pub(super) fn events(mut events: Vec<rules::Event>) -> Vec<rules::Event> {
    for event in &mut events {
        if event.what == rules::What::Charm && event.amount >= 0 {
            event.note = charm_name(event.amount);
        } else if event.what == rules::What::Evolution {
            event.note = usize::try_from(event.amount)
                .ok()
                .and_then(|at| gifts::RECIPES.get(at))
                .map(|recipe| recipe.name);
        }
    }
    events
}

/// How a pair of charms that worked in the same round is kept among what a
/// character has met: above the enemies and the tales.
const PAIRS_FROM: i16 = 1000;
pub(super) const fn pair_code(a: Charm, b: Charm) -> i16 {
    PAIRS_FROM + (a as i16) * 32 + b as i16
}

/// The codex: every enemy, tale and charm of the realm, with what the member
/// has met so far told and the rest only counted, and the pairs of charms
/// they have found to work together.
pub(super) fn codex(met: &[i16]) -> Value {
    let seen = |n: usize| i16::try_from(n).is_ok_and(|n| met.contains(&n));
    let enemies: Vec<Value> = foes::SORTS
        .iter()
        .enumerate()
        .filter(|(_, sort)| !matches!(sort.rank, Rank::Echo | Rank::Shade))
        .map(|(at, sort)| {
            if seen(at) {
                json!({"id": sort.id, "rank": sort.rank, "met": true, "name": sort.name, "about": sort.about})
            } else {
                json!({"id": sort.id, "rank": sort.rank, "met": false})
            }
        })
        .collect();
    let tales: Vec<Value> = road::TALES
        .iter()
        .enumerate()
        .map(|(at, tale)| {
            if seen(100 + at) {
                json!({"id": tale.id, "met": true, "title": tale.title, "discovery": tale.discovery})
            } else {
                json!({"id": tale.id, "met": false, "discovery": tale.discovery})
            }
        })
        .collect();
    let charms: Vec<Value> = road::CHARMS
        .iter()
        .map(|trinket| json!({"id": trinket.charm, "name": trinket.name, "text": trinket.text}))
        .collect();
    let pairs: Vec<Value> = met
        .iter()
        .filter(|code| **code >= PAIRS_FROM)
        .filter_map(|code| {
            let code = code - PAIRS_FROM;
            Some(json!([charm_name(code / 32)?, charm_name(code % 32)?]))
        })
        .collect();
    json!({"enemies": enemies, "tales": tales, "charms": charms, "pairs": pairs})
}

/// What a refused move is called, and the sentence for it.
pub(super) const fn refusal(refused: road::Refused) -> (&'static str, &'static str) {
    match refused {
        road::Refused::Over => ("RUN_OVER", "This one has ended."),
        road::Refused::Energy => ("NO_ENERGY", "Not enough Energy for that card."),
        road::Refused::NotNow => ("NOT_NOW", "That cannot be done here."),
        road::Refused::NoSuchChoice => ("NO_SUCH_CHOICE", "That is not one of the choices."),
        road::Refused::Lesson => ("LESSON", "The lesson asks for another card first."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_encounters_disclose_terms_without_drawing_an_outcome() {
        let sky = sky::Sky {
            lunar: None,
            at: 100,
            hash: "test".into(),
            influences: vec![],
            transits: vec![],
            transit_revision: 0,
            others: vec![],
            stale: false,
        };
        let mut road = Run::journey(Kit::default(), 7, sky, 7);
        for (stage, id) in [
            (Stage::Chance, "chance"),
            (Stage::Bargain, "bargain"),
            (Stage::Sanctuary, "sanctuary"),
            (Stage::Echo(false), "echo"),
            (Stage::Echo(true), "echo"),
        ] {
            road.stage = stage;
            let before = rmp_serde::to_vec_named(&road).unwrap();
            let shown = super::run(&road, "run", 0);
            assert_eq!(shown["stage"], id);
            assert!(!shown["encounter"]["title"].as_str().unwrap().is_empty());
            let choices = shown["encounter"]["choices"].as_array().unwrap();
            assert!(choices.len() >= 2);
            assert!(
                choices
                    .iter()
                    .all(|choice| choice["enabled"].is_boolean() && choice["text"].is_string())
            );
            assert!(shown.get("roll").is_none());
            assert_eq!(rmp_serde::to_vec_named(&road).unwrap(), before);
            if id == "chance" {
                assert_eq!(
                    choices[0]["odds"],
                    json!({"numerator": 3, "denominator": 4})
                );
            }
        }
        road.kit.charms = vec![Charm::RootStone, Charm::ClearWater];
        road.stage = Stage::Forge;
        let shown = super::run(&road, "run", 0);
        assert_eq!(shown["encounter"]["choices"][0]["title"], "Sanctuary");
        assert_eq!(shown["charms"][0]["synergies"][0]["name"], "Sanctuary");
        assert!(gifts::apply(&mut road.kit, 0));
        let shown = super::run(&road, "run", 1);
        assert_eq!(shown["evolutions"][0]["id"], "sanctuary");
        assert!(
            shown["charms"][0]["synergies"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(shown["charms"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn all_three_realms_have_six_playable_chapters_with_one_unlock_boundary() {
        let shown = realm(8);
        let chapters = shown["chapters"].as_array().unwrap();
        assert_eq!(chapters.len(), 18);
        assert_eq!(
            chapters
                .iter()
                .filter(|chapter| chapter["open"] == true)
                .count(),
            8
        );
        assert_eq!(chapters[6]["realm"], road::REALMS[1].title);
        assert_eq!(chapters[12]["realm"], road::REALMS[2].title);
        assert_eq!(chapters[12]["realmLast"], 18);
        assert_eq!(shown["complete"], false);
        assert_eq!(realm(19)["complete"], true);
    }

    #[test]
    fn levels_take_a_hundred_and_then_twenty_five_more_each() {
        assert_eq!(level(0), (1, 0, 100));
        assert_eq!(level(99), (1, 99, 100));
        assert_eq!(level(100), (2, 0, 125));
        assert_eq!(level(225), (3, 0, 150));
        assert_eq!(level(750), (6, 0, 225));
        assert_eq!(level(1500), (9, 0, 300));
        // XP never stops counting, and the numbers shown never run backwards.
        let (top, into, next) = level(u32::MAX);
        assert_eq!(top, LEVEL_MOST);
        assert!(into <= next);
    }

    #[test]
    fn nothing_the_page_is_shown_holds_a_dash_or_an_exclamation() {
        let plain = |text: &str| {
            assert!(!text.contains(['\u{2014}', '\u{2013}', '!', ';']), "{text}");
        };
        for avatar in 0..rules::AVATARS {
            let shown = character(&Shown {
                avatar,
                xp: 2000,
                third: Some(Third::Hp),
                sixth: Some(Sixth::Ground),
                trained: true,
                runs: 3,
                wins: 2,
            });
            plain(&shown.to_string());
            let mut run = Run::training(avatar);
            plain(&super::run(&run, "id", 0).to_string());
            run.leave().unwrap();
            plain(&super::run(&run, "id", 1).to_string());
        }
        let all: Vec<i16> = (0..120).collect();
        plain(&codex(&all).to_string());
        plain(&realm(3).to_string());
    }

    #[test]
    fn the_codex_tells_only_what_was_met() {
        let codex = codex(&[0, 100, pair_code(Charm::Iron, Charm::TwinCoin), 1999]);
        // A pair found is named. A number that is no pair of charms is not shown.
        assert_eq!(codex["pairs"], json!([["Iron Charm", "Twin Coin"]]));
        let enemies = codex["enemies"].as_array().unwrap();
        // Twenty-four kinds on the road. The practice shape and a friend's character
        // are not of the realm.
        assert_eq!(enemies.len(), 24);
        assert_eq!(enemies[0]["met"], true);
        assert!(enemies[0]["name"].is_string());
        assert_eq!(enemies[1]["met"], false);
        assert!(enemies[1].get("name").is_none() && enemies[1].get("about").is_none());
        let tales = codex["tales"].as_array().unwrap();
        assert_eq!(tales.len(), road::TALES.len());
        assert!(tales[0]["title"].is_string() && tales[1].get("title").is_none());
        assert_eq!(codex["charms"].as_array().unwrap().len(), 31);
    }

    #[test]
    fn a_charm_that_worked_is_named_and_nothing_else_is_touched() {
        let told = |what, amount| rules::Event {
            what,
            amount,
            note: None,
            sky: None,
            transit: None,
            effect: None,
        };
        let shown = events(vec![
            told(rules::What::Hit, 6),
            told(rules::What::Charm, Charm::TwinCoin as i16),
            told(rules::What::Charm, 999),
        ]);
        assert_eq!(
            serde_json::to_value(&shown).unwrap(),
            json!([
                {"what": "hit", "amount": 6},
                {"what": "charm", "amount": Charm::TwinCoin as i16, "note": "Twin Coin"},
                {"what": "charm", "amount": 999},
            ])
        );
    }

    #[test]
    fn a_run_is_shown_with_what_the_page_needs_at_each_place() {
        let run = Run::training(rules::WHEEL);
        let view = super::run(&run, "abc", 4);
        assert_eq!(
            (
                &view["id"],
                &view["revision"],
                &view["stage"],
                &view["kind"]
            ),
            (
                &json!("abc"),
                &json!(4),
                &json!("fight"),
                &json!("training")
            )
        );
        assert_eq!(view["lesson"]["step"], 1);
        assert_eq!(view["lesson"]["allowed"], json!(["strike", "guard"]));
        let fight = &view["fight"];
        let cards = fight["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 4);
        // The lesson holds back what it has not taught, and says so per card.
        assert_eq!(
            cards
                .iter()
                .map(|c| c["playable"].as_bool().unwrap())
                .collect::<Vec<_>>(),
            [true, true, false, false]
        );
        assert_eq!(
            cards[0]["sees"]["hit"], 7,
            "Dawn adds 1 to the Wheel's first Strike"
        );
        assert_eq!(cards[3]["name"], "Turn the Wheel");
        assert!(fight["notes"][0].as_str().unwrap().starts_with("Dawn"));
        assert_eq!(fight["foe"]["intent"]["kind"], "attack");
        assert!(fight["roundsMost"].is_null());
    }

    #[test]
    fn route_choices_preview_the_saved_enemy_and_scaled_intent_without_mutation() {
        let sky = sky::Sky {
            lunar: None,
            at: 100,
            hash: "test".into(),
            influences: Vec::new(),
            transits: Vec::new(),
            transit_revision: 0,
            others: Vec::new(),
            stale: false,
        };
        let mut run = Run::journey(Kit::default(), 6, sky, 7);
        run.stage = Stage::Route;
        let before = rmp_serde::to_vec_named(&run).unwrap();
        let shown = super::run(&run, "route", 0);
        for (index, elite) in [true, false].into_iter().enumerate() {
            let encounter = run.route_encounter(elite);
            let choice = &shown["route"][index];
            assert_eq!(choice["foe"], fight(&encounter, &run)["foe"]);
            assert_eq!(choice["reward"]["charm"], false);
            assert_eq!(choice["reward"]["xp"], run.battle_xp(elite));
            assert!(
                choice["text"]
                    .as_str()
                    .unwrap()
                    .contains(encounter.foe.sort().name)
            );
        }
        assert_eq!(rmp_serde::to_vec_named(&run).unwrap(), before);
    }

    #[test]
    fn composed_sky_masks_intent_until_ground_and_keeps_its_source_in_events() {
        let transit = sky::Transit {
            aspect: sky::Aspect {
                planet: 8,
                point: 2,
                kind: 2,
                orb: 42,
                applying: true,
            },
        };
        let sky = sky::Sky {
            lunar: None,
            at: 100,
            hash: "composed".into(),
            influences: vec![],
            others: vec![],
            stale: false,
            transit_revision: 1,
            transits: vec![transit],
        };
        let mut run = Run::journey(Kit::default(), 1, sky, 7);
        run.choose(0).unwrap();
        run.stage = Stage::Fight(Box::new(Fight::open(
            &run.kit,
            foes::Foe::new(foes::HOUND, 100, 0),
            40,
            40,
            0,
            rules::Boons::default(),
        )));
        let before = super::run(&run, "fog", 1);
        assert_eq!(before["fight"]["foe"]["intent"]["obscured"], true);
        assert_eq!(before["fight"]["foe"]["intent"]["hits"], json!([]));
        assert_eq!(before["fight"]["foe"]["intent"]["kind"], "attack");
        assert_eq!(before["fight"]["energyMost"], 3);
        assert_eq!(before["sky"]["effects"][0]["id"], "transit-8-2-2");
        let step = run.play(Some(Card::Ground)).unwrap();
        let after = super::run(&run, "fog", 2);
        assert_eq!(after["fight"]["foe"]["intent"]["obscured"], false);
        assert!(
            !after["fight"]["foe"]["intent"]["hits"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        let events = serde_json::to_value(events(step.events)).unwrap();
        assert!(
            events
                .as_array()
                .unwrap()
                .iter()
                .any(|event| event["what"] == "transitEffect"
                    && event["transit"]["effectId"] == "transit-8-2-2")
        );
    }

    #[test]
    fn pillar_choice_discloses_the_real_mechanics_and_legacy_routes_keep_their_rewards() {
        let sky = sky::Sky {
            lunar: None,
            at: 100,
            hash: "test".into(),
            influences: Vec::new(),
            transits: Vec::new(),
            transit_revision: 0,
            others: Vec::new(),
            stale: false,
        };
        let mut run = Run::journey(Kit::default(), 1, sky, 7);
        let shown = super::run(&run, "pillars", 0);
        assert_eq!(shown["stage"], "tale");
        assert_eq!(shown["road"].as_array().unwrap().len(), 18);
        let choices = shown["tale"]["choices"].as_array().unwrap();
        assert_eq!(choices.len(), 3);
        for (choice, charm) in
            choices
                .iter()
                .zip([Charm::PathMercy, Charm::PathSeverity, Charm::PathMiddle])
        {
            let terms = choice["gains"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ");
            assert!(terms.contains(road::trinket_of(charm).text));
        }
        run.content_revision = 1;
        run.stage = Stage::Route;
        let old = super::run(&run, "old", 0);
        assert_eq!(old["route"][0]["reward"]["charm"], true);
        assert_eq!(old["route"][1]["reward"]["charm"], false);
    }
}
