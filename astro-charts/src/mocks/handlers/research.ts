import type { MockRoute } from '../fetch';

// Mock answers for: Backtest, your chart vs crypto, custom crypto and Trump analysis.
// Shapes follow the types in src/utils and src/hooks. Backtest reads its curves
// from src/data/public-curves and needs no route.
//
// TODO(redesign): every route in this file is mock data. Delete the file when
// porting; the real answers come from server/routes/analysis.ts and
// server/routes/bot-internal.ts.

/* ── Scores ─────────────────────────────────────────────────────────────────
 * One fixed reading per asset, so every screen that asks agrees with the
 * others. Coins the table does not know get a steady reading from their name. */

interface Reading {
  action: string;
  confidence: number;
  direction: number;
  risk: string;
  yourLuck: number;
  bullish: number;
  bearish: number;
  volatility: number;
  outlook: 'bullish' | 'bearish' | 'neutral' | 'volatile';
  background?: 'BULLISH' | 'BEARISH' | 'MIXED';
  natal?: Array<[planet: string, aspect: string, natalPoint: string, house: number, text: string]>;
}

const READINGS: Record<string, Reading> = {
  BTC: {
    action: 'LONG', confidence: 72, direction: 38, risk: 'LEVERAGE', yourLuck: 12, bullish: 64, bearish: 26, volatility: 31, outlook: 'bullish', background: 'BULLISH',
    natal: [
      ['Jupiter', 'trine', 'Sun', 2, 'Jupiter crosses Bitcoin’s 2nd house of value and trines its Capricorn Sun: buyers find reasons to hold.'],
      ['Saturn', 'square', 'Venus', 8, 'Saturn squares natal Venus from the 8th house: leverage gets expensive, and forced sellers appear on dips.'],
    ],
  },
  ETH: {
    action: 'WAIT', confidence: 41, direction: 6, risk: 'SMALL', yourLuck: -4, bullish: 44, bearish: 38, volatility: 29, outlook: 'neutral', background: 'MIXED',
    natal: [['Mercury', 'sextile', 'Mars', 11, 'Mercury sextiles natal Mars in the 11th: upgrades and community news move the price more than macro does.']],
  },
  ZEC: {
    action: 'SHORT', confidence: 63, direction: -29, risk: 'SPOT', yourLuck: -9, bullish: 22, bearish: 51, volatility: 37, outlook: 'bearish', background: 'BEARISH',
    natal: [['Pluto', 'opposition', 'Moon', 8, 'Pluto opposes Zcash’s natal Moon across the 2nd and 8th: holders are tested, privacy rules weigh on demand.']],
  },
  HYPE: {
    action: 'BUY DIP', confidence: 58, direction: 21, risk: 'SMALL', yourLuck: 7, bullish: 49, bearish: 28, volatility: 44, outlook: 'volatile', background: 'BULLISH',
    natal: [['Uranus', 'conjunction', 'Jupiter', 11, 'Uranus sits on Hyperliquid’s natal Jupiter: sharp moves both ways, with the trend still up.']],
  },
  SOL: { action: 'LONG', confidence: 61, direction: 26, risk: 'SPOT', yourLuck: 5, bullish: 55, bearish: 29, volatility: 35, outlook: 'bullish', background: 'BULLISH' },
  DOGE: { action: 'WAIT', confidence: 35, direction: -4, risk: 'NONE', yourLuck: -2, bullish: 33, bearish: 37, volatility: 41, outlook: 'volatile', background: 'MIXED' },
  XRP: { action: 'NO TRADE', confidence: 22, direction: -2, risk: 'NONE', yourLuck: 1, bullish: 30, bearish: 32, volatility: 18, outlook: 'neutral' },
  LTC: { action: 'WAIT', confidence: 38, direction: 9, risk: 'SMALL', yourLuck: 3, bullish: 41, bearish: 32, volatility: 22, outlook: 'neutral', background: 'MIXED' },
  GOLD: {
    action: 'LONG', confidence: 66, direction: 24, risk: 'SPOT', yourLuck: 10, bullish: 52, bearish: 28, volatility: 19, outlook: 'bullish', background: 'BULLISH',
    natal: [['Sun', 'trine', 'Jupiter', 2, 'The Sun trines gold’s natal Jupiter in the 2nd: safe-haven buying has the sky behind it.']],
  },
  SILVER: { action: 'WAIT', confidence: 39, direction: 11, risk: 'SMALL', yourLuck: 4, bullish: 40, bearish: 29, volatility: 33, outlook: 'neutral', background: 'MIXED' },
  OIL: {
    action: 'SHORT', confidence: 57, direction: -33, risk: 'SPOT', yourLuck: -6, bullish: 21, bearish: 54, volatility: 46, outlook: 'bearish', background: 'BEARISH',
    natal: [['Neptune', 'square', 'Sun', 8, 'Neptune squares oil’s natal Sun from the 8th: supply stories blur, and rallies fade.']],
  },
  PERSONAL: { action: 'WAIT', confidence: 48, direction: 18, risk: 'SMALL', yourLuck: 18, bullish: 52, bearish: 34, volatility: 26, outlook: 'bullish' },
};

const ACTIONS = ['LONG', 'WAIT', 'SHORT', 'BUY DIP', 'NO TRADE'] as const;

function readingFor(symbol: string): Reading {
  const known = READINGS[symbol.toUpperCase()];
  if (known) return known;
  let h = 7;
  for (const ch of symbol.toUpperCase()) h = (h * 31 + ch.charCodeAt(0)) % 9973;
  const direction = (h % 61) - 30;
  const action = ACTIONS[h % ACTIONS.length];
  return {
    action,
    confidence: 30 + (h % 40),
    direction,
    risk: action === 'NO TRADE' ? 'NONE' : h % 2 ? 'SMALL' : 'SPOT',
    yourLuck: (h % 21) - 10,
    bullish: 30 + Math.max(0, direction),
    bearish: 30 + Math.max(0, -direction),
    volatility: 18 + (h % 30),
    outlook: direction > 10 ? 'bullish' : direction < -10 ? 'bearish' : 'neutral',
    background: direction > 10 ? 'BULLISH' : direction < -10 ? 'BEARISH' : 'MIXED',
  };
}

const natalReadings = (r: Reading) =>
  (r.natal ?? []).map(([planet, aspect, point, house, text]) => ({
    indicator: `${planet} ${aspect} natal ${point} (house ${house}): natal house and aspect context`,
    description: text,
  }));

/** POST /analysis/natal-transit-scores-batch — the visitor preview, the synastry
 * weights on "Your chart vs crypto", and the outlook cards all read this. */
function scoreBatch(body: unknown) {
  const assets = (body as { assets?: Array<{ symbol?: string }> } | undefined)?.assets ?? [];
  const results: Record<string, unknown> = {};
  for (const { symbol } of assets) {
    if (!symbol) continue;
    const r = readingFor(symbol);
    results[symbol] = {
      success: true,
      action: r.action,
      confidence: r.confidence,
      direction: r.direction,
      scoringVersion: 'revised-2026.10',
      evidenceStatus: 'experimental',
      forecastHorizon: '1-3 days',
      confidenceKind: 'size-tier',
      risk: r.risk,
      yourLuck: r.yourLuck,
      transitScore: r.direction,
      synastryScore: 50 + r.yourLuck * 2,
      bullishScore: r.bullish,
      bearishScore: r.bearish,
      volatilityScore: r.volatility,
      netScore: r.bullish - r.bearish,
      natalNetScore: Math.round((r.bullish - r.bearish) * 0.6),
      outlook: r.outlook,
      indicators: natalReadings(r).map((reading) => ({ ...reading, impact: r.direction >= 0 ? 'BULLISH' : 'BEARISH' })),
    };
  }
  return { success: true, results };
}

/* ── Trump analysis ─────────────────────────────────────────────────────────
 * A fixed, made-up reading. How the server builds the real one from the live
 * transits to his chart is WITHHELD FROM THE PUBLIC SOURCE. */

function trumpImpact() {
  return {
    success: true,
    bullishFactors: ['A supportive contact to his chart: an easier tone in policy talk.', 'Two soft aspects in all.'],
    bearishFactors: ['A testing contact to his chart: firmer words on trade.', 'One hard aspect in all.'],
    volatilityFactors: ['A restless sky around his chart: expect a surprise announcement.'],
    overallSentiment: 10,
    hardWeightedScore: 20,
    softWeightedScore: 30,
    netScore: 10,
    sectorPredictions: {
      stocks: 'Mixed signals - wait for clarity',
      crypto: 'Risk appetite may favor crypto',
      gold: 'Less demand for safety - neutral',
      usd: 'Policy-dependent - watch announcements',
    },
  };
}

/* ── Custom coins kept with the account ─────────────────────────────────────
 * The member saved two coins on another device; adding and removing works
 * for the session. */

const accountCoins: Array<{ symbol: string; name: string; birthDate: string; latitude: number; longitude: number }> = [
  { symbol: 'SOL', name: 'Solana', birthDate: '2020-03-16T00:00:00.000Z', latitude: 37.7749, longitude: -122.4194 },
  { symbol: 'LTC', name: 'Litecoin', birthDate: '2011-10-07T07:31:05.000Z', latitude: 37.7749, longitude: -122.4194 },
];

function saveCustomAsset(body: unknown) {
  const coin = body as { symbol?: string; name?: string; birthDate?: string; latitude?: number; longitude?: number } | undefined;
  if (!coin?.symbol || !coin.birthDate) return { success: false, error: 'Missing symbol or birth date' };
  const symbol = coin.symbol.toUpperCase();
  const index = accountCoins.findIndex((c) => c.symbol === symbol);
  const next = { symbol, name: coin.name ?? symbol, birthDate: coin.birthDate, latitude: coin.latitude ?? 0, longitude: coin.longitude ?? 0 };
  if (index >= 0) accountCoins[index] = next;
  else accountCoins.push(next);
  return { success: true, symbol };
}

function removeCustomAsset(path: string) {
  const symbol = decodeURIComponent(path.split('/').pop() ?? '').toUpperCase();
  const index = accountCoins.findIndex((c) => c.symbol === symbol);
  if (index >= 0) accountCoins.splice(index, 1);
  return { success: true };
}

export const researchRoutes: MockRoute[] = [
  // TODO(redesign): scores for every asset the app asks about, from the table above.
  { method: 'POST', path: '/analysis/natal-transit-scores-batch', handler: ({ body }) => scoreBatch(body) },
  // TODO(redesign): Trump's market impact, a fixed reading.
  { method: 'POST', path: '/analysis/trump-market-impact', handler: () => trumpImpact() },
  // TODO(redesign): the member's custom coins, kept in memory for the session.
  { method: 'GET', path: '/bot-internal/custom-assets', handler: () => ({ success: true, coins: accountCoins }) },
  { method: 'POST', path: '/bot-internal/custom-asset', handler: ({ body }) => saveCustomAsset(body) },
  { method: 'DELETE', path: /^\/bot-internal\/custom-asset\/[^/]+$/, handler: ({ path }) => removeCustomAsset(path) },
];
