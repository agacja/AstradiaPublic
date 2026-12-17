import type { CommoditySymbol } from '../../utils/commodity-feed';

export function cryptoChart(symbol: string) {
  if (symbol === 'BTC' || symbol === 'ETH' || symbol === 'ZEC' || symbol === 'HYPE') return symbol;
}

export function commodityChart(symbol: string): CommoditySymbol | undefined {
  if (symbol === 'GOLD' || symbol === 'SILVER' || symbol === 'OIL') return symbol;
}

export function category(symbol: string, kind?: string) {
  if (kind === 'custom') return 'crypto';
  if (kind === 'crypto' || kind === 'stock' || kind === 'index') return kind;
  if (kind === 'commodity') {
    if (symbol === 'GOLD') return 'gold';
    if (symbol === 'SILVER') return 'silver';
    if (symbol === 'OIL') return 'oil';
  }
}
