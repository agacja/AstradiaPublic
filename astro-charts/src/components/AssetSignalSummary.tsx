import type { CryptoSignal } from '../hooks/useCryptoSignals';
import { SignalSource } from './SignalSource';
import { signalStrengthText, SIGNAL_STRENGTH_HINT } from '../utils/signal-strength';
import { Mark, Skeleton, SkeletonText } from '../redesign/ui';

export function AssetSignalSummary({ signal, loading, error }: { signal?: CryptoSignal; loading?: boolean; error?: string | null }) {
  if (!signal && loading) {
    return (
      <div role="status" aria-label="Loading the bot's signal" className="flex flex-col gap-3">
        <Skeleton className="h-7 w-32" />
        <SkeletonText lines={2} />
      </div>
    );
  }
  // The strength is read off the direction shown below. A signal without
  // scores shows no direction, and no strength.
  const scored = signal?.bullish !== undefined && signal.bearish !== undefined;
  const strength = scored ? signalStrengthText(signal!.direction) : null;
  return (
    <div className="flex flex-col gap-3">
      <p className="font-display text-[28px] leading-tight text-ink">{signal?.action ?? 'Signal unavailable'}</p>
      {scored && (
        <dl className="flex flex-wrap gap-x-6 gap-y-2 text-[15px] tabular-nums">
          <div className="flex items-center gap-2">
            <Mark kind="up" />
            <dt className="text-ink-muted">Bullish</dt>
            <dd className="font-semibold text-gold-ink">+{Math.round(signal!.bullish!)}</dd>
          </div>
          <div className="flex items-center gap-2">
            <Mark kind="down" />
            <dt className="text-ink-muted">Bearish</dt>
            <dd className="font-semibold text-rose-ink">−{Math.round(signal!.bearish!)}</dd>
          </div>
          <div className="flex items-center gap-2">
            <dt className="text-ink-muted">Bias</dt>
            <dd className="font-semibold text-ink">{Math.round(signal!.direction)}</dd>
          </div>
          {signal?.volatility !== undefined && (
            <div className="flex items-center gap-2">
              <dt className="text-ink-muted">Volatility</dt>
              <dd className="font-semibold text-ink">{Math.round(signal.volatility)}</dd>
            </div>
          )}
        </dl>
      )}
      {signal && !signal.blocked && (
        <p className="text-[15px] leading-relaxed text-ink-2">
          {strength && <span title={SIGNAL_STRENGTH_HINT}>{strength}. </span>}
          {signal.risk}
        </p>
      )}
      <SignalSource signal={signal} />
      {error && (
        <p role="alert" className="text-[14px] font-medium text-rose-ink">
          {error}
        </p>
      )}
    </div>
  );
}
