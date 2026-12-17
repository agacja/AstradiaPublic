import { fmtCoord, fmtGenesisDate, fmtGenesisTime } from '../utils/market-format';
import { useState, useMemo, useEffect, useRef, type KeyboardEvent, type ReactNode } from 'react';
import { NatalChartWheel } from './NatalChartWheel';
import { TransitTracker } from './TransitTracker';
import { RealTimeChart } from './RealTimeChart';
import { HyperliquidChart } from './HyperliquidChart';
import { WeightedOutlook } from './WeightedOutlook';
import { AstroExplainModal } from './ui/AstroExplainModal';
import { PlanetGlyph, SignGlyph } from './ui/Glyph';
import { calculateNatalChart, CRYPTO_CHARTS, getPersonalizedFibonacciReport } from '../utils/astrology';
import type { NatalChart, PersonalizedFibonacciReport, PersonalizedFibAspect } from '../utils/astrology';
import { financialHouseReading, FINANCIAL_HOUSE_DEEP } from '../utils/astro-explain';
import type { FinancialHouseReading } from '../utils/astro-explain';
import { getAllMids } from '../lib/hyperliquid';
import { AssetLogo, AssetWatermark, Button, Collapse, Disclosure, Icon, NightPanel, Page, Panel, ReadMore, Section, Skeleton, StateLabel, cn, refresh, type MarkKind } from '../redesign/ui';

type CryptoType = 'BTC' | 'ETH' | 'ZEC' | 'HYPE';

const CRYPTO_ORDER: CryptoType[] = ['BTC', 'ETH', 'ZEC', 'HYPE'];
const MONEY_HOUSES_LIST = [2, 8, 11];
const HOUSE_THEME: Record<number, string> = { 2: 'Money', 8: 'Shared money', 11: 'Gains' };

interface CryptoChartSectionProps {
  initialCrypto?: CryptoType;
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

/* ─── The coin tabs ─────────────────────────────────────────────────────────
 * The chosen coin's tab is cut from the same night as the panel under it, so
 * the tab opens straight into the live sky. The concave corners where the tab
 * meets the panel are drawn, so the join reads as one piece. */
function TabFillet({ side }: { side: 'left' | 'right' }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 16 16"
      className={cn('pointer-events-none absolute bottom-0 size-4 text-night', side === 'left' ? '-left-4' : '-right-4')}
    >
      <path d={side === 'left' ? 'M16 0V16H0A16 16 0 0 0 16 0Z' : 'M0 0V16H16A16 16 0 0 1 0 0Z'} fill="currentColor" />
    </svg>
  );
}

function CoinTabs({
  selected,
  onSelect,
  prices,
  pricesLoaded,
  suns,
}: {
  selected: CryptoType;
  onSelect: (sym: CryptoType) => void;
  prices: Partial<Record<CryptoType, number>>;
  /** False until the first price request answers: a price still to come shows as a skeleton. */
  pricesLoaded: boolean;
  suns: Record<CryptoType, string>;
}) {
  const list = useRef<HTMLDivElement>(null);
  const onKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = CRYPTO_ORDER[(CRYPTO_ORDER.indexOf(selected) + step + CRYPTO_ORDER.length) % CRYPTO_ORDER.length];
    onSelect(next);
    requestAnimationFrame(() => list.current?.querySelector<HTMLElement>(`#coin-tab-${next}`)?.focus());
  };
  return (
    <div ref={list} role="tablist" aria-label="Coin" onKeyDown={onKey} className="relative z-[1] -mb-px grid grid-cols-4">
      {CRYPTO_ORDER.map((sym, i) => {
        const on = sym === selected;
        const data = CRYPTO_CHARTS[sym];
        return (
          <button
            key={sym}
            id={`coin-tab-${sym}`}
            type="button"
            role="tab"
            aria-selected={on}
            aria-controls="coin-live"
            aria-label={`${data.name} (${sym}), ${formatTilePrice(prices[sym])}, ${suns[sym]} Sun`}
            tabIndex={on ? 0 : -1}
            onClick={() => onSelect(sym)}
            className={cn(
              'relative flex min-w-0 flex-col items-start gap-1 rounded-t-[18px] px-3 pb-3 pt-3 text-left transition-colors duration-200 md:rounded-t-[24px] md:px-6 md:pb-4 md:pt-4',
              on ? 'bg-night text-night-ink' : 'text-ink-2 hover:bg-mist hover:text-ink',
            )}
          >
            <span className="flex w-full min-w-0 items-center gap-2">
              <AssetLogo symbol={sym} size={18} className={on ? 'text-night-ink' : 'text-ink-2'} />
              <span className="text-[15px] font-semibold md:text-[17px]">{sym}</span>
              <span className={cn('hidden truncate text-[15px] md:inline', on ? 'text-night-muted' : 'text-ink-muted')}>{data.name}</span>
            </span>
            <span className="flex w-full min-w-0 flex-wrap items-baseline justify-between gap-x-3 gap-y-0.5">
              {prices[sym] === undefined && !pricesLoaded ? (
                <Skeleton tone={on ? 'night' : 'light'} className="my-[2px] h-[15px] w-14 md:h-[22px] md:w-24" />
              ) : prices[sym] === undefined ? (
                <span className={cn('text-[14px]', on ? 'text-night-muted' : 'text-ink-muted')}>No price</span>
              ) : (
                <span className={cn('font-display text-[15px] leading-tight tabular-nums md:text-[22px]', on ? 'text-night-ink' : 'text-ink')}>{formatTilePrice(prices[sym])}</span>
              )}
              <span className={cn('flex items-center gap-1.5 text-[14px]', on ? 'text-night-muted' : 'text-ink-muted')} title={`${suns[sym]} Sun`}>
                <span aria-hidden="true"><SignGlyph sign={suns[sym]} size={14} /></span>
                <span className="hidden lg:inline">{suns[sym]} Sun</span>
                <span className="sr-only lg:hidden">{suns[sym]} Sun</span>
              </span>
            </span>
            {on && i > 0 && <TabFillet side="left" />}
            {on && i < CRYPTO_ORDER.length - 1 && <TabFillet side="right" />}
          </button>
        );
      })}
    </div>
  );
}

/* ─── The screen ───────────────────────────────────────────────────────── */

export function CryptoChartSection({ initialCrypto }: CryptoChartSectionProps) {
  const [selectedCrypto, setSelectedCrypto] = useState<CryptoType>(initialCrypto || 'BTC');
  const [lastRefresh, setLastRefresh] = useState<number>(Date.now());
  const [tilePrices, setTilePrices] = useState<Partial<Record<CryptoType, number>>>({});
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

  // Update selected crypto when initialCrypto changes
  useEffect(() => {
    if (initialCrypto) {
      setSelectedCrypto(initialCrypto);
    }
  }, [initialCrypto]);

  // Live spot prices for the asset tiles (Binance for BTC/ETH/ZEC, Hyperliquid mids for HYPE) — refreshed with the page
  useEffect(() => {
    let cancelled = false;
    const load = async () => {
      const next: Partial<Record<CryptoType, number>> = {};
      try {
        const symbols = encodeURIComponent(JSON.stringify(['BTCUSDT', 'ETHUSDT', 'ZECUSDT']));
        const res = await fetch(`https://api.binance.com/api/v3/ticker/price?symbols=${symbols}`);
        const rows: Array<{ symbol: string; price: string }> = await res.json();
        for (const row of rows) {
          const sym = row.symbol.replace('USDT', '') as CryptoType;
          if (CRYPTO_ORDER.includes(sym)) next[sym] = parseFloat(row.price);
        }
      } catch { /* tile shows — */ }
      try {
        const mids = await getAllMids();
        const hype = parseFloat(mids['HYPE']);
        if (!Number.isNaN(hype)) next.HYPE = hype;
      } catch { /* tile shows — */ }
      if (!cancelled) {
        setTilePrices(prev => ({ ...prev, ...next }));
        setPricesLoaded(true);
      }
    };
    load();
    return () => { cancelled = true; };
  }, [lastRefresh]);

  const cryptoCharts = useMemo(() => {
    const btcData = CRYPTO_CHARTS.BTC;
    const ethData = CRYPTO_CHARTS.ETH;
    const zecData = CRYPTO_CHARTS.ZEC;
    const hypeData = CRYPTO_CHARTS.HYPE;

    return {
      BTC: calculateNatalChart(btcData.birthDate, btcData.latitude, btcData.longitude),
      ETH: calculateNatalChart(ethData.birthDate, ethData.latitude, ethData.longitude),
      ZEC: calculateNatalChart(zecData.birthDate, zecData.latitude, zecData.longitude),
      HYPE: calculateNatalChart(hypeData.birthDate, hypeData.latitude, hypeData.longitude),
    };
  }, []);

  // Personalized Fibonacci reports for each crypto - recalculate on refresh
  const fibReports = useMemo(() => {
    const now = new Date();
    return {
      BTC: getPersonalizedFibonacciReport(cryptoCharts.BTC, 'Bitcoin', now),
      ETH: getPersonalizedFibonacciReport(cryptoCharts.ETH, 'Ethereum', now),
      ZEC: getPersonalizedFibonacciReport(cryptoCharts.ZEC, 'Zcash', now),
      HYPE: getPersonalizedFibonacciReport(cryptoCharts.HYPE, 'Hyperliquid', now),
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cryptoCharts, lastRefresh]);

  // A quiet cue that the page below the tabs now speaks of another coin.
  useEffect(() => {
    if (firstSelection.current) {
      firstSelection.current = false;
      return;
    }
    if (swapped.current) refresh(Array.from(swapped.current.children));
  }, [selectedCrypto]);

  const currentCrypto = CRYPTO_CHARTS[selectedCrypto];
  const currentChart = cryptoCharts[selectedCrypto];
  const currentFibReport = fibReports[selectedCrypto];
  const genesisDate = fmtGenesisDate(currentCrypto.birthDate);
  const suns = { BTC: cryptoCharts.BTC.sun.sign, ETH: cryptoCharts.ETH.sun.sign, ZEC: cryptoCharts.ZEC.sun.sign, HYPE: cryptoCharts.HYPE.sun.sign };
  const firstTab = selectedCrypto === CRYPTO_ORDER[0];
  const lastTab = selectedCrypto === CRYPTO_ORDER[CRYPTO_ORDER.length - 1];

  return (
    <Page>
      {/* The page header, with the chosen coin's mark faint behind it (kept whole, never over text) */}
      <header data-settle className="relative isolate flex flex-col gap-3">
        <AssetWatermark symbol={selectedCrypto} className="w-[min(30vw,150px)]!" />
        <h1 className="relative font-display text-[34px] leading-[1.06] text-ink [text-wrap:balance] md:text-[52px] md:leading-[1.03]">Crypto charts</h1>
        <p className="relative max-w-[13em] text-[17px] leading-relaxed text-ink-2 [text-wrap:pretty] sm:max-w-[60ch] md:text-[19px]">Each coin’s birth chart, read against today’s sky.</p>
      </header>

      {/* ── The coin's sky, live: tabs that open into the night panel ── */}
      <div data-settle className="flex min-w-0 flex-col">
        <CoinTabs selected={selectedCrypto} onSelect={setSelectedCrypto} prices={tilePrices} pricesLoaded={pricesLoaded} suns={suns} />
        <NightPanel
          id="coin-live"
          role="tabpanel"
          aria-labelledby={`coin-tab-${selectedCrypto}`}
          className={cn('md:p-9', firstTab && 'rounded-tl-none md:rounded-tl-none', lastTab && 'rounded-tr-none md:rounded-tr-none')}
        >
          {selectedCrypto === 'HYPE' ? (
            <HyperliquidChart key="HYPE" symbol="HYPE" height={300} interval="15m" variant="area" label={currentCrypto.name} bare />
          ) : (
            <RealTimeChart key={selectedCrypto} symbol={selectedCrypto} height={300} interval="15m" variant="area" label={currentCrypto.name} bare />
          )}
        </NightPanel>
      </div>

      <div ref={swapped} className="flex flex-col gap-14 md:gap-20">
        <AssetSky symbol={selectedCrypto} name={currentCrypto.name} chart={currentChart} genesisDate={genesisDate} assetType="crypto" />

        {/* ── Its birth: the genesis moment, its character and its money houses ── */}
        <Section title={`Born ${genesisDate}`}>
          <Panel className="grid gap-10 lg:grid-cols-[260px_minmax(0,1fr)] lg:gap-14">
            <dl className="grid grid-cols-2 gap-x-6 gap-y-5 lg:grid-cols-1 lg:content-start">
              <div className="flex flex-col gap-1">
                <dt className="text-[14px] font-semibold text-ink-muted">Genesis time</dt>
                <dd className="font-display text-[22px] leading-tight tabular-nums text-ink">{fmtGenesisTime(currentCrypto.birthDate)}</dd>
              </div>
              <div className="flex flex-col gap-1">
                <dt className="text-[14px] font-semibold text-ink-muted">Genesis date</dt>
                <dd className="font-display text-[22px] leading-tight text-ink">{genesisDate}</dd>
              </div>
              <div className="flex flex-col gap-1">
                <dt className="text-[14px] font-semibold text-ink-muted">Location</dt>
                <dd className="text-[16px] text-ink">{currentCrypto.location}</dd>
              </div>
              <div className="flex flex-col gap-1">
                <dt className="text-[14px] font-semibold text-ink-muted">Coordinates</dt>
                <dd className="text-[16px] tabular-nums text-ink">{fmtCoord(currentCrypto.latitude)}, {fmtCoord(currentCrypto.longitude)}</dd>
              </div>
            </dl>
            <AssetInterpretation crypto={selectedCrypto} chart={currentChart} name={currentCrypto.name} />
          </Panel>
        </Section>

        {/* ── Personalized Fibonacci analysis ── */}
        <PersonalizedFibCard report={currentFibReport} symbol={currentCrypto.symbol} name={currentCrypto.name} />
      </div>
    </Page>
  );
}

/** The same interactive wheel and live panels on Crypto charts and individual signals. */
export function AssetSky({ symbol, name, chart, genesisDate, assetType, children }: {
  symbol: string;
  name: string;
  chart: NatalChart;
  genesisDate: string;
  assetType: 'crypto' | 'stock' | 'index' | 'gold' | 'silver' | 'oil';
  children?: ReactNode;
}) {
  return (
    <section data-settle aria-labelledby="coin-today" className="flex min-w-0 flex-col gap-6">
      <h2 id="coin-today" className="sr-only">{name} today</h2>
      <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)] lg:gap-6">
        <NatalChartWheel
          chart={chart}
          title={`${name} natal chart`}
          highlightMoneyHouses={true}
          showMoneyHouses={false}
          subject={name}
          centerLabel={symbol}
          centerSub={genesisDate}
          sticky
        />
        <div className="flex min-w-0 flex-col gap-5 lg:gap-6">
          <WeightedOutlook
            assetSymbol={symbol}
            natalChart={chart}
            title={name}
            assetType={assetType}
          />
          {children}
          <TransitTracker
            assetSymbol={symbol}
            natalChart={chart}
            title={name}
            assetType={assetType}
          />
        </div>
      </div>
    </section>
  );
}

interface AssetInterpretationProps {
  crypto?: CryptoType;
  chart: NatalChart;
  name: string;
}

interface PersonalizedFibCardProps {
  report: PersonalizedFibonacciReport;
  symbol: string;
  name: string;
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

export function PersonalizedFibCard({ report, symbol, name }: PersonalizedFibCardProps) {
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
          <Button variant="text" chevron aria-expanded={open} aria-controls="crypto-fib" onClick={() => setOpen(o => !o)} className="ml-3">
            {open ? 'Hide' : 'Show'}
          </Button>
        </>
      }
    >
      <Collapse open={open} id="crypto-fib">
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
          <FibonacciResearchSection name={name} />
        </Panel>
      </Collapse>
    </Section>
  );
}

function FibonacciResearchSection({ name }: { name: string }) {
  return (
    <Disclosure title="How reliable is Fibonacci astrology?">
      <div className="flex flex-col gap-8 pt-2">
        <p className="max-w-[64ch] text-[16px] leading-relaxed text-ink-2">
          These are exploratory timing interpretations for {name}. This application has not established
          a predictive accuracy rate or an optimal portfolio weighting for Fibonacci planetary aspects.
        </p>

        <div className="grid gap-x-10 gap-y-7 md:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <h4 className="text-[16px] font-semibold text-ink">Predictive accuracy</h4>
            <p className="text-[15px] leading-relaxed text-ink-2">
              Unknown for this implementation. Practitioner interpretations and historical examples
              do not establish a calibrated probability of a profitable trade.
            </p>
          </div>

          <div className="flex flex-col gap-1.5">
            <h4 className="text-[16px] font-semibold text-ink">Confluence is a hypothesis</h4>
            <p className="text-[15px] leading-relaxed text-ink-2">
              Several nearby aspects may describe overlapping themes. They are correlated inputs;
              counting more of them does not establish greater accuracy.
            </p>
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

          <div className="flex flex-col gap-1.5">
            <h4 className="text-[16px] font-semibold text-ink">Validation needed</h4>
            <p className="text-[15px] leading-relaxed text-ink-2">
              A frozen rule set must be compared with price-only and buy-and-hold benchmarks
              on later data, including fees, funding and execution costs, before assigning it a trading allocation.
            </p>
          </div>

          <div className="flex flex-col gap-1.5">
            <h4 className="text-[16px] font-semibold text-ink">Notable research and practitioners</h4>
            <ul className="flex flex-col gap-1.5 text-[15px] leading-relaxed text-ink-2">
              <li>
                <a href="https://www.mmacycles.com/geocosmic-terminology/" target="_blank" rel="noreferrer" className="font-semibold text-violet-ink underline decoration-[#c4b9ec] underline-offset-[3px] hover:text-violet-deep">MMA Cycles</a>:
                geocosmic timing is interpreted alongside market cycles and price context.
              </li>
              <li>Gann and Bradley techniques are separate methods; their names do not validate this engine’s formulas.</li>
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

export function AssetInterpretation({ crypto, chart, name }: AssetInterpretationProps) {
  const [houseOpen, setHouseOpen] = useState<{ houseNum: number; reading: FinancialHouseReading } | null>(null);

  const interpretations = {
    BTC: {
      overview: `Bitcoin was "born" during a Capricorn Sun period, giving it a serious, ambitious, and structured nature. Capricorn energy is known for building lasting institutions and focusing on long-term value - fitting for the first cryptocurrency that aimed to revolutionize finance.`,
      financialHouses: `With its unique chart, Bitcoin's financial houses (2nd, 8th, and 11th) reveal its core nature around value storage, shared resources in the decentralized network, and community-driven gains.`,
      currentTransits: `Current planetary transits through Bitcoin's financial houses can indicate periods of increased volatility, accumulation phases, or broader adoption trends.`,
    },
    ETH: {
      overview: `Ethereum emerged with a Leo Sun, bringing creativity, innovation, and a desire to lead. Leo energy is bold and expressive - perfectly matching Ethereum's ambition to be more than just a currency, but a platform for decentralized applications and smart contracts.`,
      financialHouses: `Ethereum's financial houses reflect its nature as a platform economy - the 2nd house shows its intrinsic value, the 8th house its DeFi transformation potential, and the 11th house its community governance and DAOs.`,
      currentTransits: `Transits to Ethereum's chart may correlate with major protocol upgrades, DeFi summers, or shifts in network activity and gas fees.`,
    },
    ZEC: {
      overview: `Zcash was born with a Scorpio Sun, bringing deep intensity, privacy focus, and transformative power. Scorpio energy is secretive and powerful - perfectly matching Zcash's mission to provide truly private, shielded transactions and financial sovereignty.`,
      financialHouses: `Zcash's financial houses reflect its privacy-first nature - the 2nd house shows hidden value, the 8th house its transformative privacy technology, and the 11th house its cypherpunk community ideals.`,
      currentTransits: `Transits to Zcash's chart may correlate with privacy regulation developments, protocol upgrades, and shifts in demand for financial privacy.`,
    },
    HYPE: {
      overview: `Hyperliquid was born with a Sagittarius Sun, bringing optimism, expansion, and a visionary approach. Sagittarius energy is adventurous and philosophical - perfectly matching Hyperliquid's mission to revolutionize decentralized perpetual trading with speed and efficiency.`,
      financialHouses: `Hyperliquid's financial houses reflect its DeFi-native nature - the 2nd house shows its intrinsic value as a native exchange token, the 8th house its transformative impact on derivatives trading, and the 11th house its community-driven governance and airdrops.`,
      currentTransits: `Transits to Hyperliquid's chart may correlate with major protocol updates, trading volume surges, and shifts in the broader DeFi perpetuals landscape.`,
    },
  };

  const interp = crypto ? interpretations[crypto] : undefined;
  // The first sentence is the takeaway; the rest of the reading is one tap away.
  const [lead, ...rest] = interp?.overview.split(/(?<=\.)\s+/) ?? [];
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
        {lead && <p className="max-w-[60ch] text-[19px] leading-snug text-ink [text-wrap:pretty]">{lead}</p>}
        {interp && (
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
        )}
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
