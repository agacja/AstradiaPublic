import type { CryptoSignal } from '../../hooks/useCryptoSignals';
import type { CoinHolding } from '../../utils/bot-signal';
import type { BotStatusView } from '../../utils/bot-status-view';
import { signalStrength, signalStrengthText, SIGNAL_STRENGTH_HINT } from '../../utils/signal-strength';
import { Button, cn, Label, NightPanel, Skeleton, StateLabel } from '../../redesign/ui';
import { callOf, holdingWords } from './calls';
import { CoinMark, Lemniscate, NightMeter, Notice, type BotMood } from './ui';

export interface TodayCall {
  coin: string;
  signal?: CryptoSignal;
  holding?: CoinHolding;
}

export type CallsState =
  | { kind: 'ready'; calls: TodayCall[] }
  | { kind: 'loading' }
  | { kind: 'error'; message: string; retry: () => void }
  | { kind: 'empty' };

/** The Magician's own card, the bot's face on this screen. */
export function MagicianCard({ className, decorative }: { className?: string; decorative?: boolean }) {
  return (
    <img
      src="/logo.jpg"
      alt={decorative ? '' : 'The Magician, a tarot card'}
      width={864}
      height={1200}
      draggable={false}
      className={cn('block h-auto rounded-[12px] select-none', className)}
    />
  );
}

function moodOf(bot: BotStatusView): BotMood {
  if (!bot.known) return bot.action === 'retry' ? 'failed' : 'checking';
  return bot.running ? 'running' : bot.onHold ? 'hold' : bot.on ? 'on' : 'off';
}


/**
 * The top of The Magician: the bot's state as the card and its lemniscate,
 * the one action that changes it, and today's call for every coin it trades.
 */
export function BotHero({
  bot,
  busy,
  onToggle,
  actionDone,
  error,
  calls,
  onClearPause,
  onChooseCoins,
}: {
  bot: BotStatusView;
  busy: boolean;
  onToggle: () => void;
  actionDone: string | null;
  error: string | null;
  calls: CallsState;
  onClearPause: () => void;
  onChooseCoins: () => void;
}) {
  const mood = moodOf(bot);
  const action = bot.action;
  const buttonLabel = busy
    ? action === 'stop' ? 'Stopping…' : action === 'start' ? 'Starting…' : 'Checking…'
    : action === 'retry' ? 'Try again' : action === 'stop' ? 'Stop the bot' : 'Start the bot';

  return (
    <NightPanel className="p-5 sm:p-7 md:p-10">
      <div className="grid gap-x-10 gap-y-9 md:grid-cols-[minmax(0,164px)_minmax(0,1fr)] lg:grid-cols-[minmax(0,188px)_minmax(0,1fr)]">
        <MagicianCard className="hidden w-full self-start md:block" />

        <div className="flex min-w-0 flex-col gap-10">
          {/* The bot's state and the one thing to do about it */}
          <div className="flex flex-col gap-6 lg:flex-row lg:items-start lg:justify-between lg:gap-10">
            <div className="flex min-w-0 flex-col gap-3">
              <div className="flex items-center gap-4">
                <MagicianCard decorative className="w-[54px] shrink-0 rounded-[7px] md:hidden" />
                <div className="flex min-w-0 items-center gap-3.5">
                  <Lemniscate mood={mood} className="h-7 w-14 md:h-8 md:w-16" />
                  {mood === 'checking' ? (
                    <Skeleton tone="night" className="h-9 w-40 md:h-11" />
                  ) : (
                    <h2 className="font-display text-[34px] leading-none text-night-ink md:text-[44px]">
                      {/* The words are the status view's own; the screen words none of it itself. */}
                      {bot.headline}
                    </h2>
                  )}
                </div>
              </div>
              {mood === 'checking' ? (
                <span className="sr-only" role="status">{bot.description}</span>
              ) : (
                <p role={action === 'retry' ? 'alert' : bot.onHold ? 'status' : undefined} className="max-w-[56ch] text-[16px] leading-relaxed text-night-ink-2 md:text-[17px]">
                  {bot.description}
                </p>
              )}
              {actionDone && <Notice tone="ok" night>{actionDone}</Notice>}
              {error && <Notice tone="error" night>{error}</Notice>}
              {bot.running && (
                <Button variant="textNight" onClick={onClearPause} className="self-start">
                  Clear a daily-loss pause
                </Button>
              )}
            </div>
            {action !== 'wait' && action !== 'setup' && (
              <Button
                variant="night"
                size="lg"
                icon={action === 'retry' ? 'refresh' : action === 'stop' ? 'pause' : 'play'}
                onClick={onToggle}
                disabled={busy}
                className="w-full shrink-0 sm:w-auto sm:self-start"
              >
                {buttonLabel}
              </Button>
            )}
          </div>

          <TodaysCall calls={calls} onChooseCoins={onChooseCoins} />
        </div>
      </div>
    </NightPanel>
  );
}

function TodaysCall({ calls, onChooseCoins }: { calls: CallsState; onChooseCoins: () => void }) {
  const decided =
    calls.kind === 'ready'
      ? Math.max(0, ...calls.calls.map((c) => c.signal?.decisionAt || c.signal?.timestamp || 0))
      : 0;
  return (
    <section aria-label="Today's call" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
        <Label tone="night" className="text-[15px] text-night-ink-2">Today's call</Label>
        {decided > 0 && (
          <span className="text-[14px] tabular-nums text-night-muted">
            As of {new Date(decided).toISOString().slice(11, 16)} UTC
          </span>
        )}
      </div>

      {calls.kind === 'loading' && (
        <div aria-hidden="true" className="grid grid-cols-2 gap-x-8 gap-y-8 sm:grid-cols-4">
          {Array.from({ length: 4 }, (_, i) => (
            <div key={i} className="flex flex-col gap-2.5">
              <Skeleton tone="night" className="h-6 w-16" />
              <Skeleton tone="night" className="h-4 w-20" />
              <Skeleton tone="night" className="h-1.5 w-24 rounded-full" />
              <Skeleton tone="night" className="h-3.5 w-28" />
            </div>
          ))}
        </div>
      )}

      {calls.kind === 'error' && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <Notice tone="error" night>{calls.message}</Notice>
          <Button variant="textNight" icon="refresh" onClick={calls.retry}>
            Try again
          </Button>
        </div>
      )}

      {calls.kind === 'empty' && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <p className="text-[16px] text-night-ink-2">The bot trades no coins yet.</p>
          <Button variant="textNight" onClick={onChooseCoins}>
            Choose coins
          </Button>
        </div>
      )}

      {calls.kind === 'ready' && (() => {
        const rows = calls.calls.map(({ coin, signal, holding }) => {
          const scored = signal?.bullish !== undefined && signal?.bearish !== undefined;
          return {
            coin,
            call: callOf(signal?.action),
            strength: scored ? signalStrength(signal!.direction) : null,
            // The words are the shared ones, from signalStrengthText.
            strengthText: scored ? signalStrengthText(signal!.direction) : null,
            held: holdingWords(holding),
          };
        });
        // A row keeps its slot in every column when any coin uses it, so the
        // columns line up; a row no coin uses takes no room at all.
        const slots = {
          detail: rows.some((r) => r.call.detail),
          strength: rows.some((r) => r.strength !== null),
          held: rows.some((r) => r.held),
        };
        return (
          <ul className="grid grid-cols-2 gap-x-6 gap-y-9 md:grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] md:gap-x-8">
            {rows.map(({ coin, call, strength, strengthText, held }) => (
              <li key={coin} className="flex min-w-0 flex-col gap-2">
                <p className="flex items-center gap-2.5">
                  <CoinMark symbol={coin} size={22} className="text-night-ink-2" />
                  <span className="font-display text-[27px] leading-none text-night-ink">{coin}</span>
                </p>
                <StateLabel kind={call.mark} tone="night" className="text-[16px]">{call.word}</StateLabel>
                {slots.detail && <p className="min-h-[1.3rem] text-[14px] leading-snug text-night-muted">{call.detail ?? ''}</p>}
                {slots.strength && (
                  <div className="flex min-h-[2.15rem] max-w-[10rem] flex-col justify-end gap-1.5" title={strength !== null ? SIGNAL_STRENGTH_HINT : undefined}>
                    {strength !== null && (
                      <>
                        <p className="flex items-baseline justify-between text-[14px]">
                          <span className="sr-only">{strengthText}</span>
                          <span aria-hidden="true" className="text-night-muted">Strength</span>
                          <span aria-hidden="true" className="tabular-nums text-night-ink-2">{strength}</span>
                        </p>
                        <NightMeter value={strength} tone={call.kind === 'short' ? 'rose' : call.kind === 'long' ? 'gold' : 'muted'} />
                      </>
                    )}
                  </div>
                )}
                {slots.held && <p className="min-h-[1.3rem] text-[14px] leading-snug text-night-muted">{held ?? ''}</p>}
              </li>
            ))}
          </ul>
        );
      })()}
    </section>
  );
}
