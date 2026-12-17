import type { Plan } from './plans';

/** Free access includes personal discovery (the astro map, tarot and comparing charts too), backtest research, social features and the pages found by searching. */
const FREE_TABS = new Set(['today', 'market','personal', 'kabbalah', 'chinese', 'native', 'astromap', 'tarot', 'birthcards', 'backtest', 'dashboard', 'compare', 'with', 'found']);

/** What is about the person is part of Pro, and everything else that is paid is about the assets. */
const PRO_TABS = new Set(['medical', 'mycalendar', 'wellbeing', 'astromap-live', 'oracle', 'upgrade']);

export function isFreeTab(tab: string): boolean {
  return FREE_TABS.has(tab);
}

/** The plan a screen is part of. `null` for a free one. */
export function planFor(tab: string): Plan | null {
  if (isFreeTab(tab)) return null;
  return PRO_TABS.has(tab) ? 'pro' : 'markets';
}

/** Whether a widget saved on a member's page may show: what is about the assets needs Markets. */
export function canUseWidget(type: string, markets: boolean): boolean {
  return markets || ['personal-today', 'transits', 'kabbalah-basics'].includes(type);
}
