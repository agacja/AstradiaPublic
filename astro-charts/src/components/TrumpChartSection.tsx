import { useState, useMemo, useEffect, useRef, type ReactNode } from 'react';
import { NatalChartWheel } from './NatalChartWheel';
import { calculateNatalChart, getCurrentTransits, getTransitsToHouses, TRUMP_CHART } from '../utils/astrology';
import type { TransitData, PlanetPosition, Aspect, NatalChart } from '../utils/astrology';
import { analysisApi } from '../utils/api';
import type { TrumpMarketImpactResponse } from '../utils/api';
import { aspectDetail } from '../utils/astro-explain';
import type { AspectDetail } from '../utils/astro-explain';
import { PlanetGlyph, SignGlyph, ASPECT_SYMBOLS, SIGN_PATHS, planetPath } from './ui/Glyph';
import { AstroExplainModal } from './ui/AstroExplainModal';
import { Button, Card, cn, Label, Mark, NightPanel, Page, PageHeader, ReadMore, Section, Segmented, Skeleton, SkeletonText, StateLabel, type MarkKind, type SegmentOption } from '../redesign/ui';

/** A live aspect to Trump's natal chart, tagged with the transiting planet. */
interface TrumpAspect extends Aspect {
  transitPlanet: string;
  transitSymbol: string;
}

type Tone = 'bullish' | 'bearish' | 'volatile' | 'neutral';

/** Tone → mark (REDESIGN.md): bullish a gold dot, bearish a rose ring, volatile a warning ring. */
const TONE_KIND: Record<Tone, MarkKind> = { bullish: 'up', bearish: 'down', volatile: 'test', neutral: 'rest' };

/** Houses that matter for political / market analysis (also the wheel highlight). */
const KEY_HOUSES = [1, 2, 7, 8, 10, 11];

type ViewMode = 'chart' | 'transits' | 'both';
const VIEW_OPTIONS: SegmentOption<ViewMode>[] = [
  { value: 'both', label: 'Both' },
  { value: 'chart', label: 'Natal chart' },
  { value: 'transits', label: 'Live transits' },
];

export function TrumpChartSection() {
  const [viewMode, setViewMode] = useState<'chart' | 'transits' | 'both'>('both');
  const [transits, setTransits] = useState<TransitData[]>([]);
  const [currentPlanets, setCurrentPlanets] = useState<PlanetPosition[]>([]);
  const [lastUpdate, setLastUpdate] = useState<Date>(new Date());

  const trumpChart = useMemo(() => {
    return calculateNatalChart(TRUMP_CHART.birthDate, TRUMP_CHART.latitude, TRUMP_CHART.longitude);
  }, []);

  useEffect(() => {
    const updateTransits = () => {
      const newTransits = getTransitsToHouses(
        trumpChart,
        KEY_HOUSES, // Include more houses for political analysis
        TRUMP_CHART.currentLatitude,
        TRUMP_CHART.currentLongitude
      );
      const positions = getCurrentTransits();
      setTransits(newTransits);
      setCurrentPlanets(positions);
      setLastUpdate(new Date());
    };

    updateTransits();
    const interval = setInterval(updateTransits, 60000);
    return () => clearInterval(interval);
  }, [trumpChart]);

  // Analyze aspects for decision-making predictions (tightest orb first)
  const significantAspects = useMemo<TrumpAspect[]>(
    () =>
      transits
        .flatMap((t) => t.aspectsToNatal.map((aspect) => ({ ...aspect, transitPlanet: t.planet, transitSymbol: t.symbol })))
        .sort((a, b) => a.orb - b.orb),
    [transits]
  );

  const both = viewMode === 'both';

  // Beside the transits, the wheel stays in view while the longer column scrolls.
  const wheel = (
    <div className="min-w-0">
      <div className={cn('flex flex-col gap-4', both && 'lg:sticky lg:top-[88px]')}>
        <NatalChartWheel
          chart={trumpChart}
          subject="Trump"
          title="Donald Trump’s natal chart"
          centerLabel="DJT"
          centerSub="Jun 14, 1946"
          highlightHouses={KEY_HOUSES}
          showMoneyHouses={false}
          headExtra={<p className="text-[14px] font-semibold text-violet-ink">Key houses 1, 2, 7, 8, 10 and 11</p>}
        />
        <p className="px-1 text-[16px] leading-relaxed text-ink-2">
          A full-moon eclipse birth: Sun in Gemini opposite Moon in Sagittarius, Mars rising on a Leo Ascendant.
        </p>
      </div>
    </div>
  );

  const tracker = (
    <TrumpTransitTracker
      transits={transits}
      currentPlanets={currentPlanets}
      lastUpdate={lastUpdate}
      significantAspects={significantAspects}
    />
  );

  return (
    <Page>
      <PageHeader
        title="Donald Trump’s chart"
        lead={`47th President of the United States, born June 14, 1946 at 10:54 AM EDT in ${TRUMP_CHART.location}. His transits are read for ${TRUMP_CHART.currentLocation.replace(/\.$/, '')}.`}
        aside={<BigFour chart={trumpChart} />}
      />

      {/* Market impact analysis: today's read, on the night sky */}
      <MarketImpactAnalysis transits={transits} aspects={significantAspects} natal={trumpChart} sky={currentPlanets} />

      <Section
        title="His chart and today’s transits"
        actions={<Segmented options={VIEW_OPTIONS} value={viewMode} onChange={setViewMode} label="View" />}
      >
        {both ? (
          <div className="grid gap-5 lg:grid-cols-2">
            {wheel}
            {tracker}
          </div>
        ) : viewMode === 'chart' ? (
          wheel
        ) : (
          tracker
        )}
      </Section>

      {/* Trump-specific interpretations */}
      <TrumpNatalInterpretation />
    </Page>
  );
}

/** Sun, Moon, Rising and Midheaven, with the app's own sign glyphs. */
function BigFour({ chart }: { chart: NatalChart }) {
  const items: Array<[string, string]> = [
    ['Sun', chart.sun.sign],
    ['Moon', chart.moon.sign],
    ['Rising', chart.houses[0].sign],
    ['Midheaven (career)', chart.houses[9].sign],
  ];
  return (
    <dl className="grid w-full grid-cols-2 gap-x-8 gap-y-5 rounded-[24px] border border-line bg-vellum p-5 sm:grid-cols-4 md:w-auto md:p-6 lg:grid-cols-2">
      {items.map(([label, sign]) => (
        <div key={label} className="flex min-w-0 flex-col gap-1.5">
          <dt className="text-[14px] font-semibold text-ink-muted">{label}</dt>
          <dd className="flex items-center gap-2 text-violet-ink">
            <SignGlyph sign={sign} size={18} strokeWidth={1.7} />
            <span className="font-display text-[23px] leading-none text-ink">{sign}</span>
          </dd>
        </div>
      ))}
    </dl>
  );
}

/** Bullish / bearish / volatile read of one live aspect: the market marker the
 *  Trump dictionary's own text carries. How an aspect without a marker is read
 *  is WITHHELD FROM THE PUBLIC SOURCE: it shows as neutral here. */
function aspectTone(_type: string, meaning: string): Tone {
  const m = meaning.toUpperCase();
  if (m.includes('BULLISH')) return 'bullish';
  if (m.includes('BEARISH')) return 'bearish';
  if (m.includes('VOLATILE')) return 'volatile';
  return 'neutral';
}

interface TrumpTransitTrackerProps {
  transits: TransitData[];
  currentPlanets: PlanetPosition[];
  lastUpdate: Date;
  significantAspects: TrumpAspect[];
}

// Key houses for Trump analysis
const KEY_HOUSE_INFO: Record<number, { name: string; meaning: string }> = {
  1: { name: 'Self and image', meaning: 'public persona, impulsive actions, ego-driven decisions' },
  2: { name: 'Finances', meaning: 'personal wealth, financial decisions, material values' },
  7: { name: 'Partnerships', meaning: 'alliances, negotiations, diplomatic relations, open enemies' },
  8: { name: 'Power', meaning: 'shared resources, power plays, debt, inheritance, taxes' },
  10: { name: 'Career and public life', meaning: 'presidential authority, public standing, career moves' },
  11: { name: 'Goals and allies', meaning: 'political allies, hopes, Congress, group associations' },
};

const TONE_WORD: Record<Tone, string> = { bullish: 'Bullish', bearish: 'Bearish', volatile: 'Volatile', neutral: 'Neutral' };

function TrumpTransitTracker({ transits, currentPlanets, lastUpdate, significantAspects }: TrumpTransitTrackerProps) {
  // Click-to-explain modal for the live transit aspects
  const [explain, setExplain] = useState<{ detail: AspectDetail; lead: string } | null>(null);

  const hardCount = significantAspects.filter((a) => a.type === 'Square' || a.type === 'Opposition').length;
  const softCount = significantAspects.filter((a) => a.type === 'Trine' || a.type === 'Sextile').length;
  const conjCount = significantAspects.filter((a) => a.type === 'Conjunction').length;

  // TransitData carries no retrograde flag — read it off the live positions.
  const isRetrograde = (planet: string) => currentPlanets.find((p) => p.name === planet)?.retrograde ?? false;

  const aspectRow = (aspect: TrumpAspect, index: number) => {
    const natalPoint = aspect.planet2.replace('Natal ', '');
    const meaning = getDetailedTrumpAspectInterpretation(aspect.type, aspect.transitPlanet, aspect.planet2);
    const tone = aspectTone(aspect.type, meaning);
    const open = () =>
      setExplain({
        detail: aspectDetail(aspect.transitPlanet, aspect.type, natalPoint, aspect.orb, 'Trump', false),
        lead: meaning,
      });
    return (
      <li
        key={`${aspect.transitPlanet}-${aspect.type}-${natalPoint}-${index}`}
        className="flex cursor-pointer flex-col gap-1.5 rounded-[16px] px-3 py-3 transition-colors duration-200 hover:bg-mist"
        onClick={open}
      >
        <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
          <span className="inline-flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[16px] font-semibold text-ink">
            <PlanetGlyph name={aspect.transitPlanet} size={17} strokeWidth={1.7} />
            {aspect.transitPlanet}
            <span aria-hidden="true" className="px-0.5 text-violet-ink">{ASPECT_SYMBOLS[aspect.type] ?? aspect.symbol}</span>
            <span className="sr-only">{aspect.type}</span>
            <PlanetGlyph name={natalPoint} size={17} strokeWidth={1.7} />
            {natalPoint}
            <span className="pl-1 text-[14px] font-normal tabular-nums text-ink-muted">{aspect.orb.toFixed(1)}°</span>
          </span>
          <Button
            variant="text"
            size="sm"
            iconEnd="chevronRight"
            onClick={(e) => {
              e.stopPropagation();
              open();
            }}
          >
            Details
          </Button>
        </div>
        <StateLabel kind={TONE_KIND[tone]} className="text-[14px]">{TONE_WORD[tone]}</StateLabel>
        <p className="text-[15px] leading-relaxed text-ink-2">{meaning}</p>
      </li>
    );
  };

  return (
    <Card className="@container flex min-w-0 flex-col gap-9">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h3 className="font-display text-[26px] leading-tight text-ink">Live transits</h3>
        <p className="text-[14px] tabular-nums text-ink-muted">Updated {lastUpdate.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</p>
      </div>

      {/* Current planetary positions */}
      {currentPlanets.length > 0 && (
        <div className="flex flex-col gap-3">
          <Label>Current sky</Label>
          <ul className="grid grid-cols-1 gap-x-10 gap-y-2.5 @2xl:grid-cols-2">
            {currentPlanets.map((planet) => (
              <li key={planet.name} className="flex items-center gap-2.5 whitespace-nowrap text-[15px]" title={`${planet.name} ${planet.sign} ${planet.degree}°${planet.minute}'`}>
                <PlanetGlyph name={planet.name} size={17} strokeWidth={1.7} className="text-ink" />
                <span className="font-semibold text-ink">{planet.name}</span>
                <span className="ml-auto inline-flex items-center gap-2">
                  <SignGlyph sign={planet.sign} size={14} strokeWidth={1.7} className="text-violet-ink" />
                  <span className="tabular-nums text-ink-2">{planet.sign} {planet.degree}°</span>
                  <span className={cn('w-5 text-[13px] font-bold text-violet-ink', !planet.retrograde && 'invisible')} title={planet.retrograde ? 'Retrograde' : undefined}>Rx</span>
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}

      {/* Key house transits */}
      <div className="flex flex-col gap-3">
        <Label>Through his key houses</Label>
        <ul className="flex flex-col gap-5">
          {KEY_HOUSES.map((houseNum) => {
            const houseInfo = KEY_HOUSE_INFO[houseNum];
            const planetsInHouse = transits.filter((t) => t.houseTransit === houseNum);
            return (
              <li key={houseNum} className="grid grid-cols-[40px_minmax(0,1fr)] gap-x-3">
                <span className={cn('font-display text-[30px] leading-none lining-nums', planetsInHouse.length > 0 ? 'text-violet-ink' : 'text-[#a79fcb]')}>{houseNum}</span>
                <div className="flex min-w-0 flex-col gap-1.5">
                  <p className="text-[16px] leading-snug">
                    <span className="font-semibold text-ink">{houseInfo.name}</span>
                    <span className="text-ink-muted">: {houseInfo.meaning}</span>
                  </p>
                  {planetsInHouse.length > 0 ? (
                    planetsInHouse.map((transit) => (
                      <div key={transit.planet} className="flex flex-col gap-1 rounded-[14px] bg-violet-wash px-3.5 py-3">
                        <p className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[15px]">
                          <PlanetGlyph name={transit.planet} size={16} strokeWidth={1.7} className="text-ink" />
                          <span className="font-semibold text-ink">{transit.planet}</span>
                          <span className="tabular-nums text-ink-2">in {transit.currentSign} at {transit.currentDegree}°</span>
                          {isRetrograde(transit.planet) && <span className="text-[13px] font-bold text-violet-ink" title="Retrograde">Rx</span>}
                        </p>
                        <p className="text-[15px] leading-relaxed text-ink-2">{getTrumpTransitInterpretation(transit.planet, houseNum)}</p>
                      </div>
                    ))
                  ) : (
                    <p className="text-[14px] text-ink-muted">No planets passing through now</p>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      </div>

      {/* Active aspects */}
      {significantAspects.length > 0 && (
        <div className="flex flex-col gap-3">
          <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2">
            <Label>Active aspects</Label>
            <p className="flex flex-wrap gap-x-4 gap-y-1 text-[14px] text-ink-2">
              <span className="inline-flex items-center gap-1.5"><Mark kind="down" />{hardCount} challenging</span>
              <span className="inline-flex items-center gap-1.5"><Mark kind="up" />{softCount} harmonious</span>
              <span className="inline-flex items-center gap-1.5"><Mark kind="live" />{conjCount} {conjCount === 1 ? 'conjunction' : 'conjunctions'}</span>
            </p>
          </div>
          <ul className="-mx-3 flex flex-col">{significantAspects.slice(0, 5).map(aspectRow)}</ul>
          {significantAspects.length > 5 && (
            <ReadMore label={`Show all ${significantAspects.length} aspects`} lessLabel="Show fewer">
              <ul className="-mx-3 flex flex-col">{significantAspects.slice(5).map((a, i) => aspectRow(a, i + 5))}</ul>
            </ReadMore>
          )}
        </div>
      )}

      {/* Click-to-explain sheet (portaled by the component) */}
      {explain && (
        <AstroExplainModal
          title={explain.detail.title}
          subtitle={explain.detail.subtitle}
          strength={explain.detail.strength}
          lead={explain.lead}
          sections={explain.detail.sections}
          onClose={() => setExplain(null)}
        />
      )}
    </Card>
  );
}

function getTrumpTransitInterpretation(planet: string, house: number): string {
  const interpretations: Record<string, Record<number, string>> = {
    Sun: {
      1: 'Spotlight on Trump himself. Ego-driven announcements likely. Watch for bold personal statements.',
      2: 'Focus on personal finances, business deals. May announce financial policies or business moves.',
      7: 'Partnership dynamics in focus. Diplomatic meetings or confrontations with opponents.',
      8: 'Power struggles, tax matters, or financial investigations may surface.',
      10: 'Peak visibility. Major policy announcements, executive orders, or public appearances.',
      11: 'Focus on allies, political goals. Congressional dealings or party politics.',
    },
    Moon: {
      1: 'Emotional, reactive period. Impulsive tweets or statements likely.',
      2: 'Emotional attachment to money matters. Reactive to economic news.',
      7: 'Moody in negotiations. Emotional responses to critics or opponents.',
      8: 'Intense emotions around power dynamics. Hidden matters may surface.',
      10: 'Public emotional displays. Reputation affected by emotional reactions.',
      11: 'Seeking emotional support from allies. Group dynamics shifting.',
    },
    Mercury: {
      1: 'Active communication period. Many statements, tweets, interviews.',
      2: 'Business communications, financial discussions, deal negotiations.',
      7: 'Diplomatic communications, negotiations with foreign leaders or opponents.',
      8: 'Discussions about debt, taxes, investigations. Strategic communications.',
      10: 'Official announcements, policy statements, press conferences.',
      11: 'Communications with Congress, political allies. Legislative discussions.',
    },
    Venus: {
      1: 'Charming public persona. Seeking approval and popularity.',
      2: 'Attracted to luxury, spending. Favorable for business partnerships.',
      7: 'Diplomatic harmony possible. Seeking peaceful resolutions.',
      8: 'Financial benefits through others. Potential windfalls or settlements.',
      10: 'Popularity boost. Favorable public perception period.',
      11: 'Support from allies. Social gatherings with political friends.',
    },
    Mars: {
      1: 'Aggressive, combative energy. Expect confrontational statements.',
      2: 'Aggressive pursuit of wealth. Competitive business moves.',
      7: 'Conflicts with opponents, foreign powers. Legal battles may escalate.',
      8: 'Power struggles intensify. Aggressive financial maneuvers.',
      10: 'Bold executive actions. Assertive leadership moves. Controversy likely.',
      11: 'Conflicts with allies or Congress. Fighting for goals.',
    },
    Jupiter: {
      1: 'Expansive, optimistic mood. Grand announcements and promises.',
      2: 'Financial expansion, big spending, generous policies.',
      7: 'Favorable diplomatic relations. Expansion through partnerships.',
      8: 'Large financial transformations. Expansion of power base.',
      10: 'Career expansion, increased influence. Favorable for major initiatives.',
      11: 'Support from allies grows. Ambitious political goals.',
    },
    Saturn: {
      1: 'Serious, disciplined period. Health or age concerns may surface.',
      2: 'Financial restrictions, budget concerns. Conservative spending.',
      7: 'Challenges in partnerships. Serious diplomatic negotiations.',
      8: 'Heavy responsibilities around shared resources. Debt or tax issues.',
      10: 'Career pressures, responsibilities weigh heavy. Public scrutiny.',
      11: 'Challenges with allies or Congress. Political setbacks possible.',
    },
    Uranus: {
      1: 'Unpredictable behavior. Sudden announcements that shock.',
      2: 'Sudden financial changes. Disruptive economic policies.',
      7: 'Unexpected partnership developments. Sudden breaks or alliances.',
      8: 'Sudden power shifts. Unexpected financial revelations.',
      10: 'Sudden career changes. Unexpected policy reversals.',
      11: 'Surprising political developments. Allies may shock.',
    },
    Neptune: {
      1: 'Confusion about self-image. Deception or idealism in public persona.',
      2: 'Financial illusions or deception. Unclear about true wealth.',
      7: 'Confusing partnerships. Deception in diplomatic relations.',
      8: 'Hidden financial matters. Potential scandals or unclear power dynamics.',
      10: 'Public image may be distorted. Rumors and confusion about career.',
      11: 'Idealistic political goals. Confusion with allies.',
    },
    Pluto: {
      1: 'Deep personal transformation. Power-focused self-presentation.',
      2: 'Powerful financial transformations. Obsessive about wealth.',
      7: 'Power struggles with opponents. Transformative partnerships.',
      8: 'Intense power dynamics. Major financial transformations.',
      10: 'Profound career transformations. Power at its peak or tested.',
      11: 'Transforming political alliances. Power shifts in groups.',
    },
  };

  return interpretations[planet]?.[house] || 'Transit influence active.';
}

// Detailed interpretations for each specific planet-to-planet aspect
function getDetailedTrumpAspectInterpretation(type: string, transitPlanet: string, natalPoint: string): string {
  const natalName = natalPoint.replace('Natal ', '');

  // Specific interpretations for key natal points
  const natalInterpretations: Record<string, Record<string, Record<string, string>>> = {
    Sun: {
      // Transits to Trump's natal Sun (Gemini - communication, ego, core identity)
      Conjunction: {
        Sun: 'Solar return energy - ego at peak, major announcements, spotlight on leadership.',
        Moon: 'Emotional alignment with identity - instinctive decisions about self-presentation.',
        Mercury: 'Mind aligned with ego - sharp communications, self-promotional statements.',
        Venus: 'Charm activated - seeking approval, favorable deals, vanity purchases.',
        Mars: 'Aggressive self-assertion - combative statements, bold action, conflict initiation.',
        Jupiter: 'Expansive ego - grandiose promises, overconfidence, big announcements.',
        Saturn: 'Ego tested by reality - serious mood, health concerns, legacy focus.',
        Uranus: 'Revolutionary identity shifts - shocking announcements, unpredictable behavior.',
        Neptune: 'Ego confusion - deception around identity, grandiose illusions.',
        Pluto: 'Power transformation - intense ego changes, domination attempts.',
      },
      Opposition: {
        Sun: 'Identity challenged by others - conflicts with authorities or rivals.',
        Moon: 'Emotional needs conflict with ego - internal tension affects decisions.',
        Mercury: 'Communications oppose his message - contradictions exposed.',
        Venus: 'Values conflict - relationship tensions, financial disagreements.',
        Mars: 'Direct confrontation - enemies attack, legal battles, open conflict.',
        Jupiter: 'Overextension challenged - big promises meet reality.',
        Saturn: 'Authority challenged - restrictions on power, reality checks.',
        Uranus: 'Stability vs. chaos - unexpected opposition, disruptions.',
        Neptune: 'Truth vs. illusion - deceptions exposed, confusion from enemies.',
        Pluto: 'Power struggles peak - intense opposition, transformation forced.',
      },
      Square: {
        Sun: 'Ego friction - internal conflicts manifest as external battles.',
        Moon: 'Emotional decisions clash with goals - reactive behavior.',
        Mercury: 'Miscommunications - statements backfire, contracts problematic.',
        Venus: 'Financial friction - spending vs. saving conflicts.',
        Mars: 'Aggressive obstacles - fights on multiple fronts, impulsive errors.',
        Jupiter: 'Excess creates problems - overreach, legal issues from expansion.',
        Saturn: 'Authority blocked - delays, denials, structural obstacles.',
        Uranus: 'Disruptions to plans - unexpected setbacks, tech issues.',
        Neptune: 'Confusion creates mistakes - poor judgment, deception traps.',
        Pluto: 'Power battles escalate - intense friction, control issues.',
      },
      Trine: {
        Sun: 'Energy flows well - confidence high, initiatives succeed.',
        Moon: 'Emotional support for goals - intuition guides well.',
        Mercury: 'Communications flow easily - deals close, message lands.',
        Venus: 'Charm works - relationships smooth, money flows.',
        Mars: 'Action supported - energy channeled well, wins in conflicts.',
        Jupiter: 'Luck and expansion - favorable outcomes, growth.',
        Saturn: 'Structure supports - discipline pays off, authority respected.',
        Uranus: 'Innovation accepted - changes welcomed, tech benefits.',
        Neptune: 'Vision inspires - creative ideas succeed, image enhanced.',
        Pluto: 'Power flows naturally - influence grows, transformation easy.',
      },
      Sextile: {
        Sun: 'Opportunities for recognition - openings appear.',
        Moon: 'Emotional opportunities - favorable public sentiment.',
        Mercury: 'Communication opportunities - good for announcements.',
        Venus: 'Social/financial opportunities - deals possible.',
        Mars: 'Action opportunities - timing good for initiatives.',
        Jupiter: 'Expansion opportunities - growth paths open.',
        Saturn: 'Structure opportunities - long-term plans favored.',
        Uranus: 'Innovation opportunities - tech and change benefit.',
        Neptune: 'Creative opportunities - vision can manifest.',
        Pluto: 'Power opportunities - influence can grow.',
      },
    },
    Moon: {
      // Transits to Trump's natal Moon (Sagittarius - emotions, public, instincts)
      Square: {
        Sun: 'Ego triggers emotional reactions - impulsive public statements.',
        Moon: 'Emotional volatility peaks - moody, reactive behavior.',
        Mercury: 'Communications hit emotional nerves - defensive responses.',
        Venus: 'Values conflicts create emotional upset - spending sprees possible.',
        Mars: 'Anger flares - aggressive emotional reactions, conflicts.',
        Jupiter: 'Emotional overreaction - grandiose when triggered.',
        Saturn: 'Emotional restriction - frustration builds, pessimism.',
        Uranus: 'Emotional instability - erratic behavior, sudden outbursts.',
        Neptune: 'Emotional confusion - poor judgment, susceptible to flattery.',
        Pluto: 'Emotional intensity peaks - obsessive reactions, power plays.',
      },
      Opposition: {
        Sun: 'Others trigger emotional responses - public conflicts.',
        Moon: 'Full moon energy - emotions peak, revelations.',
        Mercury: 'Words trigger emotions - communications clash.',
        Venus: 'Relationship tensions - emotional about finances.',
        Mars: 'Confrontational emotions - anger at opponents.',
        Jupiter: 'Emotional excess - overconfidence leads to mistakes.',
        Saturn: 'Emotional burdens - responsibilities weigh heavy.',
        Uranus: 'Emotional surprises - unexpected reactions.',
        Neptune: 'Emotional deception - unclear about feelings.',
        Pluto: 'Emotional power struggles - intensity peaks.',
      },
      Trine: {
        Sun: 'Emotions support goals - confident, optimistic mood.',
        Moon: 'Emotional flow - intuition strong, public responds well.',
        Mercury: 'Emotional intelligence active - messages resonate.',
        Venus: 'Emotional harmony - relationships smooth.',
        Mars: 'Emotional energy channeled well - assertive not aggressive.',
        Jupiter: 'Emotional optimism - generous mood, expansion feels right.',
        Saturn: 'Emotional stability - mature reactions, discipline.',
        Uranus: 'Emotional adaptability - changes welcomed.',
        Neptune: 'Emotional inspiration - vision and intuition align.',
        Pluto: 'Emotional power flows - influence through feelings.',
      },
      Conjunction: {
        Sun: 'New emotional cycle - fresh starts, identity renewal.',
        Moon: 'Lunar return - emotional reset, instincts heightened.',
        Mercury: 'Mind and emotions merge - instinctive communications.',
        Venus: 'Emotional attraction - seeking comfort, spending.',
        Mars: 'Emotional aggression - reactive, combative.',
        Jupiter: 'Emotional expansion - optimistic, generous.',
        Saturn: 'Emotional seriousness - heavy mood, responsibility.',
        Uranus: 'Emotional awakening - sudden insights, erratic.',
        Neptune: 'Emotional confusion - unclear feelings, idealistic.',
        Pluto: 'Emotional transformation - intense, obsessive.',
      },
      Sextile: {
        Sun: 'Emotional opportunities align with goals.',
        Moon: 'Emotional openings - favorable timing.',
        Mercury: 'Communication opportunities resonate emotionally.',
        Venus: 'Social opportunities feel right.',
        Mars: 'Action opportunities match instincts.',
        Jupiter: 'Growth opportunities feel emotionally right.',
        Saturn: 'Structure opportunities support stability.',
        Uranus: 'Change opportunities feel liberating.',
        Neptune: 'Creative opportunities inspire.',
        Pluto: 'Power opportunities feel transformative.',
      },
    },
    Mercury: {
      // Transits to Trump's natal Mercury (Cancer - protective communication)
      Square: {
        Sun: 'Communications conflict with authority figures.',
        Moon: 'Emotional interference with clear thinking.',
        Mercury: 'Miscommunications peak - contracts risky.',
        Venus: 'Financial communications problematic.',
        Mars: 'Aggressive words cause problems - verbal conflicts.',
        Jupiter: 'Overstatements cause issues - exaggeration backfires.',
        Saturn: 'Communications blocked - bad news, delays.',
        Uranus: 'Tech problems - unexpected communication issues.',
        Neptune: 'Confusion in communications - misunderstandings.',
        Pluto: 'Power plays in communications - manipulation exposed.',
      },
      Trine: {
        Sun: 'Communications support goals.',
        Moon: 'Intuitive communications resonate.',
        Mercury: 'Mental clarity - good for deals, announcements.',
        Venus: 'Charming communications - persuasive.',
        Mars: 'Assertive communications work.',
        Jupiter: 'Expansive communications - big ideas land.',
        Saturn: 'Serious communications respected.',
        Uranus: 'Innovative communications accepted.',
        Neptune: 'Inspirational communications - vision shared.',
        Pluto: 'Powerful communications - influence through words.',
      },
      Opposition: {
        Sun: 'Others contradict his message.',
        Moon: 'Public sentiment opposes communications.',
        Mercury: 'Direct communication conflicts - debates.',
        Venus: 'Value disagreements surface.',
        Mars: 'Verbal attacks from opponents.',
        Jupiter: 'Big promises challenged.',
        Saturn: 'Reality contradicts statements.',
        Uranus: 'Unexpected contradictions.',
        Neptune: 'Truth vs. illusion in communications.',
        Pluto: 'Power struggles through words.',
      },
      Conjunction: {
        Sun: 'Identity expressed through words.',
        Moon: 'Emotional communications.',
        Mercury: 'Mercury return - mental refresh.',
        Venus: 'Charming, persuasive communications.',
        Mars: 'Aggressive, direct communications.',
        Jupiter: 'Grand announcements, big promises.',
        Saturn: 'Serious, weighty communications.',
        Uranus: 'Shocking, unexpected announcements.',
        Neptune: 'Confusing or inspired communications.',
        Pluto: 'Powerful, transformative statements.',
      },
      Sextile: {
        Sun: 'Communication opportunities with authorities.',
        Moon: 'Emotionally receptive audiences.',
        Mercury: 'Mental opportunities - good timing for deals.',
        Venus: 'Diplomatic opportunities.',
        Mars: 'Action communications effective.',
        Jupiter: 'Growth through communications.',
        Saturn: 'Serious discussions productive.',
        Uranus: 'Tech/innovation communications open.',
        Neptune: 'Creative communications possible.',
        Pluto: 'Influential communications possible.',
      },
    },
    Venus: {
      // Transits to Trump's natal Venus (Cancer - values, money, relationships)
      Square: {
        Sun: 'Values conflict with goals.',
        Moon: 'Emotional spending, relationship issues.',
        Mercury: 'Financial communications problematic.',
        Venus: 'Value conflicts - relationship tension.',
        Mars: 'Aggressive about money - conflicts over values.',
        Jupiter: 'Overspending, excess in pleasures.',
        Saturn: 'Financial restrictions, relationship coldness.',
        Uranus: 'Sudden financial changes, relationship surprises.',
        Neptune: 'Financial confusion, relationship deception.',
        Pluto: 'Power struggles over money/relationships.',
      },
      Opposition: {
        Sun: 'Others challenge his values.',
        Moon: 'Emotional vs. material needs clash.',
        Mercury: 'Value disagreements in communications.',
        Venus: 'Relationship oppositions, financial tensions.',
        Mars: 'Direct conflict over money or relationships - MARKET BEARISH.',
        Jupiter: 'Excess vs. reality in finances.',
        Saturn: 'Financial reality checks, relationship tests.',
        Uranus: 'Unexpected financial/relationship challenges.',
        Neptune: 'Values vs. illusions clash.',
        Pluto: 'Power struggles over resources.',
      },
      Trine: {
        Sun: 'Values align with goals - easy prosperity.',
        Moon: 'Emotional harmony with values.',
        Mercury: 'Smooth financial communications.',
        Venus: 'Relationship and financial harmony.',
        Mars: 'Energy supports financial goals.',
        Jupiter: 'Financial expansion flows - MARKET BULLISH.',
        Saturn: 'Structured financial growth.',
        Uranus: 'Innovation supports finances.',
        Neptune: 'Creative financial inspiration.',
        Pluto: 'Powerful financial transformation.',
      },
      Conjunction: {
        Sun: 'Identity merged with values - ego spending.',
        Moon: 'Emotional connection to money.',
        Mercury: 'Financial discussions, contracts.',
        Venus: 'Venus return - values reset.',
        Mars: 'Aggressive pursuit of money/pleasure.',
        Jupiter: 'Financial expansion, generosity.',
        Saturn: 'Serious financial commitments.',
        Uranus: 'Sudden financial changes.',
        Neptune: 'Financial dreams or illusions.',
        Pluto: 'Financial transformation.',
      },
      Sextile: {
        Sun: 'Opportunities align with values.',
        Moon: 'Emotional openings for harmony.',
        Mercury: 'Communication opportunities in finance.',
        Venus: 'Relationship/financial opportunities.',
        Mars: 'Action opportunities in finances.',
        Jupiter: 'Growth opportunities in money.',
        Saturn: 'Structural financial opportunities.',
        Uranus: 'Innovative financial opportunities.',
        Neptune: 'Creative financial opportunities.',
        Pluto: 'Power/transformation financial opportunities.',
      },
    },
    Mars: {
      // Transits to Trump's natal Mars (Leo - action, aggression, energy)
      Square: {
        Sun: 'Ego triggers aggressive action - conflicts.',
        Moon: 'Emotional aggression - impulsive reactions.',
        Mercury: 'Aggressive communications - verbal attacks.',
        Venus: 'Aggressive pursuit of desires - conflicts over values.',
        Mars: 'Peak aggression - accidents, conflicts, wars - VERY BEARISH.',
        Jupiter: 'Overaggressive expansion - legal issues.',
        Saturn: 'Blocked action - frustration, obstacles.',
        Uranus: 'Sudden aggressive actions - unpredictable - VOLATILE.',
        Neptune: 'Misdirected aggression - confusion in action.',
        Pluto: 'Power struggles intensify - destructive potential.',
      },
      Opposition: {
        Sun: 'Others provoke aggressive response.',
        Moon: 'Emotional provocations trigger action.',
        Mercury: 'Verbal provocations - war of words.',
        Venus: 'Values conflict trigger aggression.',
        Mars: 'Direct confrontation - open conflict.',
        Jupiter: 'Excessive action challenged.',
        Saturn: 'Authority blocks action.',
        Uranus: 'Unexpected provocations.',
        Neptune: 'Hidden enemies provoke.',
        Pluto: 'Power confrontation.',
      },
      Trine: {
        Sun: 'Action supports goals.',
        Moon: 'Emotional energy channels well.',
        Mercury: 'Assertive communications work.',
        Venus: 'Action attracts resources.',
        Mars: 'Energy flows well - accomplishment.',
        Jupiter: 'Expansive action succeeds.',
        Saturn: 'Disciplined action pays off.',
        Uranus: 'Innovative action works.',
        Neptune: 'Inspired action.',
        Pluto: 'Powerful action succeeds.',
      },
      Conjunction: {
        Sun: 'Identity through action.',
        Moon: 'Emotional action.',
        Mercury: 'Aggressive communications.',
        Venus: 'Passionate pursuit.',
        Mars: 'Mars return - energy cycle resets.',
        Jupiter: 'Expansive action.',
        Saturn: 'Serious, determined action.',
        Uranus: 'Revolutionary action.',
        Neptune: 'Inspired but unclear action.',
        Pluto: 'Powerful, transformative action.',
      },
      Sextile: {
        Sun: 'Action opportunities support goals.',
        Moon: 'Emotional energy opportunities.',
        Mercury: 'Communication action opportunities.',
        Venus: 'Financial action opportunities.',
        Mars: 'Energy channeling opportunities.',
        Jupiter: 'Expansion action opportunities.',
        Saturn: 'Structured action opportunities.',
        Uranus: 'Innovation action opportunities.',
        Neptune: 'Creative action opportunities.',
        Pluto: 'Power action opportunities.',
      },
    },
    Jupiter: {
      // Transits to Trump's natal Jupiter (Libra - expansion, luck, partnerships)
      Square: {
        Sun: 'Ego overexpansion creates problems.',
        Moon: 'Emotional excess, overreaction.',
        Mercury: 'Exaggerated communications backfire.',
        Venus: 'Financial excess, overspending.',
        Mars: 'Aggressive expansion creates conflicts.',
        Jupiter: 'Jupiter square Jupiter - MAJOR OVERREACH, legal issues.',
        Saturn: 'Expansion vs. restriction conflict.',
        Uranus: 'Chaotic expansion, unpredictable growth.',
        Neptune: 'Illusory expansion, unrealistic optimism.',
        Pluto: 'Power expansion conflicts.',
      },
      Opposition: {
        Sun: 'Others challenge expansion plans.',
        Moon: 'Emotional opposition to growth.',
        Mercury: 'Communications challenge big plans.',
        Venus: 'Financial expansion opposed.',
        Mars: 'Aggressive opposition to expansion.',
        Jupiter: 'Full expansion cycle - overextension vs. reality.',
        Saturn: 'Reality opposes expansion.',
        Uranus: 'Unexpected opposition to growth.',
        Neptune: 'Illusions oppose real growth.',
        Pluto: 'Power opposes expansion.',
      },
      Trine: {
        Sun: 'Lucky breaks, expansion flows.',
        Moon: 'Emotional support for growth.',
        Mercury: 'Communications support expansion.',
        Venus: 'Financial luck, partnerships expand.',
        Mars: 'Energy supports expansion.',
        Jupiter: 'Peak luck cycle - expansion easy.',
        Saturn: 'Structured growth succeeds.',
        Uranus: 'Innovation expansion flows.',
        Neptune: 'Visionary expansion works.',
        Pluto: 'Powerful expansion.',
      },
      Conjunction: {
        Sun: 'Identity expands.',
        Moon: 'Emotional expansion.',
        Mercury: 'Expansive communications.',
        Venus: 'Financial expansion, generosity.',
        Mars: 'Expansive action.',
        Jupiter: 'Jupiter return - major expansion cycle begins.',
        Saturn: 'Serious expansion commitments.',
        Uranus: 'Revolutionary expansion.',
        Neptune: 'Inspired expansion.',
        Pluto: 'Powerful expansion begins.',
      },
      Sextile: {
        Sun: 'Lucky opportunities.',
        Moon: 'Emotional growth opportunities.',
        Mercury: 'Communication expansion opportunities.',
        Venus: 'Financial growth opportunities.',
        Mars: 'Action expansion opportunities.',
        Jupiter: 'Growth opportunities multiply.',
        Saturn: 'Structured growth opportunities.',
        Uranus: 'Innovation growth opportunities.',
        Neptune: 'Creative growth opportunities.',
        Pluto: 'Power growth opportunities.',
      },
    },
    Saturn: {
      // Transits to Trump's natal Saturn (Cancer - limitations, structure, authority)
      Square: {
        Sun: 'Authority challenged - leadership tested.',
        Moon: 'Emotional restrictions, burdens.',
        Mercury: 'Communications blocked, bad news.',
        Venus: 'Financial restrictions, relationship coldness.',
        Mars: 'Action blocked, frustration - BEARISH.',
        Jupiter: 'Expansion restricted, reality check.',
        Saturn: 'Saturn square Saturn - MAJOR structural crisis.',
        Uranus: 'Stability vs. change crisis.',
        Neptune: 'Confusion about responsibilities.',
        Pluto: 'Power structure tested.',
      },
      Trine: {
        Sun: 'Authority respected, discipline works.',
        Moon: 'Emotional stability, maturity.',
        Mercury: 'Serious communications valued.',
        Venus: 'Stable finances, mature relationships.',
        Mars: 'Disciplined action succeeds.',
        Jupiter: 'Sustainable growth.',
        Saturn: 'Structure strengthens.',
        Uranus: 'Innovation within structure.',
        Neptune: 'Practical idealism.',
        Pluto: 'Stable power.',
      },
      Opposition: {
        Sun: 'Authority directly challenged.',
        Moon: 'Emotional vs. duty conflict.',
        Mercury: 'Reality vs. message clash.',
        Venus: 'Financial reality check.',
        Mars: 'Action vs. restriction.',
        Jupiter: 'Growth vs. limits.',
        Saturn: 'Saturn opposition - full karmic cycle.',
        Uranus: 'Freedom vs. structure.',
        Neptune: 'Ideals vs. reality.',
        Pluto: 'Power vs. authority.',
      },
      Conjunction: {
        Sun: 'Serious identity focus.',
        Moon: 'Emotional responsibility.',
        Mercury: 'Serious communications.',
        Venus: 'Financial commitment.',
        Mars: 'Determined action.',
        Jupiter: 'Serious expansion.',
        Saturn: 'Saturn return - major life restructuring.',
        Uranus: 'Serious change.',
        Neptune: 'Serious vision.',
        Pluto: 'Serious power transformation.',
      },
      Sextile: {
        Sun: 'Structure supports goals.',
        Moon: 'Emotional structure opportunities.',
        Mercury: 'Serious communication opportunities.',
        Venus: 'Financial structure opportunities.',
        Mars: 'Disciplined action opportunities.',
        Jupiter: 'Sustainable growth opportunities.',
        Saturn: 'Structure-building opportunities.',
        Uranus: 'Stable innovation opportunities.',
        Neptune: 'Practical vision opportunities.',
        Pluto: 'Stable power opportunities.',
      },
    },
    Uranus: {
      // Transits to Trump's natal Uranus (Gemini - sudden changes, revolution)
      Square: {
        Sun: 'Ego disruptions, unexpected challenges.',
        Moon: 'Emotional instability, sudden moods.',
        Mercury: 'Communications disrupted, tech issues.',
        Venus: 'Financial shocks, relationship surprises.',
        Mars: 'Sudden conflicts, accidents.',
        Jupiter: 'Chaotic expansion.',
        Saturn: 'Structure vs. change crisis.',
        Uranus: 'Uranus square Uranus - MAJOR life disruption.',
        Neptune: 'Chaotic confusion.',
        Pluto: 'Revolutionary power changes.',
      },
      Trine: {
        Sun: 'Changes support goals.',
        Moon: 'Emotional adaptability.',
        Mercury: 'Innovative communications.',
        Venus: 'Exciting financial opportunities.',
        Mars: 'Revolutionary action works.',
        Jupiter: 'Innovative expansion.',
        Saturn: 'Stable change.',
        Uranus: 'Innovation flows.',
        Neptune: 'Inspired innovation.',
        Pluto: 'Powerful innovation.',
      },
      Opposition: {
        Sun: 'Identity vs. change.',
        Moon: 'Emotional vs. chaos.',
        Mercury: 'Message vs. disruption.',
        Venus: 'Values vs. change.',
        Mars: 'Action vs. disruption.',
        Jupiter: 'Growth vs. chaos.',
        Saturn: 'Structure vs. freedom.',
        Uranus: 'Uranus opposition - midlife breakthrough/breakdown.',
        Neptune: 'Vision vs. chaos.',
        Pluto: 'Power vs. revolution.',
      },
      Conjunction: {
        Sun: 'Identity awakening.',
        Moon: 'Emotional awakening.',
        Mercury: 'Mental awakening.',
        Venus: 'Value revolution.',
        Mars: 'Action revolution.',
        Jupiter: 'Growth revolution.',
        Saturn: 'Structure revolution.',
        Uranus: 'Uranus return - revolutionary cycle.',
        Neptune: 'Vision revolution.',
        Pluto: 'Power revolution.',
      },
      Sextile: {
        Sun: 'Change opportunities.',
        Moon: 'Emotional change opportunities.',
        Mercury: 'Innovation opportunities.',
        Venus: 'Exciting value opportunities.',
        Mars: 'Revolutionary action opportunities.',
        Jupiter: 'Growth change opportunities.',
        Saturn: 'Structured change opportunities.',
        Uranus: 'Innovation opportunities multiply.',
        Neptune: 'Inspired change opportunities.',
        Pluto: 'Power change opportunities.',
      },
    },
    Neptune: {
      // Transits to Trump's natal Neptune (Libra - illusions, ideals, confusion)
      Square: {
        Sun: 'Ego confusion, deception.',
        Moon: 'Emotional confusion, escapism.',
        Mercury: 'Communication confusion, lies.',
        Venus: 'Financial deception, relationship illusions.',
        Mars: 'Misdirected action, confusion.',
        Jupiter: 'Illusory expansion.',
        Saturn: 'Confusion about structure.',
        Uranus: 'Chaotic illusions.',
        Neptune: 'Neptune square Neptune - identity crisis, deception peak.',
        Pluto: 'Power illusions.',
      },
      Trine: {
        Sun: 'Vision supports goals.',
        Moon: 'Emotional inspiration.',
        Mercury: 'Inspired communications.',
        Venus: 'Artistic/spiritual finances.',
        Mars: 'Inspired action.',
        Jupiter: 'Visionary expansion.',
        Saturn: 'Practical idealism.',
        Uranus: 'Inspired innovation.',
        Neptune: 'Vision flows clearly.',
        Pluto: 'Powerful inspiration.',
      },
      Opposition: {
        Sun: 'Identity vs. illusion.',
        Moon: 'Emotions vs. escapism.',
        Mercury: 'Truth vs. confusion.',
        Venus: 'Values vs. illusions.',
        Mars: 'Action vs. confusion.',
        Jupiter: 'Reality vs. fantasy.',
        Saturn: 'Structure vs. dissolution.',
        Uranus: 'Innovation vs. confusion.',
        Neptune: 'Neptune opposition - spiritual/identity crisis.',
        Pluto: 'Power vs. dissolution.',
      },
      Conjunction: {
        Sun: 'Identity inspiration/confusion.',
        Moon: 'Emotional inspiration/confusion.',
        Mercury: 'Mental inspiration/confusion.',
        Venus: 'Artistic/deceptive values.',
        Mars: 'Inspired/confused action.',
        Jupiter: 'Expansive vision.',
        Saturn: 'Structure meets spirit.',
        Uranus: 'Revolutionary vision.',
        Neptune: 'Neptune return - spiritual cycle.',
        Pluto: 'Powerful vision.',
      },
      Sextile: {
        Sun: 'Creative/spiritual opportunities.',
        Moon: 'Emotional inspiration opportunities.',
        Mercury: 'Creative communication opportunities.',
        Venus: 'Artistic value opportunities.',
        Mars: 'Inspired action opportunities.',
        Jupiter: 'Visionary growth opportunities.',
        Saturn: 'Practical spirit opportunities.',
        Uranus: 'Inspired innovation opportunities.',
        Neptune: 'Vision opportunities.',
        Pluto: 'Transformative vision opportunities.',
      },
    },
    Pluto: {
      // Transits to Trump's natal Pluto (Leo - power, transformation, control)
      Square: {
        Sun: 'Ego power struggles - intense.',
        Moon: 'Emotional power struggles.',
        Mercury: 'Communication power struggles.',
        Venus: 'Financial/relationship power struggles.',
        Mars: 'Aggressive power struggles - VERY BEARISH.',
        Jupiter: 'Expansion power struggles.',
        Saturn: 'Authority power struggles.',
        Uranus: 'Revolutionary power struggles.',
        Neptune: 'Illusion power struggles.',
        Pluto: 'Pluto square Pluto - MAJOR generational power crisis.',
      },
      Trine: {
        Sun: 'Power supports goals.',
        Moon: 'Emotional power flows.',
        Mercury: 'Powerful communications.',
        Venus: 'Financial power flows.',
        Mars: 'Powerful action succeeds.',
        Jupiter: 'Powerful expansion.',
        Saturn: 'Structured power.',
        Uranus: 'Revolutionary power.',
        Neptune: 'Inspired power.',
        Pluto: 'Power transformation flows.',
      },
      Opposition: {
        Sun: 'Direct power confrontation.',
        Moon: 'Emotional power confrontation.',
        Mercury: 'Communication power confrontation.',
        Venus: 'Value power confrontation.',
        Mars: 'Action power confrontation.',
        Jupiter: 'Expansion power confrontation.',
        Saturn: 'Authority power confrontation.',
        Uranus: 'Revolutionary power confrontation.',
        Neptune: 'Vision power confrontation.',
        Pluto: 'Pluto opposition - major power transformation.',
      },
      Conjunction: {
        Sun: 'Identity power merger.',
        Moon: 'Emotional power merger.',
        Mercury: 'Communication power merger.',
        Venus: 'Value power merger.',
        Mars: 'Action power merger.',
        Jupiter: 'Expansion power merger.',
        Saturn: 'Authority power merger.',
        Uranus: 'Revolutionary power merger.',
        Neptune: 'Vision power merger.',
        Pluto: 'Pluto return (age 248) - n/a.',
      },
      Sextile: {
        Sun: 'Power opportunities.',
        Moon: 'Emotional power opportunities.',
        Mercury: 'Communication power opportunities.',
        Venus: 'Financial power opportunities.',
        Mars: 'Action power opportunities.',
        Jupiter: 'Expansion power opportunities.',
        Saturn: 'Structural power opportunities.',
        Uranus: 'Innovative power opportunities.',
        Neptune: 'Visionary power opportunities.',
        Pluto: 'Transformative opportunities.',
      },
    },
  };

  // Try to find specific interpretation
  const specific = natalInterpretations[natalName]?.[type]?.[transitPlanet];
  if (specific) {
    return specific;
  }

  // Fallback to generic interpretation
  const genericAspects: Record<string, string> = {
    Conjunction: `${transitPlanet} intensifying natal ${natalName} - powerful focus on ${natalName} themes. Watch for significant developments.`,
    Opposition: `${transitPlanet} opposing natal ${natalName} - external forces challenge Trump's ${natalName}. Tension requires resolution.`,
    Square: `${transitPlanet} squaring natal ${natalName} - friction and obstacles in ${natalName} matters. Conflict triggers action.`,
    Trine: `${transitPlanet} supporting natal ${natalName} - easy flow in ${natalName} matters. Favorable conditions.`,
    Sextile: `${transitPlanet} offering opportunities with natal ${natalName} - good for ${natalName}-related initiatives.`,
  };

  return genericAspects[type] || `${transitPlanet} ${type} natal ${natalName} - transit influence active.`;
}

interface InterpBlockProps {
  sub: string;
  lead: string;
  body: string;
  noteLabel: string;
  note: string;
}

/** One reading as a card: the takeaway leads, the placement it comes from follows, then
 *  the note; the longer reading waits behind "Read more". The takeaway and the placement
 *  hold two lines each on wide screens, so the cards of a row line up. */
function InterpBlock({ sub, lead, body, noteLabel, note }: InterpBlockProps) {
  return (
    <Card className="flex h-full flex-col gap-3">
      <div className="flex flex-col gap-1">
        <h4 className="text-[19px] font-semibold leading-snug text-ink lg:min-h-[2.75em]">{lead}</h4>
        <p className="text-[15px] leading-snug text-ink-muted lg:min-h-[2.75em]">{sub}</p>
      </div>
      <p className="text-[16px] leading-relaxed text-ink-2">
        <span className="font-semibold text-ink">{noteLabel}:</span> {note}
      </p>
      <ReadMore className="mt-auto">
        <p className="text-[16px] leading-relaxed text-ink-2">{body}</p>
      </ReadMore>
    </Card>
  );
}

/** A group of readings under one heading; its cards share a row. */
function InterpGroup({ title, sub, cols = 1, className, children }: { title: string; sub: string; cols?: 1 | 2 | 3; className?: string; children: ReactNode }) {
  return (
    <div className={cn('flex min-w-0 flex-col gap-4', className)}>
      <h3 className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <span className="text-[19px] font-semibold leading-tight text-ink">{title}</span>
        <span className="text-[15px] text-ink-muted">{sub}</span>
      </h3>
      <div className={cn("grid flex-1 items-stretch gap-5", cols === 3 ? "lg:grid-cols-3" : cols === 2 ? "lg:grid-cols-2" : "")}>{children}</div>
    </div>
  );
}

function TrumpNatalInterpretation() {
  return (
    <Section title="His chart, read">
      <div className="grid gap-x-5 gap-y-12 lg:grid-cols-3">
        <InterpGroup title="Core character" sub="Sun in Gemini, Moon in Sagittarius" cols={3} className="lg:col-span-3">
          {/* Sun in Gemini */}
          <InterpBlock
            sub="Mental approach (Sun in Gemini)"
            lead="Communication-driven leadership."
            body="Trump's Gemini Sun makes him quick-witted, adaptable, and constantly communicating. He processes information rapidly and can argue multiple positions. This makes him unpredictable in negotiations - he may change positions quickly based on new information or perceived advantage."
            noteLabel="Market impact"
            note="Expect rapid communication that moves markets. Tweets/statements can reverse direction quickly."
          />
          {/* Moon in Sagittarius */}
          <InterpBlock
            sub="Emotional nature (Moon in Sagittarius)"
            lead="Expansive emotional needs."
            body="His Sagittarius Moon craves freedom, optimism, and big visions. He emotionally needs to feel like a winner and thinks in grandiose terms. When emotionally triggered, he may make bold, sweeping statements or decisions."
            noteLabel="Emotional triggers"
            note='Criticism triggers defensive optimism. When feeling "attacked," expect bold counter-moves.'
          />
          {/* Full Moon chart */}
          <InterpBlock
            sub="Inner tension (Sun opposite Moon, a full-moon birth)"
            lead="Internal conflict between head and heart."
            body="Born during a lunar eclipse, Trump has a fundamental tension between his rational Gemini side and emotional Sagittarius needs. This creates dramatic swings between calculation and impulse."
            noteLabel="Decision pattern"
            note="May announce one thing (Gemini logic) then reverse based on emotional reaction (Sagittarius)."
          />
        </InterpGroup>

        <InterpGroup title="The Leo stage" sub="Mars rising" cols={2} className="lg:col-span-2">
          {/* Leo Rising */}
          <InterpBlock
            sub="Public persona (Leo Ascendant)"
            lead="Dramatic, attention-seeking presence."
            body="Leo rising gives him a need to be center stage. He presents himself as a king, leader, and showman. His ego is closely tied to public perception - he needs applause and recognition."
            noteLabel="Market impact"
            note="Will make dramatic announcements for attention. Market-moving statements often timed for maximum visibility."
          />
          {/* Mars in Leo conjunct Ascendant */}
          <InterpBlock
            sub="Action style (Mars in Leo on the Ascendant)"
            lead="Aggressive, theatrical action."
            body="Mars on the Ascendant in Leo makes him combative and dramatic in his actions. He fights for his image and takes things personally. He acts boldly and with confidence, sometimes to the point of recklessness."
            noteLabel="Warning sign"
            note="When threatened, expect aggressive counter-attacks. Tariffs, sanctions, or policy attacks likely."
          />
        </InterpGroup>

        <InterpGroup title="Money and power" sub="The 2nd and the 10th">
          {/* Venus-Saturn conjunction */}
          <InterpBlock
            sub="Values and money (Venus conjunct Saturn in Cancer)"
            lead="Conservative about security, emotional about wealth."
            body="This combination creates deep anxiety about financial security despite external wealth. He values loyalty (Cancer) but has strict standards (Saturn). Money represents emotional security."
            noteLabel="Financial decisions"
            note='Protective of American businesses (Cancer). May impose restrictions to protect "family" (nation).'
          />
        </InterpGroup>
      </div>
    </Section>
  );
}

interface MarketImpactAnalysisProps {
  transits: TransitData[];
  aspects: TrumpAspect[];
  /** His natal chart and the live sky, for the ribbon. */
  natal: NatalChart;
  sky: PlanetPosition[];
}

// The backend decorates its factor lines with emoji; the design has none, so
// strip pictographs (but keep the aspect symbols ☌ ☍ △ □ ⚹, which are not emoji).
const EMOJI_RE = /[\u{1F000}-\u{1FAFF}\u{2600}\u{2694}\u{2705}\u{26A0}\u{26A1}\u{23F3}]|\u{FE0F}|\u{200D}/gu;
const cleanText = (s: string) => s.replace(EMOJI_RE, '').replace(/\s+/g, ' ').trim();
/** The engine shouts some notes in capitals; set them in sentence case. */
const calm = (s: string) => {
  const upper = (s.match(/[A-Z]/g) ?? []).length;
  const lower = (s.match(/[a-z]/g) ?? []).length;
  return upper > 3 && upper > lower ? s.charAt(0) + s.slice(1).toLowerCase() : s;
};

interface ImpactRow {
  tone: Tone;
  title?: string;
  score?: string;
  body: string;
}

/** One backend factor line → a row. Scored aspect lines ("Mars □ Pluto (1.5°) [Score: 45] …")
 *  get the aspect as a title; every other line is body-only. */
function factorRow(tone: Tone, raw: string): ImpactRow {
  const text = cleanText(raw);
  const m = text.match(/^(.+?\(\d+(?:\.\d+)?°\)) \[Score: (\d+)\] ?(.*)$/);
  if (m) return { tone, title: m[1], score: m[2], body: m[3] };
  return { tone, body: text };
}

/** How a transit acts on a natal point, in plain words. */
const ASPECT_VERB: Record<string, string> = {
  Conjunction: 'meets',
  Opposition: 'opposes',
  Square: 'presses on',
  Trine: 'flows to',
  Sextile: 'helps',
};

function MarketImpactAnalysis({ transits, aspects, natal, sky }: MarketImpactAnalysisProps) {
  const [analysis, setAnalysis] = useState<TrumpMarketImpactResponse | null>(null);
  const [loading, setLoading] = useState(true);

  // Fetch market impact analysis from backend
  useEffect(() => {
    const fetchAnalysis = async () => {
      try {
        // The server reads its own chart and sky; it is sent nothing.
        const result = await analysisApi.calculateTrumpMarketImpact();

        if (result.success) {
          setAnalysis(result);
        }
      } catch (err) {
        console.error('Failed to fetch Trump market impact:', err);
      } finally {
        setLoading(false);
      }
    };

    if (transits.length > 0 || aspects.length > 0) {
      fetchAnalysis();
    }
  }, [transits, aspects]);

  const getSentimentTone = (sentiment: number): Tone => {
    if (sentiment > 0) return 'bullish';
    if (sentiment > -20) return 'neutral';
    return 'bearish';
  };

  const getSentimentLabel = (sentiment: number) => {
    if (sentiment > 20) return 'Bullish';
    if (sentiment > 0) return 'Slightly bullish';
    if (sentiment > -20) return 'Neutral or cautious';
    return 'Bearish or volatile';
  };

  // Safe accessors for nullable data
  const overallSentiment = analysis?.overallSentiment ?? 0;
  const bullishFactors = analysis?.bullishFactors ?? [];
  const bearishFactors = analysis?.bearishFactors ?? [];
  const volatilityFactors = analysis?.volatilityFactors ?? [];
  const sectorPredictions = analysis?.sectorPredictions ?? null;

  const sentimentTone = getSentimentTone(overallSentiment);
  const sentimentLabel = getSentimentLabel(overallSentiment);
  const rows: ImpactRow[] = [
    ...bullishFactors.map((f) => factorRow('bullish', f)),
    ...bearishFactors.map((f) => factorRow('bearish', f)),
    ...volatilityFactors.map((f) => factorRow('volatile', f)),
  ];
  const sectors: Array<[string, string]> = sectorPredictions ? [
    ['Stocks', sectorPredictions.stocks],
    ['Crypto', sectorPredictions.crypto],
    ['Gold', sectorPredictions.gold],
    ['USD', sectorPredictions.usd],
  ] : [];

  if (loading) {
    return (
      <NightPanel>
        <div role="status" aria-label="Reading today’s market impact" className="flex flex-col gap-8">
          <div className="flex flex-col gap-3">
            <Skeleton tone="night" className="h-10 w-[72%] max-w-[600px] md:h-12" />
            <Skeleton tone="night" className="h-4 w-[52%] max-w-[420px]" />
          </div>
          <Skeleton tone="night" className="h-[190px] w-full rounded-[18px]" />
          <div className="grid gap-6 md:grid-cols-4">
            {[0, 1, 2, 3].map((i) => <SkeletonText key={i} tone="night" lines={2} />)}
          </div>
        </div>
      </NightPanel>
    );
  }

  const tightest = aspects[0];
  const headline = !analysis ? 'Today’s market read is not in yet'
    : overallSentiment > 20 ? 'His transits lean bullish for markets today'
    : overallSentiment > 0 ? 'His transits lean slightly bullish today'
    : overallSentiment > -20 ? 'His transits read neutral to cautious today'
    : 'His transits lean bearish and volatile today';

  const factor = (row: ImpactRow, i: number) => !row.title && row.body.endsWith(':') ? (
    // A heading line from the engine ("Critical bearish aspects (by impact score):")
    <li key={i} className="pt-1 text-[14px] font-semibold text-night-muted">{calm(row.body).replace(/:$/, '')}</li>
  ) : (
    <li key={i} className="grid grid-cols-[12px_minmax(0,1fr)] gap-x-3">
      <Mark tone="night" kind={TONE_KIND[row.tone]} className="mt-[7px]" />
      <div className="flex min-w-0 flex-col gap-0.5">
        {row.title && (
          <p className="flex flex-wrap items-baseline gap-x-3 text-[16px] font-semibold text-night-ink">
            {row.title}
            {row.score && <span className="text-[14px] font-normal tabular-nums text-night-muted">score {row.score}</span>}
          </p>
        )}
        {row.body && <p className={cn('text-[15px] leading-relaxed', row.title ? 'text-night-ink-2' : 'text-night-ink')}>{calm(row.body)}</p>}
      </div>
    </li>
  );

  return (
    <NightPanel>
      <div className="flex flex-col gap-10">
        <div className="flex flex-col gap-3">
          <h2 className="max-w-[24ch] font-display text-[30px] leading-[1.08] text-night-ink [text-wrap:balance] md:text-[44px]">{headline}</h2>
          {tightest && (
            <p className="max-w-[62ch] text-[17px] leading-relaxed text-night-ink-2">
              The tightest aspect: {tightest.transitPlanet} {ASPECT_VERB[tightest.type] ?? tightest.type.toLowerCase()} his natal {tightest.planet2.replace('Natal ', '')}, {tightest.orb.toFixed(1)}° from exact.
            </p>
          )}
        </div>

        <SkyRibbon natal={natal} sky={sky} aspects={aspects} />

        {analysis ? (
          <div className="grid gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.35fr)] lg:gap-14">
            <SentimentScale value={overallSentiment} tone={sentimentTone} label={sentimentLabel} />
            <div className="flex flex-col gap-4">
              <p className="text-[14px] font-semibold text-night-muted">Sector watch</p>
              <dl className="grid grid-cols-1 gap-x-8 gap-y-4 sm:grid-cols-2">
                {sectors.map(([name, prediction]) => (
                  <div key={name} className="flex flex-col gap-1">
                    <dt className="font-display text-[22px] leading-none text-night-ink">{name}</dt>
                    <dd className="text-[15px] leading-snug text-night-ink-2">{prediction.replace(' - ', ': ')}</dd>
                  </div>
                ))}
              </dl>
            </div>
          </div>
        ) : (
          <p className="text-[16px] text-night-ink-2">The market read could not be reached. It is asked for again with the next transit update, within a minute.</p>
        )}

        {/* Bullish / bearish / volatility factors */}
        {rows.length > 0 && (
          <div className="flex flex-col gap-4">
            <p className="text-[14px] font-semibold text-night-muted">What drives it</p>
            <ul className="flex flex-col gap-4">{rows.slice(0, 4).map(factor)}</ul>
            {rows.length > 4 && (
              <ReadMore tone="night" label={`All ${rows.length} factors`} lessLabel="Fewer factors">
                <ul className="flex flex-col gap-4 pt-0">{rows.slice(4).map((row, i) => factor(row, i + 4))}</ul>
              </ReadMore>
            )}
          </div>
        )}

        <p className="text-[14px] text-night-muted">Based on astrological transits to his natal chart. For entertainment only.</p>
      </div>
    </NightPanel>
  );
}

/** A centred scale from bearish (−80) to bullish (+80), filled from zero to the reading. */
function SentimentScale({ value, tone, label }: { value: number; tone: Tone; label: string }) {
  const clamped = Math.max(-80, Math.min(80, value));
  const pct = ((clamped + 80) / 160) * 100;
  return (
    <div className="flex flex-col gap-4">
      <p className="flex items-baseline justify-between gap-4">
        <span className="text-[14px] font-semibold text-night-muted">Overall market sentiment</span>
        <span className="font-display text-[32px] leading-none lining-nums tabular-nums text-night-ink">{clamped > 0 ? '+' : clamped < 0 ? '−' : ''}{Math.abs(Math.round(clamped))}</span>
      </p>
      <div className="relative h-3 rounded-full bg-night-3" role="meter" aria-label="Overall market sentiment" aria-valuemin={-80} aria-valuemax={80} aria-valuenow={Math.round(clamped)}>
        <span
          className={cn('absolute inset-y-0 rounded-full', clamped >= 0 ? 'bg-gold-bright' : 'bg-rose-bright')}
          style={{ left: `${Math.min(50, pct)}%`, width: `${Math.abs(pct - 50)}%` }}
        />
        <span aria-hidden="true" className="absolute -inset-y-1.5 left-1/2 w-[2px] -translate-x-1/2 rounded-full bg-night-muted" />
        <span aria-hidden="true" className="absolute top-1/2 size-[18px] -translate-x-1/2 -translate-y-1/2 rounded-full border-[3px] border-night bg-night-ink" style={{ left: `${pct}%` }} />
      </div>
      <p className="flex justify-between text-[13px] text-night-muted"><span>Bearish</span><span>Neutral</span><span>Bullish</span></p>
      <StateLabel tone="night" kind={TONE_KIND[tone]} className="text-[16px]">{label}</StateLabel>
    </div>
  );
}

/* ── The sky ribbon (the screen's signature) ─────────────────────────────────────────────────
 * The zodiac laid flat, 0° Aries at the left. Above the line, the planets now; below it, his
 * birth chart. Threads join each live aspect to the natal point it touches: gold where it
 * flows, rose where it tests, lilac for a conjunction. */

const RIBBON_PLANETS = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'];
const THREAD: Record<string, string> = { Trine: '#f2c14e', Sextile: '#f2c14e', Square: '#ff9aaa', Opposition: '#ff9aaa', Conjunction: '#b9aef0' };

function SkyRibbon({ natal, sky, aspects }: { natal: NatalChart; sky: PlanetPosition[]; aspects: TrumpAspect[] }) {
  const wrap = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(0);
  useEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const observer = new ResizeObserver(() => setW(el.clientWidth));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const PAD = 14, LANE = 25, GAP = w < 640 ? 50 : 70;
  const span = Math.max(1, w - PAD * 2);
  const x = (lon: number) => PAD + ((((lon % 360) + 360) % 360) / 360) * span;
  // Glyphs closer than a glyph's width step into the next lane.
  const place = (items: Array<{ name: string; lon: number; label: string }>) => {
    const lanes: number[][] = [];
    return [...items].sort((a, b) => a.lon - b.lon).map((item) => {
      const px = x(item.lon);
      let lane = 0;
      while (lanes[lane]?.some((o) => Math.abs(o - px) < 22)) lane++;
      (lanes[lane] ??= []).push(px);
      return { ...item, px, lane };
    });
  };
  const natalPlanets = [natal.sun, natal.moon, natal.mercury, natal.venus, natal.mars, natal.jupiter, natal.saturn, natal.uranus, natal.neptune, natal.pluto];
  const below = place(natalPlanets.map((p) => ({ name: p.name, lon: p.longitude, label: `Natal ${p.name}, ${p.sign} ${p.degree}°` })));
  const above = place(sky.filter((p) => RIBBON_PLANETS.includes(p.name)).map((p) => ({ name: p.name, lon: p.longitude, label: `${p.name} now, ${p.sign} ${p.degree}°${p.retrograde ? ', retrograde' : ''}` })));
  const lanesAbove = Math.max(1, ...above.map((p) => p.lane + 1));
  const lanesBelow = Math.max(1, ...below.map((p) => p.lane + 1));
  const line = 14 + (lanesAbove - 1) * LANE + GAP + 14;
  const height = line + GAP + (lanesBelow - 1) * LANE + 26;
  const yAbove = (lane: number) => line - GAP - lane * LANE;
  const yBelow = (lane: number) => line + GAP + lane * LANE;

  // The tightest aspects only: a thread for each one that is within 5° of exact.
  const threaded = aspects.filter((a) => a.orb <= 5).slice(0, 8);
  const threads = threaded.flatMap((a, i) => {
    const t = above.find((p) => p.name === a.transitPlanet);
    const n = below.find((p) => p.name === a.planet2.replace('Natal ', ''));
    if (!t || !n) return [];
    const ty = yAbove(t.lane) + 13, ny = yBelow(n.lane) - 14;
    const c1 = ty + (ny - ty) * 0.55, c2 = ny - (ny - ty) * 0.55;
    const curve = (x1: number, x2: number) => `M${x1.toFixed(1)},${ty} C${x1.toFixed(1)},${c1.toFixed(1)} ${x2.toFixed(1)},${c2.toFixed(1)} ${x2.toFixed(1)},${ny}`;
    // An aspect across 0° Aries wraps: it leaves one edge and comes back at the other.
    const d = n.px - t.px > span / 2 ? [curve(t.px, n.px - span), curve(t.px + span, n.px)]
      : t.px - n.px > span / 2 ? [curve(t.px, n.px + span), curve(t.px - span, n.px)]
      : [curve(t.px, n.px)];
    const opacity = Math.max(0.35, Math.min(0.95, 1 - a.orb / 9));
    return d.map((path, k) => <path key={`${i}-${k}`} d={path} fill="none" stroke={THREAD[a.type] ?? '#a99fd0'} strokeWidth={1.6} strokeOpacity={opacity} strokeLinecap="round" />);
  });

  return (
    <div className="flex flex-col gap-4">
      <div ref={wrap} className="w-full" style={{ minHeight: w ? undefined : 180 }}>
        {w > 0 && (
          <svg width={w} height={height} className="block overflow-hidden" role="img"
            aria-label={`Today’s sky against his birth chart: ${threaded.map((a) => `${a.transitPlanet} ${a.type.toLowerCase()} natal ${a.planet2.replace('Natal ', '')}`).join(', ') || 'no tight aspects'}`}>
            {/* The ecliptic, sign by sign */}
            <line x1={PAD} x2={w - PAD} y1={line} y2={line} stroke="#3f3573" strokeWidth={1.4} strokeLinecap="round" />
            {Array.from({ length: 13 }, (_, i) => {
              const tx = PAD + (i / 12) * span;
              return <line key={`tick${i}`} x1={tx} x2={tx} y1={line - 5} y2={line + 5} stroke="#3f3573" strokeWidth={1.4} strokeLinecap="round" />;
            })}
            {threads}
            {SIGN_PATHS.map((d, i) => {
              const cx = x(i * 30 + 15);
              return (
                <g key={`sign${i}`}>
                  <circle cx={cx} cy={line} r={9.5} fill="#1b1533" />
                  <path d={d} transform={`translate(${cx.toFixed(1)},${line}) scale(0.56)`} fill="none" stroke="#a99fd0" strokeWidth={1.9} strokeLinecap="round" strokeLinejoin="round" />
                </g>
              );
            })}
            {/* The sky now */}
            {above.map((p) => (
              <g key={`now-${p.name}`}>
                <title>{p.label}</title>
                <path d={planetPath(p.name)} transform={`translate(${p.px.toFixed(1)},${yAbove(p.lane)}) scale(0.82)`} fill="none" stroke="#f3effc" strokeWidth={1.9} strokeLinecap="round" strokeLinejoin="round" />
              </g>
            ))}
            {/* His birth chart */}
            {below.map((p) => (
              <g key={`natal-${p.name}`}>
                <title>{p.label}</title>
                <path d={planetPath(p.name)} transform={`translate(${p.px.toFixed(1)},${yBelow(p.lane)}) scale(0.78)`} fill="none" stroke="#d3cbec" strokeWidth={1.9} strokeLinecap="round" strokeLinejoin="round" />
              </g>
            ))}
          </svg>
        )}
      </div>
      <ul className="flex flex-wrap gap-x-6 gap-y-2 text-[14px] text-night-ink-2">
        <li>Above the line: the sky now</li>
        <li>Below: his birth chart</li>
        <li className="inline-flex items-center gap-2"><svg width="22" height="6" aria-hidden="true"><line x1="1" y1="3" x2="21" y2="3" stroke="#f2c14e" strokeWidth="2" strokeLinecap="round" /></svg>Flowing</li>
        <li className="inline-flex items-center gap-2"><svg width="22" height="6" aria-hidden="true"><line x1="1" y1="3" x2="21" y2="3" stroke="#ff9aaa" strokeWidth="2" strokeLinecap="round" /></svg>Testing</li>
        <li className="inline-flex items-center gap-2"><svg width="22" height="6" aria-hidden="true"><line x1="1" y1="3" x2="21" y2="3" stroke="#b9aef0" strokeWidth="2" strokeLinecap="round" /></svg>Conjunction</li>
      </ul>
    </div>
  );
}
