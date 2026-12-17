// The tarot's card art: Astradia's own card back, the printed faces, the deck
// that riffles and the three cards dealt from it. Shared by the Tarot page, its
// other spreads, the birth cards and the Trade tab's reading.
import { forwardRef, useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { cardThumbnail, rankOf, type DrawnCard, type TarotCard } from '../../utils/tarot';
import { cn, gsap, reducedMotion, StateLabel } from '../../redesign/ui';
import { planetPath } from '../ui/Glyph';
import { POSITIONS } from './positions';

const safeId = (id: string) => id.replace(/[^a-zA-Z0-9_-]/g, '');

const GOLD = '#f2c14e';

/** Sixteen points: four long rays, four short, the valleys between. */
const STAR_POINTS = Array.from({ length: 16 }, (_, i) => {
  const angle = (i * Math.PI) / 8 - Math.PI / 2;
  const r = i % 2 ? 3 : i % 4 === 0 ? 19 : 10.5;
  return `${(60 + r * Math.cos(angle)).toFixed(2)},${(100 + r * Math.sin(angle)).toFixed(2)}`;
}).join(' ');

/** A point on the house ring. Houses run counter-clockwise from the ascendant, as on a chart. */
const ring = (degrees: number, r: number) => {
  const a = (degrees * Math.PI) / 180;
  return [60 + r * Math.cos(a), 100 - r * Math.sin(a)] as const;
};

/** The frame inside the card's edge, its corners cut in by small arcs. */
const FRAME = 'M15 8H105A7 7 0 0 0 112 15V185A7 7 0 0 0 105 192H15A7 7 0 0 0 8 185V15A7 7 0 0 0 15 8Z';

/** A fine lattice, the way old card backs were printed. */
const LATTICE = Array.from({ length: 26 }, (_, i) => {
  const k = -120 + i * 10;
  return `M${k} 0L${k + 200} 200M${k} 200L${k + 200} 0`;
}).join('');

/**
 * Astradia's card back: night ground, a gilt frame with cut corners, the twelve
 * houses as a ring of ticks around a Sirius star, the Moon above and the Sun
 * below. `house` lights that house's place on the ring.
 */
export function CardBack({ house = null, className }: { house?: number | null; className?: string }) {
  const clip = `tarot-back-${safeId(useId())}`;
  const dot = useRef<SVGCircleElement>(null);
  const previous = useRef(house);
  useLayoutEffect(() => {
    if (house === previous.current) return;
    previous.current = house;
    if (!house || !dot.current || reducedMotion()) return;
    const ctx = gsap.context(() => {
      gsap.from(dot.current, { scale: 0.2, transformOrigin: '50% 50%', duration: 0.5, ease: 'power3.out' });
    });
    return () => ctx.revert();
  }, [house]);
  const lit = house ? ring(180 + 30 * (house - 1) + 15, 32) : null;
  return (
    <svg viewBox="0 0 120 200" className={cn('block h-full w-full', className)} aria-hidden="true">
      <defs>
        <clipPath id={clip}>
          <path d={FRAME} />
        </clipPath>
      </defs>
      <rect x="0.5" y="0.5" width="119" height="199" rx="9" fill="#261e45" stroke="#3f3573" />
      <path d={LATTICE} clipPath={`url(#${clip})`} stroke="#352c63" strokeWidth="0.6" fill="none" />
      <path d={FRAME} fill="none" stroke={GOLD} strokeOpacity="0.7" strokeWidth="0.8" />
      <rect x="12.5" y="12.5" width="95" height="175" rx="3" fill="none" stroke={GOLD} strokeOpacity="0.22" strokeWidth="0.5" />
      {/* The house ring */}
      <circle cx="60" cy="100" r="34" fill="#1b1533" />
      <circle cx="60" cy="100" r="34" fill="none" stroke={GOLD} strokeOpacity="0.55" strokeWidth="0.7" />
      <circle cx="60" cy="100" r="26" fill="none" stroke={GOLD} strokeOpacity="0.28" strokeWidth="0.5" />
      {Array.from({ length: 12 }, (_, k) => {
        const [x1, y1] = ring(180 + 30 * k, 26);
        const [x2, y2] = ring(180 + 30 * k, 34);
        return <line key={k} x1={x1} y1={y1} x2={x2} y2={y2} stroke={GOLD} strokeOpacity="0.4" strokeWidth="0.5" />;
      })}
      {Array.from({ length: 12 }, (_, k) => {
        const [x, y] = ring(180 + 30 * k + 15, 30);
        return <circle key={k} cx={x} cy={y} r="0.8" fill={GOLD} fillOpacity="0.45" />;
      })}
      {lit && <circle ref={dot} cx={lit[0]} cy={lit[1]} r="2.4" fill={GOLD} />}
      {/* Sirius */}
      <polygon points={STAR_POINTS} fill={GOLD} fillOpacity="0.95" />
      <circle cx="60" cy="100" r="1.6" fill="#1b1533" />
      {/* The Moon above, the Sun below: the app's own glyphs */}
      <path d={planetPath('Moon')} transform="translate(60 38) scale(0.62)" fill="none" stroke={GOLD} strokeOpacity="0.8" strokeWidth="1.6" strokeLinecap="round" />
      <path d={planetPath('Sun')} transform="translate(60 162) scale(0.62)" fill="none" stroke={GOLD} strokeOpacity="0.8" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

/**
 * The faces are the RWS scans printed as a tritone in the page's inks: deep
 * violet for the lines, lavender for the middle tones, vellum for the light.
 * Rendered once per table; every face refers to it.
 */
export function DuotoneDefs() {
  return (
    <svg width="0" height="0" aria-hidden="true" focusable="false" className="pointer-events-none absolute">
      <filter id="tarot-duotone" colorInterpolationFilters="sRGB">
        <feColorMatrix type="matrix" values="0.2126 0.7152 0.0722 0 0 0.2126 0.7152 0.0722 0 0 0.2126 0.7152 0.0722 0 0 0 0 0 1 0" />
        <feComponentTransfer>
          <feFuncR type="table" tableValues="0.125 0.47 0.992" />
          <feFuncG type="table" tableValues="0.098 0.42 0.984" />
          <feFuncB type="table" tableValues="0.29 0.76 1" />
        </feComponentTransfer>
      </filter>
    </svg>
  );
}

/** The four suits as marks, for a face whose scan did not load. */
const SUIT_MARK: Record<string, string> = {
  wands: 'M20 5v30M20 13c-3.4-.6-5.6-2.6-6.4-6M20 21c3.4-.6 5.6-2.6 6.4-6',
  cups: 'M11 8h18c0 9.4-4 14.6-9 14.6S11 17.4 11 8ZM20 22.6V31M14 33h12',
  swords: 'M20 4l3 4.4v19.6h-6V8.4ZM12.5 28h15M20 28v7',
  pentacles: `M8 20a12 12 0 1 0 24 0a12 12 0 1 0-24 0M${[0, 2, 4, 1, 3, 0]
    .map((k, i) => {
      const a = (k * 2 * Math.PI) / 5 - Math.PI / 2;
      return `${i ? 'L' : ''}${(20 + 9.5 * Math.cos(a)).toFixed(2)} ${(20 + 9.5 * Math.sin(a)).toFixed(2)}`;
    })
    .join('')}`,
};

function FallbackFace({ card, label }: { card: TarotCard; label: string }) {
  const rank = rankOf(card);
  const top = card.arcana === 'major' ? card.symbol : typeof rank === 'number' ? String(rank) : rank ? rank.charAt(0).toUpperCase() + rank.slice(1) : '';
  return (
    <svg viewBox="0 0 120 200" className="block h-full w-full" role="img" aria-label={label}>
      <rect width="120" height="200" fill="#f5f3fd" />
      <text x="60" y="30" textAnchor="middle" fontFamily="'Bona Nova', Georgia, serif" fontSize="15" fill="#3a2ca6">
        {top}
      </text>
      {card.suit ? (
        <path d={SUIT_MARK[card.suit]} transform="translate(32 72) scale(1.4)" fill="none" stroke="#3a2ca6" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />
      ) : (
        <polygon points={STAR_POINTS} fill="#5646d1" fillOpacity="0.85" />
      )}
      <text x="60" y="180" textAnchor="middle" fontFamily="'Bona Nova', Georgia, serif" fontSize={card.name.length > 16 ? 9.5 : 11} fill="#1f1a3d">
        {card.name}
      </text>
    </svg>
  );
}

/** How long a face waits before it asks for its scan again: many asked for at once can be refused. */
const AGAIN_MS = [2500, 8000];

/** A face-up card: a vellum mat, the printed scan inside (turned over when reversed). */
export function CardFace({ drawn }: { drawn: DrawnCard }) {
  const [broken, setBroken] = useState(false);
  const [tries, setTries] = useState(0);
  useEffect(() => {
    if (!broken || tries >= AGAIN_MS.length) return;
    const timer = window.setTimeout(() => {
      setTries(tries + 1);
      setBroken(false);
    }, AGAIN_MS[tries]);
    return () => window.clearTimeout(timer);
  }, [broken, tries]);
  const { card, reversed } = drawn;
  const label = reversed ? `${card.name}, reversed` : card.name;
  return (
    <div className="h-full w-full rounded-[10px] border border-[#e3dcf6] bg-vellum p-[6%]">
      <div className={cn('h-full w-full overflow-hidden rounded-[5px] bg-mist ring-1 ring-[#d9d1f2]', reversed && 'rotate-180')}>
        {broken ? (
          <FallbackFace card={card} label={label} />
        ) : (
          <img
            src={cardThumbnail(card)}
            alt={label}
            draggable={false}
            onError={() => setBroken(true)}
            style={{ filter: 'url(#tarot-duotone)' }}
            className="block h-full w-full select-none object-cover"
          />
        )}
      </div>
    </div>
  );
}

const DECK = [0, 1, 2, 3, 4];

/**
 * The deck, face down. While `shuffling`, it riffles: cards slide out to either
 * side and back. The ref is the top card, where the deal starts from.
 */
export const TarotDeck = forwardRef<HTMLDivElement, { shuffling: boolean; house?: number | null; size?: 'lg' | 'sm' }>(function TarotDeck(
  { shuffling, house = null, size = 'lg' },
  ref,
) {
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!shuffling || !root.current || reducedMotion()) return;
    const ctx = gsap.context(() => {
      const backs = gsap.utils.toArray<HTMLElement>('[data-back]');
      const tl = gsap.timeline({ repeat: 2 });
      backs.forEach((el, i) => {
        const side = i % 2 ? 1 : -1;
        tl.to(el, { x: side * (14 + i * 4), y: -2 - i, rotation: side * (3 + i * 1.2), duration: 0.19, ease: 'sine.out' }, 0).to(
          el,
          { x: 0, y: 0, rotation: 0, duration: 0.19, ease: 'sine.in' },
          0.19 + i * 0.012,
        );
      });
    }, root);
    return () => ctx.revert();
  }, [shuffling]);
  return (
    <div
      ref={root}
      className={cn('relative aspect-[3/5] shrink-0', size === 'lg' ? 'w-[126px] sm:w-[150px] lg:w-[176px]' : 'w-[104px] md:w-[120px]')}
      role="img"
      aria-label={shuffling ? 'The deck, shuffling' : 'The deck, face down'}
    >
      {DECK.map((i) => {
        // Lower cards sit a little down and to the left, so the pile reads as a pile.
        const offset = (DECK.length - 1 - i) * 2;
        return (
          <div
            key={i}
            ref={i === DECK.length - 1 ? ref : undefined}
            data-back
            className="absolute"
            style={{ left: -offset, right: offset, top: offset, bottom: -offset, zIndex: i }}
          >
            <CardBack house={i === DECK.length - 1 ? house : null} />
          </div>
        );
      })}
    </div>
  );
});

/**
 * Three cards dealt from `from` (the deck's last place) to their own places,
 * then turned over one by one. The deal is drawn from the final layout: if it
 * never runs, the cards simply lie face up where they belong.
 */
export function TarotSpread({ cards, from, house = null, size = 'lg' }: { cards: DrawnCard[]; from: DOMRect | null; house?: number | null; size?: 'lg' | 'sm' }) {
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = root.current;
    if (!el || reducedMotion()) return;
    let timeline: gsap.core.Timeline | undefined;
    const ctx = gsap.context(() => {
      const places = gsap.utils.toArray<HTMLElement>('[data-place]');
      const turns = gsap.utils.toArray<HTMLElement>('[data-turn]');
      timeline = gsap.timeline();
      places.forEach((place, i) => {
        const rect = place.getBoundingClientRect();
        const dx = from ? from.left + from.width / 2 - (rect.left + rect.width / 2) : 0;
        const dy = from ? from.top + from.height / 2 - (rect.top + rect.height / 2) : -28;
        const scale = from && rect.width ? from.width / rect.width : 0.94;
        timeline!.from(place, { x: dx, y: dy, scale, rotation: (1 - i) * 6, duration: 0.72, ease: 'power3.out' }, i * 0.14);
      });
      turns.forEach((turn, i) => {
        timeline!.from(turn, { rotationY: 180, duration: 0.66, ease: 'power2.inOut' }, 0.62 + i * 0.2);
      });
    }, el);
    // Frames stop in a hidden tab; whatever happens, the cards end face up.
    const settle = window.setTimeout(() => timeline?.progress(1), 3600);
    return () => {
      window.clearTimeout(settle);
      ctx.revert();
    };
  }, [cards, from]);

  return (
    <div ref={root} className={cn('mx-auto grid w-full grid-cols-3', size === 'lg' ? 'max-w-[760px] gap-3 sm:gap-6 lg:gap-10' : 'max-w-[560px] gap-3 md:gap-6')}>
      {cards.map((drawn) => (
        <figure key={drawn.position} className="m-0 flex min-w-0 flex-col items-center gap-3">
          <div data-place className={cn('relative w-full [perspective:1100px]', size === 'lg' ? 'max-w-[208px]' : 'max-w-[150px]')}>
            <div data-turn className="relative aspect-[3/5] w-full [transform-style:preserve-3d]">
              <div className="absolute inset-0 [-webkit-backface-visibility:hidden] [backface-visibility:hidden]">
                <CardFace drawn={drawn} />
              </div>
              <div className="absolute inset-0 [-webkit-backface-visibility:hidden] [backface-visibility:hidden] [transform:rotateY(180deg)]">
                <CardBack house={house} />
              </div>
            </div>
          </div>
          <figcaption className="flex min-w-0 flex-col items-center gap-1 text-center">
            <span className="text-[13.5px] font-semibold text-night-muted">{POSITIONS[drawn.position].word}</span>
            <span className={cn('font-display leading-tight text-night-ink [text-wrap:balance]', size === 'lg' ? 'text-[16px] sm:text-[19px] md:text-[21px]' : 'text-[15px] md:text-[17px]')}>
              {drawn.card.name}
            </span>
            {drawn.reversed && (
              <StateLabel kind="test" tone="night" className="text-[13px]">
                Reversed
              </StateLabel>
            )}
          </figcaption>
        </figure>
      ))}
    </div>
  );
}
