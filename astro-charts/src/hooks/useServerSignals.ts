import { useState, useEffect, useCallback, useRef } from 'react';
import { getAuthToken } from '../utils/api';
import { BOT_SIGNALS_CHANGED, BOT_SIGNALS_STORAGE_KEY, type ServerSignal } from '../utils/bot-signal';

/** Asset signal displays consume this account-selected feed. Failures never
 * substitute a personalized preview or another strategy's scores. */
export function useServerSignals(coins: string[] = [], pollMs = 60_000, enabled = true) {
  const [token, setToken] = useState(getAuthToken);
  const [signals, setSignals] = useState<Record<string, ServerSignal>>({});
  const [loading, setLoading] = useState(!!token);
  const [error, setError] = useState<string | null>(null);
  const controller = useRef<AbortController | null>(null);
  const coinKey = [...new Set(coins)].sort().join(',');

  const refreshSignals = useCallback(async () => {
    controller.current?.abort();
    const request = new AbortController();
    controller.current = request;
    if (!token || !enabled) { setSignals({}); setLoading(false); setError(null); return; }
    setLoading(true);
    try {
      const res = await fetch(`/api/bot-internal/my-signals?coins=${encodeURIComponent(coinKey)}`, {
        headers: { Authorization: `Bearer ${token}` }, signal: request.signal, cache: 'no-store',
      });
      if (!res.ok) throw new Error('Bot signals unavailable');
      const data = await res.json();
      if (!data.success || !Array.isArray(data.signals) ||
          !['revised', 'archived-daily-v1', 'website-backtest-v1'].includes(data.strategy)) {
        throw new Error('Bot signals unavailable');
      }
      if (request.signal.aborted || getAuthToken() !== token) return;
      const next: Record<string, ServerSignal> = {};
      for (const s of data.signals as ServerSignal[]) {
        if (s.strategy !== data.strategy) throw new Error('Signal strategy mismatch');
        next[s.coin] = s;
      }
      setSignals(next);
      setError(null);
    } catch {
      if (!request.signal.aborted) { setSignals({}); setError('Bot signals unavailable. Refresh to retry.'); }
    } finally {
      if (!request.signal.aborted) setLoading(false);
    }
  }, [token, coinKey, enabled]);

  useEffect(() => {
    const invalidate = () => {
      controller.current?.abort();
      setSignals({});
      const current = getAuthToken();
      setToken(current);
      if (current === token) void refreshSignals();
    };
    const storage = (e: StorageEvent) => {
      if (e.key === 'auth_token' || e.key === BOT_SIGNALS_STORAGE_KEY) invalidate();
    };
    const poll = () => getAuthToken() === token ? void refreshSignals() : invalidate();
    void refreshSignals();
    const interval = setInterval(poll, pollMs);
    window.addEventListener(BOT_SIGNALS_CHANGED, invalidate);
    window.addEventListener('auth-token-changed', invalidate);
    window.addEventListener('storage', storage);
    window.addEventListener('focus', poll);
    return () => {
      controller.current?.abort(); clearInterval(interval);
      window.removeEventListener(BOT_SIGNALS_CHANGED, invalidate);
      window.removeEventListener('auth-token-changed', invalidate);
      window.removeEventListener('storage', storage);
      window.removeEventListener('focus', poll);
    };
  }, [token, pollMs, refreshSignals]);

  return { signals, loading, error, authenticated: enabled && !!token, refreshSignals };
}
