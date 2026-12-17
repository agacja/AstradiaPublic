import { POSITIONS_PARTIAL, type PositionsView } from '../../utils/positions-view';
import { Button, cn, NightPanel } from '../../redesign/ui';
import { signedUsd, usd } from './format';
import { PositionsSkeleton, PositionsTable, type PositionRow } from './PositionsTable';
import { Notice } from './ui';

export interface AccountSummary {
  accountValue: number;
  totalMarginUsed: number;
  totalNtlPos: number;
  withdrawable: number;
  totalUnrealizedPnl: number;
}

/**
 * The account's open positions, live from Hyperliquid, with the account's
 * figures above them. "No positions" is said only when a read said so.
 */
export function BotPositions({
  shown,
  positions,
  partial,
  manualCoins,
  summary,
  onClose,
  closing,
  notice,
  onRetry,
}: {
  shown: PositionsView;
  positions: PositionRow[];
  partial: boolean;
  manualCoins: string[];
  summary: AccountSummary | null;
  onClose: (position: PositionRow) => void;
  closing: string | null;
  notice: { tone: 'ok' | 'error'; text: string } | null;
  onRetry: () => void;
}) {
  return (
    <NightPanel className="p-5 sm:p-7 md:p-9">
      <div className="flex flex-col gap-8">
        {summary && (
          <dl className="grid grid-cols-2 gap-x-6 gap-y-6 lg:grid-cols-4">
            {[
              { label: 'Account value', value: usd(summary.accountValue), tone: '' },
              { label: 'Open profit', value: signedUsd(summary.totalUnrealizedPnl), tone: summary.totalUnrealizedPnl >= 0 ? 'text-gold-bright' : 'text-rose-bright' },
              { label: 'Margin used', value: usd(summary.totalMarginUsed), tone: '' },
              { label: 'Free to use', value: usd(summary.withdrawable), tone: '' },
            ].map((figure) => (
              <div key={figure.label} className="flex min-w-0 flex-col gap-1.5">
                <dt className="text-[14px] font-semibold text-night-muted">{figure.label}</dt>
                <dd className={cn('truncate text-[24px] font-semibold leading-none tabular-nums md:text-[28px]', figure.tone || 'text-night-ink')}>{figure.value}</dd>
              </div>
            ))}
          </dl>
        )}

        {notice && <Notice tone={notice.tone} night>{notice.text}</Notice>}

        {shown === 'loading' ? (
          <PositionsSkeleton />
        ) : shown === 'unread' ? (
          // Nothing was ever read: saying "no positions" here would be a guess.
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <Notice tone="error" night>Your positions could not be loaded. This does not close or change them. Trying again…</Notice>
            <Button variant="textNight" icon="refresh" onClick={onRetry}>
              Try again
            </Button>
          </div>
        ) : shown === 'none' && !partial ? (
          <div className="flex flex-col gap-1">
            <p className="text-[17px] font-semibold text-night-ink">No open positions</p>
            <p className="text-[15px] text-night-muted">The bot opens positions from the coins you switch on.</p>
          </div>
        ) : shown === 'none' ? (
          <p role="status" className="text-[15px] text-night-ink-2">
            {POSITIONS_PARTIAL} No positions on the markets that could be read.
          </p>
        ) : (
          <div className="flex flex-col gap-3">
            {partial && <p role="status" className="text-[14px] text-night-muted">{POSITIONS_PARTIAL}</p>}
            <PositionsTable positions={positions} manualCoins={manualCoins} showLiquidation onClose={onClose} closing={closing} />
          </div>
        )}
      </div>
    </NightPanel>
  );
}
