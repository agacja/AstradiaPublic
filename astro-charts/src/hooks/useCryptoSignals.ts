// Signed-in cards read the bot's selected strategy. Visitors use a labeled
// astrology preview from the batch API; all scoring remains server-side.
import { useState, useEffect, useCallback, useMemo } from 'react';
import { analysisApi, getAuthToken } from '../utils/api';
import { CRYPTO_CHARTS, COMMODITY_CHARTS } from '../utils/astrology';
import type { NatalChart } from '../utils/astrology';
import { getCustomCryptosFromStorage } from '../components/CustomCryptoSection';
import { useServerSignals } from './useServerSignals';
import { serverSignalToCardSignal, type BotStrategy } from '../utils/bot-signal';

export interface CryptoSignal {
  coin: string;
  action: string;
  confidence: number;
  risk: string;
  direction: number;
  yourLuck: number;
  natalReadings?: Array<{ indicator: string; description: string }>;
  bullish?: number; bearish?: number; volatility?: number;
  /** 'outlook': another engine's reading, shown because the member's bot
   * strategy has no rules for this asset. The bot does not trade it. */
  source?: 'bot' | 'outlook' | 'unavailable';
  strategy?: BotStrategy;
  /** With source 'outlook': the member's own bot strategy. */
  botStrategy?: BotStrategy;
  timestamp?: number;
  decisionAt?: number;
  targetExposure?: number | null;
  blocked?: boolean;
  outlook?: string;
  /** The slower reading, over weeks to months, when the engine gives one. */
  background?: 'BULLISH' | 'BEARISH' | 'MIXED';
}

export function useCryptoSignals(userChart: NatalChart | null, ignorePersonalLuck: boolean = false) {
  const server = useServerSignals(getCustomCryptosFromStorage().map(c => c.symbol));
  const serverCards = useMemo(() => Object.values(server.signals).map(serverSignalToCardSignal), [server.signals]);
  const [signals, setSignals] = useState<CryptoSignal[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const calculateSignals = useCallback(async () => {
    // Signed-in cards use the account feed, regardless of birth-chart state.
    // The batch API below is a visitor preview only.
    if (getAuthToken()) return;
    console.log('[useCryptoSignals] calculateSignals called, userChart:', userChart ? 'present' : 'null', 'ignorePersonalLuck:', ignorePersonalLuck);

    if (!userChart) {
      console.log('[useCryptoSignals] No userChart, clearing signals');
      setSignals([]);
      return;
    }

    setLoading(true);
    setError(null);

    try {
      const calculatedSignals: CryptoSignal[] = [];

      // Hardcoded cryptos + commodities + any custom ones. The server scores
      // its own chart of each (a custom coin's as the account saved it), so
      // only the symbols are sent.
      const assetEntries: Array<{ symbol: string }> = [
        ...Object.keys(CRYPTO_CHARTS),
        ...Object.keys(COMMODITY_CHARTS),
        ...getCustomCryptosFromStorage().map(custom => custom.symbol),
      ].map(symbol => ({ symbol }));

      // ── SINGLE BATCH CALL: backend scores ALL assets at once ──
      const batchResult = await analysisApi.calculateNatalTransitScoreBatch({ assets: assetEntries });

      if (batchResult.success && batchResult.results) {
        for (const { symbol: coin } of assetEntries) {
          const result = batchResult.results[coin];
          if (result?.success) {
            calculatedSignals.push({
              coin,
              action: result.action!,
              confidence: result.confidence!,
              risk: result.risk!,
              direction: result.direction ?? result.transitScore!,
              natalReadings: result.indicators?.filter(i => i.indicator.endsWith('natal house and aspect context')),
              bullish: result.bullishScore, bearish: result.bearishScore, volatility: result.volatilityScore,
              yourLuck: result.yourLuck!,
            });
            console.log(`[useCryptoSignals] ${coin}: transitScore=${result.transitScore}, yourLuck=${result.yourLuck}, action=${result.action} (from batch engine)`);
          } else {
            console.warn(`[useCryptoSignals] ${coin}: batch score failed:`, result?.error);
          }
        }
      } else {
        console.error('[useCryptoSignals] Batch scoring failed:', batchResult);
      }

      console.log('[useCryptoSignals] Setting signals:', calculatedSignals.map(s => `${s.coin}:${s.action}`).join(', '));
      setSignals(calculatedSignals);
    } catch (err) {
      console.error('Failed to calculate signals:', err);
      setError(err instanceof Error ? err.message : 'Failed to calculate signals');
    } finally {
      setLoading(false);
    }
  }, [userChart, ignorePersonalLuck]);

  // Calculate on mount and when user chart changes
  useEffect(() => {
    // Run calculation
    calculateSignals();
  }, [calculateSignals, server.authenticated]);

  return {
    authenticated: server.authenticated,
    signals: server.authenticated ? serverCards : signals,
    loading: server.authenticated ? server.loading : loading,
    error: server.authenticated ? server.error : error,
    refreshSignals: server.authenticated ? server.refreshSignals : calculateSignals,
  };
}

// When does this coin's signal next change? The server's forecast answers it:
// it steps the same engine the bot trades through the coming hours and returns
// the first change. The browser no longer asks the scoring endpoint for future
// dates itself, and that endpoint no longer accepts a date.
export async function findNextSignalChange(
  userChart: NatalChart | null,
  coin: string,
  currentAction: string,
  hoursAhead: number = 72
): Promise<{
  changeTime: Date | null;
  changeReason: string;
  newAction: string;
  hoursUntil: number | null;
}> {
  const stable = (changeReason: string) => ({
    changeTime: null, changeReason, newAction: currentAction, hoursUntil: null,
  });
  // Guard against null userChart (can happen during chart reset)
  if (!userChart) return stable('No chart available');
  try {
    const forecast = await analysisApi.getFutureTransits(coin, hoursAhead);
    const next = forecast.success ? forecast.signalChanges?.[0] : undefined;
    if (!next) return stable('Stable');
    const changeTime = new Date(next.changeTime);
    if (Number.isNaN(changeTime.getTime())) return stable('Stable');
    const hoursUntil = Math.max(1, Math.round((changeTime.getTime() - Date.now()) / 3_600_000));
    return { changeTime, changeReason: next.reason, newAction: next.newSignal, hoursUntil };
  } catch {
    return stable('Forecast unavailable');
  }
}
