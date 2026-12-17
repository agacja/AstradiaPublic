import { cn } from '../../redesign/ui';

/**
 * The marks Friends & synastry needs that the toolkit's set does not have yet,
 * drawn the toolkit's way: a filled twin of its star (the Top 8), and the
 * aspect marks for synastry. (TODO(redesign): fold a filled star into ICONS.)
 */
function Svg({ d, size = 20, className, fill = false, label }: { d: string; size?: number; className?: string; fill?: boolean; label?: string }) {
  return (
    <svg
      viewBox="0 0 20 20"
      width={size}
      height={size}
      fill={fill ? 'currentColor' : 'none'}
      stroke="currentColor"
      strokeWidth={1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={cn('shrink-0', className)}
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      focusable="false"
    >
      <path d={d} />
    </svg>
  );
}

const STAR = 'M10 3.2l2 4.3 4.6.5-3.4 3.1 1 4.6-4.2-2.4-4.2 2.4 1-4.6-3.4-3.1 4.6-.5Z';

/** The Top 8 star: an outline, filled once the friend is in your Top 8. */
export const StarIcon = ({ filled, ...props }: { filled?: boolean; size?: number; className?: string }) => <Svg d={STAR} fill={filled} {...props} />;

/* ─── Aspect marks ─────────────────────────────────────────────────────────
   Drawn in the planet glyphs' -10..10 box with their 1.8 stroke, so a
   "Venus trine Mars" key reads as one family of marks. */

const circle = (cx: number, cy: number, r: number) => `M${cx - r},${cy} a${r},${r} 0 1 0 ${2 * r},0 a${r},${r} 0 1 0 ${-2 * r},0`;
const ASPECT_PATHS: Record<string, string> = {
  conjunction: `${circle(-2.2, 2.2, 4.2)} M0.9,-0.9 L6.6,-6.6`,
  opposition: `${circle(-4.6, 4.6, 2.4)} ${circle(4.6, -4.6, 2.4)} M-2.9,2.9 L2.9,-2.9`,
  trine: 'M0,-6.6 L6.8,5.4 H-6.8 Z',
  square: 'M-5.6,-5.6 H5.6 V5.6 H-5.6 Z',
  sextile: 'M-6.8,0 H6.8 M-3.4,-5.9 L3.4,5.9 M3.4,-5.9 L-3.4,5.9',
};

export function AspectMark({ aspect, size = 14, className }: { aspect: string; size?: number; className?: string }) {
  const d = ASPECT_PATHS[aspect.toLowerCase()];
  return (
    <svg width={size} height={size} viewBox="-10 -10 20 20" className={cn('shrink-0', className)} aria-hidden="true" focusable="false">
      {d ? (
        <path d={d} fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" />
      ) : (
        <circle r={2.4} fill="currentColor" />
      )}
    </svg>
  );
}
