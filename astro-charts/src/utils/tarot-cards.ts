// Each card read in depth: what its Rider-Waite picture shows, what it means
// upright and reversed, and a question to ask yourself. Written for this app;
// the picture descriptions follow the 1909 Rider-Waite-Smith deck.

export interface CardText {
  /** What the card's picture shows. */
  image: string;
  /** What the card means upright: a headline, then what it asks of you. */
  upright: string;
  /** What it means reversed. */
  reversed: string;
  /** A question to ask yourself. */
  question: string;
}

export const CARD_TEXTS: Readonly<Record<string, CardText>> = {
  'The Fool': {
    image: 'A young traveller steps toward a cliff edge, eyes on the sky, a small dog at his heels and a white rose in his hand.',
    upright: 'A fresh start and a leap of faith. This is the moment before a beginning, when you trust the road more than the map; it asks for openness and a light heart, and something real can start if you take the step.',
    reversed: 'The leap is going wrong, taken carelessly or not taken at all. Naivety, risk without a plan, or the fear of looking foolish is keeping you from a good start.',
    question: 'What would you begin if you were not afraid of getting it wrong?',
  },
  'The Magician': {
    image: 'A figure stands at a table, one hand raising a wand to the sky and the other pointing to the earth; a cup, a sword and a coin lie before him.',
    upright: 'Skill, will and the means to make it happen. Everything you need is already on the table; what you focus on now can be turned from intention into fact.',
    reversed: 'Talent scattered or misused. Watch for manipulation, empty promises and plans that are all talk, whether they come from others or from you.',
    question: 'Which of your tools are you not using yet?',
  },
  'The High Priestess': {
    image: 'A veiled priestess sits between a black and a white pillar, a scroll half hidden in her lap and a crescent moon at her feet.',
    upright: 'Intuition and what is still hidden. Not everything can be known yet, and that is the point: watch quietly and let hidden things show themselves before you act.',
    reversed: 'You are ignoring what you already sense, or secrets distort the picture. Cut off from your inner voice, you make choices that feel wrong.',
    question: 'What do you know about this that you have not admitted out loud?',
  },
  'The Empress': {
    image: 'A crowned woman rests on cushions in a ripening wheat field, a stream running past and the sign of Venus on her shield.',
    upright: 'Abundance, care and growth. Things flourish when they are nurtured and given time; this card speaks of comfort, creativity and the generous side of love.',
    reversed: 'Growth stalled by neglect or by smothering. You may be giving everything to others and nothing to yourself, or holding on so tightly that nothing can grow.',
    question: 'What needs patient care from you, and what needs space?',
  },
  'The Emperor': {
    image: 'A stern ruler in armour sits on a stone throne carved with rams\' heads, holding a sceptre before bare mountains.',
    upright: 'Structure, authority and steady control. Clear rules protect what matters, and responsibility taken seriously makes everyone involved more secure.',
    reversed: 'Control turned into rigidity or domination. A struggle over power, or a lack of any structure at all, makes things harder than they need to be.',
    question: 'Where does this need clearer rules, and where does it need fewer?',
  },
  'The Hierophant': {
    image: 'A religious teacher sits between two pillars, raising his hand in blessing over two followers who kneel before him.',
    upright: 'Tradition, guidance and shared values. Established ways, a mentor or an institution can support you now; belonging gives strength.',
    reversed: 'A rule or a tradition that no longer fits. It is time to question received wisdom, or to step away from expectations that are not your own.',
    question: 'Whose rules are you following, and do you still agree with them?',
  },
  'The Lovers': {
    image: 'A man and a woman stand naked beneath an angel in a bright sky, the tree of knowledge behind her and the tree of life behind him.',
    upright: 'A close bond and a meaningful choice. The card is about union, and about choosing in line with your values: love asks for commitment.',
    reversed: 'A mismatch of values, or a choice that splits you in two. Something does not fit, and pretending otherwise only delays the decision.',
    question: 'Does this choice honour what you truly value?',
  },
  'The Chariot': {
    image: 'A crowned charioteer stands in a chariot drawn by a black and a white sphinx, steering without reins, by will alone.',
    upright: 'Drive, focus and victory through effort. Forces pulling in opposite directions can be made to work together when you keep your aim and your nerve.',
    reversed: 'Pulled two ways, or forcing your way forward. Without a clear aim, effort turns into conflict and exhaustion.',
    question: 'Where are you heading, and what is pulling you off course?',
  },
  'Strength': {
    image: 'A woman crowned with flowers gently closes the jaws of a lion, an infinity sign above her head.',
    upright: 'Quiet courage and patience. Gentleness, compassion and calm confidence achieve what pressure cannot.',
    reversed: 'Self-doubt, or a temper in charge. You feel weaker than you are, or raw emotion overrules good sense.',
    question: 'Where would gentleness work better than force?',
  },
  'The Hermit': {
    image: 'An old man in a grey cloak stands alone on a snowy peak, holding up a lantern with a star inside it.',
    upright: 'Reflection and looking for answers within. Step back and seek your own truth; solitude and careful thought bring the answers that noise hides.',
    reversed: 'Withdrawal turned into isolation, or the reflection you need avoided. Either way you are cut off from guidance.',
    question: 'What would you understand if you took time alone with this?',
  },
  'Wheel of Fortune': {
    image: 'A great wheel turns in the clouds, a sphinx on top and a serpent descending, with winged creatures reading in the four corners.',
    upright: 'A turn of luck and a new cycle. Things are shifting in your favour; a turning point is near, so be ready to move with it.',
    reversed: 'The wheel turning against you for now, or a change you resist. Bad luck passes, but resisting the turn makes it last longer.',
    question: 'What is changing that you cannot control, and how can you move with it?',
  },
  'Justice': {
    image: 'A crowned figure sits between two pillars, holding level scales in one hand and an upright, double-edged sword in the other.',
    upright: 'Fairness, truth and consequences. What was set in motion comes back in kind; honest dealing and clear decisions are rewarded.',
    reversed: 'Unfairness, dishonesty or responsibility avoided. Something is out of balance, and it will not settle until it is faced.',
    question: 'What would be truly fair here, to you as well?',
  },
  'The Hanged Man': {
    image: 'A man hangs upside down by one foot from a living tree, calm, a halo around his head.',
    upright: 'A pause and a new way of seeing. Letting go of control, or giving something up, shows the situation in a different light.',
    reversed: 'Stalling with no purpose. You may be waiting for things to change while refusing to change your own view.',
    question: 'How would this look if you turned it upside down?',
  },
  'Death': {
    image: 'A skeleton in black armour rides a white horse past fallen figures, carrying a banner with a white rose; a sun rises between two towers.',
    upright: 'An ending that clears the way for something new. Something has run its course, and letting it go makes room for what comes next; the card is about transformation, rarely anything literal.',
    reversed: 'Clinging to what is already over. Fear of change keeps you in a situation that no longer lives.',
    question: 'What is ending, and what could grow in its place?',
  },
  'Temperance': {
    image: 'An angel with one foot on land and one in water pours water from one cup into another; a path leads to a distant crown of light.',
    upright: 'Balance, patience and the middle way. Opposites blended slowly bring healing and a sense of purpose.',
    reversed: 'Excess or imbalance: too much of one thing, too little of another. Rushing or overdoing it is undoing your progress.',
    question: 'What needs to be mixed more slowly, or in better measure?',
  },
  'The Devil': {
    image: 'A horned figure crouches on a pedestal above a chained man and woman, though their chains are loose enough to lift off.',
    upright: 'Temptation, attachment and what binds you. Habits, desires or dependencies feel like chains, yet they are looser than they seem.',
    reversed: 'Breaking free. You see the chains for what they are and begin to release yourself from an unhealthy pattern.',
    question: 'What are you bound to that you could put down?',
  },
  'The Tower': {
    image: 'Lightning strikes a tall tower and knocks off its crown; flames burst from the windows and two figures fall.',
    upright: 'Sudden upheaval and a truth revealed. What was built on false foundations falls; it is painful, but it clears the ground for something real.',
    reversed: 'A necessary collapse put off, or a shake-up that comes slowly from within. Delay only raises the cost.',
    question: 'What false structure is ready to fall?',
  },
  'The Star': {
    image: 'A naked woman kneels by a pool under a great star, pouring water onto the land and back into the pool.',
    upright: 'Hope, healing and renewed faith. After a hard time, things are getting better, and you can trust them to.',
    reversed: 'Discouragement, or faith wavering. Hope is still there, but you have lost touch with it.',
    question: 'What gives you hope, and how can you return to it?',
  },
  'The Moon': {
    image: 'A moon with a face shines over a path between two towers, where a dog and a wolf howl and a crayfish climbs out of a pool.',
    upright: 'Uncertainty, illusion and vivid dreams. Things are not as they seem and fears grow in the dark; do not decide until you can see clearly.',
    reversed: 'The confusion is lifting and the truth is coming out. Fears that loomed large turn out to be smaller.',
    question: 'What are you afraid of here, and is it real?',
  },
  'The Sun': {
    image: 'A child rides a white horse under a blazing sun, a red banner in hand and sunflowers over the wall behind.',
    upright: 'Joy, success and clarity. Things are as good as they look; warmth, confidence and openness carry you.',
    reversed: 'A success delayed or clouded, but not denied. Too much optimism, or a passing setback, dims the light for a while.',
    question: 'What is already going well that you could celebrate?',
  },
  'Judgement': {
    image: 'An angel blows a trumpet from the clouds, and the dead rise from their coffins with their arms held out.',
    upright: 'A reckoning and a call to rise anew. Clarity comes, and with it the chance for a decisive new start.',
    reversed: 'Self-doubt, or the call ignored. Old judgements, other people\'s or your own, keep you from moving on.',
    question: 'What is calling you, and what keeps you from answering?',
  },
  'The World': {
    image: 'A dancer floats inside a laurel wreath holding two wands, with the four creatures of the elements in the corners.',
    upright: 'Completion, fulfilment and a cycle closed. Something is achieved and whole, and you are ready for what comes next.',
    reversed: 'Something left unfinished. A lack of closure keeps you from feeling complete or from moving on.',
    question: 'What still needs finishing before you can begin again?',
  },

  'Ace of Wands': {
    image: 'A hand reaches from a cloud holding a sprouting wand, with a castle on a hill in the distance.',
    upright: 'A spark of inspiration and new energy. An idea, a passion or an opportunity is ready to grow if you act on it.',
    reversed: 'A spark that will not catch: delays, false starts or enthusiasm lost. Wait, or find what is blocking your drive.',
    question: 'What excites you enough to start now?',
  },
  'Two of Wands': {
    image: 'A man holds a small globe as he looks out over sea and land from a castle wall.',
    upright: 'Planning ahead and bold choices. You can see the wider world and must decide whether to stay safe or go further.',
    reversed: 'Fear of the unknown keeps you inside the walls. Plans stall, or comfort wins over growth.',
    question: 'What is the bigger plan, and what keeps you from it?',
  },
  'Three of Wands': {
    image: 'A figure on a cliff watches ships sail out to sea, with three wands planted beside him.',
    upright: 'Expansion and looking further ahead. What you set in motion is under way, and the first results are coming in.',
    reversed: 'Delays, and plans falling short. Obstacles or poor foresight hold back the return you expected.',
    question: 'What are you waiting for, and what can you do while you wait?',
  },
  'Four of Wands': {
    image: 'Four wands hung with garlands frame a celebration, with people dancing in front of a castle.',
    upright: 'Celebration, homecoming and stability. A milestone is reached, and there is joy in what has been built together.',
    reversed: 'Shakier foundations than they look, or a celebration postponed. Something at home or in a group feels unsettled.',
    question: 'What deserves celebrating, and with whom?',
  },
  'Five of Wands': {
    image: 'Five young men brandish staves at each other in a scuffle where no one seems hurt, but no one cooperates either.',
    upright: 'Competition and clashing wills. Energy is high but scattered in rivalry; the struggle can sharpen you or wear you out.',
    reversed: 'Conflict avoided, or tensions finally easing. Agreement becomes possible once each side stops fighting for the sake of it.',
    question: 'What are you really fighting for?',
  },
  'Six of Wands': {
    image: 'A rider crowned with laurel parades through a crowd, carrying a wand that bears a victory wreath.',
    upright: 'Success and public recognition. Your effort is seen and rewarded, and your confidence is justified.',
    reversed: 'Recognition delayed, or pride before a fall. Success feels hollow without applause, or doubt follows a setback.',
    question: 'Whose recognition do you really need?',
  },
  'Seven of Wands': {
    image: 'A man on a hilltop defends himself with one wand against six rising from below.',
    upright: 'Standing your ground. You hold the higher position, and it is worth defending with conviction.',
    reversed: 'Feeling overwhelmed and ready to give up ground. You may be defending too much, or nothing at all.',
    question: 'Which position is worth defending?',
  },
  'Eight of Wands': {
    image: 'Eight wands fly through clear air over open country, all moving in the same direction.',
    upright: 'Swift movement and news on the way. Things accelerate, and the momentum is on your side.',
    reversed: 'Delays and frustration, or energy scattered in too many directions. Wait for the right moment to act.',
    question: 'What is moving fast, and are you ready for it?',
  },
  'Nine of Wands': {
    image: 'A bandaged man leans on a wand, watchful, with eight wands standing like a fence behind him.',
    upright: 'Resilience and one last push. You are tired but close to the end, and persistence will carry you.',
    reversed: 'Exhaustion, or guarding too hard. You may be defending against threats that are no longer there.',
    question: 'What do you need to finish, and what do you need to rest?',
  },
  'Ten of Wands': {
    image: 'A man bends under a bundle of ten wands, carrying it toward a distant town.',
    upright: 'A heavy load carried too long. Responsibility has become a burden, and success has come at a cost.',
    reversed: 'Letting go of burdens, or collapsing under them. Delegate, drop or share what is not yours.',
    question: 'Which of these burdens are truly yours to carry?',
  },
  'Page of Wands': {
    image: 'A young messenger stands in a desert, studying a sprouting wand with curiosity.',
    upright: 'Enthusiasm and a new idea. A message, a discovery or a creative spark invites you to explore.',
    reversed: 'Restlessness, or ideas that go nowhere. News disappoints, or enthusiasm has no direction.',
    question: 'What are you curious about now?',
  },
  'Knight of Wands': {
    image: 'A knight on a rearing horse charges across a desert, his tunic patterned with salamanders.',
    upright: 'Bold, energetic action. Passion and adventure push you forward, and things move fast.',
    reversed: 'Haste and recklessness. Impatience leaves plans unfinished or bridges burnt.',
    question: 'Is this the moment to charge, or to take aim first?',
  },
  'Queen of Wands': {
    image: 'A queen sits on a throne decorated with lions, a sunflower in one hand and a black cat at her feet.',
    upright: 'Confidence, warmth and determination. Charisma and courage draw people to you.',
    reversed: 'Jealousy, insecurity or demanding behaviour. Self-doubt dims your natural fire.',
    question: 'Where can you show up more boldly?',
  },
  'King of Wands': {
    image: 'A king sits on a throne decorated with lions and salamanders, holding a flowering wand.',
    upright: 'Vision and leadership. You can set the direction and inspire others to follow it.',
    reversed: 'Impulsiveness, or overbearing ambition. Leadership turns into domination or rash decisions.',
    question: 'What vision are you leading toward?',
  },

  'Ace of Cups': {
    image: 'A hand from a cloud holds an overflowing cup as a dove descends and water spills into a pool of lilies.',
    upright: 'New love and an open heart. Emotional renewal, compassion or a new relationship is beginning.',
    reversed: 'Blocked or emptied feelings. You may be holding love back, or forgetting to care for yourself.',
    question: 'What would it mean to open your heart here?',
  },
  'Two of Cups': {
    image: 'A man and a woman exchange cups beneath a winged lion\'s head rising above a staff of two serpents.',
    upright: 'Partnership and mutual attraction. A bond of equals, in which both give and both receive.',
    reversed: 'Imbalance, or a bond under strain. Misunderstanding or unequal give-and-take creates distance.',
    question: 'Is this bond balanced on both sides?',
  },
  'Three of Cups': {
    image: 'Three women raise their cups in a dance among the fruits of the harvest.',
    upright: 'Friendship, celebration and community. Joy shared with others makes everyone stronger.',
    reversed: 'Overindulgence, or a third party. Gossip, excess or a rival disturbs the circle.',
    question: 'Who are you celebrating with, and who is missing?',
  },
  'Four of Cups': {
    image: 'A young man sits under a tree with his arms crossed, ignoring a cup held out to him by a hand from a cloud.',
    upright: 'Apathy and offers passed over. Boredom or disappointment makes you miss what is right in front of you.',
    reversed: 'Renewed interest and openness. You lift your eyes and see a chance you had ignored.',
    question: 'What are you not seeing because you are looking away?',
  },
  'Five of Cups': {
    image: 'A cloaked figure mourns three spilled cups, not seeing the two still standing behind him.',
    upright: 'Regret and dwelling on loss. Grief is natural, but looking only at what is gone hides what remains.',
    reversed: 'Acceptance and moving on. You turn around and find what was not lost.',
    question: 'What is still standing behind you?',
  },
  'Six of Cups': {
    image: 'A child offers a cup full of flowers to a smaller child in an old village courtyard.',
    upright: 'Nostalgia, innocence and the past returning. Old friends, memories or simple kindness come back to you.',
    reversed: 'Stuck in the past. Idealising what was keeps you from what is.',
    question: 'What from the past is worth keeping, and what is it time to let go?',
  },
  'Seven of Cups': {
    image: 'A figure faces seven cups floating in the clouds, each holding a different vision: a castle, jewels, a dragon, a veiled shape.',
    upright: 'Many choices and wishful thinking. Fantasies and options multiply, and not all of them are real.',
    reversed: 'Clarity and a firm choice. Illusions fade and the right path stands out.',
    question: 'Which of these options is real?',
  },
  'Eight of Cups': {
    image: 'A cloaked figure walks away from eight stacked cups toward the mountains under a waning moon.',
    upright: 'Walking away to look for something deeper. What you have is no longer enough, and you are ready to go.',
    reversed: 'Fear of change, or drifting between staying and going. Indecision keeps you stuck.',
    question: 'What are you leaving behind, and what are you looking for?',
  },
  'Nine of Cups': {
    image: 'A contented man sits with his arms folded in front of a curved row of nine cups.',
    upright: 'Contentment and a wish granted. Satisfaction, pleasure and emotional fulfilment are within reach.',
    reversed: 'Smugness, or a wish that disappoints. What you wanted may not bring what you hoped.',
    question: 'Is what you wished for what you truly need?',
  },
  'Ten of Cups': {
    image: 'A couple raise their arms to a rainbow of ten cups while two children dance beside them.',
    upright: 'Harmony, family and lasting happiness. Emotional fulfilment shared with the people you love.',
    reversed: 'Discord at home, or ideals not met. The picture of happiness is cracking.',
    question: 'What does a happy home really mean to you?',
  },
  'Page of Cups': {
    image: 'A young page by the sea looks at a fish rising out of the cup in his hand.',
    upright: 'A tender message and new feelings. Intuition, creativity or an emotional offer takes you by surprise.',
    reversed: 'Emotional immaturity, or hurt feelings. A mood or a fantasy gets in the way.',
    question: 'What surprising feeling is asking to be heard?',
  },
  'Knight of Cups': {
    image: 'A knight rides slowly on a white horse, holding out a cup as if making an offer.',
    upright: 'Romance, charm and an offer from the heart. Someone follows their feelings and invites you to do the same.',
    reversed: 'Moodiness, or promises that do not last. Charm without substance.',
    question: 'Is this offer as real as it is beautiful?',
  },
  'Queen of Cups': {
    image: 'A queen sits by the sea, gazing at the ornate, closed cup in her hands.',
    upright: 'Compassion and emotional wisdom. Deep empathy and intuition guide you and the people around you.',
    reversed: 'Insecurity, or giving too much. You take on other people\'s feelings and lose your own.',
    question: 'Whose feelings are you carrying, and are they yours?',
  },
  'King of Cups': {
    image: 'A king sits calmly on a throne floating on a rough sea, holding a cup and a sceptre.',
    upright: 'Emotional balance and calm counsel. You stay steady when feelings run high.',
    reversed: 'Moodiness, or feelings kept locked away. Self-control turns into coldness or manipulation.',
    question: 'Can you stay calm without shutting your feelings out?',
  },

  'Ace of Swords': {
    image: 'A hand from a cloud grips an upright sword crowned with a wreath, high above the mountains.',
    upright: 'A breakthrough and a clear truth. Clarity cuts through confusion, and a decision becomes possible.',
    reversed: 'Confusion, or a harsh word. Clarity is clouded, or the truth is used as a weapon.',
    question: 'What is the plain truth here?',
  },
  'Two of Swords': {
    image: 'A blindfolded woman sits by the sea with two swords crossed over her heart.',
    upright: 'A difficult choice and a stalemate. You are avoiding a decision to keep the peace.',
    reversed: 'Indecision broken, or too much to weigh. The truth comes out, and you have to choose.',
    question: 'What decision are you avoiding by keeping your eyes closed?',
  },
  'Three of Swords': {
    image: 'Three swords pierce a red heart under a grey, rainy sky.',
    upright: 'Heartbreak and a painful truth. Grief or a hard word hurts, and the pain is real.',
    reversed: 'Healing and forgiveness. The pain is easing, and you can begin to let go.',
    question: 'What hurt needs to be acknowledged before it can heal?',
  },
  'Four of Swords': {
    image: 'The effigy of a knight lies on a tomb in a church, hands folded in prayer, with three swords on the wall above.',
    upright: 'Rest and recovery. Withdraw, rebuild your strength and think before you act again.',
    reversed: 'Restlessness, or burnout. Rest is overdue, or you are being pushed back into action too soon.',
    question: 'What would real rest look like for you now?',
  },
  'Five of Swords': {
    image: 'A man smirks as he gathers up swords, while two defeated figures walk away under a stormy sky.',
    upright: 'Conflict, and winning at a cost. Victory may cost more than it is worth, especially between people who matter to each other.',
    reversed: 'Making peace after a fight. Regret, reconciliation, or the chance to move on.',
    question: 'Is winning this worth what it costs?',
  },
  'Six of Swords': {
    image: 'A ferryman poles a boat carrying a woman and a child toward calmer water, six swords standing in the boat.',
    upright: 'Moving on to calmer waters. A difficult transition, but one that leads somewhere better.',
    reversed: 'Unfinished business, or resisting change. You cannot leave yet, or you are taking the trouble with you.',
    question: 'What do you need to leave behind to move on?',
  },
  'Seven of Swords': {
    image: 'A man sneaks away from a camp carrying five swords, leaving two planted behind him.',
    upright: 'Strategy, secrecy or deception. Someone is acting alone, cleverly or dishonestly.',
    reversed: 'Coming clean, or being found out. Secrets surface, and a better plan is needed.',
    question: 'Is something here not being said openly?',
  },
  'Eight of Swords': {
    image: 'A bound and blindfolded woman stands among eight swords, though the way out is open.',
    upright: 'Feeling trapped by your own thoughts. The limits are more in your mind than in the world.',
    reversed: 'Release from limits you set yourself. You begin to see the way out.',
    question: 'What belief is keeping you stuck?',
  },
  'Nine of Swords': {
    image: 'A woman sits up in bed with her face in her hands, nine swords hanging on the dark wall.',
    upright: 'Anxiety and sleepless worry. Fears grow at night, often larger than the reality.',
    reversed: 'Fears easing, or reaching out for help. The worst is in your head, and it is beginning to lift.',
    question: 'What worry would shrink if you shared it?',
  },
  'Ten of Swords': {
    image: 'A man lies face down with ten swords in his back, while dawn breaks on the horizon.',
    upright: 'A painful ending and rock bottom. It is over, and the only way left is up.',
    reversed: 'Recovery: the worst is over. You are getting up, slowly.',
    question: 'What can begin now that this is over?',
  },
  'Page of Swords': {
    image: 'A young figure stands on uneven ground, sword raised, watching the wind and the clouds.',
    upright: 'Curiosity and new ideas. A sharp mind, good questions and alertness serve you.',
    reversed: 'Gossip, or hasty words. Talk without thought causes trouble.',
    question: 'What do you need to find out before you act?',
  },
  'Knight of Swords': {
    image: 'A knight charges at full gallop into a strong wind, his sword raised.',
    upright: 'Fast, determined action. You push ahead with conviction and speed.',
    reversed: 'Rushing in without a plan. Aggression or haste leads to mistakes.',
    question: 'Are you charging toward something, or away from it?',
  },
  'Queen of Swords': {
    image: 'A queen sits upright on a throne among the clouds, her sword raised and one hand held out.',
    upright: 'Clear judgement and honest boundaries. She sees clearly and speaks plainly, from experience.',
    reversed: 'Coldness, or harsh judgement. Bitterness, or a mind that is too critical.',
    question: 'Can you be honest and kind at the same time?',
  },
  'King of Swords': {
    image: 'A king sits facing forward on a throne carved with butterflies, holding an upright sword.',
    upright: 'Authority, intellect and truth. Decisions are made by reason and principle.',
    reversed: 'Abuse of power, or manipulation. Intellect used to control rather than to serve.',
    question: 'Is this decision fair, or only clever?',
  },

  'Ace of Pentacles': {
    image: 'A hand from a cloud offers a golden pentacle above a garden gate that opens onto a path.',
    upright: 'A new opportunity on solid ground. Money, work or health offers a fresh, practical start.',
    reversed: 'A missed chance, or poor planning. The opportunity is real, but the ground is not ready.',
    question: 'What practical first step can you take?',
  },
  'Two of Pentacles': {
    image: 'A young man dances while juggling two pentacles joined by an endless loop, ships riding the waves behind him.',
    upright: 'Juggling priorities and adapting. You are handling many demands with skill and flexibility.',
    reversed: 'Overcommitment, or losing balance. Too much at once, and something will drop.',
    question: 'What could you put down to keep your balance?',
  },
  'Three of Pentacles': {
    image: 'A stonemason works on a cathedral arch while a monk and an architect look on with the plans.',
    upright: 'Teamwork and skilled work. Collaboration and craft build something lasting.',
    reversed: 'Poor teamwork, or sloppy work. Disagreement or a lack of skill undermines the result.',
    question: 'Who do you need on your team, and what can they bring?',
  },
  'Four of Pentacles': {
    image: 'A man clutches a pentacle to his chest, with one on his crown and two under his feet, a city behind him.',
    upright: 'Security, saving and holding on. Stability through control, sometimes at the cost of openness.',
    reversed: 'Greed, or fear of loss. Holding too tightly, or losing what you held.',
    question: 'What are you holding on to out of fear?',
  },
  'Five of Pentacles': {
    image: 'Two ragged figures pass a lit church window in the snow, one of them on crutches.',
    upright: 'Hardship and feeling left out in the cold. Help may be closer than it seems, if you look up.',
    reversed: 'Recovery, and help arriving. The worst of the hardship is passing.',
    question: 'Where could you find help you have not asked for?',
  },
  'Six of Pentacles': {
    image: 'A merchant weighs coins on a scale and gives alms to two kneeling beggars.',
    upright: 'Generosity and fair give-and-take. Sharing resources creates balance.',
    reversed: 'Strings attached, or one-sided giving. Debt, dependence or an imbalance of power.',
    question: 'Is the giving and receiving here fair?',
  },
  'Seven of Pentacles': {
    image: 'A farmer leans on his hoe, looking at seven pentacles growing on a vine.',
    upright: 'Patience and long-term growth. Your effort is maturing; take stock before you harvest.',
    reversed: 'Impatience, or effort with little return. It is time to reconsider where your energy goes.',
    question: 'Is this worth the time it is taking?',
  },
  'Eight of Pentacles': {
    image: 'A craftsman carves pentacles at his bench, with finished ones on display beside him.',
    upright: 'Diligence and mastering a craft. Steady work and practice build real skill.',
    reversed: 'Cutting corners, or lack of focus. Work done without care or meaning.',
    question: 'What skill is worth practising every day?',
  },
  'Nine of Pentacles': {
    image: 'An elegant woman stands in a ripe vineyard with a falcon on her gloved hand.',
    upright: 'Independence and well-earned comfort. Self-sufficiency and the fruits of discipline.',
    reversed: 'Overspending, or comfort that isolates. Security built on appearances.',
    question: 'What have you earned that you can enjoy now?',
  },
  'Ten of Pentacles': {
    image: 'An old man sits with his dogs under an archway, a family and their home behind him.',
    upright: 'Lasting security, family and legacy. Wealth, tradition and what is passed on.',
    reversed: 'Family disputes, or an unstable foundation. Inheritance, money or tradition causes conflict.',
    question: 'What do you want to build that will last?',
  },
  'Page of Pentacles': {
    image: 'A young man stands in a green field, studying the pentacle he holds up before him.',
    upright: 'Study and a practical new start. Learning, a new job or a careful plan.',
    reversed: 'Procrastination, or goals out of reach. Dreams without a plan.',
    question: 'What could you learn that would change your situation?',
  },
  'Knight of Pentacles': {
    image: 'A knight sits still on a heavy black horse, looking at the pentacle in his hand above ploughed fields.',
    upright: 'Steady, reliable progress. Patience and hard work, step by step.',
    reversed: 'Stagnation, or boredom. Routine has turned into a rut.',
    question: 'Is your steady pace still taking you somewhere?',
  },
  'Queen of Pentacles': {
    image: 'A queen sits in a blooming garden with a pentacle in her lap and a rabbit at her feet.',
    upright: 'Practical care and nurturing. Comfort, security, and a well-run home and life.',
    reversed: 'Neglect, or work crowding out life. Care for yourself forgotten.',
    question: 'Who takes care of you while you care for everyone else?',
  },
  'King of Pentacles': {
    image: 'A king sits on a throne carved with bulls, his robe embroidered with grapes, a castle behind him.',
    upright: 'Abundance, security and mastery. Financial and practical success built to last.',
    reversed: 'Materialism, or stubbornness. Wealth or control valued above everything else.',
    question: 'What does real security look like to you?',
  },
};
