// The words of the tarot readings: what each rank stands for, what each suit
// means in each area of life, the theme of each Major Arcana card, and advice
// for every card upright and reversed. The reasoning that combines them is in
// ./tarot. Rank and suit meanings follow the usual tarot numerology (Ace a
// seed, Five a conflict, Ten a completion; Wands Fire, Cups Water, Swords Air,
// Pentacles Earth).
import type { LifeAreaId, Suit } from './tarot';

export type Rank = 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 'page' | 'knight' | 'queen' | 'king';

export interface RankMeaning {
  /** "Fives": how a sentence names the rank. */
  plural: string;
  /** Read after "stand for". */
  meaning: string;
}

export const RANKS: Readonly<Record<Rank, RankMeaning>> = {
  1: { plural: 'Aces', meaning: 'a seed: a new beginning and the purest potential of the suit' },
  2: { plural: 'Twos', meaning: 'balance and choice: two forces meeting, as partners or as options' },
  3: { plural: 'Threes', meaning: 'growth: the first results, cooperation and expansion' },
  4: { plural: 'Fours', meaning: 'stability: structure, rest and holding on to what you have' },
  5: { plural: 'Fives', meaning: 'conflict: disruption or loss that forces a change' },
  6: { plural: 'Sixes', meaning: 'harmony regained: recovery, generosity and moving forward' },
  7: { plural: 'Sevens', meaning: 'a test: assessing, defending and choosing a strategy' },
  8: { plural: 'Eights', meaning: 'movement and mastery: effort, speed and skill' },
  9: { plural: 'Nines', meaning: 'culmination: almost there, with the fruit or the weight of the journey' },
  10: { plural: 'Tens', meaning: 'completion: the end of a cycle, fulfilment or too much of a good thing' },
  page: { plural: 'Pages', meaning: 'learning and messages: curiosity, news and a first step' },
  knight: { plural: 'Knights', meaning: 'action and pursuit: movement that can turn into haste' },
  queen: { plural: 'Queens', meaning: 'inner mastery: a calm, caring command of the suit' },
  king: { plural: 'Kings', meaning: 'outer mastery: authority, responsibility and leadership' },
};

/** How a sentence names each rank. */
export const RANK_NAMES: Readonly<Record<Rank, string>> = {
  1: 'Ace', 2: 'Two', 3: 'Three', 4: 'Four', 5: 'Five', 6: 'Six', 7: 'Seven', 8: 'Eight', 9: 'Nine', 10: 'Ten',
  page: 'Page', knight: 'Knight', queen: 'Queen', king: 'King',
};

/** What each rank does to its suit's theme; read after "the Five". */
export const RANK_EFFECTS: Readonly<Record<Rank, string>> = {
  1: 'starts it afresh',
  2: 'brings a choice, or a meeting of two',
  3: 'makes it grow, for good or ill',
  4: 'brings stability, or a standstill',
  5: 'brings conflict or loss into it',
  6: 'brings recovery and give-and-take',
  7: 'puts it to the test',
  8: 'puts it in motion, or ties it down',
  9: 'brings it to its peak, for better or worse',
  10: 'brings it to completion, or to excess',
  page: 'brings first lessons and news',
  knight: 'brings a rush of action',
  queen: 'brings calm, caring mastery',
  king: 'brings authority and responsibility',
};

/** What each suit stands for in each area of life; read after "here mean". */
export const SUIT_IN_AREA: Readonly<Record<Suit, Readonly<Record<LifeAreaId, string>>>> = {
  wands: {
    self: 'your drive and confidence: how you put yourself forward',
    money: 'initiative and enterprise: new ventures and how boldly you earn',
    communication: 'persuasion: how forcefully you speak and argue',
    home: 'energy at home: who takes the lead and the projects you start there',
    romance: 'passion and attraction: desire, flirtation and creative fire',
    health: 'vitality: your energy, your drive at work and the risk of burnout',
    partnership: 'desire and initiative: who leads and who pursues',
    transformation: 'the will behind deep change: what you are ready to fight for or let go',
    travel: 'the urge to explore: adventure, new horizons and conviction',
    career: 'ambition: leadership, projects and the will to rise',
    friends: 'enthusiasm in groups: shared causes and who leads the circle',
    inner: 'hidden drive: restlessness and the will beneath the surface',
  },
  cups: {
    self: 'your emotional life: how you feel about yourself',
    money: 'feelings about money: what you value and what you spend on comfort',
    communication: 'the tone of your conversations: kindness and what is felt but not said',
    home: 'the emotional bonds of the family: care, belonging and old feelings',
    romance: 'romance itself: falling in love, tenderness and pleasure',
    health: 'emotional wellbeing: stress, comfort and caring for yourself',
    partnership: 'the feelings between you: love, trust and emotional give-and-take',
    transformation: 'emotional depth: intimacy, grief and healing',
    travel: 'faith and longing: the heart\'s search for meaning',
    career: 'how you feel about your work: fulfilment and team spirit',
    friends: 'friendship and belonging: who stands by you',
    inner: 'the unconscious: dreams, intuition and hidden feelings',
  },
  swords: {
    self: 'your thinking: self-talk, decisions and how clearly you see yourself',
    money: 'financial decisions: analysis, contracts and hard truths about money',
    communication: 'words themselves: messages, arguments and learning',
    home: 'what is said at home: disagreements and honest talks in the family',
    romance: 'the mind in romance: doubts, mixed signals and honest talks',
    health: 'mental strain: worry, overthinking and the need to rest',
    partnership: 'communication and conflict: what is said, argued and decided between you',
    transformation: 'hard truths: what has to be cut away',
    travel: 'ideas and beliefs: study, debate and principles',
    career: 'strategy at work: decisions, competition and office politics',
    friends: 'opinions in the group: ideas shared and disagreements',
    inner: 'buried thoughts: the worries that keep you awake',
  },
  pentacles: {
    self: 'your body and practical self: health, appearance and routines',
    money: 'money itself: income, savings and possessions',
    communication: 'practical dealings: paperwork, errands and skills you are learning',
    home: 'the household: property, family money and comfort',
    romance: 'the practical side of romance: time, gifts and the physical',
    health: 'the body and daily work: routines, fitness and diligence',
    partnership: 'commitment in practice: shared life, money and plans',
    transformation: 'shared resources: debts, inheritance and joint money',
    travel: 'practical journeys: the cost of study and travel, long-term learning',
    career: 'work in practice: salary, skills and reliable results',
    friends: 'practical support from friends: networks and help in kind',
    inner: 'what quietly sustains you: rest, retreat and simple routines',
  },
};

/** How a court card can appear as a person, by suit. */
export const SUIT_TRAITS: Readonly<Record<Suit, string>> = {
  wands: 'bold and passionate',
  cups: 'warm and intuitive',
  swords: 'sharp and honest',
  pentacles: 'practical and dependable',
};

/** What a question turns on when an element leads the spread; read after "turns on". */
export const ELEMENT_FOCUS: Readonly<Record<'Fire' | 'Water' | 'Air' | 'Earth', string>> = {
  Fire: 'will and desire',
  Water: 'feeling',
  Air: 'thought and words',
  Earth: 'practical matters',
};

/** How a court card can appear as a person, by rank. */
export const COURT_ROLES: Readonly<Record<'page' | 'knight' | 'queen' | 'king', string>> = {
  page: 'young, or new to this',
  knight: 'on the move and quick to act',
  queen: 'mature and caring',
  king: 'in charge, with authority',
};

/** What a reading lacks when no card of an element is in it. */
export const ELEMENT_GIFTS: Readonly<Record<'Fire' | 'Water' | 'Air' | 'Earth', string>> = {
  Fire: 'drive',
  Water: 'feeling',
  Air: 'clear thought',
  Earth: 'practical ground (money, time, the body)',
};

/** The archetype of each Major Arcana card; read after "is". */
export const MAJOR_THEMES: Readonly<Record<string, string>> = {
  'The Fool': 'the beginner\'s leap into the unknown',
  'The Magician': 'skill and will turned into action',
  'The High Priestess': 'intuition and what is not yet revealed',
  'The Empress': 'abundance, love and growth',
  'The Emperor': 'structure, authority and protection',
  'The Hierophant': 'tradition, teaching and belonging',
  'The Lovers': 'union, and the choice it asks for',
  'The Chariot': 'willpower that wins through self-control',
  'Strength': 'courage tamed into gentleness',
  'The Hermit': 'the solitary search for truth',
  'Wheel of Fortune': 'cycles, chance and turning points',
  'Justice': 'fairness, truth, and cause and effect',
  'The Hanged Man': 'surrender, and seeing things anew',
  'Death': 'an ending that makes room for rebirth',
  'Temperance': 'balance, healing and the middle way',
  'The Devil': 'attachment, temptation and what binds',
  'The Tower': 'sudden upheaval that reveals the truth',
  'The Star': 'hope and healing after the storm',
  'The Moon': 'illusion, dreams and fear of the unknown',
  'The Sun': 'clarity, success and joy',
  'Judgement': 'awakening, and a call to rise',
  'The World': 'completion and wholeness',
};

/** What to do with each card: [upright, reversed]. */
export const CARD_ADVICE: Readonly<Record<string, readonly [string, string]>> = {
  'The Fool': ['Take the first step, but watch where you put your feet.', 'Pause before you jump: plan the leap, or admit what holds you back.'],
  'The Magician': ['Use what you already have: skills, contacts and timing.', 'Gather your scattered efforts, and watch for tricks.'],
  'The High Priestess': ['Wait and listen; the answer is still forming.', 'Stop ignoring what you already sense is true.'],
  'The Empress': ['Nurture what is growing and give it time.', 'Care without smothering, starting with yourself.'],
  'The Emperor': ['Set clear rules and keep them.', 'Loosen your grip, or stand up to someone else\'s.'],
  'The Hierophant': ['Lean on tradition or a trusted adviser.', 'Question the rule you were handed and find your own way.'],
  'The Lovers': ['Choose by your values, not only your wishes.', 'Face the mismatch honestly before you choose.'],
  'The Chariot': ['Hold a steady course; discipline wins this.', 'Stop forcing it; find your direction before you push on.'],
  'Strength': ['Be patient and gentle; quiet strength works best.', 'Rebuild your confidence, and keep your temper.'],
  'The Hermit': ['Step back and think it through on your own.', 'Do not withdraw so far that no one can reach you.'],
  'Wheel of Fortune': ['Go with the turn, and be ready to seize the moment.', 'Ride out the bad turn; it will not last.'],
  'Justice': ['Act fairly and accept the consequences.', 'Own your part; the account has to be settled.'],
  'The Hanged Man': ['Let go of control and look at it another way.', 'Stop waiting for things to change by themselves.'],
  'Death': ['Let the ending happen, and make room for what is new.', 'Release what is already over.'],
  'Temperance': ['Find the middle way and mix opposites slowly.', 'Restore the balance before you add anything more.'],
  'The Devil': ['Name what binds you, and what it costs you.', 'Take the chance to break free while it is there.'],
  'The Tower': ['Let the false structure fall, and build on the truth.', 'Make the change you are avoiding before it is forced on you.'],
  'The Star': ['Keep faith and heal slowly; things are improving.', 'Reconnect with whatever gives you hope.'],
  'The Moon': ['Do not decide while things are unclear; check the facts.', 'Let the fear fade as the truth comes out.'],
  'The Sun': ['Enjoy it and share it; the way is clear.', 'Be patient: the success is there, only delayed.'],
  'Judgement': ['Answer the call: decide, and begin again.', 'Forgive yourself, and listen to what is being asked of you.'],
  'The World': ['Finish it properly, and celebrate.', 'Tie up the loose ends before you start something new.'],

  'Ace of Wands': ['Act on the spark while it is fresh.', 'Wait for the right moment instead of forcing a start.'],
  'Two of Wands': ['Make the plan and commit to a direction.', 'Name the fear that keeps your plans on hold.'],
  'Three of Wands': ['Look further ahead and widen your horizons.', 'Be patient with delays: adjust the plan, do not drop it.'],
  'Four of Wands': ['Celebrate what you have built, and share it.', 'Steady the foundations before you celebrate.'],
  'Five of Wands': ['Say plainly what you want, and choose which contest is worth having.', 'Let the quarrel cool, and agree on rules before it flares again.'],
  'Six of Wands': ['Accept the recognition, and stay humble.', 'Do your best work whether or not anyone applauds.'],
  'Seven of Wands': ['Stand your ground; your position is defensible.', 'Pick your battles; you cannot defend everything.'],
  'Eight of Wands': ['Move fast while things are flowing.', 'Expect delays, and use the time to prepare.'],
  'Nine of Wands': ['Hold on; you are nearly there.', 'Rest before you defend yourself again.'],
  'Ten of Wands': ['Put down what is not yours to carry.', 'Delegate, and keep only what matters.'],
  'Page of Wands': ['Follow your curiosity and try something new.', 'Turn the idea into one concrete step.'],
  'Knight of Wands': ['Act boldly, but finish what you start.', 'Slow down: haste is the risk here.'],
  'Queen of Wands': ['Lead with warmth and confidence.', 'Trust yourself, and stop measuring yourself against others.'],
  'King of Wands': ['Take the lead and set the vision.', 'Lead without dominating; listen before you decide.'],

  'Ace of Cups': ['Open your heart to what is offered.', 'Give yourself the care you are looking for.'],
  'Two of Cups': ['Meet the other halfway; the bond is mutual.', 'Restore the balance of give and take.'],
  'Three of Cups': ['Celebrate with the people who matter.', 'Watch for a third party, or too much of a good thing.'],
  'Four of Cups': ['Look up: an offer is right in front of you.', 'Say yes to what is renewing your interest.'],
  'Five of Cups': ['Grieve what is lost, then turn to what remains.', 'Accept it and move on; the worst is behind you.'],
  'Six of Cups': ['Draw on old warmth, but live in the present.', 'Let the past rest; it cannot come back as it was.'],
  'Seven of Cups': ['Choose one option and make it real.', 'Act on the clarity you now have.'],
  'Eight of Cups': ['Walk away from what no longer fulfils you.', 'Decide whether to stay or go, and stop drifting.'],
  'Nine of Cups': ['Enjoy the wish that came true, and be grateful.', 'Ask whether you wished for the right thing.'],
  'Ten of Cups': ['Invest in the people you call home.', 'Talk about the ideal each of you expected.'],
  'Page of Cups': ['Say the tender thing; let your feelings show.', 'Do not let a hurt feeling decide for you.'],
  'Knight of Cups': ['Follow your heart, and keep your promises.', 'Look past the charm to what is really offered.'],
  'Queen of Cups': ['Listen with compassion, to yourself too.', 'Set limits on what you give.'],
  'King of Cups': ['Stay calm, and steady the people around you.', 'Do not lock your feelings away; name them.'],

  'Ace of Swords': ['Say the truth clearly, and decide.', 'Clear up the confusion before you speak.'],
  'Two of Swords': ['Look at both options honestly, then choose.', 'Gather only the facts you need, and decide.'],
  'Three of Swords': ['Let the pain be felt; it will heal.', 'Forgive, and release the old hurt.'],
  'Four of Swords': ['Rest before the next decision.', 'Do not ignore exhaustion: stop before you break.'],
  'Five of Swords': ['Ask whether winning is worth what it costs.', 'Make peace; the fight has cost enough.'],
  'Six of Swords': ['Move on to calmer water; it is time.', 'Finish the unfinished business before you move on.'],
  'Seven of Swords': ['Be strategic, but stay honest.', 'Come clean before you are found out.'],
  'Eight of Swords': ['Notice that the limits are mostly in your mind.', 'Step out: the restriction is loosening.'],
  'Nine of Swords': ['Share the worry; it shrinks when said aloud.', 'Reach out for help; the night is ending.'],
  'Ten of Swords': ['Accept the ending; it cannot get worse from here.', 'Rebuild slowly: the worst is over.'],
  'Page of Swords': ['Ask questions and keep your eyes open.', 'Check your facts before you speak.'],
  'Knight of Swords': ['Act decisively on what you know.', 'Plan before you charge in.'],
  'Queen of Swords': ['Be clear and honest, and kind.', 'Soften your judgement with understanding.'],
  'King of Swords': ['Decide by reason and principle.', 'Use your authority fairly; do not manipulate.'],

  'Ace of Pentacles': ['Plant the seed with one practical first step.', 'Plan properly so the chance is not wasted.'],
  'Two of Pentacles': ['Keep juggling, but know your limits.', 'Drop one commitment to regain your balance.'],
  'Three of Pentacles': ['Work with others and value their skills.', 'Agree on roles and standards.'],
  'Four of Pentacles': ['Protect what you have, but keep it moving.', 'Loosen your grip; fear of loss is costing you.'],
  'Five of Pentacles': ['Ask for help; it is closer than you think.', 'Accept the help that is arriving.'],
  'Six of Pentacles': ['Give and receive fairly.', 'Check what strings are attached.'],
  'Seven of Pentacles': ['Be patient; growth takes seasons.', 'Reassess where your effort is going.'],
  'Eight of Pentacles': ['Practise, and perfect the craft.', 'Focus: quality before speed.'],
  'Nine of Pentacles': ['Enjoy your independence; you earned it.', 'Spend within your means, and stay connected.'],
  'Ten of Pentacles': ['Think long term: family, legacy and security.', 'Resolve the dispute before it splits what you built.'],
  'Page of Pentacles': ['Study, and take the practical first step.', 'Stop putting it off; start small.'],
  'Knight of Pentacles': ['Keep going steadily; reliability wins.', 'Shake off the routine before it becomes a rut.'],
  'Queen of Pentacles': ['Look after practical needs: home, body and money.', 'Make time for yourself, not only for work.'],
  'King of Pentacles': ['Build lasting security with steady decisions.', 'Do not confuse wealth with worth.'],
};
