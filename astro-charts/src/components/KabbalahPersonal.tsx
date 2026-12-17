import { useId, useMemo, useState, type ReactNode } from 'react';
import { calculateNatalChart, getCurrentTransits, getSignFromLongitude, getZodiacMode, setZodiacMode } from '../utils/astrology';
import type { NatalChart } from '../utils/astrology';
import {
  birthHourAnalysis, hebrewBirth, readChannels, treeBalance, fourWorlds, personalWeather, chartSignatures,
  dayDeep, hourDeep, monthDeep, treeDeep, worldsDeep, treeSummary, dignityOf, P_CHANNELS,
} from '../utils/kabbalah-personal';
import type { DeepDetail, WeatherItem } from '../utils/kabbalah-personal';
import { TreeOfLife } from './KabbalahTree';
import { AstroExplainModal } from './ui/AstroExplainModal';
import { PlanetGlyph } from './ui/Glyph';
import { birthInstant } from '../utils/birthData';
import { Button, Card, cn, Collapse, Disclosure, Mark, Meter, NightPanel, Panel, Section, capitalize, sentences, splitLead, tidy } from '../redesign/ui';

interface StoredBirth {
  date: string; time: string; timezoneOffset: number;
  latitude: number; longitude: number; location?: string;
}

function loadBirth(): { birthUTC: Date; lat: number; lon: number; location: string } | null {
  try {
    const raw = localStorage.getItem('astrocharts_birth_data');
    if (!raw) return null;
    const d = JSON.parse(raw) as StoredBirth;
    if (!d.date || !d.time || d.latitude === undefined) return null;
    return {
      birthUTC: birthInstant({ date: d.date, time: d.time, timezoneOffset: d.timezoneOffset ?? 0 }),
      lat: d.latitude, lon: d.longitude, location: d.location ?? '',
    };
  } catch { return null; }
}

// Hebrew script for the names the readings use.
const LETTER_GLYPH: Record<string, string> = {
  Heh: 'ה', Vav: 'ו', Zayin: 'ז', Chet: 'ח', Tet: 'ט', Yud: 'י', Lamed: 'ל', Nun: 'נ', Samekh: 'ס', Ayin: 'ע', Tzadi: 'צ', Kuf: 'ק',
};
const MONTH_HEBREW: Record<string, string> = {
  Nisan: 'ניסן', Iyar: 'אייר', Sivan: 'סיון', Tamuz: 'תמוז', Av: 'אב', Elul: 'אלול', Tishri: 'תשרי', Heshvan: 'חשון',
  Kislev: 'כסלו', Tevet: 'טבת', Shevat: 'שבט', Adar: 'אדר', 'Adar I': 'אדר א׳', 'Adar II': 'אדר ב׳',
};
const DAY_HEBREW = ['יום ראשון', 'יום שני', 'יום שלישי', 'יום רביעי', 'יום חמישי', 'יום שישי', 'שבת'];
const DAY_ORDINAL = ['first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh'];
const PLANET_HEBREW: Record<string, string> = { Saturn: 'שבתאי', Jupiter: 'צדק', Mars: 'מאדים', Sun: 'חמה', Venus: 'נוגה', Mercury: 'כוכב', Moon: 'לבנה' };
/** What each Hebrew planet name means. */
const PLANET_NAME_MEANING: Record<string, string> = {
  Saturn: 'the Shabbat star', Jupiter: 'righteousness', Mars: 'the red one', Sun: 'the warm one', Venus: 'brightness', Mercury: 'the star', Moon: 'the white one',
};
const WORLD_OF: Record<string, string> = { Fire: 'Atzilut', Water: 'Beriah', Air: 'Yetzirah', Earth: 'Assiyah' };
const PLANETS = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn'];

/** Every deep reading opens in the same sheet, with its copy tidied. */
function tidyDeep(deep: DeepDetail, extra: Array<{ head: string; body: string }> = []): DeepDetail {
  return {
    title: tidy(deep.title),
    subtitle: tidy(deep.subtitle),
    sections: [...extra, ...deep.sections].filter((s) => s.body).map((s) => ({ head: tidy(s.head), body: tidy(s.body) })),
  };
}

/** One sentence for the Today panel, from the balance of today's contacts. */
function todayLead(items: WeatherItem[]): string {
  if (!items.length) return 'A quiet sky over your chart today.';
  const cross = items.find((i) => i.title.startsWith('Crosscurrent'));
  if (cross) {
    return cross.impact === 'flowing'
      ? 'Relief and pressure in the same week, leaning toward the blessing.'
      : 'Relief and pressure in the same week. Take the support, respect the audit.';
  }
  const flowing = items.filter((i) => i.impact === 'flowing').length;
  const testing = items.length - flowing;
  if (!testing) return 'A supported stretch: the sky is working with your chart.';
  if (!flowing) return 'A stretch of pressure. Go slowly and double-check what matters.';
  return flowing > testing ? 'More support than pressure right now.' : flowing < testing ? 'More pressure than support right now.' : 'Support and pressure in equal measure.';
}

/** The small tree in the Today panel: which of your channels the sky touches. */
function SkyTree({ touched }: { touched: Record<string, 'flowing' | 'testing'> }) {
  const v = 46;
  const a = 42;
  const r = 9;
  const x0 = 130;
  const y0 = 22;
  const W = 260;
  const H = y0 + 4 * v + r + 14;
  const nodes: Array<[string, number, number, string | null]> = [
    ['keter', 0, 0, null], ['chokhmah', 1, 0.5, null], ['binah', -1, 0.5, 'Saturn'], ['chesed', 1, 1.5, 'Jupiter'],
    ['gevurah', -1, 1.5, 'Mars'], ['tiferet', 0, 2, 'Sun'], ['netzach', 1, 2.5, 'Venus'], ['hod', -1, 2.5, 'Mercury'],
    ['yesod', 0, 3, 'Moon'], ['malkhut', 0, 4, null],
  ];
  const at = Object.fromEntries(nodes.map(([key, col, row]) => [key, { x: x0 + col * a, y: y0 + row * v }]));
  const paths: Array<[string, string]> = [
    ['keter', 'chokhmah'], ['keter', 'binah'], ['keter', 'tiferet'], ['chokhmah', 'binah'], ['chokhmah', 'tiferet'], ['chokhmah', 'chesed'],
    ['binah', 'tiferet'], ['binah', 'gevurah'], ['chesed', 'gevurah'], ['chesed', 'tiferet'], ['chesed', 'netzach'], ['gevurah', 'tiferet'],
    ['gevurah', 'hod'], ['tiferet', 'netzach'], ['tiferet', 'hod'], ['tiferet', 'yesod'], ['netzach', 'hod'], ['netzach', 'yesod'],
    ['netzach', 'malkhut'], ['hod', 'yesod'], ['hod', 'malkhut'], ['yesod', 'malkhut'],
  ];
  return (
    <figure className="m-0 flex flex-col items-center gap-4 pt-2">
      <svg viewBox={`0 0 ${W} ${H}`} width={W} height={H} fill="none" aria-hidden="true" className="max-w-full">
        <path d={paths.map(([p, q]) => `M${at[p].x} ${at[p].y}L${at[q].x} ${at[q].y}`).join('')} stroke="#40366f" strokeWidth={1.3} strokeLinecap="round" />
        {nodes.map(([key, col, , planet]) => {
          const { x, y } = at[key];
          const t = planet ? touched[planet] : undefined;
          return (
            <g key={key}>
              {t === 'flowing' ? (
                <circle cx={x} cy={y} r={r} fill="#f2c14e" stroke="#f2c14e" strokeWidth={2} />
              ) : t === 'testing' ? (
                <circle cx={x} cy={y} r={r - 1} fill="#1b1533" stroke="#ff94a5" strokeWidth={2.5} />
              ) : (
                <circle cx={x} cy={y} r={r - 0.5} fill="#1b1533" stroke="#5d5296" strokeWidth={1.5} />
              )}
              {t && planet && (
                <text
                  x={col < 0 ? x - r - 8 : x + r + 8}
                  y={y}
                  textAnchor={col < 0 ? 'end' : 'start'}
                  dominantBaseline="central"
                  fontSize={13}
                  fontWeight={600}
                  fill={t === 'flowing' ? '#f2c14e' : '#ff9aaa'}
                >
                  {planet}
                </text>
              )}
            </g>
          );
        })}
      </svg>
      <figcaption className="max-w-[22ch] text-center text-[14px] leading-snug text-night-muted">The channels the sky touches today</figcaption>
    </figure>
  );
}

/** A card in a row of three: label, a short title, a fixed visual slot, the takeaway, one action. */
function RowCard({ label, aside, title, sub, visual, children, onMore, moreLabel = 'Read more' }: {
  label: string;
  aside?: ReactNode;
  title: string;
  sub?: string;
  visual?: ReactNode;
  children: ReactNode;
  onMore?: () => void;
  moreLabel?: string;
}) {
  return (
    <Card className="flex w-[300px] shrink-0 snap-start flex-col gap-3.5 pb-3 md:w-auto md:pb-4">
      <div className="flex min-h-[30px] items-center justify-between gap-3.5">
        <p className="text-[15px] font-semibold text-violet-ink">{label}</p>
        {aside}
      </div>
      <div className="flex flex-col gap-1.5">
        <h3 className="font-display text-[30px] leading-[1.04] text-ink md:text-[36px]">{title}</h3>
        {sub && <p className="text-[15px] text-ink-muted">{sub}</p>}
      </div>
      {visual && <div className="flex h-[150px] flex-col justify-start gap-3 pt-1.5">{visual}</div>}
      <div className="text-[17px] leading-[1.58] text-ink-soft">{children}</div>
      {onMore && (
        <div className="mt-auto">
          <Button variant="text" iconEnd="chevronRight" onClick={onMore} aria-haspopup="dialog">
            {moreLabel}
          </Button>
        </div>
      )}
    </Card>
  );
}

/** Three cards: a grid on desktop, a swipeable row on phones. */
function RowOfThree({ children, count }: { children: ReactNode; count: number }) {
  return (
    <div
      className={cn(
        'rd-noscrollbar -mx-4 flex snap-x snap-mandatory scroll-px-4 items-stretch gap-3 overflow-x-auto px-4 pb-3.5 pt-0.5 md:mx-0 md:grid md:gap-5 md:overflow-visible md:p-0',
        count >= 3 ? 'md:grid-cols-3' : count === 2 ? 'md:grid-cols-2' : 'md:grid-cols-1',
      )}
    >
      {children}
    </div>
  );
}

function Dots({ filled, total, size = 'size-[9px]' }: { filled: number; total: number; size?: string }) {
  return (
    <span className="flex items-center gap-1" aria-hidden="true">
      {Array.from({ length: total }, (_, i) => (
        <span key={i} className={cn('shrink-0 rounded-full', size, i < filled ? 'bg-violet' : 'border-[1.5px] border-[#cfc6ea]')} />
      ))}
    </span>
  );
}

export function KabbalahPersonal({ onCreateChart }: { onCreateChart?: () => void }) {
  const [deep, setDeep] = useState<DeepDetail | null>(null);
  const [fullToday, setFullToday] = useState(false);
  const [storyOpen, setStoryOpen] = useState(false);
  const todayId = useId();
  // Kabbalistic reading is tropical by doctrine: compute with the zodiac mode
  // pinned to western regardless of the display toggle, then restore.
  const data = useMemo(() => {
    const birth = loadBirth();
    if (!birth) return null;
    const saved = getZodiacMode();
    let chart: NatalChart;
    let transits: ReturnType<typeof getCurrentTransits>;
    try {
      setZodiacMode('western');
      chart = calculateNatalChart(birth.birthUTC, birth.lat, birth.lon);
      transits = getCurrentTransits();
    } finally {
      setZodiacMode(saved);
    }
    return {
      birth,
      chart,
      hour: birthHourAnalysis(birth.birthUTC, birth.lat, birth.lon),
      heb: hebrewBirth(birth.birthUTC),
      channels: readChannels(chart),
      signatures: chartSignatures(chart),
      tree: treeBalance(chart),
      worlds: fourWorlds(chart),
      weather: personalWeather(chart, transits),
    };
  }, []);

  if (!data) {
    return (
      <Panel data-settle className="flex flex-col items-start gap-5">
        <h2 className="max-w-[24ch] font-display text-[30px] leading-tight text-ink md:text-[40px]">Your Kabbalah reading starts with your birth chart</h2>
        <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2">
          Add your birth date, time and place once. Your letter, your tree and today&apos;s weather are drawn from it.
        </p>
        {onCreateChart && (
          <Button icon="natal" onClick={onCreateChart}>
            Create your natal chart
          </Button>
        )}
      </Panel>
    );
  }

  const { chart, hour, heb, channels, signatures, tree, worlds, weather } = data;
  const { hourRuler, hourTrait, dayTrait } = hour;
  const ascSign = getSignFromLongitude(chart.ascendant).sign;
  const planets = { Sun: chart.sun, Moon: chart.moon, Mercury: chart.mercury, Venus: chart.venus, Mars: chart.mars, Jupiter: chart.jupiter, Saturn: chart.saturn };

  // The header: the day's epithet, the birth facts and the month's letter.
  const [epithet, ...dayRest] = dayTrait.trait.split(' — ');
  const dayText = capitalize(tidy(dayRest.join(' — ')));
  const letter = heb.table ? LETTER_GLYPH[heb.table.letter] : null;
  const born = `Born on a ${dayTrait.day}${hourRuler ? `, in the hour of ${hourRuler}` : ''}, on ${heb.formatted}. ${ascSign} rising.`;

  const hourText = hourTrait ? tidy(hourTrait.replace(/^Born in the hour of [^:]+:\s*/, '')) : '';
  const hourLead = hourText ? splitLead(capitalize(hourText), 2) : null;
  const monthPara = heb.table
    ? `Your Hebrew birth month carries the letter ${heb.table.letter} and the faculty of ${heb.table.faculty} (Sefer Yetzirah, GRA 5:7–10), under the banner of ${heb.table.tribe} (Arizal's ordering). The month's faculty is the sense through which your tikkun works: where refinement happens for those born under it.`
    : '';

  // Today: the strongest live contacts to your seven channels.
  const touched: Record<string, 'flowing' | 'testing'> = {};
  for (const w of weather) if (w.target && !touched[w.target]) touched[w.target] = w.impact;
  const now = new Date();
  const todayDate = now.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).replace(',', '');
  const todayHebrew = new Intl.DateTimeFormat('en-u-ca-hebrew', { day: 'numeric', month: 'long', year: 'numeric' }).format(now);
  const shownToday = weather.slice(0, 3);
  const moreToday = weather.slice(3);

  const todayItem = (w: WeatherItem, i: number) => {
    const { lead, rest } = splitLead(tidy(w.body));
    const title = w.title.replace(/\s*\(orb [^)]*\)/, '');
    const ch = w.target ? P_CHANNELS[w.target] : null;
    const meta = [ch ? `${w.target}, ${ch.sefirah}` : '', w.orb !== undefined ? `orb ${w.orb.toFixed(1)}°` : '', w.areas.map(capitalize).join(', ')].filter(Boolean).join(' · ');
    return (
      <li key={`${w.title}-${i}`} className="flex flex-col gap-2 rounded-[18px] bg-night-2 p-[18px] md:grid md:grid-cols-[104px_minmax(0,1fr)] md:items-start md:gap-x-5 md:rounded-[20px] md:px-[22px] md:py-5">
        <p className={cn('flex items-center gap-2 pt-0.5 text-[15px] font-semibold', w.impact === 'flowing' ? 'text-gold-bright' : 'text-rose-bright')}>
          <Mark kind={w.impact === 'flowing' ? 'flow' : 'test'} tone="night" />
          {w.impact === 'flowing' ? 'Flowing' : 'Testing'}
        </p>
        <div className="flex min-w-0 flex-col gap-1.5">
          <h3 className="text-[19px] font-semibold leading-snug text-night-ink">{title}</h3>
          <p className="text-[16px] leading-[1.55] text-night-ink-2">{lead}</p>
          {rest && (
            <Collapse open={fullToday}>
              <p className="pb-1 text-[16px] leading-[1.55] text-night-ink-2">{rest}</p>
            </Collapse>
          )}
          {meta && <p className="text-[14px] text-night-muted">{meta}</p>}
        </div>
      </li>
    );
  };

  // The shape of the chart: dignities first, then the house patterns.
  const rank = (title: string) => (title === 'Working in exile' ? 0 : title === 'Standing in strength' ? 1 : 2);
  const ordered = [...signatures].sort((x, y) => rank(x.title) - rank(y.title));
  const leadSig = ordered[0];
  const dignityLed = leadSig && rank(leadSig.title) < 2;
  const dignities = PLANETS.map((name) => ({ name, sign: planets[name as keyof typeof planets].sign, d: dignityOf(name, planets[name as keyof typeof planets].sign) })).filter((x) => x.d.kind);
  const houseKinds = [
    { name: 'Angular', n: PLANETS.filter((p) => [1, 4, 7, 10].includes(planets[p as keyof typeof planets].house)).length },
    { name: 'Succedent', n: PLANETS.filter((p) => [2, 5, 8, 11].includes(planets[p as keyof typeof planets].house)).length },
    { name: 'Cadent', n: PLANETS.filter((p) => [3, 6, 9, 12].includes(planets[p as keyof typeof planets].house)).length },
  ];
  const sigText = leadSig ? (dignityLed ? sentences(tidy(leadSig.body))[1] ?? splitLead(tidy(leadSig.body)).lead : splitLead(tidy(leadSig.body)).lead) : '';

  const total = tree.mercy + tree.severity + tree.middle || 1;
  const pct = (v: number) => Math.round((v / total) * 100);
  const heavy = tree.severity >= tree.mercy && tree.severity >= tree.middle ? 'severity' : tree.mercy >= tree.middle ? 'mercy' : 'middle';
  const balanceTitle = heavy === 'severity' ? 'Built for structure' : heavy === 'mercy' ? 'Built for giving' : 'Built for balance';
  const balanceText = splitLead(capitalize(tidy(tree.reading.replace(/^In plain words:\s*/, '')))).lead;

  const worldsTitle = worlds.dominants.length === 1 ? `Living in ${worlds.dominants[0]}` : worlds.dominants.length === 2 ? `Between ${worlds.dominants[0]} and ${worlds.dominants[1]}` : 'Spread across the worlds';
  const worldsText = splitLead(tidy(worlds.reading)).lead;

  // The plain-words story, grouped under its own headings.
  const story: Array<{ head: string | null; paras: string[] }> = [];
  for (const sec of treeSummary({ chart, channels, tree, worlds, hour, heb })) {
    if (sec.head || !story.length) story.push({ head: sec.head, paras: [tidy(sec.body)] });
    else story[story.length - 1].paras.push(tidy(sec.body));
  }
  const storyShown = story.slice(0, 3);
  const storyMore = story.slice(3);
  const storyHasMore = storyMore.length > 0 || storyShown.some((g) => g.paras.length > 1 || sentences(g.paras[0]).length > 2);
  const storyRow = (g: { head: string | null; paras: string[] }, i: number) => {
    const { lead, rest } = splitLead(g.paras[0], 2);
    const more = [rest, ...g.paras.slice(1)].filter(Boolean);
    return (
      <div key={i} className="flex flex-col gap-2 md:grid md:grid-cols-[260px_minmax(0,1fr)] md:items-baseline md:gap-x-12">
        <h3 className="font-display text-[25px] leading-[1.15] text-ink md:text-[30px]">{g.head ?? 'Your tree at a glance'}</h3>
        <div className="flex min-w-0 max-w-[62ch] flex-col">
          <p className="text-[17px] leading-[1.6] text-ink-soft">{lead}</p>
          {more.length > 0 && (
            <Collapse open={storyOpen}>
              <div className="flex flex-col gap-3 pt-3">
                {more.map((p, j) => (
                  <p key={j} className="text-[17px] leading-[1.6] text-ink-soft">{p}</p>
                ))}
              </div>
            </Collapse>
          )}
        </div>
      </div>
    );
  };

  const sources = [
    'Talmud, Shabbat 156a: the day of the week (R. Yehoshua ben Levi) and the planetary hour (R. Chanina), with Rashi.',
    'Sefer Yetzirah, GRA version 5:7–10: the letter and faculty of each Hebrew month. The Arizal: the ordering of the tribes by month.',
    "Ibn Ezra (Reshit Hokhmah 5): a benefic's touch is fortune by conjunction, sextile, square or trine; a malefic's is trial by any contact.",
    'Mishpetei ha-Mazzalot 41: the cancellation pairs, Jupiter against Saturn and Venus against Mars.',
    "Tree layout: the 22 paths in Kircher's arrangement, used for layout only. The letters in the readings follow the GRA Sefer Yetzirah, not Golden Dawn or tarot attributions. The pillars are tinted by your chart's balance.",
    'Balance: each classical planet counts one point, plus half a point for every aspect it makes. Four worlds: element weight of the seven planets, the Sun and Moon counted twice; Fire to Atzilut, Water to Beriah, Air to Yetzirah, Earth to Assiyah.',
    tidy(hour.approx),
    'Tropical zodiac throughout; Swiss Ephemeris positions.',
    "\"Ein mazal l'Yisrael\" (Shabbat 156a): the sugya's own conclusion is that merit and tzedakah override the decree. R. Akiva's daughter was saved from the fated snake by an act of charity. Read this chart as a map of the vessel you were given, not a sentence.",
    'Shabbat 156a debates whether Israel is subject to astrological influence. It does not establish a formula for asset returns.',
  ];

  return (
    <>
      <header data-settle className="flex flex-wrap items-end gap-x-10 gap-y-4 md:items-center">
        {letter && heb.table && (
          <figure className="m-0 flex shrink-0 flex-col items-center gap-3">
            <span lang="he" dir="rtl" className="font-hebrew text-[108px] font-medium leading-[0.8] text-violet md:text-[172px]">
              {letter}
            </span>
            <figcaption className="whitespace-nowrap text-[14px] text-ink-muted">Your letter, {heb.table.letter}</figcaption>
          </figure>
        )}
        <div className="flex min-w-0 flex-1 basis-[420px] flex-col gap-4">
          <h1 className="font-display text-[34px] leading-[1.06] text-ink [text-wrap:balance] md:text-[64px] md:leading-[1.03]">{epithet}.</h1>
          <p className="max-w-[52ch] text-[18px] leading-normal text-ink-2 [text-wrap:pretty] md:text-[21px]">{born}</p>
        </div>
      </header>

      <Section title="Who the day made you" description="Three stamps from the moment you were born, read through the Talmud and Sefer Yetzirah.">
        <RowOfThree count={1 + (hourRuler ? 1 : 0) + (heb.table ? 1 : 0)}>
          <RowCard
            label="Day"
            aside={<span lang="he" dir="rtl" className="font-hebrew text-[26px] font-medium leading-none text-ink-muted">{DAY_HEBREW[hour.weekday]}</span>}
            title={dayTrait.day}
            sub={`${dayTrait.hebrew}, the ${DAY_ORDINAL[hour.weekday]} day`}
            onMore={() => setDeep(tidyDeep(dayDeep(hour.weekday)))}
          >
            {dayText}
          </RowCard>
          {hourRuler && hourLead && (
            <RowCard
              label="Hour"
              aside={<span lang="he" dir="rtl" className="font-hebrew text-[26px] font-medium leading-none text-ink-muted">{PLANET_HEBREW[hourRuler]}</span>}
              title={hourRuler}
              sub={`${P_CHANNELS[hourRuler].hebrew}, ${PLANET_NAME_MEANING[hourRuler]}`}
              onMore={() => setDeep(tidyDeep(hourDeep(hourRuler, hour.approx), [{ head: 'Your hour', body: hourText }]))}
            >
              {hourLead.lead}
            </RowCard>
          )}
          {heb.table && (
            <RowCard
              label="Month"
              aside={<span lang="he" dir="rtl" className="font-hebrew text-[26px] font-medium leading-none text-ink-muted">{MONTH_HEBREW[heb.month] ?? ''}</span>}
              title={heb.month}
              sub={`Mazal ${heb.table.mazal}, ${heb.table.sign}`}
              onMore={() => setDeep(tidyDeep(monthDeep(heb), [{ head: 'Your month', body: monthPara }]))}
            >
              The letter {heb.table.letter}, the faculty of {heb.table.faculty}, the banner of {heb.table.tribe}. Your refinement works through {heb.table.faculty}.
            </RowCard>
          )}
        </RowOfThree>
      </Section>

      <section data-settle aria-labelledby={`${todayId}-h`}>
        <NightPanel>
          <div className="grid grid-cols-1 gap-8 lg:grid-cols-[260px_minmax(0,1fr)] lg:gap-14">
            <div className="hidden lg:block">
              <SkyTree touched={touched} />
            </div>
            <div className="flex min-w-0 flex-col gap-6">
              <div className="flex flex-wrap items-baseline gap-x-5 gap-y-1.5">
                <h2 id={`${todayId}-h`} className="font-display text-[30px] leading-[1.08] text-night-ink md:text-[42px]">Today</h2>
                <p className="text-[16px] text-night-ink-2">
                  {todayDate} · {todayHebrew}
                </p>
              </div>
              <p className="max-w-[36ch] font-display text-[25px] italic leading-[1.22] text-night-ink [text-wrap:balance] md:text-[31px]">{todayLead(weather)}</p>
              {weather.length > 0 && (
                <div className="flex flex-col gap-3">
                  <ul className="m-0 flex list-none flex-col gap-3 p-0">{shownToday.map(todayItem)}</ul>
                  {moreToday.length > 0 && (
                    <Collapse open={fullToday}>
                      <ul className="m-0 flex list-none flex-col gap-3 p-0">{moreToday.map(todayItem)}</ul>
                    </Collapse>
                  )}
                </div>
              )}
              {weather.length > 0 && (
                <Button
                  variant="textNight"
                  chevron
                  aria-expanded={fullToday}
                  onClick={() => setFullToday((v) => !v)}
                  className="self-start"
                >
                  {fullToday ? 'Show less' : moreToday.length ? `Read the full forecast, ${weather.length} contacts` : 'Read the full forecast'}
                </Button>
              )}
            </div>
          </div>
        </NightPanel>
      </section>

      <Section title="Your tree of life" description="Each circle is a sefirah, a station life-force passes through. Your seven planets live in seven of them. Tap one to read it.">
        <Panel className="md:px-12 md:py-11">
          <TreeOfLife chart={chart} channels={channels} tree={tree} />
        </Panel>
      </Section>

      <Section title="The shape of your chart" description="Patterns no single planet shows.">
        <RowOfThree count={leadSig ? 3 : 2}>
          {leadSig && (
            <RowCard
              label={ordered.length > 1 ? `Patterns · ${ordered.length}` : 'Pattern'}
              title={tidy(leadSig.title).split(':')[0]}
              visual={
                dignityLed ? (
                  <>
                    {dignities.slice(0, 4).map((x) => {
                      const exile = x.d.kind === 'detriment' || x.d.kind === 'fall';
                      return (
                        <p key={x.name} className="grid grid-cols-[22px_minmax(0,1fr)_auto] items-center gap-2.5 text-[16px] text-ink">
                          <PlanetGlyph name={x.name} size={18} className={exile ? 'text-rose-ink' : 'text-gold-ink'} title="" />
                          <span>{x.name} in {x.sign}</span>
                          <span className={cn('text-[14px]', exile ? 'text-rose-ink' : 'text-gold-ink')}>{x.d.kind === 'domicile' ? 'own sign' : x.d.kind}</span>
                        </p>
                      );
                    })}
                    {dignities.length > 4 && <p className="text-[14px] text-ink-muted">and {dignities.length - 4} more</p>}
                  </>
                ) : (
                  houseKinds.map((k) => (
                    <p key={k.name} className="grid grid-cols-[88px_minmax(0,1fr)_auto] items-center gap-3 text-[15px] text-ink">
                      <span className="font-semibold">{k.name}</span>
                      <Dots filled={k.n} total={7} />
                      <span className="tabular-nums text-ink-muted">{k.n}</span>
                    </p>
                  ))
                )
              }
              onMore={() =>
                setDeep({
                  title: 'The shape of your chart',
                  subtitle: ordered.map((s) => tidy(s.title).split(':')[0]).join(' · '),
                  sections: ordered.map((s) => ({ head: tidy(s.title), body: tidy(s.body) })),
                })
              }
            >
              {sigText}
            </RowCard>
          )}
          <RowCard
            label="Balance"
            title={balanceTitle}
            visual={
              <>
                {(
                  [
                    ['Structure', 'severity', 'rose'],
                    ['Middle', 'middle', 'violet'],
                    ['Giving', 'mercy', 'gold'],
                  ] as const
                ).map(([name, key, tone]) => (
                  <div key={key} className="flex flex-col gap-1.5">
                    <p className="flex items-baseline justify-between gap-2.5 text-[15px] text-ink">
                      <span className="flex items-center gap-2.5">
                        <span className="font-semibold">{name}</span>
                        <span className="flex items-center gap-1 text-ink-muted" aria-label={tree.byPillar[key].map((x) => x.planet).join(', ')}>
                          {tree.byPillar[key].map((x) => (
                            <PlanetGlyph key={x.planet} name={x.planet} size={13} title="" />
                          ))}
                        </span>
                      </span>
                      <span className="font-semibold tabular-nums">{pct(tree[key])}%</span>
                    </p>
                    <Meter value={pct(tree[key])} tone={tone} />
                  </div>
                ))}
              </>
            }
            onMore={() => setDeep(tidyDeep(treeDeep(tree)))}
          >
            {balanceText}
          </RowCard>
          <RowCard
            label="Four worlds"
            title={worldsTitle}
            visual={(['Fire', 'Water', 'Air', 'Earth'] as const).map((el) => (
              <p key={el} className="grid grid-cols-[48px_minmax(0,1fr)_auto] items-center gap-3 text-[15px] text-ink">
                <span className="font-semibold">{el}</span>
                <Dots filled={worlds.counts[el] ?? 0} total={9} size="size-[8px] md:size-[9px]" />
                <span className="text-ink-muted">{WORLD_OF[el]}</span>
              </p>
            ))}
            onMore={() => setDeep(tidyDeep(worldsDeep(worlds)))}
          >
            {worldsText}
          </RowCard>
        </RowOfThree>
      </Section>

      <Section title="Your tree, in plain words" description="Everything above, read as one story.">
        <Panel className="flex flex-col gap-8 md:gap-10 md:px-[52px] md:py-12">
          {storyShown.map(storyRow)}
          {storyMore.length > 0 && (
            <Collapse open={storyOpen}>
              <div className="flex flex-col gap-8 md:gap-10">{storyMore.map((g, i) => storyRow(g, i + 3))}</div>
            </Collapse>
          )}
          {storyHasMore && (
            <Button variant="text" chevron aria-expanded={storyOpen} onClick={() => setStoryOpen((v) => !v)} className="-my-3 self-start">
              {storyOpen ? 'Show less' : 'Read the whole story'}
            </Button>
          )}
          <p className="max-w-[44ch] font-display text-[22px] italic leading-[1.3] text-ink [text-wrap:balance] md:text-[25px]">
            Ein mazal l&apos;Yisrael: merit and charity outrank the decree. Read this as the vessel you were given.
          </p>
        </Panel>
      </Section>

      <Disclosure title="Sources and method" className="-mt-6 md:-mt-10">
        <ul className="m-0 flex max-w-[78ch] list-disc flex-col gap-2 pb-1 pl-5 pt-1 text-[15px] leading-[1.55] text-ink-2">
          {sources.map((s) => (
            <li key={s}>{s}</li>
          ))}
        </ul>
      </Disclosure>

      {deep && <AstroExplainModal title={deep.title} subtitle={deep.subtitle} sections={deep.sections} wide onClose={() => setDeep(null)} />}
    </>
  );
}
