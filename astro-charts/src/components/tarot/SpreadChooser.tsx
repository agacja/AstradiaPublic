import { useId, useRef, useState } from 'react';
import type { TarotSpreadOffer } from '../../utils/api';
import { cn, Collapse, Icon } from '../../redesign/ui';
import { windowLine } from './spreads';

/** A spread's table drawn small: its cards where they lie. */
function SpreadSketch({ spread, className }: { spread: TarotSpreadOffer; className?: string }) {
  return (
    <svg viewBox={`-0.1 -0.1 ${spread.width + 0.2} ${spread.height + 0.2}`} className={className} aria-hidden="true">
      {spread.places.map((place, i) => (
        <rect
          key={i}
          x={place.x - 0.46}
          y={place.y - 0.79}
          width={0.92}
          height={1.58}
          rx={0.12}
          transform={place.turned ? `rotate(90 ${place.x} ${place.y})` : undefined}
          className="fill-night-3 stroke-current"
          strokeWidth={0.09}
        />
      ))}
    </svg>
  );
}

/**
 * The choice of spread: the chosen one with what it is for, and behind it all
 * the others. A spread that waits for the Moon shows when it opens, and cannot
 * be chosen before.
 */
export function SpreadChooser({
  spreads,
  subscribed,
  chosen,
  onChoose,
  disabled,
}: {
  spreads: TarotSpreadOffer[];
  subscribed: boolean;
  chosen: TarotSpreadOffer;
  onChoose: (id: string) => void;
  disabled?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const toggle = useRef<HTMLButtonElement>(null);
  const choices = subscribed ? spreads : [...spreads].sort((a, b) => Number(!!a.requiresPro) - Number(!!b.requiresPro));
  return (
    <div className="rounded-[18px] border border-night-line bg-night-2/60">
      <button
        type="button"
        ref={toggle}
        aria-expanded={open}
        aria-controls={id}
        disabled={disabled}
        onClick={() => setOpen((value) => !value)}
        className="flex w-full items-center gap-4 rounded-[18px] p-4 text-left disabled:cursor-not-allowed disabled:opacity-60 md:gap-5 md:p-5"
      >
        <SpreadSketch spread={chosen} className="h-[58px] w-[64px] shrink-0 text-gold-bright" />
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          {!subscribed && chosen.requiresPro && <span className="text-[14px] font-semibold text-gold-bright">Pro preview</span>}
          <span className="font-display text-[22px] leading-tight text-night-ink md:text-[24px]">{chosen.name}</span>
          <span className="text-[15px] leading-snug text-night-ink-2">{chosen.purpose}</span>
        </span>
        <span className="flex shrink-0 items-center gap-1.5 text-[15px] font-semibold text-gold-bright">
          <span className="hidden sm:inline">{open ? 'Close' : 'Change'}</span>
          <Icon name={open ? 'chevronUp' : 'chevronDown'} size={18} />
        </span>
      </button>
      <Collapse open={open} id={id}>
        <div role="radiogroup" aria-label="Spread" className="grid gap-2 px-3 pb-3 sm:grid-cols-2 md:px-4 md:pb-4">
          {choices.map((spread) => {
            const on = spread.id === chosen.id;
            const closed = spread.window !== null && !spread.window.open;
            return (
              <button
                key={spread.id}
                type="button"
                role="radio"
                aria-checked={on}
                disabled={closed}
                onClick={() => {
                  onChoose(spread.id);
                  setOpen(false);
                  toggle.current?.focus();
                }}
                className={cn(
                  'flex min-h-[76px] min-w-0 items-center gap-3 rounded-[14px] border px-3 py-2.5 text-left transition-colors duration-200 disabled:cursor-not-allowed',
                  on ? 'border-gold-bright bg-night-3' : 'border-night-line bg-night-2 enabled:hover:border-[#5c5197]',
                )}
              >
                <SpreadSketch spread={spread} className={cn('h-[46px] w-[46px] shrink-0', on ? 'text-gold-bright' : closed ? 'text-night-line' : 'text-night-muted')} />
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className={cn('text-[15.5px] font-semibold leading-tight', closed ? 'text-night-muted' : on ? 'text-night-ink' : 'text-night-ink-2')}>{spread.name}</span>
                  <span className="text-[13.5px] leading-snug text-night-muted">{spread.short}</span>
                  {!subscribed && spread.requiresPro && <span className="text-[13.5px] font-semibold text-gold-bright">Pro</span>}
                  {spread.window && (
                    <span className={cn('text-[13.5px] font-semibold leading-snug', closed ? 'text-night-muted' : 'text-gold-bright')}>{windowLine(spread.window)}</span>
                  )}
                </span>
                {closed && <Icon name="lock" size={17} className="shrink-0 text-night-muted" />}
              </button>
            );
          })}
        </div>
      </Collapse>
    </div>
  );
}
