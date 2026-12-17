import type { MockRoute } from '../fetch';
import type { AnalysisInput, AnalysisResponse, FutureTransitsResponse, TrackBucket, TrackRecord, WeightedIndicator } from '../../utils/api';
import type { ServerSignal, SignalScores } from '../../utils/bot-signal';

// Mock answers for: Market overview, crypto charts and commodities (analysis/calculate, track-record, bot-internal signals and future transits).
// Shapes follow the types in src/utils and src/hooks.

/* ── /analysis/calculate ──────────────────────────────────────────────────────
 * TODO(redesign): the weighted market reading is computed by the server from
 * the sky it holds. This answers with a fixed reading for late November 2026
 * (Saturn, Uranus and Neptune retrograde, Jupiter in Leo, a waning Moon) and
 * reacts to the two display hints the page sends. Every weight is the mock's
 * own, made up for the page. */
function weightedAnalysis(input: AnalysisInput | undefined): AnalysisResponse {
  const indicators: WeightedIndicator[] = [];
  if (input?.bradleySiderograph?.nearTurningPoint) {
    indicators.push({
      indicator: 'Bradley turning point within a week',
      weight: 8,
      impact: 'VOLATILE',
      importance: 'CRITICAL',
      description: 'The siderograph turns in the next few days. Turning points often bring a change of trend within three days either side.',
    });
  }
  indicators.push(
    {
      indicator: 'Jupiter direct in Leo',
      weight: 6,
      impact: 'BULLISH',
      importance: 'HIGH',
      description: 'Jupiter in a fire sign favours confidence and risk appetite, most of all in assets with a strong story behind them.',
    },
    {
      indicator: 'Saturn retrograde',
      weight: 4,
      impact: 'BEARISH',
      importance: 'HIGH',
      description: 'Saturn moves backward until mid December. Credit tightens and markets tend to reprice risk slowly before they move on.',
    },
    {
      indicator: 'Uranus retrograde in Gemini',
      weight: 5,
      impact: 'VOLATILE',
      importance: 'HIGH',
      description: 'Uranus backing through Gemini favours sudden reversals in technology and crypto. Moves that start fast tend to fade fast.',
    },
  );
  const fib = input?.fibonacciPlanetary?.activeFibSignals?.[0];
  if (fib) {
    const planet = fib.replace(/[\u2600-\u26FF]/g, '').replace(/\uFE0E|\uFE0F/g, '').trim().split(' ')[0] || 'Venus';
    indicators.push({
      indicator: `${planet} at a golden-ratio angle`,
      weight: 3,
      impact: 'BULLISH',
      importance: 'MODERATE',
      description: `${planet} sits at a Fibonacci angle to the Sun. Traders read this as a window for steady inflows rather than a breakout.`,
    });
  }
  indicators.push(
    {
      indicator: 'Neptune retrograde',
      weight: 3,
      impact: 'BEARISH',
      importance: 'MODERATE',
      description: 'Neptune retrograde clears illusions. Stories that ran ahead of the numbers tend to lose some air.',
    },
    {
      indicator: 'Waning gibbous Moon',
      weight: 2,
      impact: 'NEUTRAL',
      importance: 'LOW',
      description: 'The distribution part of the lunar cycle: a time to review positions and take some profit.',
    },
    {
      indicator: 'Moon active, not void of course',
      weight: 1,
      impact: 'NEUTRAL',
      importance: 'LOW',
      description: 'The Moon is still making aspects, so trades opened now carry no void-of-course penalty.',
    },
  );

  const total = (impact: WeightedIndicator['impact']) => indicators.filter((i) => i.impact === impact).reduce((sum, i) => sum + i.weight, 0);
  const bullish = total('BULLISH');
  const bearish = total('BEARISH');
  const volatile = total('VOLATILE');
  const dominantSignal = volatile >= Math.max(bullish, bearish) ? 'VOLATILE' : bullish > bearish ? 'BULLISH' : bearish > bullish ? 'BEARISH' : 'NEUTRAL';
  return {
    success: true,
    weightedIndicators: {
      indicators,
      totalBullishWeight: bullish,
      totalBearishWeight: bearish,
      totalVolatileWeight: volatile,
      netScore: bullish - bearish,
      dominantSignal,
    },
    overallCaution: dominantSignal === 'VOLATILE' ? 'MODERATE' : 'LOW',
    summary:
      dominantSignal === 'VOLATILE'
        ? 'A restless sky with a slight lean to the upside. The Bradley turning point is close, so expect a change of pace within days and keep positions modest.'
        : 'A steadier sky with a slight lean to the upside. Retrograde Saturn still asks for patience with new risk.',
    outlook: dominantSignal.toLowerCase() as AnalysisResponse['outlook'],
  };
}

/* ── /bot-internal/my-signals ─────────────────────────────────────────────────
 * TODO(redesign): the bot's selected strategy and its latest decision per coin.
 * The bot trades the four coins; gold, silver and oil have no rules in the
 * strategy, so they come back blocked with another engine's reading beside
 * them, which is what the live server sends for an asset the bot does not trade. */
type MockReading = { action: string; confidence: number; risk: string; scores: SignalScores; targetExposure?: number | null };

const BOT_READINGS: Record<string, MockReading> = {
  BTC: {
    action: 'LONG', confidence: 64, risk: 'SPOT', targetExposure: 0.5,
    scores: {
      bullish: 38, bearish: 22, volatility: 17, direction: 16, outlook: 'bullish', background: 'BULLISH',
      natalReadings: [{ indicator: 'Jupiter trine natal Sun', description: 'Growth planet in easy contact with Bitcoin’s core: a supportive backdrop.' }],
    },
  },
  ETH: {
    action: 'WAIT (trend conflict)', confidence: 41, risk: 'NONE', targetExposure: null,
    scores: { bullish: 27, bearish: 29, volatility: 21, direction: -2, outlook: 'neutral', background: 'MIXED' },
  },
  ZEC: {
    action: 'SHORT', confidence: 58, risk: 'SMALL', targetExposure: -0.25,
    scores: { bullish: 18, bearish: 35, volatility: 26, direction: -17, outlook: 'bearish', background: 'BEARISH' },
  },
  HYPE: {
    action: 'LONG', confidence: 72, risk: 'LEVERAGE', targetExposure: 0.75,
    scores: { bullish: 44, bearish: 19, volatility: 31, direction: 25, outlook: 'bullish' },
  },
};

const OUTLOOK_READINGS: Record<string, MockReading> = {
  GOLD: { action: 'LONG', confidence: 57, risk: 'SPOT', scores: { bullish: 31, bearish: 17, volatility: 9, direction: 14, outlook: 'bullish' } },
  SILVER: { action: 'WAIT', confidence: 38, risk: 'NONE', scores: { bullish: 24, bearish: 23, volatility: 15, direction: 1, outlook: 'neutral' } },
  OIL: { action: 'SHORT', confidence: 52, risk: 'SMALL', scores: { bullish: 16, bearish: 30, volatility: 22, direction: -14, outlook: 'bearish' } },
  // The research mock seeds SOL and LTC as the member's own coins.
  SOL: { action: 'LONG', confidence: 49, risk: 'SPOT', scores: { bullish: 29, bearish: 21, volatility: 19, direction: 8, outlook: 'bullish' } },
  LTC: { action: 'WAIT', confidence: 33, risk: 'NONE', scores: { bullish: 20, bearish: 22, volatility: 12, direction: -2, outlook: 'neutral' } },
};

function signalFor(coin: string, now: number): ServerSignal {
  const decidedAt = now - 47 * 60_000;
  const bot = BOT_READINGS[coin];
  if (bot) {
    return {
      coin, strategy: 'revised', action: bot.action, confidence: bot.confidence, risk: bot.risk,
      enabled: true, timestamp: decidedAt, targetExposure: bot.targetExposure ?? null, blocked: false, scores: bot.scores,
    };
  }
  const other = OUTLOOK_READINGS[coin];
  return {
    coin, strategy: 'revised', action: 'WAIT', confidence: 0, risk: 'NONE', enabled: false,
    timestamp: decidedAt, targetExposure: null, blocked: true, scores: null,
    outlook: other ? { strategy: 'website-backtest-v1', action: other.action, confidence: other.confidence, risk: other.risk, timestamp: decidedAt, scores: other.scores } : null,
  };
}

/* ── /bot-internal/future-transits ────────────────────────────────────────────
 * TODO(redesign): the server walks the sky forward for one coin. This answers
 * with a forecast every six hours and one change of signal a day and a half out. */
function futureTransits(url: URL): FutureTransitsResponse {
  const coin = (url.searchParams.get('coin') || 'BTC').toUpperCase();
  const hours = Math.max(6, Math.min(168, Number(url.searchParams.get('hoursAhead')) || 48));
  const now = Date.now();
  const current = BOT_READINGS[coin] ?? OUTLOOK_READINGS[coin] ?? BOT_READINGS.BTC;
  const changeAt = new Date(now + Math.min(hours - 2, 36) * 3_600_000).toISOString();
  const next = current.action.startsWith('LONG') ? 'WAIT' : 'LONG';
  const predictions = Array.from({ length: Math.floor(hours / 6) }, (_, i) => {
    const after = (i + 1) * 6 >= 36;
    const direction = after ? (next === 'LONG' ? 14 : 2) : current.scores.direction;
    return {
      timestamp: new Date(now + (i + 1) * 6 * 3_600_000).toISOString(),
      luckScore: 50 + direction,
      direction,
      volatility: current.scores.volatility + (i % 3) * 2,
      riskLevel: after ? (next === 'LONG' ? 'SPOT' : 'NONE') : current.risk,
      action: after ? next : current.action,
      confidence: after ? 55 : current.confidence,
    };
  });
  return {
    success: true,
    predictions,
    signalChanges: [{ currentSignal: current.action, newSignal: next, changeTime: changeAt, reason: 'The Moon enters Leo and meets Jupiter, which lifts the transit score.' }],
    summary: { currentAction: current.action, nextChangeIn: changeAt, nextChangeReason: 'The Moon enters Leo and meets Jupiter.' },
  };
}

/* ── /track-record ────────────────────────────────────────────────────────────
 * TODO(redesign): realized performance from Hyperliquid's fill history. */
const cents = (n: number) => Math.round(n * 100) / 100;
const bucket = (owner: TrackBucket['owner'], netPnl: number, trades: number, wins: number, best: number, worst: number, volume: number): TrackBucket => ({
  owner, netPnl, grossPnl: cents(netPnl + volume * 0.00045), fees: cents(volume * 0.00045), trades, wins, losses: trades - wins,
  winRate: trades ? (wins / trades) * 100 : 0, bestPnl: best, worstPnl: worst, volume, // winRate is a percent, as the server sends it
});

function trackRecord(url: URL): TrackRecord {
  const days = Number(url.searchParams.get('days')) || 90;
  const now = Date.now();
  const hoursAgo = (h: number) => now - h * 3_600_000;
  const bot = bucket('bot', 1284.6, 41, 25, 412.3, -186.9, 482_300);
  const manual = bucket('manual', -96.4, 9, 4, 88.2, -121.5, 61_200);
  const unattributed = bucket('unattributed', 0, 0, 0, 0, 0, 0);
  return {
    success: true,
    hasWallet: true,
    days,
    report: {
      bot, manual, unattributed,
      net: cents(bot.netPnl + manual.netPnl),
      fills: 112,
      byCoin: [
        { coin: 'BTC', bot: 702.4, manual: 31.2, unattributed: 0, net: 733.6 },
        { coin: 'HYPE', bot: 498.1, manual: 0, unattributed: 0, net: 498.1 },
        { coin: 'ETH', bot: 156.3, manual: -127.6, unattributed: 0, net: 28.7 },
        { coin: 'ZEC', bot: -72.2, manual: 0, unattributed: 0, net: -72.2 },
      ],
      recent: [
        { coin: 'BTC', owner: 'bot', pnl: 214.8, gross: 236.1, fees: 21.3, openedAt: hoursAgo(80), closedAt: hoursAgo(20) },
        { coin: 'HYPE', owner: 'bot', pnl: 131.2, gross: 140.9, fees: 9.7, openedAt: hoursAgo(130), closedAt: hoursAgo(52) },
        { coin: 'ETH', owner: 'manual', pnl: -42.6, gross: -37.8, fees: 4.8, openedAt: hoursAgo(170), closedAt: hoursAgo(98) },
        { coin: 'ZEC', owner: 'bot', pnl: -58.4, gross: -54.1, fees: 4.3, openedAt: hoursAgo(260), closedAt: hoursAgo(190) },
      ],
      openOwners: { BTC: 'bot', HYPE: 'bot' },
      truncated: false,
    },
    botLog: [
      { coin: 'BTC', action: 'OPEN/INCREASE', side: 'LONG', size: 0.012, price: 95_840, leverage: 1, status: 'executed', createdAt: new Date(hoursAgo(1)).toISOString() },
      { coin: 'HYPE', action: 'OPEN/INCREASE', side: 'LONG', size: 42, price: 37.9, leverage: 3, status: 'executed', createdAt: new Date(hoursAgo(5)).toISOString() },
      { coin: 'ZEC', action: 'CLOSE', side: 'SHORT', size: 6.5, price: 54.2, leverage: 1, status: 'executed', createdAt: new Date(hoursAgo(26)).toISOString() },
    ],
  };
}

export const marketsRoutes: MockRoute[] = [
  // TODO(redesign): server-side weighted reading of today's sky.
  { method: 'POST', path: '/analysis/calculate', handler: ({ body }) => weightedAnalysis(body as AnalysisInput | undefined) },
  // TODO(redesign): the bot's latest decision per coin for the signed-in member.
  {
    method: 'GET',
    path: '/bot-internal/my-signals',
    handler: ({ url }) => {
      const asked = (url.searchParams.get('coins') || '').split(',').map((coin) => coin.trim().toUpperCase()).filter(Boolean);
      // Like the server: every canonical coin and metal, plus any coin asked for.
      const coins = [...new Set([...Object.keys(BOT_READINGS), 'GOLD', 'SILVER', 'OIL', ...asked])];
      const now = Date.now();
      return { success: true, strategy: 'revised', signals: coins.map((coin) => signalFor(coin, now)) };
    },
  },
  // TODO(redesign): a forecast of the coin's signal over the coming hours.
  { method: 'GET', path: '/bot-internal/future-transits', handler: ({ url }) => futureTransits(url) },
  // TODO(redesign): realized profit and loss, split by who opened each position.
  { method: 'GET', path: '/track-record', handler: ({ url }) => trackRecord(url) },
];
