/** Where the app reads each commodity's live price.
 *
 *  Gold streams from Binance's gold-backed token. Binance lists no silver or
 *  oil market, so those two stream from the Hyperliquid markets they trade on.
 *  The chart and the asset tile of a commodity both read from here, so they
 *  can never show two different markets. */
export type CommoditySymbol = 'GOLD' | 'SILVER' | 'OIL';

export type CommodityFeed =
  | { venue: 'binance'; symbol: string; source: string }
  | { venue: 'hyperliquid'; dex: string; coin: string; source: string };

export const COMMODITY_FEED: Record<CommoditySymbol, CommodityFeed> = {
  GOLD: { venue: 'binance', symbol: 'PAXGUSDT', source: 'PAXG/USDT' },
  SILVER: { venue: 'hyperliquid', dex: 'xyz', coin: 'xyz:SILVER', source: 'Hyperliquid' },
  OIL: { venue: 'hyperliquid', dex: 'xyz', coin: 'xyz:CL', source: 'Hyperliquid' },
};
