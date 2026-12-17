// Hook to fetch display signals for custom cryptos via the batch endpoint
import { useState, useEffect, useCallback } from 'react';
import type { NatalChart } from '../utils/astrology';
import { analysisApi, getAuthToken } from '../utils/api';
import { getCustomCryptosFromStorage } from '../components/CustomCryptoSection';

// The server scores a custom coin only from its registered chart, never from
// one sent with the request. A coin saved in this browser before it was ever
// registered is registered here, once per session, so that its reading
// appears on the next refresh.
const registrationTried = new Set<string>();
function registerCustomCoin(coin: { symbol: string; name: string; genesisDate: Date; latitude: number; longitude: number }) {
  const token = getAuthToken();
  if (!token || registrationTried.has(coin.symbol)) return;
  registrationTried.add(coin.symbol);
  fetch('/api/bot-internal/custom-asset', {
    method: 'POST',
    headers: { 'Authorization': `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ symbol: coin.symbol, birthDate: coin.genesisDate.toISOString(), latitude: coin.latitude, longitude: coin.longitude, name: coin.name }),
  }).catch(() => {});
}

export interface CustomCryptoSignal {
  symbol: string;
  name: string;
  action: string;
  confidence: number;
  risk: string;
  direction: number;
  yourLuck: number;
  natalReadings?: Array<{ indicator: string; description: string }>;
  bullish?: number; bearish?: number; volatility?: number;
}

export function useCustomCryptoSignals(
  userChart: NatalChart | null,
  _userTransitScoreOverride?: number,
  enabled: boolean = true
) {
  const [customSignals, setCustomSignals] = useState<CustomCryptoSignal[]>([]);
  const [loading, setLoading] = useState(false);

  const calculateSignals = useCallback(async () => {
    if (!userChart || !enabled) {
      setCustomSignals([]);
      return;
    }

    setLoading(true);
    try {
      const customCryptos = getCustomCryptosFromStorage();
      if (customCryptos.length === 0) {
        setCustomSignals([]);
        setLoading(false);
        return;
      }

      // Single batch call for all custom cryptos. Each is scored from the
      // chart the account registered for it, so only the symbols are sent.
      const result = await analysisApi.calculateNatalTransitScoreBatch({
        assets: customCryptos.map(c => ({ symbol: c.symbol })),
      });

      if (!result.success || !result.results) {
        setCustomSignals([]);
        setLoading(false);
        return;
      }

      const signals: CustomCryptoSignal[] = [];

      for (const crypto of customCryptos) {
        const r = result.results[crypto.symbol];
        if (!r?.success) {
          registerCustomCoin(crypto);
          continue;
        }

        signals.push({
          symbol: crypto.symbol,
          name: crypto.name,
          action: r.action!,
          confidence: r.confidence!,
          risk: r.risk!,
          direction: r.direction ?? r.transitScore!,
          natalReadings: r.indicators?.filter(i => i.indicator.endsWith('natal house and aspect context')),
          bullish: r.bullishScore, bearish: r.bearishScore, volatility: r.volatilityScore,
          yourLuck: r.yourLuck!,
        });
      }

      // Display only. Recalculating must never change whether the bot trades a
      // coin: that is saved solely when the member flips the switch
      // (useBotSignals.updateSignal).
      setCustomSignals(signals);
    } catch (err) {
      console.error('Error calculating custom crypto signals:', err);
    } finally {
      setLoading(false);
    }
  }, [userChart, enabled]);

  useEffect(() => {
    let cancelled = false;

    const runCalculation = async () => {
      if (cancelled) return;
      try {
        await calculateSignals();
      } catch (err) {
        if (!cancelled) {
          console.error('Custom crypto signal calculation failed:', err);
        }
      }
    };

    runCalculation();

    return () => {
      cancelled = true;
    };
  }, [calculateSignals]);

  return {
    customSignals,
    loading,
    refreshSignals: calculateSignals,
  };
}
