import type { ReactNode } from 'react';
import type { CryptoSignal } from '../../hooks/useCryptoSignals';
import { botCanTrade, signalPolicyNote, type CoinHolding } from '../../utils/bot-signal';
import { signalStrength, signalStrengthText, SIGNAL_STRENGTH_HINT } from '../../utils/signal-strength';
import { Button, cn, Disclosure, IconButton, Meter, Skeleton, SkeletonText, StateLabel, Switch, tidy } from '../../redesign/ui';
import { PositionSizeSelect } from '../PositionSizeSelect';
import { SignalSource } from '../SignalSource';
import { callOf, COIN_NAMES, sizeTier } from './calls';
import { CoinMark, CoinSearch, goTo, Notice } from './ui';

export type CoinsStatus =
  | { kind: 'ready' }
  | { kind: 'loading' }
  | { kind: 'error'; message: ReactNode; retry: () => void }
  | { kind: 'noChart' };

/**
 * The coins the bot trades, then the ones the member watches. Each card says
 * today's call, holds the switch that lets the bot trade the coin and the
 * coin's position size; the scores and the signal's source sit under Details.
 */
export function BotCoins({
  status,
  signals,
  enabledCoins,
  pinnedCoins,
  onPin,
  onUnpin,
  onToggle,
  toggling,
  holdingOf,
  onRefresh,
  refreshing,
  wide = true,
  everyCoin = false,
}: {
  status: CoinsStatus;
  signals: CryptoSignal[];
  enabledCoins: Set<string>;
  pinnedCoins: string[];
  onPin: (coin: string) => void;
  onUnpin: (coin: string) => void;
  onToggle: (coin: string, enabled: boolean) => void;
  toggling: boolean;
  /** What the member holds in a coin, when the page knows it for sure. */
  holdingOf: (coin: string, enabled: boolean) => CoinHolding | undefined;
  onRefresh: () => void;
  refreshing: boolean;
  /** Three columns on wide screens (the dashboard); two inside the setup steps. */
  wide?: boolean;
  /** Every coin with a signal, not only the bot's and the watched ones (the setup step). */
  everyCoin?: boolean;
}) {
  // The bot's coins first, in the order the feed gives them, then the watched
  // ones. A coin the bot trades keeps its card (and its switch) even when the
  // feed has no signal for it, so it can always be switched off.
  const ordered: { coin: string; signal?: CryptoSignal }[] = [
    ...signals.filter((s) => enabledCoins.has(s.coin)).map((signal) => ({ coin: signal.coin, signal })),
    ...[...enabledCoins].filter((coin) => !signals.some((s) => s.coin === coin)).map((coin) => ({ coin })),
    ...signals.filter((s) => !enabledCoins.has(s.coin) && (everyCoin || pinnedCoins.includes(s.coin))).map((signal) => ({ coin: signal.coin, signal })),
  ];

  return (
    <div className="flex min-w-0 flex-col gap-6">
      <div className="flex items-center gap-3">
        <CoinSearch
          coins={signals.map((sig) => sig.coin)}
          onPick={onPin}
          label="Watch another coin"
          placeholder="Watch another coin"
          meta={(coin) => (enabledCoins.has(coin) ? 'Trading' : pinnedCoins.includes(coin) ? 'Watching' : 'Add')}
          className="min-w-0 flex-1 sm:w-[300px] sm:flex-none"
        />
        <IconButton icon="refresh" label="Read the signals again" onClick={onRefresh} disabled={refreshing} className="ml-auto shrink-0" />
      </div>

      {status.kind === 'loading' && (
        <div aria-hidden="true" className={cn('grid gap-4 sm:grid-cols-2', wide && 'lg:grid-cols-[repeat(auto-fit,minmax(15rem,1fr))]')}>
          {Array.from({ length: wide ? 3 : 2 }, (_, i) => (
            <div key={i} className="flex flex-col gap-4 rounded-[22px] border border-line bg-vellum p-5">
              <Skeleton className="h-7 w-20" />
              <SkeletonText lines={2} />
              <Skeleton className="h-11 w-full rounded-[12px]" />
            </div>
          ))}
        </div>
      )}

      {status.kind === 'error' && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <Notice tone="error">{status.message}</Notice>
          <Button variant="text" icon="refresh" onClick={status.retry}>
            Try again
          </Button>
        </div>
      )}

      {status.kind === 'noChart' && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <p className="text-[16px] text-ink-2">Enter your birth data in Your chart to see personalized signals.</p>
          <Button variant="text" iconEnd="arrowUpRight" onClick={() => goTo('/personal')}>
            Open your chart
          </Button>
        </div>
      )}

      {status.kind === 'ready' && ordered.length === 0 && (
        <p className="text-[16px] leading-relaxed text-ink-2">
          No coins here yet. Search for one to watch it, then switch it on to let the bot trade it.
        </p>
      )}

      {status.kind === 'ready' && ordered.length > 0 && (
        <>
          <ul className={cn('grid gap-4 sm:grid-cols-2', wide && 'lg:grid-cols-[repeat(auto-fit,minmax(15rem,1fr))]')}>
            {ordered.map(({ coin, signal }) => (
              <CoinCard
                key={coin}
                coin={coin}
                signal={signal}
                isEnabled={enabledCoins.has(coin)}
                isPinnedOnly={!enabledCoins.has(coin) && pinnedCoins.includes(coin)}
                onToggle={onToggle}
                onUnpin={onUnpin}
                toggling={toggling}
                holding={holdingOf(coin, enabledCoins.has(coin))}
              />
            ))}
          </ul>
          <p className="text-[15px] text-ink-muted">Switch a coin on to let the bot trade it. Search to watch any other coin.</p>
        </>
      )}
    </div>
  );
}

function CoinCard({
  coin,
  signal,
  isEnabled,
  isPinnedOnly,
  onToggle,
  onUnpin,
  toggling,
  holding,
}: {
  coin: string;
  /** Missing when the feed has no signal for a coin the bot trades. */
  signal?: CryptoSignal;
  isEnabled: boolean;
  isPinnedOnly: boolean;
  onToggle: (coin: string, enabled: boolean) => void;
  onUnpin: (coin: string) => void;
  toggling: boolean;
  holding?: CoinHolding;
}) {
  const live = signal?.source === 'bot';
  const call = callOf(signal?.action);
  // The strength is read off the direction the card shows. A signal without
  // scores shows no direction, and no strength.
  const scored = signal?.bullish !== undefined && signal?.bearish !== undefined;
  const strength = scored ? signalStrength(signal!.direction) : null;
  const note = signal ? signalPolicyNote(signal, holding) : 'No signal for this coin right now. The switch still turns the bot off for it.';
  const tier = signal ? sizeTier(signal.risk) : null;
  // The switch is always there: a WAIT day must never strand an enabled coin
  // that holds a live position.
  const cannotStart = !isEnabled && !botCanTrade(signal);

  return (
    <li className={cn('flex min-w-0 flex-col gap-5 rounded-[22px] border bg-vellum p-5', isEnabled ? 'border-violet/45' : 'border-line')}>
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between gap-3">
          <p className="flex min-w-0 items-center gap-3">
            <CoinMark symbol={coin} size={24} className="text-ink-2" />
            <span className="font-display text-[28px] leading-none text-ink">{coin}</span>
          </p>
          <Switch
            checked={isEnabled}
            onChange={(on) => onToggle(coin, on)}
            disabled={toggling || cannotStart}
            label={<span className="sr-only">Let the bot trade {coin}</span>}
            className="shrink-0 gap-0"
          />
        </div>
        <p className="truncate pl-9 text-[14px] text-ink-muted">
          {[COIN_NAMES[coin], isEnabled ? 'bot trading' : isPinnedOnly ? 'watching' : null].filter(Boolean).join(' · ').replace(/^./, (c) => c.toUpperCase())}
        </p>
      </div>

      <div className="flex flex-col gap-2">
        <StateLabel kind={call.mark} className="text-[17px]">
          {call.word}
          {call.detail && <span className="font-normal text-ink-muted">{` · ${call.detail}`}</span>}
        </StateLabel>
        {strength !== null && (
          <div className="flex items-center gap-3" title={SIGNAL_STRENGTH_HINT}>
            <Meter value={strength} tone={call.kind === 'short' ? 'rose' : call.kind === 'long' ? 'gold' : 'violet'} className="h-2 w-24" />
            <span className="sr-only">{signalStrengthText(signal!.direction)}</span>
            <span aria-hidden="true" className="text-[14px] tabular-nums text-ink-2">Strength {strength}</span>
          </div>
        )}
        {note && <p className="text-[14px] leading-snug text-ink-muted">{tidy(note)}</p>}
      </div>

      <PositionSizeSelect coin={coin} />

      <Disclosure title="Details" className="mt-auto">
        <div className="flex flex-col gap-3 pb-1">
          {scored && (
            <dl className="flex flex-wrap gap-x-5 gap-y-1 text-[14px] tabular-nums">
              <div className="flex gap-1.5">
                <dt className="text-ink-muted">Bullish</dt>
                <dd className="font-semibold text-gold-ink">+{Math.round(signal!.bullish!)}</dd>
              </div>
              <div className="flex gap-1.5">
                <dt className="text-ink-muted">Bearish</dt>
                <dd className="font-semibold text-rose-ink">−{Math.round(signal!.bearish!)}</dd>
              </div>
              <div className="flex gap-1.5">
                <dt className="text-ink-muted">Bias</dt>
                <dd className="font-semibold text-ink">{Math.round(signal!.direction)}</dd>
              </div>
            </dl>
          )}
          {tier && <p className="text-[14px] text-ink-muted">Size tier: {tier}</p>}
          {live && <p className="text-[14px] leading-snug text-ink-muted">A signal from your bot's strategy. Whether it trades still depends on your account and the exchange's limits.</p>}
          <SignalSource
            signal={signal}
            // Said only when both are known now: whether the bot is on, and
            // what is open. A stopped bot keeps nothing, and positions from
            // before a failed read are not stated as fact.
            holding={holding}
          />
          {isPinnedOnly && (
            <Button variant="text" icon="close" onClick={() => onUnpin(coin)} className="self-start">
              Stop watching {coin}
            </Button>
          )}
        </div>
      </Disclosure>
    </li>
  );
}
