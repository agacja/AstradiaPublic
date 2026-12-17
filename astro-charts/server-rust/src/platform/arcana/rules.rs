//! The rules of an Arcana Journey fight.
//!
//! Nothing here reads a clock, a database or a random number: the same fight
//! and the same card always come to the same fight. That is what lets a saved
//! adventure go on exactly where it stopped, and lets the page show what a
//! card will do before it is played. The numbers are the game's own. They say
//! nothing about the person who plays.
use super::foes::{Category, Foe, Intent, Mind, RIVAL};
use super::gifts::{self, Evolution};
use super::tarot::Tarot;
use super::{
    companions,
    equipment::{Equipment, Tactic},
};
use serde::{Deserialize, Serialize};
pub(super) mod arena;
mod duel;
mod transits;
mod visions;
pub(super) use transits::TransitEffect;
pub(super) use visions::Vision;

/// The version of these rules. A saved adventure names the version it began
/// under and is only ever continued under that one.
pub(super) const RULES: u16 = 1;

pub(super) const HP: i16 = 40;
pub(super) const ENERGY: u8 = 2;
pub(super) const PRESSURE_MOST: u8 = 3;
pub(super) const HEALING_MOST: u8 = 6;
pub(super) const GRACE_FULL: u8 = 3;
const BLOCK_MOST: i16 = 18;
const PREPARED_MOST: u8 = 4;
const BACKLASH: i16 = 3;
const WEAKENED: i16 = 2;
const STRIKE: i16 = 6;
const GUARD: i16 = 6;
const GROUND: i16 = 3;
const GROUND_EASES: u8 = 2;
/// Enemies hit 1 harder each round after this one, up to `FURY_MOST`. The
/// limit is high on purpose: at 4, two Guards a turn held any enemy off for
/// as long as the player liked, and the safest way to play was the dullest.
const FURY_AFTER: u8 = 7;
const FURY_MOST: u8 = 10;
/// A duel nobody has won by the end of this round goes to whoever kept the
/// larger share of their HP. An even one goes to the challenger, so a plan
/// that only hides can never win.
pub(super) const DUEL_ROUNDS: u8 = 12;

pub(super) const FOOL: u8 = 0;
pub(super) const MAGICIAN: u8 = 1;
pub(super) const PRIESTESS: u8 = 2;
pub(super) const EMPRESS: u8 = 3;
pub(super) const EMPEROR: u8 = 4;
pub(super) const HIEROPHANT: u8 = 5;
pub(super) const LOVERS: u8 = 6;
pub(super) const CHARIOT: u8 = 7;
pub(super) const STRENGTH: u8 = 8;
pub(super) const HERMIT: u8 = 9;
pub(super) const WHEEL: u8 = 10;
pub(super) const JUSTICE: u8 = 11;
pub(super) const HANGED: u8 = 12;
pub(super) const DEATH: u8 = 13;
pub(super) const TEMPERANCE: u8 = 14;
pub(super) const DEVIL: u8 = 15;
pub(super) const TOWER: u8 = 16;
pub(super) const STAR: u8 = 17;
pub(super) const MOON: u8 = 18;
pub(super) const SUN: u8 = 19;
pub(super) const JUDGEMENT: u8 = 20;
pub(super) const WORLD: u8 = 21;
pub(super) const AVATARS: u8 = 22;

/// The four cards every character holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Card {
    Strike,
    Guard,
    Ground,
    Signature,
}
impl Card {
    pub(super) const ALL: [Card; 4] = [Card::Strike, Card::Guard, Card::Ground, Card::Signature];
    pub(super) const fn cost(self) -> u8 {
        match self {
            Card::Signature => 2,
            _ => 1,
        }
    }
}

/// The turns a plan for a duel is made of.
pub(super) const TURNS: [(&str, &[Card]); 10] = [
    ("Strike, Strike", &[Card::Strike, Card::Strike]),
    ("Strike, Guard", &[Card::Strike, Card::Guard]),
    ("Guard, Strike", &[Card::Guard, Card::Strike]),
    ("Strike, Ground", &[Card::Strike, Card::Ground]),
    ("Ground, Strike", &[Card::Ground, Card::Strike]),
    ("Guard, Guard", &[Card::Guard, Card::Guard]),
    ("Guard, Ground", &[Card::Guard, Card::Ground]),
    ("Ground, Guard", &[Card::Ground, Card::Guard]),
    ("Ground, Ground", &[Card::Ground, Card::Ground]),
    ("Signature", &[Card::Signature]),
];
/// The turn of a plan that plays the Signature.
#[cfg(test)]
pub(super) const SIGNATURE_TURN: u8 = 9;

/// What an adventure lends for its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Charm {
    #[serde(rename = "iron-charm")]
    Iron,
    LanternShard,
    RootStone,
    Mirror,
    EmberThread,
    Feather,
    QuietBell,
    SilverScale,
    RestingCup,
    StarSeed,
    SealedLetter,
    ClearWater,
    TwinCoin,
    Whetstone,
    Hourglass,
    TideGlass,
    WarmCoal,
    GildedThread,
    PrismPin,
    BriarLoop,
    AnchorKnot,
    DawnThread,
    SplitSeal,
    ThornAegis,
    MemoryVessel,
    EmberBalance,
    CrownCircuit,
    QuietMirror,
    PathMercy,
    PathSeverity,
    PathMiddle,
}

/// What the sky of the adventure does to a fight: four that help and four
/// that ask for care.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Weather {
    Vitality,
    Foundation,
    Shelter,
    Adaptation,
    Heat,
    Weight,
    Sensitivity,
    Echo,
}
impl Weather {
    pub(super) const fn helps(self) -> bool {
        matches!(
            self,
            Weather::Vitality | Weather::Foundation | Weather::Shelter | Weather::Adaptation
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Third {
    Hp,
    Strike,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Sixth {
    Guard,
    Ground,
}

/// What a player brings into a fight. It does not change while the fight lasts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Kit {
    pub avatar: u8,
    pub third: Option<Third>,
    pub sixth: Option<Sixth>,
    pub charms: Vec<Charm>,
    pub sky: Vec<Weather>,
    #[serde(default)]
    pub transits: Vec<super::sky::Transit>,
    /// Run-only Forge growth. Original Charm IDs and pair records stay stable.
    #[serde(default)]
    pub upgrades: Vec<Charm>,
    #[serde(default)]
    pub evolutions: Vec<Evolution>,
    #[serde(default)]
    pub equipment: super::equipment::Loadout,
    #[serde(default)]
    pub companion: Option<companions::Companion>,
    #[serde(default)]
    pub tarot: Vec<Tarot>,
}
impl Kit {
    pub(super) fn has(&self, charm: Charm) -> bool {
        self.charms.contains(&charm)
    }
    pub(super) fn under(&self, weather: Weather) -> bool {
        self.sky.contains(&weather)
    }
    pub(super) fn evolved(&self, evolution: Evolution) -> bool {
        self.evolutions.contains(&evolution)
            && evolution
                .recipe()
                .ingredients
                .iter()
                .all(|charm| self.has(*charm))
    }
    /// The HP a character has at most.
    pub(super) fn max_hp(&self) -> i16 {
        HP + if self.third == Some(Third::Hp) { 2 } else { 0 }
    }
}

/// Something that happened, in the order it happened, for the page to show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Event {
    pub what: What,
    pub amount: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<&'static str>,
    /// Authoritative contribution, separate from the legacy animation events.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sky: Option<SkyEffect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transit: Option<TransitEffect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Effect {
    pub id: &'static str,
    pub name: &'static str,
    pub motif: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SkyEffect {
    pub effect_id: Weather,
    pub stat: SkyStat,
    pub delta: i16,
    pub attempted_delta: i16,
    pub status: SkyStatus,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum SkyStat {
    Damage,
    Block,
    Pressure,
    Counter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum SkyStatus {
    Applied,
    Mitigated,
    Capped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum What {
    Ability,
    Companion,
    EffectEnd,
    /// The player played a card: `note` names it.
    Card,
    Exalted,
    /// HP the enemy lost, and damage its Block took.
    Hit,
    FoeBlocked,
    Block,
    Heal,
    Prepared,
    /// Pressure taken off (negative) or put on by an enemy.
    Pressure,
    Passive,
    Charm,
    /// A fusion activated; note is its stable recipe ID. Stat events follow.
    Evolution,
    /// The sky helped (negative Pressure, or a bonus) or pressed.
    SkyHelps,
    SkyPresses,
    /// A named contribution. It does not apply the stat change a second time.
    SkyEffect,
    TransitEffect,
    Energy,
    FoeHeal,
    Shadow,
    Backlash,
    Grace,
    /// The enemy acts: `note` names what it does.
    FoeActs,
    Hurt,
    Blocked,
    /// Signed change in the player's readied Counter, not its new total.
    Counter,
    FoeCounter,
    Weak,
    FoeWeak,
    FoeBlock,
    FoeBacklash,
    /// A duel ran its last round with both standing.
    TimeUp,
    Turn,
    Won,
    Lost,
}
pub(super) fn tell(out: &mut Vec<Event>, what: What, amount: i16) {
    out.push(Event {
        what,
        amount,
        note: None,
        sky: None,
        transit: None,
        effect: None,
    });
}
fn name(out: &mut Vec<Event>, what: What, note: &'static str) {
    out.push(Event {
        what,
        amount: 0,
        note: Some(note),
        sky: None,
        transit: None,
        effect: None,
    });
}
fn sky_event(
    out: &mut Vec<Event>,
    effect_id: Weather,
    stat: SkyStat,
    delta: i16,
    attempted_delta: i16,
    status: SkyStatus,
) {
    out.push(Event {
        what: What::SkyEffect,
        amount: 0,
        note: None,
        sky: Some(SkyEffect {
            effect_id,
            stat,
            delta,
            attempted_delta,
            status,
        }),
        transit: None,
        effect: None,
    });
}

/// Why a card was not played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    Over,
    Energy,
}

/// What an enemy's turn did to the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Struck {
    /// HP lost.
    pub lost: i16,
    /// Damage thrown, before Block.
    pub thrown: i16,
    /// Whether Block took any of it.
    pub blocked: bool,
    pub attacked: bool,
}

/// Counts kept for the end of a fight: what worked, and what cost HP.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Tally {
    pub rounds: u16,
    pub grounds: u16,
    pub signatures: u16,
    pub exalted: u16,
    pub shadows: u16,
    pub backlashes: u16,
    pub passives: u16,
    pub lost: i16,
    pub blocked: i16,
    pub sky_helped: u16,
    pub sky_pressed: u16,
    /// Charms that worked in the same round, each pair once.
    pub pairs: Vec<(Charm, Charm)>,
    /// What the last enemy action was called, for the line after a defeat.
    pub last_blow: Option<String>,
    /// A duel that ended on its last round, not on anyone's last HP.
    pub timed: bool,
}

// Once a round.
const R_STRUCK: u16 = 1;
const R_GUARDED: u16 = 1 << 1;
const R_GROUNDED: u16 = 1 << 2;
const R_PASSIVE: u16 = 1 << 3;
const R_SHADOW: u16 = 1 << 4;
const R_SKY: u16 = 1 << 5;
/// Weak created by Ember Balance at the end of our action waits until next turn.
const R_CARRY_WEAK: u16 = 1 << 6;
// Once a fight.
const F_STRUCK: u32 = 1;
const F_GUARDED: u32 = 1 << 1;
const F_GROUNDED: u32 = 1 << 2;
const F_SIGNED: u32 = 1 << 3;
const F_BASIC: u32 = 1 << 4;
const F_PASSIVE: u32 = 1 << 5;
const F_BELL: u32 = 1 << 6;
const F_MIRROR: u32 = 1 << 7;
const F_SCALE: u32 = 1 << 8;
const F_SEED: u32 = 1 << 9;
const F_LETTER: u32 = 1 << 10;
const F_TIDE: u32 = 1 << 11;
const F_PRISM: u32 = 1 << 12;
const F_BRIAR: u32 = 1 << 13;
const F_ANCHOR: u32 = 1 << 14;
const F_DAWN: u32 = 1 << 15;
const F_EMBER: u32 = 1 << 16;
const F_CROWN: u32 = 1 << 17;
const F_QUIET_MIRROR: u32 = 1 << 18;
/// The World's set: Strike, Guard and Ground.
const WHOLE: u8 = 7;

/// What a battle starts with from the road before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Boons {
    pub block: i16,
    pub prepared: u8,
    pub foe_block: i16,
    pub foe_weak: bool,
    /// HP the enemy starts short of.
    pub foe_down: i16,
}

/// A friend's character in a duel: its own fight, in which the player is the
/// enemy, and the plan it plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Rival {
    pub kit: Kit,
    pub fight: Fight,
    /// Turns of `TURNS`, played in order, over and over.
    pub plan: Vec<u8>,
}

/// One fight, from its first turn to its end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Fight {
    pub hp: i16,
    pub max_hp: i16,
    pub block: i16,
    pub energy: u8,
    pub pressure: u8,
    /// A bonus to the next Strike.
    pub prepared: u8,
    /// The player's next attack lands 2 softer.
    pub weak: bool,
    /// Damage waiting for the enemy's next attack.
    pub counter: i16,
    pub grace: u8,
    /// HP healed by cards and passives in this fight.
    pub healed: u8,
    /// The player's turn, from 1.
    pub round: u8,
    /// The cards of this turn, the card just before (also across turns) and
    /// the cards of the turn before.
    pub played: Vec<Card>,
    pub before: Option<Card>,
    pub last: Vec<Card>,
    /// Turns in a row made of Strikes alone.
    pub streak: u8,
    /// The enemy's turn before this one.
    pub hit: Struck,
    /// The kind of intent of the round before.
    pub seen: Option<Category>,
    now: u16,
    ever: u32,
    /// The World's set, and whether its Prepared was given.
    pub set: u8,
    set_paid: bool,
    /// A Ground waiting to cancel Weight.
    pub clearance: bool,
    /// Whether the player attacked this turn and whether Block took any of it.
    swung: bool,
    dented: bool,
    /// A rival's counter waiting for the player's next attack.
    pub foe_counter: i16,
    /// Charms that worked this round.
    fired: Vec<Charm>,
    pub foe: Foe,
    pub rival: Option<Box<Rival>>,
    pub tally: Tally,
    /// `Some(true)` once won, `Some(false)` once lost.
    pub over: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vision: Option<visions::Seal>,
    /// Per-effect pulse masks. Defaulted so pre-composition saves keep their
    /// exact old behavior and can resume in the middle of a fight.
    #[serde(default)]
    transit_used: u8,
    #[serde(default)]
    transit_energy: u8,
    #[serde(default)]
    transit_fog_reported: bool,
    #[serde(default)]
    transit_clarity: u8,
    #[serde(default)]
    upgraded: Vec<Charm>,
    #[serde(default)]
    evolution_round: u8,
    #[serde(default)]
    evolution_fight: u8,
    #[serde(default)]
    equipment_used: u16,
    #[serde(default)]
    pub(super) companion_used: bool,
    #[serde(default)]
    companion_grounded: bool,
    #[serde(default)]
    pub living_enemies: bool,
    /// Revision seven. A fight in an older save keeps its original policy.
    #[serde(default)]
    pub mirror_rules: bool,
    #[serde(default)]
    enemy_drained: bool,
    #[serde(default)]
    tarot_used: u32,
    #[serde(default)]
    tarot_last: Option<Tarot>,
    #[serde(default)]
    pub(super) tarot_delay: bool,
    #[serde(default)]
    pub(super) action_taken: bool,
    #[serde(default)]
    pub(super) arena: Option<Box<arena::Arena>>,
    #[serde(default)]
    tarot_retains: u8,
    #[serde(default)]
    pub tarot_veil: u8,
    /// Temporary protection of the player during the nested rival turn.
    #[serde(skip)]
    reply_veil: bool,
    #[serde(skip)]
    reply_dodge: i16,
}

/// What a Signature does, before it is done.
#[derive(Default)]
struct Deed {
    hit: i16,
    block: i16,
    heal: i16,
    counter: i16,
    /// Enemy Block taken off first.
    strip: i16,
    prepared: u8,
    eases: u8,
    weakens: bool,
}

/// What a card would do if it were played now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Foreseen {
    /// Damage thrown at the enemy, its Block included.
    pub hit: i16,
    /// Actual enemy HP removed, capped at the HP it has left.
    pub hp_damage: i16,
    /// Enemy Block absorbed or stripped, including Tower's barrier removal.
    pub block_removed: i16,
    pub block: i16,
    pub heal: i16,
    /// The change in Pressure once the card, its shadow and the sky are done.
    pub pressure: i8,
    pub prepared: i8,
    pub counter: i16,
    pub weakens: bool,
    pub shadow: bool,
    pub sky_presses: bool,
    pub exalted: bool,
    /// Whether the card spends the last Energy, and what the backlash then costs.
    pub ends: bool,
    pub backlash: i16,
    pub wins: bool,
    pub energy: i8,
    pub grace: i8,
    pub reveals: bool,
    pub delays: bool,
    /// Exact consequences of casting, before the next enemy action. A
    /// counter is immediate, unlike the intent waiting at the end of a turn.
    pub self_hp_after: i16,
    pub incoming_counter: i16,
    pub loses: bool,
    pub backlash_triggered: bool,
    /// Gross flows distinguish spending a stored boost from a new penalty.
    pub boost_spent: i16,
    pub boost_gained: i16,
    pub boost_after: u8,
    pub charge_spent: i16,
    pub charge_gained: i16,
    pub charge_after: u8,
    pub energy_gained: i16,
    /// Effects newly applied or refreshed by this action.
    pub next_attack_penalty: i16,
    pub retain_shield: u8,
    pub veil_turns: u8,
    pub recovers: Option<&'static str>,
    pub transits: Vec<TransitEffect>,
    /// Intent if this were the last card, before Shield. A hidden intent
    /// stays hidden in every preview, including the preview of Steady.
    pub incoming_hits: Option<Vec<i16>>,
    pub fatal_reply: Option<bool>,
    pub interrupts: bool,
    pub reflects: bool,
}

/// Half as much again, rounded up: what an Exalted Signature comes to.
const fn exalt(n: i16) -> i16 {
    (n * 3 + 1) / 2
}

impl Fight {
    pub(super) fn open(
        kit: &Kit,
        mut foe: Foe,
        hp: i16,
        max_hp: i16,
        grace: u8,
        boons: Boons,
    ) -> Self {
        foe.block = boons.foe_block.min(BLOCK_MOST);
        foe.weak = boons.foe_weak;
        foe.hp = (foe.hp - boons.foe_down.max(0)).max(1);
        let warm = if kit.has(Charm::WarmCoal) {
            gifts::rank(Charm::WarmCoal, kit)
        } else {
            0
        };
        Self {
            hp,
            max_hp: max_hp.max(hp),
            block: boons.block.min(BLOCK_MOST),
            energy: ENERGY,
            pressure: 0,
            prepared: boons.prepared.min(PREPARED_MOST),
            weak: false,
            counter: 0,
            grace: (grace + warm).min(GRACE_FULL),
            healed: 0,
            round: 1,
            played: Vec::new(),
            before: None,
            last: Vec::new(),
            streak: 0,
            hit: Struck::default(),
            seen: None,
            now: 0,
            ever: 0,
            set: 0,
            set_paid: false,
            clearance: false,
            swung: false,
            dented: false,
            foe_counter: 0,
            fired: Vec::new(),
            foe,
            rival: None,
            tally: Tally {
                rounds: 1,
                ..Tally::default()
            },
            over: None,
            vision: None,
            transit_used: 0,
            transit_energy: 0,
            transit_fog_reported: false,
            transit_clarity: 0,
            upgraded: Vec::new(),
            evolution_round: 0,
            evolution_fight: 0,
            equipment_used: 0,
            companion_used: false,
            companion_grounded: false,
            living_enemies: false,
            mirror_rules: false,
            enemy_drained: false,
            tarot_used: 0,
            tarot_last: None,
            tarot_delay: false,
            action_taken: false,
            arena: None,
            tarot_retains: 0,
            tarot_veil: 0,
            reply_veil: false,
            reply_dodge: 0,
        }
    }

    /// A duel: the player against a friend's character with `their` HP, which
    /// plays `plan` by these same rules.
    pub(super) fn duel(kit: &Kit, hp: i16, theirs: Kit, their_hp: i16, plan: Vec<u8>) -> Self {
        let foe = Foe {
            hp: their_hp,
            max_hp: their_hp,
            ..Foe::new(RIVAL, 100, 0)
        };
        // Both start a duel whole, at the HP the duel gives them.
        let mut fight = Self::open(kit, foe, hp, hp, 0, Boons::default());
        let me = Foe {
            hp,
            max_hp: fight.max_hp,
            ..Foe::new(RIVAL, 100, 0)
        };
        let mut them = Self::open(&theirs, me, their_hp, their_hp, 0, Boons::default());
        // Its first turn begins as every later one does.
        them.round = 0;
        them.tally.rounds = 0;
        fight.rival = Some(Box::new(Rival {
            kit: theirs,
            fight: them,
            plan: if plan.is_empty() { vec![0] } else { plan },
        }));
        fight
    }

    pub(super) fn drain_waits(&self) -> bool {
        self.living_enemies && self.foe.sort == super::foes::CINDER_MOTH && !self.enemy_drained
    }

    /// The Wheel's hour: 0 dawn, 1 zenith, 2 dusk.
    pub(super) fn hour(&self) -> u8 {
        self.round.max(1).wrapping_sub(1) % 3
    }
    pub(super) fn set(&self) -> u8 {
        self.set
    }
    fn fury(&self, kit: &Kit) -> i16 {
        let after = FURY_AFTER
            + if kit.has(Charm::Hourglass) {
                1 + gifts::rank(Charm::Hourglass, kit)
            } else {
                0
            };
        i16::from(self.round.saturating_sub(after).min(FURY_MOST))
    }
    pub(super) fn anger(&self, kit: &Kit) -> i16 {
        if self.rival.is_some() {
            0
        } else {
            self.fury(kit)
        }
    }

    /// What the enemy does next, as its list has it.
    fn intent(&self) -> Intent {
        let strikes = self.last.iter().filter(|c| **c == Card::Strike).count();
        let covered = self.last.contains(&Card::Guard) || self.last.contains(&Card::Ground);
        let mut intent = self
            .foe
            .intent(strikes, covered, self.last.contains(&Card::Signature));
        if self.drain_waits() && intent.hit > 0 {
            intent.name = "Ember drain · heals up to 2; Shield stops it";
        }
        intent
    }
    /// The damage of each hit of the enemy's next action as it will land
    /// before Block: what the chapter and the late rounds add goes on the
    /// first hit, and Weak comes off it.
    fn blows(&self, kit: &Kit) -> Vec<i16> {
        let intent = self.intent();
        let mut more = self.foe.lift + self.fury(kit) + self.transit_enemy_damage(kit);
        let mut less = if self.foe.weak { WEAKENED } else { 0 };
        let mut blows: Vec<i16> = (0..intent.hits)
            .map(|_| {
                let full = intent.hit + std::mem::take(&mut more);
                let off = less.min(full);
                less -= off;
                (full - off - if self.tarot_veil > 0 { 2 } else { 0 }).max(0)
            })
            .collect();
        self.evade(&mut blows);
        blows
    }
    /// What the enemy is about to do, for the page: its action, and each hit
    /// as it will land before Block. For a rival it is what its next turn
    /// comes to if the player's turn ended now.
    pub(super) fn coming(&self, kit: &Kit) -> (Intent, Vec<i16>) {
        if matches!(self.foe.sort().mind, Mind::Rival) && !self.action_taken {
            return self.rival_coming(kit);
        }
        if (self.mirror_rules || self.action_taken) && self.tarot_delay {
            return (
                Intent {
                    name: if self.action_taken {
                        "Action taken · no reply"
                    } else {
                        self.delay_name()
                    },
                    hit: 0,
                    hits: 0,
                    block: 0,
                    pressure: 0,
                    weak: false,
                },
                Vec::new(),
            );
        }
        (self.intent(), self.blows(kit))
    }

    fn gift(&mut self, out: &mut Vec<Event>) -> bool {
        if self.now & R_PASSIVE != 0 {
            return false;
        }
        self.now |= R_PASSIVE;
        self.tally.passives = self.tally.passives.saturating_add(1);
        tell(out, What::Passive, 1);
        true
    }
    fn charm(&mut self, charm: Charm, out: &mut Vec<Event>) {
        if !self.fired.contains(&charm) {
            self.fired.push(charm);
        }
        tell(out, What::Charm, charm as i16);
    }
    /// Apply rank-II rewards after the action, so a Signature's Grace spend
    /// cannot erase an upgrade's reward. Each upgraded gift pays once/fight.
    fn upgrade_gifts(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        if self.hp <= 0 || self.foe.hp <= 0 {
            return;
        }
        for &charm in &kit.upgrades {
            if gifts::rank(charm, kit) != 2
                || !self.fired.contains(&charm)
                || self.upgraded.contains(&charm)
                || matches!(
                    charm,
                    Charm::WarmCoal | Charm::RestingCup | Charm::Hourglass
                )
            {
                continue;
            }
            self.upgraded.push(charm);
            match super::tree::family(charm) {
                super::tree::Pillar::Mercy => self.shield(2, out),
                super::tree::Pillar::Severity => self.ready(1, out),
                super::tree::Pillar::Middle => self.gain_grace(1, out),
            }
        }
    }
    pub(super) fn gain_grace(&mut self, amount: u8, out: &mut Vec<Event>) {
        let gained = amount.min(GRACE_FULL.saturating_sub(self.grace));
        self.grace += gained;
        if gained > 0 {
            tell(out, What::Grace, i16::from(gained));
        }
    }
    fn evolution(&self, evolution: Evolution, out: &mut Vec<Event>) {
        out.push(Event {
            what: What::Evolution,
            amount: evolution as i16,
            note: Some(evolution.recipe().id),
            sky: None,
            transit: None,
            effect: None,
        });
    }
    /// A shared pulse guard makes a fusion bounded and save/resume-safe.
    fn evolve(
        &mut self,
        kit: &Kit,
        evolution: Evolution,
        per_fight: bool,
        out: &mut Vec<Event>,
    ) -> bool {
        let bit = 1 << evolution as u8;
        let used = if per_fight {
            &mut self.evolution_fight
        } else {
            &mut self.evolution_round
        };
        if !kit.evolved(evolution) || *used & bit != 0 || self.hp <= 0 || self.foe.hp <= 0 {
            return false;
        }
        *used |= bit;
        self.evolution(evolution, out);
        true
    }
    /// Keep a ward through a non-attacking opener. It shares the one-turn
    /// retention cap with Hermit and Rhythm Drum, whichever is stronger.
    pub(super) fn opening_ward(&mut self, n: u8) {
        self.tarot_retains = self.tarot_retains.max(n);
    }

    pub(super) fn shield(&mut self, n: i16, out: &mut Vec<Event>) {
        let before = self.block;
        self.block = (self.block + n.max(0)).min(BLOCK_MOST);
        if self.block > before {
            tell(out, What::Block, self.block - before);
        }
    }
    /// Heals within the fight's limit. What cannot heal becomes Block.
    pub(super) fn mend(&mut self, n: i16, out: &mut Vec<Event>) {
        let room = (self.max_hp - self.hp)
            .min(i16::from(HEALING_MOST.saturating_sub(self.healed)))
            .max(0);
        let healed = n.min(room).max(0);
        if healed > 0 {
            self.hp += healed;
            self.healed += u8::try_from(healed).unwrap_or(0);
            tell(out, What::Heal, healed);
        }
        self.shield(n - healed, out);
    }
    pub(super) fn ready(&mut self, n: u8, out: &mut Vec<Event>) {
        let before = self.prepared;
        self.prepared = (self.prepared + n).min(PREPARED_MOST);
        if self.prepared > before {
            tell(out, What::Prepared, i16::from(self.prepared - before));
        }
    }
    pub(super) fn ease(&mut self, n: u8, out: &mut Vec<Event>) -> u8 {
        let eased = n.min(self.pressure);
        self.pressure -= eased;
        if eased > 0 {
            tell(out, What::Pressure, -i16::from(eased));
        }
        eased
    }
    fn press(&mut self, kit: &Kit, n: u8, out: &mut Vec<Event>) {
        self.pressure = (self.pressure + n).min(PRESSURE_MOST);
        if self.pressure == PRESSURE_MOST && kit.has(Charm::TideGlass) && self.ever & F_TIDE == 0 {
            self.ever |= F_TIDE;
            self.charm(Charm::TideGlass, out);
            self.shield(5, out);
        }
        if self.pressure == PRESSURE_MOST && self.evolve(kit, Evolution::TidalArchive, true, out) {
            self.ready(2, out);
            self.gain_grace(1, out);
        }
    }
    fn shadow(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        if self.now & R_SHADOW != 0 {
            return;
        }
        self.now |= R_SHADOW;
        self.tally.shadows = self.tally.shadows.saturating_add(1);
        tell(out, What::Shadow, 1);
        self.press(kit, 1, out);
    }
    fn sky_presses(&mut self, kit: &Kit, weather: Weather, out: &mut Vec<Event>) {
        if self.now & R_SKY != 0 {
            sky_event(out, weather, SkyStat::Pressure, 0, 1, SkyStatus::Capped);
            return;
        }
        self.now |= R_SKY;
        self.tally.sky_pressed = self.tally.sky_pressed.saturating_add(1);
        tell(out, What::SkyPresses, 1);
        let before = self.pressure;
        self.press(kit, 1, out);
        let delta = i16::from(self.pressure - before);
        sky_event(
            out,
            weather,
            SkyStat::Pressure,
            delta,
            1,
            if delta > 0 {
                SkyStatus::Applied
            } else {
                SkyStatus::Capped
            },
        );
    }
    fn sky_helps(&mut self, out: &mut Vec<Event>) {
        self.tally.sky_helped = self.tally.sky_helped.saturating_add(1);
        tell(out, What::SkyHelps, 1);
    }
    fn fresh_start(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        if kit.avatar == FOOL && self.ever & F_BASIC == 0 && self.gift(out) {
            self.shield(2, out);
        }
        self.ever |= F_BASIC;
    }
    fn tick(&mut self, kit: &Kit, part: u8, out: &mut Vec<Event>) {
        if kit.avatar != WORLD {
            return;
        }
        self.set |= part;
        if self.set == WHOLE && !self.set_paid {
            self.set_paid = true;
            self.tally.passives = self.tally.passives.saturating_add(1);
            tell(out, What::Passive, 1);
            self.ready(2, out);
        }
    }

    /// Damage to the enemy: its Block first, then its HP.
    pub(super) fn hurt_foe(&mut self, kit: &Kit, n: i16, out: &mut Vec<Event>) {
        let veiled = self.reply_veil || self.rival.as_ref().is_some_and(|r| r.fight.tarot_veil > 0);
        let hit = if veiled { (n - 2).max(0) } else { n };
        let evaded = self.reply_dodge.min(hit).max(0);
        self.reply_dodge -= evaded;
        let n = hit - evaded;
        let had = self.foe.block;
        let soaked = n.min(had);
        self.foe.block -= soaked;
        self.foe.hp -= n - soaked;
        self.swung = true;
        if soaked > 0 {
            self.dented = true;
            tell(out, What::FoeBlocked, soaked);
        }
        tell(out, What::Hit, n - soaked);
        if kit.avatar == TOWER && had > 0 && self.foe.block == 0 && self.gift(out) {
            self.shield(2, out);
        }
        // A rival's counter answers the first attack of the turn.
        let answer = std::mem::take(&mut self.foe_counter);
        if answer > 0 {
            let kept = answer.min(self.block);
            self.block -= kept;
            self.hp -= answer - kept;
            tell(out, What::FoeCounter, answer - kept);
        }
    }

    fn strike(&mut self, kit: &Kit, extra: i16, split: bool, out: &mut Vec<Event>) {
        let first = self.now & R_STRUCK == 0;
        let opening = self.ever & F_STRUCK == 0;
        let second = self.played.iter().filter(|c| **c == Card::Strike).count() == 1;
        let transit_bonus = self.transit_strike(kit, first, second, out);
        let prepared = std::mem::take(&mut self.prepared);
        let mut hit = STRIKE + extra + i16::from(prepared) + transit_bonus;
        if second && self.fire_vision(Vision::Flame, out) {
            hit += 2;
        }
        if first && self.grace > 0 && kit.has(Charm::PathSeverity) {
            self.grace -= 1;
            self.charm(Charm::PathSeverity, out);
            tell(out, What::Grace, -1);
            hit += 3;
        }
        if prepared >= 2 && kit.has(Charm::PrismPin) && self.ever & F_PRISM == 0 {
            self.ever |= F_PRISM;
            self.charm(Charm::PrismPin, out);
            hit += 2;
        }
        match kit.avatar {
            MAGICIAN if matches!(self.before, Some(Card::Guard | Card::Ground)) => {
                if self.gift(out) {
                    hit += 2;
                }
            }
            CHARIOT if second => {
                if self.gift(out) {
                    hit += 3;
                }
            }
            WHEEL if first && self.hour() == 0 => {
                if self.gift(out) {
                    hit += 1;
                }
            }
            DEVIL if first && (1..=2).contains(&self.pressure) => {
                if self.gift(out) {
                    hit += 1;
                }
            }
            SUN if opening && self.ever & F_PASSIVE == 0 => {
                self.ever |= F_PASSIVE;
                if self.gift(out) {
                    hit += 2;
                }
            }
            _ => {}
        }
        if opening {
            if kit.third == Some(Third::Strike) {
                hit += 1;
            }
            if kit.has(Charm::LanternShard) {
                hit += 2;
                self.charm(Charm::LanternShard, out);
            }
        }
        if kit.has(Charm::Whetstone) && self.foe.block > 0 {
            hit += 2;
            self.charm(Charm::Whetstone, out);
        }
        // The sky moves a Strike by 1 at most, either way.
        if first {
            let mut sky = 0;
            if kit.under(Weather::Vitality) {
                sky += 1;
                sky_event(
                    out,
                    Weather::Vitality,
                    SkyStat::Damage,
                    1,
                    1,
                    SkyStatus::Applied,
                );
            }
            if kit.under(Weather::Weight) {
                if self.clearance {
                    self.clearance = false;
                    sky_event(
                        out,
                        Weather::Weight,
                        SkyStat::Damage,
                        0,
                        -1,
                        SkyStatus::Mitigated,
                    );
                } else {
                    sky -= 1;
                    sky_event(
                        out,
                        Weather::Weight,
                        SkyStat::Damage,
                        -1,
                        -1,
                        SkyStatus::Applied,
                    );
                }
            }
            if sky > 0 {
                self.sky_helps(out);
            }
            hit += sky;
        } else {
            for (weather, attempted) in [(Weather::Vitality, 1), (Weather::Weight, -1)] {
                if kit.under(weather) {
                    sky_event(
                        out,
                        weather,
                        SkyStat::Damage,
                        0,
                        attempted,
                        SkyStatus::Capped,
                    );
                }
            }
        }
        if self.weak {
            hit -= WEAKENED;
            self.weak = false;
        }
        let hit = hit.max(0);
        if kit.has(Charm::SplitSeal) || split {
            if kit.has(Charm::SplitSeal) {
                self.charm(Charm::SplitSeal, out);
            }
            let barrier = self.foe.block > 0;
            self.hurt_foe(kit, (hit + 1) / 2, out);
            // A reflected counter or the first hit can end the exchange.
            // Neither side gets a second hit after it has fallen.
            if self.hp > 0 && self.foe.hp > 0 {
                let broke = barrier && self.foe.block == 0;
                self.hurt_foe(kit, hit / 2 + if broke { 2 } else { 0 }, out);
            }
        } else {
            self.hurt_foe(kit, hit, out);
        }
        if prepared >= 2 && self.evolve(kit, Evolution::TwinFlame, false, out) {
            self.hurt_foe(kit, 2, out);
        }
        if first && prepared > 0 && self.hp > 0 && self.foe.hp > 0 && kit.has(Charm::MemoryVessel) {
            self.charm(Charm::MemoryVessel, out);
            self.ready(prepared.min(2), out);
        }
        if kit.avatar == HIEROPHANT && self.played.contains(&Card::Guard) && self.gift(out) {
            self.shield(2, out);
        }
        self.fresh_start(kit, out);
        self.ever |= F_STRUCK;
        self.now |= R_STRUCK;
        self.tick(kit, 1, out);
    }

    fn guard(&mut self, kit: &Kit, extra: i16, out: &mut Vec<Event>) {
        let first = self.now & R_GUARDED == 0;
        let opening = self.ever & F_GUARDED == 0;
        let second = self.played.iter().filter(|c| **c == Card::Guard).count() == 1;
        let mut block = GUARD + extra;
        match kit.avatar {
            EMPEROR if first => {
                if self.gift(out) {
                    block += 1;
                }
            }
            WHEEL if first && self.hour() == 1 => {
                if self.gift(out) {
                    block += 1;
                }
            }
            MOON if first => {
                let coming = self.coming(kit).0.category();
                if self.seen.is_some_and(|before| before != coming) && self.gift(out) {
                    block += 2;
                }
            }
            _ => {}
        }
        if opening {
            if kit.sixth == Some(Sixth::Guard) {
                block += 1;
            }
            if kit.has(Charm::Iron) {
                block += 2;
                self.charm(Charm::Iron, out);
            }
        }
        if second && kit.has(Charm::TwinCoin) {
            block += 2;
            self.charm(Charm::TwinCoin, out);
        }
        let thorns =
            first && self.played.last() == Some(&Card::Strike) && kit.has(Charm::ThornAegis);
        let convert = |n: i16| {
            let counter = if thorns { (n / 2).min(6) } else { 0 };
            (n - counter, counter)
        };
        let (without_block, without_counter) = convert(block);
        if kit.under(Weather::Foundation) && first {
            block += 1;
            self.sky_helps(out);
        }
        let (block, counter) = convert(block);
        if thorns {
            self.charm(Charm::ThornAegis, out);
        }
        if kit.under(Weather::Foundation) {
            let room = (BLOCK_MOST - self.block).max(0);
            let block_delta = block.min(room) - without_block.min(room);
            let counter_delta = self.counter.max(counter) - self.counter.max(without_counter);
            if first {
                // A sky bonus can become Counter through Thorn Aegis. Report
                // its final destination, not a Block point that never existed.
                if counter_delta > 0 {
                    sky_event(
                        out,
                        Weather::Foundation,
                        SkyStat::Counter,
                        counter_delta,
                        1,
                        SkyStatus::Applied,
                    );
                }
            }
            if block_delta > 0 || counter_delta == 0 {
                sky_event(
                    out,
                    Weather::Foundation,
                    SkyStat::Block,
                    block_delta,
                    1,
                    if block_delta > 0 {
                        SkyStatus::Applied
                    } else {
                        SkyStatus::Capped
                    },
                );
            }
        }
        self.shield(block, out);
        if counter > self.counter {
            let added = counter - self.counter;
            self.counter = counter;
            tell(out, What::Counter, added);
        }
        if thorns && self.evolve(kit, Evolution::ThornMirror, false, out) {
            let before = self.counter;
            self.counter = self.counter.max((self.counter + 2).min(8));
            if self.counter > before {
                tell(out, What::Counter, self.counter - before);
            }
            self.ready(1, out);
        }
        if self.played.last() == Some(&Card::Ground)
            && kit.has(Charm::BriarLoop)
            && self.ever & F_BRIAR == 0
        {
            self.ever |= F_BRIAR;
            self.charm(Charm::BriarLoop, out);
            let before = self.counter;
            self.counter = self.counter.max(3);
            if self.counter > before {
                tell(out, What::Counter, self.counter - before);
            }
        }
        self.fresh_start(kit, out);
        self.ever |= F_GUARDED;
        self.now |= R_GUARDED;
        self.tick(kit, 2, out);
    }

    fn ground(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        let first = self.now & R_GROUNDED == 0;
        let opening = self.ever & F_GROUNDED == 0;
        let mut block = GROUND;
        let mut eases = GROUND_EASES;
        match kit.avatar {
            WHEEL if first && self.hour() == 2 => {
                if self.gift(out) {
                    eases += 1;
                }
            }
            STAR if first && self.hit.lost > 0 => {
                if self.gift(out) {
                    block += 2;
                }
            }
            _ => {}
        }
        if opening {
            if kit.sixth == Some(Sixth::Ground) {
                eases += 1;
            }
            if kit.has(Charm::ClearWater) {
                eases += 1;
                self.charm(Charm::ClearWater, out);
            }
        }
        if kit.under(Weather::Shelter) {
            let delta = if first {
                (BLOCK_MOST - self.block - block).clamp(0, 1)
            } else {
                0
            };
            if first {
                block += 1;
                self.sky_helps(out);
            }
            sky_event(
                out,
                Weather::Shelter,
                SkyStat::Block,
                delta,
                1,
                if delta > 0 {
                    SkyStatus::Applied
                } else {
                    SkyStatus::Capped
                },
            );
        }
        let eased = self.ease(eases, out);
        self.shield(block, out);
        if eased >= 2 {
            if self.evolve(kit, Evolution::Sanctuary, false, out) {
                self.mend(1, out);
                self.gain_grace(1, out);
            }
            // Stillwater pays only when unused Block actually survives.
            if kit.evolved(Evolution::Stillwater) {
                self.evolution_round |= 1 << Evolution::Stillwater as u8;
            }
        }
        if first && eased > 0 && self.grace < GRACE_FULL && kit.has(Charm::PathMiddle) {
            self.charm(Charm::PathMiddle, out);
            self.grace += 1;
            tell(out, What::Grace, 1);
        }
        if eased >= 2 && kit.has(Charm::AnchorKnot) && self.ever & F_ANCHOR == 0 {
            self.ever |= F_ANCHOR;
            self.charm(Charm::AnchorKnot, out);
            self.shield(3, out);
        }
        match kit.avatar {
            PRIESTESS if first => {
                if self.gift(out) {
                    self.ready(2, out);
                }
            }
            HANGED if self.ever & F_PASSIVE == 0 => {
                self.ever |= F_PASSIVE;
                if self.gift(out) {
                    self.ready(4, out);
                }
            }
            DEATH if eased > 0 => {
                if self.gift(out) {
                    self.mend(1, out);
                }
            }
            JUDGEMENT if eased > 0 => {
                if self.gift(out) {
                    self.ready(2, out);
                }
            }
            _ => {}
        }
        if opening {
            if kit.has(Charm::RootStone) {
                self.charm(Charm::RootStone, out);
                self.mend(2, out);
            }
            if kit.has(Charm::EmberThread) {
                self.charm(Charm::EmberThread, out);
                self.ready(2, out);
            }
        }
        if kit.under(Weather::Weight) {
            self.clearance = true;
        }
        self.fresh_start(kit, out);
        self.ever |= F_GROUNDED;
        self.now |= R_GROUNDED;
        self.tally.grounds = self.tally.grounds.saturating_add(1);
        self.tick(kit, 4, out);
    }

    /// Whether the character's shadow answers a Signature played now. Read
    /// from the fight as it stands before the card.
    fn shadowed(&self, kit: &Kit) -> bool {
        let again = self.last.contains(&Card::Signature);
        match kit.avatar {
            FOOL | EMPRESS | EMPEROR | TOWER => again,
            MAGICIAN => !(self.last.contains(&Card::Guard) || self.last.contains(&Card::Ground)),
            PRIESTESS | JUDGEMENT => self.pressure == 0 && self.prepared == 0,
            HIEROPHANT => !self.last.contains(&Card::Guard),
            CHARIOT => {
                !self.last.is_empty()
                    && self
                        .last
                        .iter()
                        .all(|c| matches!(c, Card::Strike | Card::Signature))
            }
            STRENGTH | SUN => self.pressure >= 2,
            HERMIT => self.prepared == 0,
            WHEEL => self.hour() == 0 && again,
            JUSTICE => !(self.hit.lost > 0 || self.hit.blocked),
            HANGED => self.prepared > 0,
            DEATH => self.pressure == 0,
            TEMPERANCE => self.pressure == 0 && again,
            DEVIL => true,
            STAR => self.hp * 4 > self.max_hp * 3,
            MOON => self.coming(kit).0.hit == 0,
            WORLD => self.set != WHOLE,
            // The Lovers' shadow reads a finished turn (`settle`).
            _ => false,
        }
    }

    fn sign(&mut self, kit: &Kit, exalted: bool, out: &mut Vec<Event>) {
        let low = self.hp * 2 < self.max_hp;
        let had = self.foe.block;
        let crown = exalted
            && self.prepared >= 2
            && kit.has(Charm::CrownCircuit)
            && self.ever & F_CROWN == 0;
        if crown {
            self.ever |= F_CROWN;
            self.prepared -= 2;
            self.charm(Charm::CrownCircuit, out);
        }
        let mut deed = Deed::default();
        match kit.avatar {
            FOOL => {
                deed.hit = 10;
                deed.block = 2;
            }
            MAGICIAN => {
                deed.hit = 8 + if self.before == Some(Card::Ground) {
                    2
                } else {
                    0
                };
                deed.block = 4;
            }
            PRIESTESS => {
                deed.hit = 10;
                deed.weakens = true;
                deed.eases = 1;
            }
            EMPRESS => {
                deed.heal = 4;
                deed.block = 6;
                deed.prepared = 2;
            }
            EMPEROR => {
                deed.block = 8;
                deed.counter = 4;
            }
            HIEROPHANT => {
                deed.hit = 4;
                deed.block = 4;
                deed.prepared = 4;
            }
            LOVERS => {
                deed.hit = 6;
                deed.block = 6;
            }
            CHARIOT => {
                let strikes = self.last.iter().filter(|c| **c == Card::Strike).count();
                deed.hit = 12 + if strikes >= 2 { 2 } else { 0 };
            }
            STRENGTH => {
                deed.hit = 6;
                deed.block = 6;
            }
            HERMIT => deed.hit = 10 + i16::from(std::mem::take(&mut self.prepared)),
            WHEEL => match self.hour() {
                0 => deed.hit = 12,
                1 => {
                    deed.hit = 8;
                    deed.block = 4;
                }
                _ => {
                    deed.hit = 6;
                    deed.block = 6;
                }
            },
            JUSTICE => deed.hit = 8 + self.hit.lost.clamp(0, 4),
            HANGED => {
                deed.block = 8;
                deed.prepared = 4;
            }
            DEATH => {
                deed.eases = self.pressure.min(2);
                deed.hit = 10 + 2 * i16::from(deed.eases);
            }
            TEMPERANCE => {
                deed.hit = 8;
                deed.block = 4;
                deed.eases = 1;
            }
            DEVIL => deed.hit = 14,
            TOWER => {
                if had > 0 {
                    deed.strip = 6;
                    deed.hit = 8;
                } else {
                    deed.hit = 12;
                }
            }
            STAR => {
                deed.hit = 8;
                deed.heal = 3;
            }
            MOON => {
                deed.hit = 8;
                deed.block = 4;
            }
            SUN => {
                deed.hit = 12;
                deed.eases = 1;
            }
            JUDGEMENT => {
                deed.eases = self.pressure.min(1);
                deed.hit = 10 + if deed.eases > 0 { 2 } else { 0 };
            }
            _ => {
                deed.hit = if self.set == WHOLE { 10 } else { 6 };
                deed.block = 4;
                self.set = 0;
                self.set_paid = false;
            }
        }
        if exalted {
            self.grace = 0;
            self.tally.exalted = self.tally.exalted.saturating_add(1);
            tell(out, What::Exalted, 1);
            deed.hit = exalt(deed.hit);
            deed.block = exalt(deed.block);
            deed.heal = exalt(deed.heal);
            deed.counter = exalt(deed.counter);
            deed.strip = exalt(deed.strip);
            if kit.has(Charm::GildedThread) {
                deed.block += 4;
                self.charm(Charm::GildedThread, out);
            }
            if kit.has(Charm::DawnThread) && self.ever & F_DAWN == 0 {
                self.ever |= F_DAWN;
                self.charm(Charm::DawnThread, out);
                self.grace = 1;
                tell(out, What::Grace, 1);
            }
            if crown {
                self.grace = (self.grace + 1).min(GRACE_FULL);
                tell(out, What::Grace, 1);
                deed.weakens = true;
            }
        }
        if deed.strip > 0 {
            let gone = deed.strip.min(self.foe.block);
            self.foe.block -= gone;
            self.dented = true;
            tell(out, What::FoeBlocked, gone);
        }
        if deed.hit > 0 {
            let mut hit = deed.hit;
            if self.weak {
                hit -= WEAKENED;
                self.weak = false;
            }
            self.hurt_foe(kit, hit.max(0), out);
            // The Star's heal, like Life Drain, cannot revive a fatal
            // counter. The normal simultaneous-knockout rule still wins.
            if self.mirror_rules && self.hp <= 0 {
                return;
            }
            if kit.has(Charm::SealedLetter) && self.ever & F_LETTER == 0 {
                self.ever |= F_LETTER;
                self.charm(Charm::SealedLetter, out);
                deed.weakens = true;
            }
        }
        if kit.avatar == TOWER && had > 0 && self.foe.block == 0 && self.gift(out) {
            self.shield(2, out);
        }
        if deed.weakens && !self.foe.weak {
            self.foe.weak = true;
            tell(out, What::FoeWeak, 1);
        }
        self.ease(deed.eases, out);
        if deed.heal > 0 {
            self.mend(deed.heal, out);
        }
        self.shield(deed.block, out);
        if deed.counter > 0 {
            let before = self.counter;
            self.counter = if self.foe.reflecting {
                before.max(deed.counter)
            } else {
                deed.counter
            };
            if self.counter != before {
                tell(out, What::Counter, self.counter - before);
            }
        }
        self.ready(deed.prepared, out);
        if self.ever & F_SIGNED == 0 && kit.has(Charm::Feather) {
            self.charm(Charm::Feather, out);
            self.shield(2, out);
        }
        if low && kit.has(Charm::StarSeed) && self.ever & F_SEED == 0 {
            self.ever |= F_SEED;
            self.charm(Charm::StarSeed, out);
            self.shield(3, out);
        }
        if exalted && self.evolve(kit, Evolution::Crownfire, true, out) {
            self.ready(2, out);
            self.shield(3, out);
        }
    }

    /// Plays a card and everything that follows from it within the player's
    /// turn. The enemy does not act here.
    fn act(&mut self, kit: &Kit, card: Card, out: &mut Vec<Event>) -> Result<(), Refusal> {
        self.act_using(kit, card, None, out)
    }

    fn act_using(
        &mut self,
        kit: &Kit,
        card: Card,
        item: Option<Equipment>,
        out: &mut Vec<Event>,
    ) -> Result<(), Refusal> {
        self.act_technique(kit, card, item, None, out)
    }
    fn act_technique(
        &mut self,
        kit: &Kit,
        card: Card,
        item: Option<Equipment>,
        tarot: Option<Tarot>,
        out: &mut Vec<Event>,
    ) -> Result<(), Refusal> {
        if self.over.is_some() {
            return Err(Refusal::Over);
        }
        let cost = tarot.map_or(card.cost(), Tarot::cost);
        if self.energy < cost {
            return Err(Refusal::Energy);
        }
        self.energy -= cost;
        self.living_strike(
            card,
            tarot.is_some() || item.is_some() || card == Card::Signature,
            out,
        );
        self.transit_visibility(kit, out);
        tell(out, What::Card, card as i16);
        if self.mirror_rules && self.played.is_empty() {
            if self.foe.recording && self.foe.recorded.is_none() {
                self.foe.recorded = Some(card);
            }
            let reflected = self.foe.answer_mirror(card);
            if reflected > 0 {
                self.tarot_counter(reflected, out);
            }
        }
        let last_tarot = self.tarot_last;
        let pressure_before = self.pressure;
        if let Some(technique) = tarot {
            self.tarot_used |= 1 << technique as u8;
            if technique != Tarot::Judgement {
                self.tarot_last = Some(technique);
            }
            let tactic = Tactic::from_tarot(technique);
            out.push(Event {
                what: What::Ability,
                amount: 0,
                note: None,
                sky: None,
                transit: None,
                effect: Some(Effect {
                    id: tactic.id(),
                    name: tactic.name(),
                    motif: tactic.motif(),
                }),
            });
        }
        if let Some(item) = item {
            let tactic = item.tactic();
            out.push(Event {
                what: What::Ability,
                amount: 0,
                note: None,
                sky: None,
                transit: None,
                effect: Some(Effect {
                    id: tactic.id(),
                    name: tactic.name(),
                    motif: tactic.motif(),
                }),
            });
            self.equipment_used |= 1 << item as u8;
            if matches!(
                item,
                Equipment::EmberWand
                    | Equipment::MoonChalice
                    | Equipment::FateSpindle
                    | Equipment::TreeLantern
                    | Equipment::HermeticLens
            ) {
                let before = self.pressure;
                self.press(kit, 1, out);
                tell(out, What::Pressure, i16::from(self.pressure - before));
            }
            if matches!(
                item,
                Equipment::MercyVessel | Equipment::BoundarySeal | Equipment::RhythmDrum
            ) {
                self.grace -= 1;
                tell(out, What::Grace, -1);
            }
        }
        if let Some(technique) = tarot {
            self.tarot_before(kit, technique, out);
        }
        let spell = item == Some(Equipment::TreeLantern) || tarot == Some(Tarot::HighPriestess);
        if card == Card::Ground || spell {
            self.transit_reveal(kit, spell, out);
        }
        self.companion_action(kit, card, out);
        let previous = self.before;
        let fired_before = self.fired.len();
        let transit_awake = self.transit_awake(kit, card);
        let signature = card == Card::Signature;
        let exalted = signature && self.grace >= GRACE_FULL;
        // A shadow reads the fight as it stands before the card, and is laid
        // on after the card is done.
        let shadow = signature && !exalted && self.shadowed(kit);
        let heat = signature && kit.under(Weather::Heat);
        let echo = signature && kit.under(Weather::Echo) && self.last.contains(&Card::Signature);
        let first_signature = self.ever & F_SIGNED == 0;
        let hp_before = self.foe.hp;
        if item == Some(Equipment::FateSpindle) || tarot == Some(Tarot::Wheel) {
            let mine = self.block;
            let theirs = self.foe.block;
            self.block = theirs.clamp(0, 8);
            self.foe.block = mine.clamp(0, 8);
            tell(out, What::Block, self.block - mine);
            tell(out, What::FoeBlock, self.foe.block - theirs);
        } else {
            match card {
                Card::Strike => self.strike(
                    kit,
                    match tarot {
                        Some(Tarot::Magician | Tarot::Strength) => -2,
                        Some(Tarot::Death) => {
                            if self.foe.hp * 2 <= self.foe.max_hp {
                                4
                            } else {
                                -2
                            }
                        }
                        Some(Tarot::Devil) => 2,
                        Some(Tarot::Tower) => -2,
                        _ => match item {
                            Some(Equipment::EmberWand) => 3,
                            Some(Equipment::MoonChalice | Equipment::TreeLantern) => -2,
                            _ => 0,
                        },
                    },
                    tarot == Some(Tarot::Chariot),
                    out,
                ),
                Card::Guard => self.guard(
                    kit,
                    match tarot {
                        Some(Tarot::Empress | Tarot::Lovers) => -3,
                        Some(Tarot::Emperor) => 3,
                        Some(Tarot::Star) => -6,
                        Some(Tarot::World) => 2,
                        _ => 0,
                    },
                    out,
                ),
                Card::Ground => self.ground(kit, out),
                Card::Signature => self.sign(kit, exalted, out),
            }
        }
        if self.hp > 0 {
            match item {
                Some(Equipment::MoonChalice) => {
                    self.mend((hp_before.max(0) - self.foe.hp.max(0)).clamp(0, 2), out)
                }
                Some(Equipment::MirrorAegis) => {
                    let before = self.counter;
                    self.counter = self.counter.max(3);
                    tell(out, What::Counter, self.counter - before);
                    self.weak = true;
                    self.now |= R_CARRY_WEAK;
                    tell(out, What::Weak, 1);
                }
                Some(Equipment::MercyVessel) => self.mend(3, out),
                Some(Equipment::BoundarySeal) => {
                    self.ease(1, out);
                    self.shield(3, out);
                }
                Some(Equipment::TreeLantern) => self.mend(1, out),
                Some(Equipment::BalanceMantle) => {
                    self.shield(2, out);
                    self.gain_grace(1, out);
                }
                Some(Equipment::HermeticLens) => self.tarot_counter(2, out),
                Some(Equipment::RhythmDrum) => self.opening_ward(4),
                _ => {}
            }
        }
        if self.hp > 0
            && let Some(technique) = tarot
        {
            self.tarot_after(kit, technique, last_tarot, pressure_before, hp_before, out);
        }
        self.played.push(card);
        self.before = Some(card);
        self.vision_after_card(card, out);
        if signature {
            self.ever |= F_SIGNED;
            self.tally.signatures = self.tally.signatures.saturating_add(1);
        }
        self.check_guardian_form(out);
        if self.foe.hp <= 0 && !self.promote_survivor() {
            // Both down in one exchange: the player stands.
            self.hp = self.hp.max(1);
            self.won(out);
            return Ok(());
        }
        if self.hp <= 0 {
            self.lost(out);
            return Ok(());
        }
        if shadow {
            self.shadow(kit, out);
        }
        if heat {
            self.sky_presses(kit, Weather::Heat, out);
        }
        if echo {
            self.sky_presses(kit, Weather::Echo, out);
        }
        if signature && kit.under(Weather::Adaptation) {
            let eased = if first_signature && self.pressure > 0 {
                self.sky_helps(out);
                self.ease(1, out)
            } else {
                0
            };
            sky_event(
                out,
                Weather::Adaptation,
                SkyStat::Pressure,
                -i16::from(eased),
                -1,
                if eased > 0 {
                    SkyStatus::Applied
                } else {
                    SkyStatus::Capped
                },
            );
        }
        if signature
            && self.pressure >= 2
            && kit.has(Charm::EmberBalance)
            && self.ever & F_EMBER == 0
        {
            self.ever |= F_EMBER;
            self.charm(Charm::EmberBalance, out);
            self.ease(2, out);
            self.ready(3, out);
            self.now |= R_CARRY_WEAK;
            if !self.weak {
                self.weak = true;
                tell(out, What::Weak, 1);
            }
        }
        self.transit_after_action(kit, card, previous, fired_before, transit_awake, out);
        self.upgrade_gifts(kit, out);
        Ok(())
    }

    pub(super) fn won(&mut self, out: &mut Vec<Event>) {
        self.check_guardian_form(out);
        if self.foe.hp > 0 || self.promote_survivor() {
            return;
        }
        self.foe.hp = 0;
        self.over = Some(true);
        self.pair_up();
        tell(out, What::Won, 1);
    }
    fn lost(&mut self, out: &mut Vec<Event>) {
        if self.rescue(out) {
            return;
        }
        self.hp = 0;
        self.over = Some(false);
        tell(out, What::Lost, 1);
    }
    /// Keeps each pair of charms that worked in the same round, once.
    fn pair_up(&mut self) {
        let mut fired = std::mem::take(&mut self.fired);
        fired.sort_unstable();
        for (i, a) in fired.iter().enumerate() {
            for b in &fired[i + 1..] {
                if !self.tally.pairs.contains(&(*a, *b)) {
                    self.tally.pairs.push((*a, *b));
                }
            }
        }
    }

    /// What reads a finished turn: the passives and the one shadow that
    /// answer a whole turn. The backlash is not part of it.
    fn settle(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        let has = |card: Card| self.played.contains(&card);
        let (strike, guard, ground) = (has(Card::Strike), has(Card::Guard), has(Card::Ground));
        match kit.avatar {
            LOVERS => {
                if strike && (guard || ground) && self.gift(out) {
                    self.shield(1, out);
                }
                let only =
                    !self.played.is_empty() && self.played.iter().all(|c| *c == Card::Strike);
                self.streak = if only {
                    self.streak.saturating_add(1)
                } else {
                    0
                };
                if self.streak >= 2 {
                    self.shadow(kit, out);
                }
            }
            HERMIT if ground && !strike => {
                if self.gift(out) {
                    self.ready(3, out);
                }
            }
            TEMPERANCE if strike && ground => {
                if self.gift(out) {
                    self.mend(1, out);
                }
            }
            _ => {}
        }
        // Weak lasts through the turn after it was laid on, used or not, and
        // a rival's counter waited for this turn alone.
        if self.now & R_CARRY_WEAK == 0 {
            self.weak = false;
        }
        self.foe_counter = 0;
    }
    /// What a full Pressure costs at the end of the player's turn.
    fn backlash(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        if self.pressure < PRESSURE_MOST {
            return;
        }
        let mut cost = BACKLASH;
        if kit.has(Charm::QuietBell) && self.ever & F_BELL == 0 {
            self.ever |= F_BELL;
            self.charm(Charm::QuietBell, out);
            cost -= 1;
        }
        let cost = cost.min(self.hp - 1).max(0);
        self.hp -= cost;
        self.pressure = 0;
        self.grace = 0;
        self.tally.backlashes = self.tally.backlashes.saturating_add(1);
        tell(out, What::Backlash, cost);
    }

    fn delay_name(&self) -> &'static str {
        if self.arrival_delay() {
            "The reinforcement waits this turn"
        } else {
            "The Hanged Man delays this action"
        }
    }

    /// An enemy of the realm acts as its intent said.
    fn foe_turn(&mut self, kit: &Kit, out: &mut Vec<Event>) -> (Struck, Category) {
        if std::mem::take(&mut self.tarot_delay) {
            let taken = std::mem::take(&mut self.action_taken);
            if taken {
                self.foe.advance();
            }
            name(
                out,
                What::FoeActs,
                if taken {
                    "Action taken · no reply"
                } else {
                    self.delay_name()
                },
            );
            return (Struck::default(), Category::Rest);
        }
        self.foe.block = 0;
        let intent = self.intent();
        let blows = self.blows(kit);
        self.transit_enemy_start(kit, !blows.is_empty(), out);
        name(out, What::FoeActs, intent.name);
        if self.drain_waits()
            && intent.hit > 0
            && let Some(event) = out.last_mut()
        {
            event.effect = Some(Effect {
                id: "cinder-drain",
                name: "Cinder drain",
                motif: "drain",
            });
        }
        self.tally.last_blow = Some(intent.name.to_owned());
        let mut struck = Struck {
            attacked: !blows.is_empty(),
            ..Struck::default()
        };
        for (i, blow) in blows.into_iter().enumerate() {
            let kept = blow.min(self.block);
            self.block -= kept;
            self.hp -= blow - kept;
            struck.thrown += blow;
            struck.lost += blow - kept;
            struck.blocked |= kept > 0;
            if kept > 0 {
                tell(out, What::Blocked, kept);
            }
            tell(out, What::Hurt, blow - kept);
            // A counter answers the first hit of an attack, once.
            if i == 0 && self.counter > 0 {
                let answer = std::mem::take(&mut self.counter);
                self.foe.hp -= answer;
                tell(out, What::Hit, answer);
            }
            if self.foe.hp <= 0 {
                break;
            }
        }
        if self.drain_waits() && struck.lost > 0 && self.foe.hp > 0 {
            self.enemy_drained = true;
            let healed = struck.lost.min(2).min(self.foe.max_hp - self.foe.hp).max(0);
            self.foe.hp += healed;
            if healed > 0 {
                tell(out, What::FoeHeal, healed);
            }
        }
        self.foe.weak = false;
        if intent.weak {
            self.weak = true;
            tell(out, What::Weak, 1);
        }
        if intent.pressure > 0 {
            tell(out, What::Pressure, i16::from(intent.pressure));
            self.press(kit, intent.pressure, out);
        }
        if intent.block > 0 {
            self.foe.block = intent.block.min(BLOCK_MOST);
            tell(out, What::FoeBlock, self.foe.block);
        }
        self.foe.advance();
        if self.arena.is_none() {
            self.tarot_veil = self.tarot_veil.saturating_sub(1);
        }
        (struck, intent.category())
    }

    /// A rival plays the next turn of its plan in its own fight, where the
    /// player stands as its enemy, and what it did is carried back.
    fn rival_turn(&mut self, out: &mut Vec<Event>) -> (Struck, Category) {
        let Some(mut rival) = self.rival.take() else {
            return (Struck::default(), Category::Rest);
        };
        let Rival {
            kit,
            fight: them,
            plan,
        } = &mut *rival;
        let mut theirs = Vec::new();
        // What the player's turn did to it is its enemy's turn.
        if them.round > 0 {
            let lost = them.hp - self.foe.hp;
            them.hp = self.foe.hp;
            them.block = self.foe.block;
            them.foe.hp = self.hp;
            them.foe.block = self.block;
            them.respond(
                kit,
                Struck {
                    lost,
                    thrown: lost + i16::from(self.dented),
                    blocked: self.dented,
                    attacked: self.swung,
                },
                &mut theirs,
            );
        } else if self.arena.is_some() {
            // The very first exchange can follow an interrupt. Carry all
            // damage already dealt before the rival gets their first action.
            them.hp = self.foe.hp;
            them.block = self.foe.block;
            // The mirror starts behind a ward but has no previous turn to
            // respond to. Its opening ward can still answer the first hit.
            them.vision_block(self.dented, &mut theirs);
        }
        them.begin(kit, &mut theirs);
        them.foe.hp = self.hp;
        them.foe.block = self.block;
        them.foe.weak = false;
        them.weak = self.foe.weak;
        let turn = them.duel_reply(kit, plan, self.round);
        name(out, What::FoeActs, turn.title);
        self.tally.last_blow = Some(turn.title.to_owned());
        Self::show_rival_vision(&theirs, out);
        if self.mirror_rules {
            them.reply_veil = self.tarot_veil > 0;
            them.reply_dodge = self.arena.as_ref().map_or(0, |a| a.dodge);
        }
        let mut struck = Struck::default();
        let mut first = true;
        let opening = turn.opening.map(|cast| (cast.card(), Some(cast)));
        for (card, cast) in opening
            .into_iter()
            .chain(turn.rest.iter().map(|&card| (card, None)))
        {
            if them.over.is_some()
                || them.energy < card.cost()
                || (self.mirror_rules && them.hp <= 0)
            {
                break;
            }
            let (hp, block) = (them.foe.hp, them.foe.block);
            let was = theirs.len();
            let played = match cast {
                Some(spell) => them.cast_reply(kit, spell, &mut theirs),
                None => them.act(kit, card, &mut theirs),
            };
            if played.is_err() {
                break;
            }
            Self::show_rival_vision(&theirs[was..], out);
            let attacked = theirs[was..].iter().any(|e| e.what == What::Hit);
            let (lost, kept) = ((hp - them.foe.hp).max(0), (block - them.foe.block).max(0));
            if attacked {
                struck.attacked = true;
                struck.thrown += lost + kept;
                struck.lost += lost;
                struck.blocked |= kept > 0;
                if kept > 0 {
                    tell(out, What::Blocked, kept);
                }
                tell(out, What::Hurt, lost);
                if first && self.counter > 0 {
                    let answer = std::mem::take(&mut self.counter);
                    let soaked = answer.min(them.block);
                    them.block -= soaked;
                    them.hp -= answer - soaked;
                    tell(out, What::Hit, answer - soaked);
                }
                first = false;
            }
        }
        them.reply_veil = false;
        them.reply_dodge = 0;
        if theirs.iter().any(|e| e.what == What::Exalted) {
            tell(out, What::Exalted, -1);
        }
        let hp = them.hp;
        them.over = None;
        them.settle(kit, &mut theirs);
        them.backlash(kit, &mut theirs);
        if them.hp < hp {
            tell(out, What::FoeBacklash, hp - them.hp);
        }
        self.hp = them.foe.hp;
        self.block = them.foe.block;
        if them.foe.weak {
            self.weak = true;
            tell(out, What::Weak, 1);
        }
        self.foe.hp = them.hp;
        self.foe.block = them.block;
        self.foe.weak = false;
        self.foe_counter = them.counter;
        if them.block > 0 {
            tell(out, What::FoeBlock, them.block);
        }
        let category = if struck.attacked {
            Category::Attack
        } else if them.block > 0 {
            Category::Defend
        } else {
            Category::Rest
        };
        self.rival = Some(rival);
        (struck, category)
    }

    /// What a rival's next turn comes to if the player's turn ended now.
    fn rival_coming(&self, _kit: &Kit) -> (Intent, Vec<i16>) {
        // Inside a rival's own fight the enemy is the player, whose next turn
        // nobody knows. It is taken for an attack, so a rival's Moon neither
        // gains from a change of intent nor is shadowed for guessing wrong.
        if self.rival.is_none() {
            return (
                Intent {
                    name: "Unknown",
                    hit: 1,
                    hits: 1,
                    block: 0,
                    pressure: 0,
                    weak: false,
                },
                vec![1],
            );
        }
        let mut then = self.clone();
        let mut scratch = Vec::new();
        let (struck, _) = then.rival_turn(&mut scratch);
        let label = scratch
            .iter()
            .find(|e| e.what == What::FoeActs)
            .and_then(|e| e.note)
            .unwrap_or("Plays its plan");
        let intent = Intent {
            name: label,
            hit: struck.thrown,
            hits: u8::from(struck.attacked),
            block: then.foe.block,
            pressure: 0,
            weak: then.weak && !self.weak,
        };
        let blows = if struck.attacked {
            vec![struck.thrown]
        } else {
            Vec::new()
        };
        (intent, blows)
    }

    /// What follows an enemy's turn, whoever the enemy was.
    fn respond(&mut self, kit: &Kit, struck: Struck, out: &mut Vec<Event>) {
        self.counter = 0;
        self.vision_block(struck.blocked, out);
        let whole = struck.attacked && struck.thrown > 0 && struck.lost == 0;
        if whole && kit.under(Weather::Sensitivity) {
            sky_event(
                out,
                Weather::Sensitivity,
                SkyStat::Pressure,
                0,
                1,
                SkyStatus::Mitigated,
            );
        }
        if whole {
            if kit.has(Charm::Mirror) && self.ever & F_MIRROR == 0 {
                self.ever |= F_MIRROR;
                self.charm(Charm::Mirror, out);
                let soaked = 3.min(self.foe.block);
                self.foe.block -= soaked;
                self.foe.hp -= 3 - soaked;
                tell(out, What::Hit, 3 - soaked);
            }
            if kit.avatar == STRENGTH && self.gift(out) {
                self.ready(2, out);
            }
            if self.pressure > 0 && kit.has(Charm::QuietMirror) && self.ever & F_QUIET_MIRROR == 0 {
                self.ever |= F_QUIET_MIRROR;
                self.charm(Charm::QuietMirror, out);
                self.ease(1, out);
                self.ready(2, out);
                if !self.foe.weak {
                    self.foe.weak = true;
                    tell(out, What::FoeWeak, 1);
                }
            }
        }
        // A blow that ended the fight is answered by nothing.
        let fallen = self.hp <= 0 && self.foe.hp > 0;
        if struck.lost > 0 && !fallen {
            if kit.under(Weather::Sensitivity) {
                self.sky_presses(kit, Weather::Sensitivity, out);
            }
            if kit.has(Charm::SilverScale) && self.ever & F_SCALE == 0 {
                self.ever |= F_SCALE;
                self.charm(Charm::SilverScale, out);
                self.foe.weak = true;
                tell(out, What::FoeWeak, 1);
            }
            if kit.avatar == JUSTICE && self.gift(out) {
                self.ready(1, out);
            }
        }
        self.hit = struck;
        self.tally.lost = self.tally.lost.saturating_add(struck.lost);
        self.tally.blocked = self
            .tally
            .blocked
            .saturating_add(struck.thrown - struck.lost);
    }

    /// The enemy's turn and what follows it.
    fn enemy(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        // A delayed enemy has no turn on which an opposition can fire.
        let transit_awake = if self.mirror_rules && self.tarot_delay {
            0
        } else {
            self.transit_opposition_awake(kit)
        };
        if let Some(rival) = self.rival.as_mut() {
            rival.fight.tarot_veil = rival.fight.tarot_veil.saturating_sub(1);
        }
        let (struck, category) = if self.rival.is_some() && self.action_taken {
            self.action_taken = false;
            self.tarot_delay = false;
            if let Some(rival) = self.rival.as_mut()
                && !rival.plan.is_empty()
            {
                rival.plan.rotate_left(1);
            }
            name(out, What::FoeActs, "Interrupted");
            (Struck::default(), Category::Rest)
        } else if self.rival.is_some() {
            self.rival_turn(out)
        } else {
            self.foe_turn(kit, out)
        };
        let struck = self.flank(struck, out);
        if self.arena.is_some() {
            self.tarot_veil = self.tarot_veil.saturating_sub(1);
        }
        self.respond(kit, struck, out);
        self.check_guardian_form(out);
        if self.hp > 0 && self.foe.hp > 0 {
            self.transit_enemy_after(kit, struck, transit_awake, out);
            self.upgrade_gifts(kit, out);
        }
        self.seen = Some(category);
        // Both down in one exchange: the player stands.
        if self.foe.hp <= 0 {
            self.hp = self.hp.max(1);
            self.won(out);
        } else if self.hp <= 0 {
            self.lost(out);
        } else if self.rival.is_some() && self.round >= DUEL_ROUNDS {
            let mine = i32::from(self.hp) * i32::from(self.foe.max_hp);
            let theirs = i32::from(self.foe.hp) * i32::from(self.max_hp);
            let won = mine >= theirs;
            self.tally.timed = true;
            self.over = Some(won);
            self.pair_up();
            tell(out, What::TimeUp, i16::from(DUEL_ROUNDS));
            tell(out, if won { What::Won } else { What::Lost }, 1);
        }
    }

    /// The next turn of the player begins.
    fn begin(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        self.pair_up();
        let (retained, source) = self.transit_retained_block(kit);
        let tarot_retained = self
            .block
            .min(i16::from(std::mem::take(&mut self.tarot_retains)))
            .max(0);
        let stillwater = if kit.evolved(Evolution::Stillwater)
            && self.evolution_round & (1 << Evolution::Stillwater as u8) != 0
        {
            self.block.clamp(0, 3)
        } else {
            0
        };
        let mercy = if self.round > 0 && kit.has(Charm::PathMercy) {
            u8::try_from(self.block.clamp(0, 3))
                .unwrap_or(0)
                .min(PREPARED_MOST.saturating_sub(self.prepared))
        } else {
            0
        };
        self.round = self.round.saturating_add(1);
        self.tally.rounds = self.tally.rounds.saturating_add(1);
        self.block = 0;
        self.energy = ENERGY;
        self.last = std::mem::take(&mut self.played);
        self.now = 0;
        self.companion_grounded = false;
        self.evolution_round = 0;
        self.swung = false;
        self.dented = false;
        if self.round > 1 && self.grace < GRACE_FULL {
            self.grace += 1;
            tell(out, What::Grace, 1);
        }
        tell(out, What::Turn, i16::from(self.round));
        self.transit_begin(retained, source, out);
        self.shield((tarot_retained - retained).max(0), out);
        if stillwater > 0 {
            self.evolution(Evolution::Stillwater, out);
            self.shield(stillwater, out);
        }
        if mercy > 0 {
            self.charm(Charm::PathMercy, out);
            self.ready(mercy, out);
        }
        if kit.avatar == EMPRESS && matches!(self.round, 2 | 4) && self.gift(out) {
            self.mend(1, out);
        }
    }

    fn close(&mut self, kit: &Kit, out: &mut Vec<Event>) {
        self.settle(kit, out);
        self.backlash(kit, out);
        self.upgrade_gifts(kit, out);
        self.enemy(kit, out);
        if self.over.is_none() {
            self.begin(kit, out);
            self.rival_ward();
        }
    }

    /// Plays a card. The enemy acts once the turn's Energy is spent.
    pub(super) fn play(
        &mut self,
        kit: &Kit,
        card: Card,
        out: &mut Vec<Event>,
    ) -> Result<(), Refusal> {
        self.act(kit, card, out)?;
        if self.over.is_none() && self.energy == 0 {
            self.close(kit, out);
        }
        Ok(())
    }
    /// Ends the turn with Energy left.
    pub(super) fn pass(&mut self, kit: &Kit, out: &mut Vec<Event>) -> Result<(), Refusal> {
        if self.over.is_some() {
            return Err(Refusal::Over);
        }
        self.close(kit, out);
        Ok(())
    }

    /// Simulates one legal turn through the exact combat engine, including
    /// the enemy's answer. It never advances the live fight.
    fn auto_after(&self, kit: &Kit, turn: &[Card]) -> Option<(Self, Vec<Card>)> {
        if self.over.is_some() || self.energy == 0 {
            return None;
        }
        let mut after = self.clone();
        let mut played = Vec::new();
        let mut scratch = Vec::new();
        for &card in turn {
            if after.over.is_some() || after.round != self.round {
                break;
            }
            if after.energy < card.cost() {
                if played.is_empty() {
                    return None;
                }
                break;
            }
            after.play(kit, card, &mut scratch).ok()?;
            played.push(card);
        }
        if after.over.is_none() && after.round == self.round {
            after.pass(kit, &mut scratch).ok()?;
        }
        Some((after, played))
    }

    /// HP, progress, and resources carried into the next turn. Tarot gifts,
    /// shadows, charms and sky effects enter this score through simulation,
    /// never through a separate set of automatic-combat bonuses.
    fn auto_worth(&self, kit: &Kit) -> i32 {
        match self.over {
            Some(true) => return 1_000_000 + i32::from(self.hp) * 30,
            Some(false) => return -1_000_000,
            None => {}
        }
        let pressure = [0, 8, 25, 80][usize::from(self.pressure.min(PRESSURE_MOST))];
        i32::from(self.hp) * 30
            - i32::from(self.foe.hp) * (25 + 5 * i32::from(self.anger(kit)))
            - pressure
            + i32::from(self.prepared) * 12
            + i32::from(self.grace) * 8
            + i32::from(self.foe.weak) * 20
            - i32::from(self.weak) * 20
    }

    /// A deterministic plan for this turn, at most two cards. The ten legal
    /// full turns plus Ground–Signature are considered. Older journeys also
    /// looked a full round ahead. Partial turns keep only affordable cards.
    /// Stable order breaks ties, so retries and restored saves choose alike.
    pub(super) fn auto_turn(&self, kit: &Kit) -> Vec<Card> {
        self.auto_turn_policy(kit, false)
    }

    pub(super) fn auto_turn_holding_special(&self, kit: &Kit) -> Vec<Card> {
        self.auto_turn_policy(kit, true)
    }

    fn auto_turn_policy(&self, kit: &Kit, hold_special: bool) -> Vec<Card> {
        // New journeys use the visible telegraph and the hero's basic moves.
        // Leave build combinations and predicting the next round to the player.
        if self.mirror_rules && (self.intent_obscured(kit) || self.hp > self.max_hp / 2) {
            if self.energy == 0 || self.over.is_some() {
                return Vec::new();
            }
            let one = self.energy == 1;
            let single_or_pair = |first, second| {
                if one {
                    vec![first]
                } else {
                    vec![first, second]
                }
            };
            if self.intent_obscured(kit) {
                return single_or_pair(Card::Ground, Card::Strike);
            }
            let (intent, hits) = self.coming(kit);
            let danger = hits.iter().sum::<i16>() - self.block;
            if self.foe.hp + self.foe.block <= 6 && self.foe_counter < self.hp {
                return single_or_pair(Card::Strike, Card::Guard);
            }
            if self.pressure >= PRESSURE_MOST || (self.pressure >= 2 && intent.pressure > 0) {
                return single_or_pair(Card::Ground, Card::Strike);
            }
            if !one && !hold_special && self.grace >= GRACE_FULL && danger < self.hp {
                return vec![Card::Signature];
            }
            if danger >= 6 {
                return if one {
                    vec![Card::Guard]
                } else {
                    vec![Card::Strike, Card::Guard]
                };
            }
            return single_or_pair(Card::Strike, Card::Strike);
        }
        let mut best = (i32::MIN, Vec::new());
        let candidates = || {
            TURNS
                .iter()
                .map(|(_, cards)| *cards)
                .chain(std::iter::once(&[Card::Ground, Card::Signature][..]))
                // Filter complete candidate sequences and lookahead, not just
                // the current Grace value: Ground can fill it during this turn.
                .filter(|cards| !hold_special || !cards.contains(&Card::Signature))
        };
        for turn in candidates() {
            // Fog has a real action cost: the automatic hero first grounds
            // to reveal intent. Only the now-revealed state informs its next
            // action; it never exploits a hidden exact enemy damage value.
            if self.intent_obscured(kit) && turn.first() != Some(&Card::Ground) {
                continue;
            }
            let Some((after, cards)) = self.auto_after(kit, turn) else {
                continue;
            };
            let immediate = after.auto_worth(kit);
            let future = if self.mirror_rules || after.over.is_some() {
                immediate
            } else {
                candidates()
                    .filter(|next| {
                        !after.intent_obscured(kit) || next.first() == Some(&Card::Ground)
                    })
                    .filter_map(|next| after.auto_after(kit, next))
                    .map(|(later, _)| later.auto_worth(kit))
                    .max()
                    .unwrap_or(immediate)
            };
            let value = immediate + 2 * future;
            if value > best.0 {
                best = (value, cards);
            }
        }
        best.1
    }

    pub(super) fn tactic_reason(&self, kit: &Kit, tactic: Tactic) -> Option<&'static str> {
        if self.over.is_some() {
            return Some("Fight finished");
        }
        if self.energy < tactic.cost() {
            return Some("Not enough Energy");
        }
        if let Some(technique) = tactic.tarot() {
            if !kit.tarot.contains(&technique) {
                return Some("This tarot technique is not learned for this road");
            }
            if self.tarot_used & (1 << technique as u8) != 0 {
                return Some("Used in this fight");
            }
            if technique == Tarot::Judgement
                && self.tarot_last.is_none_or(|last| {
                    last == Tarot::Judgement || self.tarot_used & (1 << last as u8) == 0
                })
            {
                return Some("Use another tarot technique first");
            }
            if technique == Tarot::World && self.tarot_used.count_ones() < 2 {
                return Some("Use two different tarot techniques first");
            }
        }
        if tactic == Tactic::Signature && !self.mirror_rules && self.grace < GRACE_FULL {
            return Some("Fill Special charge to 3");
        }
        if let Some(item) = tactic.item() {
            if !kit.equipment.contains(item) {
                return Some("Not equipped for this road");
            }
            if self.equipment_used & (1 << item as u8) != 0 {
                return Some("Used in this fight");
            }
            if matches!(
                item,
                Equipment::MercyVessel | Equipment::BoundarySeal | Equipment::RhythmDrum
            ) && self.grace == 0
            {
                return Some("Needs 1 Special charge");
            }
        }
        None
    }

    pub(super) fn play_tactic(
        &mut self,
        kit: &Kit,
        tactic: Tactic,
        out: &mut Vec<Event>,
    ) -> Result<(), Refusal> {
        if self.tactic_reason(kit, tactic).is_some() {
            return Err(Refusal::Energy);
        }
        self.act_technique(kit, tactic.card(), tactic.item(), tactic.tarot(), out)?;
        if self.over.is_none() && self.energy == 0 {
            self.close(kit, out);
        }
        Ok(())
    }

    pub(super) fn tactics(&self, kit: &Kit) -> serde_json::Value {
        let options = kit
            .tarot
            .iter()
            .copied()
            .map(Tactic::from_tarot)
            .chain(Tactic::BASIC)
            .chain(
                [kit.equipment.attack, kit.equipment.defence]
                    .into_iter()
                    .flatten()
                    .map(Equipment::tactic),
            );
        let avatar = super::roster::of(kit.avatar);
        serde_json::Value::Array(options.map(|tactic| {
            let reason = self.tactic_reason(kit, tactic);
            let uses = if let Some(tarot) = tactic.tarot() {
                Some(u8::from(self.tarot_used & (1 << tarot as u8) == 0))
            } else {
                tactic.item().map(|item| u8::from(self.equipment_used & (1 << item as u8) == 0))
            };
            let sees = if reason.is_none() {
                self.foresee_technique(kit, tactic.card(), tactic.item(), tactic.tarot())
            } else {
                None
            };
            let text = if self.mirror_rules && tactic == Tactic::Signature {
                if self.grace < GRACE_FULL {
                    "Cast early and risk your shadow. At 3 charge, cast a stronger Special without the shadow."
                } else {
                    "Spend 3 charge for a stronger Special without the shadow."
                }
            } else {
                tactic.text()
            };
            serde_json::json!({
                "id": tactic.id(), "tarot": tactic.tarot().map(Tarot::id),
                "name": if tactic == Tactic::Signature {avatar.signature} else {tactic.name()},
                "text": text, "category": tactic.category(), "enabled": reason.is_none(),
                "equipped": tactic.item().is_some(), "cost": tactic.cost(), "usesLeft": uses,
                "reason": reason, "unlock": tactic.tarot().map(Tarot::unlock), "sees": sees
            })
        }).collect())
    }

    pub(super) fn technique_notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if self.tarot_veil > 0 {
            notes.push(format!(
                "Moon veil: enemy hits lose 2 damage for {} more enemy {}.",
                self.tarot_veil,
                if self.tarot_veil == 1 {
                    "turn"
                } else {
                    "turns"
                }
            ));
        }
        if self.tarot_retains > 0 {
            notes.push(format!(
                "Carry up to {} unused Shield into your next turn.",
                self.tarot_retains
            ));
        }
        if self.tarot_delay {
            notes.push(if self.arrival_delay() {
                "The reinforcement waits this turn.".into()
            } else {
                "The Hanged Man delays the next enemy action.".into()
            });
        }
        notes
    }
    pub(super) fn tarot_counter(&mut self, n: i16, out: &mut Vec<Event>) {
        let was = self.counter;
        self.counter = self.counter.max(n);
        if self.counter > was {
            tell(out, What::Counter, self.counter - was);
        }
    }
    fn tarot_before(&mut self, kit: &Kit, card: Tarot, out: &mut Vec<Event>) {
        let stress = match card {
            Tarot::Fool
            | Tarot::Magician
            | Tarot::Chariot
            | Tarot::Wheel
            | Tarot::Justice
            | Tarot::Tower => 1,
            Tarot::Devil => 2,
            _ => 0,
        };
        if stress > 0 {
            let before = self.pressure;
            self.press(kit, stress, out);
            tell(out, What::Pressure, i16::from(self.pressure - before));
        }
        match card {
            Tarot::Death => {
                let shield = std::mem::take(&mut self.block);
                if shield > 0 {
                    tell(out, What::Block, -shield);
                }
            }
            Tarot::Tower => {
                let removed = self.foe.block.min(8);
                self.foe.block -= removed;
                if removed > 0 {
                    tell(out, What::FoeBlocked, removed);
                }
            }
            _ => {}
        }
    }
    fn tarot_after(
        &mut self,
        kit: &Kit,
        card: Tarot,
        last: Option<Tarot>,
        stress_before: u8,
        enemy_hp: i16,
        out: &mut Vec<Event>,
    ) {
        match card {
            Tarot::Fool => self.shield(2, out),
            Tarot::Magician => {
                if self.energy < kit.energy_cap() {
                    self.energy += 1;
                    tell(out, What::Energy, 1);
                }
            }
            Tarot::HighPriestess | Tarot::Strength => {
                if !self.foe.weak {
                    self.foe.weak = true;
                    tell(out, What::FoeWeak, 1);
                }
                if card == Tarot::Strength {
                    self.ease(1, out);
                }
            }
            Tarot::Empress => self.mend(3, out),
            Tarot::Emperor => {
                self.weak = true;
                self.now |= R_CARRY_WEAK;
                tell(out, What::Weak, 1);
            }
            Tarot::Hierophant | Tarot::Wheel => self.gain_grace(1, out),
            Tarot::Lovers => self.ready(3, out),
            Tarot::Hermit => self.opening_ward(4),
            Tarot::Justice => self.tarot_counter(3, out),
            Tarot::HangedMan => self.tarot_delay = true,
            Tarot::Temperance => {
                self.ease(1, out);
                self.shield(
                    i16::from(stress_before.saturating_sub(self.pressure)) * 2,
                    out,
                );
                self.mend(2, out);
            }
            Tarot::Devil => self.mend((enemy_hp.max(0) - self.foe.hp.max(0)).clamp(0, 3), out),
            Tarot::Star => {
                self.mend(4, out);
                self.gain_grace(1, out);
            }
            Tarot::Moon => self.tarot_veil = 2,
            Tarot::Sun => {
                self.mend(1, out);
                self.gain_grace(2, out);
            }
            Tarot::Judgement => {
                if let Some(last) = last {
                    self.tarot_used &= !(1 << last as u8);
                    self.tarot_last = None;
                }
            }
            Tarot::World => {
                self.mend(2, out);
                self.ease(2, out);
                self.ready(2, out);
            }
            _ => {}
        }
    }

    fn companion_action(&mut self, kit: &Kit, card: Card, out: &mut Vec<Event>) {
        if card == Card::Ground {
            self.companion_grounded = true;
        }
        let Some(ally) = &kit.companion else {
            return;
        };
        if self.companion_used {
            return;
        }
        let trigger = match ally.kind {
            companions::Kind::NewMoonMoth => Card::Ground,
            companions::Kind::FullMoonWolf => Card::Strike,
            _ => Card::Guard,
        };
        if card != trigger {
            return;
        }
        self.companion_used = true;
        let effect = Effect {
            id: ally.id(),
            name: ally.name(),
            motif: ally.id(),
        };
        out.push(Event {
            what: What::Companion,
            amount: 0,
            note: Some(match ally.kind {
                companions::Kind::NewMoonMoth => "Moon Moth strengthens your shield and charge",
                companions::Kind::FullMoonWolf => "Moon Wolf strengthens this attack",
                companions::Kind::JupiterStag => "Jupiter Stag prepares your attack and charge",
                companions::Kind::VenusDove => "Venus Dove heals and shields you",
                companions::Kind::SaturnTortoise => "Saturn Tortoise raises your shield",
            }),
            sky: None,
            transit: None,
            effect: Some(effect),
        });
        match ally.kind {
            companions::Kind::NewMoonMoth => {
                self.gain_grace(1, out);
                self.shield(2, out);
            }
            companions::Kind::FullMoonWolf => self.ready(2, out),
            companions::Kind::JupiterStag => {
                self.ready(1, out);
                self.gain_grace(1, out);
            }
            companions::Kind::VenusDove => {
                self.mend(1, out);
                self.shield(1, out);
            }
            companions::Kind::SaturnTortoise => self.shield(3, out),
        }
        match ally.point {
            Some(0 | 9) => self.mend(1, out),
            Some(1) => {
                self.ease(1, out);
            }
            Some(2) if self.energy < ENERGY => {
                self.energy += 1;
                tell(out, What::Energy, 1);
            }
            Some(3) => self.gain_grace(1, out),
            Some(4) => self.ready(1, out),
            Some(6) => self.shield(2, out),
            Some(7) if self.counter < 1 => {
                self.counter = 1;
                tell(out, What::Counter, 1);
            }
            Some(8) => self.shield(1, out),
            _ => {}
        }
        if ally.tense && !self.companion_grounded && self.now & R_SKY == 0 {
            self.now |= R_SKY;
            let before = self.pressure;
            self.press(kit, 1, out);
            tell(out, What::Pressure, i16::from(self.pressure - before));
        }
        out.push(Event {
            what: What::EffectEnd,
            amount: 0,
            note: None,
            sky: None,
            transit: None,
            effect: Some(effect),
        });
    }

    /// What a card would do if it were played now, or `None` if it cannot be.
    /// A card that spends the last Energy is shown with what the finished
    /// turn then brings, a backlash included.
    pub(super) fn foresee(&self, kit: &Kit, card: Card) -> Option<Foreseen> {
        self.foresee_using(kit, card, None)
    }
    fn foresee_using(&self, kit: &Kit, card: Card, item: Option<Equipment>) -> Option<Foreseen> {
        self.foresee_technique(kit, card, item, None)
    }
    fn foresee_technique(
        &self,
        kit: &Kit,
        card: Card,
        item: Option<Equipment>,
        tarot: Option<Tarot>,
    ) -> Option<Foreseen> {
        let mut then = self.clone();
        let mut events = Vec::new();
        then.act_technique(kit, card, item, tarot, &mut events)
            .ok()?;
        let ends = then.over.is_none() && then.energy == 0;
        if ends {
            then.settle(kit, &mut events);
        }
        // Preserve the card's Stress change before a backlash empties the
        // meter. Resolve the real backlash and any resulting gift upgrades
        // on this clone, never projecting hidden enemy damage.
        let pressure = then.pressure;
        let grace = then.grace;
        if ends {
            then.backlash(kit, &mut events);
            then.upgrade_gifts(kit, &mut events);
        }
        let sum = |what: What| -> i16 {
            events
                .iter()
                .filter(|e| e.what == what)
                .map(|e| e.amount)
                .sum()
        };
        let any = |what: What| events.iter().any(|e| e.what == what);
        let gained = |what: What| -> i16 {
            events
                .iter()
                .filter(|e| e.what == what && e.amount > 0)
                .map(|e| e.amount)
                .sum()
        };
        let boost_gained = gained(What::Prepared);
        let charge_gained = gained(What::Grace);
        let change = |now: u8, was: u8| i8::try_from(i16::from(now) - i16::from(was)).unwrap_or(0);
        Some(Foreseen {
            hit: sum(What::Hit) + sum(What::FoeBlocked),
            hp_damage: (self.foe.hp - then.foe.hp).clamp(0, self.foe.hp.max(0)),
            block_removed: if item == Some(Equipment::FateSpindle) || tarot == Some(Tarot::Wheel) {
                self.foe.block - then.foe.block
            } else {
                sum(What::FoeBlocked)
            },
            block: then.block - self.block,
            heal: sum(What::Heal),
            pressure: change(pressure, self.pressure),
            prepared: change(then.prepared, self.prepared),
            counter: (then.counter - self.counter).max(0),
            weakens: then.foe.weak && !self.foe.weak,
            shadow: any(What::Shadow),
            sky_presses: any(What::SkyPresses),
            exalted: any(What::Exalted),
            ends,
            backlash: sum(What::Backlash),
            wins: then.over == Some(true),
            energy: change(then.energy, self.energy),
            grace: change(grace, self.grace),
            reveals: self.intent_obscured(kit) && then.transit_clarity > 0,
            delays: then.tarot_delay && !self.tarot_delay,
            self_hp_after: then.hp,
            // A companion can heal before a counter lands. Also respect
            // overkill and the last HP retained on a mutual knockout.
            incoming_counter: (self.hp + sum(What::Heal) - then.hp - sum(What::Backlash))
                .clamp(0, sum(What::FoeCounter).max(0)),
            loses: then.over == Some(false),
            backlash_triggered: any(What::Backlash),
            boost_spent: boost_gained + i16::from(self.prepared) - i16::from(then.prepared),
            boost_gained,
            boost_after: then.prepared,
            // A backlash empties charge separately. Count only actual
            // ability costs, even if a gift then refunds some charge.
            charge_spent: charge_gained - sum(What::Grace)
                + if any(What::Exalted) {
                    i16::from(GRACE_FULL)
                } else {
                    0
                },
            charge_gained,
            charge_after: then.grace,
            energy_gained: gained(What::Energy),
            next_attack_penalty: if then.weak && any(What::Weak) {
                WEAKENED
            } else {
                0
            },
            retain_shield: if tarot == Some(Tarot::Hermit) || item == Some(Equipment::RhythmDrum) {
                then.tarot_retains
            } else {
                0
            },
            veil_turns: if tarot == Some(Tarot::Moon) {
                then.tarot_veil
            } else {
                0
            },
            recovers: if tarot == Some(Tarot::Judgement) && then.tarot_last.is_none() {
                self.tarot_last.map(Tarot::name)
            } else {
                None
            },
            transits: events
                .into_iter()
                .filter_map(|e| e.transit)
                // Fog already present on entering the round is not a cost
                // of casting this particular card.
                .filter(|t| t.stat != "visibility" || t.delta > 0)
                .collect(),
            fatal_reply: if ends
                && then.over.is_none()
                && (self.rival.is_none() || self.mirror_rules)
                && !self.intent_obscured(kit)
                && !then.intent_obscured(kit)
            {
                let mut reply = then.clone();
                reply.enemy(kit, &mut Vec::new());
                Some(reply.over == Some(false))
            } else {
                None
            },
            incoming_hits: if then.over.is_some() {
                Some(Vec::new())
            } else if self.rival.is_some() && self.mirror_rules {
                Some(then.coming(kit).1)
            } else if self.rival.is_some() || self.intent_obscured(kit) || then.intent_obscured(kit)
            {
                None
            } else {
                let mut hits = if then.foe.interrupted || then.tarot_delay {
                    Vec::new()
                } else {
                    then.blows(kit)
                };
                hits.extend(then.company_hits());
                Some(hits)
            },
            interrupts: then.foe.interrupted && !self.foe.interrupted,
            reflects: then.foe.reflecting && !self.foe.reflecting,
        })
    }

    /// Whether the character's passive has already answered this round.
    pub(super) fn gifted(&self) -> bool {
        self.now & R_PASSIVE != 0
    }
    /// Whether the turn would end in a backlash as the fight stands.
    pub(super) fn backlash_waits(&self) -> bool {
        self.pressure >= PRESSURE_MOST
    }
    /// HP the fight's healing can still give.
    pub(super) fn healing_left(&self) -> u8 {
        HEALING_MOST.saturating_sub(self.healed)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tarot_tests;

#[cfg(test)]
mod mirror_tests;
