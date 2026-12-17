// Hyperliquid API Client for trading
// Uses the @nktkas/hyperliquid SDK

import { HttpTransport, InfoClient } from '@nktkas/hyperliquid';

// Re-export signing utilities
export { signL1Action } from '@nktkas/hyperliquid/signing';
export type { AbstractWallet } from '@nktkas/hyperliquid/signing';

// Hyperliquid API URLs
const MAINNET_API = 'https://api.hyperliquid.xyz';

// Use mainnet by default
export const API_URL = MAINNET_API;

// Initialize transport and info client
const transport = new HttpTransport();
const infoClient = new InfoClient({ transport });

// Types
export interface MarketInfo {
  name: string;
  szDecimals: number;
  maxLeverage: number;
  onlyIsolated?: boolean;
}

export interface Position {
  coin: string;
  szi: string;
  entryPx: string;
  positionValue: string;
  unrealizedPnl: string;
  returnOnEquity: string;
  leverage: {
    type: string;
    value: number;
  };
  liquidationPx: string | null;
  marginUsed: string;
  maxTradeSzs: [string, string];
}

export interface AccountState {
  marginSummary: {
    accountValue: string;
    totalNtlPos: string;
    totalRawUsd: string;
    totalMarginUsed: string;
    withdrawable: string;
  };
  crossMarginSummary: {
    accountValue: string;
    totalNtlPos: string;
    totalRawUsd: string;
    totalMarginUsed: string;
  };
  assetPositions: {
    position: Position;
    type: string;
  }[];
}

export interface OpenOrder {
  coin: string;
  side: string;
  limitPx: string;
  sz: string;
  oid: number;
  timestamp: number;
  origSz: string;
  cloid?: string;
}

// Market data functions
/** Mid prices of one exchange's markets: Hyperliquid's own when `dex` is left out. */
export async function getAllMids(dex?: string): Promise<Record<string, string>> {
  try {
    const mids = await (dex ? infoClient.allMids({ dex }) : infoClient.allMids());
    return mids;
  } catch (error) {
    console.error('Error fetching all mids:', error);
    throw error;
  }
}

export async function getL2Book(coin: string) {
  try {
    const book = await infoClient.l2Book({ coin });
    return book;
  } catch (error) {
    console.error('Error fetching L2 book:', error);
    throw error;
  }
}

export async function getMeta() {
  try {
    const meta = await infoClient.meta();
    return meta;
  } catch (error) {
    console.error('Error fetching meta:', error);
    throw error;
  }
}

type CandleInterval = '1m' | '3m' | '5m' | '15m' | '30m' | '1h' | '2h' | '4h' | '8h' | '12h' | '1d' | '3d' | '1w' | '1M';

export async function getCandles(
  coin: string,
  interval: CandleInterval,
  startTime: number,
  endTime?: number
) {
  try {
    const candles = await infoClient.candleSnapshot({
      coin,
      interval,
      startTime,
      endTime: endTime || Date.now(),
    });
    return candles;
  } catch (error) {
    console.error('Error fetching candles:', error);
    throw error;
  }
}

// Account data functions
export async function getAccountState(userAddress: string) {
  try {
    const state = await infoClient.clearinghouseState({ user: userAddress });
    return state;
  } catch (error) {
    console.error('Error fetching account state:', error);
    throw error;
  }
}

export async function getSpotBalance(userAddress: string) {
  try {
    const spotState = await infoClient.spotClearinghouseState({ user: userAddress });
    return spotState;
  } catch (error) {
    console.error('Error fetching spot balance:', error);
    throw error;
  }
}

export async function getOpenOrders(userAddress: string): Promise<OpenOrder[]> {
  try {
    const orders = await infoClient.openOrders({ user: userAddress });
    return orders as OpenOrder[];
  } catch (error) {
    console.error('Error fetching open orders:', error);
    throw error;
  }
}

// Get asset index from coin name
export async function getAssetIndex(coin: string): Promise<number> {
  const meta = await getMeta();
  const index = meta.universe.findIndex((m) => m.name === coin);
  if (index === -1) {
    throw new Error(`Asset ${coin} not found`);
  }
  return index;
}

// Order placement (requires wallet signing - will be handled in component)
export interface OrderRequest {
  coin: string;
  isBuy: boolean;
  price: string;
  size: string;
  reduceOnly?: boolean;
  orderType?: 'limit' | 'market';
  timeInForce?: 'Gtc' | 'Ioc' | 'Alo';
  clientOrderId?: string;
}

// WebSocket subscription helpers
export function subscribeToAllMids(callback: (data: Record<string, string>) => void): () => void {
  // Note: For WebSocket subscriptions, we'll use the native WebSocket
  // The SDK's subscription client requires a different setup
  const ws = new WebSocket('wss://api.hyperliquid.xyz/ws');

  ws.onopen = () => {
    ws.send(JSON.stringify({ method: 'subscribe', subscription: { type: 'allMids' } }));
  };

  ws.onmessage = (event) => {
    try {
      const data = JSON.parse(event.data);
      if (data.channel === 'allMids' && data.data?.mids) {
        callback(data.data.mids);
      }
    } catch (e) {
      console.warn('Failed to parse WebSocket message:', e);
    }
  };

  ws.onerror = () => {
    console.error('WebSocket error');
  };

  // Return cleanup function
  return () => {
    ws.close();
  };
}

export function subscribeToOrderbook(
  coin: string,
  callback: (data: { coin: string; levels: Array<Array<{ px: string; sz: string; n: number }>> }) => void
): () => void {
  const ws = new WebSocket('wss://api.hyperliquid.xyz/ws');

  ws.onopen = () => {
    ws.send(JSON.stringify({ method: 'subscribe', subscription: { type: 'l2Book', coin } }));
  };

  ws.onmessage = (event) => {
    try {
      const data = JSON.parse(event.data);
      if (data.channel === 'l2Book' && data.data) {
        callback(data.data);
      }
    } catch (e) {
      console.warn('Failed to parse WebSocket message:', e);
    }
  };

  ws.onerror = () => {
    console.error('WebSocket error');
  };

  return () => {
    ws.close();
  };
}

export function subscribeToUserState(
  userAddress: string,
  callback: (data: AccountState) => void
): () => void {
  const ws = new WebSocket('wss://api.hyperliquid.xyz/ws');

  ws.onopen = () => {
    ws.send(JSON.stringify({ method: 'subscribe', subscription: { type: 'webData2', user: userAddress } }));
  };

  ws.onmessage = (event) => {
    try {
      const data = JSON.parse(event.data);
      if (data.channel === 'webData2' && data.data?.clearinghouseState) {
        callback(data.data.clearinghouseState);
      }
    } catch (e) {
      console.warn('Failed to parse WebSocket message:', e);
    }
  };

  ws.onerror = () => {
    console.error('WebSocket error');
  };

  return () => {
    ws.close();
  };
}

