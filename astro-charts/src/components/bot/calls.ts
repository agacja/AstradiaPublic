import type { MarkKind } from '../../redesign/ui';
import type { CoinHolding } from '../../utils/bot-signal';

/**
 * The engine's actions in a member's words. The engine says "LONG (small)",
 * "WAIT (trend unconfirmed)", "NO TRADE" or "BUY DIP"; a card says "Long" with
 * "small size" under it. The mark follows the toolkit: a filled gold dot for a
 * long, a rose ring for a short, a thin ring for waiting.
 */
export interface Call {
  kind: 'long' | 'short' | 'wait' | 'out' | 'volatile' | 'none';
  word: string;
  /** The engine's qualifier, in lower case ("small size", "trend unconfirmed"). */
  detail: string | null;
  mark: MarkKind;
}

export function callOf(action: string | undefined | null): Call {
  if (!action) return { kind: 'none', word: 'No signal', detail: null, mark: 'rest' };
  const upper = action.toUpperCase().trim();
  const qualifier = action.match(/\(([^)]+)\)/)?.[1]?.toLowerCase() ?? null;
  const sized = qualifier === 'small' || qualifier === 'tiny' ? `${qualifier} size` : qualifier;
  if (upper === 'BUY DIP') return { kind: 'long', word: 'Buy the dip', detail: null, mark: 'up' };
  if (upper.startsWith('WAIT')) return { kind: 'wait', word: 'Wait', detail: qualifier, mark: 'rest' };
  if (upper.includes('NO TRADE')) return { kind: 'out', word: 'No trade', detail: qualifier, mark: 'rest' };
  if (upper.includes('VOLATILE')) return { kind: 'volatile', word: 'Volatile', detail: qualifier, mark: 'test' };
  if (upper.includes('LONG')) return { kind: 'long', word: 'Long', detail: sized, mark: 'up' };
  if (upper.includes('SHORT')) return { kind: 'short', word: 'Short', detail: sized, mark: 'down' };
  return { kind: 'none', word: action.charAt(0).toUpperCase() + action.slice(1).toLowerCase(), detail: null, mark: 'rest' };
}

/** What the member holds in a coin, in a few words, or null when it is not known for sure. */
export function holdingWords(holding: CoinHolding | undefined): string | null {
  if (!holding) return null;
  if (!holding.side) return 'Nothing open';
  if (holding.byHand) return `Your ${holding.side}, opened by hand`;
  if (!holding.botOn) return `A ${holding.side}, bot not running`;
  return `Holding a ${holding.side}`;
}

/** The engine's size tier ("risk") in words. */
export function sizeTier(risk: string | undefined): string | null {
  switch ((risk ?? '').toUpperCase()) {
    case 'LEVERAGE': return 'leveraged';
    case 'SPOT': return 'spot';
    case 'SMALL': return 'small';
    case 'TINY': return 'tiny';
    case 'NONE': return 'none';
    case '': return null;
    default: return risk!.toLowerCase();
  }
}

/** Coin names for the assets the app knows; anything else shows its ticker only. */
export const COIN_NAMES: Record<string, string> = {
  BTC: 'Bitcoin', ETH: 'Ethereum', SOL: 'Solana', HYPE: 'Hyperliquid', ZEC: 'Zcash', DOGE: 'Dogecoin',
  LINK: 'Chainlink', AVAX: 'Avalanche', XRP: 'XRP', LTC: 'Litecoin', ARB: 'Arbitrum', OP: 'Optimism',
  GOLD: 'Gold', SILVER: 'Silver', OIL: 'Oil',
};
