import { useLayoutEffect, useRef } from 'react';
import type { TarotSpreadOffer, TarotSpreadReading } from '../../utils/api';
import { TAROT_DECK } from '../../utils/tarot';
import { cn, gsap, reducedMotion } from '../../redesign/ui';
import { CardBack, CardFace } from './cards';
import { placeId } from './spreads';

/** A card's height in card widths. */
const HIGH = 5 / 3;

function goTo(number: number) {
  const card = document.getElementById(placeId(number));
  card?.scrollIntoView({ behavior: reducedMotion() ? 'auto' : 'smooth', block: 'center' });
  card?.focus({ preventScroll: true });
}

/**
 * A spread on the table: its cards dealt from `from` (the deck's last place) to
 * where each lies, then turned over one by one. Each is numbered as it was
 * dealt and leads to its reading. As with the three cards, the deal is drawn
 * from the final layout, so the cards always end face up where they belong.
 */
export function SpreadTable({ spread, reading, from }: { spread: TarotSpreadOffer; reading: TarotSpreadReading; from: DOMRect | null }) {
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = root.current;
    if (!el || reducedMotion()) return;
    let timeline: gsap.core.Timeline | undefined;
    const ctx = gsap.context(() => {
      const places = gsap.utils.toArray<HTMLElement>('[data-place]');
      const turns = gsap.utils.toArray<HTMLElement>('[data-turn]');
      const numbers = gsap.utils.toArray<HTMLElement>('[data-number]');
      timeline = gsap.timeline();
      places.forEach((place, i) => {
        const rect = place.getBoundingClientRect();
        const dx = from ? from.left + from.width / 2 - (rect.left + rect.width / 2) : 0;
        const dy = from ? from.top + from.height / 2 - (rect.top + rect.height / 2) : -28;
        timeline!.from(place, { x: dx, y: dy, opacity: 0, duration: 0.6, ease: 'power3.out' }, i * 0.1);
      });
      const dealt = 0.5 + places.length * 0.1;
      turns.forEach((turn, i) => {
        timeline!.from(turn, { rotationY: 180, duration: 0.56, ease: 'power2.inOut' }, dealt + i * 0.13);
      });
      timeline.from(numbers, { opacity: 0, duration: 0.3 }, dealt + turns.length * 0.13);
    }, el);
    // Frames stop in a hidden tab; whatever happens, the cards end face up.
    const settle = window.setTimeout(() => timeline?.progress(1), 5200);
    return () => {
      window.clearTimeout(settle);
      ctx.revert();
    };
  }, [reading, from]);

  return (
    <div ref={root} className="relative mx-auto w-full" style={{ maxWidth: spread.width * 112, aspectRatio: `${spread.width} / ${spread.height}` }}>
      {reading.cards.map((drawn, i) => {
        const place = spread.places[i];
        const card = TAROT_DECK.find((candidate) => candidate.name === drawn.name);
        if (!place || !card) return null;
        return (
          <div
            key={drawn.number}
            data-place
            className={cn('absolute', place.turned && 'z-10')}
            style={{
              left: `${((place.x - 0.5) / spread.width) * 100}%`,
              top: `${((place.y - HIGH / 2) / spread.height) * 100}%`,
              width: `${(1 / spread.width) * 100}%`,
            }}
          >
            <button
              type="button"
              onClick={() => goTo(drawn.number)}
              aria-label={`${drawn.number}. ${drawn.place}: ${drawn.name}${drawn.reversed ? ', reversed' : ''}`}
              className={cn('relative block aspect-[3/5] w-full rounded-[10px] [perspective:1100px]', place.turned && 'rotate-90')}
            >
              <span data-turn className="absolute inset-0 block [transform-style:preserve-3d]">
                <span className="absolute inset-0 block [-webkit-backface-visibility:hidden] [backface-visibility:hidden]">
                  <CardFace drawn={{ card, reversed: drawn.reversed, position: 'present' }} />
                </span>
                <span className="absolute inset-0 block [-webkit-backface-visibility:hidden] [backface-visibility:hidden] [transform:rotateY(180deg)]">
                  <CardBack />
                </span>
              </span>
              <span
                data-number
                className={cn(
                  'absolute -left-1.5 -top-1.5 grid size-[20px] place-items-center rounded-full border border-night-line bg-night-3 text-[12px] font-semibold tabular-nums leading-none text-gold-bright md:size-[26px] md:text-[14px]',
                  place.turned && '-rotate-90',
                )}
              >
                {drawn.number}
              </span>
            </button>
          </div>
        );
      })}
    </div>
  );
}

/** The places of a spread by number, each with its card, beside the table on a wide screen. */
export function SpreadList({ reading }: { reading: TarotSpreadReading }) {
  return (
    <ol className="m-0 flex list-none flex-col gap-1 p-0">
      {reading.cards.map((drawn) => (
        <li key={drawn.number}>
          <button type="button" onClick={() => goTo(drawn.number)} className="flex w-full items-baseline gap-3 rounded-[12px] px-2 py-1.5 text-left transition-colors hover:bg-night-2">
            <span className="w-[22px] shrink-0 text-right font-display text-[16px] tabular-nums text-gold-bright">{drawn.number}</span>
            <span className="flex min-w-0 flex-col">
              <span className="text-[14px] leading-snug text-night-muted">{drawn.place}</span>
              <span className="font-display text-[18px] leading-tight text-night-ink">
                {drawn.name}
                {drawn.reversed && <span className="text-night-muted"> reversed</span>}
              </span>
            </span>
          </button>
        </li>
      ))}
    </ol>
  );
}
