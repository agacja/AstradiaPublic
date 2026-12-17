//! What it means for a card to lie in a place: for each kind of place, and for
//! a card that is kind, open or hard, the mark the page shows and the sentence
//! that reads the one by the other.
use super::{deck::Tone, spreads::Role};

/// How a page marks a card: gold for what flows, rose for what is tested, and
/// nothing for what is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Flow,
    Test,
    Rest,
}

/// A mark, its words, and the sentence that reads the card in its place.
pub type Say = (Mark, &'static str, &'static str);

use Mark::{Flow, Rest, Test};

/// For each kind of place: a light card, a mixed one and a heavy one.
#[rustfmt::skip]
fn table(role: Role) -> [Say; 3] {
    match role {
        Role::Heart => [
            (Flow, "A good place to stand", "At the heart of the matter this is a good sign. Whatever else comes up, you are starting from somewhere sound."),
            (Rest, "Still open", "At the heart of the matter this says that nothing is settled yet. It can go more than one way, and you have a say in it."),
            (Test, "A hard place", "At the heart of the matter this is a hard card. It says that the difficulty is real and not imagined, and the other cards show what you can do with it."),
        ],
        Role::Challenge => [
            (Rest, "A mild challenge", "A friendly card in the place of the challenge usually means a good thing overdone, or a help you do not trust enough to use. This is easier to move than it feels."),
            (Test, "A challenge", "The challenge here has two sides. Part of it blocks you and part of it is trying to teach you something, so look at both before you push."),
            (Test, "A hard challenge", "This is the main difficulty, and the card does not soften it. It helps to call it by its name, because the rest of the reading turns on how you meet it."),
        ],
        Role::Aim => [
            (Flow, "Worth reaching for", "As your aim this is worth having, and the card says it can be reached from where you are."),
            (Rest, "Within reach, with work", "As your aim this is possible, though it asks for more patience or clearer thinking than it has had so far."),
            (Test, "Not what you pictured", "A hard card in this place often means that the best result is not the one you picture. What helps you most may be an honest ending or a change of plan."),
        ],
        Role::Root => [
            (Flow, "A sound root", "What this grew out of is healthy. When you are unsure, go back to what was good at the beginning."),
            (Rest, "A mixed root", "The root of this is not simple. Some of it feeds you and some of it holds you back, and it is worth knowing which is which."),
            (Test, "A sore root", "This grew out of something painful. It explains a good deal of how you react now, and it deserves some kindness."),
        ],
        Role::Passing => [
            (Rest, "A good time, passing", "This is on its way out. Take the good of it with you rather than trying to keep it."),
            (Rest, "Fading now", "This influence is fading. What you learned from it stays, and the rest can go."),
            (Flow, "The hard part is passing", "The good news is the place it lies in: this is passing. You may still feel it, but it has less and less say."),
        ],
        Role::Coming => [
            (Flow, "Good news coming", "In the time ahead this works in your favour. Be ready to use it."),
            (Rest, "An open door", "What is coming depends on how you meet it. Treat it as a question you are going to be asked."),
            (Test, "Be prepared", "This is a harder stretch, and it is useful to know about it early. You can prepare, and it is not the end of the story."),
        ],
        Role::You => [
            (Flow, "You at your best", "This is how you are in the matter right now, and it serves you. Keep to it."),
            (Rest, "You, in between", "This is how you are in the matter right now. Part of it helps and part of it gets in the way, and you can choose which part you feed."),
            (Test, "Hard on yourself", "This is how the matter has you right now. It is a state and not who you are, and naming it already loosens it."),
        ],
        Role::Around => [
            (Flow, "Support around you", "What surrounds you is on your side. Let yourself be helped."),
            (Rest, "Mixed company", "What surrounds you pulls in more than one direction. Be choosy about whose voice you follow."),
            (Test, "Pressure around you", "The pressure comes from outside as much as from you. Look at what you can change around you, and at what you can only step away from."),
        ],
        // Read by which way up it lies, not by its tone: see `reading::here`.
        Role::HopesFears => [
            (Rest, "Hopes and fears", ""),
            (Rest, "Hopes and fears", ""),
            (Rest, "Hopes and fears", ""),
        ],
        Role::Outcome => [
            (Flow, "A good outcome", "As things are going this is where it leads, and it is good. Keep on, and do not talk yourself out of it."),
            (Rest, "An open outcome", "As things are going the end is open. It follows what you do with the advice in the other cards."),
            (Test, "A warning", "As things are going it leads somewhere hard. An outcome card is a direction and not a sentence, and it changes when you change something now."),
        ],
        Role::Past => [
            (Flow, "A good beginning", "This is where you come from in the matter, and it gave you something to build on."),
            (Rest, "A mixed beginning", "This is where you come from in the matter. It explains why you stand where you stand, for good and for ill."),
            (Test, "A hard beginning", "This is where you come from in the matter. It was not easy, and it still shapes what you expect."),
        ],
        Role::Present => [
            (Flow, "Going well", "This is how things are right now, and they are better than they may feel from inside."),
            (Rest, "In the balance", "This is how things are right now. Nothing is decided, which means that small steps count."),
            (Test, "Under strain", "This is how things are right now, and it takes something out of you. Go gently and do the next thing only."),
        ],
        Role::Hidden => [
            (Flow, "A hidden help", "You have a help here that you are not counting. Look for it, because it is already working."),
            (Rest, "A hidden influence", "Something is working in the background that you have not taken into account. It is neither good nor bad until you see it."),
            (Test, "A hidden weight", "Part of the trouble is out of sight, perhaps because it is uncomfortable to look at. Seen, it loses half its strength."),
        ],
        Role::Obstacle => [
            (Rest, "A small obstacle", "As an obstacle this is a light one. It is mostly a good thing you lean on too much, or one you are afraid to use."),
            (Test, "An obstacle", "As an obstacle this can be worked with. Look for the part of it that is on your side."),
            (Test, "A real obstacle", "As an obstacle this is the real thing. Do not try to go through it by force. Go round it, or take it apart piece by piece."),
        ],
        Role::Others => [
            (Flow, "People help", "The people involved are well disposed to you. Ask them for what you need."),
            (Rest, "People are divided", "The people involved want different things. Listen, and keep your own aim in view."),
            (Test, "People make it harder", "Someone here makes it harder, on purpose or not. You cannot change them, but you can change how much room they get."),
        ],
        Role::Advice => [
            (Flow, "An easy step", "As advice this is encouraging. Do more of what the card shows."),
            (Rest, "A careful step", "As advice this asks for judgement. Take the useful half of what the card shows and leave the rest."),
            (Test, "A brave step", "A hard card as advice does not tell you to suffer. It tells you to face what it shows instead of walking around it."),
        ],
        Role::Strength => [
            (Flow, "A clear strength", "You have this already, and it is worth more than you give it credit for. Put it in front."),
            (Flow, "A quiet strength", "It may not look like a strength at first. Used with some thought it is exactly what the situation needs."),
            (Rest, "Strength from hardship", "This strength comes out of something hard. What you have been through taught you how to handle this."),
        ],
        Role::House => [
            (Flow, "Going well", "This part of your life is in good order. You can lean on it."),
            (Rest, "In the balance", "This part of your life is moving and not settled. A little attention now goes a long way."),
            (Test, "Asks for care", "This part of your life asks for care. Start with the smallest thing that would help."),
        ],
        // The second half is chosen by the month: see `MONTHS`.
        Role::Month => [
            (Flow, "A bright month", ""),
            (Rest, "A month in the balance", ""),
            (Test, "A month to go gently", ""),
        ],
        Role::Year => [
            (Flow, "A kind year", "Over the whole year this is the tone underneath, and it is a kind one. When a month is hard, come back to it."),
            (Rest, "A year of choices", "Over the whole year this is the tone underneath. It asks something of you, and what you answer decides a good deal."),
            (Test, "A year of change", "Over the whole year this is the tone underneath. It clears things away, and what is still there afterwards is truly yours."),
        ],
        // Read by the card's element against the place's: see `reading::here`.
        Role::Element(_) | Role::Spirit => [
            (Flow, "Strong", "Trust the direction you feel. It knows more than your plans do."),
            (Rest, "Quiet", "It is not asking for a decision. Keep a little quiet in your day, and the direction will show."),
            (Test, "Strained", "Do not force a meaning. Ask what you would do if nobody were watching."),
        ],
        // Read by `CHAKRAS`.
        Role::Chakra(_) => [
            (Flow, "Open", ""),
            (Rest, "Needs care", ""),
            (Test, "Blocked", ""),
        ],
        Role::Mask => [
            (Flow, "A bright face", "This is the side you like to show. It is true, and it is not all of you."),
            (Rest, "A careful face", "This is the side you like to show. It protects you, and it takes some effort to keep up."),
            (Test, "A tired face", "Even the side you show is carrying something. People see more of it than you think."),
        ],
        Role::Shadow => [
            (Rest, "A hidden light", "What you hide here is bright and not dark. Many people put a strength away because it once got them into trouble."),
            (Test, "In the dark", "This is the part you keep out of sight. It is not bad in itself. It was only never welcome."),
            (Test, "Deep in the dark", "This is the part you find hardest to look at. Go slowly with it, and with kindness."),
        ],
        Role::Source => [
            (Rest, "Learned gently", "Something good taught you this, for example being praised for one side of you only. The other side went into hiding."),
            (Rest, "Learned along the way", "You learned to hide this because it was safer at the time. It made sense then."),
            (Test, "Learned the hard way", "A painful time taught you to hide this. You were protecting yourself, and you did well."),
        ],
        Role::Trigger => [
            (Rest, "Shows up softly", "You may notice it as something you overdo, or as irritation with people who show it freely."),
            (Test, "Shows up sideways", "It comes out sideways, in small reactions that are bigger than the moment deserves."),
            (Test, "Shows up strongly", "When it shows up it takes over. Notice the minute before, because that is where you have a choice."),
        ],
        Role::Gift => [
            (Flow, "A bright gift", "You hid this strength together with the shadow. It is yours, and you can take it back."),
            (Flow, "A useful gift", "It does not look like a gift at first. Used on purpose it becomes one."),
            (Rest, "A hard-won gift", "This gift has a price, and you have already paid it."),
        ],
        Role::Home => [
            (Flow, "An easy step", "Letting it in is easier than you expect. Begin where it is safe."),
            (Rest, "A patient step", "Let it in a little at a time, and see what it needs."),
            (Test, "A brave step", "This takes courage. If it feels too big, do not do it alone."),
        ],
        Role::For => [
            (Flow, "Speaks for it", "This argues for your question, and clearly. You can rely on it."),
            (Flow, "Speaks for it, quietly", "This argues for your question, with conditions. It helps you if you use it with care."),
            (Rest, "A stern ally", "A hard card on your side means that even the difficult part works for you. What has to go clears the way."),
        ],
        Role::Against => [
            (Rest, "A gentle objection", "This argues against, but gently. It is usually too much of a good thing that speaks against your plan."),
            (Test, "An objection", "This argues against, and it has a point. Answer it before you go on."),
            (Test, "A serious objection", "This argues against with all its weight. Do not brush it aside."),
        ],
        Role::Judge => [
            (Flow, "Decide with trust", "The judge is well disposed. Weigh the matter by what this card stands for, and decide with a light heart."),
            (Rest, "Decide with care", "The judge asks for care. Weigh both sides by what this card stands for before you decide."),
            (Test, "Decide by the truth", "The judge is strict. Decide by what is true, even when it is uncomfortable."),
        ],
        Role::Verdict => [
            (Flow, "In your favour", "The verdict goes your way, and what follows from it is good."),
            (Rest, "On conditions", "The verdict is a yes with conditions. The card against you says what they are."),
            (Test, "Not as it stands", "The verdict is not yet, or not like this. Something has to change before it can be a yes."),
        ],
        Role::Key => [
            (Rest, "The key", "Read the other four by the light of this one."),
            (Rest, "The key", "Read the other four by the light of this one."),
            (Rest, "The key", "Read the other four by the light of this one. It is a hard key, and it opens the right door."),
        ],
        Role::Stand => [
            (Flow, "On good ground", "In your work this is a good position, even if it does not feel like it every day. Build on it."),
            (Rest, "In motion", "In your work things are moving. It is a good time to choose the direction yourself."),
            (Test, "Under strain", "In your work this is a strain, and you are not imagining it. Look after your strength first."),
        ],
        Role::Leads => [
            (Flow, "A good direction", "As things are going your work leads somewhere good. Keep to this path."),
            (Rest, "An open direction", "As things are going the direction is open. The next step decides more than the plan."),
            (Test, "A warning", "As things are going this path gets harder. It is a direction and not a sentence, and the next step can change it."),
        ],
        Role::Revealed => [
            (Flow, "Good news in the light", "The Full Moon lights up something good. Let yourself see it and enjoy it."),
            (Rest, "Now you can see it", "The Full Moon lights up something you had only half noticed. Now you can see it, and decide."),
            (Test, "Hard to look at", "The Full Moon lights up something hard to look at. Seeing it is already the turning point."),
        ],
        Role::Harvest => [
            (Flow, "A good harvest", "This has grown since the New Moon, and you can be proud of it."),
            (Flow, "A small harvest", "It has grown, though it may not look like what you planted."),
            (Rest, "A hard harvest", "Even a hard time grows something. This is what it has taught you."),
        ],
        Role::Release => [
            (Rest, "Let go gently", "You do not have to give up the good in it. Let go of the part you overdo."),
            (Rest, "Ready to go", "It has done its work. You can put it down without a fight."),
            (Test, "Time to let go", "This weighs the most, and this is the moment to let it go. It does not have to happen all at once."),
        ],
        Role::Gratitude => [
            (Flow, "A blessing", "Take a moment with this one. It is easy to overlook because it is simply there."),
            (Flow, "A quiet blessing", "There is something to be thankful for here, if you look at it from the side."),
            (Rest, "A blessing in disguise", "It may take time before you can be thankful for this. It has made you stronger where you needed it."),
        ],
        Role::Unlit => [
            (Flow, "A hidden help", "Even in the shadow there is a help. You find it in the next two weeks, as the Moon wanes."),
            (Rest, "Not clear yet", "The light has not reached this yet. Leave it alone for now, and look again when the Moon is dark."),
            (Test, "Deep in shadow", "This is what you would rather not look at. You do not have to solve it now, only to know that it is there."),
        ],
        Role::Carry => [
            (Flow, "An easy way on", "This is how to carry it into the waning weeks. It comes naturally, so follow it."),
            (Rest, "A steady way on", "This is how to carry it into the waning weeks. A little of it every few days is enough."),
            (Test, "A brave way on", "This is how to carry it into the waning weeks. It asks for courage once, and then it gets easier."),
        ],
        Role::Seed => [
            (Flow, "A bright seed", "As an intention it is bright and wants to grow. Put it into one sentence and write it down."),
            (Rest, "A seed that needs care", "As an intention it needs care. Make it small and exact, and it will hold."),
            (Test, "A seed in hard ground", "A hard card as a seed means that this cycle begins with an ending or a truth. Plant the opposite of what weighs on you."),
        ],
        Role::Soil => [
            (Flow, "Good soil", "What you stand on is good. You can plant straight away."),
            (Rest, "Soil to work", "The soil needs some work first. Sort out what is half done."),
            (Test, "Stony soil", "The soil is stony. Something old has to be cleared before anything can root."),
        ],
        Role::Water => [
            (Flow, "Plenty of water", "This feeds your intention. Give it some of this every day."),
            (Flow, "A steady drip", "This feeds it slowly. Small amounts, often, are enough."),
            (Rest, "Water from a deep well", "It draws on something deep and not always pleasant. That is where the strength comes from."),
        ],
        Role::Bloom => [
            (Flow, "A full bloom", "By the next Full Moon you can expect to see it open."),
            (Rest, "A bud", "By the next Full Moon you will see a bud. The rest takes another round."),
            (Test, "A late bloom", "It may not bloom in this cycle. What you learn from it feeds the next one."),
        ],
    }
}

pub fn say(role: Role, tone: Tone) -> Say {
    table(role)[tone.index()]
}

/// What to do with a month, light, mixed and heavy. Neighbouring months take
/// different ones.
pub const MONTHS: [[&str; 4]; 3] = [
    [
        "Use it to start what you have put off.",
        "Say yes to what is offered.",
        "Put your best effort here. It will carry.",
        "Enjoy it, and share it with someone.",
    ],
    [
        "Keep it flexible and do not promise too much.",
        "Look before you decide, and then decide.",
        "Let things ripen. A good part of it is waiting.",
        "Finish something before you begin the next thing.",
    ],
    [
        "Plan less, rest more and keep your people close.",
        "Clear something out that is over. It will feel lighter.",
        "Keep your expectations small and your routines steady.",
        "Ask for help early. It is there.",
    ],
];

/// What each chakra says when it is open, when it needs care and when it is
/// blocked, from the root up.
pub const CHAKRAS: [[&str; 3]; 7] = [
    [
        "You feel safe enough to stand on your own feet. Home, body and money hold you.",
        "The ground under you is a little uneven. Routine, sleep and some order in money matters help.",
        "You do not feel quite safe. Start with the body: food, rest, a walk, something under your feet.",
    ],
    [
        "Feeling and pleasure flow. It is a good time to make something or to be close to someone.",
        "Feelings come and go in waves. Give them a place, in a talk, in music or in something you make.",
        "Joy has dried up, or desire feels forbidden. Allow yourself something only because it is pleasant.",
    ],
    [
        "You know what you want and you can act on it. Use it while it is strong.",
        "Your confidence goes up and down. Finish one thing, and it comes back.",
        "Your will is tired, or caught in a struggle over control. Say one clear no, or one clear yes.",
    ],
    [
        "You can give and take without keeping count, and people feel it.",
        "Your heart is open and careful at the same time. Let in the ones who have earned it.",
        "An old hurt keeps the door closed. Begin with yourself, and forgive one small thing.",
    ],
    [
        "You can say what is true for you, and it comes out kindly.",
        "Something wants to be said and has not found its words yet. Write it down first.",
        "You are swallowing words, or they come out too sharp. Say one honest sentence to someone you trust.",
    ],
    [
        "You see clearly, and your intuition is worth following.",
        "Your picture is partly right. Check one of your assumptions.",
        "Worry or wishful thinking clouds what you see. Rest your mind before you decide.",
    ],
    [
        "You feel part of something larger, and it gives you peace.",
        "You are looking for meaning. Quiet helps more than answers right now.",
        "You feel cut off, or lost in your head. Do something simple and real, and the sense of it comes back.",
    ],
];

/// How a house is doing, light, mixed and heavy. Neighbouring houses take
/// different ones.
pub const HOUSES: [[&str; 4]; 3] = [
    [
        "This part of your life is in good order. You can lean on it.",
        "Things go well here, and it shows.",
        "There is wind in the sails here. Use it.",
        "This is one of the good places at the moment.",
    ],
    [
        "This part of your life is moving and not settled.",
        "Here it can still go either way. A little attention goes a long way.",
        "Something is unfinished here, and it is worth finishing.",
        "You have a choice to make here, even if it is a small one.",
    ],
    [
        "This part of your life asks for care. Start with the smallest thing that would help.",
        "It is hard going here. Be patient with yourself.",
        "Something weighs on you here, and it wants to be looked at.",
        "Do not expect too much of this part right now.",
    ],
];

/// What to do with an element that is strong, in between and strained: Fire,
/// Water, Air and Earth.
pub const FEED: [[&str; 3]; 4] = [
    [
        "Give it something to do.",
        "Follow it in small steps.",
        "Do one thing you really want, however small.",
    ],
    [
        "Let yourself feel it, and let others see some of it.",
        "Give it time. It is still finding its shape.",
        "Make room for what you feel before you fix anything.",
    ],
    [
        "Write it down or say it out loud while it is clear.",
        "Sort your thoughts before you share them.",
        "Rest your mind. One quiet hour is worth more than another argument with yourself.",
    ],
    [
        "Build on it. It is a good time for practical decisions.",
        "Keep to what is simple and regular.",
        "Sleep, eat and put one small thing in order.",
    ],
];

/// How two cards of one element go together, of two that feed each other and
/// of two that work against each other, said three ways. `{x}` and `{y}` are
/// the elements.
pub const SAME: [&str; 3] = [
    "Both are {x} cards, so they pull in the same direction and make each other stronger.",
    "Two {x} cards lie side by side here. It is one theme, and it runs deep.",
    "They share an element, {x}, so what happens to one happens to the other.",
];
pub const FRIENDLY: [&str; 3] = [
    "{x} and {y} feed each other, so the one helps the other along.",
    "{x} and {y} are friends, so you can use the one to move the other.",
    "{x} goes well with {y}, so this part flows.",
];
pub const CONTRARY: [&str; 3] = [
    "{x} and {y} work against each other, so this is where you feel the tension.",
    "{x} meets {y} here, and they do not mix easily. Expect some friction.",
    "{x} and {y} pull apart, so give each of them its own time.",
];
/// What a planet's card does to a matter, said three ways. `{card}` is the
/// card and `{planet}` its planet.
pub const PLANET: [&str; 3] = [
    "{card} is a card of {planet}, and it turns the matter rather than nudging it.",
    "With {card}, a card of {planet}, this part can change all at once.",
    "{card} belongs to {planet}, so there is more force in this than in everyday events.",
];

/// What a full Moon brings out, by the sign it is in, from Aries.
pub const FULL_IN: [&str; 12] = [
    "It brings out what you want for yourself, and where you have held back.",
    "It brings out what you need to feel safe, and what you are holding on to.",
    "It brings out what has been said and what has not, and which of your ideas are worth keeping.",
    "It brings out your feelings about home, family and being looked after.",
    "It brings out the wish to be seen, and what your heart is really proud of.",
    "It brings out the details, your habits and what needs sorting.",
    "It brings out your relationships, and where give and take have lost their balance.",
    "It brings out what is deep and hidden, and what you are ready to let end.",
    "It brings out what you believe, and the wish for more room.",
    "It brings out your goals, your duties and what they cost you.",
    "It brings out your place among others, and the wish to be free.",
    "It brings out your dreams, your compassion and what you have been running from.",
];

/// What a new Moon is good for planting, by the sign it is in, from Aries.
pub const NEW_IN: [&str; 12] = [
    "It is good for beginnings that need courage.",
    "It is good for intentions about money, comfort and anything that should last.",
    "It is good for intentions about learning, talking and new contacts.",
    "It is good for intentions about home, family and feeling safe.",
    "It is good for intentions about love, play and creative work.",
    "It is good for intentions about health, order and better habits.",
    "It is good for intentions about relationships, agreements and beauty.",
    "It is good for intentions about deep change, trust and shared money.",
    "It is good for intentions about travel, study and a wider view.",
    "It is good for intentions about work, goals and long plans.",
    "It is good for intentions about friends, groups and new ideas.",
    "It is good for intentions about rest, art and faith.",
];

/// Where it starts and where it leads, each light, mixed or heavy.
pub const ARC: [[&str; 3]; 3] = [
    [
        "You start from a good place, and it leads somewhere good.",
        "You start from a good place, and how it ends is still open.",
        "It looks good from here, but as things are going it runs into trouble.",
    ],
    [
        "It is undecided now, and it leans towards a good end.",
        "Nothing is settled yet, and much of it is in your hands.",
        "It is undecided now, and without a change it leans the wrong way.",
    ],
    [
        "It is hard right now, and it gets better.",
        "It is hard right now, and there is a way out if you take it.",
        "This is a hard stretch, and it does not solve itself. What you change is what changes it.",
    ],
];

/// The heart and what crosses it.
pub const HEART: [[&str; 3]; 3] = [
    [
        "Both are friendly cards, so what feels like a conflict is mostly two good things competing for the same place.",
        "The ground is good, and the challenge is one you can work with.",
        "The ground is good, but something serious stands in the way of it.",
    ],
    [
        "The matter is undecided, and what blocks it is lighter than it feels.",
        "It is undecided on both sides, so a clear decision from you would move a lot.",
        "It is undecided, and the difficulty weighs more than the promise right now.",
    ],
    [
        "It is hard, and what blocks you is, strangely, a good thing: perhaps a help you do not accept.",
        "It is hard, and the challenge is the place where something can be learned and moved.",
        "Both are hard cards. Do not try to solve it all at once. Take one small piece.",
    ],
];

/// The aim and the root.
pub const AIM: [[&str; 3]; 3] = [
    [
        "A good aim on a sound root. This part has every chance.",
        "The aim is good and the root is mixed. Know what drives you, and the aim comes closer.",
        "The aim is bright and the root is sore. Some of the wish comes from an old hurt, so make sure it is still your wish.",
    ],
    [
        "The root is sound and the aim is not clear yet. Take your time to say what you really want.",
        "Both are mixed. Before you go on, ask what you want and why.",
        "The root is sore and the aim is unclear. Look after the first before you chase the second.",
    ],
    [
        "The root is sound, but what you reach for is harder than you picture. You may want something simpler.",
        "What you reach for is hard, and the reasons are mixed. It may be better to change the aim than to push.",
        "Both are hard. What you reach for may be a way of not feeling where it comes from.",
    ],
];

/// What is passing and what is coming.
pub const PASSING: [[&str; 3]; 3] = [
    [
        "One good thing makes way for another.",
        "An easy time is ending, and what comes next depends on you.",
        "An easy time is ending, and a harder stretch follows. Put something aside while you can.",
    ],
    [
        "An unclear time is ending, and it gets brighter.",
        "One open question follows another. Patience helps more than pressure.",
        "The unclear time hardens into something that wants an answer.",
    ],
    [
        "The hard part is behind you, and better things are close.",
        "The worst is passing. What comes next is open, and that is already better.",
        "One difficulty follows another. Look after your strength, and ask for company.",
    ],
];

/// You and what is around you.
pub const YOU: [[&str; 3]; 3] = [
    [
        "You and your surroundings stand on the same good footing. Use it.",
        "You are in good shape, and those around you are not of one mind. You can give the direction.",
        "You are in good shape, and the pressure comes from outside. Do not let it in more than you must.",
    ],
    [
        "You are undecided, and those around you mean well. Let them help you see.",
        "Neither you nor those around you have made up their minds. Somebody has to begin.",
        "You are undecided, and the pressure around you makes it harder to hear yourself. Make some distance.",
    ],
    [
        "You are hard on yourself, while those around you are kinder than you think. Let them in.",
        "You carry this heavily, and those around you do not quite know how to help. Tell them.",
        "It is heavy inside and out. This is a moment for rest, and for help from someone outside it.",
    ],
];

/// Hoping or fearing, and the outcome.
pub const HOPE: [[&str; 3]; 2] = [
    [
        "You hope, and the outcome agrees with you.",
        "You hope, and the outcome is open. Let the hope make you active rather than patient.",
        "You hope, and the outcome warns you. Keep the hope, and change the plan.",
    ],
    [
        "You are afraid, and the outcome is better than your fear. Do not let it decide for you.",
        "You are afraid, and the outcome is open. Part of what you fear is only a picture.",
        "Your fear has seen something real. Use it as a warning, and act early.",
    ],
];

/// How it began and how it is now.
pub const BEGAN: [[&str; 3]; 3] = [
    [
        "It began well, and it still goes well.",
        "It began well, and it has become less clear.",
        "It began well, and something has gone wrong since.",
    ],
    [
        "It began unclearly, and it has found its feet.",
        "It was unclear at the start, and it still is.",
        "It was unclear at the start, and it has become harder.",
    ],
    [
        "It began badly, and you have come a long way.",
        "It began badly, and it is no longer as bad. You are between the two.",
        "It began badly, and it still hurts. That is a long time to carry something.",
    ],
];

/// What is hidden and what stands in the way.
pub const HIDDEN: [[&str; 3]; 3] = [
    [
        "There is a help you do not see, and the obstacle is light. Look for the first and the second will not hold you long.",
        "There is a help you do not see, and it is just what the obstacle needs.",
        "The obstacle is a real one, and there is a help you have not used yet. Find it before you fight.",
    ],
    [
        "Something unseen makes a light obstacle look larger than it is.",
        "Something unseen feeds the obstacle. Find it, and the obstacle gets smaller.",
        "The obstacle is a real one, and something unseen keeps it in place. Look behind it rather than at it.",
    ],
    [
        "The obstacle in front is light. What really weighs on you lies behind it, out of sight.",
        "What is hidden weighs more than what stands in the way. Dealing with it moves the obstacle too.",
        "The obstacle and the hidden weight belong together. Dealing with one lightens the other.",
    ],
];

/// What other people bring, and the advice.
pub const OTHERS: [&str; 3] = [
    "People are on your side, so you do not have to do this alone.",
    "People are divided, so do it in your own way and at your own pace.",
    "People make it harder, so it is best done quietly and without asking for approval.",
];

/// Where you stand at work and what blocks you.
pub const WORK: [[&str; 3]; 3] = [
    [
        "Your position is good and what blocks you is small. It can be dealt with this month.",
        "Your position is good, and the obstacle can be worked with from there.",
        "Your position is good, but a real obstacle stands before the next step.",
    ],
    [
        "Your position is in motion, and what blocks you is lighter than it looks.",
        "Both your position and the obstacle can still be moved, so move them.",
        "Your position is in motion, and the obstacle is stronger than your footing right now. Secure the footing first.",
    ],
    [
        "Work is a strain, and what blocks you is, strangely, a good thing: perhaps something you are too attached to.",
        "Work is a strain, and the obstacle is where it can be changed.",
        "Work is a strain and the obstacle is a real one. Protect yourself first, then plan.",
    ],
];

/// What speaks for it and what speaks against it.
pub const COURT: [[&str; 3]; 3] = [
    [
        "Both sides speak mildly. There is more for it than against it, and the objection is easy to answer.",
        "What speaks for it is stronger. The objection has a point, and it can be answered.",
        "A strong case on both sides. What speaks for it is real, and so is the danger.",
    ],
    [
        "What speaks for it is quiet, and what speaks against it is light. It leans towards yes.",
        "The sides are even, so it comes down to the judge.",
        "What speaks against it is louder. You need better reasons, or a better time.",
    ],
    [
        "The help is stern and the objection light. It is possible, if you are willing to let something go.",
        "Both sides are hard to hear. Take your time.",
        "Both sides are heavy. Whatever you decide, it changes things, so decide with care.",
    ],
];

/// What a kind card asks for where it stands in the way: it is a good thing
/// overdone, so its own advice does not fit there.
pub fn overdone(role: Role) -> Option<&'static str> {
    match role {
        Role::Challenge | Role::Obstacle => {
            Some("Use a little less of it, and look at what it hides from you.")
        }
        Role::Release => Some("Keep the good in it, and put down the part you overdo."),
        Role::Shadow | Role::Trigger => {
            Some("Let it show a little, on purpose and where it is safe.")
        }
        Role::Against => Some("Answer the objection, and do a little less of what it points at."),
        _ => None,
    }
}

/// What you have and what to do, by how kind the strength is.
pub const STRENGTH: [&str; 3] = [
    "You have more to work with than you think, so it is a question of starting.",
    "What you have is enough, if you use it with care.",
    "What you learned the hard way is what you need now.",
];
/// Where the shadow comes from and how it acts, by its source.
pub const SOURCE: [&str; 3] = [
    "What you hide was never a fault, so it can come out in small doses.",
    "It made sense once to hide it. You can decide again now.",
    "It was hidden to protect you. Be grateful to it before you ask it to change.",
];
/// The gift and the way home, by the way.
pub const HOME: [&str; 3] = [
    "The way back is short.",
    "The way back takes patience.",
    "The way back takes courage, and it is worth it.",
];
/// The judge and the verdict, by the judge.
pub const JUDGE: [&str; 3] = [
    "The judge is on your side, so trust your sense of what is right.",
    "The judge wants to see both sides. Give it a day.",
    "The judge asks for the truth, even where it costs you something.",
];
/// What a full Moon shows and what stays in shadow, by what it shows.
pub const LIGHT: [&str; 3] = [
    "What you can see is good, so you can afford to look into the dark as well.",
    "You see half of it now. The other half shows in its own time.",
    "You do not have to look at everything at once. What is in the light is enough for now.",
];
/// What has grown, by the harvest.
pub const HARVEST: [&str; 3] = [
    "There is a lot here that went well. Count it.",
    "The harvest is small and real. Do not compare it with the plan.",
    "What grows in a hard time grows slowly, and it lasts.",
];
/// What can go, by what it is.
pub const RELEASE: [&str; 3] = [
    "Nothing has to be thrown away. Only put some of it down.",
    "It is ready to go, so let it, and keep your hands free.",
    "Let it go a little at a time, as you breathe out.",
];
/// The seed and the soil, by the soil.
pub const SOIL: [&str; 3] = [
    "It falls on good ground, so begin.",
    "The ground needs a little work before it takes.",
    "Clear the ground first. Then plant.",
];
/// What feeds the seed, by the water.
pub const WATER: [&str; 3] = [
    "There is plenty to feed it, so do not hold back.",
    "There is enough to feed it, if you use it regularly.",
    "What feeds it comes from a hard place, and it is strong.",
];
/// What the seed becomes, by the bloom.
pub const BLOOM: [&str; 3] = [
    "By the Full Moon it can stand open.",
    "By the Full Moon it will show a bud.",
    "It may take more than one Moon.",
];

/// The side that is shown and the side that is hidden.
pub const SHADOW: [[&str; 3]; 3] = [
    [
        "Both are bright. What you hide is a light you once learned to turn down.",
        "You show the bright side and keep a more complicated one for yourself.",
        "You show the bright side, and it takes strength to keep the dark one behind it.",
    ],
    [
        "You show less than you are. What you hide is brighter than what you show.",
        "You show a careful side and hide a similar one. The line between them is thin.",
        "You show a careful side, because what is behind it feels too heavy to show.",
    ],
    [
        "You show the hard side and hide the bright one. That is more common than people think.",
        "You show a hard side, and what it protects is softer than it looks.",
        "The face and the shadow are both heavy. Be kind to yourself before you go any further.",
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_keep_the_house_style() {
        let rows = [
            ARC, HEART, AIM, PASSING, YOU, BEGAN, HIDDEN, WORK, COURT, SHADOW,
        ];
        let all = rows
            .iter()
            .flatten()
            .flatten()
            .chain(HOPE.iter().flatten())
            .chain(MONTHS.iter().flatten())
            .chain(CHAKRAS.iter().flatten())
            .chain(HOUSES.iter().flatten())
            .chain(FEED.iter().flatten())
            .chain(SAME.iter().chain(&FRIENDLY).chain(&CONTRARY).chain(&PLANET))
            .chain(&FULL_IN)
            .chain(&NEW_IN)
            .chain(
                [
                    OTHERS, STRENGTH, SOURCE, HOME, JUDGE, LIGHT, HARVEST, RELEASE, SOIL, WATER,
                    BLOOM,
                ]
                .as_flattened(),
            );
        for text in all {
            assert!(!text.contains([';', '!', '—', '–']), "{text}");
            assert!(text.ends_with('.'), "{text}");
        }
    }
}
