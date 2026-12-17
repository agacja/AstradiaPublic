import { useEffect, useState } from 'react';
import { KabbalahPersonal } from './KabbalahPersonal';
import { AssetFilter, NothingFound } from './signals/AssetFilter';
import { grouped, kindName, nameOf, type KindFilter } from './signals/assets';
import { outlookOf, signedScore, summaryOf, useKabbalahScores, type KabbalahScores } from './signals/kabbalah';
import {
  AssetLogo, AssetWatermark, Button, Card, cn, Collapse, Disclosure, Icon, Mark, NightPanel, Page, PageHeader, Section, Segmented,
  Skeleton, SkeletonCard, SkeletonText, StateLabel, tidy,
} from '../redesign/ui';

type KabData = KabbalahScores;
type KabIndicator = NonNullable<KabData['globalIndicators']>[number];

const MARKETS_INTRO =
  "An experimental asset reading using seven classical planets, the GRA letter map and a conventional Tree of Life overlay. Bullish and bearish points are custom interpretations of symbolism. The texts do not supply these market weights, and this score is not a calibrated probability or the bot's trading signal.";
const QUOTE = 'Shabbat 156a debates whether Israel is subject to astrological influence. It does not establish a formula for asset returns.';
const FOOTNOTE =
  'Tropical positions use the shared ephemeris provider, with its astronomy fallback. This model scores seven classical planets and selected money-house conditions; it does not implement full house-ruler, dignity, reception or natal-pattern analysis. Scores are display-only.';
const BIRTHS =
  'A company is born on the day its shares first traded, at its headquarters of that day. Where the minute is not on record the opening of its exchange is taken, and where a birth place or time is assumed the house effects are reduced.';
const GLOBALS_NOTE = 'Custom calendar and sky-condition contributions included in every asset score. These financial weights are unvalidated.';

/** Which sub-view the current URL points at: an asset symbol, 'PERSONAL', or null. */
function symbolFromPath(): string | null {
  const m = window.location.pathname.toLowerCase().match(/^\/kabbalah\/([a-z0-9]+)\/?$/);
  if (!m) return null;
  return m[1] === 'personal' ? 'PERSONAL' : m[1].toUpperCase();
}

/** "Kislev — mazal Keshet (Sagittarius)" → ["Kislev", "Mazal Keshet, Sagittarius"]. */
function splitMazal(text = ''): [string, string] {
  const [month, rest = ''] = text.split(' — ');
  const m = rest.match(/^mazal (.+?) \((.+)\)$/);
  return [month, m ? `Mazal ${m[1]}, ${m[2]}` : tidy(rest)];
}

/** "Shabbatai (Saturn)" → ["Shabbatai", "Saturn"]. */
function splitRuler(text = ''): [string, string] {
  const m = text.match(/^(.+?) \((.+)\)$/);
  return m ? [m[1], m[2]] : [text, ''];
}

/**
 * One channel: its mark and name, with the engine's working behind the group's
 * toggle. The server sends a channel's direction and never its points, so a
 * list that mixes directions (`lean`) names each one in a word.
 */
function IndicatorRow({ ind, working, tone = 'light', lean = false }: { ind: KabIndicator; working: boolean; tone?: 'light' | 'night'; lean?: boolean }) {
  const o = outlookOf(ind.impact);
  const night = tone === 'night';
  const leanInk = o.kind === 'up' ? (night ? 'text-gold-bright' : 'text-gold-ink') : o.kind === 'down' ? (night ? 'text-rose-bright' : 'text-rose-ink') : night ? 'text-night-muted' : 'text-ink-muted';
  return (
    <li className="flex flex-col gap-1">
      <div className="flex items-start justify-between gap-4">
        <span className="flex min-w-0 items-start gap-3">
          <Mark kind={o.kind} tone={tone} className="mt-[7px]" />
          <span className={cn('text-[16px] font-semibold leading-snug', night ? 'text-night-ink' : 'text-ink')}>{tidy(ind.indicator)}</span>
        </span>
        {lean && <span className={cn('shrink-0 text-[15px] font-semibold', leanInk)}>{o.word}</span>}
      </div>
      <Collapse open={working}>
        <p className={cn('pb-1 pl-[23px] text-[15px] leading-normal', night ? 'text-night-ink-2' : 'text-ink-2')}>{tidy(ind.description)}</p>
      </Collapse>
    </li>
  );
}

/** A group of channels in the detail view: mercy, severity, neutral, market-wide. */
function ChannelGroup({ title, hebrew, note, items, mixed = false }: { title: string; hebrew?: string; note: string; items: KabIndicator[]; mixed?: boolean }) {
  const [working, setWorking] = useState(false);
  return (
    <Card className="flex flex-col gap-5">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h3 className="flex items-baseline gap-2.5 font-display text-[26px] leading-tight text-ink md:text-[30px]">
          {title}
          {hebrew && <span className="font-sans text-[15px] font-normal text-ink-muted">{hebrew}</span>}
        </h3>
        <span className="text-[15px] text-ink-muted">
          {items.length} {items.length === 1 ? 'channel' : 'channels'}
        </span>
      </div>
      <Collapse open={working}>
        <p className="pb-1 text-[15px] leading-normal text-ink-muted">{note}</p>
      </Collapse>
      <ul className="m-0 flex list-none flex-col gap-3.5 p-0">
        {items.map((ind, i) => (
          <IndicatorRow key={i} ind={ind} working={working} lean={mixed} />
        ))}
      </ul>
      <Button variant="text" chevron aria-expanded={working} onClick={() => setWorking((v) => !v)} className="mt-auto self-start">
        {working ? 'Hide the working' : 'Show the working'}
      </Button>
    </Card>
  );
}

/** The same asset and market-wide channels shown in Kabbalah and Signals. */
export function KabbalahChannels({ data, symbol }: { data: KabbalahScores; symbol: string }) {
  const r = data.results?.[symbol];
  if (!r) return null;
  const [ruler] = splitRuler(data.dayRuler);
  const groups: Array<{ title: string; hebrew?: string; note: string; items: KabIndicator[]; mixed?: boolean }> = [
    { title: 'Mercy', hebrew: 'shefa', note: 'Positive model contributions, including any reduction of bearish points.', items: r.indicators.filter((i) => i.impact === 'BULLISH') },
    { title: 'Severity', hebrew: 'din', note: 'Negative model contributions before any displayed pair relief.', items: r.indicators.filter((i) => i.impact === 'BEARISH') },
    { title: 'Unstable and neutral', note: 'Qualitative or zero-point conditions; no directional contribution.', items: r.indicators.filter((i) => i.impact !== 'BULLISH' && i.impact !== 'BEARISH'), mixed: true },
  ];

  return (
    <Section
      title="Where the score comes from"
      description={<>{data.hebrewDate} · {tidy(data.monthMazal ?? '')} · Shemitah year {data.shemitahYear} of 7 · Day ruled by {ruler}</>}
    >
      <div className="grid grid-cols-1 items-start gap-5 md:grid-cols-2">
        {groups
          .filter((g) => g.items.length > 0)
          .map((g) => (
            <ChannelGroup key={g.title} title={g.title} hebrew={g.hebrew} note={g.note} items={g.items} mixed={g.mixed} />
          ))}
        {data.globalIndicators && data.globalIndicators.length > 0 && (
          <ChannelGroup title="Market-wide" note={GLOBALS_NOTE} items={data.globalIndicators} mixed />
        )}
      </div>
    </Section>
  );
}

/** Today's calendar context, on the night panel. */
function TodayPanel({ data }: { data: KabData }) {
  const [working, setWorking] = useState(false);
  const [month, mazal] = splitMazal(data.monthMazal);
  const [ruler, rulerPlanet] = splitRuler(data.dayRuler);
  const stats: Array<[string, string, string]> = [
    ['Hebrew date', data.hebrewDate ?? '', ''],
    ['Month', month, mazal],
    ['Shemitah cycle', `Year ${data.shemitahYear} of 7`, ''],
    ['Day ruler', ruler, rulerPlanet],
  ];
  return (
    <section data-settle aria-label="Today">
      <NightPanel>
        <div className="flex flex-col gap-9">
          <h2 className="font-display text-[30px] leading-[1.08] text-night-ink md:text-[42px]">Today</h2>
          <dl className="m-0 grid grid-cols-2 gap-x-6 gap-y-6 md:grid-cols-4">
            {stats.map(([label, value, sub]) => (
              <div key={label} className="flex min-w-0 flex-col gap-1.5">
                <dt className="text-[14px] font-semibold text-night-muted">{label}</dt>
                <dd className="m-0 font-display text-[24px] leading-tight text-night-ink md:text-[28px]">{value}</dd>
                {sub && <dd className="m-0 text-[15px] text-night-ink-2">{sub}</dd>}
              </div>
            ))}
          </dl>
          {data.globalIndicators && data.globalIndicators.length > 0 && (
            <div className="flex flex-col gap-4">
              <h3 className="text-[17px] font-semibold text-night-ink">In every score today</h3>
              <Collapse open={working}>
                <p className="pb-1 text-[15px] text-night-ink-2">{GLOBALS_NOTE}</p>
              </Collapse>
              <ul className="m-0 flex list-none flex-col gap-3.5 p-0">
                {data.globalIndicators.map((g, i) => (
                  <IndicatorRow key={i} ind={g} working={working} tone="night" lean />
                ))}
              </ul>
              <Button variant="textNight" chevron aria-expanded={working} onClick={() => setWorking((v) => !v)} className="self-start">
                {working ? 'Hide the working' : 'Show the working'}
              </Button>
            </div>
          )}
        </div>
      </NightPanel>
    </section>
  );
}

function MarketsSkeleton() {
  return (
    <div role="status" aria-live="polite" className="flex flex-col gap-14 md:gap-20">
      <span className="sr-only">Loading the market channels</span>
      <div aria-hidden="true" className="flex flex-col gap-4">
        <Skeleton className="h-10 w-[70%] max-w-[560px] md:h-14" />
        <Skeleton className="h-4 w-[85%] max-w-[620px]" />
      </div>
      <div aria-hidden="true" className="flex flex-col gap-8 rounded-[26px] bg-night p-5 md:rounded-[32px] md:p-11">
        <Skeleton tone="night" className="h-9 w-40" />
        <div className="grid grid-cols-2 gap-6 md:grid-cols-4">
          {Array.from({ length: 4 }, (_, i) => (
            <div key={i} className="flex flex-col gap-2">
              <Skeleton tone="night" className="h-3.5 w-20" />
              <Skeleton tone="night" className="h-7 w-28" />
            </div>
          ))}
        </div>
        <SkeletonText tone="night" lines={3} className="max-w-[640px]" />
      </div>
      <div aria-hidden="true" className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
        {Array.from({ length: 6 }, (_, i) => (
          <SkeletonCard key={i} lines={2} />
        ))}
      </div>
    </div>
  );
}

export function KabbalahAstrology({ personalOnly = false, onUpgrade, onCreateChart }: { personalOnly?: boolean; onUpgrade?: () => void; onCreateChart?: () => void }) {
  const [detail, setDetail] = useState<string | null>(symbolFromPath());
  const { data, error, retry } = useKabbalahScores(!personalOnly && detail !== 'PERSONAL');
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState<KindFilter>('all');

  // keep the view in sync with browser back/forward
  useEffect(() => {
    const onPop = () => setDetail(symbolFromPath());
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);

  const openDetail = (sym: string) => {
    window.history.pushState({}, '', `/kabbalah/${sym.toLowerCase()}`);
    setDetail(sym);
    window.scrollTo(0, 0);
  };
  const goMarkets = () => {
    window.history.pushState({}, '', '/kabbalah');
    setDetail(null);
  };
  const goPersonal = () => {
    window.history.pushState({}, '', '/kabbalah/personal');
    setDetail('PERSONAL');
    window.scrollTo(0, 0);
  };

  const isPersonal = personalOnly || detail === 'PERSONAL';

  const toggle = (
    <div data-settle className="-mb-6 flex md:-mb-10">
      <Segmented
        label="Kabbalah views"
        value={isPersonal ? 'personal' : 'markets'}
        onChange={(next) => {
          if (next === 'personal') goPersonal();
          // TODO(redesign): unlocked by the mock (personalOnly is false for Markets).
          else if (personalOnly) onUpgrade?.();
          else goMarkets();
        }}
        options={[
          { value: 'markets', label: personalOnly ? 'Markets · Upgrade' : 'Markets' },
          { value: 'personal', label: 'Your chart' },
        ]}
      />
    </div>
  );

  // ── Personal full-life analysis ───────────────────────────────────────────
  if (isPersonal) {
    return (
      <Page>
        {toggle}
        <KabbalahPersonal onCreateChart={onCreateChart} />
      </Page>
    );
  }

  if (!data) {
    return (
      <Page>
        {toggle}
        {error ? (
          <Card data-settle className="flex flex-col items-start gap-4">
            <p className="text-[17px] font-semibold text-ink">The market channels did not load.</p>
            <p className="text-[16px] text-ink-2">{error}. Check your connection and try again.</p>
            <Button variant="quiet" icon="refresh" onClick={retry}>
              Try again
            </Button>
          </Card>
        ) : (
          <MarketsSkeleton />
        )}
      </Page>
    );
  }

  const sources = (
    <Disclosure title="Sources and method">
      <ul className="m-0 flex max-w-[78ch] list-disc flex-col gap-2 pb-1 pl-5 pt-1 text-[15px] leading-[1.55] text-ink-2">
        <li>{MARKETS_INTRO}</li>
        <li>The score is shown in steps of five and includes calendar context and pair relief.</li>
        <li>{data.calendarConvention}. {BIRTHS}</li>
        <li>{FOOTNOTE}</li>
        <li>{QUOTE}</li>
        <li>
          {data.modelVersion} · Calculated {data.calculatedAt}
        </li>
      </ul>
    </Disclosure>
  );

  // ── Asset detail page ─────────────────────────────────────────────────────
  if (detail && data.results?.[detail]) {
    const r = data.results[detail];
    const asset = { symbol: detail, asset: r.asset };
    const o = outlookOf(r.outlook);

    return (
      <Page>
        {toggle}
        <div data-settle className="relative isolate flex flex-col gap-6">
          <AssetWatermark symbol={detail} className="right-0 w-[min(44vw,250px)] md:right-6" />
          <Button variant="text" icon="arrowLeft" onClick={goMarkets} className="relative self-start">
            All markets
          </Button>
          <header className="relative flex flex-wrap items-end justify-between gap-x-10 gap-y-6">
            <div className="relative flex min-w-0 max-w-[720px] flex-1 basis-[420px] flex-col gap-3">
              <p className="flex items-center gap-2 text-[15px] font-semibold text-ink-muted">
                <AssetLogo symbol={detail} size={18} className="text-ink-2" />
                {detail} · {kindName(r.asset?.kind)}
              </p>
              <h1 className="font-display text-[40px] leading-[1.04] text-ink [text-wrap:balance] md:text-[64px]">{nameOf(asset)}</h1>
              {r.asset && <p className="text-[16px] text-ink-muted">{r.asset.born}</p>}
              <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2 [text-wrap:pretty] md:text-[19px]">{summaryOf(r.summary)}</p>
            </div>
            <div className="relative flex flex-col items-start gap-2 md:items-end">
              <span className={cn('font-display text-[64px] leading-none tabular-nums lining-nums md:text-[88px]', o.ink)}>{signedScore(r.score)}</span>
              <StateLabel kind={o.kind} className="text-[17px]">
                {o.word}
              </StateLabel>
            </div>
          </header>
        </div>

        <KabbalahChannels data={data} symbol={detail} />

        <div data-settle className="-mt-6 md:-mt-10">
          <Disclosure title="Sources and method">
            <ul className="m-0 flex max-w-[78ch] list-disc flex-col gap-2 pb-1 pl-5 pt-1 text-[15px] leading-[1.55] text-ink-2">
              <li>{MARKETS_INTRO}</li>
              <li>The score is shown in steps of five and includes calendar context and pair relief.</li>
              <li>{data.calendarConvention}. {BIRTHS}</li>
              <li>{FOOTNOTE}</li>
              <li>{QUOTE}</li>
              <li>
                {data.modelVersion} · Calculated {data.calculatedAt}
              </li>
            </ul>
          </Disclosure>
        </div>
      </Page>
    );
  }

  // ── Overview ──────────────────────────────────────────────────────────────
  const rows = Object.entries(data.results ?? {})
    .map(([symbol, r]) => ({ symbol, asset: r.asset, score: r.score }))
    .sort((a, b) => b.score - a.score || nameOf(a).localeCompare(nameOf(b)));
  const top = rows[0];
  const bottom = rows[rows.length - 1];
  const headline =
    top && top.score > 0 && bottom.score < 0
      ? `${nameOf(top)} leads, ${nameOf(bottom)} trails`
      : top && top.score > 0
        ? `${nameOf(top)} leads the channels`
        : bottom && bottom.score < 0
          ? `No market leans up today`
          : 'The channels are quiet today';
  const groups = grouped(rows, query, kind);

  return (
    <Page>
      {toggle}
      <PageHeader
        title={headline}
        lead="An experimental, symbolic reading of each market's birth chart through the seven classical planets. It is not a forecast, and it is separate from the Western signals."
      />

      <TodayPanel data={data} />

      <div data-settle className="-mb-6 md:-mb-10">
        <AssetFilter query={query} onQuery={setQuery} kind={kind} onKind={setKind} />
      </div>
      {groups.length === 0 && <NothingFound query={query} />}
      {groups.map((group) => (
        <Section key={group.id} title={group.title}>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 md:gap-5 lg:grid-cols-3">
            {group.rows.map((row) => {
              const r = data.results![row.symbol];
              const o = outlookOf(r.outlook);
              return (
                <button
                  type="button"
                  key={row.symbol}
                  onClick={() => openDetail(row.symbol)}
                  className="flex min-w-0 flex-col gap-4 rounded-[24px] border border-line bg-vellum p-5 text-left transition-colors duration-200 hover:border-line-strong hover:bg-[#faf8ff] md:p-7"
                >
                  <span className="flex items-start justify-between gap-4">
                    <span className="flex min-w-0 flex-col gap-1.5">
                      <span className="flex items-center gap-1.5 text-[14px] font-semibold text-ink-muted">
                        <AssetLogo symbol={row.symbol} size={18} className="text-ink" />
                        {row.symbol}
                      </span>
                      <span className="font-display text-[28px] leading-[1.04] text-ink [text-wrap:balance] md:text-[30px]">{nameOf(row)}</span>
                    </span>
                    <span className={cn('font-display text-[40px] leading-none tabular-nums lining-nums md:text-[46px]', o.ink)}>{signedScore(r.score)}</span>
                  </span>
                  <StateLabel kind={o.kind}>{o.word}</StateLabel>
                  <span className="text-[15px] leading-snug text-ink-2 [text-wrap:pretty]">{summaryOf(r.summary)}</span>
                  <span className="mt-auto inline-flex items-center gap-1.5 pt-1 text-[16px] font-semibold text-violet-ink">
                    Full breakdown
                    <Icon name="chevronRight" size={18} />
                  </span>
                </button>
              );
            })}
          </div>
        </Section>
      ))}

      <div data-settle className="-mt-6 md:-mt-10">
        {sources}
      </div>
    </Page>
  );
}
