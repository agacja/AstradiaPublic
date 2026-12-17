import { useCallback, useEffect, useId, useRef, type KeyboardEvent } from 'react';
import { cn } from '../cn';

const ROW = 44;
const VISIBLE = 5;

/**
 * One column of a wheel picker (day, month, year, hour, minute). Scroll or
 * swipe it, tap a row, or focus it and use the arrow keys, Page Up/Down,
 * Home and End. The centred row is the value.
 */
export function Wheel<T extends string | number>({
  items,
  value,
  onChange,
  label,
  format = (item) => String(item),
  className,
  disabled,
}: {
  items: readonly T[];
  value: T;
  onChange: (value: T) => void;
  /** Accessible name of the column ("Day", "Hour"). */
  label: string;
  format?: (item: T) => string;
  className?: string;
  disabled?: boolean;
}) {
  const list = useRef<HTMLDivElement>(null);
  const settle = useRef<number | undefined>(undefined);
  const programmatic = useRef(false);
  const id = useId();
  const index = Math.max(0, items.indexOf(value));

  const scrollToIndex = useCallback((i: number, smooth: boolean) => {
    const el = list.current;
    if (!el) return;
    programmatic.current = true;
    el.scrollTo({ top: i * ROW, behavior: smooth ? 'smooth' : 'auto' });
    window.setTimeout(() => (programmatic.current = false), smooth ? 380 : 30);
  }, []);

  // Keep the column on the value when it changes from outside (or on mount).
  useEffect(() => {
    const el = list.current;
    if (!el) return;
    if (Math.round(el.scrollTop / ROW) !== index) scrollToIndex(index, el.scrollTop !== 0);
  }, [index, scrollToIndex]);

  const onScroll = () => {
    if (programmatic.current) return;
    window.clearTimeout(settle.current);
    settle.current = window.setTimeout(() => {
      const el = list.current;
      if (!el) return;
      const i = Math.min(items.length - 1, Math.max(0, Math.round(el.scrollTop / ROW)));
      if (items[i] !== value) onChange(items[i]);
    }, 90);
  };

  const step = (delta: number) => {
    const i = Math.min(items.length - 1, Math.max(0, index + delta));
    onChange(items[i]);
    scrollToIndex(i, true);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const keys: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: 5, PageUp: -5, Home: -items.length, End: items.length };
    if (event.key in keys) {
      event.preventDefault();
      step(keys[event.key]);
    }
  };

  return (
    <div className={cn('relative min-w-0 flex-1', disabled && 'pointer-events-none opacity-45', className)}>
      <div aria-hidden="true" className="pointer-events-none absolute inset-x-1 rounded-[12px] bg-violet-soft" style={{ top: ROW * 2, height: ROW }} />
      <div
        ref={list}
        role="listbox"
        aria-label={label}
        aria-activedescendant={`${id}-${index}`}
        aria-disabled={disabled || undefined}
        tabIndex={disabled ? -1 : 0}
        onScroll={onScroll}
        onKeyDown={onKeyDown}
        className="rd-noscrollbar relative snap-y snap-mandatory overflow-y-auto overscroll-contain rounded-[12px] focus-visible:outline-offset-0"
        style={{
          height: ROW * VISIBLE,
          paddingBlock: ROW * 2,
          maskImage: 'linear-gradient(to bottom, transparent 0%, #000 32%, #000 68%, transparent 100%)',
          WebkitMaskImage: 'linear-gradient(to bottom, transparent 0%, #000 32%, #000 68%, transparent 100%)',
        }}
      >
        {items.map((item, i) => {
          const on = i === index;
          return (
            <div
              key={String(item)}
              id={`${id}-${i}`}
              role="option"
              aria-selected={on}
              onClick={() => {
                onChange(item);
                scrollToIndex(i, true);
              }}
              className={cn(
                'flex snap-center cursor-pointer select-none items-center justify-center tabular-nums transition-colors duration-150',
                on ? 'text-[20px] font-semibold text-ink' : 'text-[18px] text-ink-muted',
              )}
              style={{ height: ROW }}
            >
              {format(item)}
            </div>
          );
        })}
      </div>
    </div>
  );
}
