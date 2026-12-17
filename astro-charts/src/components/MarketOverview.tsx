import { useState, useEffect, useMemo, useId } from 'react';
import {
  getRawFinancialAstrologyData,
  calculateNatalChart,
  CRYPTO_CHARTS,
  getTransitsToHouses,
  checkNeptuneBubble,
  checkPlutoTransformation,
  getMoonPhase,
} from '../utils/astrology';
import type {
  RawFinancialAstrologyData,
  WeightedIndicators,
  MoonPhaseData,
  BradleySiderograph,
} from '../utils/astrology';
import { analysisApi } from '../utils/api';
import { useServerSignals } from '../hooks/useServerSignals';
import { serverSignalToCardSignal, signalTone } from '../utils/bot-signal';
import { SignalSource } from './SignalSource';
import { UpgradeCard } from './UpgradeCard';
import { retrogradeDetail, bradleyDetail } from '../utils/astro-explain';
import type { HouseDetail } from '../utils/astro-explain';
import { AstroExplainModal } from './ui/AstroExplainModal';
import { PlanetGlyph, SignGlyph } from './ui/Glyph';
import {
  AssetLogo,
  Button,
  Card,
  Collapse,
  Delta,
  Icon,
  Mark,
  NightPanel,
  Page,
  PageHeader,
  Section,
  Segmented,
  Skeleton,
  SkeletonText,
  StateLabel,
  cn,
  type MarkKind,
} from '../redesign/ui';

type Outlook = 'bullish' | 'bearish' | 'neutral' | 'volatile';
type CryptoSymbol = 'BTC' | 'ETH' | 'ZEC' | 'HYPE';

interface MarketOverviewProps {
  generalOnly?: boolean;
  onUpgrade?: () => void;
  onSelectCrypto: (crypto: CryptoSymbol) => void;
  zodiacMode?: 'western' | 'vedic';
  onZodiacModeChange?: (mode: 'western' | 'vedic') => void;
}

interface FinancialAnalysisState {
  rawData: RawFinancialAstrologyData;
  weightedIndicators: WeightedIndicators;
  overallCaution: 'EXTREME' | 'HIGH' | 'MODERATE' | 'LOW';
  summary: string;
  /** When this snapshot was computed — day counts are measured from it, not from render time. */
  computedAt: number;
}

/** The sky's dominant signal: the headline and the one sentence under it. */
const SIGNALS: Record<Outlook, { title: string; desc: string; kind: MarkKind }> = {
  bullish: { title: 'A bullish sky', desc: 'Favorable planetary alignments support upward momentum.', kind: 'up' },
  bearish: { title: 'A bearish sky', desc: 'Restrictive cosmic energy suggests caution.', kind: 'down' },
  volatile: { title: 'A volatile sky', desc: 'Expect sudden moves in either direction.', kind: 'live' },
  neutral: { title: 'A mixed sky', desc: 'Mixed signals, with no strong directional bias.', kind: 'neutral' },
};

const CAUTION: Record<FinancialAnalysisState['overallCaution'], { kind: MarkKind }> = {
  LOW: { kind: 'flow' },
  MODERATE: { kind: 'neutral' },
  HIGH: { kind: 'test' },
  EXTREME: { kind: 'test' },
};

const TONE_KIND: Record<Outlook, MarkKind> = { bullish: 'up', bearish: 'down', volatile: 'live', neutral: 'neutral' };
const IMPACT_KIND: Record<string, MarkKind> = { bullish: 'up', bearish: 'down', volatile: 'live', neutral: 'neutral' };

const ASSETS: ReadonlyArray<{ sym: CryptoSymbol; name: string }> = [
  { sym: 'BTC', name: 'Bitcoin' },
  { sym: 'ETH', name: 'Ethereum' },
  { sym: 'ZEC', name: 'Zcash' },
  { sym: 'HYPE', name: 'Hyperliquid' },
];

const ZODIAC_OPTIONS = [
  { value: 'western' as const, label: 'Western' },
  { value: 'vedic' as const, label: 'Vedic' },
];

// The engine's advice strings carry emoji prefixes; the design has none.
const EMOJI_RE = /[\p{Extended_Pictographic}\uFE0F\u200D]/gu;
const cleanText = (s: string) => s.replace(EMOJI_RE, '').replace(/\s+/g, ' ').trim();
/** Drop the "WAXING GIBBOUS:" prefix — the phase name is already the card title. */
function moonAdvice(m: MoonPhaseData): string {
  const text = cleanText(m.tradingAdvice);
  const prefix = `${m.phaseName.toUpperCase()}:`;
  return text.startsWith(prefix) ? text.slice(prefix.length).trim() : text;
}

const titleCase = (s: string) => s.charAt(0).toUpperCase() + s.slice(1).toLowerCase();
const fmtDate = (d: Date) => d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
/** "WAIT (trend conflict)" → "Wait (trend conflict)": actions read as words, not codes. */
const actionWords = (s: string) => s.charAt(0).toUpperCase() + s.slice(1).toLowerCase();
/** Explain-sheet titles from the engine carry an em dash; the design uses none. */
const plainTitle = (detail: HouseDetail): HouseDetail => ({ ...detail, title: detail.title.replace(/\s+\u2014\s+/g, ': ') });
const daysLabel = (days: number) => `${days} ${days === 1 ? 'day' : 'days'}`;

/* ─── The Moon ─────────────────────────────────────────────────────────────
 * Drawn from the real phase: the lit limb and the terminator follow the
 * illumination, and the near side's seas sit where they are on the Moon
 * (seen from the northern hemisphere): faint on the dark side, clear in the
 * light, with Tycho's rays in the southern highlands. Flat tones, a soft
 * terminator and a fine grain; no glow. */

/** A closed, smooth path through points (Catmull-Rom as cubic Béziers). */
function closedSmoothPath(points: Array<[number, number]>): string {
  const n = points.length;
  let d = `M${points[0][0].toFixed(2)},${points[0][1].toFixed(2)}`;
  for (let i = 0; i < n; i++) {
    const p0 = points[(i - 1 + n) % n];
    const p1 = points[i];
    const p2 = points[(i + 1) % n];
    const p3 = points[(i + 2) % n];
    const c1 = [p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6];
    const c2 = [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6];
    d += ` C${c1[0].toFixed(2)},${c1[1].toFixed(2)} ${c2[0].toFixed(2)},${c2[1].toFixed(2)} ${p2[0].toFixed(2)},${p2[1].toFixed(2)}`;
  }
  return `${d} Z`;
}

/** An irregular, organic outline around an ellipse: the edge of a lunar sea. */
function sea(cx: number, cy: number, rx: number, ry: number, rot: number, seed: number, r: number): string {
  const a = (rot * Math.PI) / 180;
  const pts: Array<[number, number]> = [];
  for (let i = 0; i < 26; i++) {
    const t = (i / 26) * Math.PI * 2;
    const wobble = 1 + 0.11 * Math.sin(3 * t + seed) + 0.07 * Math.sin(5 * t + seed * 1.7) + 0.045 * Math.sin(8 * t + seed * 2.9);
    const x = Math.cos(t) * rx * wobble;
    const y = Math.sin(t) * ry * wobble;
    pts.push([(cx + x * Math.cos(a) - y * Math.sin(a)) * r, (cy + x * Math.sin(a) + y * Math.cos(a)) * r]);
  }
  return closedSmoothPath(pts);
}

const MOON_R = 96;
// cx, cy, rx, ry on a unit disc, rotation, depth (how dark the sea reads)
const MARIA: ReadonlyArray<{ d: string; depth: number }> = [
  { d: sea(-0.63, -0.05, 0.21, 0.4, 12, 1.1, MOON_R), depth: 0.55 }, // Oceanus Procellarum
  { d: sea(-0.3, -0.42, 0.25, 0.2, -18, 2.3, MOON_R), depth: 0.8 }, // Imbrium
  { d: sea(-0.08, -0.73, 0.34, 0.06, -4, 0.7, MOON_R), depth: 0.6 }, // Frigoris
  { d: sea(0.19, -0.37, 0.15, 0.14, 0, 3.1, MOON_R), depth: 0.95 }, // Serenitatis
  { d: sea(0.34, -0.06, 0.18, 0.14, 22, 4.2, MOON_R), depth: 0.85 }, // Tranquillitatis
  { d: sea(0.7, -0.29, 0.1, 0.085, 4, 5.3, MOON_R), depth: 1 }, // Crisium
  { d: sea(0.61, 0.16, 0.1, 0.15, 12, 6.1, MOON_R), depth: 0.75 }, // Fecunditatis
  { d: sea(0.41, 0.3, 0.085, 0.075, 0, 0.4, MOON_R), depth: 0.8 }, // Nectaris
  { d: sea(0.03, -0.18, 0.08, 0.055, 10, 1.9, MOON_R), depth: 0.7 }, // Vaporum
  { d: sea(-0.2, 0.36, 0.15, 0.11, -8, 2.7, MOON_R), depth: 0.7 }, // Nubium
  { d: sea(-0.31, 0.15, 0.07, 0.06, 0, 3.6, MOON_R), depth: 0.6 }, // Cognitum
  { d: sea(-0.5, 0.38, 0.085, 0.08, 0, 4.8, MOON_R), depth: 0.85 }, // Humorum
];
// Small bright craters (Aristarchus, Kepler, Copernicus) and the dark floors of Plato and Grimaldi.
const BRIGHT: ReadonlyArray<[number, number, number]> = [[-0.67, -0.37, 1.7], [-0.52, -0.08, 1.5], [-0.33, -0.14, 2.2]];
const DARK: ReadonlyArray<[number, number, number]> = [[-0.13, -0.77, 2.4], [-0.9, 0.04, 2.9]];
const TYCHO: [number, number] = [-0.16, 0.71];
const TYCHO_RAYS = [-150, -112, -84, -58, -24, 18, 62, 104, 146, 196].map((deg) => {
  const a = (deg * Math.PI) / 180;
  const len = 0.32 + 0.22 * Math.abs(Math.sin(deg * 1.7));
  return `M${TYCHO[0] * MOON_R},${TYCHO[1] * MOON_R} L${(TYCHO[0] + Math.cos(a) * len) * MOON_R},${(TYCHO[1] + Math.sin(a) * len) * MOON_R}`;
}).join(' ');

function MoonDisc({ illumination, waxing, className }: { illumination: number; waxing: boolean; className?: string }) {
  const id = useId().replace(/:/g, '');
  const f = Math.max(0, Math.min(1, illumination / 100));
  const r = MOON_R;
  const rx = Math.max(0.01, Math.abs(2 * f - 1) * r);
  // Lit limb is on the right while waxing, on the left while waning.
  const limbSweep = waxing ? 1 : 0;
  // The terminator bulges away from the lit limb when gibbous, toward it when crescent.
  const termSweep = (f > 0.5) === waxing ? 1 : 0;
  const lit = `M0,${-r} A${r},${r} 0 0 ${limbSweep} 0,${r} A${rx},${r} 0 0 ${termSweep} 0,${-r} Z`;
  const terminator = `M0,${r} A${rx},${r} 0 0 ${termSweep} 0,${-r}`;
  return (
    <svg viewBox="-100 -100 200 200" className={className} aria-hidden="true">
      <defs>
        <clipPath id={`${id}-lit`}>
          <path d={lit} />
        </clipPath>
        <clipPath id={`${id}-disc`}>
          <circle r={r} />
        </clipPath>
        <filter id={`${id}-soft`} x="-10%" y="-10%" width="120%" height="120%">
          <feGaussianBlur stdDeviation="1.6" />
        </filter>
        <filter id={`${id}-shade`} x="-30%" y="-30%" width="160%" height="160%">
          <feGaussianBlur stdDeviation="7" />
        </filter>
        <filter id={`${id}-grain`} x="0" y="0" width="100%" height="100%">
          <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" seed="11" result="noise" />
          <feColorMatrix in="noise" type="matrix" values="0 0 0 0 0.3  0 0 0 0 0.28  0 0 0 0 0.24  0 0 0 0.6 0" />
        </filter>
      </defs>
      {/* The dark side, with the seas just visible by earthshine */}
      <circle r={r} fill="#29214e" />
      <g clipPath={`url(#${id}-disc)`} fill="#211a42" filter={`url(#${id}-soft)`}>
        {MARIA.map((m, i) => <path key={i} d={m.d} />)}
      </g>
      {/* The lit side */}
      <g clipPath={`url(#${id}-lit)`}>
        <circle r={r} fill="#eee7d5" />
        <g filter={`url(#${id}-soft)`}>
          {MARIA.map((m, i) => <path key={i} d={m.d} fill="#c3b693" opacity={0.42 + m.depth * 0.42} />)}
        </g>
        <path d={TYCHO_RAYS} stroke="#fbf7ec" strokeWidth="1" strokeLinecap="round" opacity="0.32" fill="none" />
        {DARK.map(([x, y, cr], i) => <circle key={`d${i}`} cx={x * r} cy={y * r} r={cr} fill="#b7aa86" />)}
        {BRIGHT.map(([x, y, cr], i) => <circle key={`b${i}`} cx={x * r} cy={y * r} r={cr} fill="#f8f3e6" />)}
        <circle cx={TYCHO[0] * r} cy={TYCHO[1] * r} r={3.4} fill="#fdfaf2" stroke="#cdbf9b" strokeWidth="0.9" />
        {/* Low sun along the terminator */}
        <path d={terminator} fill="none" stroke="#a6987a" strokeWidth="16" opacity="0.55" filter={`url(#${id}-shade)`} />
        <rect x={-r} y={-r} width={2 * r} height={2 * r} filter={`url(#${id}-grain)`} opacity="0.2" />
      </g>
      <circle r={r} fill="none" stroke="#3f3573" strokeWidth="1.2" />
    </svg>
  );
}

/* ─── The horizon ──────────────────────────────────────────────────────────
 * The Bradley siderograph's 90 days (30 back, 60 ahead) drawn as the land
 * under the sky: today and the next turning point are marked on the ridge. */
function smoothPath(points: Array<[number, number]>): string {
  if (points.length < 2) return '';
  let d = `M${points[0][0]},${points[0][1]}`;
  for (let i = 0; i < points.length - 1; i++) {
    const p0 = points[i - 1] ?? points[i];
    const p1 = points[i];
    const p2 = points[i + 1];
    const p3 = points[i + 2] ?? p2;
    const c1x = p1[0] + (p2[0] - p0[0]) / 6;
    const c1y = p1[1] + (p2[1] - p0[1]) / 6;
    const c2x = p2[0] - (p3[0] - p1[0]) / 6;
    const c2y = p2[1] - (p3[1] - p1[1]) / 6;
    d += ` C${c1x.toFixed(1)},${c1y.toFixed(1)} ${c2x.toFixed(1)},${c2y.toFixed(1)} ${p2[0].toFixed(1)},${p2[1].toFixed(1)}`;
  }
  return d;
}

function BradleyHorizon({ bradley, now }: { bradley: BradleySiderograph; now: number }) {
  const W = 1000;
  const H = 150;
  // The ridge keeps to the upper band; the land below it always leaves a clear lane for the labels.
  const top = 22;
  const band = 64;
  const pts = bradley.points;
  const shape = useMemo(() => {
    if (pts.length < 3) return null;
    const values = pts.map((p) => p.value);
    const min = Math.min(...values);
    const max = Math.max(...values);
    const span = max - min || 1;
    const xy = pts.map((p, i): [number, number] => [(i / (pts.length - 1)) * W, top + (1 - (p.value - min) / span) * band]);
    const ridge = smoothPath(xy);
    // Today: the point closest to now. The next turning point: the marked point on its date.
    let todayIndex = 0;
    pts.forEach((p, i) => {
      if (Math.abs(p.date.getTime() - now) < Math.abs(pts[todayIndex].date.getTime() - now)) todayIndex = i;
    });
    const next = bradley.nextTurningPoint;
    const nextIndex = next ? pts.findIndex((p) => p.date.toDateString() === next.date.toDateString()) : -1;
    const turns = pts.map((p, i) => (p.isTurningPoint && i !== nextIndex ? i : -1)).filter((i) => i >= 0);
    return { xy, ridge, todayIndex, nextIndex, turns };
  }, [pts, bradley.nextTurningPoint, now]);
  if (!shape) return null;
  const { xy, ridge, todayIndex, nextIndex, turns } = shape;
  const pct = (i: number) => (i / (pts.length - 1)) * 100;
  const next = bradley.nextTurningPoint;
  const todayPct = pct(todayIndex);
  const nextPct = nextIndex >= 0 ? pct(nextIndex) : null;
  // "Today" reads to the left of its mark and the turning point to the right of
  // its own, so the two never meet; near the right edge the second one turns back.
  const nextFlip = nextPct !== null && nextPct > 78;
  const dot = (i: number) => ({ left: `${pct(i)}%`, top: `${(xy[i][1] / H) * 100}%` });

  return (
    <div className="relative -mx-5 -mb-5 md:-mx-11 md:-mb-11" aria-hidden="true">
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" className="block h-[124px] w-full md:h-[188px]">
        <path d={`${ridge} L${W},${H} L0,${H} Z`} fill="#140f28" />
        <path d={ridge} fill="none" stroke="#4a4080" strokeWidth="1.5" vectorEffect="non-scaling-stroke" strokeLinecap="round" />
        <line x1={xy[todayIndex][0]} x2={xy[todayIndex][0]} y1={xy[todayIndex][1]} y2={H} stroke="#6f64a8" strokeWidth="1" strokeDasharray="2 4" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
        {nextIndex >= 0 && (
          <line x1={xy[nextIndex][0]} x2={xy[nextIndex][0]} y1={xy[nextIndex][1]} y2={H} stroke="#8a7440" strokeWidth="1" strokeDasharray="2 4" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
        )}
      </svg>
      {/* Dots and labels are HTML, so they stay round and sharp at any width. */}
      {turns.map((i) => (
        <span key={i} className="absolute size-[5px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#6f64a8]" style={dot(i)} />
      ))}
      <span className="absolute size-[9px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-night-ink" style={dot(todayIndex)} />
      {nextIndex >= 0 && <span className="absolute size-[10px] -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-gold-bright bg-[#140f28]" style={dot(nextIndex)} />}
      <p className="absolute bottom-3 -translate-x-full whitespace-nowrap pr-2.5 text-[13px] font-semibold text-night-ink md:bottom-4 md:text-[14px]" style={{ left: `${todayPct}%` }}>
        Today
      </p>
      {next && nextPct !== null && (
        <p
          className={cn('absolute bottom-3 whitespace-nowrap text-[13px] font-semibold tabular-nums text-gold-bright md:bottom-4 md:text-[14px]', nextFlip ? '-translate-x-full pr-2.5' : 'pl-2.5')}
          style={{ left: `${nextPct}%` }}
        >
          {next.type === 'TROUGH' ? 'Low' : 'High'} · {fmtDate(next.date)}
        </p>
      )}
    </div>
  );
}

/* ─── Pieces ───────────────────────────────────────────────────────────── */

function MarketSkeleton() {
  return (
    <div role="status" aria-label="Reading today’s sky" className="mx-auto flex w-full max-w-[1120px] flex-col gap-14 pb-10 md:gap-20">
      <Skeleton className="h-10 w-[60%] max-w-[420px] md:h-14" />
      <div className="h-[420px] rounded-[26px] bg-night p-5 md:rounded-[32px] md:p-11">
        <Skeleton tone="night" className="h-12 w-[55%] max-w-[420px]" />
        <SkeletonText tone="night" lines={2} className="mt-5 max-w-[460px]" />
      </div>
    </div>
  );
}

/** One coin's card: the bot's action, its lean, and where the signal comes from. */
function CoinCard({
  sym,
  name,
  sunSign,
  action,
  outlook,
  score,
  bullish,
  bearish,
  loading,
  footer,
  onOpen,
}: {
  sym: CryptoSymbol;
  name: string;
  sunSign?: string;
  action: string;
  outlook: Outlook;
  score: number | null;
  bullish?: number;
  bearish?: number;
  loading: boolean;
  footer: React.ReactNode;
  onOpen: () => void;
}) {
  // "Wait (trend conflict)": the word leads, the reason sits beside it in small type.
  const [, word = action, reason] = /^(.*?)\s*\((.*)\)$/.exec(action) ?? [];
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-label={`${name}: ${action}. Open its chart`}
      className="group flex h-full w-[80%] min-w-[248px] shrink-0 snap-start flex-col gap-5 rounded-[24px] border border-line bg-vellum p-5 text-left transition-colors duration-200 hover:border-line-strong md:w-auto md:min-w-0 md:p-6"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex min-w-0 flex-col">
          <span className="flex items-center gap-2 text-[17px] font-semibold text-ink">
            <AssetLogo symbol={sym} size={18} className="text-ink-2" />
            {sym}
          </span>
          <span className="text-[15px] text-ink-muted">{name}</span>
        </div>
        {sunSign && (
          <span className="mt-0.5 flex items-center gap-1.5 whitespace-nowrap text-[14px] text-ink-muted">
            <span aria-hidden="true"><SignGlyph sign={sunSign} size={15} /></span>
            {sunSign} Sun
          </span>
        )}
      </div>
      <div className="flex flex-col gap-1.5">
        {loading ? (
          <>
            <Skeleton className="h-9 w-28" />
            <Skeleton className="h-4 w-24" />
            <Skeleton className="h-4 w-40" />
          </>
        ) : (
          <>
            <p className="flex min-w-0 items-baseline gap-2.5">
              <Mark kind={TONE_KIND[outlook]} className="self-center" />
              <span className="font-display text-[28px] leading-tight text-ink">{word}</span>
              {reason && <span className="min-w-0 truncate text-[14px] text-ink-muted">{reason}</span>}
            </p>
            <p className="text-[15px] text-ink-2">
              {score === null ? (
                <span className="text-ink-muted">Scores unavailable</span>
              ) : (
                <span className="inline-flex items-baseline gap-1.5">
                  Bias <Delta value={score} digits={Number.isInteger(score) ? 0 : 1} suffix="" />
                </span>
              )}
            </p>
            {bullish !== undefined && bearish !== undefined && (
              <p className="text-[14px] tabular-nums text-ink-muted">
                Bullish <span className="font-semibold text-gold-ink">+{Math.round(bullish)}</span> · Bearish <span className="font-semibold text-rose-ink">−{Math.round(bearish)}</span>
              </p>
            )}
          </>
        )}
      </div>
      {/* The footer starts at the same height in every card (a missing line does not shift it); the arrow keeps the corner. */}
      <div className="flex flex-1 justify-between gap-3">
        <div className="min-w-0">{footer}</div>
        <Icon name="chevronRight" size={20} className="mb-0.5 shrink-0 self-end text-ink-muted transition-colors group-hover:text-violet-ink" />
      </div>
    </button>
  );
}

/* ─── The screen ───────────────────────────────────────────────────────── */

export function MarketOverview({ onSelectCrypto, zodiacMode = 'western', onZodiacModeChange, generalOnly = false, onUpgrade }: MarketOverviewProps) {
  // TODO(redesign): unlocked by the mock. The mock member is Pro, so generalOnly is false and the bot feed is on.
  const bot = useServerSignals([], 60_000, !generalOnly);
  const [financialAnalysis, setFinancialAnalysis] = useState<FinancialAnalysisState | null>(null);
  const [analysisError, setAnalysisError] = useState(false);
  const [analysisLoading, setAnalysisLoading] = useState(true);
  // Bumped every minute so the moon phase, transits and scores are recomputed.
  const [refreshTick, setRefreshTick] = useState(0);

  const [btcTransitScore, setBtcTransitScore] = useState<number>(0);
  const [btcOutlookFromApi, setBtcOutlookFromApi] = useState<Outlook>('neutral');
  const [ethTransitScore, setEthTransitScore] = useState<number>(0);
  const [ethOutlookFromApi, setEthOutlookFromApi] = useState<Outlook>('neutral');
  const [zecTransitScore, setZecTransitScore] = useState<number>(0);
  const [zecOutlookFromApi, setZecOutlookFromApi] = useState<Outlook>('neutral');
  const [hypeTransitScore, setHypeTransitScore] = useState<number>(0);
  const [hypeOutlookFromApi, setHypeOutlookFromApi] = useState<Outlook>('neutral');

  const [showAdvanced, setShowAdvanced] = useState(true);
  const [btcNeptuneBubble, setBtcNeptuneBubble] = useState<ReturnType<typeof checkNeptuneBubble> | null>(null);
  const [ethNeptuneBubble, setEthNeptuneBubble] = useState<ReturnType<typeof checkNeptuneBubble> | null>(null);
  const [btcPlutoTransform, setBtcPlutoTransform] = useState<ReturnType<typeof checkPlutoTransformation> | null>(null);
  const [ethPlutoTransform, setEthPlutoTransform] = useState<ReturnType<typeof checkPlutoTransformation> | null>(null);

  useEffect(() => {
    const refreshInterval = setInterval(() => {
      setRefreshTick(t => t + 1);
    }, 60000);
    return () => clearInterval(refreshInterval);
  }, []);

  // eslint-disable-next-line react-hooks/exhaustive-deps -- the tick is the point: recompute the phase every minute
  const moonPhase = useMemo(() => getMoonPhase(), [refreshTick]);

  const cryptoCharts = useMemo(() => {
    if (generalOnly) return null;
    return {
      BTC: calculateNatalChart(CRYPTO_CHARTS.BTC.birthDate, CRYPTO_CHARTS.BTC.latitude, CRYPTO_CHARTS.BTC.longitude),
      ETH: calculateNatalChart(CRYPTO_CHARTS.ETH.birthDate, CRYPTO_CHARTS.ETH.latitude, CRYPTO_CHARTS.ETH.longitude),
      ZEC: calculateNatalChart(CRYPTO_CHARTS.ZEC.birthDate, CRYPTO_CHARTS.ZEC.latitude, CRYPTO_CHARTS.ZEC.longitude),
      HYPE: calculateNatalChart(CRYPTO_CHARTS.HYPE.birthDate, CRYPTO_CHARTS.HYPE.latitude, CRYPTO_CHARTS.HYPE.longitude),
    };
  }, [generalOnly]);

  useEffect(() => {
    let alive = true;
    const rawData = getRawFinancialAstrologyData();
    setAnalysisLoading(true);
    setAnalysisError(false);

    setFinancialAnalysis({
      rawData,
      computedAt: Date.now(),
      weightedIndicators: {
        indicators: [],
        totalBullishWeight: 0,
        totalBearishWeight: 0,
        totalVolatileWeight: 0,
        netScore: 0,
        dominantSignal: 'NEUTRAL',
      },
      overallCaution: 'LOW',
      summary: 'Loading...',
    });

    const fetchWeightedAnalysis = async () => {
      try {
        // The server computes the sky; it reads only these two display hints.
        const apiInput = {
          fibonacciPlanetary: rawData.fibonacciPlanetary ? {
            activeFibSignals: rawData.fibonacciPlanetary.activeFibSignals,
            fibConfluence: rawData.fibonacciPlanetary.fibConfluence,
          } : undefined,
          bradleySiderograph: rawData.bradleySiderograph ? {
            nearTurningPoint: rawData.bradleySiderograph.nextTurningPoint ? rawData.bradleySiderograph.nextTurningPoint.daysAway <= 7 : false,
          } : undefined,
        };

        const response = await analysisApi.calculateWeightedAnalysis(apiInput);
        if (!alive) return;

        if (response.success && response.weightedIndicators) {
          setFinancialAnalysis({
            rawData,
            computedAt: Date.now(),
            weightedIndicators: response.weightedIndicators,
            overallCaution: response.overallCaution || 'LOW',
            summary: response.summary || '',
          });
        } else setAnalysisError(true);
      } catch (error) {
        if (!alive) return;
        setAnalysisError(true);
        console.error('Failed to fetch weighted analysis:', error);
      } finally {
        if (alive) setAnalysisLoading(false);
      }
    };

    fetchWeightedAnalysis();

    // Free membership never calculates or requests individual asset scores.
    if (generalOnly || !cryptoCharts) return () => { alive = false; };

    const btcChartTransits = getTransitsToHouses(cryptoCharts.BTC, [2, 8, 11], CRYPTO_CHARTS.BTC.currentLatitude, CRYPTO_CHARTS.BTC.currentLongitude);
    const ethChartTransits = getTransitsToHouses(cryptoCharts.ETH, [2, 8, 11], CRYPTO_CHARTS.ETH.currentLatitude, CRYPTO_CHARTS.ETH.currentLongitude);

    const btcAspects = btcChartTransits.flatMap(t => t.aspectsToNatal);
    const ethAspects = ethChartTransits.flatMap(t => t.aspectsToNatal);

    const plutoStatus = rawData.retrogradeStatus.find(r => r.planet === 'Pluto');
    const plutoLongitude = plutoStatus ? (plutoStatus as { longitude?: number }).longitude || 300 : 300;

    setBtcNeptuneBubble(checkNeptuneBubble(btcAspects));
    setEthNeptuneBubble(checkNeptuneBubble(ethAspects));
    setBtcPlutoTransform(checkPlutoTransformation(btcAspects, plutoLongitude));
    setEthPlutoTransform(checkPlutoTransformation(ethAspects, plutoLongitude));

    // ── SINGLE BATCH CALL: fetch all crypto scores from backend at once ──
    const fetchTransitScores = async () => {
      if (bot.authenticated) return;
      try {
        // The server scores each asset's own chart against the account's saved one.
        const assetEntries = Object.keys(CRYPTO_CHARTS)
          .filter(sym => ['BTC', 'ETH', 'ZEC', 'HYPE'].includes(sym))
          .map(symbol => ({ symbol }));

        const batchResult = await analysisApi.calculateNatalTransitScoreBatch({
          assets: assetEntries,
          zodiac: zodiacMode,
        });

        if (batchResult.success && batchResult.results) {
          const setters: Record<string, { score: (v: number) => void; outlook: (v: Outlook) => void }> = {
            BTC: { score: setBtcTransitScore, outlook: setBtcOutlookFromApi },
            ETH: { score: setEthTransitScore, outlook: setEthOutlookFromApi },
            ZEC: { score: setZecTransitScore, outlook: setZecOutlookFromApi },
            HYPE: { score: setHypeTransitScore, outlook: setHypeOutlookFromApi },
          };

          for (const [coin, { score: setter, outlook: outlookSetter }] of Object.entries(setters)) {
            const result = batchResult.results[coin];
            if (result?.success) {
              setter(Math.max(-100, Math.min(100, result.transitScore || 0)));
              outlookSetter((result.outlook || 'neutral') as Outlook);
            }
          }
        }
      } catch (error) {
        console.error('Failed to fetch transit scores:', error);
      }
    };

    fetchTransitScores();
    return () => { alive = false; };
  }, [cryptoCharts, refreshTick, zodiacMode, bot.authenticated, generalOnly]);

  // Click-to-explain modal for retrogrades and the Bradley siderograph
  const [detail, setDetail] = useState<HouseDetail | null>(null);

  if (!financialAnalysis) return <MarketSkeleton />;

  const { rawData, weightedIndicators, overallCaution, summary, computedAt } = financialAnalysis;
  const signal = weightedIndicators.dominantSignal.toLowerCase() as Outlook;
  const sig = SIGNALS[signal] ?? SIGNALS.neutral;

  const assetRows: Record<CryptoSymbol, { outlook: Outlook; score: number }> = {
    BTC: { outlook: btcOutlookFromApi, score: btcTransitScore },
    ETH: { outlook: ethOutlookFromApi, score: ethTransitScore },
    ZEC: { outlook: zecOutlookFromApi, score: zecTransitScore },
    HYPE: { outlook: hypeOutlookFromApi, score: hypeTransitScore },
  };

  const upcoming = rawData.majorConjunctions.upcoming.slice(0, 3);
  const eclipse = rawData.eclipseData;
  const voc = rawData.voidOfCourseMoon;
  const bradley = rawData.bradleySiderograph;
  const specialActive =
    btcNeptuneBubble?.isBubbleRisk || ethNeptuneBubble?.isBubbleRisk ||
    btcPlutoTransform?.isTransformationActive || ethPlutoTransform?.isTransformationActive;
  const openBradley = () => bradley && setDetail(bradleyDetail(bradley.currentValue, bradley.trend, bradley.nextTurningPoint ?? undefined));

  const waxing = moonPhase.lunarAge < 29.53 / 2;
  const nextLunation = moonPhase.daysUntilFullMoon < moonPhase.daysUntilNewMoon
    ? `Full moon in ${daysLabel(Math.round(moonPhase.daysUntilFullMoon))}`
    : `New moon in ${daysLabel(Math.round(moonPhase.daysUntilNewMoon))}`;

  const weights = [
    { key: 'Bullish', value: weightedIndicators.totalBullishWeight, bar: 'bg-gold', mark: 'up' as MarkKind, ink: 'text-gold-ink' },
    { key: 'Bearish', value: weightedIndicators.totalBearishWeight, bar: 'bg-rose', mark: 'down' as MarkKind, ink: 'text-rose-ink' },
    { key: 'Volatile', value: weightedIndicators.totalVolatileWeight, bar: 'bg-violet', mark: 'live' as MarkKind, ink: 'text-violet-ink' },
  ];
  const weightTotal = weights.reduce((sum, w) => sum + w.value, 0);
  const caution = CAUTION[overallCaution] ?? CAUTION.LOW;
  const analysisReady = !analysisLoading && !analysisError;

  return (
    <Page className="gap-10 md:gap-12">
      <PageHeader
        title="Market overview"
        lead={generalOnly ? 'See the day’s market reading, Moon phase and upcoming dates.' : undefined}
        aside={
          // TODO(redesign): unlocked by the mock. The zodiac choice shows for Pro members.
          !generalOnly && (
            <div className="flex flex-col items-start gap-2 md:items-end">
              <Segmented label="Zodiac" options={ZODIAC_OPTIONS} value={zodiacMode} onChange={(mode) => onZodiacModeChange?.(mode)} />
              {zodiacMode === 'vedic' && (
                <p className="max-w-[340px] text-[14px] leading-snug text-ink-muted md:text-right">
                  Sidereal zodiac · Lahiri ayanamsa · whole-sign houses · scoring by classical gochara from the natal Moon
                </p>
              )}
            </div>
          )
        }
      />

      {/* ── Today's sky: the market's lean, the Moon, and the Bradley horizon ── */}
      <NightPanel data-settle role="region" aria-label="Today’s sky">
        <div className="grid items-center gap-6 md:grid-cols-[minmax(0,1fr)_auto] md:gap-10">
          <div className="flex min-w-0 flex-col gap-4">
            {analysisError ? (
              <div role="alert" className="flex max-w-[480px] flex-col items-start gap-4">
                <h2 className="font-display text-[32px] leading-[1.08] text-night-ink md:text-[44px]">The market reading did not load</h2>
                <p className="text-[17px] leading-relaxed text-night-ink-2">The Moon and the indicators below still hold. Try the reading again.</p>
                <Button variant="night" icon="refresh" onClick={() => setRefreshTick(t => t + 1)}>Try again</Button>
              </div>
            ) : analysisLoading ? (
              <div role="status" aria-label="Reading the market climate" className="flex flex-col gap-4">
                <Skeleton tone="night" className="h-11 w-[78%] max-w-[420px] md:h-[62px]" />
                <Skeleton tone="night" className="h-5 w-[70%] max-w-[380px]" />
                <Skeleton tone="night" className="mt-3 h-4 w-40" />
              </div>
            ) : (
              <>
                <h2 className="font-display text-[40px] leading-[1.04] text-night-ink md:text-[62px]">{sig.title}</h2>
                <p className="max-w-[40ch] text-[17px] leading-relaxed text-night-ink-2 md:text-[19px]">{sig.desc}</p>
                <p className="mt-2 inline-flex items-baseline gap-2.5 text-[15px] text-night-ink-2">
                  Context score
                  <Delta value={weightedIndicators.netScore} digits={Number.isInteger(weightedIndicators.netScore) ? 0 : 1} suffix="" tone="night" className="text-[17px]" />
                </p>
              </>
            )}
          </div>

          {/* Tonight's Moon, drawn in its real phase */}
          <figure className="flex items-center gap-4 md:w-[214px] md:flex-col md:items-center md:text-center xl:w-[360px] xl:flex-row xl:gap-5 xl:text-left">
            <MoonDisc illumination={moonPhase.illumination} waxing={waxing} className="size-20 shrink-0 md:size-[136px] xl:size-[154px]" />
            <figcaption className="flex min-w-0 flex-col gap-1">
              <p className="font-display text-[24px] leading-tight text-night-ink md:text-[26px]">{titleCase(moonPhase.phaseName)}</p>
              <p className="text-[15px] tabular-nums text-night-ink-2">{Math.round(moonPhase.illumination)}% illuminated · in {moonPhase.moonSign}</p>
              <p className="text-[15px] text-night-muted">{nextLunation}</p>
            </figcaption>
          </figure>
        </div>

        {/* The Moon's advice, then the Bradley horizon under the whole sky */}
        <div className="mt-6 flex flex-col gap-3 border-t border-white/15 pt-5 md:flex-row md:items-center md:justify-between md:gap-8">
          <p className="max-w-[58ch] text-[16px] leading-relaxed text-night-ink-2 md:text-[17px]">{moonAdvice(moonPhase)}</p>
          {bradley && (
            <Button variant="text" iconEnd="info" onClick={openBradley} className="shrink-0 self-start text-night-ink-2 hover:text-night-ink md:self-auto">
              Bradley siderograph
            </Button>
          )}
        </div>
        {bradley && <BradleyHorizon bradley={bradley} now={computedAt} />}
      </NightPanel>

      {/* ── The four coins ── */}
      {/* TODO(redesign): unlocked by the mock. Asset outlooks are Pro. */}
      {!generalOnly && (
        <Section
          title="Coin outlook"
          actions={
            <Button variant="text" iconEnd="chevronRight" onClick={() => onSelectCrypto('BTC')}>
              View charts
            </Button>
          }
        >
          <div className="rd-noscrollbar -mx-4 flex snap-x snap-mandatory scroll-px-4 gap-4 overflow-x-auto px-4 pb-1 sm:-mx-6 sm:scroll-px-6 sm:px-6 md:mx-0 md:grid md:grid-cols-2 md:gap-5 md:overflow-visible md:px-0 md:pb-0 xl:grid-cols-4">
            {ASSETS.map(({ sym, name }) => {
              const selected = bot.signals[sym] ? serverSignalToCardSignal(bot.signals[sym]) : undefined;
              const outlook = bot.authenticated ? signalTone(selected) : assetRows[sym].outlook;
              const score = bot.authenticated ? selected?.bullish !== undefined ? selected.direction : null : assetRows[sym].score;
              const action = bot.authenticated ? selected?.action ? actionWords(selected.action) : 'Signal unavailable' : titleCase(outlook);
              return (
                <CoinCard
                  key={sym}
                  sym={sym}
                  name={name}
                  sunSign={cryptoCharts?.[sym].sun.sign}
                  action={action}
                  outlook={outlook}
                  score={score}
                  bullish={bot.authenticated ? selected?.bullish : undefined}
                  bearish={bot.authenticated ? selected?.bearish : undefined}
                  loading={bot.authenticated && bot.loading && !selected}
                  footer={bot.authenticated ? <SignalSource signal={selected} /> : null}
                  onOpen={() => onSelectCrypto(sym)}
                />
              );
            })}
          </div>

          {/* Special indicators: only when a Neptune bubble or a Pluto transformation is flagged */}
          {specialActive && (
            <Card className="flex flex-col gap-4">
              <h3 className="font-display text-[24px] leading-tight text-ink">Special indicators</h3>
              <ul className="flex flex-col gap-3 text-[16px] text-ink-2">
                {btcNeptuneBubble?.isBubbleRisk && (
                  <li className="flex items-center gap-3"><Mark kind="test" />BTC · Neptune bubble risk: {titleCase(btcNeptuneBubble.bubbleStrength)}</li>
                )}
                {ethNeptuneBubble?.isBubbleRisk && (
                  <li className="flex items-center gap-3"><Mark kind="test" />ETH · Neptune bubble risk: {titleCase(ethNeptuneBubble.bubbleStrength)}</li>
                )}
                {btcPlutoTransform?.isTransformationActive && (
                  <li className="flex items-center gap-3"><Mark kind="down" />BTC · Pluto transformation active</li>
                )}
                {ethPlutoTransform?.isTransformationActive && (
                  <li className="flex items-center gap-3"><Mark kind="down" />ETH · Pluto transformation active</li>
                )}
              </ul>
            </Card>
          )}
        </Section>
      )}

      {/* ── Advanced indicators (open by default) ── */}
      <Section
        title="Advanced indicators"
        actions={
          <Button variant="text" chevron aria-expanded={showAdvanced} aria-controls="mk-advanced" onClick={() => setShowAdvanced(!showAdvanced)}>
            {showAdvanced ? 'Hide' : 'Show'}
          </Button>
        }
      >
        <Collapse open={showAdvanced} id="mk-advanced">
          <div className="flex flex-col gap-5 md:gap-6">
            {/* Caution: the takeaway of the weighted reading */}
            {analysisReady && (
              <Card className="flex flex-col gap-4 md:flex-row md:items-start md:gap-10">
                <div className="flex shrink-0 flex-col gap-1 md:w-[220px]">
                  <h3 className="text-[15px] font-semibold text-ink-muted">Caution</h3>
                  <p className="flex items-center gap-3 font-display text-[30px] leading-tight text-ink">
                    <Mark kind={caution.kind} />
                    {titleCase(overallCaution)}
                  </p>
                </div>
                <p className="max-w-[62ch] text-[17px] leading-relaxed text-ink-2 md:pt-1">{cleanText(summary)}</p>
              </Card>
            )}

            {/* Retrogrades: each planet opens what its motion means for markets */}
            <Card className="flex flex-col gap-4">
              <h3 className="font-display text-[24px] leading-tight text-ink">Retrogrades</h3>
              <ul className="-mx-2 grid grid-cols-2 gap-1 sm:grid-cols-4 xl:grid-cols-8">
                {rawData.retrogradeStatus.map((r, i) => (
                  <li key={i} className="min-w-0">
                    <button
                      type="button"
                      onClick={() => setDetail(plainTitle(retrogradeDetail(r.planet, r.isRetrograde)))}
                      aria-label={`${r.planet} ${r.isRetrograde ? 'retrograde' : 'direct'}: what it means for markets`}
                      className="flex w-full flex-col items-start gap-2 rounded-[16px] px-2 py-3 text-left transition-colors hover:bg-violet-wash"
                    >
                      <span aria-hidden="true" className={r.isRetrograde ? 'text-rose-ink' : 'text-ink'}>
                        <PlanetGlyph name={r.planet} size={24} strokeWidth={1.6} />
                      </span>
                      <span className="text-[16px] font-semibold text-ink">{r.planet}</span>
                      <StateLabel kind={r.isRetrograde ? 'test' : 'flow'} className="text-[14px]">
                        {r.isRetrograde ? 'Retrograde' : 'Direct'}
                      </StateLabel>
                    </button>
                  </li>
                ))}
              </ul>
            </Card>

            {/* Eclipse / Moon course / Bradley / conjunctions: four readings that line up */}
            <div className="grid gap-5 sm:grid-cols-2 md:gap-6 xl:grid-cols-4">
              <Card className="flex flex-col gap-2">
                <h3 className="text-[15px] font-semibold text-ink-muted">Eclipse season</h3>
                <p className="font-display text-[26px] leading-tight text-ink">{eclipse.isEclipseSeason ? 'Active now' : 'Not now'}</p>
                {eclipse.nearestEclipse && (
                  <p className="text-[15px] leading-relaxed text-ink-2">
                    Nearest: {titleCase(eclipse.nearestEclipse.type)} · {fmtDate(eclipse.nearestEclipse.date)}{' '}
                    <span className="tabular-nums text-ink-muted">({daysLabel(Math.round(Math.abs(eclipse.proximity)))} {eclipse.proximity < 0 ? 'ago' : 'away'})</span>
                  </p>
                )}
              </Card>

              <Card className="flex flex-col gap-2">
                <h3 className="text-[15px] font-semibold text-ink-muted">Void of course moon</h3>
                <p className={cn('font-display text-[26px] leading-tight', voc.isVOC ? 'text-rose-ink' : 'text-ink')}>
                  {voc.isVOC ? 'Void of course' : 'Moon active'}
                </p>
                <p className="flex flex-wrap items-center gap-x-1.5 text-[15px] leading-relaxed text-ink-2">
                  <span aria-hidden="true"><SignGlyph sign={voc.currentMoonSign} size={15} /></span>
                  Moon in {voc.currentMoonSign}
                  {voc.isVOC && voc.durationMinutes !== undefined && (
                    <> · enters {voc.nextSign} in <span className="tabular-nums">
                      {voc.durationMinutes >= 60 ? `${Math.round(voc.durationMinutes / 60)}h` : `${voc.durationMinutes}min`}
                    </span></>
                  )}
                </p>
                <p className="mt-auto pt-2 text-[14px] leading-relaxed text-ink-muted">{cleanText(voc.tradingAdvice)}</p>
              </Card>

              {bradley && (
                <button
                  type="button"
                  onClick={openBradley}
                  aria-label={`Bradley siderograph: ${bradley.currentValue.toFixed(1)}, ${bradley.trend.toLowerCase()}${bradley.nextTurningPoint ? `, next ${bradley.nextTurningPoint.type === 'TROUGH' ? 'low' : 'high'} in ${daysLabel(bradley.nextTurningPoint.daysAway)}` : ''}. What it means`}
                  className="group flex min-w-0 flex-col gap-2 rounded-[24px] border border-line bg-vellum p-5 text-left transition-colors duration-200 hover:border-line-strong md:p-7"
                >
                  <span className="flex w-full items-center justify-between gap-3">
                    <span className="text-[15px] font-semibold text-ink-muted">Bradley siderograph</span>
                    <Icon name="info" size={18} className="text-ink-muted transition-colors group-hover:text-violet-ink" />
                  </span>
                  <span className="font-display text-[26px] leading-tight text-ink">
                    <span className="tabular-nums">{bradley.currentValue.toFixed(1)}</span> · {titleCase(bradley.trend)}
                  </span>
                  {bradley.nextTurningPoint && (
                    <span className="text-[15px] leading-relaxed text-ink-2">
                      Next {bradley.nextTurningPoint.type === 'TROUGH' ? 'low' : 'high'}: {daysLabel(bradley.nextTurningPoint.daysAway)}
                    </span>
                  )}
                </button>
              )}

              <Card className="flex flex-col gap-2">
                <h3 className="text-[15px] font-semibold text-ink-muted">Upcoming conjunctions</h3>
                {upcoming.length > 0 ? (
                  <>
                    <ul className="flex flex-col gap-2.5">
                      {upcoming.map((c, i) => {
                        const daysUntil = Math.round((c.date.getTime() - computedAt) / (1000 * 60 * 60 * 24));
                        const pair = c.planets.split(/\s*[-–/]\s*/);
                        return (
                          <li key={i} className="flex flex-col">
                            <span className={cn('flex flex-wrap items-center gap-x-1.5', i === 0 ? 'font-display text-[22px] leading-tight text-ink' : 'text-[15px] font-semibold text-ink')}>
                              {pair.length === 2 ? (
                                <>
                                  <span aria-hidden="true"><PlanetGlyph name={pair[0]} size={i === 0 ? 20 : 16} /></span>{pair[0]}
                                  <span className="px-0.5 text-ink-muted">and</span>
                                  <span aria-hidden="true"><PlanetGlyph name={pair[1]} size={i === 0 ? 20 : 16} /></span>{pair[1]}
                                </>
                              ) : c.planets}
                            </span>
                            <span className="text-[15px] tabular-nums text-ink-2">
                              {fmtDate(c.date)} <span className="text-ink-muted">· in {daysLabel(daysUntil)}</span>
                            </span>
                          </li>
                        );
                      })}
                    </ul>
                    <p className="mt-auto pt-2 text-[14px] leading-relaxed text-ink-muted">{cleanText(upcoming[0].marketImpact)}</p>
                  </>
                ) : (
                  <>
                    <p className="font-display text-[26px] leading-tight text-ink">None soon</p>
                    <p className="text-[15px] leading-relaxed text-ink-2">No major conjunctions in the next two years.</p>
                  </>
                )}
              </Card>
            </div>

            {/* Key indicators: the balance of the weights, then the five that weigh most */}
            <Card className="flex flex-col gap-6">
              <div className="flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between lg:gap-10">
                <h3 className="font-display text-[24px] leading-tight text-ink">Key indicators</h3>
                {analysisReady && weightTotal > 0 && (
                  <div className="flex min-w-0 flex-col gap-2.5 lg:w-[460px]">
                    <div className="flex h-2.5 gap-[3px] overflow-hidden rounded-full" role="img" aria-label={weights.map((w) => `${w.key} ${w.value}`).join(', ')}>
                      {weights.filter((w) => w.value > 0).map((w) => (
                        <span key={w.key} className={cn('h-full', w.bar)} style={{ width: `${(w.value / weightTotal) * 100}%` }} />
                      ))}
                    </div>
                    <p className="flex flex-wrap gap-x-5 gap-y-1 text-[14px] tabular-nums">
                      {weights.map((w) => (
                        <StateLabel key={w.key} kind={w.mark}>
                          <span className="text-ink-2">{w.key}</span> <span className={w.ink}>{w.value}</span>
                        </StateLabel>
                      ))}
                    </p>
                  </div>
                )}
              </div>
              {analysisReady && weightedIndicators.indicators.length > 0 ? (
                <ul className="grid gap-x-10 gap-y-5 md:grid-cols-2">
                  {weightedIndicators.indicators.slice(0, 5).map((ind, i) => (
                    <li key={i} className="flex gap-3">
                      <Mark kind={IMPACT_KIND[ind.impact.toLowerCase()] ?? 'neutral'} className="mt-[7px]" />
                      <div className="flex min-w-0 flex-col gap-0.5">
                        <p className="text-[16px] font-semibold text-ink">
                          {ind.indicator}
                          <span className="ml-2 text-[14px] font-semibold text-ink-muted">{titleCase(ind.impact)}</span>
                        </p>
                        <p className="text-[15px] leading-relaxed text-ink-2">{cleanText(ind.description)}</p>
                      </div>
                    </li>
                  ))}
                </ul>
              ) : analysisLoading ? (
                <SkeletonText lines={4} />
              ) : (
                <p className="text-[16px] text-ink-muted">The weighted indicators appear here once the market reading loads.</p>
              )}
            </Card>
          </div>
        </Collapse>
      </Section>

      {generalOnly && <UpgradeCard onUpgrade={onUpgrade} title="Read each asset with Markets">Signals, birth charts and transits of each asset. This overview stays free.</UpgradeCard>}

      {/* Click-to-explain sheet */}
      {detail && (
        <AstroExplainModal
          title={detail.title}
          subtitle={detail.subtitle}
          sections={detail.sections}
          onClose={() => setDetail(null)}
        />
      )}
    </Page>
  );
}
