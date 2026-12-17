import { TAB_TO_PATH, type TabType } from '../../redesign/shell/nav';
import { planFor } from '../../utils/feature-access';
import { dailyChallengePath } from '../your-day/challenge';

type Art = 'king' | 'hermit' | 'magician' | 'wheel' | 'globe' | 'merchant';
type Destination = Exclude<TabType, 'with' | 'upgrade'> | 'challenge' | 'briefing' | 'hermetic' | 'journey';

function destination(id: Destination) {
  switch (id) {
    case 'challenge': return { path: dailyChallengePath, access: 'Free' };
    case 'journey': return { path: '#iphone', access: 'iPhone beta' };
    case 'briefing': return { path: TAB_TO_PATH.personal, access: 'Pro' };
    case 'hermetic': return { path: TAB_TO_PATH.wellbeing + '?journal=hermetic', access: 'Pro' };
    case 'tarot':
    case 'personal': return { path: TAB_TO_PATH[id], access: 'Free + Pro' };
    case 'dashboard': return { path: TAB_TO_PATH.dashboard, access: 'Free account' };
    case 'clanker':
    case 'manual-trade': return { path: TAB_TO_PATH[id], access: 'Markets · Desktop' };
    default: {
      const plan = planFor(id);
      return { path: TAB_TO_PATH[id], access: plan === 'markets' ? 'Markets' : plan === 'pro' ? 'Pro' : 'Free' };
    }
  }
}

function feature(id: Destination, art: Art, title: string, body: string, action: string) {
  return { id, art, title, body, action, ...destination(id) };
}

/** Both homepages use the same deck. A topic moves to its first card.
 * The previous and next cards always stay in reach across topic boundaries. */
export const collections = [
  {
    label: 'Tarot & Oracle',
    cards: [
      feature('tarot', 'magician', 'Tarot readings',
        'Four spreads are free, including both Moon readings. Pro opens all 12, from a Celtic Cross to a look at the year ahead.', 'Draw a card'),
      feature('birthcards', 'wheel', 'Birth cards',
        'Which Major Arcana follow you through life? Turn your birth date into tarot cards and read what they mean together.', 'Find my birth cards'),
      feature('oracle', 'hermit', 'Oracle',
        'Look at love, career or wealth through Western and Vedic astrology. See where the two readings of your chart agree.', 'Explore the Oracle'),
      feature('journey', 'king', 'Arcana Journey',
        'Play as a tarot hero on iPhone. Today’s transits change the fight as you travel through Arcana, Kabbalah and the Kybalion.', 'See the iPhone game'),
    ],
  },
  {
    label: 'Your day',
    cards: [
      feature('today', 'globe', 'Daily readings',
        'See which transit matters today, when it peaks and why it made the cut. Arrange your day around the readings you follow.', 'See my day'),
      feature('mycalendar', 'wheel', 'Personal calendar',
        'Pick a date to see the planets moving through your chart. Look a few days ahead or revisit a day you remember well.', 'Open the calendar'),
      feature('briefing', 'hermit', 'Voice briefing',
        'Press play at the top of your birth chart to hear your daily reading. The transcript is there if you miss a detail.', 'Open my chart'),
      feature('wellbeing', 'king', 'Wellbeing & sleep',
        'Record your mood, energy and sleep in a private diary. Revisit your entries alongside the lunar calendar.', 'Open wellbeing'),
      feature('hermetic', 'magician', 'Hermetic journal',
        'Follow one of the seven principles of the Kybalion each day. Try the practice, then write down what you noticed.', 'Open the Hermetic journal'),
      feature('challenge', 'merchant', 'Chart challenge',
        'How well do you know your chart? Answer today’s question, read the explanation and send the challenge to a friend.', 'Try today’s challenge'),
    ],
  },
  {
    label: 'Charts & people',
    cards: [
      feature('personal', 'king', 'Birth chart',
        'See your rising sign, houses and current aspects for free. Pro explains how today’s transits interact with your birth chart.', 'Open my birth chart'),
      feature('dashboard', 'wheel', 'Friends & synastry',
        'Add a friend, visit their profile and leave a note on their wall. Open your two charts together for a synastry reading.', 'Find friends'),
      feature('compare', 'hermit', 'Compare charts',
        'Compare two birth charts without a friend request. Start with Mercury for communication or Venus for affection.', 'Compare two charts'),
      feature('astromap', 'globe', 'Astro map',
        'Lisbon or Tokyo? Trace your planetary lines across the world and read what each place brings out in your birth chart.', 'Explore my map'),
      feature('astromap-live', 'magician', 'Live sky map',
        'See where the planets are rising, setting or crossing the meridian around the world right now.', 'See the live sky'),
    ],
  },
  {
    label: 'Traditions',
    cards: [
      feature('kabbalah', 'wheel', 'Kabbalah',
        'Find the seven planets of your birth chart on the Tree of Life. Explore the qualities associated with each sphere.', 'Read my Tree of Life'),
      feature('chinese', 'merchant', 'Chinese astrology',
        'Your zodiac animal tells part of the story. Read your four BaZi pillars and see the balance of the five elements.', 'See my Four Pillars'),
      feature('medical', 'hermit', 'Medical astrology',
        'Explore traditional ideas about temperament, the sixth house and the symbolism of the body. For reflection only.', 'Explore the tradition'),
      feature('native', 'globe', 'Earth Astrology',
        'Find your birth totem, elemental clan and direction on the medicine wheel described by Sun Bear and Wabun Wind.', 'Find my totem'),
    ],
  },
  {
    label: 'Markets',
    cards: [
      feature('signals', 'merchant', 'Market signals',
        'Compare Western and Kabbalah signals for one asset. See the transits behind the reading, check past results and explore the Magician bot.', 'View signals'),
      feature('market', 'wheel', 'Market overview',
        'Start with the wider market. See the general outlook before opening the chart for a particular asset.', 'See the overview'),
      feature('backtest', 'king', 'Backtests',
        'Would buying and holding have done better? Compare past strategies over the same dates and see the effect of costs.', 'Check past results'),
      feature('found', 'globe', 'Asset birth charts',
        'What did the sky look like when an asset began? Open its first chart and follow the transits touching it today.', 'Browse asset charts'),
      feature('commodities', 'hermit', 'Commodities',
        'Choose a commodity and put its price history beside the planetary movements for the same period.', 'Open commodities'),
      feature('trump', 'king', 'Trump analysis',
        'See Donald Trump’s birth chart and current transits alongside Astradia’s interpretation of market events.', 'View the analysis'),
    ],
  },
  {
    label: 'Trading',
    cards: [
      feature('clanker', 'magician', 'The Magician bot',
        'On desktop, choose the assets and signal strategy the bot can trade. Automated trading can lose money.', 'Explore the bot'),
      feature('manual-trade', 'merchant', 'Manual trading',
        'Place your own spot and perpetual orders on desktop. You can leave the bot switched off.', 'Open manual trading'),
      feature('crypto', 'globe', 'Crypto charts',
        'Follow a crypto asset’s price and chart together. Switch assets to compare how the same sky looks from a different starting date.', 'Browse crypto charts'),
      feature('comparison', 'wheel', 'Your chart vs crypto',
        'Place your natal chart beside a crypto asset’s chart. Look for aspects between your planets and the asset’s.', 'Compare with crypto'),
      feature('custom', 'king', 'Custom crypto',
        'Have a token in mind? Enter its launch details to calculate a chart for the moment it began.', 'Add a custom asset'),
    ],
  },
];

export const deck = collections.flatMap(group => group.cards);

export function searchCollections(query: string) {
  const words = query.toLowerCase().trim().split(/\s+/);
  if (!words[0]) return collections;
  return collections.map(group => ({
    ...group,
    cards: group.cards.filter(card => {
      const text = [group.label, card.title, card.body, card.access].join(' ').toLowerCase();
      return words.every(word => ['free', 'pro', 'markets'].includes(word)
        ? card.access.toLowerCase().split(' + ').some(tier => tier.startsWith(word))
        : text.includes(word));
    }),
  })).filter(group => group.cards.length > 0);
}
