import { cn, Delta, Skeleton, StateLabel } from '../../redesign/ui';
import { price, qty, signedUsd } from './format';
import { CoinMark } from './ui';

export interface PositionRow {
  coin: string;
  side: 'LONG' | 'SHORT';
  size: number;
  entryPrice: number;
  currentPrice: number;
  pnl: number;
  pnlPercent: number;
  leverage?: number;
  liquidationPx?: number | null;
}

/**
 * Open positions on a night panel. On wide screens a ledger with aligned
 * columns; on phones each position is a block with its profit beside the
 * market and the figures in a grid under it.
 */
export function PositionsTable({
  positions,
  manualCoins,
  showLiquidation = false,
  selectedCoin,
  onSelect,
  onClose,
  closeDisabled,
  closing,
}: {
  positions: PositionRow[];
  /** Coins opened by hand; when given, each row says whose it is. */
  manualCoins?: string[];
  showLiquidation?: boolean;
  selectedCoin?: string;
  /** Rows pick their market when this is given (the Trade screen). */
  onSelect?: (coin: string) => void;
  onClose: (position: PositionRow) => void;
  closeDisabled?: boolean;
  /** The coin whose close is on its way. */
  closing?: string | null;
}) {
  // The ledger needs room: it appears when the panel itself is wide (a
  // container query), so a narrow column on a wide screen gets the blocks.
  const cols = showLiquidation
    ? '@3xl:grid-cols-[minmax(0,1.45fr)_repeat(4,minmax(0,1fr))_minmax(0,1.25fr)_92px]'
    : '@3xl:grid-cols-[minmax(0,1.45fr)_repeat(3,minmax(0,1fr))_minmax(0,1.25fr)_92px]';
  const figures = (p: PositionRow) => [
    { label: 'Size', value: qty(p.size) },
    { label: 'Entry', value: price(p.entryPrice) },
    { label: 'Mark', value: price(p.currentPrice) },
    ...(showLiquidation ? [{ label: 'Liquidation', value: p.liquidationPx ? price(p.liquidationPx) : '—' }] : []),
  ];

  return (
    <div className="@container flex flex-col">
      <div aria-hidden="true" className={cn('hidden gap-x-5 px-3 pb-3 text-[13.5px] font-semibold text-night-muted @3xl:grid', cols)}>
        <span>Market</span>
        <span className="text-right">Size</span>
        <span className="text-right">Entry</span>
        <span className="text-right">Mark</span>
        {showLiquidation && <span className="text-right">Liquidation</span>}
        <span className="text-right">Profit</span>
        <span />
      </div>
      <ul className="flex flex-col gap-1">
        {positions.map((p, i) => {
          const byHand = manualCoins?.includes(p.coin);
          const selected = selectedCoin === p.coin;
          const up = p.pnl >= 0;
          return (
            <li
              key={`${p.coin}-${i}`}
              onClick={onSelect ? () => onSelect(p.coin) : undefined}
              className={cn(
                'rounded-[16px] px-3 py-4 transition-colors duration-200 @3xl:py-3.5',
                onSelect && 'cursor-pointer hover:bg-night-2',
                selected && 'bg-night-2',
              )}
            >
              <div className={cn('grid grid-cols-[minmax(0,1fr)_auto] items-start gap-x-5 gap-y-4 @3xl:items-center @3xl:gap-y-0', cols)}>
                <div className="order-1 flex min-w-0 flex-col gap-1.5 @3xl:order-none">
                  <p className="flex min-w-0 items-center gap-2.5">
                    <CoinMark symbol={p.coin} size={20} className="text-night-ink-2" />
                    <span className="font-display text-[24px] leading-none text-night-ink">{p.coin}</span>
                    {manualCoins && <span className="truncate pt-0.5 text-[13.5px] font-semibold text-night-muted">{byHand ? 'By hand' : 'Bot'}</span>}
                  </p>
                  <StateLabel kind={p.side === 'LONG' ? 'up' : 'down'} tone="night" className="text-[14px]">
                    {p.side === 'LONG' ? 'Long' : 'Short'}
                    {p.leverage ? <span className="font-normal text-night-muted">{` · ${p.leverage}×`}</span> : null}
                  </StateLabel>
                </div>
                {/* Blocks: the figures and Close share one grid, Close in the last
                    cell, so no row is spent on the button alone. Ledger: both
                    dissolve into its columns. */}
                <div
                  className={cn(
                    'order-3 col-span-2 grid grid-cols-2 items-end gap-x-5 gap-y-3 @3xl:contents',
                    showLiquidation ? '@md:grid-cols-[repeat(4,minmax(0,1fr))_auto]' : '@md:grid-cols-[repeat(3,minmax(0,1fr))_auto]',
                  )}
                >
                  <dl className="contents">
                    {figures(p).map((f) => (
                      <div key={f.label} className="flex min-w-0 flex-col gap-0.5 @3xl:text-right">
                        <dt className="text-[13px] text-night-muted @3xl:sr-only">{f.label}</dt>
                        <dd className="truncate text-[15px] tabular-nums text-night-ink-2">{f.value}</dd>
                      </div>
                    ))}
                  </dl>
                  <div className={cn('flex justify-end @md:col-span-1 @3xl:order-last', figures(p).length % 2 === 0 && 'col-span-2')}>
                    <button
                      type="button"
                      disabled={closeDisabled || closing === p.coin}
                      onClick={(event) => {
                        event.stopPropagation();
                        onClose(p);
                      }}
                      className="inline-flex min-h-11 items-center justify-center rounded-[12px] bg-night-3 px-4 text-[14px] font-semibold text-night-ink transition-colors duration-200 hover:bg-night-line hover:text-rose-bright disabled:cursor-wait disabled:opacity-55"
                    >
                      {closing === p.coin ? 'Closing…' : 'Close'}
                    </button>
                  </div>
                </div>
                <div className="order-2 flex flex-col items-end gap-0.5 @3xl:order-none">
                  <span className={cn('text-[17px] font-semibold tabular-nums', up ? 'text-gold-bright' : 'text-rose-bright')}>{signedUsd(p.pnl)}</span>
                  <Delta value={p.pnlPercent} tone="night" className="text-[13.5px]" />
                </div>
              </div>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** Position rows on their way, shaped like the ledger. */
export function PositionsSkeleton({ rows = 3 }: { rows?: number }) {
  return (
    <div aria-hidden="true" className="flex flex-col gap-5 px-3 py-2">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="flex items-center justify-between gap-6">
          <div className="flex flex-col gap-2">
            <Skeleton tone="night" className="h-6 w-20" />
            <Skeleton tone="night" className="h-3.5 w-24" />
          </div>
          <Skeleton tone="night" className="hidden h-4 flex-1 sm:block" />
          <Skeleton tone="night" className="h-5 w-24" />
        </div>
      ))}
    </div>
  );
}
