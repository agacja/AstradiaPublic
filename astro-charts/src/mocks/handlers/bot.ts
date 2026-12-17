import type { MockRoute } from '../fetch';
import { account, livePositions } from './trading';

// Mock answers for: The Magician bot (bot-internal strategy, sizing, activity,
// live positions). Shapes follow src/utils/bot-strategy-api.ts,
// src/utils/bot-sizing-api.ts, src/utils/positions-view.ts and the server's
// routes in server/routes/bot-internal.ts.
//
// TODO(redesign): every route in this file is mock data, kept in memory for
// the session. Delete it when porting. The member's signals
// (/bot-internal/my-signals) and forecasts (/bot-internal/future-transits) are
// answered by the markets and research groups.

type Strategy = 'revised' | 'archived-daily-v1' | 'website-backtest-v1';
const STRATEGIES: Strategy[] = ['revised', 'archived-daily-v1', 'website-backtest-v1'];

/** The bot's own settings, kept with the account. Read by other mocks too. */
export const botSettings = {
  strategy: 'revised' as Strategy,
  /** Share of the balance the bot may hold as margin, across all positions. */
  budget: 0.75,
  /** Fixed margin per coin as a share of the budget; a missing coin is Auto. */
  perCoin: { BTC: 0.25, ZEC: 0.1 } as Record<string, number>,
};

const sizing = () => ({ budget: botSettings.budget, perCoin: { ...botSettings.perCoin } });

function saveSizing(body: unknown) {
  const change = (body ?? {}) as { budget?: number; coin?: string; scale?: number | null };
  if (typeof change.budget === 'number') {
    if (!(change.budget >= 0.1 && change.budget <= 1)) return { success: false, error: 'The budget must be between 10% and 100%.' };
    botSettings.budget = change.budget;
  } else if (typeof change.coin === 'string') {
    const coin = change.coin.toUpperCase();
    if (change.scale === null || change.scale === undefined) delete botSettings.perCoin[coin];
    else if (change.scale > 0 && change.scale <= 1) botSettings.perCoin[coin] = change.scale;
    else return { success: false, error: 'That size is not one the bot offers.' };
  } else {
    return { success: false, error: 'Nothing to save.' };
  }
  return { success: true, sizing: sizing() };
}

async function positionsAnswer() {
  if (!account.hasApiKey) return { success: true, positions: [], message: 'No wallet configured' };
  return { success: true, partial: false, ...(await livePositions()) };
}

export const botRoutes: MockRoute[] = [
  // TODO(redesign): the strategy the member picked, kept in memory.
  { method: 'GET', path: '/bot-internal/strategy', handler: () => ({ success: true, mode: botSettings.strategy }) },
  {
    method: 'POST',
    path: '/bot-internal/strategy',
    handler: ({ body }) => {
      const mode = (body as { mode?: Strategy } | undefined)?.mode;
      if (!mode || !STRATEGIES.includes(mode)) return { success: false, error: 'Unknown strategy' };
      botSettings.strategy = mode;
      return { success: true, mode };
    },
  },
  // TODO(redesign): the bot budget and the per-coin sizes.
  { method: 'GET', path: '/bot-internal/position-sizing', handler: () => ({ success: true, sizing: sizing() }) },
  { method: 'POST', path: '/bot-internal/position-sizing', handler: ({ body }) => saveSizing(body) },
  // TODO(redesign): the bot's fills (newest last, as the server keeps them) and the account's positions.
  {
    method: 'GET',
    path: '/bot-internal/activity',
    handler: async () => {
      const { positions } = account.hasApiKey ? await livePositions() : { positions: [] };
      return { success: true, trades: account.trades.slice(-50), positions };
    },
  },
  { method: 'GET', path: '/bot-internal/live-positions', handler: positionsAnswer },
  // TODO(redesign): clears the daily-loss pause; the mock has none to clear.
  { method: 'POST', path: '/bot-internal/reset-daily-loss', handler: () => ({ success: true }) },
  // TODO(redesign): the first of the two writes behind a coin switch (see src/utils/coin-switch.ts).
  {
    method: 'POST',
    path: '/bot-internal/signal/update',
    handler: ({ body }) => {
      const { coin } = (body ?? {}) as { coin?: string };
      return coin ? { success: true } : { success: false, error: 'Missing coin' };
    },
  },
];
