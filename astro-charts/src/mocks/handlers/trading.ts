import type { MockRoute } from '../fetch';
import { MOCK_WALLET } from '../user';

// Mock answers for the trading endpoints (/trading-config/*), shared by The
// Magician bot and Trade. Shapes follow src/hooks/useTradingConfig.ts,
// src/utils/positions-view.ts, src/utils/order-attempt.ts and the server's
// answers (server-rust/src/platform/{settings,wallet,activity}.rs).
//
// TODO(redesign): every route and figure in this file is mock data. Delete the
// file when porting; nothing here signs or sends an order. Prices come from
// Hyperliquid's public `allMids`, so profit moves with the live chart.
//
// Review switches, read once when the page loads (mock only):
//   ?setup  the member has no trading wallet yet (the bot screen shows setup)
//   ?hold   the service is holding new positions back for every member

type Side = 'LONG' | 'SHORT';

interface MockPosition {
  coin: string;
  side: Side;
  size: number;
  /** Entry as a share of the first live price, until that price is known. */
  entryFactor: number;
  entryPrice: number | null;
  leverage: number;
  byHand: boolean;
}

export interface MockTrade {
  id: string;
  coin: string;
  action: string;
  side: Side;
  size: number;
  price: number;
  /** Price as a share of the first live price, until that price is known. */
  priceFactor?: number;
  leverage: number;
  timestamp: string;
  status: 'pending' | 'executed' | 'failed';
  error?: string;
}

const params = new URLSearchParams(window.location.search);
const SETUP = params.has('setup');
const HOLD = params.has('hold');

const AGENT_WALLET = '0x5b1e8f0c2d7a4936be41f2c8a07d3e95c6f14b27';
const HOUR = 3_600_000;
const ago = (hours: number) => new Date(Date.now() - hours * HOUR).toISOString();

/** The member's account, kept in memory for the session. */
export const account = {
  hasApiKey: !SETUP,
  botEnabled: !SETUP,
  enabledCoins: SETUP ? ([] as string[]) : ['BTC', 'ETH', 'ZEC', 'HYPE'],
  ignorePersonalLuck: false,
  newPositions: HOLD ? 'held' : 'allowed',
  masterWalletAddress: SETUP ? (null as string | null) : MOCK_WALLET,
  apiWalletAddress: SETUP ? (null as string | null) : AGENT_WALLET,
  /** Collateral on Perps before open profit. A new wallet's deposit lands on Spot. */
  perpCash: SETUP ? 0 : 8960.4,
  spot: SETUP ? 1500 : 1260,
  positions: (SETUP
    ? []
    : [
        { coin: 'BTC', side: 'LONG', size: 0.042, entryFactor: 0.979, entryPrice: null, leverage: 3, byHand: false },
        { coin: 'ZEC', side: 'SHORT', size: 14.5, entryFactor: 1.034, entryPrice: null, leverage: 2, byHand: false },
        { coin: 'HYPE', side: 'LONG', size: 38, entryFactor: 1.012, entryPrice: null, leverage: 3, byHand: false },
        { coin: 'SOL', side: 'LONG', size: 6.2, entryFactor: 0.991, entryPrice: null, leverage: 5, byHand: true },
      ]) as MockPosition[],
  trades: (SETUP
    ? []
    : [
        { id: 't-101', coin: 'ETH', action: 'OPEN/INCREASE', side: 'SHORT', size: 0.85, price: 0, priceFactor: 1.018, leverage: 2, timestamp: ago(30), status: 'executed' },
        { id: 't-102', coin: 'ETH', action: 'REDUCE/CLOSE', side: 'SHORT', size: 0.85, price: 0, priceFactor: 0.996, leverage: 2, timestamp: ago(9.2), status: 'executed' },
        { id: 't-103', coin: 'HYPE', action: 'OPEN/INCREASE', side: 'LONG', size: 20, price: 0, priceFactor: 1.02, leverage: 3, timestamp: ago(7.6), status: 'failed', error: 'Order would take the bot past its budget. Nothing was placed.' },
        { id: 't-104', coin: 'HYPE', action: 'OPEN/INCREASE', side: 'LONG', size: 38, price: 0, priceFactor: 1.012, leverage: 3, timestamp: ago(6.9), status: 'executed' },
        { id: 't-105', coin: 'ZEC', action: 'OPEN/INCREASE', side: 'SHORT', size: 14.5, price: 0, priceFactor: 1.034, leverage: 2, timestamp: ago(4.8), status: 'executed' },
        { id: 't-106', coin: 'BTC', action: 'OPEN/INCREASE', side: 'LONG', size: 0.042, price: 0, priceFactor: 0.979, leverage: 3, timestamp: ago(2.7), status: 'executed' },
      ]) as MockTrade[],
};

/* ── Live prices ────────────────────────────────────────────────────────────
 * Hyperliquid's public mids, read at most every five seconds. When the
 * network is out, the last prices (or these) stand in. */

const FALLBACK: Record<string, number> = { BTC: 96400, ETH: 3610, SOL: 232.4, HYPE: 31.8, ZEC: 41.2, DOGE: 0.38, LINK: 22.6, AVAX: 38.9, XRP: 2.31 };
let mids: Record<string, number> = { ...FALLBACK };
let midsAt = 0;
let resolved = false;

async function livePrices(): Promise<Record<string, number>> {
  if (Date.now() - midsAt > 5000) {
    try {
      const response = await fetch('https://api.hyperliquid.xyz/info', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ type: 'allMids' }),
      });
      const data = (await response.json()) as Record<string, string>;
      const next: Record<string, number> = {};
      for (const [coin, px] of Object.entries(data)) {
        const value = parseFloat(px);
        if (Number.isFinite(value) && value > 0) next[coin] = value;
      }
      if (Object.keys(next).length) mids = { ...FALLBACK, ...next };
    } catch {
      /* keep the last prices */
    }
    midsAt = Date.now();
  }
  if (!resolved) {
    // Entries and the bot's earlier fills are set once, around the first
    // live prices, so the open profit is small and believable.
    resolved = true;
    for (const p of account.positions) if (p.entryPrice === null) p.entryPrice = round((mids[p.coin] ?? 1) * p.entryFactor);
    for (const t of account.trades) if (t.priceFactor) t.price = round((mids[t.coin] ?? 1) * t.priceFactor);
  }
  return mids;
}

/** Prices keep a sensible number of digits for their size. */
function round(px: number) {
  const digits = px >= 1000 ? 1 : px >= 10 ? 3 : px >= 1 ? 4 : 6;
  return Number(px.toFixed(digits));
}

/* ── Account figures, worked out the way the exchange does ──────────────── */

export async function livePositions() {
  const prices = await livePrices();
  const positions = account.positions.map((p) => {
    const entry = p.entryPrice ?? prices[p.coin] ?? 0;
    const mark = prices[p.coin] ?? entry;
    const sign = p.side === 'LONG' ? 1 : -1;
    const pnl = (mark - entry) * p.size * sign;
    const margin = (mark * p.size) / p.leverage;
    const roe = entry > 0 ? pnl / ((entry * p.size) / p.leverage) : 0;
    return {
      coin: p.coin,
      side: p.side,
      size: p.size,
      entryPrice: entry,
      currentPrice: mark,
      leverage: p.leverage,
      pnl,
      pnlPercent: roe * 100,
      liquidationPx: round(p.side === 'LONG' ? entry * (1 - 0.92 / p.leverage) : entry * (1 + 0.92 / p.leverage)),
      positionValue: mark * p.size,
      marginUsed: margin,
      returnOnEquity: roe * 100,
    };
  });
  const totalUnrealizedPnl = positions.reduce((sum, p) => sum + p.pnl, 0);
  const totalMarginUsed = positions.reduce((sum, p) => sum + p.marginUsed, 0);
  const totalNtlPos = positions.reduce((sum, p) => sum + p.positionValue, 0);
  const accountValue = account.perpCash + totalUnrealizedPnl;
  return {
    positions,
    manualCoins: account.positions.filter((p) => p.byHand).map((p) => p.coin),
    accountSummary: {
      accountValue,
      totalMarginUsed,
      totalNtlPos,
      withdrawable: Math.max(0, accountValue - totalMarginUsed),
      totalUnrealizedPnl,
    },
  };
}

async function balances() {
  const { accountSummary } = await livePositions();
  return {
    success: true,
    perpBalance: Number(accountSummary.accountValue.toFixed(2)),
    spotBalance: Number(account.spot.toFixed(2)),
    tradingWalletAddress: account.masterWalletAddress,
  };
}

function status() {
  return {
    success: true,
    hasApiKey: account.hasApiKey,
    privyAgent: account.hasApiKey ? account.apiWalletAddress : null,
    botEnabled: account.botEnabled,
    enabledCoins: [...account.enabledCoins],
    apiWalletAddress: account.apiWalletAddress,
    masterWalletAddress: account.masterWalletAddress,
    tradingWalletAddress: account.apiWalletAddress,
    ignorePersonalLuck: account.ignorePersonalLuck,
    newPositions: account.newPositions,
  };
}

function setCoin(coin: string, enabled: boolean) {
  const symbol = coin.toUpperCase();
  account.enabledCoins = enabled
    ? [...new Set([...account.enabledCoins, symbol])]
    : account.enabledCoins.filter((c) => c !== symbol);
}

const refused = (error: string, code = 'ORDER_NOT_PLACED') => ({ success: false, error, code });
const money = (value: number) => '$' + value.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
let orderId = 40_118;

/** Closes (part of) a position at the live price and books its profit. */
function reduce(position: MockPosition, size: number, price: number) {
  const entry = position.entryPrice ?? price;
  const sign = position.side === 'LONG' ? 1 : -1;
  account.perpCash += (price - entry) * size * sign;
  position.size = Number((position.size - size).toFixed(8));
  if (position.size <= 1e-9) account.positions = account.positions.filter((p) => p !== position);
}

/** POST /trading-config/manual-order: a market order from the Trade screen. */
async function manualOrder(body: unknown) {
  const order = (body ?? {}) as { coin?: string; isBuy?: boolean; size?: number; leverage?: number; reduceOnly?: boolean };
  if (!account.hasApiKey) return refused('Set up your trading wallet in The Magician first. Nothing was placed.');
  const coin = String(order.coin ?? '').toUpperCase();
  const size = Number(order.size);
  const leverage = Math.max(1, Math.round(Number(order.leverage) || 1));
  if (!coin || !Number.isFinite(size) || size <= 0) return refused('That order is not complete. Nothing was placed.');
  const price = (await livePrices())[coin];
  if (!price) return refused(`There is no price for ${coin} right now. Nothing was placed.`);
  const side: Side = order.isBuy ? 'LONG' : 'SHORT';
  const held = account.positions.find((p) => p.coin === coin);
  const answer = (filled: number) => ({ success: true, coin, side, size, avgPrice: String(price), filledSize: String(Number(filled.toFixed(6))), orderId: ++orderId });

  if (order.reduceOnly) {
    if (!held || held.side === side) return refused(`There is no ${coin} position to close. Nothing was placed.`);
    const filled = Math.min(size, held.size);
    // Closing a bot position by hand switches the bot off for that coin, so
    // it does not open it again.
    if (!held.byHand) setCoin(coin, false);
    reduce(held, filled, price);
    return answer(filled);
  }

  if (account.newPositions === 'held') {
    return refused('Astradia is holding new positions back for now, so this order was not placed. You can still close open positions.', 'NEW_POSITIONS_HELD');
  }
  const { accountSummary } = await livePositions();
  const margin = (size * price) / leverage;
  if (margin > accountSummary.withdrawable) {
    return refused(`Not enough free margin: this order needs ${money(margin)} and ${money(accountSummary.withdrawable)} is free. Nothing was placed.`);
  }
  if (!held) {
    account.positions.push({ coin, side, size, entryFactor: 1, entryPrice: price, leverage, byHand: true });
  } else if (held.side === side) {
    const entry = held.entryPrice ?? price;
    held.entryPrice = round((entry * held.size + price * size) / (held.size + size));
    held.size = Number((held.size + size).toFixed(8));
    held.leverage = leverage;
    held.byHand = true;
  } else {
    const flip = size - held.size;
    reduce(held, Math.min(size, held.size), price);
    if (flip > 1e-9) account.positions.push({ coin, side, size: flip, entryFactor: 1, entryPrice: price, leverage, byHand: true });
  }
  return answer(size);
}

/** POST /trading-config/close-position: the bot screen's "Close" (market, whole position). */
async function closePosition(body: unknown) {
  const coin = String((body as { coin?: string } | undefined)?.coin ?? '').toUpperCase();
  const held = account.positions.find((p) => p.coin === coin);
  if (!held) return { success: false, error: `No open ${coin || 'position'} was found. Nothing was closed.` };
  const price = (await livePrices())[coin] ?? held.entryPrice ?? 0;
  const size = held.size;
  setCoin(coin, false);
  reduce(held, size, price);
  account.trades.push({ id: `t-${++orderId}`, coin, action: 'REDUCE/CLOSE', side: held.side, size, price: round(price), leverage: held.leverage, timestamp: new Date().toISOString(), status: 'executed' });
  return { success: true, coin, side: held.side === 'LONG' ? 'SHORT' : 'LONG', size, avgPrice: String(price), filledSize: String(size), orderId };
}

/** POST /trading-config/transfer: Spot and Perps on the member's own account. */
async function transfer(body: unknown) {
  const { amount, toPerp } = (body ?? {}) as { amount?: number; toPerp?: boolean };
  const value = Number(amount);
  if (!Number.isFinite(value) || value <= 0) return { success: false, error: 'Enter an amount above zero.' };
  if (toPerp) {
    if (value > account.spot + 1e-9) return { success: false, error: `Spot holds ${money(account.spot)}. Enter that or less.` };
    account.spot -= value;
    account.perpCash += value;
  } else {
    const { accountSummary } = await livePositions();
    if (value > accountSummary.withdrawable + 1e-9) {
      return { success: false, error: `${money(accountSummary.withdrawable)} on Perps is free to move. The rest holds your open positions.` };
    }
    account.perpCash -= value;
    account.spot += value;
  }
  return balances();
}

export const tradingRoutes: MockRoute[] = [
  // TODO(redesign): the member's bot configuration, kept in memory.
  { method: 'GET', path: '/trading-config/status', handler: status },
  {
    method: 'POST',
    path: '/trading-config/enable',
    handler: () => {
      if (!account.hasApiKey) return { success: false, error: 'Connect a trading wallet first.' };
      account.botEnabled = true;
      return { success: true };
    },
  },
  {
    method: 'POST',
    path: '/trading-config/disable',
    handler: () => {
      account.botEnabled = false;
      return { success: true };
    },
  },
  {
    method: 'POST',
    path: '/trading-config/toggle-coin',
    handler: ({ body }) => {
      const { coin, enabled } = (body ?? {}) as { coin?: string; enabled?: boolean };
      if (coin) setCoin(coin, !!enabled);
      return { success: true, enabledCoins: [...account.enabledCoins] };
    },
  },
  {
    method: 'POST',
    path: '/trading-config/set-key',
    handler: ({ body }) => {
      const { walletAddress } = (body ?? {}) as { walletAddress?: string };
      account.hasApiKey = true;
      account.masterWalletAddress = walletAddress?.toLowerCase() ?? MOCK_WALLET;
      account.apiWalletAddress = AGENT_WALLET;
      return { success: true };
    },
  },
  {
    method: 'POST',
    path: '/trading-config/set-wallet',
    handler: ({ body }) => {
      const { walletAddress } = (body ?? {}) as { walletAddress?: string };
      if (walletAddress) account.masterWalletAddress = walletAddress.toLowerCase();
      return { success: true };
    },
  },
  {
    method: 'POST',
    path: '/trading-config/ignore-personal-luck',
    handler: ({ body }) => {
      account.ignorePersonalLuck = !!(body as { ignore?: boolean } | undefined)?.ignore;
      return { success: true, ignorePersonalLuck: account.ignorePersonalLuck };
    },
  },
  {
    method: 'POST',
    path: '/trading-config/setup-privy-agent',
    delay: 1400,
    handler: () => {
      const alreadySetup = account.hasApiKey;
      account.hasApiKey = true;
      account.masterWalletAddress = account.masterWalletAddress ?? AGENT_WALLET;
      account.apiWalletAddress = AGENT_WALLET;
      return { success: true, agentAddress: AGENT_WALLET, masterAddress: AGENT_WALLET, registered: true, alreadySetup, exportable: true, testnet: false };
    },
  },
  // TODO(redesign): balances and moving money between Spot and Perps.
  { method: 'GET', path: '/trading-config/balances', handler: balances },
  { method: 'POST', path: '/trading-config/transfer', delay: 900, handler: ({ body }) => transfer(body) },
  // TODO(redesign): orders are filled at the live mid price in memory. Nothing reaches an exchange.
  { method: 'POST', path: '/trading-config/manual-order', delay: 900, handler: ({ body }) => manualOrder(body) },
  { method: 'POST', path: '/trading-config/close-position', delay: 900, handler: ({ body }) => closePosition(body) },
];
