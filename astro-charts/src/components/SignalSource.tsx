import type { CryptoSignal } from '../hooks/useCryptoSignals';
import { backgroundLine, signalPolicyNote, strategyLabel, type CoinHolding } from '../utils/bot-signal';
import { cn, tidy } from '../redesign/ui';

/** `holding` comes from a page that has read the member's positions. With it,
 * a WAIT day of a daily strategy says what the bot holds in the coin. */
export function SignalSource({ signal, holding, tone = 'light' }: { signal?: Omit<CryptoSignal, 'coin'>; holding?: CoinHolding; tone?: 'light' | 'night' }) {
  const muted = tone === 'light' ? 'text-ink-muted' : 'text-night-muted';
  if (!signal) return <p className={cn('text-[14px]', muted)}>Signal unavailable</p>;
  if (!signal.source) return <p className={cn('text-[14px]', muted)}>Astrology preview. Sign in for your bot's strategy.</p>;
  const note = signalPolicyNote(signal, holding);
  const background = backgroundLine(signal);
  const at = signal.decisionAt || signal.timestamp;
  return (
    <div className={cn('flex flex-col gap-0.5 text-[14px] leading-relaxed', muted)}>
      <p>
        {strategyLabel(signal.strategy)} · {signal.source === 'bot' ? 'Your bot’s signal' : signal.source === 'outlook' ? 'A signal your bot does not trade' : 'Waiting for the bot’s signal'}
      </p>
      {!!at && (
        <p className="tabular-nums">
          {signal.decisionAt ? 'Decided' : 'Calculated'} {new Date(at).toISOString().replace('T', ' ').slice(0, 16)} UTC
        </p>
      )}
      {background && <p>{tidy(background)}</p>}
      {note && <p>{tidy(note)}</p>}
    </div>
  );
}
