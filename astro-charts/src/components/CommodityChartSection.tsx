import { fmtCoord, fmtGenesisDate, fmtGenesisTime } from '../utils/market-format';
import { useState, useMemo, useEffect, useRef, type KeyboardEvent } from 'react';
import { NatalChartWheel } from './NatalChartWheel';
import { TransitTracker } from './TransitTracker';
import { CommodityRealTimeChart } from './CommodityRealTimeChart';
import { getAllMids } from '../lib/hyperliquid';
import { COMMODITY_FEED } from '../utils/commodity-feed';
import type { CommoditySymbol } from '../utils/commodity-feed';
import { WeightedOutlook } from './WeightedOutlook';
import { AstroExplainModal } from './ui/AstroExplainModal';
import { PlanetGlyph, SignGlyph } from './ui/Glyph';
import { calculateNatalChart, COMMODITY_CHARTS, getPersonalizedFibonacciReport } from '../utils/astrology';
import type { NatalChart, PersonalizedFibonacciReport, PersonalizedFibAspect } from '../utils/astrology';
import { financialHouseReading, FINANCIAL_HOUSE_DEEP } from '../utils/astro-explain';
import type { FinancialHouseReading } from '../utils/astro-explain';
import type { AssetType } from '../utils/api';
import { Button, Collapse, Disclosure, Icon, Meter, NightPanel, Page, PageHeader, Panel, ReadMore, Section, Skeleton, StateLabel, cn, refresh, type MarkKind } from '../redesign/ui';

type CommodityType = CommoditySymbol;

const COMMODITY_ORDER: CommodityType[] = ['GOLD', 'SILVER', 'OIL'];
const MONEY_HOUSES_LIST = [2, 8, 11];
const HOUSE_THEME: Record<number, string> = { 2: 'Money', 8: 'Shared money', 11: 'Gains' };

// Map commodity type to asset type for API
const COMMODITY_TO_ASSET_TYPE: Record<CommodityType, AssetType> = {
  GOLD: 'gold',
  SILVER: 'silver',
  OIL: 'oil',
};

interface CommodityChartSectionProps {
  initialCommodity?: CommodityType;
}

/** The engine's strings carry Unicode planet glyphs; the design never shows them.
 *  A glyph already followed by its name is dropped; a lone glyph becomes its name. */
const GLYPH_NAMES: Record<string, string> = {
  '☉': 'Sun', '☽': 'Moon', '☿': 'Mercury', '♀': 'Venus', '♂': 'Mars', '♃': 'Jupiter', '♄': 'Saturn', '♅': 'Uranus', '♆': 'Neptune', '♇': 'Pluto',
};
function stripGlyphs(s: string): string {
  return s
    .replace(/[\u2600-\u26FF](?:\uFE0E|\uFE0F)?\s*(\p{L}+)?/gu, (match: string, word: string | undefined) => {
      const name = GLYPH_NAMES[match.charAt(0)];
      if (!name) return word ? `${word}` : '';
      return word === name ? name : word ? `${name} ${word}` : name;
    })
    .replace(/\uFE0E|\uFE0F/g, '')
    .replace(/\s{2,}/g, ' ')
    .replace(/\s+([.,])/g, '$1')
    .trim();
}
/** "GOLDEN RATIO: rest" → "Golden ratio: rest". */
const calmCaps = (s: string) => s.replace(/^([A-Z][A-Z\s]+):/, (_, head: string) => `${head.charAt(0)}${head.slice(1).toLowerCase()}:`);
const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1).toLowerCase();

const formatTilePrice = (p: number | undefined) =>
  p === undefined ? 'No price' : p >= 1000 ? `$${p.toLocaleString('en-US', { maximumFractionDigits: 0 })}` : `$${p.toFixed(2)}`;

/* ─── The lifelines ─────────────────────────────────────────────────────────
 * Each market drawn as a line from its first day of trading to today, on one
 * shared time axis: silver since 1933, gold since 1974, oil since 1983. The
 * lines are the picker; the chosen one is drawn in violet. */
const AXIS_START = 1930;
const AXIS_TICKS = [1940, 1960, 1980, 2000];
const LIFELINE_GRID = 'grid grid-cols-[96px_minmax(0,1fr)_76px] items-center gap-x-3 sm:grid-cols-[150px_minmax(0,1fr)_112px] sm:gap-x-6 lg:grid-cols-[210px_minmax(0,1fr)_140px] lg:gap-x-10';

function Lifelines({
  selected,
  onSelect,
  prices,
  pricesLoaded,
  suns,
}: {
  selected: CommodityType;
  onSelect: (sym: CommodityType) => void;
  prices: Partial<Record<CommodityType, number>>;
  /** False until the first price request answers: a price still to come shows as a skeleton. */
  pricesLoaded: boolean;
  suns: Record<CommodityType, string>;
}) {
  const list = useRef<HTMLDivElement>(null);
  const now = new Date();
  const axisEnd = now.getUTCFullYear() + now.getUTCMonth() / 12;
  const at = (year: number) => ((year - AXIS_START) / (axisEnd - AXIS_START)) * 100;
  const onKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.key === 'ArrowDown' || event.key === 'ArrowRight' ? 1 : event.key === 'ArrowUp' || event.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = COMMODITY_ORDER[(COMMODITY_ORDER.indexOf(selected) + step + COMMODITY_ORDER.length) % COMMODITY_ORDER.length];
    onSelect(next);
    requestAnimationFrame(() => list.current?.querySelector<HTMLElement>(`#commodity-tab-${next}`)?.focus());
  };

  return (
    <div className="flex flex-col gap-1">
      {/* The shared time axis */}
      <div aria-hidden="true" className={cn(LIFELINE_GRID, 'px-3 sm:px-5')}>
        <span />
        <div className="relative h-5 text-[13px] tabular-nums text-ink-muted">
          {AXIS_TICKS.map((year) => (
            <span key={year} className={cn('absolute -translate-x-1/2', (year === 1960 || year === 2000) && 'hidden sm:inline')} style={{ left: `${at(year)}%` }}>
              <span className="hidden sm:inline">{year}</span>
              <span className="sm:hidden">’{String(year).slice(2)}</span>
            </span>
          ))}
          <span className="absolute right-0 font-semibold text-ink-2">Today</span>
        </div>
        <span />
      </div>

      <div ref={list} role="tablist" aria-label="Commodity" aria-orientation="vertical" onKeyDown={onKey} className="flex flex-col gap-1">
        {COMMODITY_ORDER.map((sym) => {
          const on = sym === selected;
          const data = COMMODITY_CHARTS[sym];
          const born = data.birthDate.getUTCFullYear() + data.birthDate.getUTCMonth() / 12;
          const start = at(born);
          return (
            <button
              key={sym}
              id={`commodity-tab-${sym}`}
              type="button"
              role="tab"
              aria-selected={on}
              aria-controls="commodity-live"
              aria-label={`${sym === 'OIL' ? 'Crude oil' : data.name}, ${formatTilePrice(prices[sym])}, ${suns[sym]} Sun, first traded ${fmtGenesisDate(data.birthDate)}`}
              tabIndex={on ? 0 : -1}
              onClick={() => onSelect(sym)}
              className={cn(
                LIFELINE_GRID,
                'group rounded-[18px] px-3 py-3.5 text-left transition-colors duration-200 sm:px-5 sm:py-4',
                on ? 'bg-vellum' : 'hover:bg-mist',
              )}
            >
              <span className="flex min-w-0 flex-col">
                <span className={cn('truncate font-display text-[20px] leading-tight sm:text-[24px]', on ? 'text-ink' : 'text-ink-2 group-hover:text-ink')}>
                  {sym === 'OIL' ? 'Crude oil' : data.name}
                </span>
                <span className="flex min-w-0 items-center gap-1.5 text-[13px] text-ink-muted sm:text-[14px]">
                  <span aria-hidden="true"><SignGlyph sign={suns[sym]} size={14} /></span>
                  <span className="truncate">{suns[sym]}<span className="hidden sm:inline"> Sun</span></span>
                </span>
              </span>

              {/* The line of its life: first trade → today */}
              <span className="relative h-11" aria-hidden="true">
                <span
                  className={cn('absolute top-[30px] h-[3px] rounded-full transition-colors duration-200', on ? 'bg-violet' : 'bg-line-strong group-hover:bg-[#c4b9ec]')}
                  style={{ left: `${start}%`, right: 0 }}
                />
                <span
                  className={cn('absolute top-[31.5px] size-3 -translate-x-1/2 -translate-y-1/2 rounded-full', on ? 'bg-violet' : 'border-2 border-[#b7aee0] bg-paper group-hover:bg-mist')}
                  style={{ left: `${start}%` }}
                />
                <span className="absolute right-0 top-[31.5px] size-[7px] -translate-y-1/2 translate-x-1/2 rounded-full bg-current text-ink-muted" />
                <span
                  className={cn('absolute top-1 whitespace-nowrap text-[13px] font-semibold tabular-nums sm:text-[14px]', on ? 'text-violet-ink' : 'text-ink-muted')}
                  style={{ left: `${start}%` }}
                >
                  {data.birthDate.getUTCFullYear()}
                </span>
              </span>

              {prices[sym] === undefined && !pricesLoaded ? (
                <Skeleton className="ml-auto h-[18px] w-14 sm:h-[22px] sm:w-20" />
              ) : prices[sym] === undefined ? (
                <span className="text-right text-[14px] text-ink-muted">No price</span>
              ) : (
                <span className={cn('text-right font-display text-[18px] leading-tight tabular-nums sm:text-[22px]', on ? 'text-ink' : 'text-ink-2')}>
                  {formatTilePrice(prices[sym])}
                </span>
              )}
            </button>
          );
        })}
      </div>
    </div>
  );
}

/* ─── The screen ───────────────────────────────────────────────────────── */

export function CommodityChartSection({ initialCommodity }: CommodityChartSectionProps) {
  const [selectedCommodity, setSelectedCommodity] = useState<CommodityType>(initialCommodity || 'GOLD');
  const [lastRefresh, setLastRefresh] = useState<number>(Date.now());
  const [tilePrices, setTilePrices] = useState<Partial<Record<CommodityType, number>>>({});
  const [pricesLoaded, setPricesLoaded] = useState(false);
  const swapped = useRef<HTMLDivElement>(null);
  const firstSelection = useRef(true);

  // Auto-refresh every 60 seconds
  useEffect(() => {
    const refreshInterval = setInterval(() => {
      setLastRefresh(Date.now());
    }, 60000);
    return () => clearInterval(refreshInterval);
  }, []);

  // Update selected commodity when initialCommodity changes
  useEffect(() => {
    if (initialCommodity) {
      setSelectedCommodity(initialCommodity);
    }
  }, [initialCommodity]);

  // Live spot price for the asset tiles, from the market each chart streams — refreshed with the page
  useEffect(() => {
    let cancelled = false;
    const load = async () => {
      const next: Partial<Record<CommodityType, number>> = {};
      const keep = (sym: CommodityType, raw: string | undefined) => {
        const price = parseFloat(raw ?? '');
        if (Number.isFinite(price)) next[sym] = price;
      };
      // The tiles of one Hyperliquid exchange share a single answer.
      const asked = new Map<string, Promise<Record<string, string>>>();
      const midsOf = (dex: string) => {
        const mids = asked.get(dex) ?? getAllMids(dex);
        asked.set(dex, mids);
        return mids;
      };
      await Promise.all(COMMODITY_ORDER.map(async (sym) => {
        const feed = COMMODITY_FEED[sym];
        try {
          if (feed.venue === 'hyperliquid') {
            keep(sym, (await midsOf(feed.dex))[feed.coin]);
            return;
          }
          const res = await fetch(`https://api.binance.com/api/v3/ticker/price?symbol=${feed.symbol}`);
          const row: { price?: string } = await res.json();
          keep(sym, row.price);
        } catch { /* tile shows — */ }
      }));
      if (!cancelled) {
        setTilePrices(prev => ({ ...prev, ...next }));
        setPricesLoaded(true);
      }
    };
    load();
    return () => { cancelled = true; };
  }, [lastRefresh]);

  const commodityCharts = useMemo(() => {
    const goldData = COMMODITY_CHARTS.GOLD;
    const silverData = COMMODITY_CHARTS.SILVER;
    const oilData = COMMODITY_CHARTS.OIL;

    return {
      GOLD: calculateNatalChart(goldData.birthDate, goldData.latitude, goldData.longitude),
      SILVER: calculateNatalChart(silverData.birthDate, silverData.latitude, silverData.longitude),
      OIL: calculateNatalChart(oilData.birthDate, oilData.latitude, oilData.longitude),
    };
  }, []);

  // Personalized Fibonacci reports for each commodity - recalculate on refresh
  const fibReports = useMemo(() => {
    const now = new Date();
    return {
      GOLD: getPersonalizedFibonacciReport(commodityCharts.GOLD, 'Gold', now),
      SILVER: getPersonalizedFibonacciReport(commodityCharts.SILVER, 'Silver', now),
      OIL: getPersonalizedFibonacciReport(commodityCharts.OIL, 'Crude Oil', now),
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [commodityCharts, lastRefresh]);

  // A quiet cue that the page below the picker now speaks of another market.
  useEffect(() => {
    if (firstSelection.current) {
      firstSelection.current = false;
      return;
    }
    if (swapped.current) refresh(Array.from(swapped.current.children));
  }, [selectedCommodity]);

  const currentCommodity = COMMODITY_CHARTS[selectedCommodity];
  const currentChart = commodityCharts[selectedCommodity];
  const currentFibReport = fibReports[selectedCommodity];
  const currentAssetType = COMMODITY_TO_ASSET_TYPE[selectedCommodity];
  const genesisDate = fmtGenesisDate(currentCommodity.birthDate);
  const suns = { GOLD: commodityCharts.GOLD.sun.sign, SILVER: commodityCharts.SILVER.sun.sign, OIL: commodityCharts.OIL.sun.sign };

  return (
    <Page>
      <PageHeader title="Commodities" lead="Each market’s chart is cast for its first day of trading." />

      {/* ── The lifelines, then the chosen market's live price on the night panel ── */}
      <div data-settle className="flex min-w-0 flex-col gap-5 md:gap-6">
        <Lifelines selected={selectedCommodity} onSelect={setSelectedCommodity} prices={tilePrices} pricesLoaded={pricesLoaded} suns={suns} />
        <NightPanel id="commodity-live" role="tabpanel" aria-labelledby={`commodity-tab-${selectedCommodity}`} className="md:p-9">
          <CommodityRealTimeChart symbol={selectedCommodity} height={300} interval="15m" variant="area" label={currentCommodity.name} bare />
        </NightPanel>
      </div>

      <div ref={swapped} className="flex flex-col gap-14 md:gap-20">
        {/* ── The chart and today's sky: the wheel stays in view while its readings scroll ── */}
        <section data-settle aria-labelledby="commodity-today" className="flex min-w-0 flex-col gap-6">
          <h2 id="commodity-today" className="sr-only">{currentCommodity.name} today</h2>
          <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)] lg:gap-6">
            <NatalChartWheel
              chart={currentChart}
              title={`${currentCommodity.name} natal chart`}
              highlightMoneyHouses={true}
              showMoneyHouses={false}
              subject={currentCommodity.name}
              centerLabel={currentCommodity.symbol}
              centerSub={genesisDate}
              sticky
            />
            <div className="flex min-w-0 flex-col gap-5 lg:gap-6">
              <WeightedOutlook
                natalChart={currentChart}
                title={currentCommodity.name}
                assetType={currentAssetType}
              />
              <TransitTracker
                natalChart={currentChart}
                title={currentCommodity.name}
                assetType={currentAssetType}
              />
            </div>
          </div>
        </section>

        {/* ── Its first trade: the moment, its character and its money houses ── */}
        <Section title={`First traded ${genesisDate}`}>
          <Panel className="grid gap-10 lg:grid-cols-[260px_minmax(0,1fr)] lg:gap-14">
            <dl className="grid grid-cols-2 gap-x-6 gap-y-5 lg:grid-cols-1 lg:content-start">
              <div className="flex flex-col gap-1">
                <dt className="text-[14px] font-semibold text-ink-muted">Genesis time</dt>
                <dd className="font-display text-[22px] leading-tight tabular-nums text-ink">{fmtGenesisTime(currentCommodity.birthDate)}</dd>
              </div>
              <div className="flex flex-col gap-1">
                <dt className="text-[14px] font-semibold text-ink-muted">Genesis date</dt>
                <dd className="font-display text-[22px] leading-tight text-ink">{genesisDate}</dd>
              </div>
              <div className="flex flex-col gap-1">
                <dt className="text-[14px] font-semibold text-ink-muted">Location</dt>
                <dd className="text-[16px] text-ink">{currentCommodity.location}</dd>
              </div>
              <div className="flex flex-col gap-1">
                <dt className="text-[14px] font-semibold text-ink-muted">Coordinates</dt>
                <dd className="text-[16px] tabular-nums text-ink">{fmtCoord(currentCommodity.latitude)}, {fmtCoord(currentCommodity.longitude)}</dd>
              </div>
            </dl>
            <CommodityInterpretation commodity={selectedCommodity} chart={currentChart} name={currentCommodity.name} />
          </Panel>
        </Section>

        {/* ── Personalized Fibonacci analysis ── */}
        <PersonalizedFibCard report={currentFibReport} symbol={currentCommodity.symbol} />
      </div>
    </Page>
  );
}

interface CommodityInterpretationProps {
  commodity: CommodityType;
  chart: NatalChart;
  name: string;
}

interface PersonalizedFibCardProps {
  report: PersonalizedFibonacciReport;
  symbol: string;
}

function fibSignalClass(signal: string) {
  if (signal.includes('BULLISH')) return 'bullish';
  if (signal.includes('BEARISH')) return 'bearish';
  return 'neutral';
}
const FIB_KIND: Record<string, MarkKind> = { bullish: 'up', bearish: 'down', neutral: 'neutral' };

function FibPair({ aspect }: { aspect: PersonalizedFibAspect }) {
  return (
    <span className="inline-flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-0.5 font-semibold text-ink">
      <span aria-hidden="true"><PlanetGlyph name={aspect.transitPlanet} size={16} /></span>{aspect.transitPlanet}
      <Icon name="chevronRight" size={16} className="text-ink-muted" />
      <span className="sr-only">to natal</span>
      <span aria-hidden="true"><PlanetGlyph name={aspect.natalPlanet} size={16} /></span>{aspect.natalPlanet}
    </span>
  );
}

const DIRECTION_WORD: Record<PersonalizedFibAspect['direction'], string> = { EXACT: 'Exact', APPROACHING: 'Approaching', SEPARATING: 'Separating' };

function PersonalizedFibCard({ report, symbol }: PersonalizedFibCardProps) {
  const [open, setOpen] = useState(false);
  const signalClass = fibSignalClass(report.overallSignal);
  const advice = stripGlyphs(report.tradingAdvice);
  const [, adviceHead, adviceBody] = /^([A-Z][A-Z\s]+):\s*(.*)$/.exec(advice) ?? [null, null, advice];

  return (
    <Section
      title="Personalized Fibonacci analysis"
      actions={
        <>
          <StateLabel kind={FIB_KIND[signalClass]} className="text-[15px]">{sentence(report.overallSignal.replace('_', ' '))}</StateLabel>
          <Button variant="text" chevron aria-expanded={open} aria-controls="commodity-fib" onClick={() => setOpen(o => !o)} className="ml-3">
            {open ? 'Hide' : 'Show'}
          </Button>
        </>
      }
    >
      <Collapse open={open} id="commodity-fib">
        <Panel className="flex flex-col gap-10">
          <div className="flex flex-col gap-4">
            {report.fibConfluence && (
              <p role="note" className="flex items-start gap-3 text-[16px] font-semibold text-rose-ink">
                <Icon name="alert" size={20} className="mt-px" />
                {report.confluenceCount} Fibonacci points converging on {symbol}: a reversal-zone alert is live.
              </p>
            )}
            <div className="flex max-w-[64ch] flex-col gap-1.5">
              {adviceHead && <p className="font-display text-[26px] leading-tight text-ink">{sentence(adviceHead)}</p>}
              <p className="text-[18px] leading-relaxed text-ink-2">{adviceBody}</p>
            </div>
          </div>

          {/* Active aspects */}
          {report.activeAspects.length > 0 && (
            <div className="flex flex-col gap-3">
              <h3 className="font-display text-[24px] leading-tight text-ink">Active aspects <span className="text-ink-muted">{report.activeAspects.length}</span></h3>
              <ul className="grid gap-x-10 gap-y-6 pt-2 md:grid-cols-2">
                {report.activeAspects.map((aspect, idx) => (
                  <li key={idx} className="flex flex-col gap-1.5">
                    <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 text-[16px]">
                      <FibPair aspect={aspect} />
                      <span className={cn('text-[14px] font-semibold', aspect.direction === 'EXACT' ? 'text-ink' : 'text-ink-muted')}>{DIRECTION_WORD[aspect.direction]}</span>
                    </div>
                    <p className="text-[14px] tabular-nums text-ink-muted">
                      <span title={`${aspect.exactAngle}°`}>{aspect.fibName}</span> · orb {aspect.orb.toFixed(1)}°
                    </p>
                    <p className="text-[15px] leading-relaxed text-ink-2">{calmCaps(stripGlyphs(aspect.significance))}</p>
                  </li>
                ))}
              </ul>
            </div>
          )}

          <div className="grid gap-10 lg:grid-cols-2">
            {/* Upcoming aspects */}
            {report.upcomingAspects.length > 0 && (
              <div className="flex flex-col gap-3">
                <h3 className="font-display text-[24px] leading-tight text-ink">Upcoming aspects <span className="text-ink-muted">{report.upcomingAspects.length}</span></h3>
                <ul className="flex flex-col">
                  {report.upcomingAspects.slice(0, 5).map((aspect, idx) => (
                    <li key={idx} className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-b border-line py-3 text-[16px] last:border-b-0">
                      <FibPair aspect={aspect} />
                      <span className="text-[14px] tabular-nums text-ink-muted">
                        <span title={`${aspect.exactAngle}°`}>{aspect.fibName}</span> · {aspect.orb.toFixed(1)}° away
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {/* Key dates */}
            {report.keyDates.length > 0 && (
              <div className="flex flex-col gap-3">
                <h3 className="font-display text-[24px] leading-tight text-ink">Key dates to watch</h3>
                <ul className="flex flex-col gap-5 pt-2">
                  {report.keyDates.map((kd, idx) => (
                    <li key={idx} className="grid grid-cols-[64px_minmax(0,1fr)] gap-x-4">
                      <span className="font-display text-[20px] leading-snug tabular-nums text-ink">{kd.date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })}</span>
                      <span className="flex flex-col gap-0.5">
                        <span className="text-[15px] leading-relaxed text-ink-2">{stripGlyphs(kd.description)}</span>
                        <span className={cn('text-[14px] font-semibold', kd.importance === 'HIGH' ? 'text-rose-ink' : 'text-ink-muted')}>{sentence(kd.importance)} importance</span>
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>

          {/* Research & accuracy */}
          <FibonacciResearchSection />
        </Panel>
      </Collapse>
    </Section>
  );
}

function FibonacciResearchSection() {
  return (
    <Disclosure title="How reliable is Fibonacci astrology?">
      <div className="flex flex-col gap-8 pt-2">
        <p className="max-w-[64ch] text-[16px] leading-relaxed text-ink-2">
          <strong className="font-semibold text-ink">Use it as one input, not the input.</strong>{' '}
          Fibonacci planetary aspects should be weighted as <strong className="font-semibold text-ink">10-20% of your total analysis</strong>
          {' '}when making trading decisions. Combine them with technical analysis, on-chain metrics and market sentiment.
        </p>

        <div className="grid gap-x-10 gap-y-7 md:grid-cols-2">
          <div className="flex flex-col gap-2">
            <h4 className="text-[16px] font-semibold text-ink">Historical accuracy</h4>
            <div className="flex items-center gap-3">
              <Meter value={55} tone="violet" label="Historical accuracy, about 50 to 60 percent" className="max-w-[220px] flex-1" />
              <span className="text-[15px] font-semibold tabular-nums text-ink">~50-60%</span>
            </div>
            <p className="text-[15px] leading-relaxed text-ink-2">
              Studies on financial astrology (W.D. Gann, Arch Crawford’s Crawford Perspectives) show
              <strong className="font-semibold text-ink"> 50-60% accuracy</strong> for major turning points when multiple indicators align.
              This is better than random (50%) but not reliable alone.
            </p>
          </div>

          <div className="flex flex-col gap-1.5">
            <h4 className="text-[16px] font-semibold text-ink">Confluence means higher accuracy</h4>
            <p className="text-[15px] leading-relaxed text-ink-2">
              When <strong className="font-semibold text-ink">3+ Fibonacci points converge</strong>, historical studies show accuracy can
              improve to <strong className="font-semibold text-ink">65-70%</strong> for identifying reversal zones (not exact prices).
            </p>
            <ul className="flex flex-col gap-1 text-[15px] leading-relaxed text-ink-2">
              <li>Single aspect: ~50% (barely better than chance)</li>
              <li>2 aspects: ~55%</li>
              <li>3+ aspects (confluence): ~65-70%</li>
            </ul>
          </div>

          <div className="flex flex-col gap-1.5">
            <h4 className="text-[16px] font-semibold text-ink">Key limitations</h4>
            <ul className="flex flex-col gap-1.5 text-[15px] leading-relaxed text-ink-2">
              <li><strong className="font-semibold text-ink">Timing is imprecise:</strong> events can occur ±3 days from the exact aspect</li>
              <li><strong className="font-semibold text-ink">Direction is uncertain:</strong> Fib points mark reversal zones, not direction</li>
              <li><strong className="font-semibold text-ink">Context matters:</strong> a bull or bear market changes the interpretation</li>
              <li><strong className="font-semibold text-ink">Selection bias:</strong> we remember hits and forget misses</li>
              <li><strong className="font-semibold text-ink">No peer-reviewed studies:</strong> most evidence is anecdotal</li>
            </ul>
          </div>

          <div className="flex flex-col gap-2">
            <h4 className="text-[16px] font-semibold text-ink">Suggested weighting for your analysis</h4>
            <dl className="flex flex-col text-[15px]">
              {[
                ['Technical analysis', '40-50%'],
                ['On-chain metrics', '20-30%'],
                ['Market sentiment', '15-20%'],
                ['Fibonacci astrology', '10-20%'],
              ].map(([what, share], i, rows) => (
                <div key={what} className={cn('flex items-baseline justify-between gap-4 border-b border-line py-2 last:border-b-0', i === rows.length - 1 && 'font-semibold text-violet-ink')}>
                  <dt className={i === rows.length - 1 ? '' : 'text-ink-2'}>{what}</dt>
                  <dd className="tabular-nums">{share}</dd>
                </div>
              ))}
            </dl>
          </div>

          <div className="flex flex-col gap-1.5">
            <h4 className="text-[16px] font-semibold text-ink">Notable research and practitioners</h4>
            <ul className="flex flex-col gap-1.5 text-[15px] leading-relaxed text-ink-2">
              <li><strong className="font-semibold text-ink">W.D. Gann (1878-1955):</strong> pioneer of Fibonacci and geometry in markets, claimed 85% accuracy (unverified)</li>
              <li><strong className="font-semibold text-ink">Arch Crawford:</strong> ranked #1 market timer by Timer Digest multiple years using astrology</li>
              <li><strong className="font-semibold text-ink">Ray Merriman:</strong> financial astrologer, founder of MMA Cycles, studies geocosmic correlations</li>
              <li><strong className="font-semibold text-ink">Bradley Siderograph:</strong> used since 1948, ~60% correlation with S&amp;P turning points</li>
            </ul>
          </div>

          <div className="flex flex-col gap-1.5">
            <h4 className="text-[16px] font-semibold text-ink">Best use</h4>
            <p className="text-[15px] leading-relaxed text-ink-2">Use Fibonacci aspects as a heads-up alert system:</p>
            <ol className="flex list-decimal flex-col gap-1 pl-5 text-[15px] leading-relaxed text-ink-2">
              <li>When confluence appears, be extra alert for volatility</li>
              <li>Don’t trade the aspect; trade the price action around it</li>
              <li>Use it as confirmation, not initiation, of trades</li>
              <li>Tighten stop losses during high-confluence periods</li>
            </ol>
          </div>
        </div>

        <p className="text-[14px] text-ink-muted">No scientific consensus supports financial astrology. Academic finance generally dismisses it.</p>
      </div>
    </Disclosure>
  );
}

export function CommodityInterpretation({ commodity, chart, name }: CommodityInterpretationProps) {
  const [houseOpen, setHouseOpen] = useState<{ houseNum: number; reading: FinancialHouseReading } | null>(null);

  const interpretations = {
    GOLD: {
      overview: `Gold futures launched with a Capricorn Sun on December 31, 1974, when Americans regained the right to own gold after a 40-year ban. Capricorn energy brings structure, tradition, and enduring value - perfectly matching gold's role as the ultimate store of value and hedge against uncertainty.`,
      financialHouses: `Gold's financial houses (2nd, 8th, and 11th) reveal its nature as a safe haven asset. The 2nd house shows intrinsic value and wealth preservation, the 8th house represents its role in crisis transformation and inheritance, and the 11th house its appeal to collective security.`,
      currentTransits: `Transits to Gold's chart often correlate with inflation fears, geopolitical tensions, and currency devaluation events. Watch for outer planet transits signaling major secular trends.`,
    },
    SILVER: {
      overview: `Silver's modern futures trading era began with COMEX in 1933, during the depths of the Great Depression. With a Cancer Sun, Silver embodies emotional security, protection, and nurturing wealth. Cancer's connection to the Moon makes Silver both an industrial metal and a monetary asset.`,
      financialHouses: `Silver's financial houses reflect its dual nature - both precious metal and industrial commodity. The 2nd house shows its traditional monetary value, the 8th house its speculative and leveraged trading, and the 11th house its community of stackers and collectors.`,
      currentTransits: `Transits to Silver's chart may correlate with industrial demand shifts, solar panel production, inflation hedging, and retail investor movements like the famous 2011 and 2021 silver squeezes.`,
    },
    OIL: {
      overview: `Crude Oil futures launched on March 30, 1983 with an Aries Sun - the warrior sign of energy, action, and initiative. Aries energy perfectly matches oil's role as the lifeblood of the global economy, powering transportation, industry, and modern civilization.`,
      financialHouses: `Oil's financial houses reveal its nature as the world's most traded commodity. The 2nd house shows its fundamental value to civilization, the 8th house represents OPEC politics and supply shocks, and the 11th house its connection to global economic growth.`,
      currentTransits: `Transits to Oil's chart often correlate with OPEC decisions, geopolitical conflicts, demand shocks, and energy transition developments. Major outer planet transits can signal secular trends in energy markets.`,
    },
  };

  const interp = interpretations[commodity];
  // The first sentence is the takeaway; the rest of the reading is one tap away.
  const [lead, ...rest] = interp.overview.split(/(?<=\.)\s+/);
  const openHouse = (houseNum: number) => {
    const house = chart.houses[houseNum - 1];
    if (!house) return;
    const reading = financialHouseReading(
      houseNum, house.sign,
      house.planets.map((p) => ({ name: p.name, symbol: p.symbol })),
      false, name
    );
    setHouseOpen({ houseNum, reading });
  };
  const openDeep = houseOpen ? FINANCIAL_HOUSE_DEEP[houseOpen.houseNum] : null;

  return (
    <div className="flex min-w-0 flex-col gap-8">
      <div className="flex flex-col gap-2">
        <p className="flex items-center gap-2 text-[15px] font-semibold text-violet-ink">
          <span aria-hidden="true"><PlanetGlyph name="Sun" size={16} /></span>
          Core character · Sun in {chart.sun.sign}
          <span aria-hidden="true"><SignGlyph sign={chart.sun.sign} size={15} /></span>
        </p>
        <p className="max-w-[60ch] text-[19px] leading-snug text-ink [text-wrap:pretty]">{lead}</p>
        <ReadMore>
          <div className="flex max-w-[64ch] flex-col gap-5">
            {rest.length > 0 && <p className="text-[16px] leading-relaxed text-ink-2">{rest.join(' ')}</p>}
            <div className="flex flex-col gap-1">
              <h3 className="text-[15px] font-semibold text-ink">Financial nature</h3>
              <p className="text-[16px] leading-relaxed text-ink-2">{interp.financialHouses}</p>
            </div>
            <div className="flex flex-col gap-1">
              <h3 className="text-[15px] font-semibold text-ink">Transit significance</h3>
              <p className="text-[16px] leading-relaxed text-ink-2">{interp.currentTransits}</p>
            </div>
          </div>
        </ReadMore>
      </div>

      <div className="flex flex-col gap-3">
        <h3 className="text-[15px] font-semibold text-ink">Financial house positions</h3>
        <div className="grid gap-3 sm:grid-cols-3">
          {MONEY_HOUSES_LIST.map((houseNum) => {
            const house = chart.houses[houseNum - 1];
            if (!house) return null;
            return (
              <button
                key={houseNum}
                type="button"
                onClick={() => openHouse(houseNum)}
                aria-label={`House ${houseNum}, ${house.sign}: the full natal reading`}
                className="group flex h-full min-w-0 flex-col items-start gap-2 rounded-[18px] bg-violet-wash p-4 text-left transition-colors duration-200 hover:bg-violet-soft"
              >
                <span className="flex w-full items-center justify-between gap-2 text-[14px] font-semibold text-violet-ink">
                  House {houseNum}
                  <Icon name="chevronRight" size={16} className="text-violet-ink/70 transition-colors group-hover:text-violet-ink" />
                </span>
                <span className="flex items-center gap-2 font-display text-[22px] leading-tight text-ink">
                  <span aria-hidden="true" className="text-violet-ink"><SignGlyph sign={house.sign} size={18} /></span>
                  {house.sign}
                </span>
                <span className="flex flex-col gap-0.5">
                  <span className="truncate text-[14px] text-ink-muted">{HOUSE_THEME[houseNum]}</span>
                  <span className="text-[15px] text-ink-2">
                    {house.planets.length > 0 ? house.planets.map((p) => p.name).join(' · ') : 'Empty'}
                  </span>
                </span>
              </button>
            );
          })}
        </div>
      </div>

      {houseOpen && (
        <AstroExplainModal
          title={openDeep?.name ?? `House ${houseOpen.houseNum}`}
          subtitle={openDeep ? openDeep.short.charAt(0).toUpperCase() + openDeep.short.slice(1) : undefined}
          lead={houseOpen.reading.headline}
          sections={[...houseOpen.reading.sections, ...houseOpen.reading.deepSections]}
          onClose={() => setHouseOpen(null)}
        />
      )}
    </div>
  );
}
