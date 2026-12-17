// Interactive bot-vs-hold equity curves for the Backtest screen.
// Two windows, matching the backtest infographic's semantics exactly:
//   "Reused validation" — a FRESH simulation over the last 30% of history
//   "Full history"  — every day of data (includes calibration years)
// Both start from a $10,000 deposit; x = time, y = balance. Monthly dots mark
// ~30-day boundaries; the crosshair tooltip shows both balances and that
// month's bot PnL. Zoom/pan are native (drag + wheel), double-click resets.
// Data: src/data/public-curves/<SYM>.json — one rounded point per month, written
// by `npm run export:public-curves` from the private daily research curves.
// The daily files must never be imported here: day-level bot-versus-hold values
// reveal the simulated position for every day.
//
// REDESIGN: the strategy is the violet line, buy and hold a quiet dashed line,
// and the gap between them is tinted gold where the strategy was ahead and
// rose where holding was ahead (a series primitive, so zoom and pan still work).
import { useEffect, useRef, useState } from 'react';
import { createChart, ColorType, CrosshairMode, LineSeries, LineStyle, PriceScaleMode, createSeriesMarkers } from 'lightweight-charts';
import type { IChartApi, ISeriesApi, ISeriesPrimitive, IPrimitivePaneRenderer, IPrimitivePaneView, SeriesAttachedParameter, Time, LineData, SeriesMarker } from 'lightweight-charts';
import type { ReactNode } from 'react';
import { AssetLogo, AssetWatermark, cn, Panel, Section, Segmented, Skeleton, StateLabel, Switch, type SegmentOption } from '../redesign/ui';
import { PlanetGlyph } from './ui/Glyph';

const DEPOSIT = 10_000;
// Palette (REDESIGN.md): the strategy is the brand's own violet; holding is the
// muted ink, dashed, so the two read apart without colour too.
const BOT_COLOR = '#5646d1';
const HOLD_COLOR = '#6a6490';
const GRID = '#ece8f8';
const TEXT_MUTED = '#6a6490';
const AHEAD = 'rgba(214, 152, 20, 0.17)';
const BEHIND = 'rgba(200, 69, 90, 0.13)';
const WINDOW_TINT = 'rgba(86, 70, 209, 0.055)';
const FONT = "system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', sans-serif";

interface CurvePoint { t: string; bot: number; hold: number }
interface CurveFile {
  scoringVersion?: string;
  symbol: string;
  generated: string;
  days: number;
  oosStartDate: string;
  full: CurvePoint[];
  test: CurvePoint[];
}

// Lazy per-asset loading — only the selected asset's file is fetched (vite
// code-splits glob imports).
const curveModules = import.meta.glob('../data/public-curves/*.json');

// Commodities carry their ruling planet, drawn with the app's own glyphs.
const ASSETS: Array<{ symbol: string; name: string; label: string; planet?: string }> = [
  { symbol: 'DOGE', name: 'Dogecoin', label: 'DOGE' },
  { symbol: 'BTC', name: 'Bitcoin', label: 'BTC' },
  { symbol: 'ETH', name: 'Ethereum', label: 'ETH' },
  { symbol: 'SOL', name: 'Solana', label: 'SOL' },
  { symbol: 'ZEC', name: 'Zcash', label: 'ZEC' },
  { symbol: 'HYPE', name: 'Hyperliquid', label: 'HYPE' },
  { symbol: 'GOLD', name: 'gold', label: 'Gold', planet: 'Sun' },
  { symbol: 'SILVER', name: 'silver', label: 'Silver', planet: 'Moon' },
  { symbol: 'OIL', name: 'crude oil', label: 'Oil', planet: 'Neptune' },
];

const fmtUSD = (v: number) =>
  v >= 1_000_000 ? `$${(v / 1_000_000).toFixed(2)}M`
  : v >= 100_000 ? `$${Math.round(v / 1000)}k`
  : v >= 10_000 ? `$${(v / 1000).toFixed(1)}k`
  : `$${v.toLocaleString('en-US', { maximumFractionDigits: 0 })}`;

const fmtPct = (v: number) => `${v >= 0 ? '+' : '−'}${Math.abs(v) >= 100 ? Math.round(Math.abs(v)).toLocaleString('en-US') : Math.abs(v).toFixed(1)}%`;

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const fmtMonth = (iso: string) => {
  const [y, m] = iso.split('-').map(Number);
  return y && m ? `${MONTHS[m - 1]} ${y}` : iso;
};

// Default a window to log scale when either series runs past 6× — on linear,
// a 20× hold line visually flattens a 3× bot line to the floor (ZEC's melt-up
// made the bot's +231% look dead). The manual toggle still overrides.
const needsLog = (pts: CurvePoint[]): boolean => {
  if (pts.length < 2) return false;
  const b0 = pts[0].bot, h0 = pts[0].hold;
  let m = 1;
  for (const p of pts) m = Math.max(m, p.bot / b0, p.hold / h0);
  return m >= 6;
};

function useNarrow() {
  const query = '(max-width: 767px)';
  const [narrow, setNarrow] = useState(() => typeof window !== 'undefined' && window.matchMedia(query).matches);
  useEffect(() => {
    const mq = window.matchMedia(query);
    const on = () => setNarrow(mq.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return narrow;
}

// ── the gap between the two lines ────────────────────────────────────────────
type DrawTarget = Parameters<IPrimitivePaneRenderer['draw']>[0];

/** Tints the area between the strategy and holding lines (gold where the
 *  strategy leads, rose where it trails) and, optionally, shades the stretch
 *  from `markFrom` to the end (the last 30% inside the full history). */
class GapBand implements ISeriesPrimitive<Time> {
  private chart: IChartApi | null = null;
  private series: ISeriesApi<'Line'> | null = null;
  private readonly views: IPrimitivePaneView[];
  private readonly markTime: Time | null;
  private readonly bot: LineData<Time>[];
  private readonly hold: LineData<Time>[];

  constructor(bot: LineData<Time>[], hold: LineData<Time>[], markFrom?: string) {
    this.bot = bot;
    this.hold = hold;
    // The window's first day is rarely a point of this series: take the first
    // point on or after it.
    this.markTime = markFrom ? bot.find((p) => String(p.time) >= markFrom)?.time ?? null : null;
    const renderer: IPrimitivePaneRenderer = { draw: () => {}, drawBackground: (target) => this.draw(target) };
    this.views = [{ zOrder: () => 'bottom', renderer: () => renderer }];
  }

  attached({ chart, series }: SeriesAttachedParameter<Time>) {
    this.chart = chart as IChartApi;
    this.series = series as ISeriesApi<'Line'>;
  }

  detached() {
    this.chart = null;
    this.series = null;
  }

  paneViews() {
    return this.views;
  }

  private draw(target: DrawTarget) {
    const chart = this.chart, series = this.series;
    if (!chart || !series) return;
    target.useMediaCoordinateSpace(({ context: ctx, mediaSize }) => {
      const ts = chart.timeScale();
      if (this.markTime !== null) {
        const x = ts.timeToCoordinate(this.markTime);
        if (x !== null && x < mediaSize.width) {
          ctx.fillStyle = WINDOW_TINT;
          ctx.fillRect(Math.max(0, x), 0, mediaSize.width - Math.max(0, x), mediaSize.height);
        }
      }
      const pts = this.bot.map((b, i) => {
        const x = ts.timeToCoordinate(b.time);
        const yb = series.priceToCoordinate(b.value);
        const yh = series.priceToCoordinate(this.hold[i].value);
        return x === null || yb === null || yh === null ? null : { x, yb, yh };
      });
      const shape = (colour: string, corners: Array<[number, number]>) => {
        ctx.fillStyle = colour;
        ctx.beginPath();
        corners.forEach(([x, y], k) => (k ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
        ctx.closePath();
        ctx.fill();
      };
      for (let i = 0; i < pts.length - 1; i++) {
        const a = pts[i], b = pts[i + 1];
        if (!a || !b) continue;
        // y grows downwards: the strategy is ahead where its line sits higher.
        const da = a.yh - a.yb, db = b.yh - b.yb;
        if ((da >= 0 && db >= 0) || (da <= 0 && db <= 0)) {
          shape(da + db >= 0 ? AHEAD : BEHIND, [[a.x, a.yb], [b.x, b.yb], [b.x, b.yh], [a.x, a.yh]]);
        } else {
          const t = da / (da - db);
          const cx = a.x + (b.x - a.x) * t, cy = a.yb + (b.yb - a.yb) * t;
          shape(da > 0 ? AHEAD : BEHIND, [[a.x, a.yb], [cx, cy], [a.x, a.yh]]);
          shape(db > 0 ? AHEAD : BEHIND, [[cx, cy], [b.x, b.yb], [b.x, b.yh]]);
        }
      }
    });
  }
}

/** A short drawn line in a series' style, for the legend. */
function LineSwatch({ color, dashed }: { color: string; dashed?: boolean }) {
  return (
    <svg width="26" height="8" aria-hidden="true" className="shrink-0">
      <line x1="2" y1="4" x2="24" y2="4" stroke={color} strokeWidth={dashed ? 2 : 3} strokeLinecap="round" strokeDasharray={dashed ? '4 4' : undefined} />
    </svg>
  );
}

function Change({ value }: { value: number }) {
  const flat = Math.abs(value) < 0.05;
  const up = value > 0;
  return (
    <span className={cn('inline-flex items-center gap-1 font-semibold tabular-nums', flat ? 'text-ink-muted' : up ? 'text-gold-ink' : 'text-rose-ink')}>
      <span aria-hidden="true" className="text-[0.7em]">{flat ? '•' : up ? '▲' : '▼'}</span>
      {flat ? '0%' : fmtPct(value)}
    </span>
  );
}

interface Hover { time: string; bot: number; hold: number; x: number; month?: number }

// ── one chart instance ───────────────────────────────────────────────────────
export function CurveChart({ points, defaultLog, height = 280, strategyLabel = 'Archived simulation', holdLabel = 'Buy and hold', markFrom, symbol, header }: {
  points: CurvePoint[];
  defaultLog: boolean;
  height?: number;
  strategyLabel?: string;
  holdLabel?: string;
  /** Shade the stretch from this date to the end (e.g. the last 30%). */
  markFrom?: string;
  /** The asset whose faded mark sits behind the header (crypto only). */
  symbol?: string;
  /** A line above the outcomes, inside the same header. */
  header?: ReactNode;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const chartRef = useRef<IChartApi | null>(null);
  const [log, setLog] = useState(defaultLog);
  const [hover, setHover] = useState<Hover | null>(null);
  const [width, setWidth] = useState(0);

  useEffect(() => {
    const el = containerRef.current;
    if (!el || points.length < 2) return;

    // Rebase both series to the deposit at the window's first day.
    const bot0 = points[0].bot, hold0 = points[0].hold;
    const botData: LineData<Time>[] = points.map(p => ({ time: p.t as Time, value: (p.bot / bot0) * DEPOSIT }));
    const holdData: LineData<Time>[] = points.map(p => ({ time: p.t as Time, value: (p.hold / hold0) * DEPOSIT }));

    // Month boundaries → dots on the bot line + per-month PnL for the tooltip.
    // monthPnl[month] = bot change from previous month's last close.
    const lastIdxOfMonth = new Map<string, number>();
    points.forEach((p, i) => lastIdxOfMonth.set(p.t.slice(0, 7), i));
    const monthKeys = [...lastIdxOfMonth.keys()].sort();
    const monthPnl = new Map<string, number>();
    monthKeys.forEach((m, k) => {
      const endVal = botData[lastIdxOfMonth.get(m)!].value;
      const startVal = k === 0 ? DEPOSIT : botData[lastIdxOfMonth.get(monthKeys[k - 1])!].value;
      monthPnl.set(m, (endVal / startVal - 1) * 100);
    });

    const chart = createChart(el, {
      autoSize: true,
      layout: {
        background: { type: ColorType.Solid, color: 'transparent' },
        textColor: TEXT_MUTED,
        fontSize: 12,
        fontFamily: FONT,
        attributionLogo: false,
      },
      grid: { vertLines: { visible: false }, horzLines: { color: GRID } },
      crosshair: {
        mode: CrosshairMode.Magnet,
        vertLine: { color: '#a79fcb', width: 1, style: LineStyle.Dashed, labelVisible: false },
        horzLine: { visible: false, labelVisible: false },
      },
      rightPriceScale: {
        borderVisible: false,
        mode: log ? PriceScaleMode.Logarithmic : PriceScaleMode.Normal,
        scaleMargins: { top: 0.1, bottom: 0.08 },
      },
      timeScale: { borderColor: '#e6e0f5', timeVisible: false },
      localization: { priceFormatter: fmtUSD },
      // Vertical swipes scroll the page on phones; horizontal ones pan.
      handleScroll: { mouseWheel: true, pressedMouseMove: true, horzTouchDrag: true, vertTouchDrag: false },
      handleScale: true,
    });
    chartRef.current = chart;

    const hold = chart.addSeries(LineSeries, {
      color: HOLD_COLOR, lineWidth: 2, lineStyle: LineStyle.Dashed, priceLineVisible: false,
      lastValueVisible: true, crosshairMarkerRadius: 4, crosshairMarkerBorderColor: '#fdfcff',
    });
    hold.setData(holdData);

    const bot = chart.addSeries(LineSeries, {
      color: BOT_COLOR, lineWidth: 3, priceLineVisible: false,
      lastValueVisible: true, crosshairMarkerRadius: 5, crosshairMarkerBorderColor: '#fdfcff',
    });
    bot.setData(botData);
    bot.attachPrimitive(new GapBand(botData, holdData, markFrom));

    // Monthly dots (identity carried by the line color; dots are rhythm only —
    // numbers live in the tooltip, never printed on every point).
    const markers: SeriesMarker<Time>[] = monthKeys.slice(0, -1).map(m => ({
      time: points[lastIdxOfMonth.get(m)!].t as Time,
      position: 'inBar', shape: 'circle', color: BOT_COLOR, size: 0.4,
    }));
    createSeriesMarkers(bot, markers);

    // Crosshair: date · strategy $ · hold $ · that month's strategy change.
    const onMove = (param: Parameters<Parameters<IChartApi['subscribeCrosshairMove']>[0]>[0]) => {
      if (!param.time || !param.point || param.point.x < 0) { setHover(null); return; }
      const b = param.seriesData.get(bot) as LineData<Time> | undefined;
      const h = param.seriesData.get(hold) as LineData<Time> | undefined;
      if (!b || !h) { setHover(null); return; }
      const time = String(param.time);
      setHover({ time, bot: b.value, hold: h.value, x: param.point.x, month: monthPnl.get(time.slice(0, 7)) });
    };
    chart.subscribeCrosshairMove(onMove);

    // Fit the whole window with a little room on the left, so the first date
    // on the time axis is never cut by the chart's edge.
    const fit = () => chart.timeScale().setVisibleLogicalRange({ from: -(0.8 + points.length * 0.025), to: points.length - 0.6 });
    fit();

    // Double-click anywhere on the chart resets the zoom and the price scale
    // (the library itself only resets from the axes).
    const reset = () => {
      fit();
      chart.priceScale('right').applyOptions({ autoScale: true });
    };
    el.addEventListener('dblclick', reset);

    // Fit again once the chart has its real width.
    let fitted = false;
    let disposed = false;
    const observer = new ResizeObserver(() => {
      setWidth(el.clientWidth);
      if (!fitted && el.clientWidth > 0) {
        fitted = true;
        requestAnimationFrame(() => !disposed && fit());
      }
    });
    observer.observe(el);

    return () => {
      disposed = true;
      observer.disconnect();
      el.removeEventListener('dblclick', reset);
      chart.unsubscribeCrosshairMove(onMove);
      chartRef.current = null;
      chart.remove();
    };
    // The scale mode is applied below without rebuilding the chart.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [points, height, strategyLabel, holdLabel, markFrom]);

  useEffect(() => {
    chartRef.current?.priceScale('right').applyOptions({ mode: log ? PriceScaleMode.Logarithmic : PriceScaleMode.Normal });
  }, [log]);

  const last = points[points.length - 1];
  const bot0 = points[0]?.bot ?? 1, hold0 = points[0]?.hold ?? 1;
  const botEnd = last ? (last.bot / bot0) * DEPOSIT : DEPOSIT;
  const holdEnd = last ? (last.hold / hold0) * DEPOSIT : DEPOSIT;
  const botShown = hover?.bot ?? botEnd;
  const holdShown = hover?.hold ?? holdEnd;
  const when = hover ? `in ${fmtMonth(hover.time)}` : `since ${fmtMonth(points[0]?.t ?? '')}`;
  const ahead = botEnd >= holdEnd;

  // The tooltip sits beside the crosshair, on whichever side has room.
  const tipWidth = 196;
  const tipLeft = hover ? (hover.x + 16 + tipWidth > width ? Math.max(4, hover.x - 16 - tipWidth) : hover.x + 16) : 0;

  return (
    <div className="flex flex-col gap-5">
      {/* The header: the asset's faded mark behind, the outcomes in front. */}
      <div className="relative isolate flex flex-col gap-6">
      <AssetWatermark symbol={symbol} />
      {header && <div className="relative">{header}</div>}
      {/* The two outcomes double as the legend; they follow the crosshair.
          One grid, filled column by column, so each row lines up across both. */}
      <div className="relative grid grid-flow-col grid-cols-2 grid-rows-[auto_auto_auto] gap-x-6 gap-y-1.5 md:max-w-[640px]">
        {[
          { label: strategyLabel, color: BOT_COLOR, dashed: false, value: botShown },
          { label: holdLabel, color: HOLD_COLOR, dashed: true, value: holdShown },
        ].flatMap((s) => [
          <p key={`${s.label}-l`} className="flex items-start gap-2 text-[15px] font-semibold leading-snug text-ink-2">
            <span className="mt-[7px]"><LineSwatch color={s.color} dashed={s.dashed} /></span>
            {s.label}
          </p>,
          <p key={`${s.label}-v`} className="mt-1 font-display text-[36px] leading-none lining-nums tabular-nums text-ink md:text-[46px]">{fmtUSD(s.value)}</p>,
          <p key={`${s.label}-c`} className="flex flex-wrap items-baseline gap-x-2 text-[14px] text-ink-muted">
            <Change value={(s.value / DEPOSIT - 1) * 100} />
            <span>{when}</span>
          </p>,
        ])}
      </div>

      <div className="relative flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
        <StateLabel kind={ahead ? 'up' : 'down'} className="text-[15px]">
          {ahead ? 'The strategy finished ahead of holding' : 'Holding finished ahead of the strategy'}
        </StateLabel>
        <Switch checked={log} onChange={setLog} label="Log scale" className="w-[150px]" />
      </div>
      </div>

      <div ref={containerRef} className="relative -mx-1 select-none" style={{ height }}>
        {hover && (
          <div
            aria-hidden="true"
            className="pointer-events-none absolute top-2 z-[3] flex flex-col gap-1.5 rounded-[14px] border border-line bg-vellum px-3.5 py-3 text-[13.5px] leading-snug shadow-pop"
            style={{ left: tipLeft, width: tipWidth }}
          >
            <p className="font-semibold text-ink">{fmtMonth(hover.time)}</p>
            <p className="flex items-center gap-2 text-ink-2"><LineSwatch color={BOT_COLOR} /><span className="flex-1">Strategy</span><b className="tabular-nums text-ink">{fmtUSD(hover.bot)}</b></p>
            <p className="flex items-center gap-2 text-ink-2"><LineSwatch color={HOLD_COLOR} dashed /><span className="flex-1">Holding</span><b className="tabular-nums text-ink">{fmtUSD(hover.hold)}</b></p>
            {hover.month !== undefined && (
              <p className="flex items-center justify-between gap-2 text-ink-muted">This month <Change value={hover.month} /></p>
            )}
          </div>
        )}
      </div>

      <ul className="flex flex-wrap gap-x-6 gap-y-2 text-[14px] text-ink-2" aria-label="Shading">
        <li className="inline-flex items-center gap-2"><span aria-hidden="true" className="size-3.5 rounded-[4px] bg-[rgba(192,138,18,0.3)]" />Strategy ahead</li>
        <li className="inline-flex items-center gap-2"><span aria-hidden="true" className="size-3.5 rounded-[4px] bg-[rgba(200,69,90,0.24)]" />Holding ahead</li>
        {markFrom && <li className="inline-flex items-center gap-2"><span aria-hidden="true" className="size-3.5 rounded-[4px] bg-[rgba(86,70,209,0.14)]" />The last 30%, from {fmtMonth(markFrom)}</li>}
      </ul>
    </div>
  );
}

/** Nine assets as one radio group that wraps on narrow screens instead of
 *  scrolling under the panel's edge. Arrow keys move the choice. */
function AssetPicker({ value, onChange }: { value: string; onChange: (symbol: string) => void }) {
  const group = useRef<HTMLDivElement>(null);
  const move = (step: number) => {
    const i = ASSETS.findIndex((a) => a.symbol === value);
    const next = ASSETS[(i + step + ASSETS.length) % ASSETS.length];
    onChange(next.symbol);
    requestAnimationFrame(() => group.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  };
  return (
    <div
      ref={group}
      role="radiogroup"
      aria-label="Asset"
      className="grid grid-cols-3 gap-1 rounded-[14px] bg-mist p-1 md:flex md:w-fit md:flex-wrap"
      onKeyDown={(event) => {
        if (event.key === 'ArrowRight' || event.key === 'ArrowDown') { event.preventDefault(); move(1); }
        else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') { event.preventDefault(); move(-1); }
      }}
    >
      {ASSETS.map((a) => {
        const on = a.symbol === value;
        return (
          <button
            key={a.symbol}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            onClick={() => onChange(a.symbol)}
            className={cn(
              'inline-flex min-h-11 items-center justify-center gap-1.5 whitespace-nowrap rounded-[10px] px-3 text-[15px] font-semibold transition-colors duration-200 md:min-h-10 md:px-4',
              on ? 'bg-vellum text-ink shadow-[0_1px_2px_rgb(31_26_61_/_0.08)]' : 'text-ink-muted hover:text-ink',
            )}
          >
            {a.planet ? <PlanetGlyph name={a.planet} size={15} strokeWidth={1.7} /> : <AssetLogo symbol={a.symbol} size={16} />}
            {a.label}
          </button>
        );
      })}
    </div>
  );
}

type Window = 'test' | 'full';
const WINDOWS: SegmentOption<Window>[] = [
  { value: 'test', label: 'Last 30%' },
  { value: 'full', label: 'Full history' },
];

function CurvesSkeleton({ height }: { height: number }) {
  return (
    <div role="status" aria-label="Loading the curves" className="flex flex-col gap-5">
      <div className="grid grid-cols-2 gap-6 md:max-w-[620px]">
        {[0, 1].map((i) => (
          <div key={i} className="flex flex-col gap-2.5">
            <Skeleton className="h-4 w-32" />
            <Skeleton className="h-9 w-36 md:h-11" />
            <Skeleton className="h-3.5 w-28" />
          </div>
        ))}
      </div>
      <Skeleton className="h-6 w-64" />
      <div style={{ height }} className="animate-skeleton rounded-[18px] bg-haze" aria-hidden="true" />
    </div>
  );
}

// ── the section: asset picker + two windows ──────────────────────────────────
export function EquityCurves() {
  const [symbol, setSymbol] = useState('DOGE');
  const [windowKind, setWindowKind] = useState<Window>('test');
  const [data, setData] = useState<CurveFile | null>(null);
  const [error, setError] = useState(false);
  const narrow = useNarrow();
  const height = narrow ? 280 : 380;

  useEffect(() => {
    let cancelled = false;
    setData(null); setError(false);
    const key = `../data/public-curves/${symbol}.json`;
    const loader = curveModules[key];
    if (!loader) { setError(true); return; }
    loader().then(mod => {
      if (!cancelled) setData(((mod as { default?: CurveFile }).default ?? mod) as CurveFile);
    }).catch(() => { if (!cancelled) setError(true); });
    return () => { cancelled = true; };
  }, [symbol]);

  const asset = ASSETS.find((a) => a.symbol === symbol) ?? ASSETS[0];
  const points = data ? (windowKind === 'test' ? data.test : data.full) : [];
  const first = points[0]?.t, final = points[points.length - 1]?.t;

  return (
    <Section>
      <Panel className="flex flex-col gap-8">
        <div className="flex flex-col gap-3 2xl:flex-row 2xl:items-center 2xl:justify-between">
          <AssetPicker value={symbol} onChange={setSymbol} />
          <Segmented options={WINDOWS} value={windowKind} onChange={setWindowKind} label="Time window" className="self-start 2xl:self-auto" />
        </div>

        {error ? (
          <div className="flex min-h-[280px] flex-col items-start justify-center gap-2 rounded-[20px] bg-violet-wash p-6">
            <p className="font-display text-[26px] leading-tight text-ink">No saved curve for {symbol} yet</p>
            <p className="max-w-[52ch] text-[16px] leading-relaxed text-ink-2">Its history appears here once the research export includes it. Pick another asset above.</p>
          </div>
        ) : !data ? (
          <CurvesSkeleton height={height} />
        ) : (
          <div className="flex flex-col gap-6">
            <CurveChart
              key={`${symbol}-${windowKind}`}
              points={points}
              defaultLog={needsLog(points)}
              height={height}
              markFrom={windowKind === 'full' ? data.test[0]?.t : undefined}
              symbol={symbol}
              header={
                <p className="max-w-[62ch] text-[17px] leading-relaxed text-ink-2 [text-wrap:pretty]">
                  {asset.name.charAt(0).toUpperCase() + asset.name.slice(1)}, {fmtMonth(first ?? '')} to {fmtMonth(final ?? '')}.{' '}
                  {windowKind === 'test'
                    ? 'The last 30% of the history. The legacy rules were chosen with it in view, so read it as reused validation, not an untouched test.'
                    : 'Every month of data, the calibration years included.'}
                </p>
              }
            />
            <p className="text-[14px] leading-relaxed text-ink-muted">
              {data.scoringVersion ? `Research model: ${data.scoringVersion}.` : 'Legacy model archive, not the revised scoring engine.'}{' '}
              Historical fee assumptions; not live bot performance. One point per month, rounded.{' '}
              <span className="hidden md:inline">Drag to pan, scroll to zoom, double-click to reset.</span>
              <span className="md:hidden">Swipe sideways to pan, pinch to zoom.</span>
            </p>
          </div>
        )}
      </Panel>
    </Section>
  );
}
