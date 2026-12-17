import { fmtCoord, fmtGenesisDate, fmtGenesisTime } from '../../utils/market-format';
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { calculateNatalChart, getPersonalizedFibonacciReport, CRYPTO_CHARTS, COMMODITY_CHARTS, getZodiacMode, type NatalChart } from '../../utils/astrology';
import { analysisApi } from '../../utils/api';
import { Button, Card, NightPanel, Panel, Section, SkeletonCard } from '../../redesign/ui';
import { AssetInterpretation, AssetSky, PersonalizedFibCard } from '../CryptoChartSection';
import { CommodityInterpretation } from '../CommodityChartSection';
import { CommodityRealTimeChart } from '../CommodityRealTimeChart';
import { RealTimeChart } from '../RealTimeChart';
import { HyperliquidChart } from '../HyperliquidChart';
import { category, commodityChart, cryptoChart } from './asset-birth';
import { nameOf, type AssetRow } from './assets';

export function SignalPrice({ row }: { row: AssetRow }) {
  const { symbol, asset } = row;
  const commodity = asset?.kind === 'commodity' && commodityChart(symbol);
  const market = asset?.market ?? (asset?.kind === 'crypto' ? symbol : undefined);
  const options = { height: 300, interval: '15m', variant: 'area', label: nameOf(row), bare: true } as const;
  if (!commodity && !market) return null;
  return (
    <NightPanel data-settle className="md:p-8">
      {commodity ? (
        <CommodityRealTimeChart symbol={commodity} {...options} />
      ) : asset?.kind === 'crypto' && symbol !== 'HYPE' && cryptoChart(symbol) ? (
        <RealTimeChart symbol={symbol} {...options} />
      ) : (
        <HyperliquidChart symbol={market!} {...options} />
      )}
    </NightPanel>
  );
}

type Wheel = { chart: NatalChart; date?: Date; place?: string; approximate: boolean };

/** Use the exact same inputs as the chart tabs. All other listed wheels arrive
 * as display-ready charts from the engine, without its private scoring data. */
async function loadWheel(symbol: string, kind: string, signal: AbortSignal): Promise<Wheel> {
  const crypto = kind === 'crypto' && cryptoChart(symbol);
  const commodity = kind === 'commodity' && commodityChart(symbol);
  const local = crypto ? CRYPTO_CHARTS[crypto] : commodity ? COMMODITY_CHARTS[commodity] : undefined;
  if (local) {
    return {
      chart: calculateNatalChart(local.birthDate, local.latitude, local.longitude),
      date: local.birthDate, place: local.location, approximate: true,
    };
  }
  if (kind === 'custom') {
    const { coins } = await analysisApi.customCharts(signal);
    const own = coins.find(coin => coin.symbol === symbol);
    if (!own || !Number.isFinite(own.latitude) || !Number.isFinite(own.longitude) || !Number.isFinite(Date.parse(own.birthDate))) {
      throw new Error('Missing saved chart');
    }
    const date = new Date(own.birthDate);
    return { chart: calculateNatalChart(date, own.latitude, own.longitude), date, approximate: false };
  }
  const reply = await analysisApi.marketWheel(symbol, getZodiacMode(), signal);
  if (!reply.success || reply.symbol !== symbol || reply.chart?.houses?.length !== 12 || reply.chart.houseCusps?.length !== 12) {
    throw new Error('Missing asset chart');
  }
  return { chart: reply.chart, approximate: reply.approximate };
}

interface ChartProps {
  symbol: string;
  name: string;
  kind: string;
  born: string;
  assetType: NonNullable<ReturnType<typeof category>>;
  children: ReactNode;
}

export function SignalChart({ fallback, onReady, ...props }: ChartProps & { fallback: ReactNode; onReady: (ready: boolean) => void }) {
  const { symbol, kind } = props;
  const [attempt, retry] = useState(0);
  const [wheel, setWheel] = useState<Wheel | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    onReady(false);
    loadWheel(symbol, kind, signal)
      .then(result => { if (!signal.aborted) { setWheel(result); onReady(true); } })
      .catch(() => { if (!signal.aborted) setFailed(true); });
    return () => controller.abort();
  }, [symbol, kind, attempt, onReady]);
  if (failed) return (
    <>
      <Card className="flex flex-wrap items-center justify-between gap-3">
        <p role="alert">The chart for {props.name} didn’t load.</p>
        <Button variant="quiet" icon="refresh" onClick={() => { setFailed(false); retry(n => n + 1); }}>Retry chart</Button>
      </Card>
      {fallback}
    </>
  );
  if (!wheel) return <div role="status" aria-label="Loading chart"><SkeletonCard lines={5} /></div>;
  return <Reading {...props} wheel={wheel} />;
}

function Reading({ symbol, name, born, kind, assetType, children, wheel }: ChartProps & { wheel: Wheel }) {
  const { date, place, chart, approximate } = wheel;
  const crypto = kind === 'crypto' ? cryptoChart(symbol) : undefined;
  const commodity = kind === 'commodity' ? commodityChart(symbol) : undefined;
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => setNow(new Date()), 60_000);
    return () => clearInterval(timer);
  }, []);
  const report = useMemo(() => getPersonalizedFibonacciReport(chart, name, now), [chart, name, now]);
  const genesisDate = date ? fmtGenesisDate(date) : born.match(/\d{1,2} [A-Za-z]{3} \d{4}/)?.[0] ?? '';
  return (
    <>
      <div id="signal-sky" tabIndex={-1} className="scroll-mt-[calc(8.5rem+env(safe-area-inset-top))]">
        <AssetSky symbol={symbol} name={name} chart={chart} genesisDate={genesisDate} assetType={assetType}>
          {children}
        </AssetSky>
      </div>
      <div id="signal-houses" tabIndex={-1} className="scroll-mt-[calc(8.5rem+env(safe-area-inset-top))]">
        <Section title="Financial houses">
          <Panel className="grid gap-8 lg:grid-cols-[260px_minmax(0,1fr)] lg:gap-14">
            <div className="flex flex-col gap-5">
              <dl className="flex flex-col gap-4">
                <div>
                  <dt className="text-[14px] font-semibold text-ink-muted">Chart origin</dt>
                  <dd className="font-display text-[22px] text-ink">{born}</dd>
                  {date && <dd className="text-[15px] tabular-nums text-ink-2">{fmtGenesisTime(date)}</dd>}
                </div>
                <div>
                  <dt className="text-[14px] font-semibold text-ink-muted">Chart location</dt>
                  {place && <dd className="text-[16px] text-ink">{place}</dd>}
                  <dd className="text-[15px] tabular-nums text-ink-2">{fmtCoord(chart.birthLatitude)}, {fmtCoord(chart.birthLongitude)}</dd>
                </div>
              </dl>
              {approximate && <p className="text-[15px] leading-relaxed text-ink-2">The time or location is approximate. House positions can shift with either.</p>}
            </div>
            {commodity
              ? <CommodityInterpretation commodity={commodity} chart={chart} name={name} />
              : <AssetInterpretation crypto={crypto} chart={chart} name={name} />}
          </Panel>
        </Section>
      </div>
      <div id="signal-fibonacci" tabIndex={-1} className="scroll-mt-[calc(8.5rem+env(safe-area-inset-top))]">
        <PersonalizedFibCard report={report} symbol={symbol} name={name} />
      </div>
    </>
  );
}
