export type Door = 'life' | 'markets';

const A = '/landing';

export interface DoorContent {
  headline: [string, string];
  lead: string;
  exampleTitle: string;
  cta: string;
  note: string;
  other: { label: string; path: string };
  screenshot: { src: string; height: number; alt: string; address: string };
  example: { title: string; body: string }[];
  toolsTitle: string;
  horizon: { title: string; body: string }[];
}

export const DOORS: Record<Door, DoorContent> = {
  life: {
    headline: ['For Finance Bros', 'and Astro Girls'],
    lead: 'Read your transits, draw tarot, compare charts with a date and find your Venus line on the map. One Pro subscription covers all four.',
    cta: 'Try it free',
    note: 'Markets adds signals and the Magician bot on desktop.',
    exampleTitle: 'How to read a transit',
    other: { label: 'Markets', path: '/markets' },
    screenshot: { src: `${A}/app-today.jpg`, height: 1424, alt: 'Sample day in Astradia with a Moon transit peaking at 4:54 PM, a daily reading and suggested timings.', address: 'astradia.xyz/today' },
    example: [
      { title: 'Your Moon sign', body: 'The Moon’s position at birth is a clue to what makes you feel at home or puts you on edge.' },
      { title: 'Today’s Moon', body: 'In the example above, today’s Moon forms a tense angle with the Moon in the birth chart. That passing connection is a transit.' },
      { title: 'Why 4:54 PM?', body: 'That’s when the angle is exact. If you’re still dissecting the tone of a two-word text, give it ten minutes before you hit send.' },
    ],
    toolsTitle: 'Explore Astradia',
    horizon: [{ title: 'iPhone App', body: 'Take your chart into Arcana Journey. You’re dealt a tarot hero, today’s transits shape the fight, and a full Moon can bring a wolf to your side.' }],
  },
  markets: {
    headline: ['Market signals', '& the Magician bot'],
    lead: 'Compare Western astrology and Kabbalah signals for crypto, stocks, indices and commodities. Check how past signals performed before exploring the desktop trading bot.',
    exampleTitle: 'Reading the signals side by side',
    cta: 'Market overview',
    note: 'Both are free without an account.',
    other: { label: 'Personal astrology', path: '/' },
    screenshot: { src: `${A}/app-signals.jpg`, height: 1160, alt: 'Sample Western and Kabbalah signals for Bitcoin, Dogecoin and Ether. For Dogecoin, Western says Wait and Kabbalah says Bullish.', address: 'astradia.xyz/signals' },
    example: [
      { title: 'Start with an asset', body: 'Astradia compares each asset’s birth chart with today’s sky. Western astrology and Kabbalah each get a column.' },
      { title: 'Take Dogecoin', body: 'The same asset, the same day. Western astrology says “Wait” while Kabbalah reads “Bullish”. Both signals stay visible.' },
      { title: 'Check the track record', body: 'How would the strategy have fared against buying and holding, after costs? You can check the backtests. A reliable trading advantage has yet to be established.' },
    ],
    toolsTitle: 'Inside Astradia Markets',
    horizon: [
      { title: 'iPhone App', body: 'Keep your watchlist and signals close. When the markets get quiet, take your birth chart into Arcana Journey.' },
      { title: 'Chinese astrology bot', body: 'Compare market timing through BaZi, the Four Pillars of Chinese astrology.' },
    ],
  },
};
