import { useEffect, useState, useCallback } from 'react';
import {
  aspectDetail, planetInHouseDetail, houseOverviewDetail, shortAspectMeaning, retrogradeDetail,
  type AspectDetail, type HouseDetail,
} from '../utils/astro-explain';
import {
  getTransitsToHouses,
  getTransitsToHousesForDate,
  getCurrentTransits,
  MONEY_HOUSES,
  getComprehensiveFinancialAnalysis,
  getPersonalizedFibonacciReport,
} from '../utils/astrology';
import type { NatalChart, TransitData, PlanetPosition, ComprehensiveFinancialAnalysis, PersonalizedFibonacciReport, MajorConjunction } from '../utils/astrology';
import { analysisApi } from '../utils/api';
import { dayForecast, dayNet, dayStars, type DayScores } from '../utils/day-outlook';
import { useAssetBotSignal } from '../hooks/useAssetBotSignal';
import { AssetSignalSummary } from './AssetSignalSummary';
import { CRYPTO_CHARTS, COMMODITY_CHARTS, getHouseForLongitude } from '../utils/astrology';
import type { AssetType } from '../utils/api';
import { PlanetGlyph, ASPECT_SYMBOLS } from './ui/Glyph';
import { Button, Collapse, Icon, Mark, Skeleton, StateLabel, cn, type MarkKind } from '../redesign/ui';
import { AstroExplainModal } from './ui/AstroExplainModal';

// ── Retrogrades against this chart ───────────────────────────────────────────
// For each planet retrograde right now: which house of this chart it transits
// and its tightest aspect to a natal point. How much pressure each one adds is
// WITHHELD FROM THE PUBLIC SOURCE: every score in this source is 0.
const RETRO_ASPECTS: Array<{ name: string; angle: number; hard: boolean }> = [
  { name: 'conjunct', angle: 0, hard: true },
  { name: 'sextile', angle: 60, hard: false },
  { name: 'square', angle: 90, hard: true },
  { name: 'trine', angle: 120, hard: false },
  { name: 'opposite', angle: 180, hard: true },
];

interface RetroImpact {
  planet: string;
  symbol: string;
  sign: string;
  house: number;
  aspectText: string | null;
  hardAspect: boolean;
  score: number;
}

function computeRetroImpacts(currentPlanets: PlanetPosition[], chart: NatalChart): { impacts: RetroImpact[]; total: number } {
  const natalPoints: Array<{ name: string; longitude: number }> = [
    { name: 'Sun', longitude: chart.sun.longitude }, { name: 'Moon', longitude: chart.moon.longitude },
    { name: 'Mercury', longitude: chart.mercury.longitude }, { name: 'Venus', longitude: chart.venus.longitude },
    { name: 'Mars', longitude: chart.mars.longitude }, { name: 'Jupiter', longitude: chart.jupiter.longitude },
    { name: 'Saturn', longitude: chart.saturn.longitude }, { name: 'Uranus', longitude: chart.uranus.longitude },
    { name: 'Neptune', longitude: chart.neptune.longitude }, { name: 'Pluto', longitude: chart.pluto.longitude },
  ];
  const impacts: RetroImpact[] = [];
  for (const p of currentPlanets) {
    if (!p.retrograde) continue;
    if (p.name === 'Sun' || p.name === 'Moon') continue; // never retrograde
    // tightest aspect to any natal point within a 6° orb
    let best: { text: string; hard: boolean; orb: number } | null = null;
    for (const n of natalPoints) {
      let sep = Math.abs(p.longitude - n.longitude) % 360;
      if (sep > 180) sep = 360 - sep;
      for (const a of RETRO_ASPECTS) {
        const orb = Math.abs(sep - a.angle);
        if (orb <= 6 && (!best || orb < best.orb)) {
          best = { text: `${a.name} natal ${n.name} (${orb.toFixed(1)}° orb)`, hard: a.hard, orb };
        }
      }
    }
    impacts.push({
      planet: p.name,
      symbol: p.symbol,
      sign: p.sign,
      house: getHouseForLongitude(p.longitude, chart.houseCusps),
      aspectText: best?.text ?? null,
      hardAspect: best?.hard ?? false,
      score: 0,
    });
  }
  return { impacts, total: impacts.reduce((s, i) => s + i.score, 0) };
}

// Transit scoring is handled server-side

// Investment-focused interpretations for planets transiting financial houses
type TransitAsset = AssetType | 'stock' | 'index';
function getTransitInvestmentMeaning(planet: string, house: number, assetType: TransitAsset): string {
  const interpretations: Record<string, Record<number, Record<AssetType | 'default', string>>> = {
    Sun: {
      2: {
        crypto: 'Focus on portfolio value. Good time to assess holdings and shine light on hidden gems.',
        gold: 'Gold attracts attention. Central banks and institutions may be active buyers.',
        silver: 'Silver value in spotlight. Industrial demand news may move prices.',
        oil: 'Energy sector leadership. OPEC decisions and supply issues gain attention.',
        personal: 'Time to focus on your earning potential and reassess your financial values.',
        default: 'Spotlight on finances. Good visibility for investment decisions.',
      },
      8: {
        crypto: 'DeFi and staking gains highlighted. Deep market transformations possible.',
        gold: 'Inherited wealth, trusts, and institutional gold holdings in focus.',
        silver: 'Leveraged silver plays and derivatives may see action.',
        oil: 'Oil futures, hedging strategies, and power plays in energy sector.',
        personal: 'Shared resources and investment returns come into focus.',
        default: 'Transformation through shared resources. Investments may yield returns.',
      },
      11: {
        crypto: 'Community-driven gains. Social sentiment bullish, network effects strong.',
        gold: 'Gold ETFs and group investment vehicles favored.',
        silver: 'Silver stacking communities active. Collective buying pressure.',
        oil: 'Energy sector alliances. OPEC+ coordination in focus.',
        personal: 'Gains from group activities and network connections.',
        default: 'Profits from collective efforts. Community investments favored.',
      },
    },
    Moon: {
      2: {
        crypto: 'Emotional trading day. Sentiment swings can move markets fast.',
        gold: 'Safe haven flows based on emotional market reactions.',
        silver: 'Retail sentiment drives silver. Watch for emotional buying waves.',
        oil: 'Consumer demand sentiment affects oil. Emotional market reactions.',
        personal: 'Your spending may be emotionally driven today. Be mindful.',
        default: 'Emotional attachment to finances. Mood affects spending.',
      },
      8: {
        crypto: 'Emotional responses to DeFi yields. Fear and greed amplified.',
        gold: 'Emotional decisions about inheritance or deep wealth storage.',
        silver: 'Gut feelings about leveraged positions may be strong.',
        oil: 'Emotional reactions to geopolitical oil news.',
        personal: 'Intuitive insights about investments and shared resources.',
        default: 'Emotional depth in financial matters. Trust your instincts.',
      },
      11: {
        crypto: 'Community sentiment highly emotional. Social media drives action.',
        gold: 'Group emotions affect gold sentiment. Follow the crowd or contrarian?',
        silver: 'Silver squeeze sentiment. Retail emotions running high.',
        oil: 'Public mood affects energy policy discussions.',
        personal: 'Emotional connections to groups may bring financial opportunities.',
        default: 'Emotional gains from community. Networking brings nurturing.',
      },
    },
    Mercury: {
      2: {
        crypto: 'News moves markets. Tech announcements and updates critical.',
        gold: 'Financial news and economic data releases affect gold.',
        silver: 'Industrial demand reports and tech news impact silver.',
        oil: 'Inventory reports and supply data drive oil prices.',
        personal: 'Financial communications important. Good time for money talks.',
        default: 'Financial discussions and negotiations favored.',
      },
      8: {
        crypto: 'Smart contract news. Protocol updates and security announcements.',
        gold: 'Tax and estate planning discussions. Wealth transfer news.',
        silver: 'Derivative market analysis. Options and futures commentary.',
        oil: 'Energy policy debates. Pipeline and infrastructure news.',
        personal: 'Good time to discuss joint finances and investment strategies.',
        default: 'Communications about shared resources. Research investments.',
      },
      11: {
        crypto: 'Social media buzz drives prices. Community announcements.',
        gold: 'ETF commentary and analyst reports circulate.',
        silver: 'Online communities share DD and analysis.',
        oil: 'OPEC communications and energy alliance news.',
        personal: 'Networking brings financial ideas. Group discussions valuable.',
        default: 'Intellectual gains from groups. Ideas flow from community.',
      },
    },
    Venus: {
      2: {
        crypto: 'Value appreciation likely. Attractive entry points may appear.',
        gold: 'Gold as luxury and store of value emphasized. Jewelry demand up.',
        silver: 'Silver\'s beauty and value highlighted. Collectibles market active.',
        oil: 'Energy sector valuations attractive. Dividend plays favored.',
        personal: 'Attract money through charm. Good time for salary negotiations.',
        default: 'Financial harmony. Values align with investments.',
      },
      8: {
        crypto: 'Yield farming and staking rewards attractive. DeFi gains.',
        gold: 'Inherited gold or gifted precious metals. Wealth transfers.',
        silver: 'Leveraged gains in silver possible. Attractive risk/reward.',
        oil: 'Joint ventures in energy attractive. Partnership deals.',
        personal: 'Benefits from partners\' resources. Shared wealth grows.',
        default: 'Attractive returns from investments. Pleasurable gains.',
      },
      11: {
        crypto: 'Social tokens and community coins gain value.',
        gold: 'Group gold investments attractive. Collective buying.',
        silver: 'Silver stacking communities thrive. Social gains.',
        oil: 'Energy alliances profitable. OPEC+ benefits members.',
        personal: 'Friends bring financial benefits. Social gains likely.',
        default: 'Profits through social connections. Harmonious group finances.',
      },
    },
    Mars: {
      2: {
        crypto: 'Aggressive trading. Volatility spikes. Action-oriented market.',
        gold: 'Gold responds to conflict news. Safe haven demand from aggression.',
        silver: 'Industrial demand surge. Silver moves with momentum.',
        oil: 'Geopolitical aggression spikes oil. Conflict premium in play.',
        personal: 'Drive to earn more. Aggressive financial moves possible.',
        default: 'Energy directed at finances. Aggressive money moves.',
      },
      8: {
        crypto: 'DeFi exploits possible. Aggressive yield hunting. High risk/reward.',
        gold: 'Power struggles over wealth. Aggressive estate moves.',
        silver: 'Leveraged silver plays heat up. Aggressive speculation.',
        oil: 'Energy wars and power struggles. Pipeline politics.',
        personal: 'Conflicts over shared resources. Assert your financial rights.',
        default: 'Intensity around shared resources. Transformation through action.',
      },
      11: {
        crypto: 'Community FOMOs hard. Aggressive social trading.',
        gold: 'Groups aggressively accumulate. Coordinated buying.',
        silver: 'Silver squeeze attempts. Aggressive retail action.',
        oil: 'OPEC+ aggressive on production. Alliance power moves.',
        personal: 'Assertive in group financial situations. Lead the charge.',
        default: 'Action-oriented group finances. Assertive networking.',
      },
    },
    Jupiter: {
      2: {
        crypto: 'Expansion and growth phase. Institutional adoption increases.',
        gold: 'Gold bull market conditions. Central bank buying expands.',
        silver: 'Silver demand expansion. Industrial growth bullish.',
        oil: 'Demand expansion. Economic growth boosts energy.',
        personal: 'Financial abundance period. Income growth likely.',
        default: 'Financial expansion. Optimism about money.',
      },
      8: {
        crypto: 'Massive DeFi gains possible. Institutional investment expands.',
        gold: 'Large inheritance or wealth transfers. Expanding assets.',
        silver: 'Leveraged gains expand. Big moves in derivatives.',
        oil: 'Major energy deals. Expansion of resources.',
        personal: 'Benefits from others expand. Investment returns grow.',
        default: 'Expansion through shared resources. Lucky investments.',
      },
      11: {
        crypto: 'Community explodes with growth. Network effects compound.',
        gold: 'ETF inflows expand. Group investment vehicles boom.',
        silver: 'Silver community grows. Social buying expands.',
        oil: 'OPEC+ influence expands. Global energy alliances grow.',
        personal: 'Abundant gains from groups. Lucky social connections.',
        default: 'Expansive gains from community. Abundant networking.',
      },
    },
    Saturn: {
      2: {
        crypto: 'Regulation concerns. Market structure tightens. Patient accumulation.',
        gold: 'Gold as serious store of value. Long-term holding emphasized.',
        silver: 'Industrial demand meets supply constraints. Serious accumulation.',
        oil: 'OPEC restrictions. Supply constraints affect prices.',
        personal: 'Financial restrictions. Budget carefully. Build slowly.',
        default: 'Financial discipline required. Slow, steady growth.',
      },
      8: {
        crypto: 'DeFi regulations coming. Smart contract audits. Security focus.',
        gold: 'Inheritance taxes and estate restrictions. Wealth transfer delays.',
        silver: 'Leveraged positions face margin calls. Risk management crucial.',
        oil: 'Energy sector faces restrictions. Environmental regulations.',
        personal: 'Limitations on shared resources. Debt restructuring needed.',
        default: 'Restrictions on investments. Patient transformation.',
      },
      11: {
        crypto: 'Community faces tests. Only strong projects survive.',
        gold: 'Group investments face limitations. ETF restrictions possible.',
        silver: 'Silver communities tested. Weak hands shake out.',
        oil: 'OPEC+ faces internal challenges. Alliance tested.',
        personal: 'Social circle narrows to serious connections. Quality over quantity.',
        default: 'Gains require work. Serious networking only.',
      },
    },
    Uranus: {
      2: {
        crypto: 'Sudden price swings. Revolutionary value changes. Expect the unexpected.',
        gold: 'Gold reacts to monetary policy shocks. Sudden moves.',
        silver: 'Tech disruption affects silver demand. Sudden changes.',
        oil: 'Energy disruption. Alternative energy shocks oil prices.',
        personal: 'Unexpected income or expenses. Financial surprises.',
        default: 'Financial surprises. Revolutionary money changes.',
      },
      8: {
        crypto: 'DeFi innovations disrupt. Flash loans, new protocols shock markets.',
        gold: 'Unexpected inheritance or wealth transfers. Shocking gains.',
        silver: 'Leveraged positions face sudden reversals. Volatility extreme.',
        oil: 'Sudden supply disruptions. Geopolitical shocks.',
        personal: 'Sudden changes in shared resources. Unexpected returns.',
        default: 'Shocking transformations. Revolutionary investments.',
      },
      11: {
        crypto: 'Viral community moments. Sudden social price action.',
        gold: 'Group gold buying suddenly changes. Flash mobs accumulate.',
        silver: 'Silver squeeze attempts cause sudden moves.',
        oil: 'OPEC+ surprises markets with unexpected decisions.',
        personal: 'Sudden gains from unexpected social connections.',
        default: 'Unexpected group gains. Revolutionary networking.',
      },
    },
    Neptune: {
      2: {
        crypto: 'Speculation and illusion. Be wary of too-good-to-be-true projects.',
        gold: 'Gold as dream of wealth. Idealized but real value.',
        silver: 'Silver dreams. Speculative fever. Watch for manipulation.',
        oil: 'Oil price manipulation concerns. Hidden supply data.',
        personal: 'Financial confusion possible. Dreams vs reality check needed.',
        default: 'Financial illusions. Inspired but verify all investments.',
      },
      8: {
        crypto: 'Rug pulls and scams possible. Due diligence critical.',
        gold: 'Hidden wealth. Tax havens. Unclear ownership.',
        silver: 'Derivative manipulation. Hidden positions affect prices.',
        oil: 'Hidden reserves. Unclear geopolitical motivations.',
        personal: 'Confusion about shared resources. Seek clarity.',
        default: 'Illusions about investments. Spiritual transformation.',
      },
      11: {
        crypto: 'Community caught in dreams. Cult-like project behavior.',
        gold: 'Group gold dreams. Collective illusions about wealth.',
        silver: 'Silver squeeze dreams. Community may be misled.',
        oil: 'OPEC+ opacity. Alliance motivations unclear.',
        personal: 'Idealistic about group gains. Verify opportunities.',
        default: 'Dreamy group finances. Inspired networking.',
      },
    },
    Pluto: {
      2: {
        crypto: 'Deep transformation of value. Wealth concentration or redistribution.',
        gold: 'Power moves in gold market. Central bank accumulation.',
        silver: 'Industrial silver undergoes major transformation.',
        oil: 'Deep power shifts in energy. Major structural changes.',
        personal: 'Profound financial transformation. Wealth regeneration.',
        default: 'Financial power shifts. Deep transformation of values.',
      },
      8: {
        crypto: 'DeFi power struggles. Major protocol transformations.',
        gold: 'Massive wealth transfers. Generational shifts.',
        silver: 'Leveraged positions face total transformation.',
        oil: 'Energy sector faces existential transformation.',
        personal: 'Profound changes in shared resources. Power dynamics shift.',
        default: 'Deep investment transformation. Total regeneration.',
      },
      11: {
        crypto: 'Community power dynamics shift. Leadership changes.',
        gold: 'Group gold investment strategies transform.',
        silver: 'Silver community undergoes major changes.',
        oil: 'OPEC+ power structure transforms.',
        personal: 'Social circle transforms. Powerful new connections.',
        default: 'Powerful group transformations. Intense networking.',
      },
    },
  };

  const planetInterp = interpretations[planet];
  if (!planetInterp) return 'Transit influence active.';

  const houseInterp = planetInterp[house];
  if (!houseInterp) return 'Transit influence active.';

  const key = assetType === 'stock' || assetType === 'index' ? 'default' : assetType;
  return houseInterp[key] || houseInterp.default || 'Transit influence active.';
}

// ── Display helpers (astradia) ───────────────────────────────────────────────
const MONEY_HOUSE_NUMS = [2, 8, 11];

/** Reference labels for the three financial houses; the engine's MONEY_HOUSES text stays as the tooltip. */
const HOUSE_LABELS: Record<number, { name: string; desc: string }> = {
  2: { name: 'House of Money', desc: 'income & value' },
  8: { name: 'House of Shared Resources', desc: 'investments & transformation' },
  11: { name: 'House of Gains', desc: 'profits & community' },
};

type Tone = 'bullish' | 'bearish' | 'volatile' | 'neutral';

/**
 * Display tone of one transit aspect. Which contacts read as bullish, bearish
 * or volatile is WITHHELD FROM THE PUBLIC SOURCE: every row is neutral here.
 * The scores of a chart come from the analysis API.
 */
function aspectTone(_transitPlanet: string, _type: string): Tone {
  return 'neutral';
}

const NUM_WORDS = ['none', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve', 'thirteen', 'fourteen', 'fifteen'];
const numWord = (n: number) => NUM_WORDS[n] ?? String(n);
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const fmtShortDate = (d: Date) => d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
const fmtDate = (d: Date) => d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });

const CAUTION_KIND: Record<string, MarkKind> = { LOW: 'up', MODERATE: 'live', HIGH: 'down', EXTREME: 'down' };
const SIGNAL_KIND: Record<string, MarkKind> = { BULLISH: 'up', BEARISH: 'down', VOLATILE: 'live', NEUTRAL: 'neutral' };
const TONE_KIND: Record<Tone, MarkKind> = { bullish: 'up', bearish: 'down', volatile: 'live', neutral: 'neutral' };
const TONE_WORD: Record<Tone, { personal: string; asset: string }> = {
  bullish: { personal: 'Flowing', asset: 'Bullish' },
  bearish: { personal: 'Testing', asset: 'Bearish' },
  volatile: { personal: 'Charged', asset: 'Volatile' },
  neutral: { personal: 'Quiet', asset: 'Neutral' },
};
const sentence = (s: string) => s.charAt(0) + s.slice(1).toLowerCase();

/** Five dots, filled in gold up to the rating. */
function RatingDots({ filled }: { filled: number }) {
  return (
    <span className="inline-flex items-center gap-1.5" role="img" aria-label={`${filled} of 5`}>
      {[1, 2, 3, 4, 5].map(i => (
        <span key={i} aria-hidden="true" className={cn('size-3 rounded-full', i <= filled ? 'bg-gold-ring' : 'border-[1.5px] border-line-strong')} />
      ))}
    </span>
  );
}

function ConjunctionRow({ kind, conj }: { kind: 'recent' | 'upcoming'; conj: MajorConjunction }) {
  return (
    <li className="flex flex-col gap-1 border-b border-line py-3 last:border-b-0">
      <p className="flex flex-wrap items-baseline gap-x-3 text-[15px]">
        <span className="font-semibold text-ink">{conj.planets.replace(/\s*-\s*/g, ' and ')}</span>
        <span className="tabular-nums text-ink-muted">{kind === 'upcoming' ? 'Coming' : 'Recent'} · {fmtShortDate(conj.date)}</span>
      </p>
      <p className="text-[15px] leading-relaxed text-ink-2" title={conj.significance}>{conj.marketImpact}</p>
    </li>
  );
}

interface TransitTrackerProps {
  assetSymbol?: string;
  natalChart: NatalChart;
  title: string;
  currentLatitude?: number;
  currentLongitude?: number;
  assetType?: TransitAsset;
  allowInterpretations?: boolean;
  /** Render the collapsible "Market-Wide Astrological Conditions" card after the transits card (default true). */
  showMarketConditions?: boolean;
  /** Render the star-rated outlook card after the market card (default true). */
  showDailyOutlook?: boolean;
  fetchPersonalScores?: boolean;
  /** Market-wide card starts expanded (default false, as in the reference). */
  marketConditionsDefaultOpen?: boolean;
  /** Extra class on the main "Real-time transits" card. */
  className?: string;
  /** Override the transits card head (default "Real-time transits · {title}"). */
  heading?: string;
  /** Override the line under the head (default "Live sky · current planetary positions · auto-refresh 60s"). */
  subheading?: string;
}

interface FinancialAnalysis {
  bullishScore: number;
  bearishScore: number;
  volatilityScore: number;
  netScore: number;
  outlook: 'bullish' | 'bearish' | 'neutral' | 'volatile';
  breakdown: {
    traditionalBullish: number;
    traditionalBearish: number;
    traditionalVolatility: number;
    fibBullish: number;
    fibBearish: number;
    fibVolatile: number;
  };
}

/**
 * Renders a fragment of cards so a parent grid can place them:
 *   1. `.tt-card` — "Real-time transits · {title}" (sky chips, financial houses, active aspects)
 *   2. `.tt-card--market.tt-span` — collapsible "Market-Wide Astrological Conditions"
 *   3. `.tt-card--outlook.tt-span` — the star-rated outlook of the day
 * Inside a `.tt-layout` grid (wheel | transits) the `.tt-span` cards go full width.
 */
export function TransitTracker({
  natalChart, title, currentLatitude, currentLongitude, assetType = 'personal', assetSymbol,
  showMarketConditions = true, showDailyOutlook = true, marketConditionsDefaultOpen = false, className,
  heading, subheading, fetchPersonalScores = true, allowInterpretations = false,
}: TransitTrackerProps) {
  // Click-to-explain modal: a specific aspect or financial-house transit,
  // interpreted in plain language for a non-astrologer.
  const [explain, setExplain] = useState<AspectDetail | HouseDetail | null>(null);
  const isPersonal = assetType === 'personal';
  const detailed = !isPersonal || allowInterpretations;
  const AspectRow = detailed ? 'button' : 'div';
  const symbol = assetSymbol ?? Object.entries({ ...CRYPTO_CHARTS, ...COMMODITY_CHARTS })
    .find(([key, data]) => key === title.toUpperCase() || data.name === title)?.[0];
  const bot = useAssetBotSignal(symbol, !isPersonal);
  const subjectName = isPersonal ? 'you' : title;
  const [transits, setTransits] = useState<TransitData[]>([]);
  const [currentPlanets, setCurrentPlanets] = useState<PlanetPosition[]>([]);
  // Orb of the same aspect 24h ahead — closing orb = applying, widening = separating
  const [aheadOrbs, setAheadOrbs] = useState<Record<string, number>>({});
  const [lastUpdate, setLastUpdate] = useState<Date>(new Date());
  const [advancedAnalysis, setAdvancedAnalysis] = useState<ComprehensiveFinancialAnalysis | null>(null);
  const [financialAnalysis, setFinancialAnalysis] = useState<FinancialAnalysis | null>(null);
  const [mwOpen, setMwOpen] = useState(marketConditionsDefaultOpen);

  // Fetch market-wide weighted analysis from backend API
  const fetchMarketWideAnalysis = useCallback(async (rawData: ComprehensiveFinancialAnalysis) => {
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

      if (response.success && response.weightedIndicators) {
        // Merge API weighted data with raw data
        setAdvancedAnalysis(prev => prev ? {
          ...prev,
          weightedIndicators: response.weightedIndicators!,
          overallCaution: response.overallCaution || prev.overallCaution,
          summary: response.summary || '',
        } : prev);
      }
    } catch (error) {
      console.error('Error fetching market-wide weighted analysis:', error);
      // Keep existing data, just update summary to indicate error
      setAdvancedAnalysis(prev => prev ? {
        ...prev,
        summary: 'Unable to load weighted analysis from server.',
      } : prev);
    }
  }, []);

  // Fetch weighted scores from batch endpoint (same engine as all other tabs)
  // eslint-disable-next-line @typescript-eslint/no-unused-vars -- transit + fib data are computed for the API call site; scoring itself is server-side
  const fetchWeightedScores = useCallback(async (_transitData: TransitData[], _fibData: PersonalizedFibonacciReport | null) => {
    if (bot.authenticated || (isPersonal && !fetchPersonalScores)) return;
    try {
      // An explicit ticker may name an asset outside the browser's chart list.
      const ticker = isPersonal ? 'PERSONAL' : symbol;
      if (!ticker) return;
      const assetData = { symbol: ticker };

      if (isPersonal) {
        // The server reads saved birth data only for the personal chart.
        try {
          const saved = JSON.parse(localStorage.getItem('astrocharts_birth_data') || 'null');
          if (!saved?.date || saved.latitude === undefined || saved.longitude === undefined) return;
          const birth = new Date(saved.time ? `${saved.date}T${saved.time}:00` : saved.date);
          if (!Number.isFinite(birth.valueOf())) return;
        } catch { return; }
      }

      const result = await analysisApi.calculateNatalTransitScoreBatch({ assets: [assetData] });

      const r = result.results?.[assetData.symbol];
      if (result.success && r?.success) {
        setFinancialAnalysis({
          bullishScore: r.bullishScore || 0,
          bearishScore: r.bearishScore || 0,
          volatilityScore: r.volatilityScore || 0,
          netScore: r.transitScore || 0,
          outlook: (r.outlook || 'neutral') as FinancialAnalysis['outlook'],
          breakdown: {
            traditionalBullish: r.bullishScore || 0,
            traditionalBearish: r.bearishScore || 0,
            traditionalVolatility: r.volatilityScore || 0,
            fibBullish: 0,
            fibBearish: 0,
            fibVolatile: 0,
          },
        });
      }
    } catch (error) {
      console.error('Error fetching weighted scores:', error);
      setFinancialAnalysis({
        bullishScore: 0, bearishScore: 0, volatilityScore: 0, netScore: 0,
        outlook: 'neutral',
        breakdown: { traditionalBullish: 0, traditionalBearish: 0, traditionalVolatility: 0, fibBullish: 0, fibBearish: 0, fibVolatile: 0 },
      });
    }
  }, [symbol, bot.authenticated, isPersonal, fetchPersonalScores]);

  useEffect(() => {
    const updateTransits = async () => {
      // Get transit data (astronomical calculations - not proprietary)
      const newTransits = getTransitsToHouses(natalChart, [2, 8, 11], currentLatitude, currentLongitude);
      const positions = getCurrentTransits();
      // Same aspects 24h ahead: tells whether each orb is closing (applying) or widening (separating)
      const ahead = getTransitsToHousesForDate(natalChart, [2, 8, 11], new Date(Date.now() + 86_400_000));
      const orbMap: Record<string, number> = {};
      for (const t of ahead) for (const a of t.aspectsToNatal) orbMap[`${t.planet}|${a.type}|${a.planet2}`] = a.orb;
      setTransits(newTransits);
      setCurrentPlanets(positions);
      setAheadOrbs(orbMap);
      setLastUpdate(new Date());

      if (showMarketConditions) {
        const analysis = getComprehensiveFinancialAnalysis(new Date());
        setAdvancedAnalysis(analysis);
        await fetchMarketWideAnalysis(analysis);
      }

      // Get Fibonacci analysis for this chart (used for weighted scores API)
      const fibAnalysis = getPersonalizedFibonacciReport(natalChart, title, new Date());

      // Fetch weighted scores from backend API
      await fetchWeightedScores(newTransits, fibAnalysis);
    };

    updateTransits();

    // Update every minute for real-time feel
    const interval = setInterval(updateTransits, 60000);

    return () => clearInterval(interval);
  }, [natalChart, title, currentLatitude, currentLongitude, showMarketConditions, fetchMarketWideAnalysis, fetchWeightedScores]);

  const moneyHouseTransits = transits.filter((t) =>
    MONEY_HOUSE_NUMS.includes(t.houseTransit)
  );

  // Get all active aspects for display
  const significantAspects = transits.flatMap((t) => {
    return t.aspectsToNatal.map((aspect) => ({
      ...aspect,
      transitPlanet: t.planet,
      transitSymbol: t.symbol,
      houseTransit: t.houseTransit,
    }));
  });
  const shownAspects = significantAspects.slice(0, 15);
  const hardCount = significantAspects.filter(a => a.type === 'Square' || a.type === 'Opposition').length;
  const softCount = significantAspects.filter(a => a.type === 'Trine' || a.type === 'Sextile').length;
  const conjCount = significantAspects.filter(a => a.type === 'Conjunction').length;
  const inMoney = shownAspects.filter(a => MONEY_HOUSE_NUMS.includes(a.houseTransit)).length;
  const aspectsNote = shownAspects.length === 0 ? null
    : shownAspects.length === 1
      ? (inMoney === 1
        ? 'The one active aspect sits in a money house: expect the theme to play out in price.'
        : 'The one active aspect sits outside the money houses.')
      : inMoney === 0
        ? `None of the ${numWord(shownAspects.length)} actives sit in money houses.`
        : inMoney === shownAspects.length
          ? `All ${numWord(shownAspects.length)} actives sit in money houses: expect the theme to play out in price.`
          : `${cap(numWord(inMoney))} of ${numWord(shownAspects.length)} actives sit in money houses: expect the theme to play out in price.`;

  const updatedLabel = `Updated ${lastUpdate.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`;
  const [allAspects, setAllAspects] = useState(false);

  const keyActivate = (fn: () => void) => (e: React.KeyboardEvent) => {
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); fn(); }
  };

  const scores: DayScores | null = financialAnalysis && {
    bullish: financialAnalysis.bullishScore, bearish: financialAnalysis.bearishScore,
    volatility: financialAnalysis.volatilityScore, net: financialAnalysis.netScore, outlook: financialAnalysis.outlook,
  };
  const forecast = scores && dayForecast(scores, moneyHouseTransits.map((t) => t.planet));
  const word = (tone: Tone) => (isPersonal ? TONE_WORD[tone].personal : TONE_WORD[tone].asset);
  const firstAspects = shownAspects.slice(0, 5);
  const moreAspects = shownAspects.slice(5);

  const aspectRow = (aspect: (typeof shownAspects)[number], index: number) => {
    const natalPoint = aspect.planet2.replace('Natal ', '');
    const tone = aspectTone(aspect.transitPlanet, aspect.type);
    const ahead = aheadOrbs[`${aspect.transitPlanet}|${aspect.type}|${aspect.planet2}`];
    const dir = ahead === undefined ? '' : ahead < aspect.orb ? ', applying' : ', separating';
    const open = () => setExplain(aspectDetail(aspect.transitPlanet, aspect.type, natalPoint, aspect.orb, subjectName, isPersonal));
    return (
      <li key={index}>
        <AspectRow
          {...(detailed ? { type: 'button' as const, onClick: open } : {})}
          className={cn('grid w-full grid-cols-[auto_minmax(0,1fr)_auto] items-start gap-x-3 gap-y-1 rounded-[16px] px-3 py-3 text-left', detailed && 'transition-colors hover:bg-violet-wash')}
        >
          <Mark kind={TONE_KIND[tone]} className="mt-1.5" />
          <span className="flex min-w-0 flex-col gap-1">
            <span className="flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[16px] font-semibold text-ink">
              <PlanetGlyph name={aspect.transitPlanet} size={16} />{aspect.transitPlanet}
              <span aria-hidden="true" className="px-0.5 font-normal text-ink-muted">{ASPECT_SYMBOLS[aspect.type] ?? aspect.symbol}</span>
              <span className={detailed ? 'sr-only' : 'font-normal text-ink-2'}>{aspect.type}</span>
              <PlanetGlyph name={natalPoint} size={16} />{natalPoint}
            </span>
            {detailed && <span className="text-[15px] leading-relaxed text-ink-2">{shortAspectMeaning(aspect.transitPlanet, aspect.type, natalPoint)}</span>}
          </span>
          <span className="flex flex-col items-end gap-0.5 text-right text-[13px] tabular-nums text-ink-muted">
            <span className={cn('font-semibold', TONE_KIND[tone] === 'up' ? 'text-gold-ink' : TONE_KIND[tone] === 'down' ? 'text-rose-ink' : 'text-ink-2')}>{word(tone)}</span>
            <span>H{aspect.houseTransit} · {aspect.orb.toFixed(1)}°{dir}</span>
          </span>
        </AspectRow>
      </li>
    );
  };

  return (
    <>
      {/* ── The sky now, the money houses and the active aspects ────────── */}
      <section className={cn('@container flex min-w-0 flex-col gap-7 rounded-[24px] border border-line bg-vellum p-5 md:p-7', className)}>
        <div className="flex flex-col gap-1">
          <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
            <h3 className="font-display text-[24px] leading-tight text-ink md:text-[26px]">{heading ?? `The sky now, for ${title}`}</h3>
            <p className="text-[13px] tabular-nums text-ink-muted">{updatedLabel}</p>
          </div>
          {subheading && <p className="text-[15px] text-ink-muted">{subheading}</p>}
        </div>

        {/* Current sky */}
        {currentPlanets.length === 0 ? (
          <div className="grid grid-cols-2 gap-2 @lg:grid-cols-3 @4xl:grid-cols-5" aria-hidden="true">
            {Array.from({ length: 10 }, (_, i) => <Skeleton key={i} className="h-[58px] rounded-[14px]" />)}
          </div>
        ) : (
          <ul className="grid grid-cols-2 gap-2 @lg:grid-cols-3 @4xl:grid-cols-5" aria-label="Planets now">
            {currentPlanets.map((planet) => {
              const house = getHouseForLongitude(planet.longitude, natalChart.houseCusps);
              const money = MONEY_HOUSE_NUMS.includes(house);
              return (
                <li
                  key={planet.name}
                  className={cn('flex min-w-0 flex-col gap-0.5 rounded-[14px] px-3 py-2.5', money ? 'bg-gold-soft' : 'bg-violet-wash')}
                  title={`${planet.name} ${planet.sign} ${planet.degree}°${planet.minute}'${planet.retrograde ? ' retrograde' : ''} · house ${house}`}
                >
                  <span className="flex items-center gap-1.5 text-[15px] font-semibold text-ink">
                    <PlanetGlyph name={planet.name} size={15} />
                    <span className="truncate">{planet.name}</span>
                    {planet.retrograde && <span className="text-[12px] font-bold text-violet-ink" title="Retrograde">R</span>}
                  </span>
                  <span className="text-[13px] tabular-nums text-ink-2">
                    {planet.degree}° {planet.sign.slice(0, 3)} · <span className={money ? 'font-semibold text-gold-ink' : ''}>H{house}</span>
                  </span>
                </li>
              );
            })}
          </ul>
        )}

        {/* Money houses */}
        <div className="flex flex-col gap-3">
          <h4 className="text-[16px] font-semibold text-ink">{isPersonal ? 'Planets in your money houses' : 'Planets in its money houses'}</h4>
          <div className="grid grid-cols-1 gap-3 @3xl:grid-cols-3">
            {MONEY_HOUSE_NUMS.map((houseNum) => {
              const houseInfo = MONEY_HOUSES[houseNum as keyof typeof MONEY_HOUSES];
              const labels = HOUSE_LABELS[houseNum];
              const planetsInHouse = transits.filter((t) => t.houseTransit === houseNum);
              return (
                <div key={houseNum} className="flex min-w-0 flex-col gap-2 rounded-[18px] border border-line p-3">
                  <button
                    type="button"
                    onClick={() => setExplain(houseOverviewDetail(houseNum, subjectName, isPersonal))}
                    title={`${houseInfo.name}: ${houseInfo.meaning}`}
                    className="flex flex-col items-start gap-0.5 rounded-[12px] px-1 py-0.5 text-left hover:bg-violet-wash"
                  >
                    <span className="text-[14px] font-semibold text-violet-ink">House {houseNum}</span>
                    <span className="text-[15px] font-semibold text-ink">{labels.name.replace('House of ', '')}</span>
                    <span className="text-[13px] text-ink-muted">{labels.desc.replace('&', 'and')}</span>
                  </button>
                  {planetsInHouse.length > 0 ? planetsInHouse.map((transit) => {
                    const pos = currentPlanets.find(p => p.name === transit.planet);
                    const open = () => setExplain(planetInHouseDetail(transit.planet, houseNum, transit.currentSign, subjectName, isPersonal));
                    return (
                      <div
                        key={transit.planet}
                        {...(detailed ? { role: 'button', tabIndex: 0, onClick: open, onKeyDown: keyActivate(open) } : {})}
                        className={cn('flex flex-col gap-1 rounded-[14px] bg-violet-wash p-3', detailed && 'cursor-pointer transition-colors hover:bg-violet-soft')}
                      >
                        <span className="flex flex-wrap items-center gap-1.5 text-[15px] font-semibold text-ink">
                          <PlanetGlyph name={transit.planet} size={15} />{transit.planet}
                          <span className="font-normal tabular-nums text-ink-2">in {transit.currentSign} at {transit.currentDegree}°{pos?.retrograde ? ', retrograde' : ''}</span>
                        </span>
                        {detailed && <span className="text-[14px] leading-relaxed text-ink-2">{getTransitInvestmentMeaning(transit.planet, houseNum, assetType)}</span>}
                      </div>
                    );
                  }) : (
                    <p className="px-1 text-[14px] text-ink-muted">No planet passing through now.</p>
                  )}
                </div>
              );
            })}
          </div>
        </div>

        {/* Active aspects */}
        {significantAspects.length > 0 && (
          <div className="flex flex-col gap-2">
            <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
              <h4 className="text-[16px] font-semibold text-ink">Active aspects</h4>
              <p className="flex flex-wrap gap-x-4 gap-y-1 text-[14px] text-ink-2">
                <StateLabel kind="down" className="font-medium">{hardCount} testing</StateLabel>
                <StateLabel kind="up" className="font-medium">{softCount} flowing</StateLabel>
                <StateLabel kind="live" className="font-medium">{conjCount} blending</StateLabel>
              </p>
            </div>
            <ul className="-mx-3 flex flex-col">{firstAspects.map(aspectRow)}</ul>
            {moreAspects.length > 0 && (
              <>
                <Collapse open={allAspects}>
                  <ul className="-mx-3 flex flex-col">{moreAspects.map((a, i) => aspectRow(a, i + 5))}</ul>
                </Collapse>
                <Button variant="text" chevron aria-expanded={allAspects} onClick={() => setAllAspects(v => !v)} className="self-start">
                  {allAspects ? 'Show fewer' : `Show all ${shownAspects.length} aspects`}
                </Button>
              </>
            )}
            {!isPersonal && aspectsNote && <p className="text-[14px] text-ink-muted">{aspectsNote}</p>}
          </div>
        )}
      </section>

      {/* ── The wider sky: market-wide conditions (collapsible) ─────────── */}
      {showMarketConditions && advancedAnalysis && (() => {
        const a = advancedAnalysis;
        const caution = a.overallCaution;
        const signal = a.weightedIndicators.dominantSignal;
        const { impacts, total } = computeRetroImpacts(currentPlanets, natalChart);
        const firstRetro = a.retrogradeStatus.find(r => r.isRetrograde);
        const e = a.eclipseData;
        const conj = a.majorConjunctions;
        return (
          <section className="@container flex min-w-0 flex-col rounded-[24px] border border-line bg-vellum p-5 md:p-7">
            <button
              type="button"
              aria-expanded={mwOpen}
              onClick={() => setMwOpen(o => !o)}
              className="flex w-full items-center justify-between gap-4 text-left"
            >
              <span className="flex flex-col gap-1">
                <span className="font-display text-[24px] leading-tight text-ink md:text-[26px]">The wider sky</span>
                <span className="flex flex-wrap gap-x-4 gap-y-1 text-[14px]">
                  <StateLabel kind={CAUTION_KIND[caution] ?? 'neutral'} className="font-medium">Caution {caution.toLowerCase()}</StateLabel>
                  <StateLabel kind={SIGNAL_KIND[signal] ?? 'neutral'} className="font-medium">Overall {signal.toLowerCase()}</StateLabel>
                </span>
              </span>
              <Icon name="chevronDown" className="rd-chev--nested shrink-0 text-ink-2" />
            </button>
            <Collapse open={mwOpen}>
              <div className="flex flex-col gap-7 pt-6">
                {a.summary && <p className="max-w-[64ch] text-[16px] leading-relaxed text-ink-2">{a.summary}</p>}

                {a.weightedIndicators.indicators.length > 0 && (
                  <ul className="grid grid-cols-1 gap-2 @lg:grid-cols-2">
                    {a.weightedIndicators.indicators.slice(0, 4).map((ind, idx) => (
                      <li key={idx} className="flex items-start gap-3 rounded-[14px] bg-violet-wash p-3" title={`${ind.importance} · ${ind.description}`}>
                        <Mark kind={SIGNAL_KIND[ind.impact] ?? 'neutral'} className="mt-1" />
                        <span className="flex min-w-0 flex-col">
                          <span className="text-[15px] font-semibold text-ink">{ind.indicator}</span>
                          <span className="text-[13px] text-ink-muted">{sentence(ind.impact)}</span>
                        </span>
                      </li>
                    ))}
                  </ul>
                )}

                <div className="grid grid-cols-1 gap-3 @4xl:grid-cols-3">
                  <div className="flex min-w-0 flex-col gap-3 rounded-[18px] border border-line p-4">
                    <h4 className="text-[16px] font-semibold text-ink">Retrogrades</h4>
                    <div className="flex flex-wrap gap-1.5">
                      {a.retrogradeStatus.map((retro) => (
                        <button
                          key={retro.planet}
                          type="button"
                          onClick={() => setExplain(retrogradeDetail(retro.planet, retro.isRetrograde))}
                          title={retro.financialImpact}
                          className={cn('inline-flex min-h-9 items-center gap-1.5 rounded-[10px] px-2.5 text-[14px] transition-colors', retro.isRetrograde ? 'bg-rose-soft font-semibold text-rose-ink' : 'bg-violet-wash text-ink-2 hover:bg-violet-soft')}
                        >
                          <PlanetGlyph name={retro.planet} size={14} />{retro.planet}{retro.isRetrograde ? ' R' : ''}
                        </button>
                      ))}
                    </div>
                    {firstRetro && <p className="text-[14px] leading-relaxed text-ink-2">{firstRetro.tradingAdvice}</p>}
                    {impacts.length > 0 && (
                      <div className="flex flex-col gap-2 border-t border-line pt-3">
                        <p className="flex items-baseline justify-between gap-3 text-[14px]">
                          <span className="font-semibold text-ink">On {isPersonal ? 'your' : 'this'} chart</span>
                          <span className={cn('tabular-nums font-semibold', total <= -25 ? 'text-rose-ink' : total <= -12 ? 'text-violet-ink' : 'text-ink-2')}>Pressure {total}</span>
                        </p>
                        {impacts.map(im => (
                          <p key={im.planet} className="flex flex-wrap items-center gap-x-1.5 text-[14px] text-ink-2">
                            <PlanetGlyph name={im.planet} size={14} />
                            <b className="font-semibold text-ink">{im.planet} R</b>
                            <span>in {im.sign}, house {im.house}.</span>
                            <span className={im.hardAspect ? 'text-rose-ink' : 'text-gold-ink'}>{im.aspectText ?? 'No natal contact.'}</span>
                            <span className="ml-auto tabular-nums text-ink-muted">{im.score}</span>
                          </p>
                        ))}
                      </div>
                    )}
                  </div>

                  <div className="flex min-w-0 flex-col gap-2 rounded-[18px] border border-line p-4">
                    <h4 className="text-[16px] font-semibold text-ink">Eclipses</h4>
                    <StateLabel kind={e.isEclipseSeason ? 'live' : 'rest'}>{e.isEclipseSeason ? 'Eclipse season is on' : 'No eclipse season now'}</StateLabel>
                    {e.nearestEclipse && (
                      <p className="text-[14px] tabular-nums text-ink-2">
                        Next: {cap(e.nearestEclipse.type.toLowerCase())}, {fmtDate(e.nearestEclipse.date)} (in {Math.ceil(e.proximity)} days)
                      </p>
                    )}
                    <p className="text-[14px] leading-relaxed text-ink-2">{e.tradingAdvice}</p>
                  </div>

                  <div className="flex min-w-0 flex-col gap-2 rounded-[18px] border border-line p-4">
                    <h4 className="text-[16px] font-semibold text-ink">Lunar nodes</h4>
                    <p className="flex items-center gap-1.5 text-[15px] text-ink"><PlanetGlyph name="North Node" size={15} strokeWidth={1.7} />North node in {a.lunarNodes.northNode.sign}</p>
                    <p className="flex items-center gap-1.5 text-[15px] text-ink"><PlanetGlyph name="South Node" size={15} strokeWidth={1.7} />South node in {a.lunarNodes.southNode.sign}</p>
                    <p className="text-[14px] leading-relaxed text-ink-2">{a.lunarNodes.financialMeaning}</p>
                  </div>
                </div>

                {(conj.recent.length > 0 || conj.upcoming.length > 0) && (
                  <div className="flex flex-col gap-1">
                    <h4 className="text-[16px] font-semibold text-ink">Major conjunctions</h4>
                    <ul className="flex flex-col">
                      {conj.recent.slice(0, 2).map((c, idx) => <ConjunctionRow key={`recent-${idx}`} kind="recent" conj={c} />)}
                      {conj.upcoming.slice(0, 2).map((c, idx) => <ConjunctionRow key={`upcoming-${idx}`} kind="upcoming" conj={c} />)}
                    </ul>
                  </div>
                )}
              </div>
            </Collapse>
          </section>
        );
      })()}

      {/* ── Today's outlook ─────────────────────────────────────────────── */}
      {showDailyOutlook && (
        <section className="flex min-w-0 flex-col gap-4 rounded-[24px] border border-line bg-vellum p-5 md:p-7">
          <h3 className="font-display text-[24px] leading-tight text-ink md:text-[26px]">
            {isPersonal ? 'Your financial outlook today' : `${bot.authenticated ? (bot.signal?.source === 'outlook' ? 'Signal outlook' : 'Your bot’s outlook') : 'Financial outlook today'}, ${title}`}
          </h3>
          {bot.authenticated ? (
            <AssetSignalSummary signal={bot.signal} loading={bot.loading} error={bot.error} />
          ) : scores && forecast ? (
            <div className="flex flex-col gap-3">
              <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
                <RatingDots filled={dayStars(scores)} />
                <span className="text-[14px] tabular-nums text-ink-muted">Net {dayNet(scores.net)} of 100</span>
              </div>
              <p className="text-[19px] font-semibold text-ink">{forecast.title}</p>
              <p className="max-w-[64ch] text-[16px] leading-relaxed text-ink-2">{forecast.body}</p>
            </div>
          ) : (
            <div className="flex flex-col gap-3" aria-hidden="true">
              <Skeleton className="h-3 w-28" />
              <Skeleton className="h-5 w-44" />
              <Skeleton className="h-3.5 w-full max-w-[520px]" />
            </div>
          )}
        </section>
      )}

      {explain && (
        <AstroExplainModal
          title={explain.title}
          subtitle={explain.subtitle}
          strength={'strength' in explain ? explain.strength : undefined}
          sections={explain.sections}
          onClose={() => setExplain(null)}
        />
      )}
    </>
  );
}
