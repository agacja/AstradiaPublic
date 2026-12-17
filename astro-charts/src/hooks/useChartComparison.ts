import { useCallback, useEffect, useState } from 'react';
import { analysisApi, type ChartComparison, type ChartMeetingInDepth } from '../utils/api';

/** The server reads the sky anew every five minutes. Asking sooner gets the same answer. */
const EVERY_MS = 5 * 60_000;

/** The member's chart beside every listed asset's. What was read stays while it is asked for again. */
export function useChartComparison() {
  const [comparison, setComparison] = useState<ChartComparison | null>(null);
  const [failed, setFailed] = useState(false);
  const [asked, setAsked] = useState(0);
  const retry = useCallback(() => setAsked((n) => n + 1), []);

  useEffect(() => {
    let live = true;
    analysisApi
      .chartComparison()
      .then((fresh) => {
        if (!live) return;
        setComparison(fresh);
        setFailed(false);
      })
      .catch(() => live && setFailed(true));
    const timer = setTimeout(retry, EVERY_MS);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [asked, retry]);

  return { comparison, failed, retry };
}

/** One asset's chart and the member's in depth, asked for when it is chosen and kept while it is read. */
export function useChartMeeting(symbol: string | undefined, at: string | undefined) {
  const [kept, setKept] = useState<Record<string, ChartMeetingInDepth>>({});
  const [failed, setFailed] = useState<string | null>(null);
  const has = symbol !== undefined && kept[symbol]?.at === at;

  useEffect(() => {
    if (!symbol || !at || has) return;
    let live = true;
    analysisApi
      .chartComparisonWith(symbol)
      .then((meeting) => {
        if (!live) return;
        setKept((all) => ({ ...all, [symbol]: meeting }));
        setFailed(null);
      })
      .catch(() => live && setFailed(symbol));
    return () => {
      live = false;
    };
  }, [symbol, at, has]);

  return { meeting: symbol ? kept[symbol] : undefined, failed: failed === symbol && symbol !== undefined };
}
