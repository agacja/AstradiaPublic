//! The twenty-two characters: who each one is and what its cards say. The
//! numbers in these sentences are the ones `rules.rs` plays by, and the tests
//! beside the rules hold the two together.
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Avatar {
    /// Never changes: what an account's row and the app's pictures go by.
    pub id: &'static str,
    pub numeral: &'static str,
    pub name: &'static str,
    /// What the card stands for, and its shadow.
    pub theme: &'static str,
    pub passive: &'static str,
    pub passive_text: &'static str,
    pub signature: &'static str,
    pub signature_text: &'static str,
    pub shadow_text: &'static str,
    /// The three turns it plays in a duel, over and over: of the thousand
    /// there are, the one the fewest challengers beat.
    #[serde(skip)]
    pub plan: [u8; 3],
    /// Its HP in a duel. The characters were made for the road, where a hard
    /// hitter pays for it in Block. Face to face that is no cost at all, so
    /// each is weighed here until all twenty-two are an even match.
    #[serde(skip)]
    pub duel_hp: i16,
    /// Its HP when it is the one who challenges, weighed the same way: the
    /// challenger sees each turn coming, so it stands with less.
    #[serde(skip)]
    pub challenge_hp: i16,
    /// The scene a player reads at mastery level 9.
    #[serde(skip)]
    pub scene: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn avatar(
    id: &'static str,
    numeral: &'static str,
    name: &'static str,
    theme: &'static str,
    passive: (&'static str, &'static str),
    signature: (&'static str, &'static str),
    shadow_text: &'static str,
    plan: [u8; 3],
    duel_hp: i16,
    challenge_hp: i16,
    scene: &'static str,
) -> Avatar {
    Avatar {
        id,
        numeral,
        name,
        theme,
        passive: passive.0,
        passive_text: passive.1,
        signature: signature.0,
        signature_text: signature.1,
        shadow_text,
        plan,
        duel_hp,
        challenge_hp,
        scene,
    }
}

pub(super) static AVATARS: [Avatar; 22] = [
    avatar(
        "fool",
        "0",
        "The Fool",
        "Possibility and improvisation. Its shadow is recklessness.",
        (
            "Fresh Start",
            "Your first Strike, Guard or Ground of each fight gives 2 more Block.",
        ),
        ("Leap", "Deal 10 damage and gain 2 Block."),
        "Leap again right after a Leap turn and you take 1 Pressure.",
        [9, 0, 0],
        56,
        42,
        "At the cliff's edge the Fool looks back once. The road behind is every step already taken. The Fool laughs, and steps anyway.",
    ),
    avatar(
        "magician",
        "I",
        "The Magician",
        "Skill and making things real. Its shadow is overreach.",
        (
            "Combination",
            "A Strike right after a Guard or a Ground deals 2 more. It counts across turns.",
        ),
        (
            "Manifest",
            "Deal 8 damage and gain 4 Block. Right after a Ground it deals 2 more.",
        ),
        "Manifest after a turn with no Guard and no Ground, or on your first turn, and you take 1 Pressure.",
        [2, 3, 9],
        60,
        36,
        "Four tools lie on the table: cup, coin, sword and wand. The Magician has stopped asking which is the strongest. The answer was always the order.",
    ),
    avatar(
        "high-priestess",
        "II",
        "The High Priestess",
        "Intuition and inner knowledge. Its shadow is withholding.",
        (
            "Attunement",
            "Your first Ground each round gives Prepared 2.",
        ),
        (
            "Unveil",
            "Deal 10 damage, leave the enemy Weak and remove 1 Pressure.",
        ),
        "Unveil with no Pressure and no Prepared and you take 1 Pressure.",
        [9, 9, 9],
        56,
        44,
        "Between the two pillars the veil moves, though there is no wind. The Priestess does not lift it. She has learned what it covers by sitting still.",
    ),
    avatar(
        "empress",
        "III",
        "The Empress",
        "Nurture and growth. Its shadow is overgrowth.",
        (
            "Growth",
            "At the start of your second and fourth turn you heal 1 HP.",
        ),
        ("Bloom", "Heal 4 HP, gain 6 Block and Prepared 2."),
        "Bloom again right after a Bloom turn and you take 1 Pressure.",
        [0, 0, 0],
        68,
        38,
        "The field the Empress planted needs no tending today. She walks it anyway, and where she walks, the wheat leans toward her.",
    ),
    avatar(
        "emperor",
        "IV",
        "The Emperor",
        "Structure and protection. Its shadow is rigidity.",
        (
            "Structure",
            "Your first Guard each round gives 1 more Block.",
        ),
        (
            "Bastion",
            "Gain 8 Block. The enemy's next attack this round takes 4 damage back.",
        ),
        "Bastion again right after a Bastion turn and you take 1 Pressure.",
        [0, 0, 0],
        68,
        34,
        "The Emperor's throne is stone, and cold in the morning. He sits in it first, before anyone else is awake, so that the others find it warm.",
    ),
    avatar(
        "hierophant",
        "V",
        "The Hierophant",
        "Practice and tradition. Its shadow is dogma.",
        (
            "Ritual",
            "Guard, then Strike in the same turn, and you gain 2 more Block.",
        ),
        ("Consecrate", "Deal 4 damage, gain 4 Block and Prepared 4."),
        "Consecrate after a turn with no Guard, or on your first turn, and you take 1 Pressure.",
        [9, 0, 0],
        68,
        40,
        "The same words, said the same way, for a thousand mornings. On this one the Hierophant hears them as if for the first time.",
    ),
    avatar(
        "lovers",
        "VI",
        "The Lovers",
        "Connection and harmony. Its shadow is imbalance.",
        (
            "Harmony",
            "End a turn that held a Strike and a Guard or Ground, and you gain 1 more Block.",
        ),
        ("Union", "Deal 6 damage and gain 6 Block."),
        "End two turns in a row made of Strikes alone and you take 1 Pressure.",
        [9, 1, 1],
        76,
        38,
        "Two hands, held. Neither leads. The Lovers have found that the road is the same length either way, and shorter together.",
    ),
    avatar(
        "chariot",
        "VII",
        "The Chariot",
        "Direction and momentum. Its shadow is overextension.",
        ("Momentum", "The second Strike of a turn deals 3 more."),
        (
            "Drive",
            "Deal 12 damage. After a turn of two Strikes it deals 2 more.",
        ),
        "Drive after a turn of attacks alone and you take 1 Pressure.",
        [9, 0, 0],
        38,
        38,
        "One horse pulls left and one pulls right. The Chariot's driver holds no reins. He looks where he means to go, and both horses follow.",
    ),
    avatar(
        "strength",
        "VIII",
        "Strength",
        "Courage and restraint. Its shadow is pressure never let out.",
        (
            "Restraint",
            "Block an enemy attack whole and you gain Prepared 2.",
        ),
        ("Gentle Force", "Deal 6 damage and gain 6 Block."),
        "Gentle Force at 2 Pressure or more and you take 1 Pressure.",
        [0, 0, 0],
        68,
        32,
        "The lion could close its jaws. Strength's hand rests there all the same, light as a hand on a sleeping child.",
    ),
    avatar(
        "hermit",
        "IX",
        "The Hermit",
        "Insight and preparation. Its shadow is acting before thinking.",
        (
            "Preparation",
            "End a turn that held a Ground and no Strike, and you gain Prepared 3.",
        ),
        (
            "Lantern",
            "Deal 10 damage. It spends your Prepared and adds it.",
        ),
        "Lantern with no Prepared and you take 1 Pressure.",
        [9, 0, 0],
        60,
        44,
        "The Hermit's lantern lights four steps of the path and no more. He has walked the whole mountain that way, four steps at a time.",
    ),
    avatar(
        "wheel",
        "X",
        "Wheel of Fortune",
        "Cycles and adapting. Its shadow is fighting the turn.",
        (
            "Rhythm",
            "Your turns go Dawn, Zenith, Dusk. At Dawn your first Strike deals 1 more. At Zenith your first Guard gives 1 more Block. At Dusk your first Ground removes 1 more Pressure.",
        ),
        (
            "Turn the Wheel",
            "At Dawn deal 12 damage. At Zenith deal 8 and gain 4 Block. At Dusk deal 6 and gain 6 Block.",
        ),
        "Turn the Wheel at Dawn right after a Signature turn and you take 1 Pressure.",
        [9, 0, 0],
        50,
        38,
        "What rises on the Wheel comes down, and what is down is already rising. The one at the centre does not move at all.",
    ),
    avatar(
        "justice",
        "XI",
        "Justice",
        "Accountability and proportion. Its shadow is striking back without cause.",
        (
            "Accountability",
            "After an enemy turn that cost you HP you gain Prepared 1.",
        ),
        (
            "Reckoning",
            "Deal 8 damage, plus the HP the enemy's last turn cost you, up to 4 more.",
        ),
        "Reckoning when the enemy's last turn threw no damage at you, or on your first turn, and you take 1 Pressure.",
        [9, 9, 0],
        64,
        40,
        "The scales come level. Justice lowers the sword, because the weight was never in the blade.",
    ),
    avatar(
        "hanged-man",
        "XII",
        "The Hanged Man",
        "A new view and patient sacrifice. Its shadow is standing still.",
        (
            "Perspective",
            "Your first Ground of each fight gives Prepared 4.",
        ),
        ("Suspension", "Gain 8 Block and Prepared 4."),
        "Suspension while you already hold Prepared and you take 1 Pressure.",
        [0, 0, 0],
        68,
        44,
        "Upside down, the Hanged Man sees the roots of the tree as its crown. He is in no hurry to be let down.",
    ),
    avatar(
        "death",
        "XIII",
        "Death",
        "Change and renewal. Its shadow is change with no purpose.",
        (
            "Renewal",
            "When your Ground removes Pressure you heal 1 HP.",
        ),
        (
            "Transform",
            "Deal 10 damage. Remove up to 2 Pressure and deal 2 more for each one removed.",
        ),
        "Transform at no Pressure and you take 1 Pressure.",
        [9, 0, 0],
        54,
        54,
        "The white rose on Death's banner opens where the old field was cleared. Nothing was taken that the ground did not need back.",
    ),
    avatar(
        "temperance",
        "XIV",
        "Temperance",
        "Blending and moderation. Its shadow is watering down.",
        (
            "Equilibrium",
            "End a turn that held a Strike and a Ground, and you heal 1 HP.",
        ),
        (
            "Blend",
            "Deal 8 damage, gain 4 Block and remove 1 Pressure.",
        ),
        "Blend at no Pressure right after a Blend turn and you take 1 Pressure.",
        [0, 9, 3],
        72,
        40,
        "Water goes from one cup to the other and none is spilled. Temperance pours it back again, and it is not the same water.",
    ),
    avatar(
        "devil",
        "XV",
        "The Devil",
        "Desire and risk under control. Its shadow is being bound to the bargain.",
        (
            "Desire",
            "At 1 or 2 Pressure your first Strike each round deals 1 more.",
        ),
        ("Bargain", "Deal 14 damage."),
        "Every Bargain gives you 1 Pressure.",
        [9, 0, 0],
        40,
        34,
        "The chains around the two figures are loose enough to lift off. The Devil has never hidden that. It is the whole of the bargain.",
    ),
    avatar(
        "tower",
        "XVI",
        "The Tower",
        "Breaking free. Its shadow is instability.",
        (
            "Liberation",
            "Break all of an enemy's Block with one card and you gain 2 Block.",
        ),
        (
            "Collapse",
            "If the enemy holds Block, remove up to 6 of it, then deal 8 damage. If it holds none, deal 12.",
        ),
        "Collapse again right after a Collapse turn and you take 1 Pressure.",
        [9, 0, 9],
        42,
        40,
        "Lightning takes the crown off the Tower. For the first time the people inside it can see the sky.",
    ),
    avatar(
        "star",
        "XVII",
        "The Star",
        "Hope and recovery. Its shadow is healing while the danger stays.",
        (
            "Hope",
            "Your first Ground after an enemy turn that cost you HP gives 2 more Block.",
        ),
        ("Renew", "Deal 8 damage and heal 3 HP."),
        "Renew above three quarters of your HP and you take 1 Pressure.",
        [0, 0, 9],
        64,
        44,
        "One jug to the pool and one to the land. The Star kneels between them and pours out both, sure there will be more.",
    ),
    avatar(
        "moon",
        "XVIII",
        "The Moon",
        "Adapting and seeing through illusion. Its shadow is the wrong answer.",
        (
            "Adaptation",
            "When the enemy's intent is a different kind than last round, your first Guard gives 2 more Block.",
        ),
        ("Veil", "Deal 8 damage and gain 4 Block."),
        "Veil against an intent with no attack in it and you take 1 Pressure.",
        [9, 9, 0],
        68,
        40,
        "The path runs between two towers under a moon that changes its face. The Moon's traveller has stopped trusting the light, and started trusting the path.",
    ),
    avatar(
        "sun",
        "XIX",
        "The Sun",
        "Vitality and clarity. Its shadow is overconfidence.",
        ("Vitality", "Your first Strike of each fight deals 2 more."),
        ("Radiance", "Deal 12 damage and remove 1 Pressure."),
        "Radiance at 2 Pressure or more and you take 1 Pressure after it.",
        [9, 0, 0],
        48,
        42,
        "The child on the white horse carries no weapon and wears no armour. Under the Sun there is nothing to hide from.",
    ),
    avatar(
        "judgement",
        "XX",
        "Judgement",
        "Awakening and learning. Its shadow is wanting a new start without the lesson.",
        (
            "Learning",
            "Your first Ground each round that removes Pressure gives Prepared 2.",
        ),
        (
            "Awaken",
            "Deal 10 damage and remove 1 Pressure. If it removed one, deal 2 more.",
        ),
        "Awaken with no Pressure and no Prepared and you take 1 Pressure.",
        [9, 0, 0],
        54,
        54,
        "The trumpet sounds, and what rises is not who lay down. Judgement keeps the lesson and lets the rest go.",
    ),
    avatar(
        "world",
        "XXI",
        "The World",
        "Completion and wholeness. Its shadow is finishing too soon.",
        (
            "Integration",
            "Play a Strike, a Guard and a Ground since your last Signature and you gain Prepared 2, once each time round.",
        ),
        (
            "Completion",
            "With the three played, deal 10 damage and gain 4 Block. Without them, deal 6 and gain 4 Block.",
        ),
        "Completion before the three are played and you take 1 Pressure.",
        [1, 3, 9],
        60,
        44,
        "The dancer in the wreath has come all the way round. She does not stop. The end of the circle is where it is widest.",
    ),
];

pub(super) fn of(avatar: u8) -> &'static Avatar {
    &AVATARS[usize::from(avatar) % AVATARS.len()]
}
