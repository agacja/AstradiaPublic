//! Two authored campaigns, kept distinct: an ascent through Astradia's Tree
//! of Life and a fictional workshop journey inspired by the seven principles
//! of The Kybalion. Their trials are resource, routing and timing games, never
//! questions about doctrine. A saved board contains its full deterministic state.
use super::{
    equipment::Equipment,
    road,
    trials::{Forecast, Outcome, Refused, Resolution},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const BASE_MOVES: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum JourneyPath {
    #[default]
    Arcana,
    Kabbalah,
    Kybalion,
}
impl JourneyPath {
    pub(super) const ALL: [Self; 3] = [Self::Arcana, Self::Kabbalah, Self::Kybalion];
    pub(super) const fn id(self) -> &'static str {
        match self {
            Self::Arcana => "arcana",
            Self::Kabbalah => "kabbalah",
            Self::Kybalion => "kybalion",
        }
    }
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Arcana => "Arcana Journey",
            Self::Kabbalah => "Kabbalah · The Living Tree",
            Self::Kybalion => "Kybalion · The Sevenfold Workshop",
        }
    }
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Arcana => {
                "Follow the stolen lantern through eighteen chapters. Build your tarot hand under your own sky."
            }
            Self::Kabbalah => {
                "Carry a lamp from Malkhut to Keter through ten playable chapters of the Tree of Life."
            }
            Self::Kybalion => {
                "Repair seven broken engines through timing, polarity and cause-and-effect play inspired by The Kybalion."
            }
        }
    }
    pub(super) const fn chapter_count(self) -> u8 {
        match self {
            Self::Arcana => 18,
            Self::Kabbalah => 10,
            Self::Kybalion => 7,
        }
    }
    pub(super) fn chapter(self, number: u8) -> Chapter {
        chapter(self, number)
    }
}
#[derive(Clone, Copy)]
pub(super) struct Chapter {
    pub number: u8,
    pub title: &'static str,
    pub text: &'static str,
    pub objective: &'static str,
    pub reward: &'static str,
    pub unlock: Option<Equipment>,
}
const fn c(
    number: u8,
    title: &'static str,
    text: &'static str,
    objective: &'static str,
    reward: &'static str,
    unlock: Option<Equipment>,
) -> Chapter {
    Chapter {
        number,
        title,
        text,
        objective,
        reward,
        unlock,
    }
}
const TREE: [Chapter; 10] = [
    c(
        1,
        "Malkhut · The Broken Aqueduct",
        "Nara's village lamp has gone dark. She hands you its last coal and points to a cracked aqueduct beneath the Tree.",
        "Repair the receiving vessel, then defeat the guardian at the roots.",
        "Malkhut checkpoint; the reservoir opens",
        None,
    ),
    c(
        2,
        "Yesod · The Moon Reservoir",
        "The coal lights a reservoir that fills and empties on its own. Nara waits on a sinking ferry with the next lamp.",
        "Catch the rising water and release it on the fall; clear the ferry crossing.",
        "Tree Lantern; Yesod checkpoint",
        Some(Equipment::TreeLantern),
    ),
    c(
        3,
        "Hod · The Hall of Mirrors",
        "Two mirrors send Nara's lantern beam into the floor. A brass keeper will open the stair when both beams meet.",
        "Turn the linked mirrors and send two beams through the centre.",
        "Hod checkpoint; the hanging orchard opens",
        None,
    ),
    c(
        4,
        "Netzach · The Hanging Orchard",
        "The stair ends at an orchard suspended over a chasm. Nara ties empty baskets to its roots while stone birds strip the branches.",
        "Plant, water and harvest enough light to feed the crossing.",
        "Netzach checkpoint; the heart bridge opens",
        None,
    ),
    c(
        5,
        "Tiferet · The Heart Bridge",
        "A bridge hangs between two stone hands. Nara can cross only while both hands carry a share of the lantern's weight.",
        "Balance giving and structure, then defeat the bridge guardian.",
        "Balance Mantle; Tiferet checkpoint",
        Some(Equipment::BalanceMantle),
    ),
    c(
        6,
        "Gevurah · The Three Gates",
        "Floodwater pounds three gates above the bridge. The brass keeper gives you their handle; Nara stands below with the lamp.",
        "Steer light away from the marked falling stones and open the stair.",
        "Gevurah checkpoint; the dry terraces open",
        None,
    ),
    c(
        7,
        "Chesed · The Dry Terraces",
        "Three gardeners guard empty wells. Nara asks you to share the lantern's water before the last roots burn.",
        "Give light to the terraces and receive their return without emptying your own vessel.",
        "Mercy Vessel; Chesed checkpoint",
        Some(Equipment::MercyVessel),
    ),
    c(
        8,
        "Binah · The Glass Foundry",
        "The gardeners send glass fragments up a rope lift. Nara lays out three moulds, but each casting must hold the next one.",
        "Shape three matching pieces and protect the finished lamp.",
        "Binah checkpoint; the spark chamber opens",
        None,
    ),
    c(
        9,
        "Chokhmah · The First Spark",
        "The finished lamp has no flame. Above it, sparks leap between copper horns; Nara opens the shutter for only a few breaths.",
        "Build a spark and release it before the heat scatters it.",
        "Chokhmah checkpoint; the crown stair opens",
        None,
    ),
    c(
        10,
        "Keter · The Crown Stair",
        "Every lamp you restored shines below the final stair. Nara holds the crown lantern while its keeper steps out of the doorway.",
        "Raise the light through both supports and defeat the keeper of the final stair.",
        "Fate Spindle; the Living Tree completed",
        Some(Equipment::FateSpindle),
    ),
];
const WORKSHOP: [Chapter; 7] = [
    c(
        1,
        "Mentalism · The Lantern Theatre",
        "The workshop's stage is full of moving shadows. Ivo, its apprentice, gives you a projector and asks you to make a safe path through them.",
        "Build a projection, redirect a shadow and light the stage.",
        "Hermetic Lens; the mirror engine opens",
        Some(Equipment::HermeticLens),
    ),
    c(
        2,
        "Correspondence · The Paired Engines",
        "The stage reveals two engines connected through the ceiling. Turning one fills the other, but neither will start alone.",
        "Fill both chambers equally and send two matching charges onward.",
        "Correspondence checkpoint; the tuning room opens",
        None,
    ),
    c(
        3,
        "Vibration · The Tuning Room",
        "Ivo's bridge is held by three singing wires. A broken bell sends the wrong note through them and shakes loose their bolts.",
        "Tune to the visible signal and ring three clear notes.",
        "Vibration checkpoint; the magnetic lock opens",
        None,
    ),
    c(
        4,
        "Polarity · The Magnetic Lock",
        "A gate changes its charge after every pulse. Ivo braces the door while you turn a magnet toward the opposite pole.",
        "Reverse and charge the magnet to send two strong pulses through the gate.",
        "Boundary Seal; the tide engine opens",
        Some(Equipment::BoundarySeal),
    ),
    c(
        5,
        "Rhythm · The Tide Engine",
        "The unlocked chamber contains a great moving pendulum. Ivo's lift rises with it, then drops toward a bed of broken gears.",
        "Gather on the rise and release at the crest to lift the platform.",
        "Rhythm Drum; the chain room opens",
        Some(Equipment::RhythmDrum),
    ),
    c(
        6,
        "Cause and Effect · The Chain Room",
        "A hammer keeps smashing the repaired gears. Ivo rolls a cart beneath it; you can rig its fall to drive the next engine instead.",
        "Set a catch before drawing the hammer down, then pass its force along.",
        "Cause-and-effect checkpoint; the seed forge opens",
        None,
    ),
    c(
        7,
        "Gender · The Seed Forge",
        "The six repaired engines feed the final forge. Ivo brings a seed of light and an empty vessel; each needs the other to make the new workshop lamp.",
        "Join active sparks with receptive vessels, then face the forge guardian.",
        "Mirror Aegis; the Sevenfold Workshop completed",
        Some(Equipment::MirrorAegis),
    ),
];
pub(super) fn chapter(path: JourneyPath, number: u8) -> Chapter {
    let number = number.clamp(1, path.chapter_count());
    match path {
        JourneyPath::Kabbalah => TREE[usize::from(number - 1)],
        JourneyPath::Kybalion => WORKSHOP[usize::from(number - 1)],
        JourneyPath::Arcana => {
            let old = &road::STORY[usize::from(number - 1)];
            c(
                number,
                old.title,
                old.scene,
                "Find the missing lantern and defeat this road's guardian.",
                "Next Arcana chapter",
                None,
            )
        }
    }
}
pub(super) fn chapters(path: JourneyPath) -> Vec<Chapter> {
    (1..=path.chapter_count())
        .map(|n| chapter(path, n))
        .collect()
}
pub(super) fn chapters_view(path: JourneyPath, next: u8) -> Vec<Value> {
    chapters(path).into_iter().map(|chapter|json!({"number":chapter.number,"title":chapter.title,"text":chapter.text,"reward":chapter.reward,"open":chapter.number<=next,"done":chapter.number<next})).collect()
}
pub(super) fn run_view(path: JourneyPath, number: u8) -> Value {
    let chapter = chapter(path, number);
    json!({"id":path.id(),"name":path.name(),"chapter":chapter.number,"chapterCount":path.chapter_count(),"title":chapter.title,"text":chapter.text,"objective":chapter.objective})
}

/// The same two people stay with each authored campaign. Choices change the
/// following encounter and its resources; the fork is never a trivia check.
pub(super) fn story(
    path: JourneyPath,
    number: u8,
    branch: bool,
    helped: bool,
) -> road::RoadEncounter {
    let chapter = chapter(path, number);
    if branch {
        road::RoadEncounter {
            title:if path==JourneyPath::Kabbalah {"Nara's crossing"}else{"Ivo's shortcut"},
            text:if helped {"Your companion has kept the main crossing open. A narrow stair leads straight past an armed keeper."}else{"Your scout mark leads to a narrow stair guarded by a keeper. The longer crossing has room to recover."},
            choices:vec![
                road::RoadChoice{title:"Take the guarded stair",text:"Fight the elite. Start with 2 Prepared; winning gives 10 more XP than the ordinary fight.".into(),enabled:true,odds:None},
                road::RoadChoice{title:"Follow the long crossing",text:"Fight an ordinary enemy. Heal up to 4 Health before entering.".into(),enabled:true,odds:None},
            ],
        }
    } else {
        road::RoadEncounter {
            title:chapter.title,text:chapter.text,
            choices:vec![
                road::RoadChoice{title:if path==JourneyPath::Kabbalah {"Walk with Nara"}else{"Help Ivo carry the tools"},text:"Begin the next fight with 4 Shield. Your companion keeps the main crossing open.".into(),enabled:true,odds:None},
                road::RoadChoice{title:"Scout the path ahead",text:"Begin the next fight with 2 Prepared. Mark the guarded shortcut for later.".into(),enabled:true,odds:None},
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Mode {
    Vessel,
    Tide,
    Mirrors,
    Growth,
    Balance,
    Gates,
    Giving,
    Blueprint,
    Spark,
    Ascent,
    Projection,
    Correspondence,
    Vibration,
    Polarity,
    Rhythm,
    CauseEffect,
    Creation,
}
impl Mode {
    fn of(path: JourneyPath, chapter: u8) -> Self {
        match path {
            JourneyPath::Kabbalah => [
                Self::Vessel,
                Self::Tide,
                Self::Mirrors,
                Self::Growth,
                Self::Balance,
                Self::Gates,
                Self::Giving,
                Self::Blueprint,
                Self::Spark,
                Self::Ascent,
            ][usize::from(chapter.clamp(1, 10) - 1)],
            _ => [
                Self::Projection,
                Self::Correspondence,
                Self::Vibration,
                Self::Polarity,
                Self::Rhythm,
                Self::CauseEffect,
                Self::Creation,
            ][usize::from(chapter.clamp(1, 7) - 1)],
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Vessel => "vessel",
            Self::Tide => "tide",
            Self::Mirrors => "mirrors",
            Self::Growth => "growth",
            Self::Balance => "balance",
            Self::Gates => "gates",
            Self::Giving => "giving",
            Self::Blueprint => "blueprint",
            Self::Spark => "spark",
            Self::Ascent => "ascent",
            Self::Projection => "projection",
            Self::Correspondence => "correspondence",
            Self::Vibration => "vibration",
            Self::Polarity => "polarity",
            Self::Rhythm => "rhythm",
            Self::CauseEffect => "cause-effect",
            Self::Creation => "creation",
        }
    }
    fn initial(self) -> [i16; 4] {
        match self {
            Self::Vessel => [3, 8, 0, 0],
            Self::Tide => [0, 12, 0, 0],
            Self::Mirrors => [0, 4, 0, 0],
            Self::Growth => [2, 9, 0, 0],
            Self::Balance => [0, 0, 0, 0],
            Self::Gates => [0, 6, 0, 0],
            Self::Giving => [6, 6, 0, 0],
            Self::Blueprint => [0, 6, 0, 3],
            Self::Spark => [0, 3, 0, 0],
            Self::Ascent => [1, 1, 0, 4],
            Self::Projection => [5, 10, 0, 0],
            Self::Correspondence => [0, 0, 0, 0],
            Self::Vibration => [2, 8, 0, 0],
            Self::Polarity => [-3, 8, 0, 1],
            Self::Rhythm => [0, 10, 0, 0],
            Self::CauseEffect => [2, 8, 0, 0],
            Self::Creation => [0, 0, 0, 0],
        }
    }
    fn goal(self) -> i16 {
        match self {
            Self::Tide | Self::Spark | Self::Projection | Self::Rhythm => 12,
            Self::Growth | Self::Giving | Self::Creation => 8,
            Self::Vibration | Self::Polarity | Self::CauseEffect => 9,
            Self::Ascent => 3,
            _ => 6,
        }
    }
    fn labels(self) -> [&'static str; 4] {
        match self {
            Self::Vessel => ["Light", "Shield", "Lantern", "Reserve"],
            Self::Tide => ["Stored light", "Shield", "Ferry light", "Tide"],
            Self::Mirrors => ["Left mirror", "Right mirror", "Beam", "Reserve"],
            Self::Growth => ["Water", "Shield", "Harvest", "Roots"],
            Self::Balance => ["Giving", "Structure", "Bridge", "Reserve"],
            Self::Gates => ["Open gate", "Shield", "Delivered", "Reserve"],
            Self::Giving => ["Your light", "Shield", "Shared light", "Return"],
            Self::Blueprint => ["Mould", "Glass", "Pieces", "Integrity"],
            Self::Spark => ["Charge", "Stability", "Lamp", "Heat"],
            Self::Ascent => ["Giving", "Structure", "Steps", "Light"],
            Self::Projection => ["Focus", "Shield", "Stage light", "Decoy"],
            Self::Correspondence => ["Upper chamber", "Lower chamber", "Engine", "Reserve"],
            Self::Vibration => ["Frequency", "Shield", "Clear notes", "Reserve"],
            Self::Polarity => ["Your charge", "Shield", "Gate power", "Gate pole"],
            Self::Rhythm => ["Stored force", "Shield", "Lift power", "Beat"],
            Self::CauseEffect => ["Tools", "Shield", "Engine power", "Catch"],
            Self::Creation => [
                "Active spark",
                "Receiving vessel",
                "Created light",
                "Reserve",
            ],
        }
    }
    fn actions(self) -> [&'static str; 3] {
        match self {
            Self::Vessel => ["Gather light", "Raise the wall", "Fill the lantern"],
            Self::Tide => ["Catch the tide", "Brace the ferry", "Release the water"],
            Self::Mirrors => ["Turn clockwise", "Turn back", "Send the beam"],
            Self::Growth => ["Plant a root", "Water the roots", "Harvest light"],
            Self::Balance => [
                "Feed the giving hand",
                "Strengthen the other hand",
                "Weave the bridge",
            ],
            Self::Gates => ["Turn left", "Turn right", "Send the light"],
            Self::Giving => [
                "Share your light",
                "Gather a little more",
                "Receive the return",
            ],
            Self::Blueprint => ["Turn the mould", "Gather glass", "Cast the piece"],
            Self::Spark => ["Build the spark", "Cool the chamber", "Release the spark"],
            Self::Ascent => [
                "Light the giving pillar",
                "Light the shaping pillar",
                "Raise the lantern",
            ],
            Self::Projection => ["Focus the lens", "Cast a decoy", "Project the beam"],
            Self::Correspondence => [
                "Feed the upper chamber",
                "Feed the lower chamber",
                "Join the charges",
            ],
            Self::Vibration => ["Tune higher", "Tune lower", "Ring the bell"],
            Self::Polarity => ["Reverse the charge", "Build the charge", "Send the pulse"],
            Self::Rhythm => [
                "Gather on the rise",
                "Brace the platform",
                "Release the force",
            ],
            Self::CauseEffect => ["Set a catch", "Draw the hammer", "Recover a tool"],
            Self::Creation => ["Form a spark", "Shape a vessel", "Join them"],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Trial {
    pub path: JourneyPath,
    pub chapter: u8,
    pub mode: Mode,
    pub values: [i16; 4],
    pub moves: u8,
    pub moves_most: u8,
    pub outcome: Outcome,
    pub history: Vec<i16>,
    pub last_move: Option<String>,
}

impl Forecast for Trial {
    type State = (u8, [i16; 4]);
    fn state(&self) -> Self::State {
        (self.moves, self.values)
    }
    fn outcome(&self) -> Outcome {
        self.outcome
    }
    fn preview(&self, choice: u8) -> Option<Self> {
        if choice >= 3 || !self.enabled(choice) {
            return None;
        }
        let mut next = Self {
            history: Vec::new(),
            last_move: None,
            ..*self
        };
        next.advance(choice);
        Some(next)
    }
}

impl Trial {
    pub(super) fn new(path: JourneyPath, chapter: u8, extra_move: bool) -> Self {
        let chapter = chapter.clamp(1, path.chapter_count());
        let mode = Mode::of(path, chapter);
        Self {
            path,
            chapter,
            mode,
            values: mode.initial(),
            moves: 0,
            moves_most: BASE_MOVES + u8::from(extra_move),
            outcome: Outcome::Active,
            history: vec![],
            last_move: None,
        }
    }
    /// Restart the same authored puzzle with its saved tool allowance. No
    /// assumption about current equipment or changes since the run began.
    pub(super) fn fresh(&self) -> Self {
        // A transformed Tree and a tool may both have widened this board.
        let mut fresh = Self::new(self.path, self.chapter, false);
        fresh.moves_most = self.moves_most;
        fresh
    }

    /// Alternate interactive workshop. The road replays every input before
    /// calling this method. Its clear goes through the usual chapter ledger.
    pub(super) fn clear_rite(&mut self, flawless: bool, narration: String) -> Resolution {
        self.outcome = Outcome::Won;
        self.values[2] = self.mode.goal();
        self.moves = self.moves_most.saturating_sub(if flawless { 2 } else { 0 });
        self.last_move = Some(narration.clone());
        Resolution {
            xp: Some(self.xp()),
            won: true,
            balanced: self.balanced(),
            finished: true,
            narration,
        }
    }
    pub(super) const fn finished(&self) -> bool {
        !matches!(self.outcome, Outcome::Active)
    }
    pub(super) const fn won(&self) -> bool {
        matches!(self.outcome, Outcome::Won)
    }
    pub(super) fn balanced(&self) -> bool {
        self.won() && self.moves + 2 <= self.moves_most
    }
    fn xp(&self) -> u32 {
        match self.outcome {
            Outcome::Won => 12 + if self.balanced() { 4 } else { 0 },
            Outcome::Lost => 3,
            _ => 0,
        }
    }
    fn signal(&self) -> i16 {
        match self.mode {
            Mode::Tide => {
                if self.moves.is_multiple_of(2) {
                    1
                } else {
                    -1
                }
            }
            Mode::Rhythm => i16::from(self.moves % 4),
            Mode::Vibration => [2, 2, 3, 3, 1, 1, 2, 2, 3][usize::from(self.moves) % 9],
            Mode::Gates => [0, 1, 2, 1, 0, 2, 0, 1, 2][usize::from(self.moves) % 9],
            Mode::Blueprint => (self.values[2] / 2).min(2),
            Mode::Polarity => self.values[3],
            _ => i16::from(self.moves),
        }
    }
    // A pre-fix save may have exhausted its light while one side was empty.
    // Rebalance only that stranded board. A fresh board can never spend at cap.
    fn rescue(&self, choice: u8) -> bool {
        self.mode == Mode::Ascent
            && choice < 2
            && self.values[3] == 0
            && self.values[usize::from(choice)] == 0
            && self.values[1 - usize::from(choice)] >= 2
    }
    fn enabled(&self, choice: u8) -> bool {
        if self.finished() {
            return choice == 3;
        }
        if choice == 3 {
            return true;
        }
        if choice > 2 || self.moves >= self.moves_most {
            return false;
        }
        let v = self.values;
        match (self.mode, choice) {
            (Mode::Vessel | Mode::Tide | Mode::Projection | Mode::Rhythm, 2) => v[0] > 0,
            (Mode::Growth, 0) => v[0] >= 2,
            (Mode::Growth, 2) => v[3] > 0,
            (Mode::Balance | Mode::Ascent, 2) => v[0] > 0 && v[1] > 0,
            (Mode::Ascent, 0 | 1) => {
                (v[3] > 0 && v[usize::from(choice)] < 5) || self.rescue(choice)
            }
            (Mode::Giving, 0) => v[0] >= 2,
            (Mode::Giving, 2) => v[3] > 0,
            (Mode::Blueprint, 2) => v[1] >= 2,
            (Mode::Spark, 2) => v[0] > 0,
            (Mode::Projection, 1) => v[0] >= 2,
            (Mode::Correspondence | Mode::Creation, 2) => v[0] > 0 && v[1] > 0,
            (Mode::Vibration, 0) => v[0] < 4,
            (Mode::Vibration, 1) => v[0] > 1,
            (Mode::Polarity, 0 | 2) => v[0] != 0,
            (Mode::CauseEffect, 0) => v[0] > 0 && v[3] < 3,
            _ => true,
        }
    }
    /// A complete action plus its visible beat. Only play() commits this copy.
    fn advance(&mut self, choice: u8) -> i16 {
        let signal = self.signal();
        let rescue = self.rescue(choice);
        let v = &mut self.values;
        match self.mode {
            Mode::Vessel => {
                match choice {
                    0 => v[0] = (v[0] + 3).min(9),
                    1 => v[1] = (v[1] + 4).min(14),
                    _ => {
                        let n = v[0].min(3);
                        v[0] -= n;
                        v[2] += n;
                    }
                }
                v[1] -= [1, 2, 2, 3][usize::from(self.moves) % 4];
            }
            Mode::Tide => {
                match choice {
                    0 => v[0] = (v[0] + if signal > 0 { 4 } else { 1 }).min(8),
                    1 => v[1] = (v[1] + 4).min(14),
                    _ => {
                        v[2] += v[0] * if signal < 0 { 2 } else { 1 };
                        v[0] = 0;
                    }
                }
                v[1] -= 2;
            }
            Mode::Mirrors => match choice {
                0 => {
                    v[0] = (v[0] + 1) % 5;
                    v[1] = (v[1] + 4) % 5;
                }
                1 => {
                    v[0] = (v[0] + 4) % 5;
                    v[1] = (v[1] + 1) % 5;
                }
                _ => {
                    if v[0] == 2 && v[1] == 2 {
                        v[2] += 3;
                    }
                }
            },
            Mode::Growth => {
                match choice {
                    0 => {
                        v[0] -= 2;
                        v[3] += 1;
                        v[1] = (v[1] + 1).min(12);
                    }
                    1 => v[0] = (v[0] + 3).min(9),
                    _ => v[2] += v[3] * 2,
                }
                if self.moves % 2 == 1 {
                    v[1] -= 2;
                }
            }
            Mode::Balance => match choice {
                0 => {
                    v[0] = (v[0] + 2).min(5);
                    v[1] = (v[1] - 1).max(0);
                }
                1 => {
                    v[1] = (v[1] + 2).min(5);
                    v[0] = (v[0] - 1).max(0);
                }
                _ => {
                    let even = (v[0] - v[1]).abs() <= 1;
                    v[0] -= 1;
                    v[1] -= 1;
                    v[2] += 3 + i16::from(even);
                }
            },
            Mode::Gates => match choice {
                0 => v[0] = (v[0] + 2) % 3,
                1 => v[0] = (v[0] + 1) % 3,
                _ => {
                    if v[0] != signal {
                        v[2] += 3;
                    } else {
                        v[1] -= 2;
                    }
                }
            },
            Mode::Giving => {
                match choice {
                    0 => {
                        v[0] -= 2;
                        v[2] += 2;
                        v[3] += 1;
                    }
                    1 => v[0] = (v[0] + 2).min(10),
                    _ => {
                        v[0] = (v[0] + 2 * v[3]).min(10);
                        v[1] = (v[1] + 2 * v[3]).min(12);
                        v[3] = 0;
                    }
                }
                v[1] -= 1;
            }
            Mode::Blueprint => match choice {
                0 => v[0] = (v[0] + 1) % 3,
                1 => v[1] = (v[1] + 2).min(10),
                _ => {
                    v[1] -= 2;
                    if v[0] == signal {
                        v[2] += 2;
                    } else {
                        v[3] -= 1;
                    }
                }
            },
            Mode::Spark => match choice {
                0 => {
                    v[0] = (v[0] + 2).min(8);
                    v[3] += 1;
                    if v[3] > 2 {
                        v[1] -= 1;
                        v[0] = (v[0] - 2).max(0);
                    }
                }
                1 => {
                    v[3] = (v[3] - 2).max(0);
                    v[1] = (v[1] + 1).min(4);
                }
                _ => {
                    v[2] += v[0] * if v[3] == 2 { 2 } else { 1 };
                    v[0] = 0;
                    v[3] = 0;
                }
            },
            Mode::Ascent if rescue => {
                let at = usize::from(choice);
                // A saved [4, 0, 1, 0] has three moves left. One transfer
                // must cover both remaining climbs without creating light.
                let transfer = v[1 - at] / 2;
                v[at] += transfer;
                v[1 - at] -= transfer;
            }
            Mode::Ascent => match choice {
                0 => {
                    v[0] = (v[0] + 2).min(5);
                    v[3] -= 1;
                }
                1 => {
                    v[1] = (v[1] + 2).min(5);
                    v[3] -= 1;
                }
                _ => {
                    v[0] -= 1;
                    v[1] -= 1;
                    v[2] += 1;
                }
            },
            Mode::Projection => {
                match choice {
                    0 => v[0] = (v[0] + 3).min(8),
                    1 => {
                        v[0] -= 2;
                        v[3] = 2;
                    }
                    _ => {
                        let n = v[0].min(3);
                        v[0] -= n;
                        v[2] += 2 * n + if v[3] > 0 { 3 } else { 0 };
                    }
                }
                if v[3] > 0 {
                    v[3] -= 1;
                } else {
                    v[1] -= if self.moves.is_multiple_of(2) { 2 } else { 4 };
                }
            }
            Mode::Correspondence => match choice {
                0 => {
                    v[0] = (v[0] + 2).min(9);
                    v[1] = (v[1] + 1).min(9);
                }
                1 => {
                    v[0] = (v[0] + 1).min(9);
                    v[1] = (v[1] + 2).min(9);
                }
                _ => {
                    if v[0] == v[1] {
                        v[2] += v[0];
                        v[0] = 0;
                        v[1] = 0;
                    }
                }
            },
            Mode::Vibration => match choice {
                0 => v[0] += 1,
                1 => v[0] -= 1,
                _ => {
                    if v[0] == signal {
                        v[2] += 3;
                    } else {
                        v[1] -= 2;
                    }
                }
            },
            Mode::Polarity => match choice {
                0 => v[0] = -v[0],
                1 => {
                    let sign = if v[0] > 0 { 1 } else { -1 };
                    v[0] = sign * (v[0].abs() + 2).min(5);
                }
                _ => {
                    if v[0] * v[3] < 0 {
                        v[2] += v[0].abs() + 1;
                        v[3] = -v[3];
                        v[0] = 0;
                    } else {
                        v[1] -= 2;
                    }
                }
            },
            Mode::Rhythm => {
                match choice {
                    0 => v[0] = (v[0] + if signal <= 1 { 3 } else { 1 }).min(8),
                    1 => v[1] = (v[1] + 4).min(14),
                    _ => {
                        v[2] += v[0] * if signal == 2 { 2 } else { 1 };
                        v[0] = 0;
                    }
                }
                v[1] -= [1, 2, 3, 2][usize::from(self.moves) % 4];
                v[3] = (signal + 1) % 4;
            }
            Mode::CauseEffect => match choice {
                0 => {
                    v[0] -= 1;
                    v[3] += 1;
                }
                1 => {
                    if v[3] > 0 {
                        v[2] += 3 * v[3];
                        v[0] += v[3];
                        v[3] = 0;
                    } else {
                        v[1] -= 3;
                    }
                }
                _ => {
                    v[0] = (v[0] + 1).min(4);
                    v[1] = (v[1] + 1).min(10);
                }
            },
            Mode::Creation => match choice {
                0 => v[0] = (v[0] + 2).min(8),
                1 => v[1] = (v[1] + 2).min(8),
                _ => {
                    let n = v[0].min(v[1]);
                    v[0] -= n;
                    v[1] -= n;
                    v[2] += 2 * n;
                }
            },
        }
        self.moves += 1;
        let broken = match self.mode {
            Mode::Vessel
            | Mode::Tide
            | Mode::Growth
            | Mode::Gates
            | Mode::Giving
            | Mode::Projection
            | Mode::Vibration
            | Mode::Polarity
            | Mode::Rhythm
            | Mode::CauseEffect
            | Mode::Spark => self.values[1] <= 0,
            Mode::Blueprint => self.values[3] <= 0,
            _ => false,
        };
        if broken {
            let index = if self.mode == Mode::Blueprint { 3 } else { 1 };
            self.values[index] = self.values[index].max(0);
        }
        self.outcome = if broken {
            Outcome::Lost
        } else if self.values[2] >= self.mode.goal() {
            Outcome::Won
        } else if self.moves >= self.moves_most {
            Outcome::Lost
        } else {
            Outcome::Active
        };
        if matches!(self.mode, Mode::Tide | Mode::Rhythm | Mode::Vibration) {
            signal
        } else {
            i16::from(choice)
        }
    }
    fn change_text(&self, next: &Self) -> String {
        let labels = self.mode.labels();
        let mut changes = Vec::new();
        for (i, label) in labels.into_iter().enumerate() {
            if self.values[i] != next.values[i] {
                let offset =
                    i16::from(i == 0 && matches!(self.mode, Mode::Gates | Mode::Blueprint));
                changes.push(format!(
                    "{label}: {} → {}",
                    self.values[i] + offset,
                    next.values[i] + offset
                ));
            }
        }
        if changes.is_empty() {
            changes.push("No resources change on this move".into());
        }
        if next.won() {
            changes.push("Goal reached".into());
        } else if next.outcome == Outcome::Lost {
            changes.push("The attempt ends safely".into());
        }
        changes.join(" · ")
    }
    pub(super) fn play(&mut self, choice: u8) -> Result<Resolution, Refused> {
        if self.finished() {
            return Err(Refused::Finished);
        }
        if choice > 3 {
            return Err(Refused::NoSuchChoice);
        }
        if !self.enabled(choice) {
            return Err(Refused::Unavailable);
        }
        if choice == 3 {
            self.outcome = Outcome::Left;
            self.last_move = Some("You pack the tools and return to the road.".into());
        } else {
            let before = self.clone();
            let beat = self.advance(choice);
            self.history.push(beat);
            self.last_move = Some(before.change_text(self));
        }
        Ok(Resolution {
            xp: self.finished().then(|| self.xp()),
            won: self.won(),
            balanced: self.balanced(),
            finished: self.finished(),
            narration: self.last_move.clone().unwrap_or_default(),
        })
    }
    fn cue(&self) -> String {
        match self.mode {
        Mode::Vessel=>format!("Next wave takes {} Shield.",[1,2,2,3][usize::from(self.moves)%4]),
        Mode::Tide=>if self.signal()>0 {"Rising tide: catching gives 4 light. Every move costs 2 Shield.".into()}else{"Falling tide: released light counts twice. Every move costs 2 Shield.".into()},
        Mode::Mirrors=>"Both mirrors must point to 2 when you send the beam. A clear beam gives 3 light.".into(),
        Mode::Growth=>if self.moves%2==1{"Wind next: this move costs 2 Shield. Each root yields 2 light per harvest.".into()}else{"Quiet beat: each root yields 2 light per harvest.".into()},
        Mode::Balance=>"Weaving uses 1 from each hand: 3 bridge light, or 4 when their amounts differ by at most 1.".into(),
        Mode::Gates=>format!("Falling stones block gate {} on this move. Sending into another gate delivers 3 light.",self.signal()+1),
        Mode::Giving=>"Sharing 2 light creates 1 return. Receiving turns each return into 2 light and 2 Shield; every move costs 1 Shield.".into(),
        Mode::Blueprint=>format!("Mould {} · {}. A cast costs 2 glass. A miss breaks 1 integrity.",self.signal()+1, if self.values[0]==self.signal() {"aligned"} else {"mismatch"}),
        Mode::Spark=>"Two builds make a hot spark: releasing at heat 2 counts twice. More heat costs stability.".into(),
        Mode::Ascent if self.rescue(0) || self.rescue(1) => "No light left. Split the sparks between both pillars.".into(),
        Mode::Ascent=>"Spend 1 light to add 2 to a pillar (max 5). Climb for 1 from each pillar.".into(),
        Mode::Projection=>format!("Next shadow takes {} Shield. A decoy blocks two shadows and adds 3 to the next projected beam.",if self.moves.is_multiple_of(2){2}else{4}),
        Mode::Correspondence=>"Feed one chamber: it gains 2 and its partner gains 1. Equal charges can join the engine.".into(),
        Mode::Vibration=>format!("Beat {} · next {}. Ring on a match for 3 notes. A miss costs 2 Shield.",self.signal(),[2,2,3,3,1,1,2,2,3][(usize::from(self.moves)+1)%9]),
        Mode::Polarity=>format!("Gate pole: {}. An opposite charge powers it by its strength +1, then reverses the gate.",if self.values[3]>0{"positive"}else{"negative"}),
        Mode::Rhythm=>format!("{}: gathering gives {} force; release {}. The platform takes {} Shield.",["Low beat","Rising beat","Crest","Falling beat"][usize::from(self.moves)%4],if self.signal()<=1{3}else{1},if self.signal()==2{"counts twice"}else{"counts once"},[1,2,3,2][usize::from(self.moves)%4]),
        Mode::CauseEffect=>"Each catch turns the hammer into 3 engine power and returns its tool. An uncaught hammer costs 3 Shield.".into(),
        Mode::Creation=>"A spark needs a vessel. Joining uses the smaller amount from both sides and creates twice that much light.".into(),
    }
    }
    pub(super) fn choice_title(&self, choice: u8) -> &'static str {
        if self.rescue(choice) {
            return "Split sparks";
        }
        if choice == 3 {
            if self.finished() {
                "Continue"
            } else {
                "Leave the trial"
            }
        } else {
            self.mode.actions()[usize::from(choice.min(2))]
        }
    }

    fn unavailable(&self, choice: u8) -> String {
        if self.finished() {
            return "The trial has ended.".into();
        }
        match (self.mode, choice) {
            (Mode::Vessel | Mode::Tide | Mode::Projection | Mode::Rhythm | Mode::Spark, 2) => {
                format!("Needs at least 1 {}.", self.mode.labels()[0].to_lowercase())
            }
            (Mode::Growth, 0) => "Needs 2 water.".into(),
            (Mode::Growth, 2) => "Plant at least one root first.".into(),
            (Mode::Balance | Mode::Ascent | Mode::Correspondence | Mode::Creation, 2) => {
                "Needs at least 1 in each linked side.".into()
            }
            (Mode::Ascent, 0 | 1) if self.values[usize::from(choice)] >= 5 => {
                "This pillar is full.".into()
            }
            (Mode::Ascent, 0 | 1) => "Needs 1 light.".into(),
            (Mode::Giving, 0) => "Needs 2 light to share.".into(),
            (Mode::Giving, 2) => "Share light to build a return first.".into(),
            (Mode::Blueprint, 2) => "Needs 2 glass.".into(),
            (Mode::Projection, 1) => "Needs 2 focus.".into(),
            (Mode::Vibration, 0) => "Frequency is already at 4.".into(),
            (Mode::Vibration, 1) => "Frequency is already at 1.".into(),
            (Mode::Polarity, 0 | 2) => "Build a charge first.".into(),
            (Mode::CauseEffect, 0) if self.values[3] >= 3 => {
                "All three catches are set. Draw the hammer.".into()
            }
            (Mode::CauseEffect, 0) => "Recover a tool first.".into(),
            _ => "This move is unavailable.".into(),
        }
    }

    pub(super) fn choices(&self) -> Vec<Value> {
        let mut memo = BTreeMap::new();
        (0..4u8)
            .map(|choice| {
                let enabled = self.enabled(choice);
                let title = self.choice_title(choice);
                let next = self.preview(choice);
                let text = if choice == 3 {
                    if self.finished() {
                        "Return to the road. No extra reward is paid.".into()
                    } else {
                        "Leave safely with no trial XP. The journey continues.".into()
                    }
                } else if let Some(board) = &next {
                    self.change_text(board)
                } else {
                    self.unavailable(choice)
                };
                let warning = next.and_then(|board| {
                    if board.outcome == Outcome::Lost {
                        Some("Attempt ends here")
                    } else if board.moves_most <= BASE_MOVES + 1 && !board.can_win(&mut memo) {
                        Some("Goal out of reach")
                    } else {
                        None
                    }
                });
                let node = match (self.mode, choice) {
                    (Mode::Growth | Mode::CauseEffect, 0) => Some("fourth"),
                    (Mode::Growth | Mode::Giving, 1) | (Mode::CauseEffect, 2) => Some("first"),
                    (Mode::Giving, 0) | (Mode::CauseEffect, 1) => Some("progress"),
                    (Mode::Giving, 2) | (Mode::Projection | Mode::Spark, 1) => Some("fourth"),
                    (Mode::Gates | Mode::Vibration | Mode::Polarity, 1) => None,
                    (_, 0) => Some("first"),
                    (_, 1) => Some("second"),
                    (_, 2) => Some("progress"),
                    _ => None,
                };
                let mut view = json!({
                    "choice": choice, "title": title, "label": title,
                    "text": text, "enabled": enabled, "nodeId": node,
                });
                if let Some(message) = warning {
                    view["warning"] = message.into();
                }
                view
            })
            .collect()
    }
    pub(super) fn view(&self) -> Value {
        let chapter = chapter(self.path, self.chapter);
        let labels = self.mode.labels();
        let ids = ["first", "second", "progress", "fourth"];
        let nodes:Vec<Value>=(0..4).filter(|i|labels[*i]!="Reserve").map(|i|{
            let target=if i==2{Some(self.mode.goal())}else if self.mode==Mode::Mirrors&&i<2{Some(2)}else if matches!(self.mode,Mode::Vibration|Mode::Blueprint)&&i==0{Some(self.signal())}else{None};
            let indexed = i == 0 && matches!(self.mode, Mode::Gates | Mode::Blueprint);
            let target = target.map(|value| value + i16::from(indexed));
            let min=if indexed {1}else if self.mode==Mode::Polarity&&i==0{-5}else if self.mode==Mode::Polarity&&i==3{-1}else{0};
            let max=if i==2{self.mode.goal().max(self.values[i])}else{match(self.mode,i){(Mode::Ascent,0|1)=>5,(Mode::Ascent,3)=>4,(Mode::Mirrors,0|1)=>4,(Mode::Gates|Mode::Blueprint,0)=>3,(Mode::Vibration,0)=>4,(Mode::Polarity,0)=>5,(Mode::Polarity,3)=>1,_=>14}};
            json!({"id":ids[i],"label":labels[i],"value":self.values[i]+i16::from(indexed),"min":min,"max":max,"target":target,"tone":if i==2{"gold"}else if i==1{"shield"}else if i==3{"violet"}else{"light"}})
        }).collect();
        let reward = match self.outcome {
            Outcome::Active => format!(
                "Clear: 12 XP, plus 4 XP with two moves left. Next fight: {} and 1 Special charge. An unfinished attempt earns 3 XP; leaving earns none. Your Health is safe.",
                if self.path == JourneyPath::Kabbalah {
                    "4 Shield"
                } else {
                    "2 Prepared"
                }
            ),
            Outcome::Won => format!(
                "{} XP earned. {}",
                self.xp(),
                if self.path == JourneyPath::Kabbalah {
                    "Next fight: 4 Shield and 1 Special charge."
                } else {
                    "Next fight: 2 Prepared and 1 Special charge."
                }
            ),
            Outcome::Lost => "3 XP earned for trying. Your Health is safe.".into(),
            Outcome::Left => "0 XP. You left safely.".into(),
        };
        json!({"id":format!("{}-{}",self.path.id(),self.chapter),"title":chapter.title,"story":chapter.text,
            "goal":format!("Reach at least {} {} within {} moves. {}",self.mode.goal(),labels[2].to_lowercase(),self.moves_most,match self.mode {
                Mode::Mirrors=>"Set both mirrors to exactly 2 before sending light.".to_owned(),
                Mode::Vibration=>"Match the visible signal before ringing. Keep Shield above 0.".to_owned(),
                Mode::Balance|Mode::Ascent|Mode::Correspondence|Mode::Creation=>"Build both linked sides before joining them.".to_owned(),
                Mode::Blueprint=>"Match the shown mould. Keep Integrity above 0.".to_owned(),
                Mode::Spark=>"Keep Stability above 0.".to_owned(),
                _=>"Keep Shield above 0.".to_owned(),
            }),
            "detail":if self.path==JourneyPath::Kabbalah{"A fictional Astradia adventure inspired by the ten sefirot: each chamber turns giving, structure or connection into playable actions."}else if self.mode==Mode::Creation{"The Kybalion calls this principle Gender. Here active and receptive forces become a spark and a vessel, not roles assigned to people. This fictional workshop is separate from the Tree of Life."}else{"A fictional workshop inspired by The Kybalion. Its seven principles become distinct machines to operate; this journey is separate from the Tree of Life."},
            "move":self.moves,"movesMost":self.moves_most,"outcome":self.outcome,"reward":reward,"lastMove":self.last_move,
            "board":{"kind":self.mode.id(),"beat":format!("Move {} of {}",(self.moves+1).min(self.moves_most),self.moves_most),"cue":self.cue(),"nodes":nodes,"links":[{"from":"first","to":"progress"},{"from":"second","to":"progress"}],"history":self.history},"choices":self.choices()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keter_old_saves_have_a_real_rescue_and_new_ones_cannot_waste_light_at_cap() {
        let start = Trial::new(JourneyPath::Kabbalah, 10, false);
        for side in [0u8, 1] {
            let mut board = start.clone();
            board.play(side).unwrap();
            board.play(side).unwrap();
            let capped = board.clone();
            assert_eq!(board.play(side), Err(Refused::Unavailable));
            assert_eq!(board, capped);
            assert_eq!(board.choices()[usize::from(side)]["enabled"], false);
            for held in [4, 5] {
                // Old boards could spend the last two light on a full pillar.
                let mut saved = start.clone();
                saved.values = [0, 0, 1, 0];
                saved.values[usize::from(side)] = held;
                let n = i16::from(side);
                saved.history = if held == 4 {
                    vec![n, n, n, n, 2]
                } else {
                    vec![n, n, n, 2, n]
                };
                saved.moves = 5;
                let mut restored: Trial =
                    serde_json::from_value(serde_json::to_value(saved).unwrap()).unwrap();
                let rescue = 1 - side;
                let action = &restored.choices()[usize::from(rescue)];
                assert_eq!(action["enabled"], true);
                assert_eq!(action["title"], "Split sparks");
                assert!(action["warning"].is_null());
                assert_eq!(restored.play(rescue).unwrap().xp, None);
                assert_eq!(restored.values[0] + restored.values[1], held);
                assert_eq!(restored.values[3], 0);
                assert_eq!(restored.play(2).unwrap().xp, None);
                assert_eq!(restored.play(2).unwrap().xp, Some(12));
                assert!(restored.won());
                assert_eq!(restored.fresh(), start);
                assert_eq!(restored.play(2), Err(Refused::Finished));
            }
        }
    }

    #[test]
    fn all_reachable_campaign_states_have_a_move_and_only_unwinnable_moves_warn() {
        use std::collections::btree_map::Entry;
        // Independent, backwards evaluation of the graph generated by play().
        // No hint solver is used to classify possible wins in this test.
        for path in [JourneyPath::Kabbalah, JourneyPath::Kybalion] {
            for chapter in 1..=path.chapter_count() {
                for extra in [false, true] {
                    let start = Trial::new(path, chapter, extra);
                    let mut boards = BTreeMap::new();
                    let mut pending = vec![start.clone()];
                    while let Some(board) = pending.pop() {
                        if let Entry::Vacant(slot) = boards.entry(board.state()) {
                            if !board.finished() {
                                for pick in 0..3 {
                                    let mut next = board.clone();
                                    if next.play(pick).is_ok() {
                                        pending.push(next);
                                    }
                                }
                            }
                            slot.insert(board);
                        }
                    }
                    let mut wins = BTreeMap::new();
                    for (state, board) in boards.into_iter().rev() {
                        if board.finished() {
                            wins.insert(state, board.won());
                            continue;
                        }
                        assert_eq!(board.fresh(), start);
                        let choices = board.choices();
                        assert!(choices[3]["warning"].is_null());
                        let mut legal = false;
                        let mut solvable = false;
                        for pick in 0..3 {
                            let mut next = board.clone();
                            let allowed = next.play(pick).is_ok();
                            let action = &choices[usize::from(pick)];
                            assert_eq!(action["enabled"], allowed);
                            assert_eq!(
                                action["warning"].is_string(),
                                allowed && !wins[&next.state()],
                                "{path:?} {chapter} {state:?} action {pick}"
                            );
                            legal |= allowed;
                            solvable |= allowed && wins[&next.state()];
                        }
                        assert!(legal, "{path:?} {chapter} stranded at {state:?}");
                        wins.insert(state, solvable);
                    }
                    assert!(wins[&start.state()]);
                }
            }
        }
    }

    fn solution(start: &Trial) -> Option<Vec<u8>> {
        let mut queue = std::collections::VecDeque::from([(start.clone(), vec![])]);
        let mut seen = std::collections::HashSet::new();
        while let Some((trial, moves)) = queue.pop_front() {
            if trial.won() {
                return Some(moves);
            }
            if trial.finished() {
                continue;
            }
            for choice in 0..3 {
                if !trial.enabled(choice) {
                    continue;
                }
                let mut next = trial.clone();
                next.play(choice).unwrap();
                let key = (next.moves, next.values);
                if !seen.insert(key) {
                    continue;
                }
                let mut path = moves.clone();
                path.push(choice);
                queue.push_back((next, path));
            }
        }
        None
    }
    #[test]
    fn every_authored_chapter_has_a_playable_solution_without_equipment_help() {
        for path in [JourneyPath::Kabbalah, JourneyPath::Kybalion] {
            for chapter in 1..=path.chapter_count() {
                let trial = Trial::new(path, chapter, false);
                assert!(
                    solution(&trial).is_some(),
                    "{} chapter{} {:?}",
                    path.id(),
                    chapter,
                    trial.mode
                );
            }
        }
    }
    #[test]
    fn each_campaign_has_its_complete_order_and_distinct_engine_states() {
        assert_eq!(chapters(JourneyPath::Kabbalah).len(), 10);
        assert_eq!(chapters(JourneyPath::Kybalion).len(), 7);
        let ids: std::collections::HashSet<_> = [JourneyPath::Kabbalah, JourneyPath::Kybalion]
            .into_iter()
            .flat_map(|p| (1..=p.chapter_count()).map(move |c| Trial::new(p, c, false).mode.id()))
            .collect();
        assert_eq!(ids.len(), 17);
        for path in JourneyPath::ALL {
            let shown = chapters_view(path, 3);
            assert_eq!(shown.iter().filter(|v| v["open"] == true).count(), 3);
            assert_eq!(shown.iter().filter(|v| v["done"] == true).count(), 2);
        }
    }
    #[test]
    fn campaign_boards_resume_exactly_and_terminal_actions_never_pay_twice() {
        for path in [JourneyPath::Kabbalah, JourneyPath::Kybalion] {
            for chapter in 1..=path.chapter_count() {
                let mut trial = Trial::new(path, chapter, false);
                let choices = solution(&trial).unwrap();
                for choice in choices {
                    let mut restored: Trial =
                        serde_json::from_value(serde_json::to_value(&trial).unwrap()).unwrap();
                    assert_eq!(restored.play(choice), trial.play(choice));
                    assert_eq!(restored.view(), trial.view());
                }
                assert!(trial.won());
                assert!(
                    trial.view()["reward"]
                        .as_str()
                        .unwrap()
                        .contains("XP earned")
                );
                for action in 0..4 {
                    assert_eq!(trial.play(action), Err(Refused::Finished));
                }
                let choices = trial.choices();
                assert_eq!(choices.iter().filter(|c| c["enabled"] == true).count(), 1);
                assert_eq!(choices[3]["label"], "Continue");
            }
        }
    }
    #[test]
    fn leaving_and_unavailable_moves_cannot_mutate_progress_or_award_extra_xp() {
        for path in [JourneyPath::Kabbalah, JourneyPath::Kybalion] {
            for chapter in 1..=path.chapter_count() {
                let mut trial = Trial::new(path, chapter, false);
                let before = trial.clone();
                assert_eq!(trial.play(9), Err(Refused::NoSuchChoice));
                assert_eq!(trial, before);
                let result = trial.play(3).unwrap();
                assert_eq!(result.xp, Some(0));
                assert_eq!(trial.values, before.values);
                assert!(!result.won);
            }
        }
    }
    #[test]
    fn distinct_mechanics_require_real_actions_not_a_knowledge_answer() {
        let mut polarity = Trial::new(JourneyPath::Kybalion, 4, false);
        polarity.play(2).unwrap();
        assert_eq!(polarity.values[3], -1);
        assert_eq!(polarity.values[2], 4);
        let mut rhythm = Trial::new(JourneyPath::Kybalion, 5, false);
        for c in [0, 0, 2] {
            rhythm.play(c).unwrap();
        }
        assert!(rhythm.won());
        assert_eq!(rhythm.history, [0, 1, 2]);
        let mut cause = Trial::new(JourneyPath::Kybalion, 6, false);
        cause.play(1).unwrap();
        assert_eq!(cause.values[1], 5);
        assert_eq!(cause.values[2], 0);
        let mut caught = Trial::new(JourneyPath::Kybalion, 6, false);
        caught.play(0).unwrap();
        caught.play(1).unwrap();
        assert_eq!(caught.values[2], 3);
        assert_eq!(caught.values[1], 8);
    }
}
