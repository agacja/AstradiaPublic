import { useState, useEffect, useRef } from 'react';
import { getAuthToken } from '../utils/api';
import { loadBotSizing, saveBotSizing } from '../utils/bot-sizing-api';
import { cn, ReadMore, Skeleton } from '../redesign/ui';
import { PickerMenu, type PickerOption } from './bot/ui';

const FIXED_SHARES = [0.05, 0.1, 0.15, 0.25, 0.35, 0.5];
const SIZE_OPTIONS: PickerOption<string>[] = [
  { value: 'auto', label: 'Auto', description: 'The engine sizes by conviction' },
  ...FIXED_SHARES.map((v) => ({ value: String(v), label: `${Math.round(v * 100)}% of budget`, description: 'Fixed margin' })),
];

// Fixed margin as a share of the shared bot budget; Auto uses engine sizing.
export function PositionSizeSelect({ coin, tone = 'light' }: { coin: string; tone?: 'light' | 'night' }) {
  const [alloc, setAlloc] = useState<number | null>(null);
  const [busy, setBusy] = useState(true);
  // Whether the saved size has been read once. Until then the picker is a
  // placeholder, never "Auto" by default.
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    let active = true;
    setBusy(true);
    setError('');
    const t = getAuthToken();
    if (!t) { setBusy(false); setError('Sign in to load position sizing.'); return; }
    loadBotSizing(t)
      .then(s => { if (active) { setAlloc(s.perCoin?.[coin] ?? s.default ?? null); setLoaded(true); } })
      .catch(e => { if (active) setError(e instanceof Error ? e.message : 'Could not load position sizing'); })
      .finally(() => { if (active) setBusy(false); });
    return () => { active = false; };
  }, [coin]);
  const save = async (v: number | null) => {
    const t = getAuthToken();
    if (!t) { setError('Sign in to save position sizing.'); return; }
    setBusy(true);
    setError('');
    try {
      const s = await saveBotSizing(t, { coin, scale: v });
      setAlloc(s.perCoin?.[coin] ?? s.default ?? null);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Could not save position sizing');
    } finally { setBusy(false); }
  };
  const night = tone === 'night';
  // The first read is still on its way: a placeholder, never "Auto" by default.
  const reading = busy && !loaded;
  return (
    <div onClick={e => e.stopPropagation()} className="flex w-full min-w-0 flex-col gap-1.5">
      <span aria-hidden="true" className={cn('text-[14px] font-semibold', night ? 'text-night-muted' : 'text-ink-muted')}>Position size</span>
      {reading ? (
        <Skeleton tone={tone} className="h-11 w-full rounded-[12px]" />
      ) : (
        <PickerMenu
          value={alloc == null ? 'auto' : String(alloc)}
          options={SIZE_OPTIONS}
          onChange={v => save(v === 'auto' ? null : parseFloat(v))}
          label={`${coin} position size`}
          disabled={busy || !loaded}
          tone={tone}
          footer="Auto lets the engine size each entry. A share is fixed margin at that share of the bot budget, subject to available margin and exchange minimums. Changes apply on the bot's next check; the engine still decides direction and timing."
        />
      )}
      {(error || (busy && loaded)) && (
        <span role={error ? 'alert' : 'status'} className={cn('text-[14px] leading-snug', error ? (night ? 'text-rose-bright' : 'text-rose-ink') : night ? 'text-night-muted' : 'text-ink-muted')}>
          {error || 'Saving…'}
        </span>
      )}
    </div>
  );
}

// Global bot budget: total share of the account balance the bot may hold as
// margin across ALL positions combined. Every per-coin size is a share OF
// THIS budget; the trader enforces the sum against Hyperliquid's real
// margin-in-use.
export function BotBudgetSlider({ balance, onBudgetChange }: {
  /** The Perps balance, when known, so the share can be shown in dollars too. */
  balance?: number | null;
  /** Hears the saved budget, in percent (the setup summary shows it). */
  onBudgetChange?: (percent: number) => void;
} = {}) {
  const [budget, setBudget] = useState(100);
  const [saved, setSaved] = useState(true);
  const [busy, setBusy] = useState(true);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState('');
  const saving = useRef(false);
  const heard = useRef(onBudgetChange);
  useEffect(() => { heard.current = onBudgetChange; });
  useEffect(() => {
    let active = true;
    const t = getAuthToken();
    if (!t) { setBusy(false); setError('Sign in to load bot budget.'); return; }
    loadBotSizing(t)
      .then(s => {
        if (!active) return;
        const pct = Math.round((s.budget ?? 1) * 100);
        setBudget(pct);
        setLoaded(true);
        heard.current?.(pct);
      })
      .catch(e => { if (active) setError(e instanceof Error ? e.message : 'Could not load bot budget'); })
      .finally(() => { if (active) setBusy(false); });
    return () => { active = false; };
  }, []);
  const save = async (pct: number) => {
    // A release can arrive as more than one event (pointer, then key): one save at a time.
    if (busy || saved || saving.current) return;
    const t = getAuthToken();
    if (!t) { setError('Sign in to save bot budget.'); return; }
    saving.current = true;
    setBusy(true);
    setError('');
    try {
      const s = await saveBotSizing(t, { budget: pct / 100 });
      const confirmed = Math.round((s.budget ?? 1) * 100);
      setBudget(confirmed);
      setSaved(true);
      heard.current?.(confirmed);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Could not save bot budget');
    } finally {
      saving.current = false;
      setBusy(false);
    }
  };

  const share = (budget - 10) / 90;
  const dollars = typeof balance === 'number' && Number.isFinite(balance) && balance > 0 ? (balance * budget) / 100 : null;
  return (
    <div className="flex w-full min-w-0 flex-col gap-5">
      {!loaded && busy ? (
        <div aria-hidden="true" className="flex flex-col gap-4">
          <Skeleton className="h-11 w-28" />
          <Skeleton className="h-3 w-full rounded-full" />
        </div>
      ) : (
        <>
          <div className="flex flex-wrap items-end justify-between gap-x-6 gap-y-2">
            <p className="flex items-baseline gap-2.5">
              <span className="font-display text-[46px] leading-none tabular-nums text-ink">{budget}%</span>
              <span className="text-[16px] text-ink-2">of your balance</span>
            </p>
            <p role="status" aria-live="polite" className={cn('text-[14px] font-semibold', saved && !busy ? 'text-ink-muted' : 'text-violet-ink')}>
              {busy ? 'Saving…' : saved ? (dollars !== null ? `About $${Math.round(dollars).toLocaleString('en-US')} today` : 'Saved') : 'Not saved yet'}
            </p>
          </div>
          <div className="relative h-11">
            <span aria-hidden="true" className="absolute inset-x-0 top-[18px] block h-2 overflow-hidden rounded-full bg-mist">
              <span className="block h-full rounded-full bg-violet" style={{ width: `calc(${share} * (100% - 28px) + 14px)` }} />
            </span>
            <input
              type="range" min={10} max={100} step={5} value={budget}
              aria-label="Bot budget, share of your balance"
              aria-valuetext={`${budget}% of your balance`}
              disabled={busy}
              onChange={e => { setBudget(parseInt(e.target.value)); setSaved(false); }}
              onPointerUp={() => save(budget)} onTouchEnd={() => save(budget)}
              onKeyUp={() => save(budget)}
              onBlur={() => save(budget)}
              className="absolute inset-0 h-full w-full cursor-pointer appearance-none bg-transparent disabled:cursor-not-allowed [&::-moz-range-thumb]:size-7 [&::-moz-range-thumb]:rounded-full [&::-moz-range-thumb]:border-[3px] [&::-moz-range-thumb]:border-violet [&::-moz-range-thumb]:bg-vellum [&::-moz-range-track]:bg-transparent [&::-webkit-slider-thumb]:size-7 [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:border-[3px] [&::-webkit-slider-thumb]:border-violet [&::-webkit-slider-thumb]:bg-vellum [&::-webkit-slider-thumb]:shadow-[0_1px_2px_rgb(31_26_61_/_0.25)]"
            />
          </div>
          <div aria-hidden="true" className="-mt-3 flex justify-between text-[13px] tabular-nums text-ink-muted">
            <span>10%</span>
            <span>100%</span>
          </div>
        </>
      )}
      {error && <p role="alert" className="text-[14px] font-medium text-rose-ink">{error}</p>}
      <ReadMore label="What the budget covers">
        <p className="max-w-[60ch] text-[15px] leading-relaxed text-ink-2">
          The most the bot may use across all positions combined. Each coin's position size is a share of this budget, so together they can never exceed it. At 100% with Auto sizing, the bot sizes entries from the margin that is free, within this shared budget.
        </p>
      </ReadMore>
    </div>
  );
}
