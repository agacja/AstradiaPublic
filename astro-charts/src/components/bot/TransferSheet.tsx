import { useId, useState } from 'react';
import type { TransferResult } from '../../hooks/useTradingConfig';
import { maxTransferAmount, perpsTransferable } from '../../utils/transfer-amount';
import { balanceUsd } from '../../utils/balance-text';
import { Button, cn, Field, Segmented, Sheet } from '../../redesign/ui';
import { usd } from './format';
import { AmountInput, Notice, TransferIcon } from './ui';

type Direction = 'toPerp' | 'toSpot';

/**
 * Moves money between Spot and Perps on the member's Hyperliquid account
 * (server-signed, /trading-config/transfer). Used by The Magician and Trade.
 */
export function TransferSheet({
  open,
  onClose,
  direction,
  balances,
  balancesLoaded,
  withdrawable,
  loading,
  transfer,
  fetchBalances,
}: {
  open: boolean;
  onClose: () => void;
  /** The direction to start on (a "Move it to Perps" button opens on toPerp). */
  direction?: Direction;
  balances: { perpBalance: number; spotBalance: number };
  balancesLoaded: boolean;
  /** What the exchange says is free on Perps, when a positions read has said. */
  withdrawable?: number | null;
  loading: boolean;
  transfer: (amount: number, toPerp: boolean) => Promise<TransferResult>;
  fetchBalances: () => Promise<boolean>;
}) {
  const [transferAmount, setTransferAmount] = useState('');
  const [transferDirection, setTransferDirection] = useState<Direction>(direction ?? 'toPerp');
  const [transferSuccess, setTransferSuccess] = useState<string | null>(null);
  const [transferError, setTransferError] = useState<string | null>(null);
  const amountId = useId();

  // Each time the sheet opens it starts on the direction asked for, with no
  // old error (state adjusted while rendering, as React recommends).
  const [wasOpen, setWasOpen] = useState(open);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) {
      setTransferDirection(direction ?? 'toPerp');
      setTransferError(null);
    }
  }

  const handleTransfer = async () => {
    setTransferError(null);
    setTransferSuccess(null);
    const amount = parseFloat(transferAmount);
    if (isNaN(amount) || amount <= 0) {
      setTransferError('Enter a valid amount');
      return;
    }
    const toPerp = transferDirection === 'toPerp';
    const result = await transfer(amount, toPerp);
    if (result.outcome === 'done') {
      setTransferSuccess(`Moved ${usd(amount)} to ${toPerp ? 'Perps' : 'Spot'}`);
      setTransferAmount('');
      setTimeout(() => setTransferSuccess(null), 3000);
    } else {
      // The sentence for THIS transfer. It used to be read from the error of
      // whatever the bot screen did before, which this call had just cleared.
      setTransferError(result.message);
      // It may have been made: read the balances again so the member can check.
      if (result.outcome === 'unsure') setTimeout(() => { void fetchBalances(); }, 1500);
    }
  };

  const fillMax = () => {
    // To Spot can move only what is free on Perps, not the account value
    // shown above. Either way the amount is rounded down, so it is never
    // more than is there.
    const max = transferDirection === 'toPerp'
      ? balances.spotBalance
      : perpsTransferable(balances.perpBalance, withdrawable);
    setTransferAmount(maxTransferAmount(max));
  };

  const amount = parseFloat(transferAmount);
  const valid = Number.isFinite(amount) && amount > 0;
  const toPerp = transferDirection === 'toPerp';
  // Read left to right: where the money leaves, then where it lands.
  const sides = [
    { key: 'spot', name: 'Spot', value: balances.spotBalance, from: toPerp },
    { key: 'perp', name: 'Perps', value: balances.perpBalance, from: !toPerp },
  ].sort((a, b) => Number(b.from) - Number(a.from));

  return (
    <Sheet
      open={open}
      onClose={onClose}
      title="Move funds"
      footer={
        <Button size="lg" onClick={handleTransfer} disabled={loading || !transferAmount} className="w-full sm:w-auto">
          <TransferIcon />
          {loading ? 'Moving…' : valid ? `Move ${usd(amount)}` : 'Move funds'}
        </Button>
      }
    >
      <div className="flex flex-col gap-6">
        <Segmented
          label="Direction"
          value={transferDirection}
          onChange={(next) => { setTransferDirection(next); setTransferError(null); }}
          options={[
            { value: 'toPerp', label: 'Spot to Perps' },
            { value: 'toSpot', label: 'Perps to Spot' },
          ]}
          className="self-start"
        />
        <dl className="grid grid-cols-2 gap-3">
          {sides.map((side) => (
            <div key={side.key} className={cn('flex flex-col gap-1 rounded-[16px] px-4 py-3', side.from ? 'bg-mist' : 'bg-vellum ring-1 ring-inset ring-line')}>
              <dt className="text-[14px] font-semibold text-ink-muted">{side.from ? `From ${side.name}` : `To ${side.name}`}</dt>
              <dd className="text-[20px] font-semibold tabular-nums text-ink">{balanceUsd(balancesLoaded, side.value)}</dd>
            </div>
          ))}
        </dl>
        <Field label="Amount" htmlFor={amountId}>
          <div className="flex gap-2">
            <AmountInput id={amountId} value={transferAmount} onChange={setTransferAmount} unit="USDC" placeholder="0.00" className="min-w-0 flex-1" />
            {/* MAX of a balance that was not read would be MAX of the placeholder zero. */}
            <Button variant="quiet" onClick={fillMax} disabled={!balancesLoaded} className="h-14">
              Max
            </Button>
          </div>
        </Field>
        {valid && !transferSuccess && (
          <p className="text-[16px] leading-relaxed text-ink-2">
            Moves <span className="font-semibold tabular-nums text-ink">{usd(amount)}</span> from {toPerp ? 'Spot to Perps' : 'Perps to Spot'}.
            {toPerp ? ' The bot trades from Perps.' : ' Only margin that no position is using can move.'}
          </p>
        )}
        {transferError && <Notice tone="error">{transferError}</Notice>}
        {transferSuccess && <Notice tone="ok">{transferSuccess}</Notice>}
      </div>
    </Sheet>
  );
}
