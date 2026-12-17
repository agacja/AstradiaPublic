import { Button, Icon, IconButton, Label, Panel } from '../../redesign/ui';
import { shortAddress } from './format';
import { Callout, CopyButton, TransferIcon } from './ui';
import { balanceUsd } from '../../utils/balance-text';

const DEPOSIT_URL = 'https://app.hyperliquid.xyz/trade';

/** The member's money and the two addresses behind the bot. */
export function BotWallet({
  balances,
  balancesLoaded,
  refreshing,
  onRefresh,
  masterWalletAddress,
  apiWalletAddress,
  onMove,
}: {
  balances: { perpBalance: number; spotBalance: number };
  balancesLoaded: boolean;
  refreshing: boolean;
  onRefresh: () => void;
  masterWalletAddress?: string | null;
  apiWalletAddress?: string | null;
  onMove: (direction: 'toPerp' | 'toSpot') => void;
}) {
  const fundsOnSpot = balancesLoaded && balances.perpBalance < 10 && balances.spotBalance > 1;
  return (
    <Panel className="flex flex-col gap-8">
      <div className="flex flex-col gap-7 sm:flex-row sm:items-end sm:justify-between">
        <dl className="grid grid-cols-2 gap-x-10 gap-y-2 sm:flex sm:gap-14">
          {[
            { label: 'Perps', value: balances.perpBalance },
            { label: 'Spot', value: balances.spotBalance },
          ].map((b) => (
            <div key={b.label} className="flex flex-col gap-1.5">
              <dt>
                <Label tone="muted" className="text-[15px]">{b.label}</Label>
              </dt>
              <dd className="text-[30px] font-semibold leading-none tabular-nums text-ink md:text-[34px]">{balanceUsd(balancesLoaded, b.value)}</dd>
            </div>
          ))}
        </dl>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="quiet" onClick={() => onMove('toPerp')}>
            <TransferIcon />
            Move funds
          </Button>
          <a
            href={DEPOSIT_URL}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex min-h-11 items-center gap-2 rounded-[10px] px-2 text-[16px] font-semibold text-violet-ink transition-colors hover:text-violet-deep"
          >
            Deposit on Hyperliquid
            <Icon name="arrowUpRight" size={18} />
          </a>
          <IconButton icon="refresh" label="Read the balances again" onClick={onRefresh} disabled={refreshing} />
        </div>
      </div>

      {fundsOnSpot && (
        <Callout
          title="Your funds are on Spot"
          action={
            <Button onClick={() => onMove('toPerp')}>
              <TransferIcon size={16} />
              Move them to Perps
            </Button>
          }
        >
          The bot trades from Perps. Move them here, or move Spot to Perps on Hyperliquid. Once Perps is funded, the bot trades normally.
        </Callout>
      )}

      <dl className="grid gap-5 md:grid-cols-2 md:gap-10">
        <div className="flex min-w-0 flex-col gap-1.5">
          <dt className="text-[15px] font-semibold text-ink">Your wallet</dt>
          {masterWalletAddress ? (
            <dd className="flex min-w-0 items-center gap-1">
              <code className="truncate text-[15px] text-ink-2" title={masterWalletAddress}>{shortAddress(masterWalletAddress, 10, 8)}</code>
              <CopyButton text={masterWalletAddress} />
            </dd>
          ) : (
            <dd className="text-[15px] font-semibold text-rose-ink">Not set. The bot cannot trade until it is.</dd>
          )}
          <dd className="text-[14px] text-ink-muted">Holds the funds</dd>
        </div>
        {apiWalletAddress && (
          <div className="flex min-w-0 flex-col gap-1.5">
            <dt className="text-[15px] font-semibold text-ink">Agent wallet</dt>
            <dd className="flex min-w-0 items-center gap-1">
              <code className="truncate text-[15px] text-ink-2" title={apiWalletAddress}>{shortAddress(apiWalletAddress, 10, 8)}</code>
              <CopyButton text={apiWalletAddress} />
            </dd>
            <dd className="text-[14px] text-ink-muted">Signs the bot's trades. It can never withdraw.</dd>
          </div>
        )}
      </dl>
    </Panel>
  );
}

