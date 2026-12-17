//! Who stands against the player in an Arcana Journey fight, and what each
//! does turn by turn. Nothing here is drawn at random: an enemy's next action
//! follows from its list and from what the player can see, so it can always be
//! shown before the player acts.
use super::rules::Card;
use serde::{Deserialize, Serialize};

/// What an enemy is about to do. The page shows it before the player acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Intent {
    pub name: &'static str,
    /// Damage of one hit, before anything the fight adds or takes off.
    pub hit: i16,
    pub hits: u8,
    /// Block the enemy gains after it has acted.
    pub block: i16,
    /// Pressure it puts on the player.
    pub pressure: u8,
    /// Whether it leaves the player Weak.
    pub weak: bool,
}

/// The kinds of intent, as the page names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Category {
    Attack,
    Defend,
    Afflict,
    Rest,
}

impl Intent {
    pub(super) const fn category(&self) -> Category {
        if self.hit > 0 {
            Category::Attack
        } else if self.pressure > 0 || self.weak {
            Category::Afflict
        } else if self.block > 0 {
            Category::Defend
        } else {
            Category::Rest
        }
    }
    const fn with_block(mut self, block: i16) -> Self {
        self.block = block;
        self
    }
    const fn with_pressure(mut self, pressure: u8) -> Self {
        self.pressure = pressure;
        self
    }
    const fn with_weak(mut self) -> Self {
        self.weak = true;
        self
    }
}

const fn rest(name: &'static str) -> Intent {
    Intent {
        name,
        hit: 0,
        hits: 0,
        block: 0,
        pressure: 0,
        weak: false,
    }
}
const fn hit(name: &'static str, hit: i16) -> Intent {
    hits(name, hit, 1)
}
const fn hits(name: &'static str, hit: i16, hits: u8) -> Intent {
    Intent {
        hit,
        hits,
        ..rest(name)
    }
}
const fn brace(name: &'static str, block: i16) -> Intent {
    rest(name).with_block(block)
}
const fn vex(name: &'static str, pressure: u8) -> Intent {
    rest(name).with_pressure(pressure)
}

/// How an enemy chooses its next action.
#[derive(Clone, Copy, Debug)]
pub(super) enum Mind {
    /// The list, over and over.
    Cycle(&'static [Intent]),
    /// The first list until it has lost half its HP, then the second.
    Turns(&'static [Intent], &'static [Intent]),
    /// One attack that grows each turn: from, by, at most.
    Grows(&'static str, i16, i16, i16),
    /// Answers the player's last turn.
    Mirrors,
    /// A friend's character: the fight itself plays its turn (`rules.rs`).
    Rival,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Rank {
    Common,
    Elite,
    Guardian,
    /// A friend's character, played by the game.
    Echo,
    /// The shape the first lesson is practised on.
    Shade,
}

/// A kind of enemy.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sort {
    pub id: &'static str,
    pub name: &'static str,
    pub rank: Rank,
    pub hp: i16,
    pub about: &'static str,
    pub mind: Mind,
}

pub(super) const ECHO: usize = 0;
pub(super) const MOTH: usize = 1;
pub(super) const HOUND: usize = 2;
pub(super) const KNIGHT: usize = 3;
pub(super) const DOUBT: usize = 4;
pub(super) const WISP: usize = 5;
pub(super) const SENTINEL: usize = 6;
pub(super) const TWIN: usize = 7;
pub(super) const RAM: usize = 8;
pub(super) const MASK: usize = 9;
pub(super) const SHADE: usize = 10;
/// A friend's character in a duel.
pub(super) const RIVAL: usize = 11;
// Appended kinds keep every enemy index in an existing saved fight intact.
pub(super) const WARDEN: usize = 12;
pub(super) const CINDER_MOTH: usize = 13;
pub(super) const BELLKEEPER: usize = 14;
pub(super) const TIDEBOUND: usize = 15;
// Realm expansion is append-only: saved combat references remain stable.
pub(super) const COIN_SCARAB: usize = 16;
pub(super) const OATHBOUND: usize = 17;
pub(super) const GILDED_HAND: usize = 18;
pub(super) const VAULT_TREASURER: usize = 19;
pub(super) const SCALES_OF_WORTH: usize = 20;
pub(super) const WHISPER_FLOCK: usize = 21;
pub(super) const INK_SCRIBE: usize = 22;
pub(super) const WIND_KNOT: usize = 23;
pub(super) const WORD_EATER: usize = 24;
pub(super) const UNSPOKEN_NAME: usize = 25;
pub(super) const VAULT_COMMON: [usize; 3] = [COIN_SCARAB, OATHBOUND, GILDED_HAND];
pub(super) const WHISPER_COMMON: [usize; 3] = [WHISPER_FLOCK, INK_SCRIBE, WIND_KNOT];

pub(super) const COMMON: [usize; 6] = [ECHO, MOTH, HOUND, KNIGHT, DOUBT, WISP];
pub(super) const ELITES: [usize; 2] = [SENTINEL, TWIN];
pub(super) const GUARDIANS: [usize; 2] = [RAM, MASK];
pub(super) const COMMON_EXTENDED: [usize; 8] =
    [ECHO, MOTH, HOUND, KNIGHT, DOUBT, WISP, WARDEN, CINDER_MOTH];
pub(super) const GUARDIANS_EXTENDED: [usize; 4] = [RAM, MASK, BELLKEEPER, TIDEBOUND];

/// What the Mirror Twin answers a turn with: a Signature, two Strikes, a turn
/// with Guard or Ground in it, anything else.
const TWIN_ANSWERS: [Intent; 4] = [
    hit("Borrowed power", 6).with_pressure(1),
    hits("Mirrored blows", 5, 2),
    hit("Mirrored guard", 5).with_block(8),
    hit("Stare", 7),
];

pub(super) static SORTS: [Sort; 26] = [
    Sort {
        id: "echo",
        name: "Hollow Echo",
        rank: Rank::Common,
        hp: 34,
        about: "A shape that repeats what it last saw. It hits, hits twice, then hides.",
        mind: Mind::Cycle(&[
            hit("Swipe", 7),
            hits("Double swipe", 4, 2),
            brace("Hide", 6),
            hit("Lunge", 9),
        ]),
    },
    Sort {
        id: "moth",
        name: "The Cup Dreamer",
        rank: Rank::Common,
        hp: 30,
        about: "Its dreams settle on you as Pressure. Ground them off before they add up.",
        mind: Mind::Cycle(&[
            hit("Daydream", 3).with_pressure(1),
            hit("Spilled cup", 8),
            vex("Deep dream", 1),
            hit("Thrown cup", 7),
        ]),
    },
    Sort {
        id: "hound",
        name: "Pierced Heart",
        rank: Rank::Common,
        hp: 36,
        about: "Three blades stand in it, and it stabs three times a turn. Small hits, so Block soaks them well.",
        mind: Mind::Cycle(&[
            hits("Stabs", 3, 3),
            hits("Stabs", 3, 3),
            brace("Heartache", 5).with_weak(),
            hits("Three blades", 4, 3),
        ]),
    },
    Sort {
        id: "knight",
        name: "Glass Knight",
        rank: Rank::Common,
        hp: 32,
        about: "It raises its shield, then strikes hard. Hit while the shield is down.",
        mind: Mind::Cycle(&[brace("Raise shield", 9), hit("Shatter", 14), hit("Cut", 6)]),
    },
    Sort {
        id: "doubt",
        name: "The Doubt",
        rank: Rank::Common,
        hp: 34,
        about: "It leaves you Weak, so your next attack lands softer.",
        mind: Mind::Cycle(&[
            hit("Whisper", 4).with_weak(),
            hit("Grip", 9),
            hit("Second guess", 5).with_pressure(1),
        ]),
    },
    Sort {
        id: "wisp",
        name: "Ember Page",
        rank: Rank::Common,
        hp: 26,
        about: "Frail, and hotter every turn. End it early.",
        mind: Mind::Grows("Flare", 4, 2, 12),
    },
    Sort {
        id: "sentinel",
        name: "Stone Sentinel",
        rank: Rank::Elite,
        hp: 54,
        about: "Slow and heavy. It braces, slams, crushes, then has to rest.",
        mind: Mind::Cycle(&[
            brace("Brace", 10),
            hit("Slam", 11),
            hit("Crush", 16),
            rest("Recover"),
        ]),
    },
    Sort {
        id: "twin",
        name: "Mirror Twin",
        rank: Rank::Elite,
        hp: 48,
        about: "It answers your last turn. Two Strikes come back as two blows, a guarded turn as a guard.",
        mind: Mind::Mirrors,
    },
    Sort {
        id: "ram",
        name: "The Rider of the Gate",
        rank: Rank::Guardian,
        hp: 66,
        about: "Keeper of the first gate. The horse paws the ground before it charges, so the charge can be met.",
        mind: Mind::Turns(
            &[
                brace("Paws the ground", 6),
                hit("Charge", 15),
                hit("Staff blow", 8),
                vex("War cry", 1).with_weak(),
            ],
            &[
                hits("Trample", 6, 2),
                brace("Paws the ground", 6).with_pressure(1),
                hit("Charge", 17),
            ],
        ),
    },
    Sort {
        id: "mask",
        name: "The Mask You Wore",
        rank: Rank::Guardian,
        hp: 62,
        about: "It shows pride first. Hurt enough, it turns to fear, and fear presses on you.",
        mind: Mind::Turns(
            &[hit("Sneer", 9), brace("Parade", 10), hits("Lash", 5, 2)],
            &[vex("Dread", 2), hits("Flail", 4, 3), hit("Fall inward", 14)],
        ),
    },
    Sort {
        id: "shade",
        name: "Practice Shade",
        rank: Rank::Shade,
        hp: 44,
        about: "A shape to practise on. It cannot end your adventure.",
        mind: Mind::Cycle(&[
            hit("Tap, and training Pressure", 4).with_pressure(2),
            hit("Tap", 5),
            brace("Hide", 4),
            hit("Tap", 4),
        ]),
    },
    Sort {
        id: "rival",
        name: "Rival",
        rank: Rank::Echo,
        hp: 40,
        about: "Your friend's character. It plays its three strongest turns, over and over, by the same rules as you.",
        mind: Mind::Rival,
    },
    Sort {
        id: "warden",
        name: "The Lock Warden",
        rank: Rank::Common,
        hp: 34,
        about: "It locks its gate, strikes, then orders you back. Its lock falls before it rests, leaving an opening to prepare a burst.",
        mind: Mind::Cycle(&[
            brace("Lock the gate", 8),
            hit("Key strike", 10),
            vex("Stand back", 1).with_weak(),
            rest("Reset the lock"),
        ]),
    },
    Sort {
        id: "cinder-moth",
        name: "Cinder Moth",
        rank: Rank::Common,
        hp: 28,
        about: "Two sparks, one hot flare, then ash. Ground the flare's Pressure during its quiet turn, or take the opening to attack.",
        mind: Mind::Cycle(&[
            hits("Two sparks", 3, 2),
            hit("Bright flare", 10).with_pressure(1),
            rest("Ash settles"),
        ]),
    },
    Sort {
        id: "bellkeeper",
        name: "The Bellkeeper",
        rank: Rank::Guardian,
        hp: 68,
        about: "The bell brings Pressure before its blows. Below half HP its last peal brings 2 Pressure, followed by one heavy strike and a quiet turn to recover.",
        mind: Mind::Turns(
            &[
                hit("First toll", 6).with_pressure(1),
                brace("Raise the bell", 8),
                hits("Resonance", 6, 2),
                rest("Fading note"),
            ],
            &[
                hit("Final peal", 4).with_pressure(2),
                hit("Clapper", 16),
                rest("Echo fades"),
            ],
        ),
    },
    Sort {
        id: "tidebound",
        name: "The Tidebound Gate",
        rank: Rank::Guardian,
        hp: 64,
        about: "It gathers a shield, strikes twice, then crests in one heavy blow. Low tide leaves it open. Below half HP the rising tide also brings Pressure and Weak.",
        mind: Mind::Turns(
            &[
                brace("Gather the tide", 8),
                hits("Rising tide", 4, 2),
                hit("Wave crest", 14),
                rest("Low tide"),
            ],
            &[
                brace("Gather the tide", 6).with_pressure(1),
                hits("Undertow", 5, 2).with_weak(),
                hit("Wave crest", 15),
                rest("Low tide"),
            ],
        ),
    },
    Sort {
        id: "coin-scarab",
        name: "Coin Scarab",
        rank: Rank::Common,
        hp: 32,
        about: "It gathers a shell of coins, spills three sharp pieces, then rolls onto its exposed back.",
        mind: Mind::Cycle(&[
            brace("Gather coins", 9),
            hits("Coin shower", 3, 3),
            rest("Exposed underside"),
            hit("Bronze mandible", 10),
        ]),
    },
    Sort {
        id: "oathbound",
        name: "Oathbound Custodian",
        rank: Rank::Common,
        hp: 38,
        about: "Its oath adds Pressure before a heavy collection. The collection leaves it resting for one full turn.",
        mind: Mind::Cycle(&[
            vex("Name the debt", 1).with_block(4),
            hit("Collect the oath", 13),
            rest("The debt settles"),
        ]),
    },
    Sort {
        id: "gilded-hand",
        name: "Gilded Hand",
        rank: Rank::Common,
        hp: 33,
        about: "It grasps and leaves Weak, shields its palm, then opens with two blows. An open palm has no shield.",
        mind: Mind::Cycle(&[
            hit("Possess", 4).with_weak(),
            brace("Close the fist", 7),
            hits("Open the palm", 5, 2),
            rest("Release"),
        ]),
    },
    Sort {
        id: "vault-treasurer",
        name: "The Vault Treasurer",
        rank: Rank::Elite,
        hp: 52,
        about: "It accounts for every coin behind a shield. Below half HP the vault opens: three loose coins, a heavy payment, then an empty ledger.",
        mind: Mind::Turns(
            &[
                brace("Balance the ledger", 10),
                hit("Due payment", 12),
                rest("Audit"),
            ],
            &[
                hits("Loose coins", 4, 3),
                hit("Final payment", 14),
                rest("Empty ledger"),
            ],
        ),
    },
    Sort {
        id: "scales-of-worth",
        name: "The Scales of Worth",
        rank: Rank::Guardian,
        hp: 72,
        about: "Gold weighs on one pan, breath on the other. Below half HP the scales tip: a double levy, a heavy verdict, then one unguarded turn at equilibrium.",
        mind: Mind::Turns(
            &[
                brace("Weigh the gold", 10),
                hit("Weight of wanting", 12).with_pressure(1),
                rest("Even balance"),
            ],
            &[
                hits("Double levy", 5, 2).with_weak(),
                hit("The verdict", 16),
                rest("Equilibrium"),
            ],
        ),
    },
    Sort {
        id: "whisper-flock",
        name: "Whisper Flock",
        rank: Rank::Common,
        hp: 30,
        about: "Three little voices become one loud rumor. They leave Pressure, then scatter for a quiet turn.",
        mind: Mind::Cycle(&[
            hits("Three voices", 3, 3),
            hit("The rumor", 7).with_pressure(1),
            rest("Scattered voices"),
        ]),
    },
    Sort {
        id: "ink-scribe",
        name: "Ink Scribe",
        rank: Rank::Common,
        hp: 34,
        about: "Its unfinished sentence leaves you Weak. It writes one sharp word, then pauses to refill the pen.",
        mind: Mind::Cycle(&[
            vex("Unfinished sentence", 1).with_weak(),
            hit("Sharp word", 12),
            brace("Ink dries", 5),
            rest("Refill the pen"),
        ]),
    },
    Sort {
        id: "wind-knot",
        name: "Wind Knot",
        rank: Rank::Common,
        hp: 32,
        about: "The air coils into a shield, lashes twice, then loses its shape. Every third turn is a lull.",
        mind: Mind::Cycle(&[
            brace("Coiling air", 8),
            hits("Crosswind", 5, 2),
            rest("The lull"),
        ]),
    },
    Sort {
        id: "word-eater",
        name: "The Word Eater",
        rank: Rank::Elite,
        hp: 50,
        about: "It swallows a sentence before biting. Below half HP it spits three syllables, chokes on a name, then falls silent.",
        mind: Mind::Turns(
            &[
                vex("Swallow a sentence", 1).with_block(6),
                hit("Bite the meaning", 13),
                rest("Unwritten pause"),
            ],
            &[
                hits("Spit syllables", 4, 3),
                hit("Choke on a name", 8).with_pressure(1),
                rest("Silence"),
            ],
        ),
    },
    Sort {
        id: "unspoken-name",
        name: "The Unspoken Name",
        rank: Rank::Guardian,
        hp: 70,
        about: "A question becomes a blade. Below half HP the name splits into three voices, a final word, then a long silence with no attack or shield.",
        mind: Mind::Turns(
            &[
                vex("The question", 1).with_weak(),
                hit("A word made blade", 14),
                brace("Keep the secret", 7),
                rest("Held breath"),
            ],
            &[
                hits("Three names", 4, 3).with_pressure(1),
                hit("The final word", 16),
                rest("Long silence"),
            ],
        ),
    },
];

/// An enemy in a fight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Foe {
    pub sort: usize,
    pub hp: i16,
    pub max_hp: i16,
    pub block: i16,
    /// Its next attack lands 2 softer.
    pub weak: bool,
    /// Where it is in its list.
    pub step: u8,
    /// Whether a guardian has changed to its second list.
    pub turned: bool,
    /// What every attack of it deals on top, from the chapter.
    pub lift: i16,
    #[serde(default)]
    pub recording: bool,
    #[serde(default)]
    pub recorded: Option<Card>,
    #[serde(default)]
    pub reflection: bool,
    #[serde(default)]
    pub interrupted: bool,
    #[serde(default)]
    pub reflecting: bool,
    /// (guardian id, second phase) for an earlier encounter's first intent.
    #[serde(default)]
    pub omen: Option<(u8, bool)>,
}

impl Foe {
    /// The enemy with its HP scaled to a share in hundredths.
    pub(super) fn new(sort: usize, share: i16, lift: i16) -> Self {
        let hp = (SORTS[sort].hp * share + 50) / 100;
        Self {
            sort,
            hp,
            max_hp: hp,
            block: 0,
            weak: false,
            step: 0,
            turned: false,
            recording: false,
            recorded: None,
            reflection: false,
            interrupted: false,
            reflecting: false,
            omen: None,
            lift,
        }
    }
    /// Only the first reply can be copied. An earned reflection or Guard
    /// keeps the incoming hit (to trigger Counter). A different family cancels it.
    pub(super) fn answer_mirror(&mut self, card: Card) -> i16 {
        if self.step != 0 || self.recording || self.interrupted || self.reflecting {
            return 0;
        }
        let Some(copy) = self.recorded else {
            return 0;
        };
        if self.reflection || card == Card::Guard {
            self.reflection = false;
            self.reflecting = true;
            5
        } else {
            self.interrupted = copy != card;
            0
        }
    }

    pub(super) fn sort(&self) -> &'static Sort {
        &SORTS[self.sort]
    }
    /// What it does next. `last` is the player's turn before the one being
    /// played, as a count of Strikes, whether it guarded or grounded, and
    /// whether it used the Signature: all of it already on the table when the
    /// intent is shown.
    pub(super) fn intent(&self, strikes: usize, covered: bool, signed: bool) -> Intent {
        if self.step == 0 && !self.turned && !self.recording {
            if let Some((guardian, second)) = self.omen
                && let Some(Sort {
                    mind: Mind::Turns(first, last),
                    ..
                }) = SORTS.get(usize::from(guardian))
                && let Some(intent) = (if second { last } else { first }).first()
            {
                let mut echo = *intent;
                echo.hit = (echo.hit * 2 + 1) / 3;
                echo.block = (echo.block * 2 + 1) / 3;
                return echo;
            }
            if self.interrupted {
                return rest("Broken reflection");
            }
            if let Some(copy) = self.recorded {
                return match copy {
                    Card::Strike => hits("Echo of Attack", 4, 2),
                    Card::Guard => hit("Echo of Shield", 5).with_block(5),
                    Card::Ground => hit("Echo of Steady", 5).with_pressure(1),
                    Card::Signature => hit("Echo of Special", 10),
                };
            }
        }
        let at = |list: &'static [Intent]| list[usize::from(self.step) % list.len().max(1)];
        match self.sort().mind {
            Mind::Cycle(list) => at(list),
            Mind::Turns(first, second) => at(if self.turned { second } else { first }),
            Mind::Grows(name, from, by, most) => {
                hit(name, (from + by * i16::from(self.step)).min(most))
            }
            Mind::Rival => rest("Plays its plan"),
            Mind::Mirrors => {
                TWIN_ANSWERS[if signed {
                    0
                } else if strikes >= 2 {
                    1
                } else if covered {
                    2
                } else {
                    3
                }]
            }
        }
    }
    /// Moves on to its next action, and a guardian to its second list once it
    /// has lost half its HP. Called after it has acted, never while the
    /// player is choosing, so the intent on show stays the one that happens.
    pub(super) fn advance(&mut self) {
        if !self.recording {
            self.recorded = None;
            self.interrupted = false;
            self.reflecting = false;
            self.reflection = false;
        }
        if matches!(self.sort().mind, Mind::Turns(..)) && !self.turned && self.hp * 2 <= self.max_hp
        {
            self.turned = true;
            self.step = 0;
        } else {
            self.step = self.step.wrapping_add(1) % 240;
        }
    }
}
