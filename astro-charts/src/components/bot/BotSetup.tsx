import { useId, type ReactNode } from 'react';
import { AssetLogo, cn, Field, Icon, Mark, NightPanel, Stepper, TextInput, type StepDef } from '../../redesign/ui';
import { MagicianCard } from './BotHero';
import { shortAddress } from './format';
import { Callout } from './ui';

export interface SetupSummaryData {
  wallet: string | null;
  walletReady: boolean;
  strategy: string | null;
  budget: number | null;
  coins: string[];
  withChart: boolean | null;
}

/**
 * Setting up The Magician, one question at a time: a trading wallet, a
 * strategy, a budget, the coins, then a review. Choices save as they are made
 * (as they always have); nothing trades until the last step's Start.
 */
export function BotSetup({
  index,
  onBack,
  onContinue,
  busy,
  error,
  privy,
  wallet,
  strategy,
  budget,
  coins,
  summary,
}: {
  index: number;
  onBack: () => void;
  onContinue: () => void;
  busy: boolean;
  /** Why Continue was refused on this step, or why Start failed. */
  error: string | null;
  privy: boolean;
  wallet: ReactNode;
  strategy: ReactNode;
  budget: ReactNode;
  coins: ReactNode;
  summary: SetupSummaryData;
}) {
  const steps: StepDef[] = [
    {
      id: 'wallet',
      title: 'Connect a trading wallet',
      description: privy ? undefined : 'The bot trades from your Hyperliquid account through an agent wallet.',
      content: wallet,
    },
    { id: 'strategy', title: 'Choose how it decides', content: strategy },
    { id: 'budget', title: 'Set its budget', content: budget },
    { id: 'coins', title: 'Pick the coins it trades', content: coins },
    {
      id: 'review',
      title: 'Review and start',
      description: 'You can stop the bot at any time. Stopping it keeps open positions open.',
      content: (
        <div className="flex flex-col gap-4">
          {/* Wide screens show the same summary beside the steps. */}
          <div className="lg:hidden">
            <SetupSummary data={summary} tone="light" />
          </div>
          {summary.coins.length === 0 && (
            <Callout title="No coins are switched on">The bot starts, but it trades nothing until you switch a coin on.</Callout>
          )}
        </div>
      ),
    },
  ];
  return (
    <Stepper
      steps={steps.map((step, i) => (i === index && error ? { ...step, error } : step))}
      index={index}
      onBack={onBack}
      onContinue={onContinue}
      finishLabel="Start the bot"
      busy={busy}
      busyLabel="Starting…"
      aside={
        <NightPanel className="sticky top-24 hidden p-7 md:p-7 lg:block">
          <div className="flex flex-col gap-7">
            <MagicianCard className="w-[148px]" />
            <SetupSummary data={summary} tone="night" />
          </div>
        </NightPanel>
      }
    />
  );
}

/** The wallet step for members on Alchemy: a deposit, the wallet, the agent key. */
export function AgentKeyFields({
  masterWallet,
  onMasterWallet,
  apiKey,
  onApiKey,
  invalid,
}: {
  masterWallet: string;
  onMasterWallet: (value: string) => void;
  apiKey: string;
  onApiKey: (value: string) => void;
  invalid: boolean;
}) {
  const walletId = useId();
  const keyId = useId();
  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 rounded-[16px] bg-mist px-4 py-3">
        <p className="text-[16px] text-ink-2">First, deposit USDC to Hyperliquid.</p>
        <a
          href="https://app.hyperliquid.xyz/trade"
          target="_blank"
          rel="noopener noreferrer"
          className="inline-flex min-h-11 items-center gap-1.5 text-[16px] font-semibold text-violet-ink hover:text-violet-deep"
        >
          Open Hyperliquid
          <Icon name="arrowUpRight" size={18} />
        </a>
      </div>
      <Field label="Your wallet address" hint="The wallet you deposited with. It holds the funds." htmlFor={walletId}>
        <TextInput
          id={walletId}
          data-autofocus
          value={masterWallet}
          onChange={(event) => onMasterWallet(event.target.value.trim())}
          placeholder="0x…"
          autoComplete="off"
          spellCheck={false}
          aria-invalid={invalid || undefined}
          className="font-mono text-[15px]"
        />
      </Field>
      <Field label="Agent wallet private key" hint="Agent wallets can trade but never withdraw." htmlFor={keyId}>
        <TextInput
          id={keyId}
          type="password"
          value={apiKey}
          onChange={(event) => onApiKey(event.target.value.trim())}
          placeholder="0x…"
          autoComplete="off"
          spellCheck={false}
          aria-invalid={invalid || undefined}
          className="font-mono text-[15px]"
        />
      </Field>
    </div>
  );
}

/** What has been chosen so far: beside the steps, and again on the review step. */
export function SetupSummary({ data, tone }: { data: SetupSummaryData; tone: 'light' | 'night' }) {
  const night = tone === 'night';
  const rows: { label: string; value: ReactNode; done: boolean }[] = [
    { label: 'Trading wallet', value: data.walletReady ? (data.wallet ? shortAddress(data.wallet) : 'Ready') : 'Not connected yet', done: data.walletReady },
    { label: 'Strategy', value: data.strategy ?? 'Not chosen yet', done: !!data.strategy },
    { label: 'Budget', value: data.budget !== null ? `${data.budget}% of your balance` : 'Not set yet', done: data.budget !== null },
    {
      label: 'Coins',
      value: data.coins.length ? (
        <span className="flex flex-wrap gap-x-3 gap-y-1">
          {data.coins.map((coin) => (
            <span key={coin} className="inline-flex items-center gap-1.5">
              <AssetLogo symbol={coin} size={16} className={night ? 'text-night-ink-2' : 'text-ink-2'} />
              {coin}
            </span>
          ))}
        </span>
      ) : 'None yet',
      done: data.coins.length > 0,
    },
    {
      label: 'Your chart',
      value: data.withChart === null ? 'Not known yet' : data.withChart ? 'Counts 30%' : 'Not counted',
      done: data.withChart !== null,
    },
  ];
  return (
    <div className="flex flex-col gap-5">
      {night && <p className="font-display text-[28px] leading-tight text-night-ink">Your Magician</p>}
      <dl className={cn('flex flex-col', night ? 'gap-4' : 'gap-4 rounded-[20px] bg-mist p-5 md:p-6')}>
        {rows.map((row) => (
          <div key={row.label} className="flex items-start gap-3">
            <Mark kind={row.done ? 'flow' : 'rest'} tone={tone} className="mt-[7px]" />
            <div className="flex min-w-0 flex-col">
              <dt className={cn('text-[14px]', night ? 'text-night-muted' : 'text-ink-muted')}>{row.label}</dt>
              <dd className={cn('break-words text-[16px] font-semibold', night ? 'text-night-ink' : 'text-ink')}>{row.value}</dd>
            </div>
          </div>
        ))}
      </dl>
    </div>
  );
}
