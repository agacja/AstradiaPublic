import type { ReactNode } from 'react';
import { longDay } from '../social/format';

/** Leave room for the reading on a small phone. On tablets, switch to four
 * columns as soon as four phone-size widgets fit the actual content area. */
export const DAY_GRID = 'grid grid-flow-dense grid-cols-2 auto-rows-[minmax(clamp(174px,46cqw,208px),auto)] gap-3 @min-[39rem]:grid-cols-4 @min-[39rem]:auto-rows-[minmax(clamp(174px,21cqw,228px),auto)] @min-[55rem]:gap-4';
export const SPAN = { small: '', wide: 'col-span-2', large: 'col-span-2 row-span-2' } as const;

export function DayHeading({ today, children }: { today: string; children?: ReactNode }) {
  return (
    <header data-settle className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
      <div className="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-5 gap-y-1 max-sm:flex-col">
        <h1 className="font-display text-[34px] leading-[1.06] text-ink md:text-[48px]">Your day</h1>
        <time dateTime={today} className="text-[15px] leading-snug text-ink-2 sm:text-[17px]">{longDay(today, false)}</time>
      </div>
      {children}
    </header>
  );
}
