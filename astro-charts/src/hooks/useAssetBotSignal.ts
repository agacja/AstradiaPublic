import { createContext, useContext, useMemo } from 'react';
import type { CryptoSignal } from './useCryptoSignals';
import { useServerSignals } from './useServerSignals';
import { serverSignalToCardSignal } from '../utils/bot-signal';

// The Signals page already polls the account's feed. Its child panels must
// show the same decision, including loading and unavailable states.
export const AssetSignalContext = createContext<{
  symbol: string;
  signal: CryptoSignal | undefined;
  authenticated: boolean;
  loading: boolean;
  error: string | null;
} | null>(null);
export function useAssetBotSignal(symbol: string | undefined, enabled = true) {
  const context = useContext(AssetSignalContext);
  const shared = enabled && context?.symbol === symbol ? context : null;
  const feed = useServerSignals(symbol ? [symbol] : [], 60_000, enabled && !shared);
  const row = symbol ? feed.signals[symbol] : undefined;
  const signal = useMemo(() => row ? serverSignalToCardSignal(row) : undefined, [row]);
  return shared ?? { signal, authenticated: feed.authenticated, loading: feed.loading, error: feed.error };
}
