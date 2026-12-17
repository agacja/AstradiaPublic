/* eslint-disable react-refresh/only-export-components -- the trading screens' small kit: components and two helpers that belong with them. */
import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type InputHTMLAttributes, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { AssetLogo, cn, gsap, hasAssetLogo, Icon, IconButton, inputClass, reducedMotion } from '../../redesign/ui';
import { amountText } from './format';

/*
 * The small kit shared by The Magician and Trade. Pieces the toolkit does not
 * have yet (an anchored menu, a combobox, an amount box, a night meter) live
 * here until it does. See REDESIGN.md for the rules they follow.
 */

/* ── Navigation ──────────────────────────────────────────────────────────── */

/** Opens another screen of the app without reloading the page.
 * TODO(redesign): App owns navigation; it should hand screens a navigate callback. */
export function goTo(path: string) {
  window.history.pushState({}, '', path);
  window.dispatchEvent(new PopStateEvent('popstate'));
  window.scrollTo({ top: 0 });
}

export function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState(() => typeof window !== 'undefined' && window.matchMedia(query).matches);
  useEffect(() => {
    const media = window.matchMedia(query);
    const update = () => setMatches(media.matches);
    update();
    media.addEventListener('change', update);
    return () => media.removeEventListener('change', update);
  }, [query]);
  return matches;
}

/* ── Asset marks ─────────────────────────────────────────────────────────── */

/** An asset's real mark in the text colour, or an empty slot of the same size
 * (gold, oil and unknown coins have none), so tickers line up in a list. */
export function CoinMark({ symbol, size, className }: { symbol: string; size: number; className?: string }) {
  return hasAssetLogo(symbol) ? (
    <AssetLogo symbol={symbol} size={size} className={className} />
  ) : (
    <span aria-hidden="true" className="inline-block shrink-0" style={{ width: size, height: size }} />
  );
}

/* ── Popover ─────────────────────────────────────────────────────────────── */

interface Place {
  top?: number;
  bottom?: number;
  left: number;
  width: number;
  maxHeight: number;
}

/**
 * A panel anchored under (or, near the foot of the screen, over) an element.
 * It is rendered at the top of the page, so a card's rounded clip never cuts
 * it. A press outside or Escape closes it; Escape does not reach a sheet behind.
 */
export function Popover({
  anchor,
  open,
  onClose,
  children,
  width,
  align = 'start',
  className,
}: {
  anchor: RefObject<HTMLElement | null>;
  open: boolean;
  onClose: () => void;
  children: ReactNode;
  /** At least the anchor's width. */
  width?: number;
  align?: 'start' | 'end';
  className?: string;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<Place | null>(null);
  // The latest onClose, read by the listeners below without re-adding them.
  const closeRef = useRef(onClose);
  useLayoutEffect(() => {
    closeRef.current = onClose;
  });

  useLayoutEffect(() => {
    // Closed, nothing is drawn. Reopened, the place is measured again before
    // the browser paints, so an old place is never seen.
    if (!open) return;
    const measure = () => {
      const el = anchor.current;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const w = Math.min(Math.max(width ?? 0, r.width), vw - 24);
      const below = vh - r.bottom - 16;
      const above = r.top - 16;
      const up = below < 240 && above > below;
      const maxHeight = Math.max(140, Math.min(400, (up ? above : below) - 8));
      const left = Math.min(Math.max(12, align === 'end' ? r.right - w : r.left), vw - w - 12);
      setPlace(up ? { bottom: vh - r.top + 8, left, width: w, maxHeight } : { top: r.bottom + 8, left, width: w, maxHeight });
    };
    measure();
    window.addEventListener('resize', measure);
    window.addEventListener('scroll', measure, true);
    return () => {
      window.removeEventListener('resize', measure);
      window.removeEventListener('scroll', measure, true);
    };
  }, [open, anchor, width, align]);

  useEffect(() => {
    if (!open) return;
    if (panel.current && !reducedMotion()) gsap.fromTo(panel.current, { y: 6 }, { y: 0, duration: 0.24, ease: 'power2.out', clearProps: 'transform' });
    const onDown = (event: PointerEvent) => {
      const target = event.target as Node;
      if (panel.current?.contains(target) || anchor.current?.contains(target)) return;
      closeRef.current();
    };
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.stopPropagation();
      closeRef.current();
    };
    document.addEventListener('pointerdown', onDown);
    window.addEventListener('keydown', onKey, true);
    return () => {
      document.removeEventListener('pointerdown', onDown);
      window.removeEventListener('keydown', onKey, true);
    };
  }, [open, anchor]);

  if (!open) return null;
  return createPortal(
    <div className="rd-app">
      <div
        ref={panel}
        style={{
          position: 'fixed',
          top: place?.top,
          bottom: place?.bottom,
          left: place?.left ?? 0,
          width: place?.width,
          maxHeight: place?.maxHeight,
          visibility: place ? 'visible' : 'hidden',
        }}
        className={cn('rd-scroll z-[90] overflow-y-auto rounded-[18px] border border-line bg-vellum p-1.5 shadow-pop', className)}
      >
        {children}
      </div>
    </div>,
    document.body,
  );
}

/* ── PickerMenu: a single choice from a short list, in place of a <select> ── */

export interface PickerOption<T extends string> {
  value: T;
  label: string;
  description?: ReactNode;
}

export function PickerMenu<T extends string>({
  value,
  options,
  onChange,
  label,
  disabled,
  tone = 'light',
  footer,
  className,
  width = 300,
}: {
  value: T;
  options: PickerOption<T>[];
  onChange: (value: T) => void;
  /** Accessible name ("BTC position size"). */
  label: string;
  disabled?: boolean;
  tone?: 'light' | 'night';
  /** A line under the options (what the choice means). */
  footer?: ReactNode;
  className?: string;
  width?: number;
}) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const id = useId();
  const current = options.find((option) => option.value === value);

  const show = () => {
    setActive(Math.max(0, options.findIndex((option) => option.value === value)));
    setOpen(true);
  };
  useEffect(() => {
    if (open) requestAnimationFrame(() => list.current?.focus({ preventScroll: true }));
  }, [open]);
  const choose = (next: T) => {
    setOpen(false);
    button.current?.focus();
    if (next !== value) onChange(next);
  };
  const onKey = (event: KeyboardEvent) => {
    const last = options.length - 1;
    if (event.key === 'ArrowDown') setActive((i) => Math.min(last, i + 1));
    else if (event.key === 'ArrowUp') setActive((i) => Math.max(0, i - 1));
    else if (event.key === 'Home') setActive(0);
    else if (event.key === 'End') setActive(last);
    else if (event.key === 'Enter' || event.key === ' ') choose(options[active].value);
    else if (event.key === 'Tab') setOpen(false);
    else return;
    if (event.key !== 'Tab') event.preventDefault();
  };

  const night = tone === 'night';
  return (
    <>
      <button
        ref={button}
        type="button"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={`${label}: ${current?.label ?? 'not set'}`}
        disabled={disabled}
        onClick={() => (open ? setOpen(false) : show())}
        onKeyDown={(event) => {
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            show();
          }
        }}
        className={cn(
          'inline-flex h-11 w-full min-w-0 items-center justify-between gap-2 rounded-[12px] border px-3.5 text-left text-[15px] font-semibold transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-55',
          night
            ? 'border-night-line bg-night-2 text-night-ink hover:border-night-muted'
            : 'border-line-strong bg-vellum text-ink hover:border-[#c4b9ec]',
          className,
        )}
      >
        <span className="min-w-0 truncate">{current?.label ?? 'Not set'}</span>
        <Icon name="chevronDown" size={18} className={cn('rd-chev', night ? 'text-night-muted' : 'text-ink-muted')} />
      </button>
      <Popover anchor={button} open={open} onClose={() => setOpen(false)} width={width}>
        <ul
          ref={list}
          role="listbox"
          tabIndex={-1}
          aria-label={label}
          aria-activedescendant={`${id}-${active}`}
          onKeyDown={onKey}
          className="flex flex-col gap-0.5 outline-none"
        >
          {options.map((option, i) => {
            const on = option.value === value;
            return (
              <li
                key={option.value}
                id={`${id}-${i}`}
                role="option"
                aria-selected={on}
                onClick={() => choose(option.value)}
                onMouseEnter={() => setActive(i)}
                className={cn('flex min-h-11 cursor-pointer items-start gap-3 rounded-[12px] px-3 py-2.5', i === active && 'bg-mist')}
              >
                <span aria-hidden="true" className="mt-0.5 inline-flex size-5 shrink-0 items-center justify-center text-violet">
                  {on && <Icon name="check" size={18} />}
                </span>
                <span className="flex min-w-0 flex-col gap-0.5">
                  <span className="text-[15px] font-semibold text-ink">{option.label}</span>
                  {option.description && <span className="text-[14px] leading-snug text-ink-muted">{option.description}</span>}
                </span>
              </li>
            );
          })}
        </ul>
        {footer && <p className="px-3 pb-2.5 pt-2 text-[14px] leading-snug text-ink-muted">{footer}</p>}
      </Popover>
    </>
  );
}

/* ── CoinSearch: a combobox over a list of tickers ───────────────────────── */

export function CoinSearch({
  coins,
  onPick,
  label,
  placeholder,
  meta,
  showAll = false,
  className,
}: {
  coins: string[];
  onPick: (coin: string) => void;
  label: string;
  placeholder?: string;
  /** Something said beside each result (its price, "Trading"). */
  meta?: (coin: string) => ReactNode;
  /** List every coin when the box is opened, before anything is typed. */
  showAll?: boolean;
  className?: string;
}) {
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const wrap = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const id = useId();
  const q = query.trim().toLowerCase();

  const results = useMemo(() => {
    if (!q) return showAll ? coins : [];
    const rank = (coin: string) => (coin.toLowerCase() === q ? 0 : coin.toLowerCase().startsWith(q) ? 1 : 2);
    return coins.filter((coin) => coin.toLowerCase().includes(q)).sort((a, b) => rank(a) - rank(b)).slice(0, 30);
  }, [coins, q, showAll]);
  const shown = open && (q.length > 0 || showAll);

  const pick = (coin: string) => {
    onPick(coin);
    setQuery('');
    setOpen(false);
  };
  const onKey = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      setOpen(true);
      setActive((i) => Math.min(results.length - 1, i + 1));
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      setActive((i) => Math.max(0, i - 1));
    } else if (event.key === 'Enter') {
      // A search box never submits the form around it (the setup steps).
      event.preventDefault();
      if (shown && results[active]) pick(results[active]);
    } else if (event.key === 'Escape') {
      setQuery('');
    }
  };

  return (
    <div ref={wrap} className={cn('relative min-w-0', className)}>
      <span aria-hidden="true" className="pointer-events-none absolute inset-y-0 left-3.5 flex items-center text-ink-muted">
        <Icon name="search" size={18} />
      </span>
      <input
        ref={input}
        role="combobox"
        aria-expanded={shown}
        aria-controls={`${id}-list`}
        aria-autocomplete="list"
        aria-activedescendant={shown && results[active] ? `${id}-${active}` : undefined}
        aria-label={label}
        value={query}
        placeholder={placeholder}
        autoComplete="off"
        spellCheck={false}
        onChange={(event) => {
          setQuery(event.target.value);
          setActive(0);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        onClick={() => setOpen(true)}
        onKeyDown={onKey}
        className={cn(inputClass, 'h-11 pl-10 text-[15px]', query ? 'pr-11' : 'pr-4')}
      />
      {query && (
        <button
          type="button"
          aria-label="Clear the search"
          onClick={() => {
            setQuery('');
            input.current?.focus();
          }}
          className="absolute right-1.5 top-[6px] inline-flex size-8 items-center justify-center rounded-[10px] text-ink-muted transition-colors hover:bg-mist hover:text-ink"
        >
          <Icon name="close" size={16} />
        </button>
      )}
      <Popover anchor={wrap} open={shown} onClose={() => setOpen(false)} width={260}>
        <ul id={`${id}-list`} role="listbox" aria-label={label} className="flex flex-col gap-0.5">
          {results.map((coin, i) => (
            <li
              key={coin}
              id={`${id}-${i}`}
              role="option"
              aria-selected={i === active}
              onPointerDown={(event) => event.preventDefault()}
              onClick={() => pick(coin)}
              onMouseEnter={() => setActive(i)}
              className={cn('flex min-h-11 cursor-pointer items-center justify-between gap-4 rounded-[12px] px-3', i === active && 'bg-mist')}
            >
              <span className="flex min-w-0 items-center gap-2.5">
                <CoinMark symbol={coin} size={18} className="text-ink-2" />
                <span className="text-[15px] font-semibold text-ink">{coin}</span>
              </span>
              {meta && <span className="text-[14px] tabular-nums text-ink-muted">{meta(coin)}</span>}
            </li>
          ))}
          {results.length === 0 && <li className="px-3 py-2.5 text-[15px] text-ink-muted">Nothing matches {query.trim()}</li>}
        </ul>
      </Popover>
    </div>
  );
}

/* ── AmountInput ─────────────────────────────────────────────────────────── */

export function AmountInput({
  value,
  onChange,
  prefix = '$',
  unit,
  invalid,
  className,
  ...rest
}: Omit<InputHTMLAttributes<HTMLInputElement>, 'value' | 'onChange' | 'prefix'> & {
  value: string;
  onChange: (value: string) => void;
  prefix?: string | null;
  unit?: string;
  invalid?: boolean;
}) {
  return (
    <div className={cn('relative', className)}>
      {prefix && <span aria-hidden="true" className="pointer-events-none absolute inset-y-0 left-4 flex items-center text-[19px] font-semibold text-ink-muted">{prefix}</span>}
      <input
        inputMode="decimal"
        autoComplete="off"
        value={value}
        aria-invalid={invalid || undefined}
        onChange={(event) => onChange(amountText(event.target.value))}
        className={cn(inputClass, 'h-14 text-[19px] font-semibold tabular-nums', prefix ? 'pl-9' : 'pl-4', unit ? 'pr-20' : 'pr-4')}
        {...rest}
      />
      {unit && <span aria-hidden="true" className="pointer-events-none absolute inset-y-0 right-4 flex items-center text-[15px] font-semibold text-ink-muted">{unit}</span>}
    </div>
  );
}

/* ── ChoiceRow: one of a few short values, in equal cells ─────────────────── */

/**
 * A single choice among short values (leverage: 1×, 2×, 3×…) laid out as equal
 * cells that fill the row, 44px tall. A radio group: arrows move the choice.
 * The Segmented control's options size to their text, so six of them overflow
 * a narrow order form; this one never does.
 */
export function ChoiceRow<T extends string>({
  options,
  value,
  onChange,
  label,
}: {
  options: { value: T; label: ReactNode }[];
  value: T;
  onChange: (value: T) => void;
  label: string;
}) {
  const move = (event: KeyboardEvent, step: number) => {
    event.preventDefault();
    const index = options.findIndex((option) => option.value === value);
    const next = options[(index + step + options.length) % options.length];
    onChange(next.value);
    const group = (event.currentTarget as HTMLElement).parentElement;
    requestAnimationFrame(() => group?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  };
  return (
    <div role="radiogroup" aria-label={label} className="grid gap-1.5" style={{ gridTemplateColumns: `repeat(${options.length}, minmax(0, 1fr))` }}>
      {options.map((option) => {
        const on = option.value === value;
        return (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            onClick={() => onChange(option.value)}
            onKeyDown={(event) => {
              if (event.key === 'ArrowRight' || event.key === 'ArrowDown') move(event, 1);
              else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') move(event, -1);
            }}
            className={cn(
              'inline-flex min-h-11 items-center justify-center rounded-[12px] text-[15px] font-semibold tabular-nums transition-colors duration-200',
              on ? 'bg-ink text-vellum' : 'bg-violet-soft text-violet-deep hover:bg-[#e1dbfb]',
            )}
          >
            {option.label}
          </button>
        );
      })}
    </div>
  );
}

/* ── Small marks ─────────────────────────────────────────────────────────── */

/** A share bar on a night panel (the toolkit's Meter is drawn for light). */
export function NightMeter({ value, max = 100, tone = 'gold', className }: { value: number; max?: number; tone?: 'gold' | 'rose' | 'muted'; className?: string }) {
  const pct = Math.max(0, Math.min(100, (value / max) * 100));
  return (
    <span aria-hidden="true" className={cn('block h-1.5 overflow-hidden rounded-full bg-night-3', className)}>
      <span className={cn('block h-full rounded-full', tone === 'gold' ? 'bg-gold-bright' : tone === 'rose' ? 'bg-rose-bright' : 'bg-night-muted')} style={{ width: `${pct}%` }} />
    </span>
  );
}

/** Copies a value (an address) and says so for two seconds. */
export function CopyButton({ text, label = 'Copy the address', tone = 'light' }: { text: string; label?: string; tone?: 'light' | 'night' }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      /* the clipboard was refused: the address stays selectable */
    }
  };
  return <IconButton icon={copied ? 'check' : 'copy'} label={copied ? 'Copied' : label} tone={tone} onClick={copy} className="-my-1.5" />;
}

/** One line that reports what just happened, in place. */
export function Notice({ tone, children, night, className }: { tone: 'ok' | 'error' | 'info'; children: ReactNode; night?: boolean; className?: string }) {
  const ink =
    tone === 'ok' ? (night ? 'text-gold-bright' : 'text-gold-ink') : tone === 'error' ? (night ? 'text-rose-bright' : 'text-rose-ink') : night ? 'text-night-ink-2' : 'text-ink-2';
  return (
    <p role={tone === 'error' ? 'alert' : 'status'} className={cn('flex items-start gap-2 text-[15px] font-medium leading-snug', ink, className)}>
      <Icon name={tone === 'ok' ? 'check' : tone === 'error' ? 'alert' : 'info'} size={18} className="mt-px" />
      <span className="min-w-0">{children}</span>
    </p>
  );
}

/** A warning that asks for something to be done (money on the wrong side, a hold). */
export function Callout({ title, children, action, night }: { title?: ReactNode; children?: ReactNode; action?: ReactNode; night?: boolean }) {
  return (
    <div role="status" className={cn('flex flex-col gap-3 rounded-[18px] p-4 md:p-5', night ? 'bg-night-2' : 'bg-mist')}>
      <div className="flex items-start gap-3">
        <Icon name="alert" size={20} className={cn('mt-0.5', night ? 'text-rose-bright' : 'text-rose-ink')} />
        <div className="flex min-w-0 flex-col gap-1">
          {title && <p className={cn('text-[16px] font-semibold leading-snug', night ? 'text-night-ink' : 'text-ink')}>{title}</p>}
          {children && <div className={cn('text-[15px] leading-relaxed', night ? 'text-night-ink-2' : 'text-ink-2')}>{children}</div>}
        </div>
      </div>
      {action && <div className="flex flex-wrap gap-2 pl-8">{action}</div>}
    </div>
  );
}

/** Two arrows passing each other: moving money between Spot and Perps. Drawn on the icon set's grid. */
export function TransferIcon({ size = 18, className }: { size?: number; className?: string }) {
  return (
    <svg viewBox="0 0 20 20" width={size} height={size} fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={cn('shrink-0', className)}>
      <path d="M3.6 7h12.4M12.8 3.8 16 7l-3.2 3.2M16.4 13H4M7.2 9.8 4 13l3.2 3.2" />
    </svg>
  );
}

/* ── The Magician's mark ─────────────────────────────────────────────────── */

export type BotMood = 'running' | 'on' | 'hold' | 'off' | 'checking' | 'failed';

/** Bernoulli's lemniscate, the Magician's sign (the bot's nav icon), drawn wide. */
const LEMNISCATE = (() => {
  const a = 27;
  const points: string[] = [];
  for (let i = 0; i < 160; i++) {
    const t = (i / 160) * Math.PI * 2;
    const s = Math.sin(t);
    const c = Math.cos(t);
    const d = 1 + s * s;
    points.push(`${(32 + (a * c) / d).toFixed(2)} ${(16 + (a * s * c) / d).toFixed(2)}`);
  }
  return `M${points.join('L')}Z`;
})();

/** Where the spark rests when the bot is not trading: on top of the right loop. */
const REST = { x: 44.73, y: 7 };

/**
 * The bot's state as the Magician's lemniscate. While it trades, a gold spark
 * travels the loop; at rest it sits still on it. On hold the loop is a rose
 * dashed line, switched off it is a quiet ring. Under reduced motion the spark
 * stays put.
 */
export function Lemniscate({ mood, className }: { mood: BotMood; className?: string }) {
  const track = useRef<SVGPathElement>(null);
  const tail = useRef<SVGPathElement>(null);
  const trail = useRef<SVGPathElement>(null);
  const spark = useRef<SVGCircleElement>(null);
  const moving = mood === 'running';

  useEffect(() => {
    const path = track.current;
    if (!moving || !path || !spark.current || !tail.current || !trail.current || reducedMotion()) return;
    const length = path.getTotalLength();
    tail.current.style.strokeDasharray = `9 ${length - 9}`;
    trail.current.style.strokeDasharray = `24 ${length - 24}`;
    const state = { p: 0 };
    const draw = () => {
      const at = state.p * length;
      const point = path.getPointAtLength(at);
      spark.current?.setAttribute('cx', point.x.toFixed(2));
      spark.current?.setAttribute('cy', point.y.toFixed(2));
      if (tail.current) tail.current.style.strokeDashoffset = String(-(at - 9));
      if (trail.current) trail.current.style.strokeDashoffset = String(-(at - 24));
    };
    draw();
    const tween = gsap.to(state, { p: 1, duration: 5.6, ease: 'none', repeat: -1, onUpdate: draw });
    return () => {
      tween.kill();
    };
  }, [moving]);

  const animated = moving && !reducedMotion();
  const trackClass =
    mood === 'running' ? 'stroke-night-muted/40' : mood === 'on' ? 'stroke-gold-bright' : mood === 'hold' || mood === 'failed' ? 'stroke-rose-bright' : mood === 'off' ? 'stroke-night-muted' : 'stroke-night-3';

  return (
    <svg viewBox="0 0 64 32" aria-hidden="true" className={cn('h-8 w-16 shrink-0 overflow-visible', className)}>
      <path ref={track} d={LEMNISCATE} fill="none" strokeWidth={mood === 'running' || mood === 'checking' ? 2.2 : 1.8} strokeLinejoin="round" strokeDasharray={mood === 'hold' ? '3 4' : undefined} className={trackClass} />
      {animated && (
        <>
          <path ref={trail} d={LEMNISCATE} fill="none" strokeWidth={2.2} strokeLinecap="round" className="stroke-gold-bright opacity-30" />
          <path ref={tail} d={LEMNISCATE} fill="none" strokeWidth={2.2} strokeLinecap="round" className="stroke-gold-bright opacity-90" />
        </>
      )}
      {mood !== 'checking' &&
        (mood === 'running' || mood === 'on' ? (
          <circle ref={spark} cx={REST.x} cy={REST.y} r={3} className="fill-gold-bright" />
        ) : (
          <circle cx={REST.x} cy={REST.y} r={2.6} fill="none" strokeWidth={1.6} className={mood === 'off' ? 'stroke-night-muted' : 'stroke-rose-bright'} />
        ))}
    </svg>
  );
}
