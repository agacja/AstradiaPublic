import { cn, NightPanel, Skeleton } from '../../redesign/ui';
import { price, qty } from './format';
import { CoinMark } from './ui';

interface Level {
  px: string;
  sz: string;
}

/**
 * The order book on a night panel: asks (rose) over bids (gold), each row with
 * its size and the running total from the best price out, a depth bar behind
 * it, and the mid price with the spread between them. With `onPick`, a row
 * puts its price in the order form.
 */
export function OrderBook({
  coin,
  bids,
  asks,
  mid,
  levels = 10,
  onPick,
  className,
}: {
  coin: string;
  bids: Level[];
  asks: Level[];
  mid: number | null;
  levels?: number;
  onPick?: (px: string) => void;
  className?: string;
}) {
  const topAsks = asks.slice(0, levels);
  const topBids = bids.slice(0, levels);
  const maxAsk = Math.max(...topAsks.map((l) => parseFloat(l.sz)), 1e-9);
  const maxBid = Math.max(...topBids.map((l) => parseFloat(l.sz)), 1e-9);
  const running = (list: Level[]) => {
    let sum = 0;
    return list.map((l) => (sum += parseFloat(l.sz)));
  };
  const askTotals = running(topAsks);
  const bidTotals = running(topBids);
  const spread =
    asks[0] && bids[0] ? ((parseFloat(asks[0].px) - parseFloat(bids[0].px)) / parseFloat(bids[0].px)) * 100 : null;
  const empty = !topAsks.length && !topBids.length;

  const row = (level: Level, total: number, side: 'ask' | 'bid', max: number, key: string) => {
    const inner = (
      <>
        <span
          aria-hidden="true"
          className={cn('absolute inset-y-0.5 right-0 rounded-[6px]', side === 'ask' ? 'bg-rose-bright/15' : 'bg-gold-bright/15')}
          style={{ width: `${(parseFloat(level.sz) / max) * 100}%` }}
        />
        <span className={cn('relative font-semibold', side === 'ask' ? 'text-rose-bright' : 'text-gold-bright')}>{price(parseFloat(level.px))}</span>
        <span className="relative text-right text-night-ink-2">{qty(parseFloat(level.sz))}</span>
        <span className="relative text-right text-night-muted">{qty(total, 2)}</span>
      </>
    );
    const cls = 'relative grid h-7 grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)_minmax(0,1fr)] items-center gap-2 px-2 text-[13.5px] tabular-nums';
    return onPick ? (
      <button key={key} type="button" onClick={() => onPick(level.px)} aria-label={`Use ${price(parseFloat(level.px))} as the limit price`} className={cn(cls, 'w-full rounded-[8px] text-left hover:bg-night-2')}>
        {inner}
      </button>
    ) : (
      <div key={key} className={cls}>
        {inner}
      </div>
    );
  };

  return (
    <NightPanel stars={false} className={cn('p-4 md:p-5', className)}>
      <div className="flex flex-col gap-3">
        <div className="flex items-baseline justify-between gap-4 px-2">
          <h2 className="font-display text-[24px] leading-none text-night-ink">Order book</h2>
          <span className="flex items-center gap-2 text-[14px] text-night-muted">
            <CoinMark symbol={coin} size={16} className="text-night-muted" />
            {coin}/USD
          </span>
        </div>
        <div aria-hidden="true" className="grid grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)_minmax(0,1fr)] gap-2 px-2 text-[13px] font-semibold text-night-muted">
          <span>Price</span>
          <span className="text-right">Size</span>
          <span className="text-right">Total</span>
        </div>
        {empty ? (
          <div aria-hidden="true" className="flex flex-col gap-2 px-2">
            {Array.from({ length: 8 }, (_, i) => (
              <Skeleton key={i} tone="night" className="h-4 w-full" />
            ))}
          </div>
        ) : (
          <div className="flex flex-col">
            {topAsks
              .map((level, i) => ({ level, total: askTotals[i], i }))
              .reverse()
              .map(({ level, total, i }) => row(level, total, 'ask', maxAsk, `a${i}`))}
            <div className="my-1.5 flex items-baseline justify-between gap-3 rounded-[10px] bg-night-2 px-2 py-2">
              <span className="text-[17px] font-semibold tabular-nums text-night-ink">{mid ? price(mid) : '—'}</span>
              <span className="text-[13.5px] tabular-nums text-night-muted">{spread !== null ? `Spread ${spread.toFixed(3)}%` : ''}</span>
            </div>
            {topBids.map((level, i) => row(level, bidTotals[i], 'bid', maxBid, `b${i}`))}
          </div>
        )}
      </div>
    </NightPanel>
  );
}
