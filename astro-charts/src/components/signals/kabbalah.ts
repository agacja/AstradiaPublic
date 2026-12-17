import { useEffect, useState } from 'react';
import { analysisApi } from '../../utils/api';
import { tidy, type MarkKind } from '../../redesign/ui';

export type KabbalahScores = Awaited<ReturnType<typeof analysisApi.kabbalahScores>>;

/** Engine outlook or impact word → the mark and word members see. */
export function outlookOf(v: string): { kind: MarkKind; word: string; ink: string } {
  const s = v.toLowerCase();
  if (s === 'bullish') return { kind: 'up', word: 'Bullish', ink: 'text-gold-ink' };
  if (s === 'bearish') return { kind: 'down', word: 'Bearish', ink: 'text-rose-ink' };
  if (s === 'volatility' || s === 'volatile') return { kind: 'neutral', word: 'Volatile', ink: 'text-violet-ink' };
  return { kind: 'neutral', word: 'Neutral', ink: 'text-ink' };
}

export const signedScore = (n: number) => (n > 0 ? `+${n}` : n < 0 ? `−${Math.abs(n)}` : '0');

/** The server's summary without the outlook it opens with: "BULLISH — dominated by …" → "Dominated by …". */
export function summaryOf(text: string): string {
  const dash = text.indexOf(' — ');
  const reason = dash === -1 ? text : text.slice(dash + 3);
  return tidy(reason.charAt(0).toUpperCase() + reason.slice(1));
}

/** The Kabbalah reading of every asset, read again every five minutes while `enabled`. */
export function useKabbalahScores(enabled: boolean) {
  const [data, setData] = useState<KabbalahScores | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    const load = async () => {
      try {
        const r = await analysisApi.kabbalahScores();
        if (!alive) return;
        if (r.success) {
          setData(r);
          setError(null);
        } else setError(r.error || 'Failed to load');
      } catch {
        if (alive) setError('Failed to load Kabbalah scores');
      }
    };
    void load();
    const timer = setInterval(() => void load(), 5 * 60 * 1000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, [enabled, attempt]);
  const retry = () => {
    setError(null);
    setAttempt((n) => n + 1);
  };
  return { data, error, retry };
}
