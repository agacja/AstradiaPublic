//! Revision nine. Each resource changes only in a saved journey. The codex
//! records reunions and discoveries, never costs paid to the hour seller.
use super::*;
use crate::platform::arcana::companions::Kind as Familiar;
use serde_json::{Value, json};

#[cfg(test)]
mod tests;

const FIRST_BOND: u8 = 153;
const FIRST_CREST: u8 = 158;
const RETURNED_NAME: u8 = 161;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Vow {
    Shelter,
    Seek,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Bargain {
    Blood,
    Trust,
    Spell,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Secrets {
    vow: Option<Vow>,
    bargain: Option<Bargain>,
    hermit: bool,
    remembers: bool,
    crests: u8,
    named: bool,
    thorn_at: u8,
    lost_spell: Option<String>,
}

fn companion_code(familiar: Familiar) -> u8 {
    FIRST_BOND
        + match familiar {
            Familiar::NewMoonMoth => 0,
            Familiar::FullMoonWolf => 1,
            Familiar::JupiterStag => 2,
            Familiar::VenusDove => 3,
            Familiar::SaturnTortoise => 4,
        }
}

fn personality(familiar: Familiar) -> (&'static str, &'static str, Vow) {
    match familiar {
        Familiar::NewMoonMoth => (
            "Curious",
            "She taps a tiny door where the bark has no seam.",
            Vow::Seek,
        ),
        Familiar::FullMoonWolf => (
            "Watchful",
            "He stands between you and the dark. One ear turns to you.",
            Vow::Shelter,
        ),
        Familiar::JupiterStag => (
            "Restless",
            "He paws at the embers. A golden print points uphill.",
            Vow::Seek,
        ),
        Familiar::VenusDove => (
            "Tender",
            "She keeps a broken egg warm under one wing.",
            Vow::Shelter,
        ),
        Familiar::SaturnTortoise => (
            "Patient",
            "He waits at the edge of the fire until you sit beside him.",
            Vow::Shelter,
        ),
    }
}
fn option(id: &str, title: &str, effect: &str) -> Value {
    json!({"id":id, "title":title, "effect":effect})
}

impl Run {
    fn secret_region(&self) -> u8 {
        (self.chapter.saturating_sub(1) / 6).min(2)
    }

    pub(super) fn recall_secrets(&mut self, met: &[i16]) {
        if self.content_revision != 9 {
            return;
        }
        self.secrets.remembers = self
            .kit
            .companion
            .as_ref()
            .is_some_and(|c| met.contains(&i16::from(companion_code(c.kind))));
        self.secrets.named = met.contains(&i16::from(RETURNED_NAME));
        for n in 0..3 {
            if met.contains(&i16::from(FIRST_CREST + n)) {
                self.secrets.crests |= 1 << n;
            }
        }
    }

    fn keep_secret(&mut self, code: u8) {
        if !self.met.contains(&code) {
            self.met.push(code);
        }
    }

    pub(super) fn secret_victory(&mut self) {
        if self.content_revision != 9 || self.kind != Kind::Journey {
            return;
        }
        if self.trail.bond >= 4
            && let Some(pet) = &self.kit.companion
        {
            self.keep_secret(companion_code(pet.kind));
        }
        if self.journey_path == JourneyPath::Arcana && self.step == 7 && self.trail.secret {
            let region = self.secret_region();
            self.keep_secret(FIRST_CREST + region);
            self.secrets.crests |= 1 << region;
        }
    }

    fn thorn_wakes(&self) -> bool {
        self.trail.relic && self.won >= self.secrets.thorn_at
    }
    fn thorn_form(&self) -> (&'static str, &'static str) {
        match (self.trail.rune + self.secret_region()) % 3 {
            0 => ("Blood rose", "+1 stored Attack at the start of each fight."),
            1 => ("Glass briar", "Carry 3 opening Shield into turn two."),
            _ => (
                "Star thistle",
                "+1 Special charge at the start of each fight.",
            ),
        }
    }
    pub(super) fn secret_opening(&self, fight: &mut Fight) {
        if self.content_revision != 9 {
            return;
        }
        let mut quiet = Vec::new();
        let mut retain = 0;
        if self.secrets.hermit {
            retain += 2;
            if self.secrets.named {
                fight.ready(1, &mut quiet);
            }
        }
        if self.thorn_wakes() {
            match (self.trail.rune + self.secret_region()) % 3 {
                0 => fight.ready(1, &mut quiet),
                1 => retain += 3,
                _ => fight.grace = (fight.grace + 1).min(rules::GRACE_FULL),
            }
        }
        if self.trail.bond >= 2 && self.kit.companion.is_some() {
            match self.secrets.vow {
                Some(Vow::Shelter) => retain += 2,
                Some(Vow::Seek) => fight.ready(1, &mut quiet),
                None => {}
            }
        }
        match self.secrets.bargain {
            Some(Bargain::Blood) => fight.ready(2, &mut quiet),
            Some(Bargain::Spell) => retain += 4,
            Some(Bargain::Trust) => fight.grace = (fight.grace + 1).min(rules::GRACE_FULL),
            None => {}
        }
        if retain > 0 {
            fight.shield(retain, &mut quiet);
            fight.opening_ward(retain as u8);
        }
    }

    fn hidden_gate(&self) -> bool {
        self.trail.fragments == 7
            || self.secrets.named
            || self
                .kit
                .companion
                .as_ref()
                .is_some_and(|c| c.kind == Familiar::NewMoonMoth)
            || (self.thorn_wakes() && self.secrets.vow.is_some())
            || (self.secrets.hermit && (self.trail.bond >= 2 || self.secrets.bargain.is_some()))
            || (self.trail.relic && self.secrets.bargain == Some(Bargain::Blood))
    }

    fn gate_option(&self) -> Value {
        let boss = match self.secret_region() {
            0 => "Wake the Tidebound",
            1 => "Ring the keeper’s bell",
            _ => "Disturb the Mask",
        };
        option(
            "descent",
            boss,
            "Hidden fight · Win a seal and 4 Shield for the next battle.",
        )
    }
    pub(super) fn secret_message(&self) -> Option<&'static str> {
        if self.content_revision != 9 {
            return None;
        }
        if self.thorn_wakes() && self.won == self.secrets.thorn_at {
            return Some(match (self.trail.rune + self.secret_region()) % 3 {
                0 => "Blood rose opens · +1 stored Attack each battle",
                1 => "Glass briar opens · 3 Shield carries into turn two",
                _ => "Star thistle opens · +1 Special charge each battle",
            });
        }
        if matches!(&self.stage, Stage::Forge) && self.trail.secret {
            return Some(match self.secret_region() {
                0 => "A seal of salt. It hums in falling water.",
                1 => "A bell of glass. A painted mouth tries to sing.",
                _ => "A mouth of ink. The lantern keeper has a name.",
            });
        }
        None
    }

    pub(super) fn secret_view(&self) -> Option<Value> {
        if self.content_revision != 9 {
            return None;
        }
        let visitor = self.kit.companion.as_ref();
        let bond = visitor.map(|c| personality(c.kind).0);
        let role = self.secrets.vow.map(|vow| match vow {
            Vow::Shelter => "Shelter · 2 extra Shield carries into turn two.",
            Vow::Seek => "Scout · +1 stored Attack each battle.",
        });
        let (rose, benefit) = self.thorn_form();
        let pact = self.secrets.bargain.map(|payment| match payment {
            Bargain::Blood => "+2 stored Attack each battle for 3 Health paid.",
            Bargain::Trust => "+1 Special charge each battle. Your companion forgot your promise.",
            Bargain::Spell => {
                "4 Shield carries into turn two. Your technique returns next journey."
            }
        });
        Some(json!({
            "hermit":self.secrets.hermit, "known":self.secrets.remembers,
            "named":self.secrets.named, "crests":self.secrets.crests,
            "personality":bond, "vow":role, "pact":pact, "sold":self.secrets.lost_spell,
            "rose": self.thorn_wakes().then_some(rose), "benefit": self.thorn_wakes().then_some(benefit),
            "gate": self.hidden_gate(),
        }))
    }

    pub(super) fn secret_door(&self) -> Option<Value> {
        if self.kind != Kind::Journey
            || self.content_revision != 9
            || self.outcome.is_some()
            || self.step >= 32
            || self.trail.found & self.slot() != 0
        {
            return None;
        }
        let arc = self.journey_path == JourneyPath::Arcana;
        let mut options = Vec::new();
        let (id, title, clue) = match &self.stage {
            Stage::Offer(_) if self.step == 1 => {
                if arc && self.secrets.crests == 7 && !self.secrets.named {
                    options.push(option("name","Speak his name", "Return all three seals. The Hermit joins you with 2 Shield and +1 stored Attack each battle."));
                } else {
                    options.push(option(
                        "hermit",
                        "Invite the Hermit",
                        if self.secrets.named {
                            "Your old friend brings 2 Shield and +1 stored Attack each battle."
                        } else {
                            "He brings 2 Shield that carries into turn two. He knows a hidden gate."
                        },
                    ));
                }
                if self.hp > 2 {
                    options.push(option(
                        "relic",
                        "Take the sleeping thorn",
                        "Pay 2 Health. In two victories it blooms into one of three powers.",
                    ));
                }
                options.push(option(
                    "spring",
                    "Drink from the well",
                    "Heal up to 3 Health. Start your next fight with 2 Shield.",
                ));
                let line = if self.secrets.named {
                    "“You came back.” A familiar lantern swings above the steps."
                } else if self.secrets.crests == 7 {
                    "Salt, glass, ink. The letters on the seals spell the name Elian."
                } else if self.secrets.crests != 0 {
                    "“The keepers took my name. One seal sleeps in each realm.”"
                } else {
                    "“They painted over my face. Will you take me with you?”"
                };
                match self.secret_region() {
                    0 => ("mirror", "The drowned chapel", line),
                    1 => ("cascade", "The hollow falls", line),
                    _ => ("portrait", "The painted stair", line),
                }
            }
            Stage::Camp if self.kit.companion.is_some() => {
                let pet = self.kit.companion.as_ref()?;
                let (_, line, favorite) = personality(pet.kind);
                let mut gains = |vow, id, label, effect| {
                    let amount = (if self.secrets.remembers || favorite == vow {
                        3u8
                    } else {
                        2u8
                    })
                    .min(4u8.saturating_sub(self.trail.bond));
                    options.push(option(id, label, &format!("+{amount} bond · {effect}")));
                };
                gains(
                    Vow::Shelter,
                    "shelter",
                    "Stay by the fire",
                    "2 extra Shield carries into turn two each fight.",
                );
                gains(
                    Vow::Seek,
                    "seek",
                    "Follow the tracks",
                    "+1 stored Attack each fight.",
                );
                (
                    "bond",
                    if self.secrets.remembers {
                        "You remember me"
                    } else {
                        "Two sets of tracks"
                    },
                    line,
                )
            }
            Stage::Route if arc && self.step == 7 => {
                if self.hidden_gate() {
                    options.push(self.gate_option());
                }
                if self.secrets.bargain.is_none() {
                    if self.hp > 3 {
                        options.push(option(
                            "blood",
                            "Fill the red vial",
                            "Pay 3 Health for +2 stored Attack each fight.",
                        ));
                    }
                    if self.trail.bond >= 2 {
                        options.push(option(
                            "memory",
                            "Give up a shared memory",
                            "Lose all bond and your pact. Start each fight with +1 Special charge.",
                        ));
                    }
                    if let Some(spell) = self.kit.tarot.last() {
                        options.push(option("ability", &format!("Lend {}",spell.name()),"Lose this technique for this journey. 4 Shield carries into turn two each fight."));
                    }
                }
                if options.is_empty() {
                    return None;
                }
                if self.secrets.bargain.is_some() || (options.len() == 1 && self.hidden_gate()) {
                    (
                        "hidden",
                        "The third gate",
                        "A second shadow falls across the fork.",
                    )
                } else {
                    (
                        "merchant",
                        "The hour seller",
                        "“Pay me in blood, a memory or the one thing you do best.”",
                    )
                }
            }
            _ => return None,
        };
        Some(json!({"id":id,"title":title,"clue":clue,"options":options,"pattern":self.pattern()}))
    }

    pub(in crate::platform::arcana) fn secret(&mut self, input: &str) -> Result<Step, Refused> {
        let door = self.secret_door().ok_or(Refused::NotNow)?;
        let (choice, trace) = input.split_once('.').ok_or(Refused::NoSuchChoice)?;
        if trace.as_bytes() != self.pattern().map(|n| b'0' + n)
            || !door["options"]
                .as_array()
                .is_some_and(|options| options.iter().any(|o| o["id"] == choice))
        {
            return Err(Refused::NoSuchChoice);
        }
        let note = match choice {
            "hermit" | "name" => {
                self.secrets.hermit = true;
                if choice == "name" {
                    self.keep_secret(RETURNED_NAME);
                    self.secrets.named = true;
                }
                if self.secrets.named {
                    "Elian relights the lantern · 2 Shield and 1 stored Attack"
                } else {
                    "The Hermit follows you · 2 Shield each battle"
                }
            }
            "relic" => {
                self.hp -= 2;
                self.secrets.thorn_at = self.won.saturating_add(2);
                self.trail.relic = true;
                "The thorn drinks · Two victories until it blooms"
            }
            "spring" => {
                self.hp = (self.hp + 3).min(self.max_hp);
                self.boons.block += 2;
                "The well leaves 2 Shield"
            }
            "shelter" | "seek" => {
                let friend = self.kit.companion.as_ref().ok_or(Refused::NotNow)?;
                let vow = if choice == "shelter" {
                    Vow::Shelter
                } else {
                    Vow::Seek
                };
                let favored = self.secrets.remembers || personality(friend.kind).2 == vow;
                self.trail.bond = (self.trail.bond + if favored { 3 } else { 2 }).min(4);
                self.secrets.vow = Some(vow);
                if self.trail.bond == 4 {
                    self.keep_secret(companion_code(friend.kind));
                }
                if vow == Vow::Shelter {
                    "Your guardian shares a ward · 2 extra Shield"
                } else {
                    "Your scout finds an opening · +1 stored Attack"
                }
            }
            "blood" => {
                self.hp -= 3;
                self.secrets.bargain = Some(Bargain::Blood);
                "Your blood glows in the glass · +2 stored Attack"
            }
            "memory" => {
                self.trail.bond = 0;
                self.secrets.vow = None;
                self.secrets.bargain = Some(Bargain::Trust);
                "The memory fades · +1 Special charge each battle"
            }
            "ability" => {
                let lost = self.kit.tarot.pop().ok_or(Refused::NotNow)?;
                self.secrets.lost_spell = Some(lost.name().to_owned());
                self.secrets.bargain = Some(Bargain::Spell);
                "One technique sealed until your next journey · 4 Shield"
            }
            "descent" => {
                self.elite = true;
                self.trail.secret = true;
                let sort = [foes::TIDEBOUND, foes::BELLKEEPER, foes::MASK]
                    [usize::from(self.secret_region())];
                self.cast.elite = sort as u8;
                self.fight(sort);
                "The keeper wakes · A seal lies under the mask"
            }
            _ => return Err(Refused::NoSuchChoice),
        };
        if self.step == 1 {
            self.find_fragment();
        }
        if !matches!(choice, "blood" | "memory" | "ability") || !self.hidden_gate() {
            self.trail.found |= self.slot();
        }
        self.trail.note = Some((self.step, note.into()));
        Ok(Step::default())
    }
}
