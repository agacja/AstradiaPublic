import { PositionSizeSelect } from './PositionSizeSelect';
import { useState, useEffect, useMemo, useRef, type ReactNode } from 'react';
import { getRawFinancialAstrologyData } from '../utils/astrology';
import type { NatalChart, RawFinancialAstrologyData, WeightedIndicators } from '../utils/astrology';
import { analysisApi, getAuthToken } from '../utils/api';
import type { ChartMeeting, ChartMeetingInDepth, ChartSync, ChartTone, ChartTransit } from '../utils/api';
import { PlanetGlyph, SignGlyph, SIGN_PATHS, ASPECT_SYMBOLS } from './ui/Glyph';
import { useBotSignals } from '../hooks/useBotSignals';
import { useChartComparison, useChartMeeting } from '../hooks/useChartComparison';
import { useCryptoSignals, type CryptoSignal } from '../hooks/useCryptoSignals';
import { signalStrength, signalStrengthText, SIGNAL_STRENGTH_HINT } from '../utils/signal-strength';
import { SignalSource } from './SignalSource';
import { AssetSignalSummary } from './AssetSignalSummary';
import { botCanTrade, isDailyStrategy } from '../utils/bot-signal';
import { useTradingConfig } from '../hooks/useTradingConfig';
import { useCustomCryptoSignals } from '../hooks/useCustomCryptoSignals';
import { AssetFilter, NothingFound } from './signals/AssetFilter';
import { grouped, type KindFilter } from './signals/assets';
import {
  AssetLogo, hasAssetLogo,
  Button, Card, cn, Disclosure, gsap, Icon, IconButton, Label, Mark, Meter, NightPanel, Page, PageHeader, Panel,
  ReadMore, reducedMotion, refresh, Section, Segmented, Skeleton, SkeletonText, StateLabel, Switch, useGSAP,
  type MarkKind,
} from '../redesign/ui';

// The charts are cast and read by the server, the member's and every asset's with
// one engine (server-rust, comparison.rs). This page shows what it made of them.

// ═══════════════════════════════════════════════════════════════════════════════════════════
// PRESENTATION (REDESIGN.md): gold is what is up or flowing, rose what is down or testing,
// violet the member's own chart. State also shows in form (a filled dot, a ring), never by
// colour alone. The signature is the alignment orbit: the member at the centre, each market
// as far away as its synastry score says.
// ═══════════════════════════════════════════════════════════════════════════════════════════

/** Engine strings carry Unicode planet/zodiac glyphs and emoji; the design draws glyphs as SVG
 *  only. Aspect geometry (☌ ☍ △ □ ✶ ⚹) is plain text in the design language and is kept. */
function stripGlyphs(s: string): string {
  return s
    .replace(/[\u2600-\u260B\u260E-\u26B8\u26BA-\u26FF\u2700-\u2735\u2737-\u27BF]|\uFE0E|\uFE0F|[\u{1F000}-\u{1FAFF}]/gu, '')
    .replace(/\s{2,}/g, ' ')
    .trim();
}

/** The engine shouts some phrases ("HIGH BUBBLE RISK: …"). Runs of two or more capitalised
 *  words, one of them four letters or longer, are set in sentence case; tickers stay. */
function calmCaps(s: string): string {
  return s.replace(/\b[A-Z][A-Z'-]+(?:\s+[A-Z][A-Z'-]+)+\b/g, (run: string, offset: number) => {
    if (!run.split(/\s+/).some((word) => word.replace(/[^A-Z]/g, '').length >= 4)) return run;
    const lower = run.toLowerCase();
    const opensSentence = offset === 0 || /[.:!?]\s*$/.test(s.slice(0, offset));
    return opensSentence ? lower.charAt(0).toUpperCase() + lower.slice(1) : lower;
  });
}
/** Engine text, ready to read: no pictographs, no shouting. */
const readable = (s: string) => calmCaps(stripGlyphs(s));

/** "+12" / "−7" (true minus sign). */
const signed = (n: number) => `${n >= 0 ? '+' : '−'}${Math.abs(Math.round(n))}`;
/** Text colour for a signed number: gold up, rose down, ink at zero. */
const dirInk = (n: number) => (n > 0 ? 'text-gold-ink' : n < 0 ? 'text-rose-ink' : 'text-ink');
/** Engine words in sentence case: "BUY DIP" → "Buy dip". */
const sentence = (s: string) => (s ? s.charAt(0).toUpperCase() + s.slice(1).toLowerCase() : s);

/** Synastry score → state: 70 and up flows, under 50 is tested, in between rests. */
const fitKind = (score: number): MarkKind => (score >= 70 ? 'flow' : score >= 50 ? 'rest' : 'test');

// Caution level → the headline and mark of today's sky.
const CAUTION: Record<'EXTREME' | 'HIGH' | 'MODERATE' | 'LOW', { kind: MarkKind; headline: string }> = {
  LOW: { kind: 'flow', headline: 'Calm skies over the markets today' },
  MODERATE: { kind: 'rest', headline: 'Mixed skies today, moderate caution' },
  HIGH: { kind: 'test', headline: 'Tense skies today, high caution' },
  EXTREME: { kind: 'test', headline: 'Extreme caution under today’s sky' },
};

// Exit predictions based on future transits (for bot coins only)
interface ExitPrediction {
  nextChangeTime: Date | null;
  nextChangeReason: string;
  hoursUntil: number | null;
}

/** Risk tier → the words on the card. */
const riskLabel = (risk: string): string => {
  switch (risk.toUpperCase()) {
    case 'LEVERAGE': return 'Leverage OK';
    case 'SPOT': return 'Spot trade';
    case 'SMALL': return 'Small position';
    case 'TINY': return 'Tiny position';
    case 'NONE':
    case 'NO TRADE': return 'No trade';
    default: return sentence(risk);
  }
};

/** Action → state: long and buy-dip flow up, short and take-profit point down. */
const actionKind = (action: string): MarkKind =>
  action === 'BUY DIP' || action.includes('LONG') ? 'up'
  : action.includes('SHORT') || action === 'TAKE PROFIT' ? 'down'
  : action.toUpperCase().includes('VOLATILE') ? 'test'
  : 'rest';

/** The set's down-right arrow (20px grid, 1.6 stroke, round caps), the mirror of arrowUpRight. */
function ArrowDownRight({ size = 20, className }: { size?: number; className?: string }) {
  return (
    <svg viewBox="0 0 20 20" width={size} height={size} fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={cn('shrink-0', className)}>
      <path d="M6.4 6.4l7.2 7.2M13.6 7.6v6h-6" />
    </svg>
  );
}

/** Drawn trend mark per action: LONG/BUY DIP up, SHORT down, WAIT clock, NO TRADE warning. */
function ActionIcon({ action, size = 20 }: { action: string; size?: number }) {
  if (action === 'BUY DIP' || action.includes('LONG')) return <Icon name="arrowUpRight" size={size} />;
  if (action.includes('SHORT') || action === 'TAKE PROFIT') return <ArrowDownRight size={size} />;
  if (action === 'NO TRADE') return <Icon name="alert" size={size} />;
  if (action.startsWith('WAIT')) return <Icon name="clock" size={size} />;
  return null;
}

/** Exit-watch label ("~14h" + "(→SHORT)") — same derivation every card used before. */
function exitWatchText(p: ExitPrediction | null | undefined): { time: string; reason: string } {
  const time = p?.hoursUntil
    ? `~${p.hoursUntil < 24 ? p.hoursUntil + 'h' : Math.round(p.hoursUntil / 24) + 'd'}`
    : p ? '72h+' : 'Loading...';
  const reason = !p ? ''
    : p.nextChangeReason.includes('SHORT') ? '(→SHORT)'
    : p.nextChangeReason.includes('LONG') ? '(→LONG)'
    : p.nextChangeReason.includes('bad') ? '(→CLOSE)'
    : p.nextChangeReason.includes('volatile') ? '(VOLATILE)' : '(stable)';
  return { time, reason };
}

const EXIT_REASON: Record<string, string> = {
  '(→SHORT)': 'turning short',
  '(→LONG)': 'turning long',
  '(→CLOSE)': 'closing',
  '(VOLATILE)': 'volatile',
  '(stable)': 'stable',
};

/** A coin's own mark before its ticker. Where a set mixes coins with and without a mark,
 *  `slot` keeps the space so the names line up. */
function CoinMark({ sym, size = 18, slot, className }: { sym: string; size?: number; slot?: boolean; className?: string }) {
  if (hasAssetLogo(sym)) return <AssetLogo symbol={sym} size={size} className={cn('text-ink-2', className)} />;
  return slot ? <span aria-hidden="true" className="shrink-0" style={{ width: size, height: size }} /> : null;
}

/** The mark, the bold ticker and the quiet name that head every per-asset card. */
function AssetName({ sym, name, className, slot }: { sym: string; name: string; className?: string; slot?: boolean }) {
  return (
    <p className={cn('flex min-w-0 items-center gap-2', className)}>
      <CoinMark sym={sym} slot={slot} />
      <span className="text-[17px] font-bold text-ink">{sym}</span>
      <span className="truncate text-[15px] text-ink-muted">{name}</span>
    </p>
  );
}

/** One labelled number in a row of numbers. */
function Value({ label, children, kind, title, className }: { label: ReactNode; children: ReactNode; kind?: 'up' | 'down'; title?: string; className?: string }) {
  return (
    <div className="flex items-baseline gap-1.5" title={title}>
      <dt className="text-ink-muted">{label}</dt>
      <dd className={cn('font-semibold tabular-nums', kind === 'up' ? 'text-gold-ink' : kind === 'down' ? 'text-rose-ink' : 'text-ink', className)}>{children}</dd>
    </div>
  );
}

/** Two planets with the aspect between them, drawn with the app's glyphs. */
function AspectPair({ from, to, aspect, toPrefix }: { from: string; to: string; aspect?: string; toPrefix?: string }) {
  return (
    <span className="inline-flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-0.5 font-semibold text-ink">
      <span className="inline-flex items-center gap-1.5"><PlanetGlyph name={from} size={16} strokeWidth={1.7} />{from}</span>
      <span aria-hidden="true" className="px-0.5 text-violet-ink">{aspect ? ASPECT_SYMBOLS[aspect] ?? '→' : '→'}</span>
      <span className="inline-flex items-center gap-1.5"><PlanetGlyph name={to} size={16} strokeWidth={1.7} />{toPrefix}{to}</span>
    </span>
  );
}

/** On phones a set of cards is a row that scrolls sideways and snaps; wider, it is a grid. */
function CardRow({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={cn('rd-noscrollbar -mx-4 flex snap-x snap-mandatory scroll-px-4 gap-4 overflow-x-auto px-4 pb-1 sm:-mx-6 sm:scroll-px-6 sm:px-6 md:mx-0 md:grid md:overflow-visible md:px-0 md:pb-0', className)}>
      {children}
    </div>
  );
}

function RowItem({ children }: { children: ReactNode }) {
  return <div className="flex w-[86%] max-w-[380px] shrink-0 snap-start md:w-auto md:max-w-none">{children}</div>;
}

interface SignalCardViewProps {
  /** Every action, score and risk label on the card comes from this signal. */
  engineSignal?: Omit<CryptoSignal, 'coin'>;
  sym: string;
  name: string;
  /** undefined = not applicable; null = still loading. */
  exitPrediction?: ExitPrediction | null;
  bot?: { coin: string; enabled: boolean; disabled: boolean; onToggle: (checked: boolean) => void };
  custom?: boolean;
}

/** One signal card: the action, its strength, the bullish and bearish pressure, the risk,
 *  where the signal comes from, and the member's own bot switch pinned to the bottom. */
export function SignalCardView(props: SignalCardViewProps) {
  const engine = props.engineSignal;
  const botSource = !!engine?.source;
  const p = { ...props, action: engine?.action ?? 'WAIT (signal unavailable)',
    riskLevel: engine?.risk ?? 'NONE', net: engine?.direction ?? 0,
    yourLuck: engine?.yourLuck ?? 0,
    isVolatile: engine?.action.toUpperCase().includes('VOLATILE') ?? false,
    bullish: engine?.bullish, bearish: engine?.bearish,
    bot: props.bot ? { ...props.bot, risk: engine?.risk ?? 'NONE', disabled: props.bot.disabled || (!props.bot.enabled && !botCanTrade(engine)) } : undefined };
  const risk = engine && isDailyStrategy(engine.strategy) && !engine.blocked && engine.action.startsWith('WAIT') && engine.targetExposure === null
    ? 'Hold' : riskLabel(p.riskLevel);
  const exit = !botSource && p.exitPrediction !== undefined && !p.action.includes('WAIT') && p.action !== 'NO TRADE' ? exitWatchText(p.exitPrediction) : null;
  const hasScores = p.bullish !== undefined && p.bearish !== undefined;
  // Whether the card shows a direction ("Bias"). The strength is read off that
  // number, so a card without one shows no strength either.
  const showsBias = hasScores || (!botSource && !!engine);
  const strength = showsBias ? signalStrength(p.net) : null;
  const kind = actionKind(p.action);
  // "WAIT (trend conflict)": the action stays one big word; the reason joins the line below.
  const split = p.action.match(/^(.*?)\s*\((.+)\)\s*$/);
  const actionWord = split ? split[1] : p.action;
  const actionNote = split ? split[2] : null;
  return (
    <Card className="flex w-full flex-col gap-5">
      <div className="flex items-start justify-between gap-3">
        <AssetName sym={p.sym} name={p.name} slot={!!p.bot || p.custom} />
        {p.custom && (
          <span className="inline-flex shrink-0 items-center gap-1.5 text-[14px] font-semibold text-violet-ink">
            <Icon name="custom" size={16} />
            Your coin
          </span>
        )}
      </div>

      <div className="flex flex-col gap-1">
        <p className={cn('flex items-center gap-2 font-display text-[30px] leading-[1.05]', kind === 'up' ? 'text-gold-ink' : kind === 'down' ? 'text-rose-ink' : 'text-ink')}>
          <ActionIcon action={p.action} size={22} />
          <span className="min-w-0">{sentence(actionWord)}</span>
        </p>
        <p className="text-[15px] font-semibold text-ink-2">{actionNote && <>{sentence(actionNote)} · </>}{risk}</p>
      </div>

      {/* The strength slot is held on every card, so the rows below line up. */}
      <div className="flex flex-col gap-2" title={SIGNAL_STRENGTH_HINT}>
        <Meter value={strength ?? 0} tone={p.net >= 0 ? 'gold' : 'rose'} label={strength !== null ? signalStrengthText(p.net) : undefined} />
        <p className="text-[14px] text-ink-muted">{strength !== null ? signalStrengthText(p.net) : 'Signal strength unavailable'}</p>
      </div>

      <dl className="flex flex-wrap gap-x-5 gap-y-2 text-[15px]">
        {hasScores ? (
          <>
            <Value label="Bullish" kind="up">+{Math.round(p.bullish ?? 0)}</Value>
            <Value label="Bearish" kind="down">−{Math.round(p.bearish ?? 0)}</Value>
          </>
        ) : !botSource && engine ? (
          <Value label="Your luck" className={dirInk(p.yourLuck)}>{signed(p.yourLuck)}</Value>
        ) : (
          <div className="text-ink-muted">Scores unavailable</div>
        )}
        {showsBias && (
          <Value label="Bias" className={dirInk(p.net)} title="Directional rule score from the displayed strategy. Calibration and trend rules can alter the final action; this is not an expected return.">
            {signed(p.net)}
          </Value>
        )}
      </dl>

      {(hasScores || exit) && (hasScores && !botSource || exit) && (
        <div className="flex flex-wrap gap-x-5 gap-y-1.5 text-[15px] text-ink-2">
          {hasScores && !botSource && <span>Your luck <b className={cn('tabular-nums', dirInk(p.yourLuck))}>{signed(p.yourLuck)}</b></span>}
          {exit && (
            <span className="inline-flex flex-wrap items-center gap-x-1.5" title={p.exitPrediction?.nextChangeReason}>
              <Icon name="clock" size={16} className="text-ink-muted" />
              Exit watch
              {p.exitPrediction === null
                ? <span aria-label="Checking" className="inline-block h-3.5 w-12 animate-skeleton rounded-[6px] bg-haze align-middle" />
                : <b className="tabular-nums text-ink">{exit.time}</b>}
              {exit.reason && <span className="text-ink-muted">{EXIT_REASON[exit.reason] ?? exit.reason}</span>}
            </span>
          )}
        </div>
      )}

      {p.isVolatile && (
        <p className="flex items-start gap-2 text-[15px] font-medium text-rose-ink">
          <Icon name="alert" size={18} className="mt-0.5" />
          Two-sided pressure, direction uncertain
        </p>
      )}

      <SignalSource signal={engine} />

      {!!engine?.natalReadings?.length && (
        <Disclosure title="How today’s sky touches its chart">
          <ul className="flex flex-col gap-3 pb-1 pt-1">
            {engine.natalReadings.map(reading => (
              <li key={reading.indicator} className="flex flex-col gap-1">
                <p className="text-[15px] font-semibold text-ink">{reading.indicator.replace(': natal house and aspect context', '')}</p>
                <p className="text-[15px] leading-relaxed text-ink-2 [overflow-wrap:anywhere]">{reading.description}</p>
              </li>
            ))}
          </ul>
        </Disclosure>
      )}

      {p.bot && (
        <div className="mt-auto flex flex-col gap-3 rounded-[16px] bg-violet-wash p-4">
          <Switch
            checked={p.bot.enabled}
            disabled={p.bot.disabled}
            onChange={(checked) => p.bot?.onToggle(checked)}
            label={p.bot.enabled ? 'Bot trading on' : 'Bot trading'}
            description={p.bot.enabled ? riskLabel(p.bot.risk) : undefined}
          />
          {p.bot.enabled && <PositionSizeSelect coin={p.bot.coin} />}
        </div>
      )}
    </Card>
  );
}

/** Whether the same planets touch the member's chart and one asset's now. */
function SyncCardView({ asset, yourNet }: { asset: ChartMeeting; yourNet: number }) {
  const sync: ChartSync = asset.sync;
  const verdict: { kind: MarkKind; text: string } = sync.score > 50
    ? { kind: 'flow', text: 'Strong sync: the same cosmic weather' }
    : sync.score > 0
    ? { kind: 'rest', text: 'Partial sync: some alignment' }
    : sync.score < -30
    ? { kind: 'test', text: 'Divergent: different influences' }
    : { kind: 'rest', text: 'Mixed: keep an eye on it' };
  return (
    <Card className="flex w-full flex-col gap-5">
      <AssetName sym={asset.symbol} name={asset.name} />
      <div className="flex flex-col gap-2">
        <p className={cn('font-display text-[46px] leading-none lining-nums tabular-nums', dirInk(sync.score))}>
          {sync.score > 0 ? '+' : ''}{sync.score}%
        </p>
        <StateLabel kind={verdict.kind} className="text-[15px]">{verdict.text}</StateLabel>
      </div>
      <p className="text-[15px] text-ink-2">
        {sync.shared} shared {sync.shared === 1 ? 'transit' : 'transits'}, {sync.aligned} aligned, {sync.opposed} opposed
      </p>
      <dl className="flex flex-wrap gap-x-5 gap-y-1.5 text-[15px]">
        <Value label="Your day" className={dirInk(yourNet)}>{signed(yourNet)}</Value>
        <Value label={`${asset.symbol} today`} className={dirInk(asset.today.net)}>{signed(asset.today.net)}</Value>
      </dl>
      {sync.pairs.length > 0 && (
        <ul className="mt-auto flex flex-col gap-2" aria-label="Shared transit planets">
          {sync.pairs.map((pair) => (
            <li key={pair.planet} className="flex flex-col gap-1 rounded-[14px] bg-violet-wash px-3.5 py-3">
              <p className="flex items-center justify-between gap-3">
                <span className="inline-flex items-center gap-2 font-semibold text-ink"><PlanetGlyph name={pair.planet} size={16} strokeWidth={1.7} />{pair.planet}</span>
                <StateLabel kind={pair.inSync ? 'flow' : 'test'} className="text-[14px]">{pair.inSync ? 'In sync' : 'Opposed'}</StateLabel>
              </p>
              <p className="text-[14px] leading-snug">
                <span className={pair.you.flows ? 'text-gold-ink' : 'text-rose-ink'}>You: {pair.you.angle} to {pair.you.natal}</span>
                <span className="text-ink-muted"> · </span>
                <span className={pair.it.flows ? 'text-gold-ink' : 'text-rose-ink'}>{asset.symbol}: {pair.it.angle} to {pair.it.natal}</span>
              </p>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

/** The Fibonacci points today's sky has reached in one asset's chart. */
function FibCardView({ meeting }: { meeting: ChartMeetingInDepth }) {
  const { fibonacci } = meeting;
  return (
    <Card className="flex w-full flex-col gap-5" aria-label={`${meeting.name} (${meeting.symbol}) Fibonacci timing`}>
      <div className="flex flex-col gap-2">
        <h3 className="font-display text-[24px] leading-tight text-ink">Fibonacci timing</h3>
        <StateLabel kind={TONE_KIND[fibonacci.tone]} className="text-[15px]">{sentence(fibonacci.signal)}</StateLabel>
      </div>
      <p className="text-[16px] leading-relaxed text-ink-2">{fibonacci.text}</p>
      {fibonacci.confluence !== null && (
        <p className="flex items-center gap-2 text-[15px] font-semibold text-gold-ink">
          <Icon name="star" size={18} />
          Fibonacci confluence: {fibonacci.confluence} strong points
        </p>
      )}
      {fibonacci.points.length > 0 ? (
        <div className="flex flex-col gap-2">
          <Label tone="muted">Points reached</Label>
          <ul className="flex flex-col gap-3">
            {fibonacci.points.map((point, i) => (
              <li key={i} className="flex flex-col gap-0.5">
                <AspectPair from={point.planet} to={point.natal} toPrefix="natal " />
                <p className="text-[14px] text-ink-muted">
                  {point.point}, orb <span className="tabular-nums">{point.orb.toFixed(1)}°</span>,{' '}
                  <span className={point.moving === 'exact' ? 'font-semibold text-violet-ink' : undefined}>{point.moving}</span>
                </p>
              </li>
            ))}
          </ul>
        </div>
      ) : (
        <p className="text-[15px] text-ink-muted">No Fibonacci point is reached right now.</p>
      )}
      {fibonacci.dates.length > 0 && (
        <div className="mt-auto flex flex-col gap-2">
          <Label tone="muted">Coming dates</Label>
          <ul className="flex flex-col gap-2.5">
            {fibonacci.dates.map((day, i) => (
              <li key={i} className="grid grid-cols-[96px_minmax(0,1fr)] gap-3 text-[15px]">
                <span className="font-semibold tabular-nums text-ink">{new Date(day.date).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' })}</span>
                <span className="leading-snug text-ink-2">
                  {day.text}
                  {day.high && <span className="font-semibold text-violet-ink"> · High importance</span>}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </Card>
  );
}

/** Account-selected scores, with the batch preview reserved for visitors. */
export function SensitivityCardView({ sym, name, a, outlook, signal, authenticated, loading, error }: {
  sym: string; name: string;
  a: { bullishScore: number; bearishScore: number; volatilityScore: number; netScore: number };
  outlook: string; signal?: CryptoSignal; authenticated?: boolean; loading?: boolean; error?: string | null;
}) {
  if (authenticated) return (
    <Card className="flex w-full flex-col gap-4" aria-label={`${name} (${sym}) bot strategy scores`}>
      <h3 className="font-display text-[24px] leading-tight text-ink">Your bot’s strategy</h3>
      <AssetSignalSummary signal={signal} loading={loading} error={error} />
    </Card>
  );
  const level: MarkKind = a.netScore >= 30 ? 'up' : a.netScore >= 0 ? 'rest' : 'down';
  const o = outlook.toLowerCase();
  const outlookKind: MarkKind = o === 'bullish' ? 'up' : o === 'bearish' ? 'down' : o === 'volatile' ? 'test' : 'rest';
  return (
    <Card className="flex w-full flex-col gap-5" aria-label={`${name} (${sym}) cosmic sensitivity`}>
      <div className="flex flex-col gap-2">
        <h3 className="font-display text-[24px] leading-tight text-ink">Cosmic sensitivity</h3>
        <StateLabel kind={level} className="text-[15px]">Net {signed(a.netScore)}</StateLabel>
      </div>
      <dl className="grid grid-cols-2 gap-x-5 gap-y-3 text-[15px]">
        <Value label="Bullish" kind="up">{Math.round(a.bullishScore)}</Value>
        <Value label="Bearish" kind="down">{Math.round(a.bearishScore)}</Value>
        <Value label="Volatile">{Math.round(a.volatilityScore)}</Value>
        <div className="flex items-baseline gap-1.5"><dt className="text-ink-muted">Outlook</dt><dd><StateLabel kind={outlookKind}>{sentence(outlook)}</StateLabel></dd></div>
      </dl>
    </Card>
  );
}

/** Neptune and Pluto in one asset's chart today. */
function IndicatorCardView({ meeting }: { meeting: ChartMeetingInDepth }) {
  const { neptune, pluto } = meeting;
  return (
    <Card className="flex w-full flex-col gap-6" aria-label={`${meeting.name} (${meeting.symbol}) Neptune and Pluto`}>
      <h3 className="font-display text-[24px] leading-tight text-ink">Neptune and Pluto</h3>
      <div className="flex flex-col gap-2">
        <p className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
          <span className="inline-flex items-center gap-2 text-[16px] font-semibold text-ink"><PlanetGlyph name="Neptune" size={18} strokeWidth={1.7} />Bubble risk</span>
          <StateLabel kind={neptune.risk === 'none' ? 'rest' : 'test'} className="text-[15px]">{sentence(neptune.risk)}</StateLabel>
        </p>
        <p className="text-[15px] leading-relaxed text-ink-2">{neptune.text}</p>
        {neptune.aspects.length > 0 && (
          <ul className="flex flex-col gap-1 text-[14px] text-ink-muted">
            {neptune.aspects.map((text) => <li key={text}>{text}</li>)}
          </ul>
        )}
      </div>
      <div className="flex flex-col gap-2">
        <p className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
          <span className="inline-flex items-center gap-2 text-[16px] font-semibold text-ink"><PlanetGlyph name="Pluto" size={18} strokeWidth={1.7} />Transformation</span>
          <StateLabel kind={pluto.active ? 'live' : 'rest'} className="text-[15px]">Pluto in {pluto.sign}{pluto.active ? ', active' : ''}</StateLabel>
        </p>
        <p className="text-[15px] leading-relaxed text-ink-2">{pluto.text}</p>
        {pluto.aspects.length > 0 && (
          <ul className="flex flex-col gap-1 text-[14px] text-ink-muted">
            {pluto.aspects.map((text) => <li key={text}>{text}</li>)}
          </ul>
        )}
      </div>
    </Card>
  );
}

/* ── The alignment orbit (the screen's signature) ─────────────────────────────────────────── */

const O_SIZE = 600;
const O_C = O_SIZE / 2;
/** Score → distance from the member: a perfect fit sits close, a poor one far out. The rings
 *  are labelled 90 to 60%, where scores live; anything under 55% waits at the outer edge. */
const orbitRadius = (score: number) => 70 + (100 - Math.max(55, Math.min(100, score))) * 4;
const ORBIT_RINGS = [90, 80, 70, 60];
/** How many assets the drawing has room for. The rest are in the list beside it. */
const ORBIT_ROOM = 12;
/** Where the assets stand round the member: evenly, and the right side stays open for the ring labels. */
const orbitAngle = (i: number, n: number) => 28 + ((i + 0.5) * 304) / Math.max(1, n);
const NODE_STYLE: Record<MarkKind, { fill: string; stroke: string; width: number }> = {
  flow: { fill: '#b8800d', stroke: '#b8800d', width: 0 },
  up: { fill: '#b8800d', stroke: '#b8800d', width: 0 },
  rest: { fill: '#fdfcff', stroke: '#a79fcb', width: 1.8 },
  neutral: { fill: '#fdfcff', stroke: '#a79fcb', width: 1.8 },
  test: { fill: '#fdfcff', stroke: '#c8455a', width: 3 },
  down: { fill: '#fdfcff', stroke: '#c8455a', width: 3 },
  live: { fill: '#5646d1', stroke: '#5646d1', width: 0 },
};

function AlignmentOrbit({ assets, selected, onSelect }: { assets: ChartMeeting[]; selected: string; onSelect: (symbol: string) => void }) {
  const svg = useRef<SVGSVGElement>(null);
  const sky = useRef<SVGGElement>(null);
  const body = useRef<SVGGElement>(null);
  // viewBox units per CSS pixel, so labels stay 13px whatever the drawing's size.
  const [k, setK] = useState(1);
  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const observer = new ResizeObserver(() => el.clientWidth > 0 && setK(O_SIZE / el.clientWidth));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  useGSAP(() => {
    if (reducedMotion()) return;
    // The markets settle out to where they sit, and the zodiac turns, slowly.
    if (body.current) gsap.from(body.current, { scale: 0.88, svgOrigin: `${O_C} ${O_C}`, duration: 1.1, ease: 'power3.out' });
    if (sky.current) gsap.to(sky.current, { rotation: 360, svgOrigin: `${O_C} ${O_C}`, duration: 900, ease: 'none', repeat: -1 });
  }, { scope: svg });

  const font = 13 * k;
  const narrow = k > 1.5;
  return (
    <svg ref={svg} viewBox={`0 0 ${O_SIZE} ${O_SIZE}`} className="block h-auto w-full max-w-[600px] select-none" role="img"
      aria-label={`Your alignment with each asset: ${assets.map((a) => `${a.name} ${a.fit}%`).join(', ')}`}>
      {/* The zodiac, turning */}
      <g ref={sky}>
        <circle cx={O_C} cy={O_C} r={264} fill="none" stroke="#e6e0f5" strokeWidth={1} />
        {SIGN_PATHS.map((d, i) => {
          const a = ((i * 30 + 15) * Math.PI) / 180;
          return <path key={i} d={d} transform={`translate(${(O_C + 282 * Math.cos(a)).toFixed(1)},${(O_C + 282 * Math.sin(a)).toFixed(1)}) scale(0.8)`} fill="none" stroke="#c4b9ec" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" />;
        })}
      </g>
      {/* Score rings, labelled along the open right side */}
      {ORBIT_RINGS.map((score, i) => (
        <g key={score}>
          <circle cx={O_C} cy={O_C} r={orbitRadius(score)} fill="none" stroke="#e6e0f5" strokeWidth={1.2} strokeDasharray={i % 2 ? undefined : '2 6'} strokeLinecap="round" />
          {(!narrow || i === 0 || i === ORBIT_RINGS.length - 1) && (
            <text x={O_C + orbitRadius(score) - 4 * k} y={O_C - 6 * k} textAnchor="end" fontSize={11.5 * k} fill="#6a6490" fontFamily="system-ui, -apple-system, 'Segoe UI', sans-serif">{score}%</text>
          )}
        </g>
      ))}
      <g ref={body}>
        {/* Threads from the member to each market */}
        {assets.map((a, i) => {
          const ang = (orbitAngle(i, assets.length) * Math.PI) / 180;
          const r = orbitRadius(a.fit);
          const on = a.symbol === selected;
          return (
            <line key={`t-${a.symbol}`} x1={O_C + 44 * Math.cos(ang)} y1={O_C + 44 * Math.sin(ang)} x2={O_C + (r - 12) * Math.cos(ang)} y2={O_C + (r - 12) * Math.sin(ang)}
              stroke={on ? '#5646d1' : '#d6cdf1'} strokeWidth={on ? 2.2 : 1.2} strokeLinecap="round" className="transition-[stroke,stroke-width] duration-300" />
          );
        })}
        {/* You */}
        <circle cx={O_C} cy={O_C} r={38} fill="#5646d1" />
        <text x={O_C} y={O_C} textAnchor="middle" dominantBaseline="central" fontFamily="'Bona Nova', Georgia, serif" fontSize={22} fill="#fdfcff">You</text>
        {/* Markets */}
        {assets.map((a, i) => {
          const ang = (orbitAngle(i, assets.length) * Math.PI) / 180;
          const r = orbitRadius(a.fit);
          const x = O_C + r * Math.cos(ang), y = O_C + r * Math.sin(ang);
          const cos = Math.cos(ang);
          const anchor = cos > 0.3 ? 'start' : cos < -0.3 ? 'end' : 'middle';
          const lr = 20 + 9 * k;
          const lx = x + lr * Math.cos(ang), ly = y + lr * Math.sin(ang);
          const style = NODE_STYLE[fitKind(a.fit)];
          const on = a.symbol === selected;
          return (
            <g key={a.symbol} className="cursor-pointer" onClick={() => onSelect(a.symbol)}>
              <circle cx={x} cy={y} r={24} fill="transparent" />
              {on && <circle cx={x} cy={y} r={17} fill="none" stroke="#5646d1" strokeWidth={2} />}
              <circle cx={x} cy={y} r={9} fill={style.fill} stroke={style.stroke} strokeWidth={style.width} />
              <text x={lx} y={ly} textAnchor={anchor} dominantBaseline="central" fontSize={font} fontFamily="system-ui, -apple-system, 'Segoe UI', sans-serif">
                <tspan fontWeight={700} fill="#1f1a3d">{a.symbol}</tspan>
                {!narrow && <tspan dx={4 * k} fill="#6a6490">{a.fit}%</tspan>}
              </text>
            </g>
          );
        })}
      </g>
    </svg>
  );
}

/** The assets as a list, by their kind: the accessible picker beside the drawing. */
function AlignmentList({ groups, selected, onSelect }: { groups: Array<{ id: string; title: string; rows: ChartMeeting[] }>; selected: string; onSelect: (symbol: string) => void }) {
  const group = useRef<HTMLDivElement>(null);
  const all = groups.flatMap((g) => g.rows);
  const move = (step: number) => {
    const i = all.findIndex((a) => a.symbol === selected);
    const next = all[(i + step + all.length) % all.length];
    if (!next) return;
    onSelect(next.symbol);
    requestAnimationFrame(() => group.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  };
  const tabStop = all.some((a) => a.symbol === selected) ? selected : all[0]?.symbol;
  const row = (a: ChartMeeting) => {
    const on = a.symbol === selected;
    const kind = fitKind(a.fit);
    return (
      <button
        key={a.symbol}
        type="button"
        role="radio"
        aria-checked={on}
        tabIndex={a.symbol === tabStop ? 0 : -1}
        onClick={() => onSelect(a.symbol)}
        className={cn('grid w-full grid-cols-[14px_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-2 rounded-[14px] px-3 py-2.5 text-left transition-colors duration-200', on ? 'bg-violet-soft' : 'hover:bg-mist')}
      >
        <Mark kind={kind} />
        <span className="flex min-w-0 items-baseline gap-2">
          <CoinMark sym={a.symbol} size={17} className="self-center" />
          <span className="text-[16px] font-bold text-ink">{a.symbol}</span>
          <span className="truncate text-[15px] text-ink-muted">{a.name}</span>
        </span>
        <span className="text-[16px] font-semibold tabular-nums text-ink">{a.fit}%</span>
        <Meter value={a.fit} tone={kind === 'flow' ? 'gold' : kind === 'test' ? 'rose' : 'violet'} className="col-start-2 col-end-4 h-1.5" />
      </button>
    );
  };
  return (
    <div
      ref={group}
      role="radiogroup"
      aria-label="Asset"
      className="flex max-h-[440px] flex-col gap-4 overflow-y-auto overscroll-contain pr-1"
      onKeyDown={(event) => {
        if (event.key === 'ArrowDown' || event.key === 'ArrowRight') { event.preventDefault(); move(1); }
        else if (event.key === 'ArrowUp' || event.key === 'ArrowLeft') { event.preventDefault(); move(-1); }
      }}
    >
      {groups.map((g) => (
        <div key={g.id} className="flex flex-col gap-0.5">
          <Label tone="muted" className="px-3 pb-1">{g.title}</Label>
          {g.rows.map(row)}
        </div>
      ))}
    </div>
  );
}

/* ── Today ─────────────────────────────────────────────────────────────────────────────────── */

interface SkyAnalysis {
  rawData: RawFinancialAstrologyData;
  weightedIndicators: WeightedIndicators;
  overallCaution: 'EXTREME' | 'HIGH' | 'MODERATE' | 'LOW';
  summary: string;
}

/** Current cosmic conditions, on the night sky: caution, retrogrades, eclipses, the next great conjunction. */
function TodaySky({ analysis }: { analysis: SkyAnalysis }) {
  const caution = CAUTION[analysis.overallCaution] ?? CAUTION.MODERATE;
  // Until the server's weighting arrives the summary is a placeholder line.
  const pending = analysis.weightedIndicators.indicators.length === 0 && analysis.summary.startsWith('Loading');
  const retro = analysis.rawData.retrogradeStatus.filter(r => r.isRetrograde);
  const eclipse = analysis.rawData.eclipseData;
  const next = analysis.rawData.majorConjunctions.upcoming.slice(0, 1);
  return (
    <NightPanel>
      <div className="grid gap-9 lg:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)] lg:gap-14">
        <div className="flex flex-col gap-4">
          <h2 className="font-display text-[30px] leading-[1.08] text-night-ink [text-wrap:balance] md:text-[42px]">{caution.headline}</h2>
          {pending
            ? <SkeletonText tone="night" lines={2} className="max-w-[460px]" />
            : analysis.summary && <p className="max-w-[56ch] text-[17px] leading-relaxed text-night-ink-2">{readable(analysis.summary)}</p>}
        </div>
        <dl className="flex flex-col gap-5 text-[16px]">
          <div className="flex flex-col gap-1.5">
            <dt className="text-[14px] font-semibold text-night-muted">Caution</dt>
            <dd><StateLabel tone="night" kind={caution.kind}>{sentence(analysis.overallCaution)}</StateLabel></dd>
          </div>
          <div className="flex flex-col gap-1.5">
            <dt className="text-[14px] font-semibold text-night-muted">Retrograde now</dt>
            <dd className="flex flex-wrap gap-x-5 gap-y-2 text-night-ink">
              {retro.length > 0 ? retro.map(r => (
                <span key={r.planet} className="inline-flex items-center gap-2 font-semibold">
                  <PlanetGlyph name={r.planet} size={18} strokeWidth={1.7} className="text-gold-bright" />
                  {r.planet}
                </span>
              )) : <span className="text-night-ink-2">No planet is retrograde</span>}
            </dd>
          </div>
          {eclipse.isEclipseSeason && (
            <div className="flex flex-col gap-1.5">
              <dt className="text-[14px] font-semibold text-night-muted">Eclipse season</dt>
              <dd className="text-night-ink">Within two weeks of an eclipse: expect sharper turns</dd>
            </div>
          )}
          {next.map((c, i) => {
            const daysUntil = Math.round((c.date.getTime() - new Date().getTime()) / (1000 * 60 * 60 * 24));
            return (
              <div key={i} className="flex flex-col gap-1.5">
                <dt className="text-[14px] font-semibold text-night-muted">Next great conjunction</dt>
                <dd className="text-night-ink">{readable(c.planets)}, in <span className="tabular-nums">{daysUntil}</span> days</dd>
              </div>
            );
          })}
        </dl>
      </div>
    </NightPanel>
  );
}

const ACTION_LEGEND: Array<{ action: string; text: string }> = [
  { action: 'LONG', text: 'Buy, or go long' },
  { action: 'SHORT', text: 'Sell, or go short' },
  { action: 'BUY DIP', text: 'Accumulate on a dip' },
  { action: 'WAIT', text: 'Hold; daily strategies keep the previous target' },
  { action: 'NO TRADE', text: 'Stay out' },
];

const SYNC_MEANING: Array<{ kind: MarkKind; title: string; text: string }> = [
  { kind: 'flow', title: 'In sync (same direction)', text: 'The same planet touches both charts with the same kind of energy. You and the coin are riding the same wave.' },
  { kind: 'test', title: 'Opposed (different direction)', text: 'The same planet, but one chart gets a bullish aspect and the other a bearish one. You might do well while the coin struggles, or the other way round.' },
  { kind: 'up', title: 'High sync, both bullish', text: 'The best case for long positions: you and the coin both receive positive transits.' },
  { kind: 'down', title: 'High sync, both bearish', text: 'A time for caution. Consider reducing exposure or hedging, and wait for the transits to pass.' },
];

const INDICATOR_MEANING: Array<{ glyph?: string; title: string; text: string }> = [
  { title: 'Retrogrades', text: 'Mercury: communication and contract issues. Venus: values are reassessed. Mars: action is delayed.' },
  { glyph: 'Moon', title: 'Eclipses', text: 'Major market turning points. The LUNA and FTX collapses both fell near eclipses. A window of high volatility.' },
  { glyph: 'North Node', title: 'Lunar nodes', text: 'The karmic direction of markets. The North Node shows where growth is heading; the South Node, what is being released.' },
  { glyph: 'Neptune', title: 'Neptune bubbles', text: 'Neptune aspects point to illusion. Strong Neptune means a bubble may be forming; watch for reality checks.' },
  { glyph: 'Pluto', title: 'Pluto transformation', text: 'Pluto in Aquarius (2024 to 2043) is the era of decentralization. Pluto aspects mean deep structural change.' },
];

interface CryptoComparisonProps {
  userChart: NatalChart;
  userLocation: string;
  userCurrentLocation: string;
  onClose?: () => void;
  inline?: boolean; // If true, render as inline section instead of modal overlay
  /** Shown inside another screen (the natal chart's comparison view): no page title of its own. */
  embedded?: boolean;
}

/** The sky before the server has weighed it. */
const UNWEIGHED: Omit<SkyAnalysis, 'rawData'> = {
  weightedIndicators: { indicators: [], totalBullishWeight: 0, totalBearishWeight: 0, totalVolatileWeight: 0, netScore: 0, dominantSignal: 'NEUTRAL' },
  overallCaution: 'LOW',
  summary: 'Loading weighted analysis from server...',
};

/** How many cards of a set are laid out at once. The rest open under them. */
const FIRST_SIGNALS = 6;
const FIRST_SYNCS = 4;

export function CryptoComparison({ userChart, userLocation, userCurrentLocation, onClose, inline = false, embedded = false }: CryptoComparisonProps) {
  const { comparison, failed, retry } = useChartComparison();
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState<KindFilter>('all');
  const [chosen, setChosen] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<'overview' | 'synastry'>('overview');

  // Every asset that answers the search and the kind, the best fit first.
  const groups = useMemo(() => {
    const rows = [...(comparison?.assets ?? [])].sort((a, b) => b.fit - a.fit || a.name.localeCompare(b.name));
    return grouped(rows.map((a) => ({ ...a, asset: { name: a.name, kind: a.kind, born: '' } })), query, kind);
  }, [comparison, query, kind]);
  const shown = useMemo(() => groups.flatMap((g) => g.rows).sort((a, b) => b.fit - a.fit || a.name.localeCompare(b.name)), [groups]);
  const selected = comparison?.assets.find((a) => a.symbol === chosen) ?? shown[0] ?? comparison?.assets[0];
  const { meeting, failed: meetingFailed } = useChartMeeting(selected?.symbol, comparison?.at);

  // Bot trading hooks
  const { status: botStatus } = useTradingConfig();
  const { loading: botLoading, enabledCoins, enabledCoinsLoaded, updateSignal } = useBotSignals();
  // A bot switch is offered only once it is known which coins the bot trades:
  // before that, every switch would read "off" for a coin it may be trading.
  const botSwitches = botStatus.hasApiKey && botStatus.botEnabled && enabledCoinsLoaded;

  // The sky of the moment the charts were read at, and what the server makes of it.
  const at = comparison?.at;
  const rawSky = useMemo(() => (at ? getRawFinancialAstrologyData(new Date(at)) : null), [at]);
  const [weighed, setWeighed] = useState<SkyAnalysis | null>(null);
  useEffect(() => {
    if (!rawSky) return;
    let live = true;
    // The server computes the sky; it reads only these two display hints.
    const { fibonacciPlanetary: fib, bradleySiderograph: bradley } = rawSky;
    analysisApi
      .calculateWeightedAnalysis({
        fibonacciPlanetary: fib ? { activeFibSignals: fib.activeFibSignals, fibConfluence: fib.fibConfluence } : undefined,
        bradleySiderograph: bradley ? { nearTurningPoint: bradley.nextTurningPoint ? bradley.nextTurningPoint.daysAway <= 7 : false } : undefined,
      })
      .then((response) => {
        if (!live || !response.success || !response.weightedIndicators) return;
        setWeighed({ rawData: rawSky, weightedIndicators: response.weightedIndicators, overallCaution: response.overallCaution || 'LOW', summary: response.summary || '' });
      })
      .catch((error) => console.error('Failed to fetch weighted analysis from API:', error));
    return () => {
      live = false;
    };
  }, [rawSky]);
  const sky = weighed ?? (rawSky && { ...UNWEIGHED, rawData: rawSky });

  // Custom crypto signals (for user-added coins via Custom Crypto section)
  const { customSignals, loading: customSignalsLoading } = useCustomCryptoSignals(userChart, 0, botStatus.hasApiKey && botStatus.botEnabled);

  // The same account-selected feed used by the bot dashboard; visitor
  // previews are labeled separately and never replace a failed bot snapshot.
  const { signals: engineSignals, error: engineError, loading: engineLoading, authenticated, refreshSignals: refreshEngine } = useCryptoSignals(userChart);
  const engineSignalFor = (coin: string) => engineSignals.find(s => s.coin === coin);

  // REDESIGN: presentation state only. Swapped views get the toolkit's quiet "this changed" cue.
  const viewRef = useRef<HTMLDivElement>(null);
  const firstView = useRef(true);
  useEffect(() => {
    if (firstView.current) { firstView.current = false; return; }
    if (viewRef.current) refresh(viewRef.current);
  }, [activeTab]);

  if (!comparison || !selected) {
    return failed ? (
      <Page>
        <Card data-settle className="flex flex-col items-start gap-4">
          <p className="text-[17px] font-semibold text-ink">The comparison did not load.</p>
          <p className="text-[16px] text-ink-2">Check your connection and try again.</p>
          <Button variant="quiet" icon="refresh" onClick={retry}>Try again</Button>
        </Card>
      </Page>
    ) : <ComparisonSkeleton />;
  }

  // The drawing has room for the best of them, and for the one that is read.
  const best = shown.slice(0, ORBIT_ROOM);
  const orbit = best.length === 0 || best.some((a) => a.symbol === selected.symbol) || !shown.some((a) => a.symbol === selected.symbol)
    ? best
    : [...best.slice(0, ORBIT_ROOM - 1), selected];
  const [first, second] = shown;
  const tie = first && second && first.fit === second.fit;

  const openSynastry = () => {
    setActiveTab('synastry');
    requestAnimationFrame(() => document.getElementById('comparison-view')?.scrollIntoView({ behavior: reducedMotion() ? 'auto' : 'smooth', block: 'start' }));
  };

  const bot = (coin: string) => botSwitches ? {
    coin,
    enabled: enabledCoins.has(coin),
    disabled: botLoading,
    onToggle: (checked: boolean) => { updateSignal(coin, checked); },
  } : undefined;

  const listed = new Set(comparison.assets.map((a) => a.symbol));
  const own = kind === 'all' || kind === 'crypto' ? customSignals.filter((s) => !listed.has(s.symbol)) : [];
  const signalCards = [
    ...shown.map((a) => <SignalCardView key={a.symbol} engineSignal={engineSignalFor(a.symbol)} sym={a.symbol} name={a.name} bot={bot(a.symbol)} />),
    ...own.map((signal) => (
      <SignalCardView key={signal.symbol} engineSignal={getAuthToken() ? engineSignalFor(signal.symbol) : signal} sym={signal.symbol} name={signal.name} custom bot={bot(signal.symbol)} />
    )),
  ];
  const bySync = [...shown].sort((a, b) => b.sync.score - a.sync.score || b.sync.shared - a.sync.shared);
  const house = (n: number) => {
    const money = [2, 8, 11].includes(n);
    return (
      <span className={cn('inline-flex size-8 items-center justify-center rounded-full text-[14px] font-semibold tabular-nums sm:size-9 sm:text-[15px]', money ? 'bg-gold-soft text-gold-ink' : 'text-ink-2')}>
        {n}
        {money && <span className="sr-only"> (a money house)</span>}
      </span>
    );
  };

  const overview = (
    <div className="flex flex-col gap-14 md:gap-20">
      {sky && <TodaySky analysis={sky} />}

      {/* Signal overview: each asset's signal, with the member's bot switch */}
      <Section title="Today’s signals">
        {engineError && (
          <div role="alert" className="flex flex-wrap items-center justify-between gap-3 rounded-[16px] bg-rose-soft px-4 py-3">
            <p className="text-[15px] font-medium text-rose-ink">{engineError}</p>
            <Button variant="text" size="sm" icon="refresh" onClick={() => void refreshEngine()}>Try again</Button>
          </div>
        )}
        <MoreCards cards={signalCards} first={FIRST_SIGNALS} noun="signals" className="md:grid-cols-2 xl:grid-cols-3" />
        {customSignalsLoading && (
          <div role="status" aria-label="Loading your custom coins" className="flex w-full flex-col gap-5 rounded-[24px] border border-line bg-vellum p-5 md:p-7">
            <Skeleton className="h-4 w-28" />
            <Skeleton className="h-8 w-40" />
            <SkeletonText lines={2} />
          </div>
        )}

        <Disclosure title="What the actions mean">
          <ul className="grid gap-x-10 gap-y-3 pb-1 pt-2 sm:grid-cols-2">
            {ACTION_LEGEND.map((item) => {
              const actionMark = actionKind(item.action);
              return (
                <li key={item.action} className="flex items-start gap-3 text-[16px] leading-snug">
                  <span className={cn('mt-0.5', actionMark === 'up' ? 'text-gold-ink' : actionMark === 'down' ? 'text-rose-ink' : 'text-ink-2')}><ActionIcon action={item.action} size={20} /></span>
                  <span><b className="font-semibold text-ink">{sentence(item.action)}</b><span className="text-ink-2">: {item.text}</span></span>
                </li>
              );
            })}
          </ul>
        </Disclosure>
      </Section>

      {/* Are the member and the asset receiving the same transits? */}
      <Section title="In sync with you" description="Whether the same planets are touching your chart and each asset’s chart right now.">
        <dl className="flex flex-wrap items-baseline gap-x-6 gap-y-2 text-[16px]">
          <dt className="w-full text-[15px] font-semibold text-ink sm:w-auto">Your day</dt>
          <Value label="Bullish" kind="up">{comparison.you.bullish}%</Value>
          <Value label="Bearish" kind="down">{comparison.you.bearish}%</Value>
          <Value label="Net" className={dirInk(comparison.you.net)}>{signed(comparison.you.net)}</Value>
        </dl>
        <MoreCards
          cards={bySync.map((a) => <SyncCardView key={a.symbol} asset={a} yourNet={comparison.you.net} />)}
          first={FIRST_SYNCS}
          noun="assets"
          className="md:grid-cols-2"
        />
        <Disclosure title="What sync means">
          <div className="flex flex-col gap-5 pb-1 pt-2">
            <p className="max-w-[70ch] text-[16px] leading-relaxed text-ink-2">
              High sync means you and the asset are under similar cosmic influences right now, which points to better timing alignment. Your day and the asset’s are read by the same engine, each from its own birth chart.
            </p>
            <ul className="grid gap-x-10 gap-y-4 sm:grid-cols-2">
              {SYNC_MEANING.map((item) => (
                <li key={item.title} className="flex flex-col gap-1">
                  <StateLabel kind={item.kind} className="text-[16px]">{item.title}</StateLabel>
                  <p className="pl-[19px] text-[15px] leading-relaxed text-ink-2">{item.text}</p>
                </li>
              ))}
            </ul>
          </div>
        </Disclosure>
      </Section>

      {/* The money planets in the houses of both charts */}
      <Section title="Where the money planets are" description="The same planet falls in a different house of each chart.">
        <Card className="px-2 py-3 md:px-4 md:py-4">
          <table className="w-full border-separate border-spacing-0 text-left">
            <thead>
              <tr className="text-[14px] text-ink-muted">
                <th scope="col" className="px-2 pb-2 font-semibold md:px-3">Planet</th>
                <th scope="col" className="px-2 pb-2 font-semibold md:px-3">Sign</th>
                <th scope="col" className="px-1 pb-2 text-center font-semibold">You</th>
                <th scope="col" className="px-1 pb-2 text-center font-semibold"><span className="inline-flex items-center gap-1"><CoinMark sym={selected.symbol} size={15} className="hidden sm:block" />{selected.symbol}</span></th>
              </tr>
            </thead>
            <tbody>
              {comparison.planets.map((row, i) => (
                <tr key={row.planet} className={cn('text-[14px] sm:text-[15px]', i % 2 === 0 && '[&>td]:bg-violet-wash')}>
                  <td className="rounded-l-[12px] px-2 py-2 md:px-3">
                    <span className="inline-flex items-center gap-2 font-semibold text-ink">
                      <PlanetGlyph name={row.planet} size={17} strokeWidth={1.7} />
                      {row.planet}
                      {row.retrograde && <span className="text-[13px] font-bold text-violet-ink" title="Retrograde">Rx</span>}
                    </span>
                  </td>
                  <td className="px-2 py-2 md:px-3">
                    <span className="inline-flex flex-wrap items-center gap-x-1.5 text-ink-2">
                      <SignGlyph sign={row.sign} size={15} className="hidden text-violet-ink sm:block" />
                      <span>{row.sign}</span> <span className="tabular-nums">{row.degree}°</span>
                    </span>
                  </td>
                  <td className="px-1 py-1.5 text-center">{house(row.house)}</td>
                  <td className="rounded-r-[12px] px-1 py-1.5 text-center">{house(selected.houses[i] ?? 0)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
        <p className="flex items-center gap-2.5 text-[15px] text-ink-2">
          <span aria-hidden="true" className="inline-flex size-7 items-center justify-center rounded-full bg-gold-soft text-[13px] font-semibold text-gold-ink">2</span>
          A money house: the 2nd, 8th or 11th
        </p>
        <Disclosure title="Where each chart is cast">
          <dl className="grid gap-x-10 gap-y-4 pb-1 pt-2 sm:grid-cols-2">
            <div className="flex flex-col gap-0.5">
              <dt className="text-[14px] font-semibold text-ink-muted">Your birth</dt>
              <dd className="text-[16px] text-ink">{userLocation}</dd>
              {userCurrentLocation !== userLocation && <dd className="text-[15px] text-ink-2">Now: {userCurrentLocation}</dd>}
            </div>
            <div className="flex flex-col gap-0.5">
              <dt className="text-[14px] font-semibold text-ink-muted">{selected.name}</dt>
              <dd className="text-[16px] text-ink">{meeting?.born ?? ''}</dd>
            </div>
          </dl>
        </Disclosure>
      </Section>

      {/* The chosen asset's own chart */}
      <Section title={`${selected.name}’s own chart`}>
        {meeting ? (
          <div className="grid items-stretch gap-5 lg:grid-cols-3">
            <FibCardView meeting={meeting} />
            <SensitivityCardView
              sym={selected.symbol}
              name={selected.name}
              a={{ bullishScore: meeting.today.bullish, bearishScore: meeting.today.bearish, volatilityScore: meeting.today.volatility, netScore: meeting.today.net }}
              outlook={meeting.today.outlook}
              signal={engineSignalFor(selected.symbol)}
              authenticated={authenticated}
              loading={engineLoading}
              error={engineError}
            />
            <IndicatorCardView meeting={meeting} />
          </div>
        ) : <MeetingWait name={selected.name} failed={meetingFailed} />}
        <Disclosure title="What these indicators mean">
          <ul className="grid gap-x-10 gap-y-4 pb-1 pt-2 sm:grid-cols-2 lg:grid-cols-3">
            {INDICATOR_MEANING.map((item) => (
              <li key={item.title} className="flex items-start gap-3">
                <span className="mt-0.5 inline-flex w-5 shrink-0 justify-center text-violet-ink">
                  {item.glyph ? <PlanetGlyph name={item.glyph} size={18} strokeWidth={1.7} /> : <span className="text-[13px] font-bold">Rx</span>}
                </span>
                <span className="flex flex-col gap-0.5">
                  <b className="text-[16px] font-semibold text-ink">{item.title}</b>
                  <span className="text-[15px] leading-relaxed text-ink-2">{item.text}</span>
                </span>
              </li>
            ))}
          </ul>
        </Disclosure>
      </Section>
    </div>
  );

  const page = (
    <Page wide>
      {!embedded && (
        <PageHeader
          title="Your chart vs crypto and markets"
          lead="How each asset’s own chart meets yours: today’s signals, and the long-run fit."
          aside={!inline ? <IconButton icon="close" label="Close" onClick={onClose} /> : undefined}
        />
      )}

      {/* The signature: you at the centre, each asset as far away as its fit with your chart */}
      <Section>
        <AssetFilter query={query} onQuery={setQuery} kind={kind} onKind={setKind} />
        {first ? (
          <Panel className="grid items-center gap-8 lg:grid-cols-[minmax(0,1.08fr)_minmax(0,1fr)] lg:gap-12">
            <div className="mx-auto w-full max-w-[600px]">
              <AlignmentOrbit key={orbit.map((a) => a.symbol).join()} assets={orbit} selected={selected.symbol} onSelect={setChosen} />
            </div>
            <div className="flex min-w-0 flex-col gap-6">
              <div className="flex flex-col gap-3">
                <h2 className="font-display text-[30px] leading-[1.08] text-ink [text-wrap:balance] md:text-[40px]">
                  {tie && second ? `${first.name} and ${second.name} fit your chart equally` : `${first.name} sits closest to your chart`}
                </h2>
                <p className="max-w-[52ch] text-[17px] leading-relaxed text-ink-2">
                  {tie || !second ? '' : `${first.fit}% against ${second.name}’s ${second.fit}%. `}
                  Synastry is the long-run fit between your chart and each asset’s own, not a trading signal.
                </p>
              </div>
              <AlignmentList groups={groups} selected={selected.symbol} onSelect={setChosen} />
              <Button variant="quiet" iconEnd="chevronRight" className="self-start" onClick={openSynastry}>
                Read the synastry with {selected.name}
              </Button>
            </div>
          </Panel>
        ) : <NothingFound query={query} />}
      </Section>

      <div id="comparison-view" className="flex scroll-mt-24 flex-col gap-10" data-settle>
        <Segmented
          options={[{ value: 'overview', label: 'Today' }, { value: 'synastry', label: 'Synastry in depth' }]}
          value={activeTab}
          onChange={setActiveTab}
          label="View"
          className="self-start"
        />
        <div ref={viewRef}>
          {activeTab === 'overview' ? overview : meeting ? <DetailedSynastry meeting={meeting} /> : <MeetingWait name={selected.name} failed={meetingFailed} />}
        </div>
      </div>
    </Page>
  );

  // Opened as an overlay (inline={false}): a full page over the app, closed from the header.
  if (!inline) {
    return <div className="rd-app fixed inset-0 z-[70] overflow-y-auto bg-paper px-4 pb-16 pt-8 sm:px-6 lg:px-12">{page}</div>;
  }
  return page;
}

/** A set of cards: the first few laid out, and the rest a press away. */
function MoreCards({ cards, first, noun, className }: { cards: ReactNode[]; first: number; noun: string; className: string }) {
  return (
    <div className="flex flex-col gap-4">
      <CardRow className={className}>{cards.slice(0, first).map((card, i) => <RowItem key={i}>{card}</RowItem>)}</CardRow>
      {cards.length > first && (
        <ReadMore label={`Show all ${cards.length} ${noun}`} lessLabel="Show fewer">
          <CardRow className={className}>{cards.slice(first).map((card, i) => <RowItem key={i}>{card}</RowItem>)}</CardRow>
        </ReadMore>
      )}
    </div>
  );
}

/** One asset's reading on its way, or why it is not there. */
function MeetingWait({ name, failed }: { name: string; failed: boolean }) {
  if (failed) return <p className="text-[16px] text-ink-2">{`${name}’s reading did not load. Choose it again in a moment.`}</p>;
  return (
    <div role="status" aria-label={`Reading ${name}’s chart`} className="grid gap-5 lg:grid-cols-3">
      {[0, 1, 2].map((i) => (
        <div key={i} className="flex flex-col gap-4 rounded-[24px] border border-line bg-vellum p-5 md:p-7">
          <Skeleton className="h-6 w-40" />
          <SkeletonText lines={4} />
        </div>
      ))}
    </div>
  );
}

/** The whole screen on its way: the orbit panel and a row of cards, shaped like what comes. */
function ComparisonSkeleton() {
  return (
    <div role="status" aria-live="polite" className="mx-auto flex w-full max-w-[1280px] flex-col gap-14 md:gap-20">
      <span className="sr-only">Reading your chart against each market</span>
      <div aria-hidden="true" className="flex flex-col gap-4">
        <Skeleton className="h-10 w-[70%] max-w-[520px] md:h-14" />
        <Skeleton className="h-4 w-[85%] max-w-[560px]" />
      </div>
      <div aria-hidden="true" className="grid items-center gap-10 rounded-[26px] border border-line bg-vellum p-5 md:rounded-[32px] md:p-10 lg:grid-cols-2">
        <div className="mx-auto aspect-square w-full max-w-[460px] animate-skeleton rounded-full bg-haze" />
        <div className="flex flex-col gap-4">
          <Skeleton className="h-9 w-[80%]" />
          <SkeletonText lines={2} />
          {Array.from({ length: 7 }, (_, i) => <Skeleton key={i} className="h-9 w-full" />)}
        </div>
      </div>
    </div>
  );
}

const OUTLOOK_LABEL: Record<ChartTone, string> = {
  bullish: 'Bullish alignment',
  bearish: 'Bearish alignment',
  volatile: 'Volatile, mixed signals',
  neutral: 'Neutral alignment',
};

/** Tone → mark: bullish flows up, bearish is tested, volatile is a warning ring, neutral rests. */
const TONE_KIND: Record<ChartTone, MarkKind> = { bullish: 'up', bearish: 'down', volatile: 'test', neutral: 'rest' };
const TONE_INK: Record<ChartTone, string> = { bullish: 'text-gold-ink', bearish: 'text-rose-ink', volatile: 'text-rose-ink', neutral: 'text-ink-2' };
const TONE_WORD: Record<ChartTone, string> = { bullish: 'Bullish', bearish: 'Bearish', volatile: 'Volatile', neutral: 'Neutral' };

/** The member's chart and one asset's, in depth. */
function DetailedSynastry({ meeting }: { meeting: ChartMeetingInDepth }) {
  const { name, today } = meeting;
  const transitRow = (t: ChartTransit, i: number) => (
    <li key={i} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-0.5 py-1.5">
      <AspectPair from={t.planet} to={t.natal} aspect={t.angle} />
      <span className="text-[14px] tabular-nums text-ink-muted">{t.orb.toFixed(1)}°</span>
      <span className={cn('col-span-2 text-[14px] font-semibold', TONE_INK[t.tone])}>{t.angle}</span>
    </li>
  );
  const aspectTile = (aspect: (typeof meeting.aspects)[number], i: number) => (
    <Card key={i} className="flex flex-col gap-3 p-5 md:p-6">
      <AspectPair from={aspect.yours} to={aspect.its} aspect={aspect.angle} />
      <p className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[15px]">
        <span className="text-ink-2">{aspect.angle}, orb <span className="tabular-nums">{aspect.orb.toFixed(1)}°</span></span>
        <StateLabel kind={TONE_KIND[aspect.tone]}>{TONE_WORD[aspect.tone]}</StateLabel>
      </p>
      <p className="text-[16px] leading-relaxed text-ink-2">{aspect.text}</p>
    </Card>
  );

  return (
    <div className="flex flex-col gap-14 md:gap-16">
      {/* How the two fit: the interpretation only, no trading signal */}
      <Panel className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_auto] lg:items-start lg:gap-14">
        <div className="flex flex-col gap-3">
          <h2 className="font-display text-[30px] leading-[1.08] text-ink [text-wrap:balance] md:text-[40px]">Your chart and {name}</h2>
          <p className="max-w-[60ch] text-[17px] leading-relaxed text-ink-2">{meeting.words}</p>
          <p className="text-[15px] leading-relaxed text-ink-muted">Long-run compatibility, not a trading signal. For signals, see Today.</p>
        </div>
        <div className="flex flex-wrap items-end gap-x-10 gap-y-4 lg:flex-col lg:items-end lg:gap-4 lg:text-right">
          <p className="flex flex-col gap-1">
            <span className={cn('font-display text-[60px] leading-none lining-nums tabular-nums md:text-[72px]', meeting.fit >= 60 ? 'text-gold-ink' : 'text-ink')}>{meeting.fit}%</span>
            <span className="text-[15px] text-ink-muted">compatible, out of 100</span>
          </p>
          <dl className="flex gap-x-8 text-[15px] lg:flex-col lg:gap-y-1">
            <div className="flex items-baseline gap-2 lg:justify-end"><dt className="text-ink-muted">Harmonious aspects</dt><dd className="font-semibold tabular-nums text-ink">{meeting.harmonious}</dd></div>
            <div className="flex items-baseline gap-2 lg:justify-end"><dt className="text-ink-muted">Transits on both charts</dt><dd className="font-semibold tabular-nums text-ink">{meeting.onBoth}</dd></div>
          </dl>
        </div>
      </Panel>

      <div className="grid items-start gap-5 lg:grid-cols-2">
        {/* The asset's day, and what weighs most between the two charts */}
        <Card className="flex flex-col gap-6">
          <div className="flex flex-col gap-2">
            <h3 className="font-display text-[24px] leading-tight text-ink">{name} today</h3>
            <StateLabel kind={TONE_KIND[today.outlook]} className="text-[16px]">{OUTLOOK_LABEL[today.outlook]}</StateLabel>
          </div>
          <dl className="flex flex-wrap gap-x-6 gap-y-2 text-[16px]">
            <Value label="Bullish" kind="up">{today.bullish}%</Value>
            <Value label="Bearish" kind="down">{today.bearish}%</Value>
            <Value label="Net" className={dirInk(today.net)}>{signed(today.net)}</Value>
          </dl>
          <div className="flex flex-col gap-2">
            <p className="text-[16px] font-semibold text-ink">Most significant aspects</p>
            {meeting.aspects.length > 0 ? (
              <ul className="flex flex-col">
                {meeting.aspects.slice(0, 6).map((a, i) => (
                  <li key={i} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-0.5 py-2">
                    <AspectPair from={a.yours} to={a.its} aspect={a.angle} />
                    <span className={cn('text-[15px] font-semibold', TONE_INK[a.tone])}>{TONE_WORD[a.tone]}</span>
                    <span className="text-[14px] text-ink-muted">{a.angle}, orb <span className="tabular-nums">{a.orb.toFixed(1)}°</span></span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-[15px] text-ink-muted">No synastry aspects within orb.</p>
            )}
          </div>
        </Card>

        {/* Live transit comparison, side by side */}
        <Card className="flex flex-col gap-6">
          <h3 className="font-display text-[24px] leading-tight text-ink">Live transits</h3>
          <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-1">
            <div className="flex min-w-0 flex-col gap-1">
              <p className="text-[15px] font-semibold text-violet-ink">Your chart</p>
              {meeting.yourTransits.length > 0
                ? <ul className="flex flex-col">{meeting.yourTransits.map(transitRow)}</ul>
                : <p className="text-[15px] text-ink-muted">No active transit aspects.</p>}
            </div>
            <div className="flex min-w-0 flex-col gap-1">
              <p className="text-[15px] font-semibold text-violet-ink">{name}’s chart</p>
              {meeting.itsTransits.length > 0
                ? <ul className="flex flex-col">{meeting.itsTransits.map(transitRow)}</ul>
                : <p className="text-[15px] text-ink-muted">No active transit aspects.</p>}
            </div>
          </div>
          <div className="mt-auto rounded-[16px] bg-violet-wash px-4 py-3">
            <StateLabel kind={TONE_KIND[meeting.verdict.tone]} className="text-[15px] leading-snug">{meeting.verdict.text}</StateLabel>
          </div>
        </Card>
      </div>

      {/* Every synastry aspect, by significance */}
      <Section title={`Every aspect with ${name}`}>
        {meeting.aspects.length > 0 ? (
          <div className="flex flex-col gap-4">
            <div className="grid gap-4 md:grid-cols-2">{meeting.aspects.slice(0, 4).map(aspectTile)}</div>
            {meeting.aspects.length > 4 && (
              <ReadMore label={`Show all ${meeting.aspects.length} aspects`} lessLabel="Show fewer">
                <div className="grid gap-4 pt-0 md:grid-cols-2">{meeting.aspects.slice(4).map(aspectTile)}</div>
              </ReadMore>
            )}
          </div>
        ) : (
          <p className="text-[16px] text-ink-muted">No synastry aspects within orb.</p>
        )}
      </Section>

      {/* The money houses of both charts */}
      <Section title="Money houses side by side">
        <div className="grid gap-4 lg:grid-cols-3">
          {meeting.houses.map((pair) => (
            <Card key={pair.house} className="flex flex-col gap-4">
              <p className="font-display text-[28px] leading-none lining-nums text-ink">House {pair.house}</p>
              <dl className="flex flex-col gap-2 text-[15px]">
                <div className="flex flex-col gap-0.5">
                  <dt className="font-semibold text-violet-ink">Your planets</dt>
                  <dd className="text-ink">{pair.yours.length > 0 ? pair.yours.join(', ') : 'Empty'}</dd>
                </div>
                <div className="flex flex-col gap-0.5">
                  <dt className="font-semibold text-violet-ink">{name}’s planets</dt>
                  <dd className="text-ink">{pair.its.length > 0 ? pair.its.join(', ') : 'Empty'}</dd>
                </div>
              </dl>
              <p className="text-[16px] leading-relaxed text-ink-2">{pair.text}</p>
            </Card>
          ))}
        </div>
      </Section>

      {/* What passes through the money houses now */}
      <Section title={`Transits on your chart and ${name}’s`}>
        {meeting.passing.length > 0 ? (
          <div className="grid gap-4 md:grid-cols-2">
            {meeting.passing.map((row) => {
              const both = row.yourHouse !== null && row.itsHouse !== null;
              return (
                <Card key={row.planet} className={cn('flex flex-col gap-3 p-5 md:p-6', both && 'border-violet-soft bg-violet-wash')}>
                  <p className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
                    <span className="inline-flex items-center gap-2 text-[17px] font-semibold text-ink"><PlanetGlyph name={row.planet} size={18} strokeWidth={1.7} />{row.planet}</span>
                    {both && <StateLabel kind="live" className="text-[14px]">On both charts</StateLabel>}
                  </p>
                  <p className="flex flex-wrap gap-x-5 gap-y-1 text-[15px] text-ink-2">
                    {row.yourHouse !== null && <span>Your house <b className="tabular-nums text-ink">{row.yourHouse}</b></span>}
                    {row.itsHouse !== null && <span>{name}’s house <b className="tabular-nums text-ink">{row.itsHouse}</b></span>}
                  </p>
                  <p className="text-[16px] leading-relaxed text-ink-2">{row.text}</p>
                </Card>
              );
            })}
          </div>
        ) : (
          <p className="text-[16px] text-ink-muted">No major financial transits are active right now.</p>
        )}
      </Section>
    </div>
  );
}
