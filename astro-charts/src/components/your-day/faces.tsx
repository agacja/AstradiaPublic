import { useEffect, useRef, useState, type ReactNode } from 'react';
import type { CalendarDay, DayAdvice } from '../../utils/api';
import { Button, Icon, Mark, Meter, SkeletonText, Stars, StateLabel, cn, gsap, reducedMotion, useGSAP, type MarkKind } from '../../redesign/ui';
import { formatKm, themeLabel, type PlaceTheme, type ZoneBand } from '../../utils/astromap-zones';
import { formatPlace } from '../AstroMapReadings';
import { MoonDisc } from '../PersonalCalendar';
import { PlanetGlyph, SignGlyph } from '../ui/Glyph';
import { shortDay, weekdayOf } from '../social/format';
import { SkyShader } from './SkyShader';
import { useHere, type Here } from './here';
import { adviceWhen, standKind, whenText } from './line';
import {
  WIDGETS,
  contacts,
  dayKind,
  dayStep,
  leanKind,
  moneyRead,
  moneyStep,
  moonName,
  type DayData,
  type WidgetId,
} from './catalogue';

type Surface = 'night' | 'vellum' | 'violet' | 'flow' | 'test' | 'rest' | 'game';

// Gold and rose stay semantic: a widget is tinted gold or rose only by how its
// day reads. The sky's widgets are night, Kabbalah is the brand's violet.
const SURFACE: Record<Surface, string> = {
  night: 'rd-night border-night-line bg-night text-night-ink group-hover:border-night-muted',
  vellum: 'border-line bg-vellum text-ink group-hover:border-violet/40',
  violet: 'border-violet/15 bg-violet-wash text-ink group-hover:border-violet/45',
  flow: 'border-gold-ring/35 bg-gold-soft text-ink group-hover:border-gold-ring/70',
  test: 'border-rose/25 bg-rose-soft text-ink group-hover:border-rose/55',
  rest: 'border-line bg-mist text-ink group-hover:border-violet/40',
  // The daily game is the landing page's blue storm, drawn by the GPU over this
  // gradient, which is what shows where WebGPU is missing.
  game: 'border-transparent bg-[linear-gradient(180deg,#3d3f8f_0%,#4c55c4_48%,#6d7ce8_100%)] text-white group-hover:brightness-110',
};
const INK: Record<MarkKind, string> = {
  flow: 'text-gold-ink',
  up: 'text-gold-ink',
  test: 'text-rose-ink',
  down: 'text-rose-ink',
  rest: 'text-ink',
  neutral: 'text-ink',
  live: 'text-violet-ink',
};
const NIGHT_INK: Record<MarkKind, string> = {
  flow: 'text-gold-bright',
  up: 'text-gold-bright',
  test: 'text-rose-bright',
  down: 'text-rose-bright',
  rest: 'text-night-ink',
  neutral: 'text-night-ink',
  live: 'text-night-ink',
};
const surfaceOf = (kind: MarkKind): Surface => (kind === 'flow' ? 'flow' : kind === 'test' ? 'test' : 'rest');

/** What one widget shows: only the takeaway; its page has the rest. */
export function WidgetFace({ id, data, faceId }: { id: WidgetId; data: DayData; faceId: string }) {
  switch (id) {
    case 'line':
      return <LineFace data={data} faceId={faceId} />;
    case 'challenge':
      return (
        <Face surface="game" faceId={faceId}>
          <div className="mb-2 flex justify-end">
            <Icon name="arrowUpRight" size={18} className="shrink-0 text-white/75 transition-transform duration-300 group-hover:-translate-y-0.5 group-hover:translate-x-0.5 group-hover:text-white" />
          </div>
          <div className="mt-auto flex flex-col items-start gap-3">
            <span aria-hidden="true" className="flex size-11 items-center justify-center rounded-full bg-white/90 text-[#31377c] shadow-[0_6px_18px_rgba(20,25,64,0.35)]">
              <svg viewBox="0 0 24 24" className="ml-0.5 size-5" fill="currentColor"><path d="M8 5.5v13l10.5-6.5z" /></svg>
            </span>
            <p className="font-display text-[clamp(19px,11cqw,28px)] leading-[1.08] text-white">Daily chart game</p>
          </div>
        </Face>
      );
    case 'dos':
      return <DosFace data={data} faceId={faceId} />;
    case 'today':
      return <TodayFace data={data} faceId={faceId} />;
    case 'money':
      return <MoneyFace data={data} faceId={faceId} />;
    case 'transits':
      return <TransitsFace data={data} faceId={faceId} />;
    case 'kabbalah':
      return <KabbalahFace data={data} faceId={faceId} />;
    case 'body':
      return <BodyFace data={data} faceId={faceId} />;
    case 'chinese':
      return <ChineseFace data={data} faceId={faceId} />;
    case 'ahead':
      return <AheadFace data={data} faceId={faceId} />;
    case 'wellbeing':
      return <WellbeingFace data={data} faceId={faceId} />;
    case 'moon':
      return <MoonFace data={data} faceId={faceId} />;
    case 'place':
      return <PlaceFace data={data} faceId={faceId} />;
  }
}

/**
 * A widget's surface: the colour of what it reads, sized by its own width. A
 * night card is a living sky, with still stars under it where WebGPU is missing.
 */
function Face({ surface, faceId, children }: { surface: Surface; faceId: string; children: ReactNode }) {
  return (
    <div id={faceId} className={cn('@container relative flex h-full flex-col overflow-hidden rounded-[22px] border p-3.5 transition-colors duration-300 @min-[48rem]:p-4 @min-[58rem]:p-5', SURFACE[surface])}>
      {surface === 'night' && (
        <>
          <Stars count={16} seed={faceId.length * 7 + 3} />
          <SkyShader seed={[...faceId].reduce((sum, c) => sum + c.charCodeAt(0), 0) % 13} />
        </>
      )}
      {surface === 'game' && <SkyShader seed={0} kind="storm" />}
      <div className="relative flex flex-1 flex-col">{children}</div>
    </div>
  );
}

/** The widget's name, and the arrow that says it opens a page. */
function Head({ id, night, aside }: { id: WidgetId; night?: boolean; aside?: ReactNode }) {
  return (
    <div className="mb-2 flex items-start gap-2">
      <p className={cn('min-w-0 flex-1 truncate text-[14px] font-semibold leading-tight', night ? 'text-night-muted' : 'text-violet-ink')}>{WIDGETS[id].name}</p>
      {aside}
      <Icon
        name="arrowUpRight"
        size={18}
        className={cn(
          // A narrow square gives its room to the name; the whole widget is the link.
          'shrink-0 transition-transform duration-300 group-hover:-translate-y-0.5 group-hover:translate-x-0.5 @max-[12rem]:hidden',
          night ? 'text-night-muted group-hover:text-gold-bright' : 'text-ink-muted group-hover:text-violet-ink',
        )}
      />
    </div>
  );
}

/**
 * Five steps from the hardest read to the best: rose at the hard end, gold at
 * the good end, the read's own step lit. Its place shows the read in form as
 * well as colour.
 */
function Scale({ step, label, night }: { step: number; label: string; night?: boolean }) {
  const lit = night
    ? ['bg-rose-bright', 'bg-rose-bright', 'bg-night-ink-2', 'bg-gold-bright', 'bg-gold-bright']
    : ['bg-rose', 'bg-rose', 'bg-ink-muted', 'bg-gold', 'bg-gold'];
  const dim = night
    ? ['bg-rose-bright/25', 'bg-rose-bright/25', 'bg-night-3', 'bg-gold-bright/25', 'bg-gold-bright/25']
    : ['bg-rose/20', 'bg-rose/20', 'bg-ink/10', 'bg-gold/25', 'bg-gold/25'];
  return (
    <span role="img" aria-label={label} className="flex w-full max-w-[220px] items-center gap-1">
      {lit.map((tone, i) => (
        <span key={i} className={cn('h-1.5 flex-1 rounded-full', i === step ? cn(tone, 'h-2') : dim[i])} />
      ))}
    </span>
  );
}

/** A number that counts up to its value as it first shows. Give it a `key` of the value. */
function Count({ value }: { value: number }) {
  const [shown, setShown] = useState(() => (reducedMotion() || document.visibilityState !== 'visible' ? value : 0));
  useEffect(() => {
    if (reducedMotion() || document.visibilityState !== 'visible') return;
    const counter = { v: 0 };
    const tween = gsap.to(counter, {
      v: value,
      duration: 1,
      ease: 'power2.out',
      onUpdate: () => setShown(Math.round(counter.v)),
      onComplete: () => setShown(value),
    });
    return () => {
      tween.kill();
    };
  }, [value]);
  return <span className="tabular-nums">{shown}</span>;
}

/** A widget waiting for its reading, or the line when it could not load. */
function Gap({ failed, night }: { failed: boolean; night?: boolean }) {
  return failed ? (
    <p className={cn('mt-auto text-[14px] leading-snug', night ? 'text-night-ink-2' : 'text-ink-2')}>This did not load. Open the page to try again.</p>
  ) : (
    <SkeletonText lines={2} tone={night ? 'night' : undefined} className="mt-auto" />
  );
}

/** The daily line and advice open sheets, so neither has a separate page to retry on. */
function ReadingGap({ failed }: { failed: boolean }) {
  return failed ? (
    <div className="my-auto flex flex-col gap-3">
      <p className="font-display text-[clamp(20px,6cqw,28px)] leading-tight text-ink">We couldn’t load this reading.</p>
      <span className="inline-flex items-center gap-2 text-[15px] font-semibold text-violet-ink"><Icon name="refresh" size={16} /> Try again</span>
    </div>
  ) : (
    <SkeletonText lines={3} className="my-auto" />
  );
}

/** Three things to do today and three to leave, each with its hours; the reasons open over the page. */
function DosFace({ data, faceId }: { data: DayData; faceId: string }) {
  const line = data.line && data.line !== 'failed' ? data.line : null;
  return (
    <Face surface="vellum" faceId={faceId}>
      <Head id="dos" />
      {line?.dos && line.donts ? (
        <div className="mt-1 grid flex-1 grid-cols-2 grid-rows-[auto_repeat(3,auto)] gap-x-2 @min-[25rem]:gap-x-3">
          <AdviceColumn title="Do" items={line.dos} kind="flow" />
          <AdviceColumn title="Don’t" items={line.donts} kind="test" />
        </div>
      ) : (
        <ReadingGap failed={data.line !== null} />
      )}
    </Face>
  );
}

/** One side of the card: a calm panel in its colour, the three things in the reading serif with a hairline between them. */
function AdviceColumn({ title, items, kind }: { title: string; items: DayAdvice[]; kind: 'flow' | 'test' }) {
  const flow = kind === 'flow';
  return (
    <div className={cn('row-span-4 grid min-w-0 grid-rows-subgrid rounded-[18px] p-3 @min-[30rem]:p-4', flow ? 'bg-gold-soft' : 'bg-rose-soft')}>
      <p className={cn('flex items-center gap-1.5 text-[13px] font-bold', INK[kind])}>
        <Mark kind={kind} />
        {title}
      </p>
      <ul className={cn('row-span-3 m-0 mt-1 grid list-none grid-rows-subgrid divide-y p-0', flow ? 'divide-gold-ring/30' : 'divide-rose/20')}>
        {items.map((item) => (
          <li key={item.text} className="flex flex-col justify-center gap-0.5 py-2 @min-[30rem]:py-3">
            <span className="font-display text-[16px] leading-[1.18] text-ink @min-[30rem]:text-[20px]">{item.text}</span>
            <span className={cn('text-[12px] leading-tight @min-[30rem]:text-[13px]', INK[kind])}>{adviceWhen(item).replace(' to ', '–')}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** The day's sentence, in the colour of how its planet stands, and what it rests on. */
function LineFace({ data, faceId }: { data: DayData; faceId: string }) {
  const line = data.line && data.line !== 'failed' ? data.line : null;
  const kind = line ? standKind(line.stand) : 'rest';
  return (
    <Face surface={kind === 'live' ? 'violet' : surfaceOf(kind)} faceId={faceId}>
      <Head id="line" />
      {line ? (
        <div className="my-auto flex flex-col gap-2.5 @min-[26rem]:gap-3">
          <p className="max-w-[26ch] font-display text-[length:clamp(1.3rem,6.2cqw,2.15rem)] leading-[1.08] text-ink [text-wrap:balance]">{line.line}</p>
          <p className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[14px] leading-snug text-ink-2">
            <PlanetGlyph name={line.planet} size={16} title="" className={INK[kind]} />
            <span className="font-semibold text-ink">{line.why}</span>
            <span>{whenText(line)}</span>
          </p>
        </div>
      ) : (
        <ReadingGap failed={data.line !== null} />
      )}
    </Face>
  );
}

function TodayFace({ data, faceId }: { data: DayData; faceId: string }) {
  const { day, lunar } = data;
  return (
    <Face surface="night" faceId={faceId}>
      <Head id="today" night />
      <MoonDisc
        angle={lunar.angle}
        size={96}
        lit="#eee8fb"
        dark="#31285a"
        maria="#ddd5f1"
        className="absolute right-[3%] top-[12%] size-[min(34cqw,156px)]"
        label={`The Moon today, ${lunar.illumination}% lit`}
      />
      <div className="mt-auto flex flex-col gap-3">
        {day ? (
          <>
            <p className={cn('max-w-[11ch] font-display text-[length:clamp(1.9rem,11cqw,3.8rem)] leading-[1.02]', NIGHT_INK[dayKind(day.overallScore)])}>{day.overallLabel}</p>
            <Scale step={dayStep(day.overallScore)} label={`Your day: ${day.overallLabel}`} night />
            <p className="text-[15px] text-night-ink-2">
              {moonName(lunar.phase)}, <Count key={lunar.illumination} value={lunar.illumination} />% lit
            </p>
          </>
        ) : data.days === 'failed' || Array.isArray(data.days) ? (
          <div className="pointer-events-auto relative z-[2] flex flex-col items-start gap-2">
            <p className="font-display text-[26px] leading-tight text-night-ink">Today’s reading did not load</p>
            <Button variant="textNight" icon="refresh" onClick={data.retry}>
              Try again
            </Button>
          </div>
        ) : (
          <SkeletonText lines={3} tone="night" />
        )}
      </div>
    </Face>
  );
}

function MoneyFace({ data, faceId }: { data: DayData; faceId: string }) {
  const { day } = data;
  const read = day ? moneyRead(day.financialScore) : null;
  return (
    <Face surface={read ? surfaceOf(read.kind) : 'rest'} faceId={faceId}>
      <Head id="money" />
      {day && read ? (
        <div className="mt-auto flex flex-col gap-2.5">
          <p className={cn('flex items-center gap-2.5 font-display text-[length:clamp(1.35rem,17cqw,2.8rem)] leading-none', INK[read.kind])}>
            <Mark kind={read.kind} />
            {read.word}
          </p>
          <Scale step={moneyStep(day.financialScore)} label={`Money: ${day.financialLabel}`} />
          <p className="line-clamp-2 text-[14px] leading-snug text-ink-2">{day.financialLabel}</p>
        </div>
      ) : (
        <Gap failed={data.days === 'failed' || Array.isArray(data.days)} />
      )}
    </Face>
  );
}

function TransitsFace({ data, faceId }: { data: DayData; faceId: string }) {
  const { day } = data;
  const all = day ? contacts(day) : [];
  const flowing = all.filter((a) => a.score > 0).length;
  const testing = all.filter((a) => a.score < 0).length;
  // Each planet once, in the colour of its strongest pull today.
  const planets = [...new Map(all.map((a) => [a.transitPlanet, leanKind(a.score)] as const)).entries()].slice(0, 6);
  return (
    <Face surface="vellum" faceId={faceId}>
      <Head id="transits" />
      {day ? (
        <div className="mt-auto flex flex-col gap-3">
          <div className="flex items-end gap-2 @min-[12rem]:gap-5">
            <Stat value={flowing} label="flowing" kind="flow" />
            <Stat value={testing} label="testing" kind="test" />
          </div>
          {planets.length > 0 && (
            <div className="flex flex-wrap items-center gap-x-1.5 gap-y-1.5 @min-[10rem]:gap-x-2.5" aria-hidden="true">
              {planets.map(([planet, kind]) => (
                <PlanetGlyph key={planet} name={planet} size={18} title="" className={INK[kind]} />
              ))}
            </div>
          )}
        </div>
      ) : (
        <Gap failed={data.days === 'failed' || Array.isArray(data.days)} />
      )}
    </Face>
  );
}

function Stat({ value, label, kind }: { value: number; label: string; kind: MarkKind }) {
  return (
    <div className="flex flex-col">
      <span className={cn('font-display text-[length:clamp(2rem,21cqw,4rem)] leading-none', INK[kind])}>
        <Count key={value} value={value} />
      </span>
      <span className="mt-1.5 flex items-center gap-1 whitespace-nowrap text-[13px] font-semibold text-ink-2 @min-[12rem]:gap-1.5 @min-[12rem]:text-[14px]">
        <span className="@max-[8rem]:hidden"><Mark kind={kind} /></span>
        {label}
      </span>
    </div>
  );
}

function KabbalahFace({ data, faceId }: { data: DayData; faceId: string }) {
  const day = data.kabbalah && data.kabbalah !== 'failed' ? data.kabbalah : null;
  return (
    <Face surface="violet" faceId={faceId}>
      <Head id="kabbalah" />
      {day ? (
        <div className="mt-auto flex flex-col gap-2">
          {day.dayRuler && <PlanetGlyph name={day.dayRuler.planet} size={44} strokeWidth={1.5} title="" className="mb-0.5 size-[min(17cqw,34px)] text-violet" />}
          <p className="flex items-center gap-1.5 font-display text-[length:clamp(1.12rem,12cqw,2.25rem)] leading-[1.05] text-ink">
            <Mark kind={dayKind(day.overallScore)} />
            {day.overallLabel}
          </p>
          {day.dayRuler && <p className="line-clamp-2 text-[14px] leading-snug text-ink-2">{day.dayRuler.plain.split(' — ')[0]}</p>}
        </div>
      ) : (
        <Gap failed={data.kabbalah === 'failed'} />
      )}
    </Face>
  );
}

/** The day in Chinese astrology: its pillar in characters, how it reads, and its god. */
function ChineseFace({ data, faceId }: { data: DayData; faceId: string }) {
  const day = data.chinese && data.chinese !== 'failed' ? data.chinese : null;
  return (
    <Face surface="vellum" faceId={faceId}>
      <Head id="chinese" />
      {day ? (
        <div className="mt-auto flex flex-col gap-2">
          <span lang="zh" className="mb-0.5 font-han text-[length:clamp(1.7rem,17cqw,2.3rem)] font-medium leading-none text-violet">
            {day.stemGlyph}
            {day.branchGlyph}
          </span>
          <p className="flex items-center gap-1.5 font-display text-[length:clamp(1.12rem,12cqw,2.25rem)] leading-[1.05] text-ink">
            <Mark kind={dayKind(day.score)} />
            {day.label}
          </p>
          <p className="line-clamp-2 text-[14px] leading-snug text-ink-2">
            {day.pillar} day, {day.god.short}
          </p>
        </div>
      ) : (
        <Gap failed={data.chinese === 'failed'} />
      )}
    </Face>
  );
}

function BodyFace({ data, faceId }: { data: DayData; faceId: string }) {
  if (!data.subscribed) return <LockedFace id="body" faceId={faceId} title="Medical astrology" text="Explore the Moon’s traditional links to the body with Pro." />;
  const now = data.body && data.body !== 'failed' ? data.body : null;
  return (
    <Face surface="night" faceId={faceId}>
      <Head id="body" night />
      {now ? (
        <div className="mt-auto flex flex-col gap-2">
          <SignGlyph sign={now.moon.sign} size={44} strokeWidth={1.5} title="" className="mb-1 size-[19cqw] text-gold-bright" />
          <p className="line-clamp-2 font-display text-[length:clamp(1.3rem,11cqw,2.1rem)] leading-[1.08] text-night-ink">{now.moon.area}</p>
          <p className="text-[14px] text-night-ink-2">Moon in {now.moon.sign}</p>
        </div>
      ) : (
        <Gap failed={data.body === 'failed'} night />
      )}
    </Face>
  );
}

const BAR: Record<MarkKind, string> = { flow: 'bg-gold', up: 'bg-gold', test: 'bg-rose', down: 'bg-rose', rest: 'bg-ink/15', neutral: 'bg-ink/15', live: 'bg-violet' };

/** Today and the next two weeks as bars: up in gold for a good day, down in rose for a hard one. */
function AheadFace({ data, faceId }: { data: DayData; faceId: string }) {
  if (!data.subscribed) {
    return <LockedFace id="ahead" faceId={faceId} title="The next two weeks" text="Your good and hard days ahead, with Pro." />;
  }
  return <AheadDays data={data} faceId={faceId} />;
}

function AheadDays({ data, faceId }: { data: DayData; faceId: string }) {
  const [hovered, setHovered] = useState<string | null>(null);
  const days = Array.isArray(data.days) ? data.days : null;
  const later = days?.filter((d) => d.date > data.today) ?? [];
  const best = later.reduce<(typeof later)[number] | null>((top, d) => (d.overallScore >= 10 && (!top || d.overallScore > top.overallScore) ? d : top), null);
  const pointed = days?.find((d) => d.date === hovered) ?? null;
  const note = pointed ? `${shortDay(pointed.date)} · ${pointed.overallLabel}` : best ? `Best day · ${shortDay(best.date)}` : null;
  return (
    <Face surface="vellum" faceId={faceId}>
      <Head id="ahead" aside={note && <p className="hidden shrink-0 text-[14px] text-ink-2 sm:block" aria-live="polite">{note}</p>} />
      {days ? <Bars days={days} today={data.today} onPoint={setHovered} /> : <Gap failed={data.days === 'failed'} />}
      {note && <p className="mt-2 text-[14px] text-ink-2 sm:hidden">{note}</p>}
    </Face>
  );
}

function Bars({ days, today, onPoint }: { days: CalendarDay[]; today: string; onPoint: (date: string | null) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useGSAP(
    () => {
      if (reducedMotion() || !ref.current) return;
      gsap.from(ref.current.querySelectorAll('[data-bar]'), { scaleY: 0.12, duration: 0.8, ease: 'power3.out', stagger: 0.035, clearProps: 'transform' });
    },
    { scope: ref },
  );
  // The fortnight's strongest day reaches the edge, so the shape of the weeks shows.
  const strongest = Math.max(10, ...days.map((d) => Math.abs(d.overallScore)));
  return (
    <div ref={ref} className="pointer-events-auto relative z-[2] mt-auto flex h-[66%] min-h-[80px] gap-[1.5%]" onPointerLeave={() => onPoint(null)}>
      <span aria-hidden="true" className="absolute inset-x-0 top-[calc(50%-10px)] h-px bg-line" />
      {days.map((d) => {
        const lean = d.overallScore;
        const reach = Math.max(8, (Math.abs(lean) / strongest) * 48);
        const kind = dayKind(d.overallScore);
        const isToday = d.date === today;
        return (
          <div key={d.date} className="relative flex min-w-0 flex-1 flex-col items-center" onPointerEnter={() => onPoint(d.date)} title={`${shortDay(d.date)} · ${d.overallLabel}`}>
            <div className="relative w-full flex-1">
              <span
                data-bar
                className={cn(
                  'absolute inset-x-[14%] rounded-full transition-[filter] duration-200 hover:brightness-110',
                  lean >= 0 ? 'bottom-1/2 origin-bottom' : 'top-1/2 origin-top',
                  BAR[kind],
                  isToday && 'outline outline-2 outline-offset-2 outline-violet',
                )}
                style={{ height: `${reach}%` }}
              />
            </div>
            <span className={cn('mt-1.5 text-[13px] font-semibold leading-none', isToday ? 'text-violet-ink' : 'text-ink-muted')}>{weekdayOf(d.date).charAt(0)}</span>
          </div>
        );
      })}
    </div>
  );
}

function WellbeingFace({ data, faceId }: { data: DayData; faceId: string }) {
  const { lunar } = data;
  if (!data.subscribed) {
    return <LockedFace id="wellbeing" faceId={faceId} title="Care for today" text="A reflection from your transits and one thing to do, with Pro." />;
  }
  return (
    <Face surface="vellum" faceId={faceId}>
      <Head id="wellbeing" />
      <div className="mt-auto flex items-end justify-between gap-4">
        <div className="flex min-w-0 flex-col gap-1.5">
          <p className="text-[14px] font-semibold text-violet-ink">{moonName(lunar.phase)}</p>
          <p className="font-display text-[length:clamp(1.4rem,6.5cqw,2.4rem)] leading-[1.05] text-ink">{lunar.title}</p>
          <p className="line-clamp-2 text-[14px] leading-snug text-ink-2">{lunar.action}</p>
        </div>
        <MoonDisc angle={lunar.angle} size={72} lit="#f2d98a" dark="#e4def5" ring="#d6cdef" className="size-[19cqw] shrink-0" />
      </div>
    </Face>
  );
}

function MoonFace({ data, faceId }: { data: DayData; faceId: string }) {
  const { lunar } = data;
  return (
    <Face surface="night" faceId={faceId}>
      <Head id="moon" night />
      <div className="flex min-h-0 flex-1 items-center justify-center py-1.5">
        <MoonDisc angle={lunar.angle} size={96} lit="#eee8fb" dark="#31285a" maria="#ddd5f1" className="size-[36cqw]" label={`The Moon today, ${lunar.illumination}% lit`} />
      </div>
      <p className="text-[14px] font-semibold leading-tight text-night-ink">{moonName(lunar.phase)}</p>
      <p className="text-[14px] leading-tight text-night-ink-2">
        <Count key={lunar.illumination} value={lunar.illumination} />% lit
      </p>
    </Face>
  );
}

/** A Pro widget as a member without Pro sees it: what it reads, and the way to it. */
function LockedFace({ id, faceId, title, text }: { id: WidgetId; faceId: string; title: string; text: string }) {
  return (
    <Face surface="rest" faceId={faceId}>
      <Head id={id} aside={<span className="shrink-0 rounded-full bg-violet-wash px-2.5 py-0.5 text-[13px] font-semibold text-violet-ink">Pro</span>} />
      <div className="mt-auto flex items-end justify-between gap-4">
        <div className="flex min-w-0 flex-col gap-1.5">
          <p className="font-display text-[length:clamp(1.4rem,6.5cqw,2.4rem)] leading-[1.05] text-ink">{title}</p>
          <p className="line-clamp-2 text-[14px] leading-snug text-ink-2">{text}</p>
        </div>
        <Icon name="lock" size={28} className="shrink-0 text-violet-ink" />
      </div>
    </Face>
  );
}

function PlaceFace({ data, faceId }: { data: DayData; faceId: string }) {
  if (!data.subscribed) {
    return <LockedFace id="place" faceId={faceId} title="What this place brings you" text="Your astro map read for where you are now, with Pro." />;
  }
  return <PlaceNowFace data={data} faceId={faceId} />;
}

/** Where the member is, read on their astro map: the top of the map's own reading of that place. */
function PlaceNowFace({ data, faceId }: { data: DayData; faceId: string }) {
  const { here, retry } = useHere(data.birth, data.settled);
  return (
    <Face surface="vellum" faceId={faceId}>
      <Head id="place" />
      {here.state === 'read' ? <PlaceRead here={here} /> : <PlaceWaiting here={here} retry={retry} />}
    </Face>
  );
}

function PlaceName({ here }: { here: Extract<Here, { at: unknown }> }) {
  return (
    <p className="line-clamp-2 font-display text-[length:clamp(1.6rem,9.5cqw,3rem)] leading-[1.04] text-ink">
      {here.town ?? formatPlace(here.at.latitude, here.at.longitude)}
    </p>
  );
}

function PlaceWaiting({ here, retry }: { here: Exclude<Here, { state: 'read' }>; retry: () => void }) {
  const again = (
    <Button variant="text" size="sm" icon="refresh" onClick={retry} className="pointer-events-auto relative z-[2] -ml-2 self-start">
      Try again
    </Button>
  );
  switch (here.state) {
    case 'locating':
      return (
        <div className="mt-auto flex flex-col gap-3">
          <p className="text-[15px] text-ink-2">Finding where you are</p>
          <SkeletonText lines={3} />
        </div>
      );
    case 'off':
      return (
        <div className="my-auto flex flex-col gap-2">
          <Icon name="map" size={36} className="mb-2 text-violet-ink" />
          <p className="font-display text-[length:clamp(1.3rem,7cqw,2rem)] leading-[1.08] text-ink">Location is off</p>
          <p className="text-[14px] leading-snug text-ink-2">Open the map to explore any place. For a reading here, allow location access in your browser.</p>
          {again}
        </div>
      );
    case 'lost':
      return (
        <div className="mt-auto flex flex-col gap-2">
          <p className="font-display text-[length:clamp(1.3rem,7cqw,2rem)] leading-[1.08] text-ink">Your position could not be found</p>
          {again}
        </div>
      );
    case 'reading':
      return (
        <>
          <div className="mt-2">
            <PlaceName here={here} />
          </div>
          <SkeletonText lines={4} className="mt-auto" />
        </>
      );
    case 'failed':
      return (
        <>
          <div className="mt-2">
            <PlaceName here={here} />
          </div>
          <div className="mt-auto flex flex-col gap-2">
            <p className="text-[14px] leading-snug text-ink-2">The reading of this place did not load.</p>
            {again}
          </div>
        </>
      );
  }
}

/** How strongly a line reaches the place, in the map's words. */
const BAND: Record<ZoneBand, string> = { line: 'On the line', zone: 'In its zone', edge: 'Zone edge' };

function PlaceRead({ here }: { here: Extract<Here, { state: 'read' }> }) {
  const { place } = here;
  return (
    <>
      <div className="mt-2 flex flex-col gap-3">
        <PlaceName here={here} />
        {place.reaching.length > 0 ? (
          // The map's "Your lines here": the nearest three on a wide widget, the nearest one on a narrow one.
          <ul aria-label="Your lines here" className="flex flex-col gap-1.5">
            {place.reaching.slice(0, 3).map((line, i) => (
              <li key={`${line.planet} ${line.lineType}`} className={cn('flex min-w-0 items-center gap-2 text-[14px] leading-snug @[25rem]:text-[15px]', i > 0 && '@max-[25rem]:hidden')}>
                <PlanetGlyph name={line.planet} size={16} strokeWidth={1.6} title="" className="shrink-0 text-violet-ink" />
                <span className="shrink-0 font-semibold text-ink">
                  {line.planet} {line.lineType}
                </span>
                <span className="min-w-0 truncate text-ink-2">
                  {BAND[line.band]}, {formatKm(line.km)}
                </span>
                <Meter value={line.strength * 100} className="ml-auto h-1.5 w-16 shrink-0 @max-[25rem]:hidden" />
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-[14px] leading-snug text-ink-2">No line of yours reaches here</p>
        )}
      </div>
      <div className="mt-auto pt-4">
        {place.reaching.length === 0 ? (
          <p className="text-[14px] leading-snug text-ink-2">
            {place.nearest
              ? `The nearest, your ${place.nearest.planet} ${place.nearest.lineType} line, is ${formatKm(place.nearest.km)} away, so your chart works here as it does anywhere.`
              : 'Your chart works here as it does anywhere.'}
          </p>
        ) : place.themesReady ? (
          <div className="grid gap-x-6 gap-y-3 @[25rem]:grid-cols-2">
            <PlaceColumn kind="good" themes={place.good} />
            <PlaceColumn kind="caution" themes={place.caution} />
          </div>
        ) : (
          <p className="text-[14px] leading-snug text-ink-2">Your personal reading of these lines did not load. Open the map to try again.</p>
        )}
      </div>
    </>
  );
}

/** The map's own columns: what the place is good for, and what to watch for there. */
function PlaceColumn({ kind, themes }: { kind: 'good' | 'caution'; themes: readonly PlaceTheme[] }) {
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      <StateLabel kind={kind === 'good' ? 'flow' : 'test'} className="text-[14px]">
        {kind === 'good' ? 'Here, good for' : 'Here, watch for'}
      </StateLabel>
      {themes.length === 0 ? (
        <p className="text-[14px] leading-snug text-ink-muted">
          {kind === 'good' ? 'No area of life is singled out for the better here.' : 'Nothing here stands out as a risk for you.'}
        </p>
      ) : (
        <ul className="flex flex-col gap-1 @[25rem]:gap-2">
          {themes.map((theme) => (
            <li key={theme.id} className="flex min-w-0 flex-col">
              <p className="flex min-w-0 items-baseline justify-between gap-3">
                <span className="truncate text-[15px] font-semibold text-ink @[25rem]:text-[16px]">{themeLabel(theme.id)}</span>
                <span className={cn('shrink-0 text-[13px] font-semibold', kind === 'good' ? 'text-gold-ink' : 'text-rose-ink')}>{theme.level}</span>
              </p>
              <p className="truncate text-[13px] leading-snug text-ink-muted @max-[25rem]:hidden">from {theme.from.join(', ')}</p>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
