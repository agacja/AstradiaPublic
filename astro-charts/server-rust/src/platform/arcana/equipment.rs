//! Permanent equipment choices. An equipped tool offers one bounded action
//! per fight; it never replaces the hero, birth chart, or ordinary cards.
use super::{rules::Card, view};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(i16)]
// Persistent codes are append-only. Never reorder or reuse a stored code.
pub(super) enum Equipment {
    EmberWand = 0,
    MoonChalice = 1,
    FateSpindle = 2,
    MirrorAegis = 3,
    MercyVessel = 4,
    BoundarySeal = 5,
    TreeLantern = 6,
    BalanceMantle = 7,
    HermeticLens = 8,
    RhythmDrum = 9,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Loadout {
    pub attack: Option<Equipment>,
    pub defence: Option<Equipment>,
}
impl Loadout {
    pub(super) fn contains(self, item: Equipment) -> bool {
        self.attack == Some(item) || self.defence == Some(item)
    }
    pub(super) fn codes(self) -> Vec<i16> {
        [self.attack, self.defence]
            .into_iter()
            .flatten()
            .map(|i| i as i16)
            .collect()
    }
    pub(super) fn decode(codes: &[i16]) -> Self {
        let mut result = Self::default();
        for &code in codes {
            if let Some(item) = Equipment::ALL.into_iter().find(|i| *i as i16 == code) {
                if item.attack() {
                    result.attack = Some(item);
                } else {
                    result.defence = Some(item);
                }
            }
        }
        result
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(u8)]
// Replay keys are append-only, independent of display order.
pub(super) enum Tactic {
    Strike = 0,
    Guard = 1,
    Ground = 2,
    Signature = 3,
    Fireball = 4,
    LifeDrain = 5,
    DestinySwap = 6,
    MirrorWard = 7,
    MercyWard = 8,
    BoundarySeal = 9,
    #[serde(rename = "tarot-fool")]
    TarotFool = 10,
    #[serde(rename = "tarot-magician")]
    TarotMagician = 11,
    #[serde(rename = "tarot-high-priestess")]
    TarotHighPriestess = 12,
    #[serde(rename = "tarot-empress")]
    TarotEmpress = 13,
    #[serde(rename = "tarot-emperor")]
    TarotEmperor = 14,
    #[serde(rename = "tarot-hierophant")]
    TarotHierophant = 15,
    #[serde(rename = "tarot-lovers")]
    TarotLovers = 16,
    #[serde(rename = "tarot-chariot")]
    TarotChariot = 17,
    #[serde(rename = "tarot-strength")]
    TarotStrength = 18,
    #[serde(rename = "tarot-hermit")]
    TarotHermit = 19,
    #[serde(rename = "tarot-wheel")]
    TarotWheel = 20,
    #[serde(rename = "tarot-justice")]
    TarotJustice = 21,
    #[serde(rename = "tarot-hanged-man")]
    TarotHangedMan = 22,
    #[serde(rename = "tarot-death")]
    TarotDeath = 23,
    #[serde(rename = "tarot-temperance")]
    TarotTemperance = 24,
    #[serde(rename = "tarot-devil")]
    TarotDevil = 25,
    #[serde(rename = "tarot-tower")]
    TarotTower = 26,
    #[serde(rename = "tarot-star")]
    TarotStar = 27,
    #[serde(rename = "tarot-moon")]
    TarotMoon = 28,
    #[serde(rename = "tarot-sun")]
    TarotSun = 29,
    #[serde(rename = "tarot-judgement")]
    TarotJudgement = 30,
    #[serde(rename = "tarot-world")]
    TarotWorld = 31,
    LanternRay = 32,
    Equilibrium = 33,
    CauseAndEffect = 34,
    RhythmWard = 35,
}
impl Tactic {
    pub(super) const fn tarot(self) -> Option<super::tarot::Tarot> {
        match self {
            Self::TarotFool => Some(super::tarot::Tarot::Fool),
            Self::TarotMagician => Some(super::tarot::Tarot::Magician),
            Self::TarotHighPriestess => Some(super::tarot::Tarot::HighPriestess),
            Self::TarotEmpress => Some(super::tarot::Tarot::Empress),
            Self::TarotEmperor => Some(super::tarot::Tarot::Emperor),
            Self::TarotHierophant => Some(super::tarot::Tarot::Hierophant),
            Self::TarotLovers => Some(super::tarot::Tarot::Lovers),
            Self::TarotChariot => Some(super::tarot::Tarot::Chariot),
            Self::TarotStrength => Some(super::tarot::Tarot::Strength),
            Self::TarotHermit => Some(super::tarot::Tarot::Hermit),
            Self::TarotWheel => Some(super::tarot::Tarot::Wheel),
            Self::TarotJustice => Some(super::tarot::Tarot::Justice),
            Self::TarotHangedMan => Some(super::tarot::Tarot::HangedMan),
            Self::TarotDeath => Some(super::tarot::Tarot::Death),
            Self::TarotTemperance => Some(super::tarot::Tarot::Temperance),
            Self::TarotDevil => Some(super::tarot::Tarot::Devil),
            Self::TarotTower => Some(super::tarot::Tarot::Tower),
            Self::TarotStar => Some(super::tarot::Tarot::Star),
            Self::TarotMoon => Some(super::tarot::Tarot::Moon),
            Self::TarotSun => Some(super::tarot::Tarot::Sun),
            Self::TarotJudgement => Some(super::tarot::Tarot::Judgement),
            Self::TarotWorld => Some(super::tarot::Tarot::World),
            _ => None,
        }
    }
    pub(super) const fn from_tarot(card: super::tarot::Tarot) -> Self {
        match card {
            super::tarot::Tarot::Fool => Self::TarotFool,
            super::tarot::Tarot::Magician => Self::TarotMagician,
            super::tarot::Tarot::HighPriestess => Self::TarotHighPriestess,
            super::tarot::Tarot::Empress => Self::TarotEmpress,
            super::tarot::Tarot::Emperor => Self::TarotEmperor,
            super::tarot::Tarot::Hierophant => Self::TarotHierophant,
            super::tarot::Tarot::Lovers => Self::TarotLovers,
            super::tarot::Tarot::Chariot => Self::TarotChariot,
            super::tarot::Tarot::Strength => Self::TarotStrength,
            super::tarot::Tarot::Hermit => Self::TarotHermit,
            super::tarot::Tarot::Wheel => Self::TarotWheel,
            super::tarot::Tarot::Justice => Self::TarotJustice,
            super::tarot::Tarot::HangedMan => Self::TarotHangedMan,
            super::tarot::Tarot::Death => Self::TarotDeath,
            super::tarot::Tarot::Temperance => Self::TarotTemperance,
            super::tarot::Tarot::Devil => Self::TarotDevil,
            super::tarot::Tarot::Tower => Self::TarotTower,
            super::tarot::Tarot::Star => Self::TarotStar,
            super::tarot::Tarot::Moon => Self::TarotMoon,
            super::tarot::Tarot::Sun => Self::TarotSun,
            super::tarot::Tarot::Judgement => Self::TarotJudgement,
            super::tarot::Tarot::World => Self::TarotWorld,
        }
    }
    pub(super) fn cost(self) -> u8 {
        self.tarot()
            .map_or_else(|| self.card().cost(), super::tarot::Tarot::cost)
    }

    pub(super) const BASIC: [Self; 4] = [Self::Strike, Self::Guard, Self::Ground, Self::Signature];
    pub(super) const fn card(self) -> Card {
        if let Some(tarot) = self.tarot() {
            return tarot.card();
        }
        match self {
            Self::Strike | Self::Fireball | Self::LifeDrain => Card::Strike,
            Self::Guard | Self::MirrorWard | Self::MercyWard | Self::DestinySwap => Card::Guard,
            Self::Ground | Self::BoundarySeal => Card::Ground,
            Self::Signature => Card::Signature,
            Self::LanternRay | Self::CauseAndEffect => Card::Strike,
            Self::Equilibrium => Card::Ground,
            _ => Card::Guard,
        }
    }
    pub(super) const fn item(self) -> Option<Equipment> {
        Some(match self {
            Self::Fireball => Equipment::EmberWand,
            Self::LifeDrain => Equipment::MoonChalice,
            Self::DestinySwap => Equipment::FateSpindle,
            Self::MirrorWard => Equipment::MirrorAegis,
            Self::MercyWard => Equipment::MercyVessel,
            Self::BoundarySeal => Equipment::BoundarySeal,
            Self::LanternRay => Equipment::TreeLantern,
            Self::Equilibrium => Equipment::BalanceMantle,
            Self::CauseAndEffect => Equipment::HermeticLens,
            Self::RhythmWard => Equipment::RhythmDrum,
            _ => return None,
        })
    }
    pub(super) const fn id(self) -> &'static str {
        match self {
            Self::Strike => "strike",
            Self::Guard => "guard",
            Self::Ground => "ground",
            Self::Signature => "signature",
            Self::Fireball => "fireball",
            Self::LifeDrain => "life-drain",
            Self::DestinySwap => "destiny-swap",
            Self::MirrorWard => "mirror-ward",
            Self::MercyWard => "mercy-ward",
            Self::BoundarySeal => "boundary-seal",
            Self::TarotFool => "tarot-fool",
            Self::TarotMagician => "tarot-magician",
            Self::TarotHighPriestess => "tarot-high-priestess",
            Self::TarotEmpress => "tarot-empress",
            Self::TarotEmperor => "tarot-emperor",
            Self::TarotHierophant => "tarot-hierophant",
            Self::TarotLovers => "tarot-lovers",
            Self::TarotChariot => "tarot-chariot",
            Self::TarotStrength => "tarot-strength",
            Self::TarotHermit => "tarot-hermit",
            Self::TarotWheel => "tarot-wheel",
            Self::TarotJustice => "tarot-justice",
            Self::TarotHangedMan => "tarot-hanged-man",
            Self::TarotDeath => "tarot-death",
            Self::TarotTemperance => "tarot-temperance",
            Self::TarotDevil => "tarot-devil",
            Self::TarotTower => "tarot-tower",
            Self::TarotStar => "tarot-star",
            Self::TarotMoon => "tarot-moon",
            Self::TarotSun => "tarot-sun",
            Self::TarotJudgement => "tarot-judgement",
            Self::TarotWorld => "tarot-world",
            Self::LanternRay => "lantern-ray",
            Self::Equilibrium => "equilibrium",
            Self::CauseAndEffect => "cause-and-effect",
            Self::RhythmWard => "rhythm-ward",
        }
    }
    pub(super) const fn name(self) -> &'static str {
        if let Some(tarot) = self.tarot() {
            return tarot.name();
        }
        match self {
            Self::Strike => "Attack",
            Self::Guard => "Shield",
            Self::Ground => "Steady",
            Self::Signature => "Special",
            Self::Fireball => "Fireball",
            Self::LifeDrain => "Life drain",
            Self::DestinySwap => "Destiny swap",
            Self::MirrorWard => "Mirror ward",
            Self::MercyWard => "Mercy ward",
            Self::BoundarySeal => "Boundary seal",
            Self::LanternRay => "Lantern ray",
            Self::Equilibrium => "Equilibrium",
            Self::CauseAndEffect => "Cause and effect",
            Self::RhythmWard => "Rhythm ward",
            _ => "Tarot technique",
        }
    }
    pub(super) const fn motif(self) -> &'static str {
        if let Some(tarot) = self.tarot() {
            return tarot.motif();
        }
        match self {
            Self::Fireball => "fireball",
            Self::LifeDrain => "drain",
            Self::DestinySwap => "destiny",
            Self::MirrorWard => "mirror",
            Self::MercyWard => "vessel",
            Self::BoundarySeal => "boundary",
            Self::LanternRay => "radiance",
            Self::Equilibrium => "boundary",
            Self::CauseAndEffect => "mirror",
            Self::RhythmWard => "ward",
            _ => "",
        }
    }
    pub(super) const fn category(self) -> &'static str {
        // A tool's equipment slot does not determine its combat trigger.
        // Destiny Swap is equipped in Attack but plays a Shield move.
        match self.card() {
            Card::Strike => "attack",
            Card::Guard => "defend",
            Card::Ground => "steady",
            Card::Signature => "special",
        }
    }
    pub(super) const fn text(self) -> &'static str {
        if let Some(tarot) = self.tarot() {
            return tarot.text();
        }
        match self {
            Self::Strike => "Attack with your hero’s power and today’s transits.",
            Self::Guard => "Raise your Shield against the next enemy attack.",
            Self::Ground => "Clear Stress and raise your Shield.",
            Self::Signature => "Release your charged Special. Costs 2 Energy.",
            Self::Fireball => "Attack with 3 extra damage. Gain 1 Stress. Once per fight.",
            Self::LifeDrain => {
                "Attack with 2 less damage. Heal up to 2 Health actually taken. Gain 1 Stress. Once per fight."
            }
            Self::DestinySwap => {
                "Swap Shields, capped at 8 each. Counts as a Shield move. Gain 1 Stress. Once per fight."
            }
            Self::MirrorWard => {
                "Raise your Shield and ready at least 3 counter damage. Your next attack deals 2 less. Once per fight."
            }
            Self::MercyWard => {
                "Spend 1 Special charge to raise your Shield and heal up to 3 Health. Once per fight."
            }
            Self::BoundarySeal => {
                "Spend 1 Special charge for a stronger Steady: clear 1 extra Stress and gain 3 extra Shield. Once per fight."
            }
            Self::LanternRay => {
                "A lighter attack reveals intent and restores 1 Health; gain 1 Stress."
            }
            Self::Equilibrium => "Steady yourself, gain 2 extra Shield and 1 Special charge.",
            Self::CauseAndEffect => "Attack and ready 2 counter damage; gain 1 Stress.",
            Self::RhythmWard => "Spend 1 Special charge to shield and carry up to 4 forward.",
            _ => "Play this tarot technique once per fight.",
        }
    }
}
impl Equipment {
    pub(super) const ALL: [Self; 10] = [
        Self::EmberWand,
        Self::MoonChalice,
        Self::FateSpindle,
        Self::MirrorAegis,
        Self::MercyVessel,
        Self::BoundarySeal,
        Self::TreeLantern,
        Self::BalanceMantle,
        Self::HermeticLens,
        Self::RhythmDrum,
    ];
    pub(super) const fn attack(self) -> bool {
        matches!(
            self,
            Self::EmberWand
                | Self::MoonChalice
                | Self::FateSpindle
                | Self::TreeLantern
                | Self::HermeticLens
        )
    }
    pub(super) const fn level(self) -> Option<u8> {
        match self {
            Self::EmberWand => Some(1),
            Self::MoonChalice => Some(4),
            Self::FateSpindle => Some(8),
            Self::MirrorAegis => Some(3),
            _ => None,
        }
    }
    pub(super) const fn tactic(self) -> Tactic {
        match self {
            Self::EmberWand => Tactic::Fireball,
            Self::MoonChalice => Tactic::LifeDrain,
            Self::FateSpindle => Tactic::DestinySwap,
            Self::MirrorAegis => Tactic::MirrorWard,
            Self::MercyVessel => Tactic::MercyWard,
            Self::BoundarySeal => Tactic::BoundarySeal,
            Self::TreeLantern => Tactic::LanternRay,
            Self::BalanceMantle => Tactic::Equilibrium,
            Self::HermeticLens => Tactic::CauseAndEffect,
            Self::RhythmDrum => Tactic::RhythmWard,
        }
    }
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::EmberWand => "Ember Wand",
            Self::MoonChalice => "Moon Chalice",
            Self::FateSpindle => "Fate Spindle",
            Self::MirrorAegis => "Mirror Aegis",
            Self::MercyVessel => "Mercy Vessel",
            Self::BoundarySeal => "Boundary Seal",
            Self::TreeLantern => "Tree Lantern",
            Self::BalanceMantle => "Balance Mantle",
            Self::HermeticLens => "Hermetic Lens",
            Self::RhythmDrum => "Rhythm Drum",
        }
    }
    pub(super) const fn unlock(self) -> &'static str {
        match self {
            Self::EmberWand => "Available from the first Journey",
            Self::MoonChalice => "Reach level 4",
            Self::FateSpindle => "Reach level 8 or clear the Middle Path trial",
            Self::MirrorAegis => "Reach level 3",
            Self::MercyVessel => "Clear the Mercy trial",
            Self::BoundarySeal => "Clear the Severity trial",
            Self::TreeLantern => "Clear Kabbalah chapter 2",
            Self::BalanceMantle => "Clear Kabbalah chapter 5",
            Self::HermeticLens => "Clear Kybalion chapter 1",
            Self::RhythmDrum => "Clear Kybalion chapter 5",
        }
    }
    pub(super) fn open(self, xp: u32, earned: &[i16]) -> bool {
        self.level().is_some_and(|level| view::level(xp).0 >= level)
            || earned.contains(&(self as i16))
    }
    pub(super) fn named(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|i| serde_json::to_value(i).is_ok_and(|v| v == id))
    }
}
pub(super) fn valid(loadout: Loadout, xp: u32, earned: &[i16]) -> bool {
    loadout
        .attack
        .is_none_or(|i| i.attack() && i.open(xp, earned))
        && loadout
            .defence
            .is_none_or(|i| !i.attack() && i.open(xp, earned))
}
pub(super) fn catalog(loadout: Loadout, xp: u32, earned: &[i16]) -> Value {
    json!({"equipped":loadout,"catalog":Equipment::ALL.into_iter().map(|item| json!({
        "id":item,"name":item.name(),"text":item.tactic().text(),"slot":if item.attack(){"attack"}else{"defence"},
        "level":item.level(),"open":item.open(xp,earned),"equipped":loadout.contains(item),"unlock":item.unlock(),
    })).collect::<Vec<_>>()})
}
