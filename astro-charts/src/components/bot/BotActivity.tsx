import { cn, Mark, NightPanel } from '../../redesign/ui';
import { price, qty, when } from './format';
import { CoinMark } from './ui';

export interface BotTrade {
  id: string;
  coin: string;
  action: string;
  side: 'LONG' | 'SHORT';
  size: number;
  price: number;
  leverage: number;
  timestamp: string;
  status: 'pending' | 'executed' | 'failed';
  error?: string;
}

/** What a fill did, in words. "Opened" covers adding to a position, "closed" trimming one. */
function verb(trade: BotTrade) {
  const side = trade.side === 'LONG' ? 'long' : 'short';
  if (trade.action === 'OPEN/INCREASE') return `Opened ${side}`;
  if (trade.action === 'REDUCE/CLOSE') return `Closed ${side}`;
  return `${trade.action.charAt(0)}${trade.action.slice(1).toLowerCase()} ${side}`;
}

/** The bot's last ten fills, newest first, on a night panel. */
export function BotActivity({ trades }: { trades: BotTrade[] }) {
  return (
    <NightPanel stars={false} className="flex-1 p-5 md:p-8">
      {trades.length === 0 ? (
        <p className="text-[16px] text-night-ink-2">No trades yet. The bot's fills show here as it makes them.</p>
      ) : (
        <ul className="flex flex-col gap-5">
          {trades
            .slice(-10)
            .reverse()
            .map((trade) => (
              <li key={trade.id} className="grid grid-cols-[minmax(0,1fr)_auto] items-baseline gap-x-4 gap-y-1">
                <p className="flex min-w-0 items-center gap-2.5">
                  <CoinMark symbol={trade.coin} size={18} className="text-night-ink-2" />
                  <span className="text-[16px] font-semibold text-night-ink">{trade.coin}</span>
                  <span className="flex min-w-0 items-center gap-2 text-[15px] text-night-ink-2">
                    <Mark kind={trade.side === 'LONG' ? 'up' : 'down'} tone="night" />
                    <span className="truncate">{verb(trade)}</span>
                  </span>
                </p>
                <p
                  className={cn(
                    'text-right text-[14px] font-semibold',
                    trade.status === 'failed' ? 'text-rose-bright' : trade.status === 'pending' ? 'text-night-muted' : 'text-night-ink-2',
                  )}
                >
                  {trade.status === 'executed' ? 'Filled' : trade.status === 'failed' ? 'Failed' : 'Pending'}
                </p>
                <p className="pl-[28px] text-[14px] tabular-nums text-night-muted">
                  {qty(trade.size)} at {price(trade.price)}
                  {trade.leverage > 1 ? ` · ${trade.leverage}×` : ''}
                </p>
                <p className="text-right text-[14px] tabular-nums text-night-muted">{when(trade.timestamp)}</p>
                {trade.error && <p className="col-span-2 pl-[28px] text-[14px] leading-snug text-rose-bright">{trade.error}</p>}
              </li>
            ))}
        </ul>
      )}
    </NightPanel>
  );
}
