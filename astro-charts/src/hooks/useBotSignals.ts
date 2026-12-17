import { useState, useCallback, useEffect, useRef } from 'react';
import { getAuthToken } from '../utils/api';
import { useAuth } from '../contexts/AuthContext';
import { notifyBotSignalsChanged } from '../utils/bot-signal';
import { retryingRead, type RetryingRead } from '../utils/retry-read';
import { coinSwitchFailureText, coinSwitchLanded, coinSwitchRefused, saveCoinSwitch } from '../utils/coin-switch';

export function useBotSignals() {
  const { user } = useAuth();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Until the server has answered, the empty set means "not known", not "the
  // bot trades nothing". `enabledCoinsLoaded` says whether it is the server's
  // answer; `enabledCoinsError` says the last read failed. A coin may be
  // shown as off only once `enabledCoinsLoaded` is true.
  const [enabledCoins, setEnabledCoins] = useState<Set<string>>(new Set());
  const [enabledCoinsLoaded, setEnabledCoinsLoaded] = useState(false);
  const [enabledCoinsError, setEnabledCoinsError] = useState(false);

  // One read of the coins the bot trades. Resolves to whether the server
  // answered with the list.
  const lastCoins = useRef<Set<string> | null>(null);
  const readEnabledCoins = useCallback(async (): Promise<boolean> => {
    let coins: string[] | null = null;
    try {
      const authToken = getAuthToken();
      if (authToken) {
        const response = await fetch('/api/trading-config/status', {
          headers: { 'Authorization': `Bearer ${authToken}` },
        });
        if (response.ok) {
          const data = await response.json();
          if (Array.isArray(data?.enabledCoins)) coins = data.enabledCoins;
        }
      }
    } catch (err) {
      console.error('Failed to fetch enabled coins:', err);
    }
    if (!coins) {
      setEnabledCoinsError(true);
      return false;
    }
    lastCoins.current = new Set(coins);
    setEnabledCoins(new Set(coins));
    setEnabledCoinsLoaded(true);
    setEnabledCoinsError(false);
    return true;
  }, []);

  // Fetch enabled coins from server on mount. A read that fails is tried
  // again, less and less often, until one works.
  const coinsReader = useRef<RetryingRead | null>(null);
  useEffect(() => {
    const reader = retryingRead(readEnabledCoins);
    coinsReader.current = reader;
    void reader.run();
    return () => {
      reader.stop();
      coinsReader.current = null;
    };
  }, [readEnabledCoins]);

  // The member asked to try again: show it as loading, not as failed.
  const retryEnabledCoins = useCallback(async () => {
    setEnabledCoinsError(false);
    await (coinsReader.current ? coinsReader.current.run() : readEnabledCoins());
  }, [readEnabledCoins]);

  // Call this only from a control the member operates (a bot-trading switch).
  // The server decides action, confidence and sizing itself; the browser only
  // reports which coin was switched and to what.
  const updateSignal = useCallback(async (
    coin: string,
    enabled: boolean
  ) => {
    const authToken = getAuthToken();
    if (!authToken || !user?.id) {
      setError('Not authenticated');
      return false;
    }

    setLoading(true);
    setError(null);

    try {
      const result = await saveCoinSwitch(authToken, user.id, coin, enabled);

      if (result.saved) {
        if (result.enabledCoins) {
          // Update local state from server response
          setEnabledCoins(new Set(result.enabledCoins));
        } else if (enabled) {
          // Fallback local state update if toggle didn't return enabledCoins
          setEnabledCoins(prev => new Set(prev).add(coin));
        } else {
          setEnabledCoins(prev => {
            const next = new Set(prev);
            next.delete(coin);
            return next;
          });
        }
        notifyBotSignalsChanged();
        return true;
      }

      // NEVER fake success: a failed toggle (deploy restart, auth, 5xx)
      // must be visible, or the UI shows ON while Redis says OFF and the
      // bot rightly ignores the coin. That holds for the second write too:
      // it used to fail silently, and the switch showed the member's choice
      // as saved.
      setError('Failed to update bot signal');
      console.error('Bot signal update error:', result.step, result.status);
      if (!coinSwitchRefused(result)) {
        // Part of the change may be on the server. The switch must show what
        // the server has, not what was there before and not what was asked
        // for: read it again, and if that fails too, show it as not known
        // (the read keeps being tried).
        lastCoins.current = null;
        const read = await (coinsReader.current ? coinsReader.current.run() : readEnabledCoins());
        if (!read) setEnabledCoinsLoaded(false);
        notifyBotSignalsChanged();
        // The server shows the switch where the member put it: it was saved.
        if (read && coinSwitchLanded(coin, enabled, lastCoins.current)) {
          setError(null);
          return true;
        }
      }
      alert(coinSwitchFailureText(coin, result));
      return false;
    } finally {
      setLoading(false);
    }
  }, [user?.id, readEnabledCoins]);

  return {
    loading,
    error,
    enabledCoins,
    enabledCoinsLoaded,
    enabledCoinsError,
    retryEnabledCoins,
    updateSignal,
  };
}
