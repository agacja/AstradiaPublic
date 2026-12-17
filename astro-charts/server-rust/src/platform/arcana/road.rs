//! The road of an adventure: which place follows which, what a story gives,
//! which charms are offered, and what a won fight secures.
//!
//! A run holds everything it needs to go on: its fights, its dice and the sky
//! it began under. Nothing here reads a clock or a database, so a run saved
//! and read back continues exactly where it stopped, whatever was deployed in
//! between and whatever the sky has moved to since.
pub(super) mod mirror;
pub(super) mod moonwater;
pub(super) mod rites;
pub(super) mod secrets;
pub(super) mod sorcery;
mod starlit;
use super::{
    campaigns::{self, JourneyPath},
    companions,
    equipment::{Equipment, Tactic},
    foes::{self, Foe},
    rules::{self, Boons, Card, Charm, Event, Fight, Kit, Tally},
    sky::Sky,
    trials,
};
use serde::{Deserialize, Serialize};

/// Three playable realms, six chapters each.
pub(super) const CHAPTERS: u8 = 18;
pub(super) const BATTLE_XP: u32 = 10;
pub(super) const ELITE_XP: u32 = 20;
pub(super) const GUARDIAN_XP: u32 = 30;
pub(super) const COMPLETE_XP: u32 = 40;
/// The first win over a friend each day, and the first Daily Gate cleared.
pub(super) const DUEL_XP: u32 = 15;
pub(super) const GATE_XP: u32 = 20;
pub(super) const CAMP_HEALS: i16 = 8;
pub(super) const CAMP_BLOCK: i16 = 4;
/// What the Resting Cup adds to a rest at the camp.
pub(super) const CUP_HEALS: i16 = 3;
/// Content is versioned separately from combat. A saved road keeps its old
/// pools even when its next offer has not yet been drawn.
pub(super) const CONTENT_REVISION: u8 = 4;
const LEGACY_CHARMS: usize = 18;
const LEGACY_TALES: usize = 13;
const FIRST_EXTENSION_CHARMS: usize = 22;
/// Exclusive pillar paths follow the random gifts and never enter their pool.
const RANDOM_CHARMS: usize = 28;
const RANDOM_TALES: usize = 17;
pub(super) const THREE_PILLARS: u8 = 17;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Journey,
    Training,
    Gate,
    Duel,
}
impl Kind {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Kind::Journey => "journey",
            Kind::Training => "training",
            Kind::Gate => "gate",
            Kind::Duel => "duel",
        }
    }
    pub(super) fn named(name: &str) -> Option<Self> {
        [Kind::Journey, Kind::Training, Kind::Gate, Kind::Duel]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Outcome {
    Won,
    Lost,
    /// The player left it.
    Left,
    /// Begun under rules this service no longer plays by.
    Retired,
}

/// A run's own dice (SplitMix64). Its state is saved with the run, so what is
/// still to be drawn is already decided and reconnecting never draws again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Dice(u64);
impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// One of `from`, taken out of it.
    fn draw<T>(&mut self, from: &mut Vec<T>) -> Option<T> {
        if from.is_empty() {
            return None;
        }
        let at = usize::try_from(self.roll() % from.len() as u64).unwrap_or(0);
        Some(from.swap_remove(at))
    }
}

/// What a charm is called and does, in the order of `Charm`.
pub(super) struct Trinket {
    pub charm: Charm,
    pub name: &'static str,
    pub text: &'static str,
}
const fn trinket(charm: Charm, name: &'static str, text: &'static str) -> Trinket {
    Trinket { charm, name, text }
}
pub(super) static CHARMS: [Trinket; 31] = [
    trinket(
        Charm::Iron,
        "Iron Charm",
        "Your first Guard each fight gives 2 more Block.",
    ),
    trinket(
        Charm::LanternShard,
        "Lantern Shard",
        "Your first Strike each fight deals 2 more.",
    ),
    trinket(
        Charm::RootStone,
        "Root Stone",
        "Your first Ground each fight heals 2 HP.",
    ),
    trinket(
        Charm::Mirror,
        "Mirror",
        "The first attack you block whole each fight takes 3 damage back.",
    ),
    trinket(
        Charm::EmberThread,
        "Ember Thread",
        "Your first Ground each fight gives Prepared 2.",
    ),
    trinket(
        Charm::Feather,
        "Feather",
        "Your first Signature each fight gives 2 Block.",
    ),
    trinket(
        Charm::QuietBell,
        "Quiet Bell",
        "The first backlash each fight costs 2 HP, not 3.",
    ),
    trinket(
        Charm::SilverScale,
        "Silver Scale",
        "The first enemy turn that costs you HP each fight leaves the enemy Weak.",
    ),
    trinket(Charm::RestingCup, "Resting Cup", "Camp heals 3 more HP."),
    trinket(
        Charm::StarSeed,
        "Star Seed",
        "Your first Signature below half HP each fight gives 3 Block.",
    ),
    trinket(
        Charm::SealedLetter,
        "Sealed Letter",
        "Your first Signature that deals damage each fight leaves the enemy Weak.",
    ),
    trinket(
        Charm::ClearWater,
        "Clear Water",
        "Your first Ground each fight removes 1 more Pressure.",
    ),
    trinket(
        Charm::TwinCoin,
        "Twin Coin",
        "The second Guard of a turn gives 2 more Block.",
    ),
    trinket(
        Charm::Whetstone,
        "Whetstone",
        "Your Strikes deal 2 more to an enemy that holds Block.",
    ),
    trinket(
        Charm::Hourglass,
        "Hourglass",
        "Enemies start hitting harder two rounds later.",
    ),
    trinket(
        Charm::TideGlass,
        "Tide Glass",
        "The first time Pressure reaches 3 each fight, you gain 5 Block.",
    ),
    trinket(
        Charm::WarmCoal,
        "Warm Coal",
        "You start each fight with 1 more Grace.",
    ),
    trinket(
        Charm::GildedThread,
        "Gilded Thread",
        "An Exalted Signature gives 4 more Block.",
    ),
    trinket(
        Charm::PrismPin,
        "Prism Pin",
        "Your first Strike that spends at least 2 Prepared each fight deals 2 more damage.",
    ),
    trinket(
        Charm::BriarLoop,
        "Briar Loop",
        "Your first Guard immediately after Ground in the same turn each fight readies Counter 3. It does not add to a stronger Counter.",
    ),
    trinket(
        Charm::AnchorKnot,
        "Anchor Knot",
        "Your first Ground that removes at least 2 Pressure each fight gives 3 more Block.",
    ),
    trinket(
        Charm::DawnThread,
        "Dawn Thread",
        "Your first Exalted Signature each fight returns 1 Grace after spending it.",
    ),
    trinket(
        Charm::SplitSeal,
        "Split Seal",
        "Strike hits twice, dividing its damage. If the first hit breaks the enemy's remaining Block, the second deals 2 more. Each hit can trigger an enemy Counter.",
    ),
    trinket(
        Charm::ThornAegis,
        "Thorn Aegis",
        "Your first Guard after Strike each turn converts half its gained Block into Counter, up to 6. It replaces only a weaker Counter.",
    ),
    trinket(
        Charm::MemoryVessel,
        "Memory Vessel",
        "Your first Strike each turn keeps up to 2 of the Prepared it spends, ready for another Strike.",
    ),
    trinket(
        Charm::EmberBalance,
        "Ember Balance",
        "Once each fight, a Signature that leaves at least 2 Pressure clears 2 and grants Prepared 3, but leaves you Weak.",
    ),
    trinket(
        Charm::CrownCircuit,
        "Crown Circuit",
        "Your first Exalted Signature with at least 2 Prepared each fight spends 2 Prepared to return 1 Grace and leave the enemy Weak.",
    ),
    trinket(
        Charm::QuietMirror,
        "Quiet Mirror",
        "Once each fight, fully blocking an attack while you have Pressure clears 1 Pressure, grants Prepared 2 and leaves the enemy Weak.",
    ),
    trinket(
        Charm::PathMercy,
        "Path of Mercy",
        "At the start of each new turn, up to 3 unused Block becomes Prepared. Prepared still caps at 4. Protection can prepare your next attack.",
    ),
    trinket(
        Charm::PathSeverity,
        "Path of Severity",
        "Your first Strike each turn spends 1 Grace, when available, to deal 3 more damage. Stronger Strikes can delay your Exalted Signature.",
    ),
    trinket(
        Charm::PathMiddle,
        "The Middle Path",
        "Your first Ground each turn that removes Pressure also gains 1 Grace, up to 3. Clearing Pressure can bring your Exalted Signature closer.",
    ),
];
pub(super) fn trinket_of(charm: Charm) -> &'static Trinket {
    &CHARMS[charm as usize % CHARMS.len()]
}

/// What a choice on the road gives or costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gain {
    Heal(i16),
    /// Never below 1 HP: a story cannot end an adventure.
    Hurt(i16),
    MaxHp(i16),
    Charm(Charm),
    Grace(u8),
    /// For the next fight only.
    Block(i16),
    Prepared(u8),
    FoeBlock(i16),
    FoeDown(i16),
    FoeWeak,
}
/// What a charm is worth when the player already carries it.
const SPARE_CHARM_HEALS: i16 = 4;
impl Gain {
    /// The gain in words, as the choice and its outcome show it.
    pub(super) fn text(self, kit: &Kit) -> String {
        match self {
            Gain::Heal(n) => format!("Heal {n} HP"),
            Gain::Hurt(n) => format!("Lose up to {n} HP, leaving at least 1"),
            Gain::MaxHp(n) => format!("{n} more HP for this adventure"),
            Gain::Charm(charm) if kit.has(charm) => {
                format!("Heal {SPARE_CHARM_HEALS} HP")
            }
            Gain::Charm(charm) => format!("Gain the {}", trinket_of(charm).name),
            Gain::Grace(n) => format!("{n} Grace"),
            Gain::Block(n) => format!("Start the next fight with {n} Block"),
            Gain::Prepared(n) => format!("Start the next fight with Prepared {n}"),
            Gain::FoeBlock(n) => format!("The next enemy starts with {n} Block"),
            Gain::FoeDown(n) => format!("The next enemy starts {n} HP down"),
            Gain::FoeWeak => "The next enemy starts Weak".to_owned(),
        }
    }
}

pub(super) struct Choice {
    pub label: &'static str,
    /// What happens, told after it is chosen.
    pub told: &'static str,
    pub gains: &'static [Gain],
}
/// A place between fights: a story with a price to weigh, or a discovery.
pub(super) struct Tale {
    pub id: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    pub discovery: bool,
    pub choices: &'static [Choice],
}
const fn choice(label: &'static str, told: &'static str, gains: &'static [Gain]) -> Choice {
    Choice { label, told, gains }
}

pub(super) static TALES: [Tale; 18] = [
    Tale {
        id: "toll-bridge",
        title: "The Toll Bridge",
        text: "A keeper stands at the only bridge. Everyone pays something, she says.",
        discovery: false,
        choices: &[
            choice(
                "Pay in blood",
                "She pricks your palm and sends word ahead. What waits across has not had time to ready itself.",
                &[Gain::Hurt(4), Gain::FoeDown(8)],
            ),
            choice(
                "Pay in time",
                "You wait for the bell. You cross rested, but you are expected.",
                &[Gain::Block(4), Gain::FoeBlock(6)],
            ),
        ],
    },
    Tale {
        id: "sleeping-giant",
        title: "The Sleeping Giant",
        text: "A giant sleeps across the road. A whetstone hangs from a cord at its wrist.",
        discovery: false,
        choices: &[
            choice(
                "Take the whetstone",
                "The cord gives. So does the giant's sleep, for one swat of its hand.",
                &[Gain::Hurt(5), Gain::Charm(Charm::Whetstone)],
            ),
            choice(
                "Walk the long way round",
                "The long way is quiet, and there are berries on it.",
                &[Gain::Heal(3)],
            ),
        ],
    },
    Tale {
        id: "mirror-pool",
        title: "The Mirror Pool",
        text: "The pool shows you as you might be. The water is cold and clear.",
        discovery: false,
        choices: &[
            choice(
                "Look for a long time",
                "You stand a little taller when you leave.",
                &[Gain::MaxHp(3)],
            ),
            choice(
                "Drink",
                "It tastes of nothing, and mends a good deal.",
                &[Gain::Heal(7)],
            ),
        ],
    },
    Tale {
        id: "old-soldier",
        title: "The Old Soldier",
        text: "An old soldier shares his fire. He offers to teach you one thing before you go.",
        discovery: false,
        choices: &[
            choice(
                "Learn the feint",
                "He shows it twice. The second time you nearly see it.",
                &[Gain::Prepared(4)],
            ),
            choice(
                "Learn the stance",
                "Feet first, he says. Everything else follows the feet.",
                &[Gain::Block(6)],
            ),
        ],
    },
    Tale {
        id: "locked-chest",
        title: "The Locked Chest",
        text: "A chest, chained to a root. Something inside it hums.",
        discovery: false,
        choices: &[
            choice(
                "Force the lid",
                "The chain bites back before it breaks. Two coins lie inside, joined at the rim.",
                &[Gain::Hurt(3), Gain::Charm(Charm::TwinCoin)],
            ),
            choice(
                "Sit with it a while",
                "You never learn what hums. You leave lighter than you came.",
                &[Gain::Grace(2)],
            ),
        ],
    },
    Tale {
        id: "crossing-lights",
        title: "Crossing Lights",
        text: "Lights drift over the marsh, away from the road.",
        discovery: false,
        choices: &[
            choice(
                "Follow them",
                "They lead you through cold water to the back of something's camp.",
                &[Gain::Hurt(2), Gain::FoeWeak, Gain::FoeDown(4)],
            ),
            choice(
                "Keep to the road",
                "Dry feet, and an easy mile.",
                &[Gain::Heal(2)],
            ),
        ],
    },
    Tale {
        id: "weaver",
        title: "The Weaver",
        text: "A weaver works at the roadside. She will mend what you carry, or weave you something new.",
        discovery: false,
        choices: &[
            choice(
                "Have it mended",
                "She hums while she works. You feel the stitches hold.",
                &[Gain::Heal(5)],
            ),
            choice(
                "Have something woven",
                "A single gold thread, knotted twice. For your best moment, she says.",
                &[Gain::Charm(Charm::GildedThread)],
            ),
        ],
    },
    Tale {
        id: "quiet-shrine",
        title: "A Quiet Shrine",
        text: "A small shrine, swept clean. Someone still comes here.",
        discovery: true,
        choices: &[
            choice(
                "Sit a while",
                "Nothing happens, slowly. It helps.",
                &[Gain::Heal(5)],
            ),
            choice(
                "Light a candle",
                "The flame stands straight in still air.",
                &[Gain::Grace(2)],
            ),
        ],
    },
    Tale {
        id: "old-well",
        title: "The Old Well",
        text: "A well with a rope worn smooth by other hands.",
        discovery: true,
        choices: &[
            choice("Drink", "Cold enough to wake you.", &[Gain::Heal(4)]),
            choice(
                "Drop a coin",
                "You do not hear it land. Something ahead of you shivers.",
                &[Gain::FoeWeak],
            ),
        ],
    },
    Tale {
        id: "abandoned-camp",
        title: "The Abandoned Camp",
        text: "A camp left in a hurry. Most of it is ash. Two things are not.",
        discovery: true,
        choices: &[
            choice(
                "Take the shield",
                "Dented, and still sound.",
                &[Gain::Block(6)],
            ),
            choice(
                "Take the oiled blade",
                "Someone kept this edge well.",
                &[Gain::Prepared(3)],
            ),
        ],
    },
    Tale {
        id: "standing-stones",
        title: "The Standing Stones",
        text: "Two stones in tall grass: one upright, one lying flat and warm from the sun.",
        discovery: true,
        choices: &[
            choice(
                "Touch the tall stone",
                "It hums, low. You carry a little of it with you.",
                &[Gain::MaxHp(2)],
            ),
            choice(
                "Rest on the flat stone",
                "The warmth goes into your back.",
                &[Gain::Heal(2), Gain::Grace(1)],
            ),
        ],
    },
    Tale {
        id: "orchard",
        title: "The Orchard",
        text: "An orchard nobody tends. The fruit is small and sweet.",
        discovery: true,
        choices: &[
            choice(
                "Eat your fill",
                "Sticky hands, lighter step.",
                &[Gain::Heal(6)],
            ),
            choice(
                "Pocket a seed",
                "One seed, bright as a star when the light catches it.",
                &[Gain::Charm(Charm::StarSeed)],
            ),
        ],
    },
    Tale {
        id: "signpost",
        title: "The Signpost",
        text: "The road splits. The post has two arms, and both have been repainted often.",
        discovery: true,
        choices: &[
            choice(
                "The short way",
                "Steep, and it comes out behind what guards the road.",
                &[Gain::FoeDown(6)],
            ),
            choice(
                "The gentle way",
                "Longer, shaded, and kind to the legs.",
                &[Gain::Heal(3), Gain::Block(3)],
            ),
        ],
    },
    Tale {
        id: "prism-forge",
        title: "The Prism Forge",
        text: "A smith works a bright pin at a cold forge. Carrying it out burns your hand. Waiting lets you learn the shape of the next blow.",
        discovery: false,
        choices: &[
            choice(
                "Carry the hot pin",
                "The burn fades. The pin holds a little of the light, ready for a prepared strike.",
                &[Gain::Hurt(5), Gain::Charm(Charm::PrismPin)],
            ),
            choice(
                "Wait and watch",
                "The smith binds your hand and shows you where the next blow should fall.",
                &[Gain::Heal(3), Gain::Prepared(2)],
            ),
        ],
    },
    Tale {
        id: "bramble-crossing",
        title: "The Bramble Crossing",
        text: "The narrow path passes through thorns. A loop of silver catches among them. The longer path gives you time to set your feet.",
        discovery: false,
        choices: &[
            choice(
                "Reach through the thorns",
                "The thorns leave four small cuts. The loop answers a patient guard with a sting of its own.",
                &[Gain::Hurt(4), Gain::Charm(Charm::BriarLoop)],
            ),
            choice(
                "Take the longer path",
                "You arrive with steady feet and a little strength in reserve.",
                &[Gain::Block(4), Gain::Grace(1)],
            ),
        ],
    },
    Tale {
        id: "anchor-well",
        title: "The Anchor Well",
        text: "An old anchor holds the well rope down. A sailor has left a sound knot on the stone and a full cup beside it.",
        discovery: true,
        choices: &[
            choice(
                "Keep the knot",
                "The knot settles in your palm. Let the weight go before you brace, the sailor wrote.",
                &[Gain::Charm(Charm::AnchorKnot)],
            ),
            choice(
                "Drink from the cup",
                "You drink slowly and leave the knot for someone who needs it.",
                &[Gain::Heal(6)],
            ),
        ],
    },
    Tale {
        id: "last-candle",
        title: "The Last Candle",
        text: "A lamp keeper tends a candle whose wick is a fine thread. She offers the thread, or enough light to ready your next step.",
        discovery: true,
        choices: &[
            choice(
                "Take the thread",
                "A little light stays after your brightest moment.",
                &[Gain::Charm(Charm::DawnThread)],
            ),
            choice(
                "Stand in the light",
                "You leave with a clear purpose and the next strike in mind.",
                &[Gain::Grace(2), Gain::Prepared(2)],
            ),
        ],
    },
    Tale {
        id: "three-pillars",
        title: "The Three Pillars",
        text: "Three paths rise through the Tree. Choose the one that shapes this adventure. These battle rules are Astradia's game adaptations of the pillars, and every path is open to every birth chart.",
        discovery: true,
        choices: &[
            choice(
                "Mercy: protection into preparation",
                "What your shield preserves becomes the strength of the next step.",
                &[Gain::Charm(Charm::PathMercy)],
            ),
            choice(
                "Severity: Grace into stronger Strikes",
                "You spend a little radiance now to cut a clearer way forward.",
                &[Gain::Charm(Charm::PathSeverity)],
            ),
            choice(
                "Middle: cleared Pressure into Grace",
                "What you settle becomes room for your brightest moment.",
                &[Gain::Charm(Charm::PathMiddle)],
            ),
        ],
    },
];

/// A chapter of the realm: its name and the scene that opens it.
pub(super) struct Chapter {
    pub title: &'static str,
    pub scene: &'static str,
}
pub(super) static REALM: &str = "The Gate of Self";
pub(super) static REALM_ABOUT: &str = "The first of twelve realms, one for each house of a chart. The first house is the self: who walks in, and what they carry.";
pub(super) static STORY: [Chapter; 18] = [
    Chapter {
        title: "The Threshold",
        scene: "Mara, the gatekeeper, wakes you beside a broken lantern. Its flame is climbing the road inside a thief's glass bird.",
    },
    Chapter {
        title: "The Mirror Road",
        scene: "The glass bird flies between pools that copy every movement. Mara ties a red thread to your wrist so you can find the real road.",
    },
    Chapter {
        title: "The First Name",
        scene: "The thief has hidden among a village of masked couriers. A bellmaker offers their route book if you clear the guard from his door.",
    },
    Chapter {
        title: "The Borrowed Face",
        scene: "The route book leads to a mask market. A seller holds the thief's broken feather and demands passage through the guarded alley.",
    },
    Chapter {
        title: "The Long Shadow",
        scene: "The feather points toward a tower at sunset. The thief's shadow blocks its stair while the glass bird waits above.",
    },
    Chapter {
        title: "The Open Gate",
        scene: "Mara catches the bird at the tower gate, but its flame has already been sold. A copper receipt names a vault beyond the wall.",
    },
    Chapter {
        title: "The Price of Entry",
        scene: "At the vault entrance, a scarab drags the receipt beneath a bronze door. A porter offers you a second way in through the roots.",
    },
    Chapter {
        title: "The Weight of Gold",
        scene: "Inside, a gold tree has trapped the porter's cart. You need its axle to reach the lower vault before the thief moves the flame again.",
    },
    Chapter {
        title: "The Unpaid Oath",
        scene: "The repaired cart stops at a sealed debt office. Mara finds the thief's signed order beneath the clerk's armed hand.",
    },
    Chapter {
        title: "The Empty Hand",
        scene: "The order buys an empty bowl from the night market. Its vendor shows you the hidden seam where the stolen flame was poured out.",
    },
    Chapter {
        title: "The Living Treasury",
        scene: "The seam leads to roots spreading through the counting room. Water carries sparks between the coins; you follow them toward a locked nursery.",
    },
    Chapter {
        title: "The Balanced Scales",
        scene: "Two guardians weigh every object leaving the nursery. Mara holds the flame's new vessel while you clear the scale bridge.",
    },
    Chapter {
        title: "The First Whisper",
        scene: "The vessel escapes as a flock of burning letters. A wind courier catches one and offers a route to the silver tower.",
    },
    Chapter {
        title: "A Rumor of Wings",
        scene: "Every village sends the flock in a different direction. The courier points to fresh ash on a signpost and an ambush beyond it.",
    },
    Chapter {
        title: "The Unfinished Letter",
        scene: "At an ink-black river, the flock has burned half a bridge. A waiting scribe will finish the crossing if you return his stolen tools.",
    },
    Chapter {
        title: "The Listening Wind",
        scene: "The tools lie beneath knots of trapped wind. Mara holds the bridge ropes while you break a path through their keeper.",
    },
    Chapter {
        title: "The Word Returned",
        scene: "Beyond the bridge, the last burning letter folds itself into a lantern. The thief reaches for it as the courier closes the far door.",
    },
    Chapter {
        title: "The Unspoken Name",
        scene: "Mara places the recovered lantern before the final gate. The thief's last guardian stands between its flame and the road home.",
    },
];

pub(super) struct Realm {
    pub title: &'static str,
    pub about: &'static str,
    pub first: u8,
    pub last: u8,
}
pub(super) static REALMS: [Realm; 3] = [
    Realm {
        title: REALM,
        about: REALM_ABOUT,
        first: 1,
        last: 6,
    },
    Realm {
        title: "The Vault of Worth",
        about: "The second house: what you carry, what you value, and what you can release. Bronze custodians guard a living treasury.",
        first: 7,
        last: 12,
    },
    Realm {
        title: "The Whispering Road",
        about: "The third house: words, messages, and the space to listen. Voices gather into opponents along a road of silver air.",
        first: 13,
        last: 18,
    },
];
pub(super) fn realm(chapter: u8) -> &'static Realm {
    &REALMS[usize::from(chapter.clamp(1, CHAPTERS) - 1) / 6]
}
/// The nine named realms that are not playable yet.
pub(super) static REALMS_AHEAD: [&str; 9] = [
    "The Hearth Below",
    "The Stage of Fire",
    "The Workshop",
    "The Two Thrones",
    "The Deep Water",
    "The Far Shore",
    "The Summit",
    "The Commons",
    "The Hidden Sea",
];

/// How much tougher a chapter's enemies stand: their HP in hundredths of the
/// first chapter's, and what each of their attacks deals on top.
pub(super) const fn hardship(chapter: u8) -> (i16, i16) {
    let past = chapter.saturating_sub(1) as i16;
    (100 + 4 * past, past / 3)
}
/// The Daily Gate stands as the realm's fourth chapter does, for everyone.
const GATE_HARDSHIP: u8 = 4;

/// The places of a road, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Node {
    CampaignOpening,
    CampaignBranch,
    CampaignTrial,
    Trial,
    /// One exclusive build engine, chosen before the first battle.
    Pillar,
    Forge,
    Chance,
    Bargain,
    Sanctuary,
    Echo(bool),
    /// One of the road's ordinary enemies.
    Battle(usize),
    Offer,
    Fork,
    Tale,
    Camp,
    Route,
    /// The elite, or the third ordinary enemy on the safer way.
    Third,
    /// The elite's own charm, on that way only.
    Spoils,
    Elite,
    Guardian,
    /// The one fight of a lesson or a duel.
    Lone,
    End,
}
const JOURNEY: [Node; 12] = [
    Node::Battle(0),
    Node::Offer,
    Node::Fork,
    Node::Tale,
    Node::Battle(1),
    Node::Offer,
    Node::Camp,
    Node::Route,
    Node::Third,
    Node::Spoils,
    Node::Guardian,
    Node::End,
];
/// Four automatic battles, with a choice between each and a gift after
/// every non-final victory. The twelve places include the build choices.
const JOURNEY_EXTENDED: [Node; 13] = [
    Node::Pillar,
    Node::Battle(0),
    Node::Offer,
    Node::Fork,
    Node::Tale,
    Node::Battle(1),
    Node::Offer,
    Node::Camp,
    Node::Route,
    Node::Third,
    Node::Offer,
    Node::Guardian,
    Node::End,
];
// Eighteen visible stops: four fights, five gifts, one Forge, and eight
// short story/route/rest decisions. Variant is chosen once and saved.
const JOURNEY_ROADS: [[Node; 19]; 3] = [
    [
        Node::Pillar,
        Node::Battle(0),
        Node::Offer,
        Node::Echo(false),
        Node::Offer,
        Node::Chance,
        Node::Battle(1),
        Node::Offer,
        Node::Sanctuary,
        Node::Forge,
        Node::Route,
        Node::Third,
        Node::Offer,
        Node::Bargain,
        Node::Echo(true),
        Node::Offer,
        Node::Camp,
        Node::Guardian,
        Node::End,
    ],
    [
        Node::Pillar,
        Node::Battle(0),
        Node::Offer,
        Node::Bargain,
        Node::Fork,
        Node::Tale,
        Node::Battle(1),
        Node::Offer,
        Node::Forge,
        Node::Sanctuary,
        Node::Chance,
        Node::Offer,
        Node::Route,
        Node::Third,
        Node::Offer,
        Node::Camp,
        Node::Offer,
        Node::Guardian,
        Node::End,
    ],
    [
        Node::Pillar,
        Node::Battle(0),
        Node::Offer,
        Node::Chance,
        Node::Echo(false),
        Node::Offer,
        Node::Sanctuary,
        Node::Battle(1),
        Node::Offer,
        Node::Bargain,
        Node::Forge,
        Node::Route,
        Node::Third,
        Node::Offer,
        Node::Camp,
        Node::Echo(true),
        Node::Offer,
        Node::Guardian,
        Node::End,
    ],
];
// Revision four keeps eighteen visible stops but gives every new gift a fight
// within two stops. Both forges are reachable; the second follows every gift.
// Revision three remains above verbatim, because saved step indices are public.
const JOURNEY_QUICK: [[Node; 19]; 3] = [
    [
        Node::Pillar,
        Node::Offer,
        Node::Battle(0),
        Node::Offer,
        Node::Chance,
        Node::Battle(1),
        Node::Offer,
        Node::Forge,
        Node::Battle(2),
        Node::Offer,
        Node::Camp,
        Node::Battle(0),
        Node::Offer,
        Node::Route,
        Node::Third,
        Node::Forge,
        Node::Sanctuary,
        Node::Guardian,
        Node::End,
    ],
    [
        Node::Pillar,
        Node::Offer,
        Node::Battle(0),
        Node::Offer,
        Node::Bargain,
        Node::Battle(1),
        Node::Offer,
        Node::Forge,
        Node::Battle(2),
        Node::Offer,
        Node::Camp,
        Node::Battle(0),
        Node::Offer,
        Node::Route,
        Node::Third,
        Node::Forge,
        Node::Sanctuary,
        Node::Guardian,
        Node::End,
    ],
    [
        Node::Pillar,
        Node::Offer,
        Node::Battle(0),
        Node::Offer,
        Node::Echo(false),
        Node::Battle(1),
        Node::Offer,
        Node::Forge,
        Node::Battle(2),
        Node::Offer,
        Node::Camp,
        Node::Battle(0),
        Node::Offer,
        Node::Route,
        Node::Third,
        Node::Forge,
        Node::Echo(true),
        Node::Guardian,
        Node::End,
    ],
];

const fn living_roads() -> [[Node; 20]; 3] {
    let mut roads = [[Node::End; 20]; 3];
    let mut variant = 0;
    while variant < 3 {
        let mut old = 0;
        while old < 19 {
            roads[variant][old + if old >= 9 { 1 } else { 0 }] = JOURNEY_QUICK[variant][old];
            old += 1;
        }
        roads[variant][9] = Node::Trial;
        variant += 1;
    }
    roads
}
const JOURNEY_LIVING: [[Node; 20]; 3] = living_roads();

// After the trial, take one gift into the rematch and rest before the fork.
// Keep the original table for saved journeys, including already-issued offers.
const JOURNEY_MIRROR: [[Node; 20]; 3] = {
    let mut roads = living_roads();
    let mut i = 0;
    while i < roads.len() {
        roads[i][11] = Node::Battle(0);
        roads[i][12] = Node::Offer;
        roads[i][13] = Node::Camp;
        i += 1;
    }
    roads
};

/// Ten visible stops: a connected scene, two build choices, three fights,
/// a chapter-specific playable machine, a real risk/recovery fork, camp and forge.
const CAMPAIGN: [Node; 11] = [
    Node::CampaignOpening,
    Node::Offer,
    Node::Battle(0),
    Node::CampaignTrial,
    Node::Offer,
    Node::CampaignBranch,
    Node::Third,
    Node::Camp,
    Node::Forge,
    Node::Guardian,
    Node::End,
];

const GATE: [Node; 6] = [
    Node::Battle(0),
    Node::Offer,
    Node::Elite,
    Node::Camp,
    Node::Guardian,
    Node::End,
];
const SINGLE: [Node; 2] = [Node::Lone, Node::End];

/// Where a run stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Stage {
    CampaignStory(bool),
    CampaignTrial(campaigns::Trial),
    Trial(trials::Trial),
    Fight(Box<Fight>),
    /// Charms to choose one from.
    Offer(Vec<Charm>),
    Forge,
    Chance,
    Bargain,
    Sanctuary,
    Echo(bool),
    /// Two ways on: a story and a discovery, as places in `TALES`.
    Fork([u8; 2]),
    Tale(u8),
    Camp,
    Route,
    Done,
}

/// Public, factual encounter previews contain no hidden random result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Odds {
    pub numerator: u8,
    pub denominator: u8,
}
pub(super) struct RoadChoice {
    pub title: &'static str,
    pub text: String,
    pub enabled: bool,
    pub odds: Option<Odds>,
}
pub(super) struct RoadEncounter {
    pub title: &'static str,
    pub text: &'static str,
    pub choices: Vec<RoadChoice>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct EventTold {
    pub title: String,
    pub text: String,
}

/// Who and what a road was cast with when it began.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Cast {
    pub foes: [u8; 3],
    pub elite: u8,
    pub guardian: u8,
    pub story: u8,
    pub discovery: u8,
}

/// The friend a duel is fought against.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Opponent {
    pub id: String,
    /// The name the friend goes by.
    pub name: String,
    pub avatar: u8,
    pub level: u8,
}

/// Something secured on the road, for the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Reward {
    /// The place it was earned at: a reward is paid once per place of a run.
    pub node: u8,
    pub xp: u32,
    pub why: &'static str,
}

/// Why a move was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refused {
    /// The run has ended.
    Over,
    Energy,
    /// The run is not at a place where that can be done.
    NotNow,
    NoSuchChoice,
    /// The lesson asks for another card first.
    Lesson,
}

/// What one move did.
#[derive(Debug, Default)]
pub(super) struct Step {
    pub events: Vec<Event>,
    pub rewards: Vec<Reward>,
    /// A fight was won with this move.
    pub fought: bool,
    pub unlock: Option<Equipment>,
}

/// One adventure, lesson, Daily Gate or duel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Run {
    pub rules: u16,
    /// Assigned once at the start, then carried by the saved run. Old saves
    /// intentionally have no seal even if the account now owns one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vision: Option<rules::Vision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) vision_status: Option<String>,
    /// Missing on an older save means the original encounter and reward pools.
    #[serde(default)]
    pub content_revision: u8,
    #[serde(default)]
    memory: mirror::Memory,
    #[serde(default)]
    trail: moonwater::Trail,
    #[serde(default)]
    rites: rites::Rites,
    #[serde(default)]
    sorcery: sorcery::Sorcery,
    #[serde(default)]
    secrets: secrets::Secrets,
    #[serde(default)]
    fate: starlit::Fate,
    #[serde(default)]
    pub fell_to: Option<u8>,
    #[serde(default)]
    pub journey_path: JourneyPath,
    #[serde(default)]
    pub sky_bonus_xp: u32,
    #[serde(default)]
    pub road_variant: u8,
    #[serde(default)]
    pub story_helped: bool,
    #[serde(default)]
    pub event_told: Option<EventTold>,
    pub kind: Kind,
    pub chapter: u8,
    pub kit: Kit,
    pub hp: i16,
    pub max_hp: i16,
    pub grace: u8,
    pub step: u8,
    pub stage: Stage,
    /// What the next fight starts with.
    pub boons: Boons,
    dice: Dice,
    pub cast: Cast,
    /// Whether the harder way was taken at the fork before the guardian.
    pub elite: bool,
    pub sky: Option<Sky>,
    /// XP secured so far.
    pub xp: u32,
    pub won: u8,
    pub totals: Tally,
    /// Actual adverse sky applications observed while playing this run. Old
    /// saves only have an aggregate tally, which cannot identify a condition.
    #[serde(default)]
    pub sky_pressures: Vec<(rules::Weather, u16)>,
    /// The kinds of enemy and the tale met on this road, for the codex.
    pub met: Vec<u8>,
    pub tale: Option<u8>,
    /// The tale and choice just made, shown until the next move.
    pub told: Option<(u8, u8)>,
    /// Which lesson a training run is at.
    pub lesson: u8,
    pub rival: Option<Opponent>,
    /// The day of a Daily Gate, as days from the common era.
    pub day: Option<i32>,
    pub outcome: Option<Outcome>,
    /// After a defeat: what ended it, and what to try.
    pub cause: Option<String>,
    pub advice: Option<String>,
    /// A Daily Gate's score.
    pub score: u32,
    /// The HP the last enemy still had, when the run was lost.
    pub short_by: i16,
}

/// The lessons of a training run: its name, what it says, and the cards it
/// lets through.
pub(super) struct Lesson {
    pub title: &'static str,
    pub text: &'static str,
    pub cards: &'static [Card],
}
pub(super) static LESSONS: [Lesson; 4] = [
    Lesson {
        title: "Attack and Guard",
        text: "Try Attack for 6 damage or Guard for 6 Shield. Your hero follows with the other move. Look above the enemy to see its reply.",
        cards: &[Card::Strike, Card::Guard],
    },
    Lesson {
        title: "Stress and Steady",
        text: "The Shade adds 2 Stress. Steady clears 2 Stress and gives 3 Shield. Ending a turn at 3 Stress costs 3 Health.",
        cards: &[Card::Ground],
    },
    Lesson {
        title: "Your Special",
        text: "Your hero spends 2 Energy on a Special. The shadow can add Stress if you cast too early.",
        cards: &[Card::Signature],
    },
    Lesson {
        title: "Finish it",
        text: "Your Special gains 1 charge each turn. At 3 it grows stronger and its shadow stays quiet. Your hero will finish this fight.",
        cards: &Card::ALL,
    },
];

impl Run {
    pub(super) fn equip_vision(&mut self, id: &str) {
        if self.vision.is_some() || !matches!(self.kind, Kind::Journey | Kind::Duel) {
            return;
        }
        let Some(vision) = rules::Vision::named(id) else {
            return;
        };
        self.vision = Some(vision);
        if let Stage::Fight(fight) = &mut self.stage {
            fight.lend_vision(vision);
        }
    }

    pub(super) fn vision_id(&self) -> Option<&str> {
        self.vision.map(rules::Vision::id)
    }

    pub(super) fn vision_used(&self) -> bool {
        matches!(&self.stage, Stage::Fight(fight) if fight.vision_used())
    }

    fn new(kind: Kind, kit: Kit, seed: u64) -> Self {
        let hp = kit.max_hp();
        Self {
            rules: rules::RULES,
            vision: None,
            vision_status: None,
            content_revision: CONTENT_REVISION,
            memory: mirror::Memory::default(),
            trail: moonwater::Trail::default(),
            rites: rites::Rites::default(),
            sorcery: sorcery::Sorcery::default(),
            secrets: secrets::Secrets::default(),
            fate: starlit::Fate::default(),
            fell_to: None,
            journey_path: JourneyPath::Arcana,
            sky_bonus_xp: 0,
            road_variant: 0,
            story_helped: false,
            event_told: None,
            kind,
            chapter: 1,
            kit,
            hp,
            max_hp: hp,
            grace: 0,
            step: 0,
            stage: Stage::Done,
            boons: Boons::default(),
            dice: Dice(seed),
            cast: Cast::default(),
            elite: false,
            sky: None,
            xp: 0,
            won: 0,
            totals: Tally::default(),
            sky_pressures: Vec::new(),
            met: Vec::new(),
            tale: None,
            told: None,
            lesson: 0,
            rival: None,
            day: None,
            outcome: None,
            cause: None,
            advice: None,
            score: 0,
            short_by: 0,
        }
    }

    /// Casts a road from the run's dice: three different ordinary enemies, an
    /// elite, a story and a discovery. The guardian goes by the chapter.
    fn cast(&mut self) {
        let expanded = self.content_revision >= 3 && self.kind == Kind::Journey;
        let realm = if expanded {
            self.chapter.saturating_sub(1) / 6
        } else {
            0
        };
        let mut common = if realm == 1 {
            foes::VAULT_COMMON.to_vec()
        } else if realm >= 2 {
            foes::WHISPER_COMMON.to_vec()
        } else if self.content_revision == 0 {
            foes::COMMON.to_vec()
        } else {
            foes::COMMON_EXTENDED.to_vec()
        };
        let mut foes = [0u8; 3];
        for slot in &mut foes {
            *slot = self
                .dice
                .draw(&mut common)
                .and_then(|sort| u8::try_from(sort).ok())
                .unwrap_or(0);
        }
        let mut elites = match realm {
            1 => vec![foes::VAULT_TREASURER],
            2 => vec![foes::WORD_EATER],
            _ => foes::ELITES.to_vec(),
        };
        let mut stories: Vec<u8> = Vec::new();
        let mut discoveries: Vec<u8> = Vec::new();
        let tales = if self.content_revision == 0 {
            LEGACY_TALES
        } else {
            RANDOM_TALES
        };
        for (at, tale) in TALES.iter().take(tales).enumerate() {
            let at = u8::try_from(at).unwrap_or(0);
            if tale.discovery {
                discoveries.push(at);
            } else {
                stories.push(at);
            }
        }
        self.cast = Cast {
            foes,
            elite: self
                .dice
                .draw(&mut elites)
                .and_then(|sort| u8::try_from(sort).ok())
                .unwrap_or(0),
            guardian: u8::try_from(if realm == 1 {
                foes::SCALES_OF_WORTH
            } else if realm >= 2 {
                foes::UNSPOKEN_NAME
            } else if self.content_revision == 0 {
                foes::GUARDIANS[usize::from(self.chapter.is_multiple_of(2))]
            } else {
                foes::GUARDIANS_EXTENDED
                    [usize::from(self.chapter.saturating_sub(1)) % foes::GUARDIANS_EXTENDED.len()]
            })
            .unwrap_or(0),
            story: self.dice.draw(&mut stories).unwrap_or(0),
            discovery: self.dice.draw(&mut discoveries).unwrap_or(0),
        };
        if expanded {
            self.road_variant = (self.dice.roll() % JOURNEY_ROADS.len() as u64) as u8;
        }
    }

    /// An adventure through a chapter of the realm, under `sky`.
    pub(super) fn journey(mut kit: Kit, chapter: u8, sky: Sky, seed: u64) -> Self {
        let sky = sky.upgrade();
        kit.sky.clear();
        kit.transits = sky.transits.clone();
        let mut run = Self::new(Kind::Journey, kit, seed);
        run.chapter = chapter.clamp(1, CHAPTERS);
        run.sky = Some(sky);
        run.cast();
        run.arrive();
        run
    }

    pub(super) fn living_journey(kit: Kit, chapter: u8, sky: Sky, seed: u64) -> Self {
        let mut run = Self::journey(kit, chapter, sky, seed);
        run.content_revision = 5;
        run.kit.companion = run.sky.as_ref().and_then(companions::select);
        run.sky_bonus_xp = run
            .kit
            .companion
            .as_ref()
            .map(|c| c.bonus_xp)
            .unwrap_or_else(|| run.sky.as_ref().map_or(0, companions::sky_bonus));
        run.arrive();
        run
    }

    /// New tarot campaigns explicitly opt into revision six. Existing roads
    /// keep their path, node numbering, sky and content unchanged.
    pub(super) fn tarot_journey(
        kit: Kit,
        chapter: u8,
        sky: Sky,
        seed: u64,
        path: JourneyPath,
    ) -> Self {
        let mut run = Self::living_journey(kit, chapter.clamp(1, path.chapter_count()), sky, seed);
        run.content_revision = 6;
        run.journey_path = path;
        run.arrive();
        run
    }

    /// The Daily Gate of `day`: the same enemies and the same charms on offer
    /// for everyone, each player with their own character under their own sky.
    pub(super) fn gate(mut kit: Kit, sky: Sky, day: i32) -> Self {
        kit.charms.clear();
        kit.equipment = super::equipment::Loadout::default();
        kit.companion = None;
        kit.tarot.clear();
        kit.upgrades.clear();
        kit.evolutions.clear();
        let sky = sky.upgrade();
        kit.sky.clear();
        kit.transits = sky.transits.clone();
        let seed = u64::from(day.unsigned_abs()).wrapping_mul(0x2545_F491_4F6C_DD1D);
        let mut run = Self::new(Kind::Gate, kit, seed);
        run.chapter = GATE_HARDSHIP;
        run.day = Some(day);
        run.sky = Some(sky);
        run.cast();
        run.cast.guardian = u8::try_from(
            foes::GUARDIANS_EXTENDED
                [day.rem_euclid(foes::GUARDIANS_EXTENDED.len() as i32) as usize],
        )
        .unwrap_or(0);
        run.arrive();
        run
    }

    /// The lesson: the character alone against a shape that cannot end
    /// anything, with no sky over it.
    pub(super) fn training(avatar: u8) -> Self {
        let kit = Kit {
            avatar,
            ..Kit::default()
        };
        let mut run = Self::new(Kind::Training, kit, 0);
        run.arrive();
        run
    }

    /// A duel with a friend's character, which plays its own plan with its
    /// own duel HP (`roster.rs`). Both come as they are: no charms and no
    /// sky, only the characters and their mastery.
    pub(super) fn duel(mut kit: Kit, mut theirs: Kit, rival: Opponent) -> Self {
        kit.charms.clear();
        kit.equipment = super::equipment::Loadout::default();
        kit.companion = None;
        kit.tarot.clear();
        kit.upgrades.clear();
        kit.evolutions.clear();
        kit.sky.clear();
        kit.transits.clear();
        theirs.charms.clear();
        theirs.equipment = super::equipment::Loadout::default();
        theirs.companion = None;
        theirs.tarot.clear();
        theirs.upgrades.clear();
        theirs.evolutions.clear();
        theirs.sky.clear();
        theirs.transits.clear();
        let mut run = Self::new(Kind::Duel, kit, 0);
        let them = super::roster::of(theirs.avatar);
        let more = theirs.max_hp() - rules::HP;
        // A talent's HP counts on both sides, on top of the duel's own.
        run.max_hp += super::roster::of(run.kit.avatar).challenge_hp - rules::HP;
        run.hp = run.max_hp;
        run.stage = Stage::Fight(Box::new(Fight::duel(
            &run.kit,
            run.hp,
            theirs,
            them.duel_hp + more,
            them.plan.to_vec(),
        )));
        run.rival = Some(rival);
        run
    }

    /// A mirror duel is one asynchronous encounter. Both avatars borrow the
    /// same hand for it, with no writes to the players' collections. Old duels
    /// always have an empty tarot hand, including responsive revision nine.
    pub(super) fn shared_duel(self) -> Self {
        debug_assert_eq!(self.kind, Kind::Duel);
        let mut run = self.responsive();
        if let Stage::Fight(f) = &mut run.stage {
            f.lend_duel_hand(&mut run.kit);
        }
        run
    }

    pub(super) fn shared_hand(&self) -> bool {
        self.kind == Kind::Duel && self.content_revision == 9 && !self.kit.tarot.is_empty()
    }

    pub(super) fn tactics_open(&self) -> bool {
        self.kind == Kind::Journey && self.content_revision >= 5 || self.shared_hand()
    }

    fn road(&self) -> &'static [Node] {
        match self.kind {
            Kind::Journey
                if self.content_revision >= 6 && self.journey_path != JourneyPath::Arcana =>
            {
                &CAMPAIGN
            }
            Kind::Journey if self.content_revision == 9 => self.starlit_road(),
            Kind::Journey if self.content_revision >= 7 => {
                &JOURNEY_MIRROR[usize::from(self.road_variant) % JOURNEY_MIRROR.len()]
            }
            Kind::Journey if self.content_revision >= 5 => {
                &JOURNEY_LIVING[usize::from(self.road_variant) % JOURNEY_LIVING.len()]
            }
            Kind::Journey if self.content_revision >= 4 => {
                &JOURNEY_QUICK[usize::from(self.road_variant) % JOURNEY_QUICK.len()]
            }
            Kind::Journey if self.content_revision >= 3 => {
                &JOURNEY_ROADS[usize::from(self.road_variant) % JOURNEY_ROADS.len()]
            }
            Kind::Journey if self.content_revision >= 2 => &JOURNEY_EXTENDED,
            Kind::Journey => &JOURNEY,
            Kind::Gate => &GATE,
            Kind::Training | Kind::Duel => &SINGLE,
        }
    }
    fn node(&self) -> Node {
        self.node_at(usize::from(self.step))
    }

    fn opening(&self, sort: usize) -> Fight {
        let (share, lift) = match self.kind {
            Kind::Training => (100, 0),
            Kind::Journey if self.modern_road() => {
                let depth = i16::from(self.chapter.saturating_sub(1));
                (100 + 2 * depth, depth / 5)
            }
            Kind::Journey if self.content_revision >= 3 => {
                let chapter = self.chapter.clamp(1, CHAPTERS) - 1;
                let local = i16::from(chapter % 6);
                (
                    100 + 4 * local + 8 * i16::from(chapter / 6),
                    i16::from(chapter / 6) + local / 3,
                )
            }
            _ => hardship(self.chapter.min(6)),
        };
        let sort = sort % foes::SORTS.len();
        // Six encounters replace four. Keep enemy identities and attack patterns,
        // but shorten ordinary fights instead of imposing an arbitrary round cap.
        let share = if self.kind == Kind::Journey && self.content_revision >= 4 {
            match foes::SORTS[sort].rank {
                _ if self.has_twin() && self.first_encounter() => 26,
                _ if self.modern_road() && self.content_revision == 9 && self.step == 0 => {
                    51 + i16::from(self.chapter)
                }
                _ if self.has_twin() && self.rematch() => 54 + i16::from(self.chapter / 3),
                _ if self.modern_road() && self.node() == Node::Guardian && sort == foes::RAM => {
                    share * 78 / 100
                }
                foes::Rank::Common if self.modern_road() => {
                    share
                        * match self.step {
                            2 => 60,
                            5 => 72,
                            8 => 79,
                            _ => 86,
                        }
                        / 100
                }
                foes::Rank::Common => share * 55 / 100,
                foes::Rank::Elite => share * 75 / 100,
                _ => share * 85 / 100,
            }
        } else {
            share
        };
        // Shorter first chapter, same attack patterns and damage. Scale
        // after the existing share, before Fight::open, so previews agree.
        let share = if self.first_light() {
            match self.node() {
                Node::Battle(1) => share * 90 / 100,
                Node::Elite | Node::Guardian => share * 92 / 100,
                _ => share,
            }
        } else {
            share
        };
        let mut fight = Fight::open(
            &self.kit,
            Foe::new(sort, share, lift),
            self.hp,
            self.max_hp,
            self.grace,
            self.boons,
        );
        self.configure_fight(&mut fight);
        if let Some(vision) = self.vision {
            fight.lend_vision(vision);
        }
        self.trail_opening(&mut fight);
        self.field_opening(&mut fight);
        self.rite_opening(&mut fight);
        fight.living_enemies = self.kind == Kind::Journey && self.content_revision >= 5;
        fight
    }

    /// The actual enemy on each offered way, with pending boons applied. It
    /// reads the saved cast and never advances the road or its random state.
    pub(super) fn route_encounter(&self, elite: bool) -> Fight {
        self.opening(if elite {
            usize::from(self.cast.elite)
        } else {
            self.ordinary_fork()
        })
    }

    fn fight(&mut self, sort: usize) {
        let sort = sort % foes::SORTS.len();
        if let Ok(met) = u8::try_from(sort)
            && !self.met.contains(&met)
        {
            self.met.push(met);
        }
        let fight = self.opening(sort);
        self.boons = Boons::default();
        self.stage = Stage::Fight(Box::new(fight));
    }

    /// The charms that can be offered now: none already carried, none that
    /// could never work for this character, none whose moment has passed.
    fn on_offer(&self) -> Vec<Charm> {
        let damaging = !matches!(
            self.kit.avatar,
            rules::EMPRESS | rules::EMPEROR | rules::HANGED
        );
        let camp_ahead =
            self.road()[usize::from(self.step).min(self.road().len())..].contains(&Node::Camp);
        CHARMS
            .iter()
            .take(match self.content_revision {
                0 => LEGACY_CHARMS,
                1 => FIRST_EXTENSION_CHARMS,
                _ => RANDOM_CHARMS,
            })
            .map(|t| t.charm)
            .filter(|charm| !self.kit.has(*charm))
            .filter(|charm| *charm != Charm::SealedLetter || damaging)
            .filter(|charm| *charm != Charm::RestingCup || camp_ahead)
            .collect()
    }

    /// Sets the stage for the place the run has come to.
    fn arrive(&mut self) {
        loop {
            match self.node() {
                Node::CampaignOpening => self.stage = Stage::CampaignStory(false),
                Node::CampaignBranch => self.stage = Stage::CampaignStory(true),
                Node::CampaignTrial => {
                    let tool = match self.journey_path {
                        JourneyPath::Kabbalah => [Equipment::TreeLantern, Equipment::BalanceMantle],
                        _ => [Equipment::HermeticLens, Equipment::RhythmDrum],
                    };
                    let extra_move = tool
                        .into_iter()
                        .any(|tool| self.kit.equipment.contains(tool));
                    self.stage = Stage::CampaignTrial(campaigns::Trial::new(
                        self.journey_path,
                        self.chapter,
                        extra_move,
                    ));
                }
                Node::Trial => {
                    let path = if !self.modern_road() {
                        self.road_variant
                    } else if self.kit.has(Charm::PathMercy) {
                        0
                    } else if self.kit.has(Charm::PathSeverity) {
                        1
                    } else {
                        2
                    };
                    self.stage = Stage::Trial(trials::Trial::new(path));
                }
                Node::Pillar => self.stage = Stage::Tale(THREE_PILLARS),
                Node::Forge => self.stage = Stage::Forge,
                Node::Chance => self.stage = Stage::Chance,
                Node::Bargain => self.stage = Stage::Bargain,
                Node::Sanctuary => self.stage = Stage::Sanctuary,
                Node::Echo(returning) => self.stage = Stage::Echo(returning),
                Node::Battle(0) if self.has_twin() => self.fight(foes::TWIN),
                Node::Battle(0) if self.modern_road() && self.rematch() => {
                    self.fight(self.guest(0))
                }
                Node::Battle(slot) => self.fight(usize::from(self.cast.foes[slot % 3])),
                Node::Third if self.elite => self.fight(usize::from(self.cast.elite)),
                Node::Third => self.fight(self.ordinary_fork()),
                Node::Elite => self.fight(usize::from(self.cast.elite)),
                Node::Guardian => self.fight(usize::from(self.cast.guardian)),
                Node::Lone => self.fight(foes::SHADE),
                Node::Spoils if !self.elite => {
                    self.step += 1;
                    continue;
                }
                Node::Offer | Node::Spoils => {
                    let mut pool = self.on_offer();
                    let mut offer = Vec::with_capacity(3);
                    // A personal transit may guide one gift on a journey.
                    // Daily Gate keeps its shared seed without personal sky weighting.
                    if self.content_revision >= 2
                        && self.kind == Kind::Journey
                        && let Some(sky) = &self.sky
                    {
                        let mut resonant: Vec<_> = pool
                            .iter()
                            .copied()
                            .filter(|charm| super::tree::resonates(*charm, sky))
                            .collect();
                        if let Some(charm) = self.dice.draw(&mut resonant) {
                            pool.retain(|candidate| *candidate != charm);
                            offer.push(charm);
                        }
                    }
                    if self.content_revision >= 3 && self.kind == Kind::Journey {
                        let mut completing: Vec<_> = pool
                            .iter()
                            .copied()
                            .filter(|charm| super::gifts::completes(*charm, &self.kit))
                            .collect();
                        if let Some(charm) = self.dice.draw(&mut completing) {
                            pool.retain(|candidate| *candidate != charm);
                            offer.push(charm);
                        }
                    }
                    while offer.len() < 3 {
                        match self.dice.draw(&mut pool) {
                            Some(charm) => offer.push(charm),
                            None => break,
                        }
                    }
                    if offer.is_empty() {
                        self.step += 1;
                        continue;
                    }
                    self.stage = Stage::Offer(offer);
                }
                Node::Fork => self.stage = Stage::Fork([self.cast.story, self.cast.discovery]),
                Node::Tale if self.modern_road() => {
                    let story = if self.dice.roll().is_multiple_of(2) {
                        self.cast.story
                    } else {
                        self.cast.discovery
                    };
                    self.stage = Stage::Tale(story);
                }
                Node::Tale => {
                    self.stage = Stage::Tale(self.tale.unwrap_or(self.cast.discovery));
                }
                Node::Camp => self.stage = Stage::Camp,
                Node::Route => self.stage = Stage::Route,
                Node::End => {
                    self.stage = Stage::Done;
                    if self.outcome.is_none() {
                        self.outcome = Some(Outcome::Won);
                    }
                }
            }
            break;
        }
    }

    /// The cards the lesson lets through right now, when the run is a lesson.
    pub(super) fn lesson_cards(&self) -> Option<&'static [Card]> {
        if self.kind != Kind::Training {
            return None;
        }
        let lesson = &LESSONS[usize::from(self.lesson).min(LESSONS.len() - 1)];
        // The second lesson asks for Ground first, then anything.
        if self.lesson == 1
            && let Stage::Fight(fight) = &self.stage
            && fight.played.contains(&Card::Ground)
        {
            return Some(&Card::ALL[..3]);
        }
        Some(lesson.cards)
    }

    /// Plays a card, or ends the turn with `None`.
    pub(super) fn play(&mut self, card: Option<Card>) -> Result<Step, Refused> {
        if self.outcome.is_some() {
            return Err(Refused::Over);
        }
        let allowed = self.lesson_cards();
        let teaching = self.kind == Kind::Training && self.lesson < 3;
        let Stage::Fight(fight) = &mut self.stage else {
            return Err(Refused::NotNow);
        };
        if let Some(allowed) = allowed
            && !card.is_some_and(|card| allowed.contains(&card))
            && teaching
        {
            return Err(Refused::Lesson);
        }
        let round = fight.round;
        let mut step = Step::default();
        let played = match card {
            Some(card) => fight.play(&self.kit, card, &mut step.events),
            None => fight.pass(&self.kit, &mut step.events),
        };
        played.map_err(|refusal| match refusal {
            rules::Refusal::Over => Refused::Over,
            rules::Refusal::Energy => Refused::Energy,
        })?;
        if teaching {
            // Grace is the last lesson's: it waits for it.
            fight.grace = 0;
            if fight.round > round {
                self.lesson += 1;
            }
        }
        let over = fight.over;
        self.observe_sky(&step.events);
        match over {
            Some(true) => {
                step.fought = true;
                self.fight_won(&mut step);
            }
            Some(false) => self.fight_lost(),
            None => {}
        }
        Ok(step)
    }

    /// A selected move. Tarot Journeys leave remaining Energy for the next
    /// decision; revision-five roads keep their automatic followthrough.
    /// The selected action and all resulting rewards commit together.
    pub(super) fn tactical_turn(&mut self, tactic: Tactic) -> Result<Step, Refused> {
        if self.outcome.is_some() {
            return Err(Refused::Over);
        }
        if !self.tactics_open() {
            return Err(Refused::NotNow);
        }
        let Stage::Fight(current) = &self.stage else {
            return Err(Refused::NotNow);
        };
        if current.tactic_reason(&self.kit, tactic).is_some() {
            return Err(Refused::NoSuchChoice);
        }
        let (round, node) = (current.round, self.step);
        let mut next = self.clone();
        let mut result = Step::default();
        let Stage::Fight(fight) = &mut next.stage else {
            return Err(Refused::NotNow);
        };
        fight
            .play_tactic(&next.kit, tactic, &mut result.events)
            .map_err(|_| Refused::Energy)?;
        if fight.foe.recording && current.foe.recorded.is_none() && next.memory.technique.is_none()
        {
            next.memory.technique = Some(
                match tactic {
                    Tactic::Signature => super::roster::of(next.kit.avatar).signature,
                    Tactic::Strike => "Attack",
                    Tactic::Ground => "Steady",
                    _ => tactic.name(),
                }
                .into(),
            );
        }
        let over = fight.over;
        next.observe_sky(&result.events);
        match over {
            Some(true) => {
                result.fought = true;
                next.fight_won(&mut result);
            }
            Some(false) => next.fight_lost(),
            None => {}
        }
        if next.content_revision < 6
            && next.step == node
            && next.outcome.is_none()
            && let Stage::Fight(fight) = &next.stage
            && fight.round == round
        {
            let mut rest = next.autoplay_holding_special()?;
            result.events.append(&mut rest.events);
            result.rewards.append(&mut rest.rewards);
            result.fought |= rest.fought;
            result.unlock = rest.unlock.or(result.unlock);
        }
        *self = next;
        Ok(result)
    }

    /// Plays one complete turn for the character, including the enemy's
    /// answer. The client animates that result before requesting the next
    /// turn. It never picks cards or supplies a battle result.
    pub(super) fn autoplay(&mut self) -> Result<Step, Refused> {
        self.autoplay_with_special(false)
    }

    /// Ordinary actions continue automatically while the player holds Signature.
    /// A clone is committed only after the whole turn completes successfully.
    pub(super) fn autoplay_holding_special(&mut self) -> Result<Step, Refused> {
        if self.kind == Kind::Training {
            return Err(Refused::NotNow);
        }
        self.autoplay_with_special(true)
    }

    fn autoplay_with_special(&mut self, hold_special: bool) -> Result<Step, Refused> {
        if self.outcome.is_some() {
            return Err(Refused::Over);
        }
        let Stage::Fight(fight) = &self.stage else {
            return Err(Refused::NotNow);
        };
        let round = fight.round;
        let node = self.step;
        let plan = if self.kind == Kind::Training {
            match self.lesson {
                0 if fight.played.contains(&Card::Strike) => vec![Card::Guard],
                0 if fight.played.contains(&Card::Guard) => vec![Card::Strike],
                0 => vec![Card::Strike, Card::Guard],
                1 if fight.played.contains(&Card::Ground) => vec![Card::Strike],
                1 => vec![Card::Ground, Card::Strike],
                2 => vec![Card::Signature],
                _ => fight.auto_turn(&self.kit),
            }
        } else if hold_special {
            fight.auto_turn_holding_special(&self.kit)
        } else {
            fight.auto_turn(&self.kit)
        };
        if plan.is_empty() || plan.len() > usize::from(rules::ENERGY) {
            return Err(Refused::NotNow);
        }
        // Keep the command atomic if a future policy returns an illegal
        // action: neither partial combat nor partial rewards can be saved.
        let mut next = self.clone();
        let mut result = Step::default();
        for card in plan {
            let Stage::Fight(current) = &next.stage else {
                break;
            };
            if next.step != node || next.outcome.is_some() || current.round != round {
                break;
            }
            let mut step = next.play(Some(card))?;
            result.events.append(&mut step.events);
            result.rewards.append(&mut step.rewards);
            result.fought |= step.fought;
            result.unlock = step.unlock.or(result.unlock);
        }
        if let Stage::Fight(current) = &next.stage
            && next.step == node
            && next.outcome.is_none()
            && current.round == round
        {
            let mut step = next.play(None)?;
            result.events.append(&mut step.events);
            result.rewards.append(&mut step.rewards);
            result.fought |= step.fought;
            result.unlock = step.unlock.or(result.unlock);
        }
        if let Stage::Fight(current) = &next.stage
            && next.step == node
            && next.outcome.is_none()
            && current.round == round
        {
            return Err(Refused::NotNow);
        }
        *self = next;
        Ok(result)
    }

    fn observe_sky(&mut self, events: &[Event]) {
        for event in events {
            if let Some(effect) = &event.transit {
                self.record_transit(effect);
            }
            let Some(effect) = &event.sky else { continue };
            if event.what != rules::What::SkyEffect
                || effect.status != rules::SkyStatus::Applied
                || effect.delta == 0
                || effect.effect_id.helps()
            {
                continue;
            }
            if let Some((_, count)) = self
                .sky_pressures
                .iter_mut()
                .find(|(weather, _)| *weather == effect.effect_id)
            {
                *count = count.saturating_add(1);
            } else {
                self.sky_pressures.push((effect.effect_id, 1));
            }
        }
    }

    fn keep(&mut self, tally: &Tally) {
        let t = &mut self.totals;
        t.rounds = t.rounds.saturating_add(tally.rounds);
        t.grounds = t.grounds.saturating_add(tally.grounds);
        t.signatures = t.signatures.saturating_add(tally.signatures);
        t.exalted = t.exalted.saturating_add(tally.exalted);
        t.shadows = t.shadows.saturating_add(tally.shadows);
        t.backlashes = t.backlashes.saturating_add(tally.backlashes);
        t.passives = t.passives.saturating_add(tally.passives);
        t.lost = t.lost.saturating_add(tally.lost);
        t.blocked = t.blocked.saturating_add(tally.blocked);
        t.sky_helped = t.sky_helped.saturating_add(tally.sky_helped);
        t.sky_pressed = t.sky_pressed.saturating_add(tally.sky_pressed);
        for pair in &tally.pairs {
            if !t.pairs.contains(pair) {
                t.pairs.push(*pair);
            }
        }
        t.last_blow.clone_from(&tally.last_blow);
        t.timed |= tally.timed;
    }

    /// Five ordinary victories share the same 30 XP budget as the old three.
    /// The optional elite still adds 10 XP, so complete roads remain 100 / 110.
    pub(super) fn battle_xp(&self, elite: bool) -> u32 {
        let normal = if self.content_revision == 9 && self.modern_road() {
            if self.step == 7 {
                0
            } else if matches!(self.step, 0 | 3) {
                7
            } else {
                8
            }
        } else if self.kind == Kind::Journey && self.content_revision >= 4 {
            6
        } else {
            BATTLE_XP
        };
        normal + if elite { ELITE_XP - BATTLE_XP } else { 0 }
    }

    fn fight_won(&mut self, step: &mut Step) {
        let Stage::Fight(fight) = &self.stage else {
            return;
        };
        let (hp, grace, tally) = (fight.hp, fight.grace, fight.tally.clone());
        if self.content_revision >= 8 && fight.companion_used {
            self.trail.bond = (self.trail.bond + 1).min(4);
        }
        if fight.foe.recording {
            let copy = fight.foe.recorded.unwrap_or(Card::Strike);
            self.memory.copied = Some(copy);
            self.memory.technique.get_or_insert_with(|| {
                match copy {
                    Card::Strike => "Attack",
                    Card::Guard => "Guard",
                    Card::Ground => "Steady",
                    Card::Signature => "Special",
                }
                .to_owned()
            });
        }
        let node = self.node();
        if self.content_revision == 9 {
            self.fate.armed = fight.arena.as_ref().is_some_and(|a| a.ghost);
        }
        self.hp = hp;
        if node == Node::Third && self.trail.secret {
            self.boons.block += 4;
        }
        self.grace = grace;
        self.keep(&tally);
        self.won += 1;
        if self.content_revision == 9 && self.kind == Kind::Journey {
            self.secret_victory();
        }
        if self.kind == Kind::Journey && self.content_revision >= 6 && node == Node::Guardian {
            step.unlock = campaigns::chapter(self.journey_path, self.chapter).unlock;
        }
        if self.modern_road()
            && (node == Node::Third && self.elite
                || self.rematch() && self.memory.preserved
                || self.content_revision == 9 && node == Node::Elite)
            && let Some(charm) = self.ingredient()
        {
            self.kit.charms.push(charm);
            self.event_told = Some(EventTold {
                title: "A gift recovered".into(),
                text: format!("{} is yours for this road.", trinket_of(charm).name),
            });
        }
        let earned = match (self.kind, node) {
            (Kind::Journey, Node::Third) if self.elite => {
                Some((self.battle_xp(true), "Elite defeated"))
            }
            (Kind::Journey, Node::Guardian) => Some((GUARDIAN_XP, "Guardian defeated")),
            (Kind::Journey, _) => Some((self.battle_xp(false), "Battle won")),
            _ => None,
        };
        if let Some((xp, why)) = earned {
            self.reward(step, xp, why);
        }
        self.step += 1;
        self.arrive();
        if self.stage == Stage::Done {
            match self.kind {
                Kind::Journey => self.reward(
                    step,
                    COMPLETE_XP + self.sky_bonus_xp,
                    if self.sky_bonus_xp > 0 {
                        "Adventure completed with sky bonus"
                    } else {
                        "Adventure completed"
                    },
                ),
                Kind::Gate => {
                    self.score = self.gate_score();
                    self.reward(step, GATE_XP, "Daily Gate cleared");
                }
                Kind::Duel => self.reward(step, DUEL_XP, "First win over this friend today"),
                Kind::Training => {}
            }
        }
    }
    fn reward(&mut self, step: &mut Step, xp: u32, why: &'static str) {
        self.xp += xp;
        step.rewards.push(Reward {
            node: self.step,
            xp,
            why,
        });
    }

    fn fight_lost(&mut self) {
        let Stage::Fight(fight) = &self.stage else {
            return;
        };
        let flank = fight.flank_loss();
        self.fell_to = u8::try_from(fight.foe.sort).ok();
        let (tally, foe, left) = (fight.tally.clone(), fight.foe.sort(), fight.foe.hp);
        // A duel lost on its last round leaves the HP it ended with.
        self.hp = if tally.timed { fight.hp } else { 0 };
        self.keep(&tally);
        self.short_by = left;
        let who = match &self.rival {
            Some(_) => "Your friend's character",
            None => foe.name,
        };
        self.cause = Some(match (&tally.last_blow, self.rival.is_some()) {
            _ if tally.timed => format!(
                "All {} rounds passed and {} had kept more of its HP.",
                rules::DUEL_ROUNDS,
                who.to_lowercase()
            ),
            (Some(blow), false) => format!("{who} ended it with {blow}. It had {left} HP left."),
            _ => format!("{who} took your last HP. It had {left} HP left."),
        });
        if let Some((name, hp)) = flank {
            self.cause = Some(format!("{name} landed the last hit with {hp} HP left."));
            self.advice = Some(format!(
                "While {name} is at the side, tap it. One star deals 4 damage before it can take the lead."
            ));
        } else {
            self.advice = Some(self.suggestion(foe));
        }
        if self.kind == Kind::Gate {
            self.score = self.gate_score();
        }
        self.outcome = Some(Outcome::Lost);
        self.stage = Stage::Done;
    }

    /// One thing to try next time, from what the run's own counts show.
    fn suggestion(&self, foe: &foes::Sort) -> String {
        let t = &self.totals;
        let signature = super::roster::of(self.kit.avatar).signature;
        let pressing = self
            .sky_pressures
            .iter()
            .filter(|(_, count)| *count >= 2)
            .max_by_key(|(_, count)| *count);
        if let Some(hint) = self.adverse_hint() {
            return hint;
        }
        if t.backlashes >= 2 {
            format!(
                "Pressure backlashed {} times. Pressure-clearing and protection gifts can help on another road.",
                t.backlashes
            )
        } else if t.shadows >= 3 {
            format!(
                "{signature} woke its shadow {} times. Grace and Pressure-clearing gifts can change how this matchup plays.",
                t.shadows
            )
        } else if t.lost > t.blocked * 2 {
            "Most incoming damage landed unblocked. Protection gifts can change this matchup."
                .to_owned()
        } else if let Some((weather, count)) = pressing {
            format!(
                "{} pressed {} times. {}",
                weather.name(),
                count,
                match weather {
                    rules::Weather::Heat | rules::Weather::Echo =>
                        "Pressure-clearing gifts and Grace support can help on another road.",
                    rules::Weather::Weight =>
                        "Prepared-damage gifts can help offset weaker Strikes.",
                    rules::Weather::Sensitivity =>
                        "Protection gifts can reduce the damage that gets through.",
                    _ => "A different gift combination can change the next attempt.",
                }
            )
        } else if t.sky_pressed >= 2 {
            "This adventure had challenging sky effects. Their rules describe how they interact with your cards.".to_owned()
        } else if t.signatures == 0 {
            format!(
                "Your character did not use {signature}. Different gifts can change its battle plan."
            )
        } else if self.kind == Kind::Duel {
            "Its plan repeats every three turns. Mastery talents can change the next matchup."
                .to_owned()
        } else {
            format!(
                "{} outlasted this build. A different route or gift combination can change the next attempt.",
                foe.name
            )
        }
    }

    /// A Daily Gate's score: 100 for each fight won, and for a cleared Gate
    /// 200 more, 5 for each HP left and 4 for each round under 45.
    fn gate_score(&self) -> u32 {
        let fights = u32::from(self.won) * 100;
        if self.won < 3 {
            return fights;
        }
        let hp = u32::try_from(self.hp.max(0)).unwrap_or(0);
        let spare = 45u32.saturating_sub(u32::from(self.totals.rounds));
        fights + 200 + hp * 5 + spare * 4
    }

    fn bargain_gift(&self) -> Option<Charm> {
        // A named rank-two gift, never an unidentified random reward.
        self.kit
            .charms
            .iter()
            .copied()
            .find(|c| (*c as usize) < RANDOM_CHARMS && !self.kit.upgrades.contains(c))
            .or_else(|| {
                CHARMS
                    .iter()
                    .take(RANDOM_CHARMS)
                    .map(|t| t.charm)
                    .find(|c| !self.kit.has(*c) && self.on_offer().contains(c))
            })
    }

    /// Deterministic encounter descriptions, with every price and chance
    /// visible before a choice. Reading this never consumes the saved dice.
    pub(super) fn encounter(&self) -> Option<RoadEncounter> {
        if let Some(scene) = self.starlit_scene() {
            return Some(scene);
        }
        let choice = |title, text: String| RoadChoice {
            title,
            text,
            enabled: true,
            odds: None,
        };
        Some(match self.stage {
            Stage::CampaignStory(branch) => campaigns::story(self.journey_path, self.chapter, branch, self.story_helped),
            Stage::CampaignTrial(ref trial) => {
                let chapter = campaigns::chapter(self.journey_path, self.chapter);
                RoadEncounter { title: chapter.title, text: chapter.objective,
                    choices: trial.choices().into_iter().enumerate().map(|(index, choice)| RoadChoice {
                        title: trial.choice_title(index as u8),
                        text: choice["text"].as_str().unwrap_or_default().to_owned(),
                        enabled: choice["enabled"].as_bool().unwrap_or(false), odds: None,
                    }).collect() }
            }
            Stage::Echo(false) if self.has_twin() => RoadEncounter {
                title:"A Debt in Glass",
                text:"A hairline crack splits the mirror. Your reflection keeps moving.",
                choices:vec![
                    choice("Break the mirror","Start the next fight with 5 Shield. The Twin loses its memory.".into()),
                    choice("Keep it whole",format!("{} the Twin echoes {}. Defeat it to take an extra forge ingredient.",
                        if self.content_revision >= 8 { "At the lake" } else { "At stop 12" },
                        self.memory.technique.as_deref().unwrap_or("your first move"))),
                ]
            },
            Stage::Chance => RoadEncounter {
                title: "The Wheel's Face-down Draw",
                text: "Four cards rest beneath the turning wheel. Three carry a star; one holds a thorn.",
                choices: vec![
                    RoadChoice { title: "Turn a card", text: "3 in 4: gain 4 Max HP and 4 HP. 1 in 4: lose 6 HP, leaving at least 1. The draw is resolved once.".into(), enabled: true, odds: Some(Odds { numerator: 3, denominator: 4 }) },
                    choice("Keep the thread", "No draw. Begin the next battle with 2 Prepared.".into()),
                ],
            },
            Stage::Bargain => {
                let gift = self.bargain_gift();
                let text = gift.map_or_else(|| "No eligible gift remains to empower.".into(), |c| {
                    let mut preview = self.kit.clone();
                    if !preview.has(c) { preview.charms.push(c); }
                    preview.upgrades.push(c);
                    format!("Lose 4 current HP and 4 Max HP for this road. Receive {} at rank 2 and begin the next battle with 8 extra Block and 4 Prepared. {}", trinket_of(c).name, super::gifts::description(c, &preview))
                });
                RoadEncounter {
                    title: "The Devil's Bargain",
                    text: "The figure behind the red table weighs a brighter gift against a smaller vessel. The price is written where both can see it.",
                    choices: vec![RoadChoice { title: "Sign the bargain", text, enabled: self.hp > 4 && self.max_hp > 12 && gift.is_some(), odds: None }, choice("Walk away", "Keep your HP and Max HP. Gain 1 Grace, up to 3.".into())],
                }
            }
            Stage::Sanctuary => RoadEncounter {
                title: "Temperance's Two Cups",
                text: "Water passes between two cups without spilling. One holds rest; the other holds a steadier beginning.",
                choices: vec![choice("Drink the quiet water", "Recover 10 HP, up to your current Max HP.".into()), choice("Carry the light", "Fill Grace to 3 and begin the next battle with 4 extra Block.".into())],
            },
            Stage::Echo(false) => RoadEncounter {
                title: "The Traveler's Burden",
                text: "A traveler struggles beneath an unlit lantern. The road bends out of sight; you may meet again beyond it.",
                choices: vec![RoadChoice { title: "Share the burden", text: "Spend 3 HP. The traveler remembers; their lantern returns later with a stronger gift.".into(), enabled: self.hp > 3, odds: None }, choice("Accept their water", "Recover 3 HP now. Leave the traveler to carry the lantern.".into())],
            },
            Stage::Echo(true) => RoadEncounter {
                title: "The Lantern Returned",
                text: if self.story_helped { "The traveler is waiting. The lantern you helped carry now lights the path back to you." } else { "The traveler sets down the lantern. A little light remains for anyone passing this way." },
                choices: vec![choice("Rest in its light", format!("Recover {} HP, up to Max HP.", if self.story_helped { 8 } else { 2 })), choice("Carry its warmth", format!("Begin the next battle with {} Prepared.", if self.story_helped { 4 } else { 1 }))],
            },
            _ => return None,
        })
    }

    fn finish_event(&mut self, title: &str, text: String) -> Result<Step, Refused> {
        self.told = None;
        self.event_told = Some(EventTold {
            title: title.into(),
            text,
        });
        self.step += 1;
        self.arrive();
        Ok(Step::default())
    }

    /// Makes a choice at a place that asks for one.
    pub(super) fn choose(&mut self, choice: u8) -> Result<Step, Refused> {
        if self.outcome.is_some() {
            return Err(Refused::Over);
        }
        if choice == 5 && matches!(self.stage, Stage::CampaignTrial(_) | Stage::Trial(_)) {
            return self.practice_trial();
        }
        if choice == 4 && self.can_rewind() {
            self.stage = *self.memory.before.take().ok_or(Refused::NoSuchChoice)?;
            self.memory.rewound = true;
            self.event_told = None;
            return Ok(Step::default());
        }
        if self.starlit_scene().is_some() {
            return self.crossroads(choice);
        }
        let pick = usize::from(choice);
        if !matches!(self.stage, Stage::CampaignTrial(_))
            && let Some(encounter) = self.encounter()
        {
            let chosen = encounter.choices.get(pick).ok_or(Refused::NoSuchChoice)?;
            if !chosen.enabled {
                return Err(Refused::NoSuchChoice);
            }
        }
        match self.stage.clone() {
            Stage::CampaignStory(branch) => {
                if choice > 1 {
                    return Err(Refused::NoSuchChoice);
                }
                if branch {
                    self.elite = choice == 0;
                    self.take(if self.elite {
                        Gain::Prepared(2)
                    } else {
                        Gain::Heal(4)
                    });
                    return self.finish_event("The crossing", if self.elite { "You climb the narrow stair. The keeper hears your boots and raises its weapon." } else { "You take the longer crossing, bind your cuts and approach the waiting guard." }.to_owned());
                } else {
                    self.story_helped = choice == 0;
                    self.take(if self.story_helped {
                        Gain::Block(4)
                    } else {
                        Gain::Prepared(2)
                    });
                    return self.finish_event(campaigns::chapter(self.journey_path, self.chapter).title, if self.story_helped { "You carry the lamp together. Your companion marks a sheltered place before the first guard." } else { "You scout the broken steps and leave a mark at the guarded shortcut." }.to_owned());
                }
            }
            Stage::CampaignTrial(mut trial) => {
                if trial.finished() {
                    if choice != 3 {
                        return Err(Refused::NoSuchChoice);
                    }
                    self.memory.practicing = false;
                    self.step += 1;
                    self.arrive();
                    return Ok(Step::default());
                }
                let result = trial.play(choice).map_err(|_| Refused::NoSuchChoice)?;
                return self.record_campaign_trial(trial, result);
            }
            Stage::Trial(mut trial) => {
                if trial.finished() {
                    if choice != 3 {
                        return Err(Refused::NoSuchChoice);
                    }
                    self.memory.practicing = false;
                    self.step += 1;
                    self.arrive();
                    return Ok(Step::default());
                }
                let result = trial.play(choice).map_err(|_| Refused::NoSuchChoice)?;
                return self.record_tree_trial(trial, result);
            }
            Stage::Fight(_) | Stage::Done => return Err(Refused::NotNow),
            Stage::Forge => {
                let choices = self.forge();
                if pick > choices.len() {
                    return Err(Refused::NoSuchChoice);
                }
                let text = if let Some((index, gift)) = choices.get(pick) {
                    let text = format!("{} takes shape. {}", gift.name, gift.text);
                    if !self.apply_forge(*index, gift) {
                        return Err(Refused::NoSuchChoice);
                    }
                    text
                } else {
                    "You leave the forge carrying your current build.".into()
                };
                return self.finish_event("The Planetary Forge", text);
            }
            Stage::Echo(false) if self.has_twin() => {
                self.memory.preserved = pick == 1;
                if !self.memory.preserved {
                    self.take(Gain::Block(5));
                }
                return self.finish_event(
                    "A Debt in Glass",
                    if self.memory.preserved && self.content_revision >= 8 {
                        "When the Twin returns, touch the mirror before your first move.".into()
                    } else if self.memory.preserved {
                        "At the twelfth stop, your reflection will answer.".into()
                    } else {
                        "The pieces knit into 5 Shield for the next fight.".into()
                    },
                );
            }
            Stage::Chance => {
                let text = if pick == 0 {
                    if self.dice.roll() % 4 < 3 {
                        self.max_hp += 4;
                        self.hp += 4;
                        "A star turns upward. You gain 4 Max HP and 4 HP.".into()
                    } else {
                        let lost = (self.hp - 1).min(6);
                        self.hp -= lost;
                        format!(
                            "The thorn turns upward. You lose {lost} HP; the wheel keeps no debt."
                        )
                    }
                } else {
                    self.boons.prepared += 2;
                    "You keep the thread. The next battle begins with 2 Prepared.".into()
                };
                return self.finish_event("The Wheel's Face-down Draw", text);
            }
            Stage::Bargain => {
                let text = if pick == 0 {
                    let gift = self.bargain_gift().ok_or(Refused::NoSuchChoice)?;
                    self.hp -= 4;
                    self.max_hp -= 4;
                    if !self.kit.has(gift) {
                        self.kit.charms.push(gift);
                    }
                    self.kit.upgrades.push(gift);
                    self.boons.block += 8;
                    self.boons.prepared += 4;
                    format!(
                        "The bargain is sealed: 4 HP and 4 Max HP paid. {} is now rank 2 for this road. Your next battle starts with 8 extra Block and 4 Prepared.",
                        trinket_of(gift).name
                    )
                } else {
                    self.grace = (self.grace + 1).min(rules::GRACE_FULL);
                    "The red table falls behind. Your vessel stays whole; you gain 1 Grace, up to 3.".into()
                };
                return self.finish_event("The Devil's Bargain", text);
            }
            Stage::Sanctuary => {
                let text = if pick == 0 {
                    let healed = (self.max_hp - self.hp).min(10);
                    self.hp += healed;
                    format!("The quiet water restores {healed} HP.")
                } else {
                    self.grace = rules::GRACE_FULL;
                    self.boons.block += 4;
                    "The light fills Grace to 3. Your next battle begins with 4 extra Block.".into()
                };
                return self.finish_event("Temperance's Two Cups", text);
            }
            Stage::Echo(returning) => {
                let text = if !returning {
                    self.story_helped = pick == 0;
                    if self.story_helped {
                        self.hp -= 3;
                        "You spend 3 HP to share the burden. The traveler remembers.".into()
                    } else {
                        let healed = (self.max_hp - self.hp).min(3);
                        self.hp += healed;
                        format!("The water restores {healed} HP. The traveler carries on alone.")
                    }
                } else if pick == 0 {
                    let healed = (self.max_hp - self.hp).min(if self.story_helped { 8 } else { 2 });
                    self.hp += healed;
                    format!(
                        "The lantern restores {healed} HP. The remembered road closes behind you."
                    )
                } else {
                    let prepared = if self.story_helped { 4 } else { 1 };
                    self.boons.prepared += prepared;
                    format!("The lantern leaves {prepared} Prepared for your next battle.")
                };
                return self.finish_event(
                    if returning {
                        "The Lantern Returned"
                    } else {
                        "The Traveler's Burden"
                    },
                    text,
                );
            }
            Stage::Offer(charms) => {
                let charm = *charms.get(pick).ok_or(Refused::NoSuchChoice)?;
                self.kit.charms.push(charm);
            }
            Stage::Fork(ways) => {
                self.tale = Some(*ways.get(pick).ok_or(Refused::NoSuchChoice)?);
            }
            Stage::Tale(at) => {
                let tale = &TALES[usize::from(at) % TALES.len()];
                let chosen = tale.choices.get(pick).ok_or(Refused::NoSuchChoice)?;
                for gain in chosen.gains {
                    self.take(*gain);
                }
                if !self.met.contains(&(100 + at)) {
                    self.met.push(100 + at);
                }
                self.event_told = None;
                self.told = Some((at, choice));
                if self.content_revision == 9 && self.modern_road() && self.step == 2 {
                    self.fate.keepsake = pick == 0;
                }
                self.step += 1;
                self.arrive();
                return Ok(Step::default());
            }
            Stage::Camp => match pick {
                0 => {
                    let cup = if self.kit.has(Charm::RestingCup) {
                        CUP_HEALS
                            + if super::gifts::rank(Charm::RestingCup, &self.kit) == 2 {
                                2
                            } else {
                                0
                            }
                    } else {
                        0
                    };
                    self.hp = (self.hp + CAMP_HEALS + cup).min(self.max_hp);
                }
                1 => self.boons.block += CAMP_BLOCK,
                _ => return Err(Refused::NoSuchChoice),
            },
            Stage::Route => match pick {
                0 => self.elite = true,
                1 => {
                    self.elite = false;
                    if self.modern_road() {
                        self.take(Gain::Prepared(2));
                    }
                }
                _ => return Err(Refused::NoSuchChoice),
            },
        }
        self.told = None;
        self.event_told = None;
        self.step += 1;
        self.arrive();
        Ok(Step::default())
    }

    fn take(&mut self, gain: Gain) {
        match gain {
            Gain::Heal(n) => self.hp = (self.hp + n).min(self.max_hp),
            Gain::Hurt(n) => self.hp = (self.hp - n).max(1),
            Gain::MaxHp(n) => {
                self.max_hp += n;
                self.hp += n;
            }
            Gain::Charm(charm) if self.kit.has(charm) => {
                self.hp = (self.hp + SPARE_CHARM_HEALS).min(self.max_hp);
            }
            Gain::Charm(charm) => self.kit.charms.push(charm),
            Gain::Grace(n) => self.grace = (self.grace + n).min(rules::GRACE_FULL),
            Gain::Block(n) => self.boons.block += n,
            Gain::Prepared(n) => self.boons.prepared += n,
            Gain::FoeBlock(n) => self.boons.foe_block += n,
            Gain::FoeDown(n) => self.boons.foe_down += n,
            Gain::FoeWeak => self.boons.foe_weak = true,
        }
    }

    /// The player leaves the run. What was secured stays secured.
    pub(super) fn leave(&mut self) -> Result<(), Refused> {
        if self.outcome.is_some() {
            return Err(Refused::Over);
        }
        if let Stage::Fight(fight) = &self.stage {
            let tally = fight.tally.clone();
            self.keep(&tally);
        }
        self.outcome = Some(Outcome::Left);
        self.stage = Stage::Done;
        Ok(())
    }

    /// The places of the road as the page draws them: what each is, in order.
    pub(super) fn places(&self) -> Vec<(&'static str, bool)> {
        let here = usize::from(self.step);
        let mut places = Vec::new();
        for at in 0..self.road().len() {
            let name = match self.node_at(at) {
                Node::CampaignOpening => "tale",
                Node::CampaignBranch => "route",
                Node::CampaignTrial => "trial",
                Node::Trial => "trial",
                Node::Pillar => "tale",
                Node::Forge => "forge",
                Node::Chance => "chance",
                Node::Bargain => "bargain",
                Node::Sanctuary => "sanctuary",
                Node::Echo(_) => "tale",
                Node::Battle(_) | Node::Lone => "battle",
                Node::Third if at < here || self.node() == Node::Third => {
                    if self.elite {
                        "elite"
                    } else {
                        "battle"
                    }
                }
                Node::Third if self.content_revision >= 4 => "battle",
                Node::Third => "route",
                Node::Elite => "elite",
                Node::Tale => "tale",
                Node::Camp => "camp",
                Node::Guardian => "guardian",
                Node::Offer if self.content_revision >= 2 && self.kind == Kind::Journey => "gift",
                Node::Fork | Node::Route
                    if self.content_revision >= 2 && self.kind == Kind::Journey =>
                {
                    "route"
                }
                Node::Offer | Node::Fork | Node::Route | Node::Spoils | Node::End => continue,
            };
            places.push((name, at < here || self.outcome == Some(Outcome::Won)));
        }
        places
    }

    /// Lines for the end of a won road: what carried it.
    pub(super) fn carried(&self) -> Vec<String> {
        let t = &self.totals;
        let mut lines = vec![format!(
            "You blocked {} damage and lost {} HP to enemies.",
            t.blocked, t.lost
        )];
        if t.timed {
            lines.insert(
                0,
                format!(
                    "All {} rounds passed and you had kept more of your HP.",
                    rules::DUEL_ROUNDS
                ),
            );
        }
        lines.push(match (t.grounds, t.backlashes) {
            (0, 0) => "Pressure never built far enough to need Ground.".to_owned(),
            (grounds, 0) => format!("You grounded {grounds} times and Pressure never backlashed."),
            (grounds, backlashes) => {
                format!("You grounded {grounds} times. Pressure backlashed {backlashes} times.")
            }
        });
        if t.exalted > 0 {
            lines.push(format!(
                "{} came Exalted {} times.",
                super::roster::of(self.kit.avatar).signature,
                t.exalted
            ));
        }
        if let Some((a, b)) = t.pairs.first() {
            lines.push(format!(
                "{} and {} worked in the same round.",
                trinket_of(*a).name,
                trinket_of(*b).name
            ));
        }
        if t.sky_helped > 0 || t.sky_pressed > 0 {
            lines.push(if self.sky.as_ref().is_some_and(|sky| sky.transit_revision > 0) {
                format!("The sky granted {} resource or combat bonuses and added Pressure {} times.", t.sky_helped, t.sky_pressed)
            } else {
                format!("The sky helped {} times and pressed {} times.", t.sky_helped, t.sky_pressed)
            });
        }
        lines
    }
}

#[cfg(test)]
mod tests;
