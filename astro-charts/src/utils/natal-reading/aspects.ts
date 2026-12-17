// What two planets mean together in a birth chart. Each pair reads three ways:
// fused (a conjunction), flowing (a trine or sextile) and testing (a square or
// an opposition). A pair the sky can never form one of these ways has no text
// for it: the Sun and Mercury, or the Sun and Venus, only ever meet; Mercury
// and Venus never get further apart than a sextile.

export interface PairReading {
  fused: string;
  flowing?: string;
  testing?: string;
}

/** Keyed "First-Second" in the order Sun, Moon, Mercury … Pluto. */
export const ASPECT_PAIRS: Record<string, PairReading> = {
  'Sun-Moon': {
    fused: 'You were born close to a new moon, so what you want and what you need point the same way. You are focused and determined, and it can be hard for you to see yourself through other people’s eyes.',
    flowing: 'What you want and what you need get along well. You tend to feel at peace with yourself, and that inner ease makes relationships and daily life run more smoothly.',
    testing: 'What you want and what you need often pull in different directions, so you can feel torn between ambition and comfort. Making room for both sides of yourself is where you grow.',
  },
  'Sun-Mercury': {
    fused: 'Your mind and your sense of self are closely linked. You identify with your ideas and speak with conviction. Criticism of your views can feel personal, so it helps to step back before you answer.',
  },
  'Sun-Venus': {
    fused: 'You have natural charm and warmth. You value love, beauty and harmony, and people tend to like you quickly. You may avoid conflict to keep things pleasant, even when a hard talk would help.',
  },
  'Sun-Mars': {
    fused: 'You have strong drive and plenty of energy. You are brave, competitive and ready to act. Your temper can be quick, so give the fire somewhere to go: sport, work or a cause.',
    flowing: 'Your will and your energy work as a team. You act with confidence and get things done without wasting effort. When something needs doing, people look to you.',
    testing: 'You have lots of energy, and it can turn into impatience or conflict. You may push too hard or clash with people. Regular exercise and a clear goal turn this into real power.',
  },
  'Sun-Jupiter': {
    fused: 'You are optimistic, generous and often lucky. You think big and people warm to your confidence. Your risk is overdoing it: too much, too fast, too many promises.',
    flowing: 'Luck and confidence come naturally to you. Opportunities seem to find you, and you bounce back from setbacks. Your generous spirit makes people want to help you.',
    testing: 'You aim high, sometimes too high. You may overestimate what you can do or take on too much at once. Choose your big bets carefully and your optimism becomes a real asset.',
  },
  'Sun-Saturn': {
    fused: 'You are serious, responsible and hard working. You may have felt you had to earn approval, often from a father figure. Success comes slowly for you, and it lasts.',
    flowing: 'You have discipline and staying power. You are practical, reliable and able to build things that last. Older people and those in charge tend to trust you.',
    testing: 'You may doubt yourself or feel held back, perhaps by a strict parent or an early hardship. That pressure builds strength. With time you become your own authority.',
  },
  'Sun-Uranus': {
    fused: 'You are original, independent and a little unpredictable. You need the freedom to be yourself, and you may surprise people with sudden changes. You are often ahead of your time.',
    flowing: 'You express your individuality easily, and people find you refreshing. You are inventive and open to new ideas. Change tends to work in your favour.',
    testing: 'You crave freedom and may rebel against anything that boxes you in. Sudden changes can upset your plans. The key is finding your own path without rejecting everything that came before.',
  },
  'Sun-Neptune': {
    fused: 'You are sensitive, imaginative and compassionate. You may be drawn to art, music, film or a spiritual life. Your sense of who you are can feel fluid, so clear boundaries matter.',
    flowing: 'You have a gift for imagination, intuition and kindness. Creative and spiritual pursuits come naturally. People find you gentle and inspiring.',
    testing: 'You may struggle to see yourself clearly or feel unsure of your direction. You can be idealistic and easily disappointed. Creative work and honest friends help you find your way.',
  },
  'Sun-Pluto': {
    fused: 'You have an intense, powerful personality. You go through deep changes and come back stronger each time. Your will is strong and your presence magnetic.',
    flowing: 'You have real inner strength and the ability to remake your life when you need to. You handle crises well and can lead in hard times. Your power is quiet and steady.',
    testing: 'You may face power struggles, often with people in authority. Life can bring intense challenges. Through them you build enormous resilience and willpower.',
  },
  'Moon-Mercury': {
    fused: 'Your feelings and your thoughts are closely linked. You talk about emotions easily and remember things through how they felt. Criticism can hit you harder than others realise.',
    flowing: 'You express your feelings clearly and understand people well. You have good emotional intelligence and a good memory. People find you easy to talk to.',
    testing: 'Your head and your heart often disagree. You may overthink your feelings or react emotionally to ideas. Writing or talking things through helps you find your balance.',
  },
  'Moon-Venus': {
    fused: 'You are warm, affectionate and gentle. You need love, beauty and harmony to feel good. You have a gift for making people feel cared for.',
    flowing: 'You have a talent for love and friendship. You are kind, charming and generous with your feelings. Relationships tend to bring you comfort.',
    testing: 'You may want more love or comfort than life gives you, and you may look for it in food, shopping or people. Learning to give yourself what you need brings balance.',
  },
  'Moon-Mars': {
    fused: 'Your feelings are strong and quick. You react fast, and you can be fiercely protective. Your temper rises quickly, and so does your courage.',
    flowing: 'You have emotional courage and you act on your feelings. You protect the people you love and respond fast in a crisis. Your energy is honest and direct.',
    testing: 'Your emotions can turn into anger or impatience quickly, and you may feel easily provoked. Exercise and honest talk help you let off steam before it builds up.',
  },
  'Moon-Jupiter': {
    fused: 'You are emotionally generous, warm and optimistic. You give freely, and people feel safe with you. You may overindulge in food or comfort when you need a lift.',
    flowing: 'You have a hopeful, positive nature. You bounce back from disappointment, and support tends to appear when you need it. People like to be around you.',
    testing: 'Your feelings run big, and you may promise more than you can give. When you are low you can overdo comfort, food or spending. Moderation keeps your generosity healthy.',
  },
  'Moon-Saturn': {
    fused: 'You take your feelings seriously and may keep them under tight control. You may have had to grow up early. You are deeply loyal and dependable.',
    flowing: 'You are emotionally steady and reliable. You handle responsibility well, and others can count on you. You build relationships that last.',
    testing: 'You may find it hard to show your feelings or feel lonely at times. Early life may have felt cold or demanding. Letting others support you is part of your healing.',
  },
  'Moon-Uranus': {
    fused: 'Your emotions are lively and unpredictable. You need freedom and space, and you are very independent. Your intuition comes in sudden flashes.',
    flowing: 'You are emotionally open to new experiences and change. You make friends easily and adapt quickly. Your intuition is sharp.',
    testing: 'Your emotions can change suddenly, and you may feel restless or hard to settle. You need freedom even in close relationships. Your task is finding stability that does not feel like a cage.',
  },
  'Moon-Neptune': {
    fused: 'You are extremely sensitive, empathic and intuitive, and you absorb other people’s feelings. Art, music and a spiritual life can be your refuge.',
    flowing: 'You have a gift for empathy and imagination. You understand people without words. Creative and caring work suits you.',
    testing: 'You can be easily overwhelmed or confused by feelings. You may idealise people or escape into daydreams. Clear boundaries and real rest protect your sensitive heart.',
  },
  'Moon-Pluto': {
    fused: 'Your emotions are intense and deep. You feel everything strongly, and you may have lived through emotional upheaval early in life. You have great emotional strength.',
    flowing: 'You have emotional depth and a real ability to heal and change. You understand the feelings people hide. You are strong in a crisis.',
    testing: 'You may feel intense emotions, jealousy or a need for control. Family life early on may have been intense. Letting go and trusting others brings you freedom.',
  },
  'Mercury-Venus': {
    fused: 'You speak with charm and grace. You have a talent for words, art or diplomacy, and people enjoy talking with you.',
    flowing: 'You have a pleasant way with words and a good eye for beauty. Writing, design or negotiation can suit you. You make people feel heard.',
  },
  'Mercury-Mars': {
    fused: 'Your mind is sharp, quick and competitive. You love a debate and speak directly. Your words can cut, so choose them with care.',
    flowing: 'You think and act quickly and decisively. You have mental energy and can argue your case well. You solve problems well under pressure.',
    testing: 'You may be argumentative or speak before you think. Your mind is restless and quick to anger. Debate, sport or a hard problem to solve gives this energy a good outlet.',
  },
  'Mercury-Jupiter': {
    fused: 'You think big and love to learn. You are optimistic, curious and a natural teacher. Details may escape you.',
    flowing: 'You have a broad, positive mind. You learn easily and talk with enthusiasm. Writing, teaching and travel suit you.',
    testing: 'You may overpromise or exaggerate, and your mind can race ahead of the facts. Checking the details keeps your big ideas grounded.',
  },
  'Mercury-Saturn': {
    fused: 'Your mind is serious, careful and thorough. You think before you speak, and your words carry weight. You may be shy or self-critical about how clever you are.',
    flowing: 'You have a disciplined, practical mind. You are good at planning, organising and concentrating. Your judgement is reliable.',
    testing: 'You may doubt your intelligence or fear speaking up. Learning may have felt hard. With practice you become a careful, respected thinker.',
  },
  'Mercury-Uranus': {
    fused: 'Your mind is brilliant, original and fast. You have flashes of insight and unusual ideas. You may be impatient with slower thinkers.',
    flowing: 'You think creatively and quickly. You are open to new ideas and technology, and your intuition and logic work together.',
    testing: 'Your mind can be restless, scattered or rebellious. You may speak abruptly or change your mind suddenly. Your ideas shine when you slow down enough to share them.',
  },
  'Mercury-Neptune': {
    fused: 'Your mind is imaginative, intuitive and poetic. You think in images and feelings, and facts and details can slip away.',
    flowing: 'You have a creative, intuitive mind. Writing, music and art come naturally, and you understand what others feel.',
    testing: 'Your thinking can get foggy, and you are easily distracted. You may misunderstand others or be misled. Writing things down and checking facts helps.',
  },
  'Mercury-Pluto': {
    fused: 'Your mind is penetrating and intense. You see through lies and dig deep, and your words have power.',
    flowing: 'You have a sharp, investigative mind. You understand psychology and hidden motives, and you are very persuasive.',
    testing: 'Your thinking can become obsessive, and arguments can turn into power struggles. Your depth of thought becomes a gift when you use it for research or healing.',
  },
  'Venus-Mars': {
    fused: 'You are passionate, attractive and romantic. Love and desire go hand in hand for you, and you know what you want in a relationship.',
    flowing: 'You balance love and desire well. You are attractive and know how to enjoy a relationship. Your creativity flows.',
    testing: 'Love and desire may pull you in different directions. Relationships can be passionate and stormy. Learning to balance give and take brings harmony.',
  },
  'Venus-Jupiter': {
    fused: 'This is one of the luckiest aspects for love and money. You are generous, charming and popular. Overspending and overindulging are the risks.',
    flowing: 'You attract love, beauty and abundance easily. You are kind and generous, and good things come to you through people.',
    testing: 'You may want too much: love, pleasure, luxury. Overspending or overindulging is a risk. Moderation helps you enjoy life without regrets.',
  },
  'Venus-Saturn': {
    fused: 'You take love seriously and may be cautious or shy in relationships. You may love someone older or find love later in life. Your relationships are built to last.',
    flowing: 'You are loyal, faithful and committed in love. You value stability, and your relationships and finances grow steadily over time.',
    testing: 'You may fear rejection or feel unloved at times. Love may come with delays or responsibilities. Over time you learn to value yourself and find love that lasts.',
  },
  'Venus-Uranus': {
    fused: 'You are drawn to exciting, unusual love. You need freedom in relationships, and love may arrive suddenly.',
    flowing: 'You enjoy unconventional relationships and friendships. You are open-minded and attractive, with original taste.',
    testing: 'Relationships may start and end suddenly. You crave excitement and may fear commitment. A partner who gives you freedom is the key.',
  },
  'Venus-Neptune': {
    fused: 'You are a romantic idealist. You love beauty, art and music, and you dream of a perfect love. Watch out for illusions.',
    flowing: 'You have a gift for art, music and compassion. You love selflessly, and romance feels magical to you.',
    testing: 'You may idealise partners or fall for people who are not available. Disappointment in love is a risk. Seeing people clearly protects your heart.',
  },
  'Venus-Pluto': {
    fused: 'You love intensely and passionately, and relationships change you. Jealousy or obsession can come with feelings this strong.',
    flowing: 'You have deep, life-changing relationships. Your love is loyal and powerful, and you attract people magnetically.',
    testing: 'Love may bring power struggles, jealousy or intense experiences. You may love too much. Trust and letting go bring healing.',
  },
  'Mars-Jupiter': {
    fused: 'You have great energy, enthusiasm and courage. You love adventure and sport, and you may take big risks.',
    flowing: 'Your energy and your luck work together. You succeed through bold action, and you are confident and enthusiastic.',
    testing: 'You may overdo it, take too many risks or overstretch yourself. Your energy is big, so aim it well.',
  },
  'Mars-Saturn': {
    fused: 'You have great endurance and discipline. You work hard and steadily, and frustration can build when progress is slow.',
    flowing: 'You combine energy with discipline. You work hard, keep going and reach long-term goals.',
    testing: 'You may feel blocked or frustrated. Anger may be held in and then break out. Patience and a clear plan turn this into great strength.',
  },
  'Mars-Uranus': {
    fused: 'You are bold, independent and full of sudden energy. You act on impulse and love excitement. Accidents can happen when you rush.',
    flowing: 'You are inventive, brave and quick. You act decisively when change comes, and your drive is original.',
    testing: 'You may be impatient, rebellious or accident-prone, with sudden bursts of anger. Slowing down keeps you safe.',
  },
  'Mars-Neptune': {
    fused: 'Your drive is inspired by ideals and imagination. You may work for a cause or in the arts. Your energy can come and go.',
    flowing: 'You act on inspiration and compassion. You have creative and spiritual drive, and you put real energy into helping others.',
    testing: 'Your energy can be scattered or low, and you may feel unsure about what you want. Clear goals help.',
  },
  'Mars-Pluto': {
    fused: 'You have enormous willpower and intensity. You can achieve almost anything you set your mind to. Power struggles are possible.',
    flowing: 'You have great stamina and determination. You can change a situation through sheer effort, and you are strong under pressure.',
    testing: 'You may face intense conflicts or power struggles, and your anger can be explosive. Channelled into work or sport, this power becomes a force for good.',
  },
  'Jupiter-Saturn': {
    fused: 'You balance optimism with caution and can build big things slowly and wisely. Jupiter and Saturn meet about every twenty years, so you share this with people born around the same time.',
    flowing: 'You have good judgement and a sense of timing. You know when to expand and when to hold back, and your growth is steady.',
    testing: 'You may swing between optimism and caution, or between freedom and duty. Finding the middle is your lesson.',
  },
  'Jupiter-Uranus': {
    fused: 'You get sudden lucky breaks and love your freedom. You are inventive and optimistic.',
    flowing: 'You have luck with new ideas, technology and sudden opportunities.',
    testing: 'You can be restless or take unwise risks. Sudden changes may bring both luck and trouble.',
  },
  'Jupiter-Neptune': {
    fused: 'You are idealistic, compassionate and spiritual, with big dreams.',
    flowing: 'You have a gift for faith, imagination and kindness.',
    testing: 'You may be overly idealistic or easily misled. Keep your feet on the ground.',
  },
  'Jupiter-Pluto': {
    fused: 'You have a strong drive for power and success and can achieve big things.',
    flowing: 'You have the ability to grow through deep change, and you come back from setbacks bigger than before.',
    testing: 'You may push too hard for power or success. Balance ambition with fairness.',
  },
  'Saturn-Uranus': {
    fused: 'You combine tradition with innovation and can build new structures that last.',
    flowing: 'You can bring change in a practical way.',
    testing: 'You may feel torn between security and freedom.',
  },
  'Saturn-Neptune': {
    fused: 'You try to give your dreams a practical shape.',
    flowing: 'You can make your ideals real.',
    testing: 'You may struggle between reality and your dreams.',
  },
  'Saturn-Pluto': {
    fused: 'You have great endurance and the power to rebuild.',
    flowing: 'You can make deep, lasting changes.',
    testing: 'You may face hard times that build great resilience.',
  },
  'Uranus-Neptune': {
    fused: 'You share this with everyone born within a few years of you. Your generation blends technology with imagination and dreams of a world remade by new ideas.',
    flowing: 'You share this with everyone born within a few years of you. Your generation pairs idealism with a talent for invention.',
    testing: 'You share this with everyone born within a few years of you. Your generation feels the pull between new ideas and old dreams, and works to bring them together.',
  },
  'Uranus-Pluto': {
    fused: 'You share this with everyone born within a few years of you. Your generation was born into an era of radical change and carries a drive to transform society.',
    flowing: 'You share this with everyone born within a few years of you. Your generation has a knack for making deep change happen without tearing everything down.',
    testing: 'You share this with everyone born within a few years of you. Your generation grew up amid upheaval and carries a strong drive to reform the world.',
  },
  'Neptune-Pluto': {
    fused: 'You share this with everyone born within a few years of you. It marks the start of a long era of change in what people believe and value.',
    flowing: 'Nearly everyone alive today shares this link, which lasts for decades. It speaks of a long era of change in what people believe and value, more than of you personally.',
    testing: 'You share this with everyone born within a few years of you. It speaks of tension in what your generation believes and values.',
  },
};

/** How each kind of aspect works, in a sentence a newcomer can use. */
export const ASPECT_KIND: Record<string, string> = {
  Conjunction: 'A conjunction means the two planets sit side by side in your chart, so they always act together.',
  Sextile: 'A sextile is a friendly link that pays off when you use it.',
  Trine: 'A trine is an easy, natural link. It works without effort, so easily that you may take it for granted.',
  Square: 'A square is a tense link. It creates friction that pushes you to act, and working it out builds real strength.',
  Opposition: 'An opposition pulls between two sides of your life. You often meet it through other people, and balance is the answer.',
};

/** Being born with a planet retrograde. The Sun and Moon never are. */
export const RETROGRADE_AT_BIRTH: Record<string, string> = {
  Mercury: 'Mercury was retrograde when you were born, so you think things over more than most. You often see what others missed on a second look, and you learn best by going back over things in your own time.',
  Venus: 'Venus was retrograde when you were born, which is fairly rare. You take time to trust in love, your taste is your own, and old relationships often come back to teach you something.',
  Mars: 'Mars was retrograde when you were born, so your drive works from the inside. You are slow to anger and quick to plan, and you act best once you have thought a move through.',
  Jupiter: 'Jupiter was retrograde when you were born, so your growth comes from inner faith more than outside luck. Your beliefs are your own, worked out by thinking for yourself.',
  Saturn: 'Saturn was retrograde when you were born, so you set your own standards and can be your own toughest critic. You learn self-discipline from the inside out.',
  Uranus: 'Uranus was retrograde when you were born, as it is for about four people in ten. Your rebel side works inwardly, changing how you think before it changes how you live.',
  Neptune: 'Neptune was retrograde when you were born, as it is for nearly half of everyone. Your dreams and your spiritual life are private and turned inward.',
  Pluto: 'Pluto was retrograde when you were born, as it is for nearly half of everyone. Your deepest changes happen quietly, inside, before anyone else sees them.',
};
