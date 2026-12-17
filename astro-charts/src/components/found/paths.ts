/** The calculators people find by searching. Their texts are the server's (pages.rs); the test checks that both know the same. */
export const CALCULATORS = [
  '/birth-chart-calculator',
  '/rising-sign-calculator',
  '/moon-sign-calculator',
  '/astrocartography-map',
  '/bazi-calculator',
  '/chinese-zodiac-calculator',
  '/tarot-birth-card-calculator',
  '/tarot-spreads-online',
  '/kabbalah-birth-chart',
  '/medical-astrology-chart',
  '/daily-horoscope-by-birth-chart',
  '/synastry-calculator',
] as const;

/** Whether a path is a page found by searching: a calculator, or a market's birth chart. */
export function isFoundPath(path: string): boolean {
  const clean = path.toLowerCase().replace(/\/+$/, '');
  return (CALCULATORS as readonly string[]).includes(clean) || /^\/birth-charts(\/[a-z0-9-]+)?$/.test(clean);
}
