import { useEffect, useId, useState } from 'react';
import { chineseApi, type ChineseDay, type ChinesePillar, type ChineseReading } from '../utils/api';
import { birthInstant, type StoredBirthData } from '../utils/birthData';
import { dateKey } from '../utils/wellbeing';
import { dayKind } from './your-day/catalogue';
import { Button, capitalize, Card, cn, Disclosure, Mark, Meter, NightPanel, Page, Panel, Section, Skeleton, SkeletonText, sentences } from '../redesign/ui';

/** Chinese characters in a serif face, as the Hebrew letters on the Kabbalah page. */
const HAN = 'font-han font-medium';

/** The five phases in their feeding order, around the circle from the top. */
const PHASES = ['Fire', 'Earth', 'Metal', 'Water', 'Wood'] as const;

const SOURCES = [
  'Lunar New Year: the dates for 1900 to 2100 were computed with Swiss Ephemeris under the calendar rules in use since 1645: months begin on the day of the new moon in China Standard Time, the eleventh month holds the winter solstice, and in a year of thirteen months the first month without a principal solar term is the leap month. They were checked against published dates.',
  'Four Pillars: the year begins at Lichun, when the Sun reaches 315 degrees, and each month at one of the twelve jie solar terms, every 30 degrees from there. Both are read from the Sun’s exact longitude at your birth (Swiss Ephemeris, tropical).',
  'Day and hour: local true solar time, from your birthplace’s longitude and the equation of time. The day changes at 23:00, at the start of the Rat hour. The day count is the unbroken sixty-day cycle, in which 1 October 1949 was a Jia Zi day.',
  'Stems of the month and hour: the “five tigers” and “five rats” rules, from the stem of the year and of the day.',
  'Five elements: the eight characters counted by the element of each stem and the main element of each branch. Hidden stems are not counted.',
  'Relations between animals: the six clashes, six harmonies (secret friends), four harmony triangles and six harms of the Earthly Branches.',
  'Your day: the day’s stem read against your Day Master as one of the Ten Gods, by element and polarity, its animal against yours and against your day pillar, and its officer in the Tong Shu almanac, the twelve officers counted from the month’s branch. The day is your own date.',
  'The readings were written for Astradia from the traits traditionally given to each animal, element and Day Master.',
];

interface ChineseAstrologyPageProps {
  birthData: StoredBirthData | null;
  onCreateChart?: () => void;
}

/**
 * Chinese astrology, a page of its own beside Kabbalah: the zodiac animal by
 * Lunar New Year, the Four Pillars by the solar terms, the Day Master and the
 * five elements and the current year. The server reads it all from the Sun's
 * exact place.
 */
export function ChineseAstrologyPage({ birthData, onCreateChart }: ChineseAstrologyPageProps) {
  const [read, setRead] = useState<ChineseReading | null | 'failed'>(null);
  const [attempt, setAttempt] = useState(0);
  const dayMasterId = useId();

  useEffect(() => {
    if (!birthData) return;
    let live = true;
    const { date, time, timezoneOffset, latitude, longitude } = birthData;
    chineseApi
      .reading(birthInstant({ date, time, timezoneOffset }), latitude, longitude, timezoneOffset, dateKey())
      .then((answer) => live && setRead(answer))
      .catch(() => live && setRead('failed'));
    return () => {
      live = false;
    };
  }, [birthData, attempt]);

  if (!birthData) {
    return (
      <Page>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h2 className="max-w-[24ch] font-display text-[30px] leading-tight text-ink md:text-[40px]">Your Chinese reading starts with your birth chart</h2>
          <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2">
            Add your birth date, time and place once. Your animal, your Four Pillars and your elements are drawn from it.
          </p>
          {onCreateChart && (
            <Button icon="natal" onClick={onCreateChart}>
              Create your natal chart
            </Button>
          )}
        </Panel>
      </Page>
    );
  }

  if (read === 'failed') {
    return (
      <Page>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h2 className="font-display text-[30px] leading-tight text-ink md:text-[40px]">Your Chinese reading could not be drawn just now</h2>
          <Button variant="quiet" icon="refresh" onClick={() => {
              setRead(null);
              setAttempt((n) => n + 1);
            }}
          >
            Try again
          </Button>
        </Panel>
      </Page>
    );
  }

  if (!read) {
    return (
      <Page>
        <div className="flex flex-wrap items-center gap-x-10 gap-y-4">
          <Skeleton className="h-[120px] w-[220px] rounded-[18px]" />
          <div className="flex min-w-0 flex-1 basis-[420px] flex-col gap-4">
            <Skeleton className="h-12 w-3/4" />
            <SkeletonText lines={2} />
          </div>
        </div>
        <div className="grid grid-cols-1 gap-5 md:grid-cols-4">
          {[0, 1, 2, 3].map((i) => (
            <Card key={i} className="flex flex-col gap-4">
              <Skeleton className="h-5 w-16" />
              <Skeleton className="h-28 w-20" />
              <SkeletonText lines={3} />
            </Card>
          ))}
        </div>
      </Page>
    );
  }

  const { zodiac, dayMaster, thisYear } = read;
  const hour = read.pillars.find((p) => p.name === 'Hour');
  const born = `Born in the year of the ${zodiac.element} ${zodiac.animal}, on a ${dayMaster.stem} ${dayMaster.element} day${hour ? `, in the hour of the ${hour.animal}` : ''}. Your Day Master is ${dayMaster.stem} ${dayMaster.element}: ${dayMaster.image.toLowerCase()}.`;
  const [coreLead, ...coreRest] = sentences(dayMaster.core);
  const count = (element: string) => read.elements.find((e) => e.element === element)?.count ?? 0;
  const strongEls = read.strong.map((n) => n.element);
  const missingEls = read.missing.map((n) => n.element);
  const balanceTitle = strongEls.length ? `Led by ${andList(strongEls)}` : missingEls.length ? `Without ${andList(missingEls)}` : 'In balance';
  const balanceParts = [
    strongEls.length ? `${andList(strongEls.map((el) => `${el} holds ${count(el)}`))} of your eight characters` : '',
    missingEls.length ? `${andList(missingEls)} ${missingEls.length > 1 ? 'are' : 'is'} missing` : '',
  ].filter(Boolean);
  const balanceText = balanceParts.length ? `${capitalize(balanceParts.join(', and '))}.` : 'Every element is present and none dominates: a balanced spread.';
  // One card for what is strong and one for what is missing, so the row never leaves a card alone.
  const groups = [
    { kind: 'Strong' as const, notes: read.strong },
    { kind: 'Missing' as const, notes: read.missing },
  ].filter((g) => g.notes.length > 0);
  const matchLine = `Best with ${andList(zodiac.bestMatches.map((m) => `the ${m}`))}. The ${zodiac.clash} sits across the circle from you.`;

  return (
    <Page>
      <header data-settle className="flex flex-wrap items-end gap-x-10 gap-y-4 md:items-center">
        <figure className="m-0 flex shrink-0 flex-col items-center gap-3">
          <span lang="zh" className={cn(HAN, 'text-[96px] leading-[0.9] text-violet md:text-[150px]')}>
            {zodiac.stemGlyph}
            {zodiac.branchGlyph}
          </span>
          <figcaption className="whitespace-nowrap text-[14px] text-ink-muted">
            Your year, {zodiac.stem} {zodiac.branch}
          </figcaption>
        </figure>
        <div className="flex min-w-0 flex-1 basis-[420px] flex-col gap-4">
          <h1 className="font-display text-[34px] leading-[1.06] text-ink [text-wrap:balance] md:text-[64px] md:leading-[1.03]">
            The {zodiac.element} {zodiac.animal}.
          </h1>
          <p className="max-w-[52ch] text-[18px] leading-normal text-ink-2 [text-wrap:pretty] md:text-[21px]">{born}</p>
        </div>
      </header>

      <TodaySection today={read.today} />

      <Section
        title="Your Four Pillars"
        description={`Bazi, the eight characters of your birth: a Heavenly Stem over an Earthly Branch in each pillar, read at ${read.solarTime} local solar time.`}
      >
        <div className="rd-noscrollbar -mx-4 flex snap-x snap-mandatory scroll-px-4 items-stretch gap-3 overflow-x-auto px-4 pb-3.5 pt-0.5 md:mx-0 md:grid md:grid-cols-2 md:gap-5 md:overflow-visible md:p-0 xl:grid-cols-4">
          {read.pillars.map((p) => (
            <PillarCard key={p.name} pillar={p} dayMaster={p.name === 'Day'} />
          ))}
        </div>
      </Section>

      <section data-settle aria-labelledby={`${dayMasterId}-h`}>
        <NightPanel>
          <div className="grid grid-cols-1 gap-8 lg:grid-cols-[300px_minmax(0,1fr)] lg:gap-14">
            <ElementsWheel elements={read.elements} dayMaster={dayMaster.element} />
            <div className="flex min-w-0 flex-col gap-6">
              <div className="flex flex-wrap items-baseline gap-x-5 gap-y-1.5">
                <h2 id={`${dayMasterId}-h`} className="font-display text-[30px] leading-[1.08] text-night-ink md:text-[42px]">
                  Your Day Master
                </h2>
                <p className="text-[16px] text-night-ink-2">
                  <span lang="zh" className={cn(HAN, 'text-[20px] text-night-ink')}>{dayMaster.glyph}</span> {dayMaster.stem} {dayMaster.element} · {dayMaster.yang ? 'Yang' : 'Yin'} · {dayMaster.image}
                </p>
              </div>
              <p className="max-w-[36ch] font-display text-[25px] italic leading-[1.22] text-night-ink [text-wrap:balance] md:text-[31px]">{coreLead}</p>
              {coreRest.length > 0 && <p className="max-w-[60ch] text-[17px] leading-[1.6] text-night-ink-2">{coreRest.join(' ')}</p>}
              <ul className="m-0 flex list-none flex-col gap-3 p-0">
                <NightItem kind="flow" word="At your best" text={dayMaster.best} />
                <NightItem kind="test" word="Under pressure" text={dayMaster.pressure} />
              </ul>
            </div>
          </div>
        </NightPanel>
      </section>

      <Section title="Your five elements" description="How Wood, Fire, Earth, Metal and Water share your eight characters.">
        <div className={cn('grid grid-cols-1 gap-5', groups.length === 2 ? 'md:grid-cols-3' : groups.length === 1 ? 'md:grid-cols-2' : 'md:grid-cols-[minmax(0,560px)]')}>
          <Card className="flex flex-col gap-3.5">
            <p className="text-[15px] font-semibold text-violet-ink">Balance</p>
            <h3 className="font-display text-[30px] leading-[1.04] text-ink md:text-[36px]">{balanceTitle}</h3>
            <div className="flex flex-col gap-2.5 pt-1.5">
              {read.elements.map((e) => (
                <div key={e.element} className="grid grid-cols-[64px_minmax(0,1fr)_24px] items-center gap-3 text-[15px] text-ink">
                  <span className="font-semibold">{e.element}</span>
                  <Meter value={e.count} max={8} tone={e.count >= 3 ? 'gold' : e.count === 0 ? 'rose' : 'violet'} />
                  <span className="text-right tabular-nums text-ink-muted">{e.count}</span>
                </div>
              ))}
            </div>
            <p className="text-[17px] leading-[1.58] text-ink-soft">{balanceText}</p>
          </Card>
          {groups.map((g) => (
            <Card key={g.kind} className="flex flex-col gap-3.5">
              <p className={cn('flex items-center gap-2 text-[15px] font-semibold', g.kind === 'Strong' ? 'text-gold-ink' : 'text-rose-ink')}>
                <Mark kind={g.kind === 'Strong' ? 'flow' : 'test'} />
                {g.kind}
              </p>
              <h3 className="font-display text-[30px] leading-[1.04] text-ink [text-wrap:balance] md:text-[36px]">{andList(g.notes.map((n) => n.element))}</h3>
              {g.notes.map((n) => {
                // The server writes "Plenty of Fire: warmth, ..." and "No Wood: planning ...".
                const text = n.text.replace(/^(?:Plenty of|No) [A-Za-z]+:\s*/, '');
                return (
                  <p key={n.element} className="text-[17px] leading-[1.58] text-ink-soft">
                    {g.notes.length > 1 ? (
                      <>
                        <span className="font-semibold text-ink">{n.element}:</span> {text}
                      </>
                    ) : (
                      capitalize(text)
                    )}
                  </p>
                );
              })}
            </Card>
          ))}
        </div>
      </Section>

      <Section
        title={`The ${zodiac.animal} in you`}
        description={zodiac.newYear ? `Your animal by Lunar New Year, which fell on ${zodiac.newYear}.` : 'Your animal by the solar year.'}
      >
        <Panel className="flex flex-col gap-8 md:gap-10 md:px-[52px] md:py-12">
          {(
            [
              ['Nature', zodiac.nature],
              ['Strengths', zodiac.strengths],
              ['Watch for', zodiac.watch],
              ['In love', zodiac.love],
              [`The ${zodiac.element} ${zodiac.animal}`, zodiac.elementNote],
            ] as const
          ).map(([head, text]) => (
            <div key={head} className="flex flex-col gap-2 md:grid md:grid-cols-[260px_minmax(0,1fr)] md:items-baseline md:gap-x-12">
              <h3 className="font-display text-[25px] leading-[1.15] text-ink md:text-[30px]">{head}</h3>
              <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">{text}</p>
            </div>
          ))}
          <p className="max-w-[46ch] font-display text-[22px] italic leading-[1.3] text-ink [text-wrap:balance] md:text-[25px]">{matchLine}</p>
        </Panel>
      </Section>

      <Section title={`${thisYear.year}, the ${thisYear.element} ${thisYear.animal}`} description="How the year in China now meets your animal.">
        <Card className="flex flex-col gap-5 md:flex-row md:items-center md:gap-12">
          <span lang="zh" className={cn(HAN, 'shrink-0 text-[72px] leading-none text-violet md:text-[104px]')}>
            {thisYear.stemGlyph}
            {thisYear.branchGlyph}
          </span>
          <div className="flex min-w-0 flex-col gap-3">
            <h3 className="font-display text-[28px] leading-[1.1] text-ink md:text-[34px]">{thisYear.title}</h3>
            <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">{thisYear.text}</p>
          </div>
        </Card>
      </Section>

      <Disclosure title="Sources and method" className="-mt-6 md:-mt-10">
        <ul className="m-0 flex max-w-[78ch] list-disc flex-col gap-2 pb-1 pl-5 pt-1 text-[15px] leading-[1.55] text-ink-2">
          {SOURCES.map((s) => (
            <li key={s}>{s}</li>
          ))}
        </ul>
      </Disclosure>
    </Page>
  );
}

/** "Wood", "Wood and Fire", "Wood, Fire and Earth". */
function andList(items: string[]): string {
  return items.length < 2 ? (items[0] ?? '') : `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;
}

/** One pillar: a stem over a branch, as a card in the row of four. */
/**
 * The member's day: the day's pillar against their chart, its god, its animal
 * and the almanac's officer, with how the day reads overall.
 */
function TodaySection({ today }: { today: ChineseDay }) {
  return (
    <Section title={`Today, ${/^[AEIOU]/.test(today.pillar) ? 'an' : 'a'} ${today.pillar} day`} description={`Your day in Chinese astrology: the day’s pillar against your chart, in the ${today.month} month.`}>
      <Card className="flex flex-col gap-6 md:flex-row md:gap-12">
        <span lang="zh" className={cn(HAN, 'shrink-0 text-[72px] leading-none text-violet md:text-[104px]')}>
          {today.stemGlyph}
          {today.branchGlyph}
        </span>
        <div className="flex min-w-0 flex-col gap-5">
          <p className="flex items-center gap-3 font-display text-[28px] leading-[1.1] text-ink md:text-[34px]">
            <Mark kind={dayKind(today.score)} />
            {today.label}
          </p>
          <div className="flex flex-col gap-1.5">
            <h3 className="text-[17px] font-semibold text-ink">
              <span lang="zh" className={HAN}>{today.god.glyph}</span> {today.god.name}: {today.god.short}
            </h3>
            <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">{today.god.text}</p>
          </div>
          {(today.withYou || today.selfClash) && (
            <div className="flex flex-col gap-1.5">
              <h3 className="text-[17px] font-semibold text-ink">The {today.animal} and you</h3>
              {today.withYou && <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">{today.withYou}</p>}
              {today.selfClash && <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">{today.selfClash}</p>}
            </div>
          )}
          <div className="flex flex-col gap-1.5">
            <h3 className="text-[17px] font-semibold text-ink">
              <span lang="zh" className={HAN}>{today.officer.glyph}</span> The almanac: {today.officer.name}
            </h3>
            <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">{today.officer.text}</p>
          </div>
        </div>
      </Card>
    </Section>
  );
}

function PillarCard({ pillar, dayMaster }: { pillar: ChinesePillar; dayMaster: boolean }) {
  return (
    <Card className="flex w-[240px] shrink-0 snap-start flex-col gap-4 md:w-auto">
      <div className="flex min-h-[30px] items-center justify-between gap-3">
        <p className="text-[15px] font-semibold text-violet-ink">{pillar.name}</p>
        {dayMaster && <span className="rounded-full bg-violet-wash px-2.5 py-1 text-[13px] font-semibold text-violet-ink">Day Master</span>}
      </div>
      <div className="flex flex-col gap-3">
        <Character glyph={pillar.stemGlyph} top={`${pillar.stem}`} bottom={`${pillar.yang ? 'Yang' : 'Yin'} ${pillar.element}`} />
        <Character glyph={pillar.branchGlyph} top={pillar.animal} bottom={`${pillar.branch} · ${pillar.branchElement}`} />
      </div>
      <p className="text-[16px] leading-[1.55] text-ink-soft">
        {pillar.meaning}
        {pillar.hours ? `. The ${pillar.animal} hour, ${pillar.hours}.` : '.'}
      </p>
    </Card>
  );
}

function Character({ glyph, top, bottom }: { glyph: string; top: string; bottom: string }) {
  return (
    <div className="flex items-center gap-4">
      <span lang="zh" className={cn(HAN, 'w-[64px] shrink-0 text-center text-[56px] leading-none text-ink')}>
        {glyph}
      </span>
      <span className="flex min-w-0 flex-col">
        <span className="font-display text-[22px] leading-tight text-ink">{top}</span>
        <span className="text-[14px] text-ink-muted">{bottom}</span>
      </span>
    </div>
  );
}

function NightItem({ kind, word, text }: { kind: 'flow' | 'test'; word: string; text: string }) {
  return (
    <li className="flex flex-col gap-2 rounded-[18px] bg-night-2 p-[18px] md:grid md:grid-cols-[150px_minmax(0,1fr)] md:items-start md:gap-x-5 md:rounded-[20px] md:px-[22px] md:py-5">
      <p className={cn('flex items-center gap-2 pt-0.5 text-[15px] font-semibold', kind === 'flow' ? 'text-gold-bright' : 'text-rose-bright')}>
        <Mark kind={kind} tone="night" />
        {word}
      </p>
      <p className="text-[16px] leading-[1.55] text-night-ink-2">{text}</p>
    </li>
  );
}

/**
 * The five phases on a circle, in their feeding order (Wood feeds Fire feeds
 * Earth feeds Metal feeds Water), with the restraining cycle as a star inside.
 * Each phase shows how many of the eight characters it holds: gold when it is
 * strong, a dashed rose ring when it is missing. The Day Master's phase wears
 * a halo.
 */
function ElementsWheel({ elements, dayMaster }: { elements: { element: string; count: number }[]; dayMaster: string }) {
  const W = 300;
  const cx = 150;
  const cy = 150;
  const R = 104;
  const r = 32;
  const at = Object.fromEntries(
    PHASES.map((el, i) => {
      const a = ((-90 + i * 72) * Math.PI) / 180;
      return [el, { x: cx + R * Math.cos(a), y: cy + R * Math.sin(a) }];
    }),
  ) as Record<(typeof PHASES)[number], { x: number; y: number }>;
  const count = (el: string) => elements.find((e) => e.element === el)?.count ?? 0;
  // A line from one circle's edge to the next, so it never runs under a label.
  const edge = (from: { x: number; y: number }, to: { x: number; y: number }, gap: number) => {
    const dx = to.x - from.x;
    const dy = to.y - from.y;
    const d = Math.hypot(dx, dy);
    const ux = dx / d;
    const uy = dy / d;
    return `M${from.x + ux * gap} ${from.y + uy * gap}L${to.x - ux * gap} ${to.y - uy * gap}`;
  };
  return (
    <figure className="m-0 flex flex-col items-center gap-4 pt-2">
      <svg viewBox={`0 0 ${W} ${W + 8}`} width={W} height={W + 8} fill="none" aria-hidden="true" className="max-w-full">
        <defs>
          <marker id="feeds" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
            <path d="M0 0L10 5L0 10z" fill="#5d5296" />
          </marker>
        </defs>
        {/* Restraining cycle: each phase checks the one two steps on. */}
        <path
          d={PHASES.map((el, i) => edge(at[el], at[PHASES[(i + 2) % 5]], r + 4)).join('')}
          stroke="#2f2852"
          strokeWidth={1.3}
          strokeDasharray="3 5"
          strokeLinecap="round"
        />
        {/* Feeding cycle, around the circle. */}
        {PHASES.map((el, i) => (
          <path key={el} d={edge(at[el], at[PHASES[(i + 1) % 5]], r + 6)} stroke="#5d5296" strokeWidth={1.5} strokeLinecap="round" markerEnd="url(#feeds)" />
        ))}
        {PHASES.map((el) => {
          const { x, y } = at[el];
          const n = count(el);
          const strong = n >= 3;
          const missing = n === 0;
          return (
            <g key={el}>
              {el === dayMaster && <circle cx={x} cy={y} r={r + 7} stroke="#b3a9ea" strokeWidth={2} />}
              <circle
                cx={x}
                cy={y}
                r={r}
                fill={strong ? '#f2c14e' : '#1b1533'}
                stroke={strong ? '#f2c14e' : missing ? '#ff94a5' : '#5d5296'}
                strokeWidth={missing ? 2 : 1.5}
                strokeDasharray={missing ? '4 4' : undefined}
              />
              <text x={x} y={y - 5} textAnchor="middle" dominantBaseline="central" fontSize={13} fontWeight={600} fill={strong ? '#1b1533' : '#ece8f6'}>
                {el}
              </text>
              <text x={x} y={y + 11} textAnchor="middle" dominantBaseline="central" fontSize={12} fill={strong ? '#1b1533' : missing ? '#ff9aaa' : '#9b93b5'}>
                {n}
              </text>
            </g>
          );
        })}
      </svg>
      <figcaption className="max-w-[30ch] text-center text-[14px] leading-snug text-night-muted">
        Each phase feeds the next around the circle and restrains the one across. The ring marks your Day Master.
      </figcaption>
    </figure>
  );
}
