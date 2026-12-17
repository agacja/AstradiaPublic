//! Major Arcana techniques are learned actions, never a change of avatar.
use super::{rules::Card, view};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(u8)]
// Saved technique masks and identifiers are append-only.
pub(super) enum Tarot {
    Fool = 0,
    Magician = 1,
    HighPriestess = 2,
    Empress = 3,
    Emperor = 4,
    Hierophant = 5,
    Lovers = 6,
    Chariot = 7,
    Strength = 8,
    Hermit = 9,
    Wheel = 10,
    Justice = 11,
    HangedMan = 12,
    Death = 13,
    Temperance = 14,
    Devil = 15,
    Tower = 16,
    Star = 17,
    Moon = 18,
    Sun = 19,
    Judgement = 20,
    World = 21,
}
impl Tarot {
    pub(super) const ALL: [Self; 22] = [
        Self::Fool,
        Self::Magician,
        Self::HighPriestess,
        Self::Empress,
        Self::Emperor,
        Self::Hierophant,
        Self::Lovers,
        Self::Chariot,
        Self::Strength,
        Self::Hermit,
        Self::Wheel,
        Self::Justice,
        Self::HangedMan,
        Self::Death,
        Self::Temperance,
        Self::Devil,
        Self::Tower,
        Self::Star,
        Self::Moon,
        Self::Sun,
        Self::Judgement,
        Self::World,
    ];
    pub(super) const fn id(self) -> &'static str {
        match self {
            Self::Fool => "fool",
            Self::Magician => "magician",
            Self::HighPriestess => "high-priestess",
            Self::Empress => "empress",
            Self::Emperor => "emperor",
            Self::Hierophant => "hierophant",
            Self::Lovers => "lovers",
            Self::Chariot => "chariot",
            Self::Strength => "strength",
            Self::Hermit => "hermit",
            Self::Wheel => "wheel",
            Self::Justice => "justice",
            Self::HangedMan => "hanged-man",
            Self::Death => "death",
            Self::Temperance => "temperance",
            Self::Devil => "devil",
            Self::Tower => "tower",
            Self::Star => "star",
            Self::Moon => "moon",
            Self::Sun => "sun",
            Self::Judgement => "judgement",
            Self::World => "world",
        }
    }
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Fool => "Leap of Faith",
            Self::Magician => "Fourfold Spark",
            Self::HighPriestess => "Unveil",
            Self::Empress => "Bloom",
            Self::Emperor => "Citadel",
            Self::Hierophant => "Rite of Clarity",
            Self::Lovers => "Shared Strength",
            Self::Chariot => "Twin Charge",
            Self::Strength => "Tame the Lion",
            Self::Hermit => "Lantern Refuge",
            Self::Wheel => "Turn of Fortune",
            Self::Justice => "Return the Blow",
            Self::HangedMan => "Suspend the Moment",
            Self::Death => "Last Harvest",
            Self::Temperance => "Alchemy",
            Self::Devil => "Crimson Pact",
            Self::Tower => "Shatter",
            Self::Star => "Renewal",
            Self::Moon => "Silver Veil",
            Self::Sun => "Radiance",
            Self::Judgement => "Recall",
            Self::World => "Completion",
        }
    }
    pub(super) const fn card(self) -> Card {
        match self {
            Self::Fool => Card::Strike,
            Self::Magician => Card::Strike,
            Self::HighPriestess => Card::Ground,
            Self::Empress => Card::Guard,
            Self::Emperor => Card::Guard,
            Self::Hierophant => Card::Ground,
            Self::Lovers => Card::Guard,
            Self::Chariot => Card::Strike,
            Self::Strength => Card::Strike,
            Self::Hermit => Card::Guard,
            Self::Wheel => Card::Guard,
            Self::Justice => Card::Guard,
            Self::HangedMan => Card::Ground,
            Self::Death => Card::Strike,
            Self::Temperance => Card::Ground,
            Self::Devil => Card::Strike,
            Self::Tower => Card::Strike,
            Self::Star => Card::Guard,
            Self::Moon => Card::Ground,
            Self::Sun => Card::Strike,
            Self::Judgement => Card::Ground,
            Self::World => Card::Guard,
        }
    }
    pub(super) const fn cost(self) -> u8 {
        match self {
            Self::Fool => 1,
            Self::Magician => 1,
            Self::HighPriestess => 1,
            Self::Empress => 1,
            Self::Emperor => 1,
            Self::Hierophant => 1,
            Self::Lovers => 1,
            Self::Chariot => 1,
            Self::Strength => 1,
            Self::Hermit => 1,
            Self::Wheel => 1,
            Self::Justice => 1,
            Self::HangedMan => 2,
            Self::Death => 1,
            Self::Temperance => 2,
            Self::Devil => 2,
            Self::Tower => 1,
            Self::Star => 2,
            Self::Moon => 1,
            Self::Sun => 2,
            Self::Judgement => 2,
            Self::World => 2,
        }
    }
    pub(super) const fn level(self) -> u8 {
        match self {
            Self::Fool => 1,
            Self::Magician => 1,
            Self::HighPriestess => 1,
            Self::Empress => 1,
            Self::Emperor => 1,
            Self::Hierophant => 1,
            Self::Lovers => 1,
            Self::Chariot => 1,
            Self::Strength => 2,
            Self::Hermit => 2,
            Self::Wheel => 3,
            Self::Justice => 3,
            Self::HangedMan => 4,
            Self::Death => 4,
            Self::Temperance => 5,
            Self::Devil => 5,
            Self::Tower => 6,
            Self::Star => 6,
            Self::Moon => 7,
            Self::Sun => 7,
            Self::Judgement => 8,
            Self::World => 8,
        }
    }
    pub(super) const fn motif(self) -> &'static str {
        match self {
            Self::Fool => "dash",
            Self::Magician => "fireball",
            Self::HighPriestess => "reveal",
            Self::Empress => "vessel",
            Self::Emperor => "ward",
            Self::Hierophant => "recharge",
            Self::Lovers => "link",
            Self::Chariot => "dash",
            Self::Strength => "boundary",
            Self::Hermit => "ward",
            Self::Wheel => "destiny",
            Self::Justice => "mirror",
            Self::HangedMan => "suspend",
            Self::Death => "shatter",
            Self::Temperance => "vessel",
            Self::Devil => "drain",
            Self::Tower => "shatter",
            Self::Star => "heal",
            Self::Moon => "veil",
            Self::Sun => "radiance",
            Self::Judgement => "recharge",
            Self::World => "world",
        }
    }
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Fool => "Attack and gain 2 Shield; take 1 Stress.",
            Self::Magician => "A lighter attack returns 1 Energy; take 1 Stress.",
            Self::HighPriestess => "Reveal the intent, weaken the enemy, and steady yourself.",
            Self::Empress => "Raise a light Shield and restore up to 3 Health.",
            Self::Emperor => "Raise a heavy Shield; your next attack loses 2 damage.",
            Self::Hierophant => "Clear Stress, raise a Shield, and gain 1 Special charge.",
            Self::Lovers => "Raise a light Shield; prepare 3 extra damage for your next attack.",
            Self::Chariot => {
                "Strike twice; breaking a Shield boosts the second hit. Gain 1 Stress."
            }
            Self::Strength => "A lighter attack weakens the enemy and clears 1 Stress.",
            Self::Hermit => "Raise Shield and carry up to 4 into the next turn.",
            Self::Wheel => "Swap Shields up to 8 each; gain charge and 1 Stress.",
            Self::Justice => "Shield and ready 3 counter damage; gain 1 Stress.",
            Self::HangedMan => "Delay one enemy action and clear Stress; costs 2 Energy.",
            Self::Death => "Shed your Shield; strike harder when the enemy is below half Health.",
            Self::Temperance => "Turn cleared Stress into extra Shield and restore 2 Health.",
            Self::Devil => "Strike harder and drain up to 3 Health; gain 2 Stress.",
            Self::Tower => "Strip up to 8 enemy Shield, then strike; gain 1 Stress.",
            Self::Star => "Restore up to 4 Health and gain 1 Special charge.",
            Self::Moon => "Steady yourself; enemy hits lose 2 damage for two enemy turns.",
            Self::Sun => "Attack, restore 1 Health, and gain 2 Special charge.",
            Self::Judgement => "Return your last spent tarot technique and clear Stress.",
            Self::World => {
                "After two different techniques, shield, heal, clear Stress, and prepare damage."
            }
        }
    }
    pub(super) fn open(self, xp: u32) -> bool {
        view::level(xp).0 >= self.level()
    }
    pub(super) fn unlock(self) -> String {
        if self.level() == 1 {
            "Available from your first Tarot Journey".into()
        } else {
            format!("Reach level {}", self.level())
        }
    }
}
pub(super) fn catalog(xp: u32) -> Value {
    json!({"catalog":Tarot::ALL.into_iter().map(|card|json!({"id":format!("tarot-{}",card.id()),"tarot":card.id(),"name":card.name(),"text":card.text(),"level":card.level(),"open":card.open(xp),"unlock":card.unlock()})).collect::<Vec<_>>()})
}
