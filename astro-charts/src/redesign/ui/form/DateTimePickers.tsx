import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type RefObject } from 'react';
import { cn } from '../cn';
import { formatLongDate } from './dates';
import { Wheel } from './Wheel';

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const pad = (n: number) => String(n).padStart(2, '0');
const daysIn = (year: number, month: number) => new Date(Date.UTC(year, month, 0)).getUTCDate();

/**
 * Computers get typeable fields; touch screens get wheels. A wheel is quick to
 * flick with a finger but slow with a mouse, where moving 40 minutes means 40
 * clicks.
 */
const FINE = '(hover: hover) and (pointer: fine)';
function useFinePointer(): boolean {
  const [fine, setFine] = useState(() => typeof window !== 'undefined' && window.matchMedia(FINE).matches);
  useEffect(() => {
    const query = window.matchMedia(FINE);
    const update = () => setFine(query.matches);
    query.addEventListener('change', update);
    return () => query.removeEventListener('change', update);
  }, []);
  return fine;
}

/* ── Typeable segments ─────────────────────────────────────────────────── */

interface SegmentProps {
  label: string;
  value: number;
  digits: 2 | 4;
  min: number;
  max: number;
  /** Arrow keys go round (59 → 0) instead of stopping at the ends. */
  wrap?: boolean;
  disabled?: boolean;
  onCommit: (value: number) => void;
  inputRef: RefObject<HTMLInputElement | null>;
  next?: RefObject<HTMLInputElement | null>;
  previous?: RefObject<HTMLInputElement | null>;
}

const valueSetter = typeof window !== 'undefined' ? Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set : undefined;

/**
 * One number in a date or a time. Focus selects it, so typing replaces it; it
 * moves on by itself once no more digits could fit; arrows step it; Backspace
 * in an empty segment goes back; Enter keeps the number and continues the form.
 * Digits that do not fit (a pasted "17041988") carry on into the next segment.
 */
function Segment({ label, value, digits, min, max, wrap, disabled, onCommit, inputRef, next, previous }: SegmentProps) {
  const id = useId();
  const format = (n: number) => (digits === 4 ? String(n) : pad(n));
  // What is being typed; null while the field is not being edited, when it shows the value it was given.
  const [draft, setDraft] = useState<string | null>(null);
  const text = draft ?? format(value);

  /** The digits this segment keeps: as many as fit, and none that would take a day past 31. */
  const ownOf = (all: string): string => {
    if (digits === 4) return all.slice(0, 4);
    let own = '';
    for (const ch of all) {
      if (own.length === digits || (own && parseInt(own + ch, 10) > max)) break;
      own += ch;
    }
    return own;
  };

  const clamp = (n: number) => Math.min(max, Math.max(min, n));
  const commit = (raw: string) => {
    if (!raw) return setDraft(null);
    const n = clamp(parseInt(raw, 10));
    setDraft(format(n));
    if (n !== value) onCommit(n);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
      event.preventDefault();
      const delta = event.key === 'ArrowUp' ? 1 : -1;
      const n = wrap ? ((value - min + delta + (max - min + 1)) % (max - min + 1)) + min : clamp(value + delta);
      setDraft(format(n));
      onCommit(n);
    } else if (event.key === 'Backspace' && text === '' && previous?.current) {
      event.preventDefault();
      previous.current.focus();
    } else if (event.key === 'Enter') {
      // Keep the typed number first, then continue the form once it is in.
      event.preventDefault();
      commit(ownOf(event.currentTarget.value.replace(/\D/g, '')));
      const form = event.currentTarget.form;
      window.requestAnimationFrame(() => form?.requestSubmit());
    }
  };

  return (
    <div className="flex flex-col items-center gap-1">
      <label htmlFor={id} className="text-[13px] font-semibold text-ink-muted">
        {label}
      </label>
      <input
        ref={inputRef}
        id={id}
        type="text"
        inputMode="numeric"
        autoComplete="off"
        disabled={disabled}
        value={text}
        onMouseDown={(event) => {
          // A click would drop the selection made on focus (the mouse-up places a caret), and
          // typing would then land beside the old digits. Focus by hand so the whole number is selected.
          if (document.activeElement !== event.currentTarget) {
            event.preventDefault();
            event.currentTarget.focus();
          }
        }}
        onFocus={(event) => {
          setDraft(format(value));
          event.currentTarget.select();
        }}
        onBlur={(event) => {
          // Read the field itself: when typing fills a segment, focus moves on before React re-renders.
          commit(ownOf(event.currentTarget.value.replace(/\D/g, '')));
          setDraft(null);
        }}
        onChange={(event) => {
          const all = event.target.value.replace(/\D/g, '');
          const own = ownOf(all);
          const rest = all.slice(own.length);
          setDraft(own);
          // Move on when the segment is full, when no further digit could fit (a 4 in a day),
          // or when more digits arrived than it holds.
          const full = digits === 4 ? own.length === 4 : own.length === digits || (own !== '' && parseInt(own, 10) * 10 > max) || rest !== '';
          if (!own || !full) return;
          commit(own);
          const target = next?.current;
          if (!target) return;
          target.focus();
          if (rest && valueSetter) {
            // Hand the remaining digits to the next segment, as if they had been typed there.
            valueSetter.call(target, rest);
            target.dispatchEvent(new Event('input', { bubbles: true }));
          }
        }}
        onKeyDown={onKeyDown}
        className={cn(
          'h-12 rounded-[10px] bg-transparent text-center font-display text-[26px] leading-none text-ink tabular-nums lining-nums outline-none transition-colors duration-150',
          'focus:bg-violet-soft disabled:cursor-not-allowed disabled:text-ink-muted',
          digits === 4 ? 'w-[4.6ch]' : 'w-[3ch]',
        )}
      />
    </div>
  );
}

const fieldShell =
  'flex w-fit items-end gap-1.5 rounded-[18px] border border-line-strong bg-vellum px-3 pb-2 pt-3 transition-colors duration-200 focus-within:border-violet focus-within:ring-4 focus-within:ring-[rgb(86_70_209_/_0.14)]';
const separator = 'pb-2.5 font-display text-[24px] leading-none text-ink-muted';

function DateFields({ value, onChange, minYear, maxDate }: { value: string; onChange: (value: string) => void; minYear: number; maxDate: string }) {
  const [maxY, maxM, maxD] = maxDate.split('-').map(Number);
  const [y, m, d] = value.split('-').map(Number);
  const day = useRef<HTMLInputElement>(null);
  const month = useRef<HTMLInputElement>(null);
  const year = useRef<HTMLInputElement>(null);

  // The parts as typed. Several can arrive before the next render (a pasted date), and a typed day
  // is kept as meant: 31 typed while November is showing becomes the 31st once December is picked.
  const parts = useRef({ y, m, d });
  const emitted = useRef<string | null>(null);
  useLayoutEffect(() => {
    if (value !== emitted.current) parts.current = { y, m, d };
  }, [value, y, m, d]);

  // The same rules as the wheels: the day stays inside its month, and the date never passes maxDate.
  const set = (patch: Partial<{ y: number; m: number; d: number }>) => {
    const next = { ...parts.current, ...patch };
    parts.current = next;
    const safeMonth = next.y === maxY ? Math.min(next.m, maxM) : next.m;
    const limit = next.y === maxY && safeMonth === maxM ? maxD : daysIn(next.y, safeMonth);
    const iso = `${next.y}-${pad(safeMonth)}-${pad(Math.min(next.d, limit))}`;
    emitted.current = iso;
    onChange(iso);
  };

  return (
    <div role="group" aria-label={`Date, ${formatLongDate(value)}`} className={fieldShell}>
      <Segment label="Day" value={d} digits={2} min={1} max={31} wrap onCommit={(n) => set({ d: n })} inputRef={day} next={month} />
      <span aria-hidden="true" className={separator}>/</span>
      <Segment label="Month" value={m} digits={2} min={1} max={12} wrap onCommit={(n) => set({ m: n })} inputRef={month} next={year} previous={day} />
      <span aria-hidden="true" className={separator}>/</span>
      <Segment label="Year" value={y} digits={4} min={minYear} max={maxY} onCommit={(n) => set({ y: n })} inputRef={year} previous={month} />
    </div>
  );
}

function TimeFields({ value, onChange, disabled }: { value: string; onChange: (value: string) => void; disabled?: boolean }) {
  const [h, min] = value.split(':').map(Number);
  const hour = useRef<HTMLInputElement>(null);
  const minute = useRef<HTMLInputElement>(null);
  // Both parts can arrive before the next render (a pasted "2105").
  const parts = useRef({ h, min });
  useLayoutEffect(() => {
    parts.current = { h, min };
  }, [h, min]);
  const set = (patch: Partial<{ h: number; min: number }>) => {
    parts.current = { ...parts.current, ...patch };
    onChange(`${pad(parts.current.h)}:${pad(parts.current.min)}`);
  };
  return (
    <div className="flex flex-col gap-3">
      <div role="group" aria-label="Time" className={cn(fieldShell, disabled && 'opacity-55')}>
        <Segment label="Hour" value={h} digits={2} min={0} max={23} wrap disabled={disabled} onCommit={(n) => set({ h: n })} inputRef={hour} next={minute} />
        <span aria-hidden="true" className={separator}>:</span>
        <Segment label="Minute" value={min} digits={2} min={0} max={59} wrap disabled={disabled} onCommit={(n) => set({ min: n })} inputRef={minute} previous={hour} />
      </div>
      <p className="text-[15px] text-ink-muted">24-hour clock</p>
    </div>
  );
}

/* ── Wheels (touch screens) ────────────────────────────────────────────── */

function DateWheelColumns({ value, onChange, minYear, maxDate }: { value: string; onChange: (value: string) => void; minYear: number; maxDate: string }) {
  const [maxY, maxM, maxD] = maxDate.split('-').map(Number);
  const [y, m, d] = value.split('-').map(Number);
  const years = useMemo(() => Array.from({ length: maxY - minYear + 1 }, (_, i) => maxY - i), [maxY, minYear]);
  const monthCount = y === maxY ? maxM : 12;
  const months = useMemo(() => Array.from({ length: monthCount }, (_, i) => i + 1), [monthCount]);
  const dayCount = y === maxY && m === maxM ? maxD : daysIn(y, m);
  const days = useMemo(() => Array.from({ length: dayCount }, (_, i) => i + 1), [dayCount]);

  const set = (year: number, month: number, day: number) => {
    const safeMonth = year === maxY ? Math.min(month, maxM) : month;
    const limit = year === maxY && safeMonth === maxM ? maxD : daysIn(year, safeMonth);
    onChange(`${year}-${pad(safeMonth)}-${pad(Math.min(day, limit))}`);
  };

  return (
    <div className="flex gap-2 rounded-[18px] border border-line bg-vellum p-2">
      <Wheel label="Day" items={days} value={d} onChange={(day) => set(y, m, day)} className="basis-[22%]" />
      <Wheel label="Month" items={months} value={m} format={(month) => MONTHS[month - 1]} onChange={(month) => set(y, month, d)} className="basis-[46%]" />
      <Wheel label="Year" items={years} value={y} onChange={(year) => set(year, m, d)} className="basis-[32%]" />
    </div>
  );
}

const HOURS = Array.from({ length: 24 }, (_, i) => i);
const MINUTES = Array.from({ length: 60 }, (_, i) => i);

function TimeWheelColumns({ value, onChange, disabled }: { value: string; onChange: (value: string) => void; disabled?: boolean }) {
  const [h, min] = value.split(':').map(Number);
  return (
    <div className="flex items-center gap-2 rounded-[18px] border border-line bg-vellum p-2">
      <Wheel label="Hour" items={HOURS} value={h} format={pad} onChange={(hour) => onChange(`${pad(hour)}:${pad(min)}`)} disabled={disabled} />
      <span aria-hidden="true" className="font-display text-[26px] text-ink-muted">:</span>
      <Wheel label="Minute" items={MINUTES} value={min} format={pad} onChange={(minute) => onChange(`${pad(h)}:${pad(minute)}`)} disabled={disabled} />
    </div>
  );
}

/* ── The pickers ───────────────────────────────────────────────────────── */

/**
 * A birth-date picker. Works with `YYYY-MM-DD`; the day is kept inside the
 * month (31 March then February gives the 28th) and the date never passes
 * `maxDate`. Typeable on computers, wheels on touch screens.
 */
export function DateWheels({ value, onChange, minYear = 1900, maxDate }: { value: string; onChange: (value: string) => void; minYear?: number; maxDate: string }) {
  const fine = useFinePointer();
  return fine ? (
    <DateFields value={value} onChange={onChange} minYear={minYear} maxDate={maxDate} />
  ) : (
    <DateWheelColumns value={value} onChange={onChange} minYear={minYear} maxDate={maxDate} />
  );
}

/** A clock-time picker. Works with `HH:MM`. Typeable on computers, wheels on touch screens. */
export function TimeWheels({ value, onChange, disabled }: { value: string; onChange: (value: string) => void; disabled?: boolean }) {
  const fine = useFinePointer();
  return fine ? <TimeFields value={value} onChange={onChange} disabled={disabled} /> : <TimeWheelColumns value={value} onChange={onChange} disabled={disabled} />;
}
