import type { CryptoSignal } from '../hooks/useCryptoSignals';

export type BotStrategy = 'revised' | 'archived-daily-v1' | 'website-backtest-v1';
export const BOT_SIGNALS_CHANGED = 'bot-signals-changed';
export const BOT_SIGNALS_STORAGE_KEY = 'bot-signals-revision';

export interface ServerSignal {
  coin: string;
  strategy: BotStrategy;
  action: string;
  confidence: number;
  risk: string;
  enabled: boolean;
  timestamp: number;
  decisionAt?: number;
  targetExposure?: number | null;
  blocked?: boolean;
  scores?: SignalScores | null;
  /** Sent only when the member's strategy has no rules for this asset: what
   * the default engine reads for it. Shown as a signal; never traded. */
  outlook?: ServerOutlook | null;
  /** What a listed asset is and when it was born. */
  asset?: { name: string; kind: string; born: string; market?: string };
}

export interface SignalScores {
  bullish: number; bearish: number; volatility: number;
  direction: number; outlook: string;
  /** The slower reading, over weeks to months, in one word. Sent only when
   * the engine gives one; the daily strategies never send it. */
  background?: 'BULLISH' | 'BEARISH' | 'MIXED';
  natalReadings?: Array<{ indicator: string; description: string }>;
}

export interface ServerOutlook {
  strategy: BotStrategy;
  action: string;
  confidence: number;
  risk: string;
  timestamp: number;
  scores?: SignalScores | null;
}

export function isDailyStrategy(strategy?: BotStrategy) {
  return strategy === 'website-backtest-v1' || strategy === 'archived-daily-v1';
}

export function strategyLabel(strategy?: BotStrategy) {
  return strategy === 'website-backtest-v1' ? 'Website backtest'
    : strategy === 'archived-daily-v1' ? 'Archived daily' : 'Revised';
}

/** Presentation color follows the final action, never a reconstructed trade
 * from raw pressure components. WAIT can retain either position direction. */
export function signalTone(signal?: Pick<CryptoSignal, 'action' | 'blocked'>): 'bullish' | 'bearish' | 'neutral' | 'volatile' {
  if (!signal || signal.blocked) return 'neutral';
  const action = signal.action.toUpperCase();
  return action.includes('LONG') || action === 'BUY DIP' ? 'bullish'
    : action.includes('SHORT') ? 'bearish' : action.includes('VOLATILE') ? 'volatile' : 'neutral';
}

/** Never merge a bot snapshot with scores from a different engine. When the
 * member's strategy has no rules for the asset, the server sends another
 * engine's whole reading beside the empty row; the card then shows that
 * reading, action and scores together, marked as not traded by the bot. */
export function serverSignalToCardSignal(s: ServerSignal): CryptoSignal {
  const o = s.blocked && s.outlook && s.outlook.timestamp > 0 ? s.outlook : null;
  if (o) {
    const scores = o.scores ?? null;
    return {
      coin: s.coin, action: o.action, confidence: o.confidence, risk: o.risk,
      direction: scores?.direction ?? 0, yourLuck: 0,
      bullish: scores?.bullish, bearish: scores?.bearish, volatility: scores?.volatility,
      outlook: scores?.outlook, background: scores?.background, natalReadings: scores?.natalReadings,
      source: 'outlook', strategy: o.strategy, botStrategy: s.strategy,
      timestamp: o.timestamp, targetExposure: null, blocked: false,
    };
  }
  const available = s.timestamp > 0;
  const scores = available ? s.scores : null;
  return {
    coin: s.coin, action: available ? s.action : 'WAIT (signal unavailable)',
    confidence: available ? s.confidence : 0, risk: available ? s.risk : 'NONE',
    direction: scores?.direction ?? 0, yourLuck: 0,
    bullish: scores?.bullish, bearish: scores?.bearish, volatility: scores?.volatility,
    outlook: scores?.outlook, background: scores?.background,
    natalReadings: scores?.natalReadings,
    source: available ? 'bot' : 'unavailable', strategy: s.strategy,
    timestamp: s.timestamp, decisionAt: s.decisionAt,
    targetExposure: s.targetExposure, blocked: !available || s.blocked,
  };
}

/** Whether the member's bot can be switched on for this asset. It cannot when
 * there is no signal, or when the signal shown is not one the bot acts on. */
export function botCanTrade(signal?: Pick<CryptoSignal, 'blocked' | 'source'>) {
  return !!signal && !signal.blocked && signal.source !== 'outlook';
}

/** What a read of the member's positions says about one coin. A page has one
 * to give only when it has read the positions and they are sure for the coin. */
export interface CoinHolding {
  coin: string;
  /** The side of the open position, or null when nothing is open. */
  side: 'long' | 'short' | null;
  /** The app marks the coin as traded by hand, and the bot leaves it alone. */
  byHand: boolean;
  /** The member's bot is running and switched on for the coin. */
  botOn: boolean;
}

/** One coin's holding from the positions a page has loaded, or undefined when
 * they do not say for sure: no read has answered yet, a market could not be
 * read and the coin is not among those that were, or its rows contradict each
 * other. "Nothing is open" is said only after a complete read. */
export function coinHolding(
  coin: string,
  read: { loaded: boolean; partial: boolean; positions: ReadonlyArray<{ coin: string; side: string }>; manualCoins: readonly string[] },
  botOn: boolean,
): CoinHolding | undefined {
  if (!read.loaded) return undefined;
  const sides = new Set(read.positions.filter(p => p.coin === coin).map(p => p.side));
  const byHand = read.manualCoins.includes(coin);
  if (sides.size === 0) return read.partial ? undefined : { coin, side: null, byHand, botOn };
  const [side] = sides;
  if (sides.size > 1 || (side !== 'LONG' && side !== 'SHORT')) return undefined;
  return { coin, side: side === 'LONG' ? 'long' : 'short', byHand, botOn };
}

/** On a WAIT day a daily strategy names no target: the bot keeps what it holds
 * and opens nothing. This says which of the two it is for one coin. A position
 * the member opened by hand, or one in a coin the bot is switched off for, is
 * never called the bot's. */
export function waitHoldingNote({ coin, side, byHand, botOn }: CoinHolding): string {
  if (!side) {
    // A bot that is not running opens nothing on any target, so nothing is said about one.
    return botOn
      ? `WAIT: nothing is held in ${coin}; the bot opens nothing until the signal names a target.`
      : `WAIT: nothing is held in ${coin}.`;
  }
  if (byHand) return `WAIT: your ${side} in ${coin} was opened by hand, so the bot leaves it alone.`;
  if (!botOn) return `WAIT: there is a ${side} in ${coin}, but the bot is not running for this coin.`;
  return `WAIT: the bot keeps its ${side} in ${coin} until the signal names a new target.`;
}

/** The note under a signal. `holding` is what the page knows about the
 * member's position in the coin; without it a WAIT day gets the general
 * sentence, which claims nothing about what is held. */
export function signalPolicyNote(
  signal: Pick<CryptoSignal, 'strategy' | 'action' | 'blocked' | 'source' | 'targetExposure' | 'botStrategy'>,
  holding?: CoinHolding,
) {
  if (signal.source === 'outlook') {
    return `Signal only. Your bot strategy (${strategyLabel(signal.botStrategy)}) has no rules for this asset, so the bot does not trade it.`;
  }
  if (signal.source === 'unavailable' || signal.blocked) return 'Signal unavailable — no new entries.';
  if (isDailyStrategy(signal.strategy) && signal.action.startsWith('WAIT') && signal.targetExposure === null) {
    return holding ? waitHoldingNote(holding) : 'WAIT: the bot keeps what it holds in this coin and opens nothing new.';
  }
  return null;
}

/** The slower reading as one line of a card, or null when the signal carries
 * none. Only the three words the server sends are ever printed. */
export function backgroundLine(signal: Pick<CryptoSignal, 'background'>): string | null {
  switch (signal.background) {
    case 'BULLISH': return 'Weeks ahead: bullish';
    case 'BEARISH': return 'Weeks ahead: bearish';
    case 'MIXED': return 'Weeks ahead: mixed';
    default: return null;
  }
}

export function notifyBotSignalsChanged() {
  localStorage.setItem(BOT_SIGNALS_STORAGE_KEY, `${Date.now()}:${Math.random()}`);
  window.dispatchEvent(new Event(BOT_SIGNALS_CHANGED));
}
