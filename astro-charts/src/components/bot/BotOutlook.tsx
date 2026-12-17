import { Button, Card, Skeleton, StateLabel, type MarkKind } from '../../redesign/ui';
import { CoinMark, goTo } from './ui';

export interface OutlookRow {
  coin: string;
  /** The coin's signal now, in a word, when there is one. */
  now: string | null;
  /** "in 14h", "in 2d", "Stable" or a dash. */
  when: string;
  change: { text: string; mark: MarkKind };
  /** The forecast's own reason, when it gave one. */
  reason: string | null;
}

/** When each signal is expected to change over the next 72 hours. */
export function BotOutlook({ dailyStrategy, hasChart, loading, rows }: { dailyStrategy: boolean; hasChart: boolean; loading: boolean; rows: OutlookRow[] }) {
  return (
    <Card className="flex-1">
      {dailyStrategy ? (
        <p className="text-[16px] leading-relaxed text-ink-2">This strategy decides once per UTC day. Personalized 72-hour exit forecasts do not apply.</p>
      ) : !hasChart ? (
        <div className="flex flex-col items-start gap-3">
          <p className="text-[16px] leading-relaxed text-ink-2">Enter your birth data to see predictions.</p>
          <Button variant="quiet" iconEnd="arrowUpRight" onClick={() => goTo('/personal')}>
            Open your chart
          </Button>
        </div>
      ) : (
        <ul className="flex flex-col gap-5">
          {rows.map((row) => (
            <li key={row.coin} className="grid grid-cols-[6.25rem_minmax(0,1fr)_auto] items-start gap-x-4">
              <div className="flex gap-2.5">
                <CoinMark symbol={row.coin} size={20} className="mt-0.5 text-ink-2" />
                <div className="flex flex-col gap-1">
                  <p className="font-display text-[24px] leading-none text-ink">{row.coin}</p>
                  {row.now && <p className="text-[13.5px] text-ink-muted">{row.now} now</p>}
                </div>
              </div>
              <div className="flex min-w-0 flex-col gap-1 pt-0.5">
                {loading ? (
                  <Skeleton className="h-4 w-28" />
                ) : (
                  <StateLabel kind={row.change.mark} className="text-[16px]">{row.change.text}</StateLabel>
                )}
                {!loading && row.reason && <p className="text-[14px] leading-snug text-ink-muted">{row.reason}</p>}
              </div>
              <div className="flex justify-end pt-0.5 text-[16px] font-semibold tabular-nums text-ink">
                {loading ? <Skeleton className="h-4 w-10" /> : row.when}
              </div>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
