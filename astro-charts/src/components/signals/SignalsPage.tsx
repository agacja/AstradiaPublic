import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useServerSignals } from '../../hooks/useServerSignals';
import { serverSignalToCardSignal, signalTone } from '../../utils/bot-signal';
import type { CryptoSignal } from '../../hooks/useCryptoSignals';
import { signalStrengthText, SIGNAL_STRENGTH_HINT } from '../../utils/signal-strength';
import { AssetSignalContext } from '../../hooks/useAssetBotSignal';
import { KabbalahChannels } from '../KabbalahAstrology';
import { AssetSignalSummary } from '../AssetSignalSummary';
import { category } from './asset-birth';
import { SignalChart, SignalPrice } from './SignalChart';
import {
  AssetLogo, AssetWatermark, Button, Card, cn, Icon, Mark, Page, PageHeader, ReadMore, Section, SkeletonCard, StateLabel, tidy, type MarkKind,
} from '../../redesign/ui';
import { AssetFilter, NothingFound } from './AssetFilter';
import { grouped, kindName, nameOf, type AssetRow, type KindFilter } from './assets';
import { outlookOf, signedScore, summaryOf, useKabbalahScores, type KabbalahScores } from './kabbalah';

type KabbalahScore = NonNullable<KabbalahScores['results']>[string];

/** One asset with both of its signals. */
interface Row extends AssetRow {
  signal?: CryptoSignal;
  kabbalah?: KabbalahScore;
}

const TONE: Record<ReturnType<typeof signalTone>, MarkKind> = { bullish: 'up', bearish: 'down', volatile: 'live', neutral: 'neutral' };

/** "SHORT (tiny)" → ["Short", "tiny"]: the word leads, the reason sits beside it. */
function actionOf(signal: CryptoSignal | undefined): [string, string] {
  if (!signal || signal.source === 'unavailable') return ['Signal unavailable', ''];
  const [, word = signal.action, reason = ''] = /^(.*?)\s*\((.*)\)$/.exec(signal.action) ?? [];
  return [word.charAt(0).toUpperCase() + word.slice(1).toLowerCase(), reason.toLowerCase()];
}

/** Which asset the address names: /signals/nvda → NVDA. */
function symbolFromPath(path: string): string | null {
  const m = path.match(/^\/signals\/([A-Za-z0-9]+)\/?$/);
  return m ? m[1].toUpperCase() : null;
}

/** The three pressures of a signal as one bar. */
function Pressures({ signal }: { signal: CryptoSignal }) {
  const parts = [
    { name: 'Bullish', value: signal.bullish ?? 0, bar: 'bg-gold' },
    { name: 'Bearish', value: signal.bearish ?? 0, bar: 'bg-rose' },
    { name: 'Volatility', value: signal.volatility ?? 0, bar: 'bg-violet' },
  ].filter((part) => part.value > 0);
  const total = parts.reduce((sum, part) => sum + part.value, 0);
  if (total === 0) return null;
  return (
    <span className="flex h-2.5 gap-[3px] overflow-hidden rounded-full" role="img" aria-label={parts.map((part) => `${part.name} ${Math.round(part.value)}`).join(', ')}>
      {parts.map((part) => (
        <span key={part.name} className={cn('h-full', part.bar)} style={{ width: `${(part.value / total) * 100}%` }} />
      ))}
    </span>
  );
}

/** Keep the same reading order in the directory and above the price chart. */
function Readings({ row, detail = false, loading }: { row: Row; detail?: boolean; loading: boolean }) {
  const { signal, kabbalah } = row;
  const [word, reason] = actionOf(signal);
  const lean = kabbalah ? outlookOf(kabbalah.outlook) : null;
  const label = detail ? 'text-[20px] sm:text-[22px]' : 'text-[17px]';
  const strength = signal?.bullish !== undefined ? signalStrengthText(signal.direction) : '';
  return (
    <span className="grid min-w-0 grid-cols-2 divide-x divide-line text-[14px] leading-snug text-ink-muted [overflow-wrap:anywhere]">
      <span className="flex flex-col gap-1 pr-3">
        Western
        <StateLabel kind={TONE[signalTone(signal)]} className={label}>
          {!signal && loading ? 'Reading…' : word}
        </StateLabel>
        {reason && <span>{reason}</span>}
        {strength && (detail || !reason) && <span title={SIGNAL_STRENGTH_HINT}>{strength}</span>}
      </span>
      <span className="flex flex-col gap-1 pl-3 sm:pl-4">
        Kabbalah
        {kabbalah && lean ? (
          <>
            <StateLabel kind={lean.kind} className={label}>{lean.word}</StateLabel>
            <span className="tabular-nums">Score {signedScore(kabbalah.score)}</span>
          </>
        ) : <span>Not read yet</span>}
      </span>
    </span>
  );
}

function SignalCard({ row, onOpen, loading }: { row: Row; onOpen: () => void; loading: boolean }) {
  const { signal } = row;
  return (
    <button
      type="button"
      id={`signal-row-${row.symbol}`}
      onClick={onOpen}
      className="flex min-w-0 flex-col gap-4 rounded-[22px] border border-line bg-vellum p-5 text-left transition-colors duration-200 hover:border-line-strong hover:bg-[#faf8ff] xl:p-6"
    >
      <span className="flex items-start justify-between gap-4">
        <span className="flex min-w-0 flex-col gap-1">
          <span className="flex items-center gap-1.5 text-[14px] font-semibold text-ink-muted [overflow-wrap:anywhere]">
            <AssetLogo symbol={row.symbol} size={17} className="text-ink" />
            {row.symbol}
          </span>
          <span className="font-display text-[26px] leading-[1.1] text-ink [overflow-wrap:anywhere] [text-wrap:balance]">{nameOf(row)}</span>
        </span>
        <Icon name="chevronRight" size={20} className="mt-1 shrink-0 text-ink-muted" />
      </span>
      <Readings row={row} loading={loading} />
      {signal?.bullish !== undefined && (
        <span className="mt-auto">
          <Pressures signal={signal} />
        </span>
      )}
    </button>
  );
}

function Reading({ reading }: { reading: NonNullable<CryptoSignal['natalReadings']>[number] }) {
  return (
    <li className="flex flex-col gap-0.5">
      <p className="text-[16px] font-semibold leading-snug text-ink">{tidy(reading.indicator)}</p>
      <p className="text-[15px] leading-relaxed text-ink-2">{tidy(reading.description)}</p>
    </li>
  );
}

/** Transfer keyboard focus to the same section as the visual jump. */
function jumpTo(id: string) {
  const target = document.getElementById(id);
  target?.focus({ preventScroll: true });
  target?.scrollIntoView({ block: 'start' });
}

/** One asset's page: its price, its Western signal with the reading behind it, and its Kabbalah score. */
function SignalDetail({ row, western, scores, onBack, onKabbalah }: {
  row: Row;
  western: ReturnType<typeof useServerSignals>;
  scores: ReturnType<typeof useKabbalahScores>;
  onBack: () => void;
  onKabbalah: (symbol: string) => void;
}) {
  const { signal, kabbalah, asset, symbol } = row;
  const [chartReady, setChartReady] = useState(false);
  const assetType = category(symbol, asset?.kind);
  const readings = signal?.natalReadings ?? [];
  const lean = kabbalah ? outlookOf(kabbalah.outlook) : null;
  const readingList = readings.length > 0 && (
    <Card className="flex flex-col gap-4">
      <h3 className="font-display text-[26px] leading-tight text-ink">What its birth chart meets today</h3>
      <ul className="m-0 flex list-none flex-col gap-4 p-0">
        {readings.slice(0, 3).map((reading, i) => <Reading key={i} reading={reading} />)}
      </ul>
      {readings.length > 3 && (
        <ReadMore label={`Show all ${readings.length}`}>
          <ul className="m-0 flex list-none flex-col gap-4 p-0 pt-1">
            {readings.slice(3).map((reading, i) => <Reading key={i} reading={reading} />)}
          </ul>
        </ReadMore>
      )}
    </Card>
  );
  const fallback = (
    <Section title="By Western astrology">
      <Card><AssetSignalSummary signal={signal} loading={western.loading} error={western.error} /></Card>
      {readingList}
    </Section>
  );
  return (
    <Page className="gap-9 md:gap-12">
      <header data-settle className="relative isolate flex flex-wrap items-center justify-between gap-x-6 gap-y-4">
        <AssetWatermark symbol={row.symbol} className="w-[min(34vw,164px)]" />
        <div className="relative flex min-w-0 flex-1 basis-[250px] flex-col gap-2 [overflow-wrap:anywhere]">
          <p className="flex items-center gap-2 text-[15px] font-semibold text-ink-muted">
            <AssetLogo symbol={row.symbol} size={18} className="text-ink-2" />
            {row.symbol} · {kindName(asset?.kind)}
          </p>
          <h1 className="font-display text-[40px] leading-[1.04] text-ink [text-wrap:balance] md:text-[56px]">{nameOf(row)}</h1>
          {asset && <p className="text-[16px] text-ink-2">{asset.born}</p>}
        </div>
        <div className="relative min-w-0 max-w-[410px] flex-1 basis-[320px]">
          <Readings row={row} loading={western.loading} detail />
        </div>
      </header>
      <nav className="sticky top-[calc(4rem+env(safe-area-inset-top))] z-20 -my-4 flex items-center justify-between gap-1 border-y border-line bg-paper py-1 sm:justify-start sm:gap-4 md:gap-6 [&>button]:text-[13px] min-[380px]:[&>button]:text-[14px] sm:[&>button]:text-[15px]" aria-label="On this asset">
        <Button variant="text" icon="arrowLeft" aria-label="All signals" onClick={onBack} className="min-w-11 shrink-0 text-ink-2">
          <span className="hidden sm:inline">All signals</span>
        </Button>
        {assetType && <>
          <Button variant="text" aria-label="Chart & transits" disabled={!chartReady} onClick={() => jumpTo('signal-sky')}>
            <span>Chart<span className="hidden sm:inline"> &amp; transits</span></span>
          </Button>
          <Button variant="text" aria-label="Financial houses" disabled={!chartReady} onClick={() => jumpTo('signal-houses')}>
            <span className="hidden sm:inline">Financial houses</span><span className="sm:hidden">Houses</span>
          </Button>
          <Button variant="text" disabled={!chartReady} onClick={() => jumpTo('signal-fibonacci')}>Fibonacci</Button>
        </>}
        <Button variant="text" onClick={() => jumpTo('signal-kabbalah')}>Kabbalah</Button>
      </nav>

      <SignalPrice row={row} />
      {western.error && (
        <Card className="flex flex-wrap items-center justify-between gap-3">
          <span role="alert">The Western reading didn’t load.</span>
          <Button variant="quiet" icon="refresh" onClick={() => void western.refreshSignals()}>Try again</Button>
        </Card>
      )}
      {asset && assetType ? (
        <AssetSignalContext.Provider value={{ symbol, signal, authenticated: western.authenticated, loading: western.loading, error: western.error }}>
          <SignalChart key={asset.kind} symbol={symbol} name={nameOf(row)} assetType={assetType}
            kind={asset.kind} born={asset.born} onReady={setChartReady} fallback={fallback}>{readingList}</SignalChart>
        </AssetSignalContext.Provider>
      ) : fallback}

      <div id="signal-kabbalah" tabIndex={-1} className="scroll-mt-[calc(8.5rem+env(safe-area-inset-top))]">
        <Section title="By Kabbalah">
          {kabbalah && lean ? (
            <Card className="flex flex-col gap-5 md:flex-row md:items-start md:justify-between md:gap-12">
              <div className="flex max-w-[60ch] flex-col gap-3">
                <StateLabel kind={lean.kind} className="text-[17px]">{lean.word}</StateLabel>
                <p className="text-[17px] leading-relaxed text-ink-2">{summaryOf(kabbalah.summary)}</p>
                <Button variant="text" iconEnd="chevronRight" onClick={() => onKabbalah(symbol)} className="self-start">
                  Open in Kabbalah
                </Button>
              </div>
              <span className={cn('font-display text-[56px] leading-none tabular-nums lining-nums md:text-[72px]', lean.ink)}>{signedScore(kabbalah.score)}</span>
            </Card>
          ) : scores.error || scores.data ? (
            <Card className="flex flex-wrap items-center justify-between gap-3">
              <span>{scores.error ? 'The Kabbalah reading didn’t load.' : 'No Kabbalah reading is available for this asset.'}</span>
              {scores.error && <Button variant="quiet" icon="refresh" onClick={scores.retry}>Try again</Button>}
            </Card>
          ) : <SkeletonCard lines={2} />}
        </Section>
      </div>
      {scores.data && <KabbalahChannels data={scores.data} symbol={symbol} />}
    </Page>
  );
}

/**
 * The Signals page: every asset the server has a birth chart for, with its
 * signal by Western astrology and by Kabbalah side by side, and each asset's
 * own page behind its card.
 */
export function SignalsPage({ path, onAsset, onKabbalah }: {
  path: string;
  onAsset: (symbol?: string) => void;
  onKabbalah: (symbol: string) => void;
}) {
  const western = useServerSignals();
  const kabbalah = useKabbalahScores(true);
  const detail = symbolFromPath(path);
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState<KindFilter>('all');

  // Return to the asset the member opened even deep in a filtered list.
  const opened = useRef<string | null>(null);
  useLayoutEffect(() => {
    if (detail || !opened.current) return;
    const card = document.getElementById(`signal-row-${opened.current}`);
    card?.focus({ preventScroll: true });
    card?.scrollIntoView({ block: 'center' });
    opened.current = null;
  }, [detail]);

  const rows = useMemo<Row[]>(() => {
    const scores = kabbalah.data?.results ?? {};
    const symbols = [...new Set([...Object.keys(western.signals), ...Object.keys(scores)])];
    return symbols
      .map((symbol): Row => {
        const own = western.signals[symbol];
        return { symbol, asset: own?.asset ?? scores[symbol]?.asset, signal: own ? serverSignalToCardSignal(own) : undefined, kabbalah: scores[symbol] };
      })
      // A coin of the member's without a chart has nothing to show here.
      .filter((row) => row.asset)
      .sort((a, b) => nameOf(a).localeCompare(nameOf(b)));
  }, [western.signals, kabbalah.data]);

  const chosen = detail ? rows.find((row) => row.symbol === detail) : undefined;
  if (chosen) return <SignalDetail key={chosen.symbol} row={chosen} western={western} scores={kabbalah} onBack={() => onAsset()} onKabbalah={onKabbalah} />;
  if (detail) {
    const waiting = western.loading || (!kabbalah.data && !kabbalah.error);
    return (
      <Page>
        <Button variant="text" icon="arrowLeft" onClick={() => onAsset()} className="self-start">All signals</Button>
        {waiting ? <SkeletonCard lines={4} /> : (
          <Card className="flex flex-col items-start gap-4">
            <p>{western.error || kabbalah.error ? 'We couldn’t load this asset.' : `No signals are listed for ${detail}.`}</p>
            {(western.error || kabbalah.error) && <Button variant="quiet" icon="refresh" onClick={() => {
              void western.refreshSignals();
              kabbalah.retry();
            }}>Try again</Button>}
          </Card>
        )}
      </Page>
    );
  }

  const groups = grouped(rows, query, kind);
  const shown = groups.reduce((count, group) => count + group.rows.length, 0);
  const filtered = query !== '' || kind !== 'all';
  const failed = !western.loading && !!(kabbalah.data || kabbalah.error);
  return (
    <Page className="gap-6 md:gap-8">
      <PageHeader title="Signals" lead="Compare Western and Kabbalah signals. Open an asset for its chart, transits and financial houses." />
      {rows.length === 0 ? (
        failed ? (
          <Card data-settle className="flex flex-col items-start gap-4">
            <p className="text-[17px] font-semibold text-ink">The signals did not load.</p>
            <p className="text-[16px] text-ink-2">Check your connection and try again.</p>
            <Button
              variant="quiet"
              icon="refresh"
              onClick={() => {
                void western.refreshSignals();
                kabbalah.retry();
              }}
            >
              Try again
            </Button>
          </Card>
        ) : (
          <div role="status" aria-label="Loading the signals" className="grid grid-cols-1 gap-4 sm:grid-cols-2 md:gap-5 xl:grid-cols-3">
            {Array.from({ length: 6 }, (_, i) => (
              <SkeletonCard key={i} lines={2} />
            ))}
          </div>
        )
      ) : (
        <>
          <div data-settle className="flex flex-col gap-3 [&_.rd-noscrollbar]:shrink-0 [&_[role=radiogroup]]:min-w-full [&_[role=radio]]:min-h-11 [&_[role=radio]]:grow [&_[role=radio]]:px-1 min-[360px]:[&_[role=radio]]:px-1.5 min-[420px]:[&_[role=radio]]:px-2.5 md:[&_[role=radio]]:px-3">
            <AssetFilter query={query} onQuery={setQuery} kind={kind} onKind={setKind} />
            <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 border-b border-line pb-3 text-[14px] text-ink-2">
              <div className="flex min-h-9 items-center gap-4">
                <span role="status" className="tabular-nums">{filtered && `${shown} of `}{rows.length} {rows.length === 1 ? 'asset' : 'assets'}</span>
                {filtered && (
                  <Button variant="text" size="sm" className="-my-1 min-h-11" onClick={() => { setQuery(''); setKind('all'); }}>Clear filters</Button>
                )}
              </div>
              <div className="flex flex-wrap items-center gap-x-4 gap-y-2" aria-label="Western pressure bar" role="group">
                <span className="inline-flex items-center gap-1.5"><Mark kind="up" />Bullish</span>
                <span className="inline-flex items-center gap-1.5"><Mark kind="down" />Bearish</span>
                <span className="inline-flex items-center gap-1.5"><Mark kind="live" />Volatility</span>
              </div>
            </div>
            {(western.error || kabbalah.error) && (
              <div role="alert" className="flex flex-wrap items-center justify-between gap-2 text-ink-2">
                <span>{western.error && kabbalah.error ? 'Both' : western.error ? 'Western' : 'Kabbalah'} readings couldn’t refresh.</span>
                <Button variant="quiet" icon="refresh" onClick={() => {
                  if (western.error) void western.refreshSignals();
                  if (kabbalah.error) kabbalah.retry();
                }}>Try again</Button>
              </div>
            )}
          </div>
          {groups.length === 0 && <NothingFound query={query} />}
          {groups.map((group) => (
            <Section key={group.id} title={group.title} className="gap-4">
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 md:gap-5 xl:grid-cols-3">
                {group.rows.map((row) => (
                  <SignalCard key={row.symbol} row={row} loading={western.loading} onOpen={() => {
                    opened.current = row.symbol;
                    onAsset(row.symbol);
                  }} />
                ))}
              </div>
            </Section>
          ))}
        </>
      )}
    </Page>
  );
}
