import type { IconName } from '../ui/Icon';

/** Every screen inside the app. (The landing page is separate and untouched.) */
export type TabType =
  | 'today'
  | 'personal'
  | 'crypto'
  | 'trump'
  | 'market'
  | 'signals'
  | 'commodities'
  | 'custom'
  | 'clanker'
  | 'manual-trade'
  | 'backtest'
  | 'comparison'
  | 'astromap'
  | 'astromap-live'
  | 'mycalendar'
  | 'kabbalah'
  | 'chinese'
  | 'medical'
  | 'native'
  | 'oracle'
  | 'dashboard'
  | 'upgrade'
  | 'wellbeing'
  | 'tarot'
  | 'birthcards'
  | 'compare'
  /** A member's link to compare charts with (`/with/…`). */
  | 'with'
  /** A page found by searching (the calculators, the markets' birth charts). */
  | 'found';

/** Canonical destinations shared by the app and welcome deck. */
export const TAB_TO_PATH: Record<TabType, string> = {
  today: '/today',
  wellbeing: '/wellbeing',
  tarot: '/tarot',
  birthcards: '/birth-cards',
  compare: '/compare',
  // Both are reached by their own addresses: a member's link, and a page found by searching.
  with: '/compare',
  found: '/birth-charts',
  upgrade: '/upgrade',
  market: '/market',
  signals: '/signals',
  backtest: '/backtest',
  crypto: '/crypto',
  comparison: '/comparison',
  commodities: '/commodities',
  trump: '/trump',
  custom: '/custom',
  personal: '/personal',
  clanker: '/clanker',
  'manual-trade': '/manual-trade',
  astromap: '/astromap',
  'astromap-live': '/astromap-live',
  mycalendar: '/calendar',
  kabbalah: '/kabbalah',
  chinese: '/chinese',
  medical: '/medical',
  native: '/native-american',
  oracle: '/oracle',
  dashboard: '/dashboard',
};

export interface NavItem {
  id: TabType;
  label: string;
  /** Shorter label for the phone tab bar. */
  short?: string;
  icon: IconName;
}

export interface NavGroup {
  id: string;
  label: string;
  /** Sidebar name after the quick links are taken out. */
  more?: string;
  items: NavItem[];
}

/**
 * The information architecture of the redesign: grouped by what a member is
 * doing, not by free versus paid. An item the member has not paid for
 * carries the name of its plan instead of a padlock on every row.
 */
export const NAV_GROUPS: NavGroup[] = [
  {
    id: 'day',
    label: 'Daily life',
    more: 'Calendar & journal',
    items: [
      { id: 'today', label: 'Your day', short: 'Today', icon: 'sun' },
      { id: 'mycalendar', label: 'Calendar', icon: 'calendar' },
      { id: 'wellbeing', label: 'Wellbeing', icon: 'wellbeing' },
    ],
  },
  {
    id: 'you',
    label: 'Your chart',
    more: 'Chart traditions',
    items: [
      { id: 'personal', label: 'Natal chart', short: 'Chart', icon: 'natal' },
      { id: 'kabbalah', label: 'Kabbalah', icon: 'kabbalah' },
      { id: 'chinese', label: 'Chinese astrology', short: 'Chinese', icon: 'chinese' },
      { id: 'medical', label: 'Medical astrology', short: 'Medical', icon: 'medical' },
      { id: 'native', label: 'Earth Astrology', short: 'Earth', icon: 'native' },
    ],
  },
  {
    id: 'readings',
    label: 'Readings & maps',
    items: [
      { id: 'tarot', label: 'Tarot', icon: 'tarot' },
      { id: 'birthcards', label: 'Birth cards', icon: 'cards' },
      { id: 'oracle', label: 'Oracle', icon: 'oracle' },
      { id: 'astromap', label: 'Astro map', icon: 'map' },
      { id: 'astromap-live', label: 'Live sky map', icon: 'sky' },
    ],
  },
  {
    id: 'people',
    label: 'People',
    items: [
      { id: 'dashboard', label: 'Friends & synastry', short: 'Friends', icon: 'friends' },
      { id: 'compare', label: 'Compare charts', short: 'Compare', icon: 'compare' },
    ],
  },
  {
    id: 'markets',
    label: 'Markets',
    more: 'Market research',
    items: [
      { id: 'market', label: 'Market overview', short: 'Markets', icon: 'markets' },
      { id: 'signals', label: 'Signals', icon: 'signals' },
      { id: 'backtest', label: 'Backtest', icon: 'backtest' },
      { id: 'crypto', label: 'Crypto charts', icon: 'crypto' },
      { id: 'commodities', label: 'Commodities', icon: 'commodities' },
      { id: 'comparison', label: 'Your chart vs crypto', short: 'You vs crypto', icon: 'comparison' },
      { id: 'custom', label: 'Custom crypto', icon: 'custom' },
      { id: 'trump', label: 'Trump analysis', icon: 'politics' },
    ],
  },
  {
    id: 'trading',
    label: 'Trading',
    items: [
      { id: 'clanker', label: 'The Magician bot', icon: 'bot' },
      { id: 'manual-trade', label: 'Trade', icon: 'trade' },
    ],
  },
];

export const ALL_ITEMS: NavItem[] = NAV_GROUPS.flatMap((group) => group.items);

/** The phone's tab bar: the four places members go most, then "More". */
export const PHONE_TABS: TabType[] = ['today', 'personal', 'market', 'dashboard'];

export function groupOf(tab: TabType): NavGroup | undefined {
  return NAV_GROUPS.find((group) => group.items.some((item) => item.id === tab));
}

export function itemOf(tab: TabType): NavItem | undefined {
  return ALL_ITEMS.find((item) => item.id === tab);
}

// Shortcuts stay in the same order on every account, even with no paid plan.
export const SHORTCUTS: TabType[] = ['today', 'personal', 'tarot', 'market', 'signals'];

const SEARCH_TERMS: Partial<Record<TabType, string>> = {
  today: 'today transits horoscope',
  personal: 'birth chart planets houses aspects voice briefing',
  kabbalah: 'tree of life sefirot',
  chinese: 'bazi four pillars zodiac',
  native: 'medicine wheel totem',
  astromap: 'astrocartography places locations',
  wellbeing: 'journal diary sleep mood hermetic kybalion',
  mycalendar: 'dates transits lunar',
  dashboard: 'people compatibility social',
  compare: 'synastry compatibility',
  signals: 'market assets bitcoin ethereum stocks indices',
  backtest: 'backtests history results',
  clanker: 'automated trading bot',
  'manual-trade': 'manual trading orders',
};

export function findTools(query: string) {
  const words = query.toLowerCase().trim().split(/\s+/);
  if (!words[0]) return NAV_GROUPS;
  return NAV_GROUPS.map(group => ({
    ...group,
    items: group.items.filter(item => {
      const match = [group.label, item.label, item.short, SEARCH_TERMS[item.id]].join(' ').toLowerCase();
      return words.every(word => match.includes(word));
    }),
  })).filter(group => group.items.length > 0);
}
