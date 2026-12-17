// ═══════════════════════════════════════════════════════════════════════════
// WELLBEING (Pro). Four views under one page: Today (a gentle check-in under
// the night sky, the day's reflection, small acts of care), My patterns (natal
// themes), Journal (one question at a time, then the reading) and the lunar
// calendar. All four stay mounted and are hidden in turn, so an unsaved
// journal entry survives a switch of view.
// ═══════════════════════════════════════════════════════════════════════════
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import type { StoredBirthData } from '../utils/birthData';
import { getAuthToken, type DayLine } from '../utils/api';
import { JournalDailyReading } from './your-day/JournalDailyReading';
import { getZodiacMode } from '../utils/astrology';
import { dateKey, emptyEntry, HABITS, journalReflectionDate, journalSummary, localNoon, lunarDay, lunarMonth, natalReflections, personalChart, transitReflections, WELLNESS } from '../utils/wellbeing';
import type { JournalEntry, Reflection, SavedEntry } from '../utils/wellbeing';
import { deleteJournal, exportJournal, loadJournal, saveJournal } from '../utils/wellbeing-api';
import { WellbeingReading } from './WellbeingReading';
import { HermeticCalendar, HermeticJournal, HermeticToday } from './HermeticJournal';
import { AmountField, SleepDiaryFields, SleepDiaryPreview, SleepTimes } from './SleepDiaryFields';
import { PlanetGlyph, SignGlyph } from './ui/Glyph';
import {
  Button,
  Card,
  cn,
  DateWheels,
  Disclosure,
  Field,
  gsap,
  Icon,
  IconButton,
  Label,
  NightPanel,
  Page,
  PageHeader,
  ReadMore,
  reducedMotion,
  Section,
  Segmented,
  Sheet,
  Skeleton,
  SkeletonText,
  Stepper,
  Switch,
  TextArea,
  type StepDef,
} from '../redesign/ui';

type View = 'today' | 'patterns' | 'journal' | 'calendar';
const VIEWS: { value: View; label: ReactNode }[] = [
  { value: 'today', label: 'Today' },
  { value: 'patterns', label: <><span className="sm:hidden">Patterns</span><span className="hidden sm:inline">My patterns</span></> },
  { value: 'journal', label: 'Journal' },
  { value: 'calendar', label: <><span className="sm:hidden">Moon</span><span className="hidden sm:inline">Lunar calendar</span></> },
];

type Kind = 'wellbeing' | 'hermetic';
const KINDS: { value: Kind; label: ReactNode }[] = [
  { value: 'wellbeing', label: 'Wellbeing' },
  { value: 'hermetic', label: 'Hermetic' },
];
const CALENDARS: { value: Kind; label: ReactNode }[] = [
  { value: 'wellbeing', label: 'Lunar' },
  { value: 'hermetic', label: 'Hermetic' },
];
/** The journal last chosen, kept on this device only. */
function storedKind(): Kind {
  try {
    return localStorage.getItem('astradia.journal') === 'hermetic' ? 'hermetic' : 'wellbeing';
  } catch {
    return 'wellbeing';
  }
}

const longDate = (date: string) => localNoon(date).toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' });
const shortDate = (date: string) => localNoon(date).toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' });
const monthName = (month: string) => localNoon(`${month}-01`).toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
const message = (error: unknown) => (error instanceof Error ? error.message : 'Please try again.');
const shiftDate = (key: string, days: number) => {
  const d = localNoon(key);
  d.setDate(d.getDate() + days);
  return dateKey(d);
};
const timeZone = () => {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone;
  } catch {
    return 'your time zone';
  }
};

/**
 * A quiet cue for content swapped in place: a short rise, never a fade, so a
 * frame that stalls (a background tab) still shows everything at full strength.
 */
function riseIn(el: HTMLElement) {
  if (reducedMotion()) return;
  gsap.fromTo(el, { y: 10 }, { y: 0, duration: 0.45, ease: 'power3.out', clearProps: 'transform' });
}

/* ─── The Moon ─────────────────────────────────────────────────────────── */

/** On vellum and mist a full moon would vanish; a self-coloured rim keeps its shape. */
const LIGHT_RIM = '#cfc6ee';

/** Lunar seas, drawn faintly on the lit side of a large moon. */
const MARIA: [number, number, number, number][] = [
  [37, 33, 11, 9], [57, 34, 7, 6.5], [62, 47, 9, 7], [27, 52, 8, 15], [43, 66, 8, 6], [76, 40, 5, 4.5], [71, 58, 6, 8],
];

/** The lit part of the disc at a phase angle: the limb, then the terminator as a half-ellipse. */
function litPathFor(angle: number) {
  const waxing = angle <= 180;
  const cosine = Math.cos((angle * Math.PI) / 180);
  const outer = waxing ? 1 : 0;
  const inner = cosine >= 0 ? 1 - outer : outer;
  const radius = Math.max(0.001, Math.abs(cosine) * 44);
  return `M50 6 A44 44 0 0 ${outer} 50 94 A${radius} 44 0 0 ${inner} 50 6`;
}

/**
 * The Moon at a phase angle (0 new, 180 full; waxing lit on the right). The
 * default colours sit on light or night surfaces alike; `detail` adds the seas.
 */
export function MoonDisc({
  angle,
  size = 64,
  dark = '#2c2454',
  lit = '#f3effc',
  rim,
  detail = false,
}: {
  angle: number;
  size?: number;
  dark?: string;
  lit?: string;
  rim?: string;
  detail?: boolean;
}) {
  const clip = `moon-${useId().replace(/[^a-zA-Z0-9_-]/g, '')}`;
  const litPath = litPathFor(angle);
  return (
    <svg width={size} height={size} viewBox="0 0 100 100" aria-hidden="true" className="shrink-0">
      <circle cx="50" cy="50" r="44" fill={dark} />
      <path data-lit d={litPath} fill={lit} />
      {detail && (
        <>
          <defs>
            <clipPath id={clip}>
              <path data-lit d={litPath} />
            </clipPath>
            <filter id={`${clip}-soft`} x="-20%" y="-20%" width="140%" height="140%">
              <feGaussianBlur stdDeviation="1.6" />
            </filter>
          </defs>
          <g clipPath={`url(#${clip})`}>
            <g fill="#cfc6ea" opacity="0.42" filter={`url(#${clip}-soft)`}>
              {MARIA.map(([cx, cy, rx, ry], i) => (
                <ellipse key={i} cx={cx} cy={cy} rx={rx} ry={ry} />
              ))}
            </g>
          </g>
        </>
      )}
      {rim && <circle cx="50" cy="50" r="44" fill="none" stroke={rim} strokeWidth={size < 48 ? 3.5 : 1.4} />}
    </svg>
  );
}

/**
 * The large moon of the day: it waxes (or wanes) into today's phase as the
 * page opens. React draws the true phase; the tween only moves the light's edge
 * on the drawn paths, and always lands back on that phase.
 */
function SkyMoon({ angle, size }: { angle: number; size: number }) {
  const wrap = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const paths = wrap.current ? Array.from(wrap.current.querySelectorAll<SVGPathElement>('[data-lit]')) : [];
    if (!paths.length || reducedMotion()) return;
    const draw = (value: number) => paths.forEach((path) => path.setAttribute('d', litPathFor(value)));
    const proxy = { value: angle <= 180 ? Math.max(4, angle - 48) : Math.max(184, angle - 48) };
    draw(proxy.value);
    const tween = gsap.to(proxy, { value: angle, duration: 1.6, ease: 'power2.out', onUpdate: () => draw(proxy.value) });
    // If frames stop (a hidden tab), land on the true phase anyway.
    const fallback = window.setTimeout(() => tween.progress(1), 2600);
    return () => {
      tween.kill();
      window.clearTimeout(fallback);
      draw(angle);
    };
  }, [angle]);
  return (
    <span ref={wrap} className="block">
      <MoonDisc angle={angle} size={size} dark="#2e2559" lit="#f3effc" rim="#463c80" detail />
    </span>
  );
}

/* ─── A five-step scale drawn as the Moon filling ──────────────────────── */

/** Phase angles for the five levels: a thin crescent up to the full moon. */
const LEVEL_ANGLES = [41, 66, 90, 116, 180];
const MOOD_WORDS = ['Very low', 'Low', 'Okay', 'Good', 'Very good'];
const STRESS_WORDS = ['Very low', 'Low', 'Some', 'High', 'Very high'];
const ENERGY_WORDS = ['Very low', 'Low', 'Okay', 'High', 'Very high'];
const SLEEP_WORDS = ['Poor', 'Restless', 'Fair', 'Good', 'Restful'];

function LevelMoon({ level, size = 22, tone = 'light' }: { level: number; size?: number; tone?: 'light' | 'night' }) {
  return tone === 'night' ? (
    <MoonDisc angle={LEVEL_ANGLES[level - 1]} size={size} dark="#3a3168" lit="#f2c14e" />
  ) : (
    <MoonDisc angle={LEVEL_ANGLES[level - 1]} size={size} dark="#d8d0f2" lit="#5646d1" />
  );
}

function PhaseScale({
  label,
  words,
  value,
  onChange,
  tone = 'light',
}: {
  label: string;
  words: string[];
  value: number | null;
  onChange: (value: number | null) => void;
  tone?: 'light' | 'night';
}) {
  const night = tone === 'night';
  return (
    <div role="group" aria-label={label} className="grid grid-cols-5 gap-2 sm:gap-3">
      {words.map((word, i) => {
        const level = i + 1;
        const on = value === level;
        const colours = night
          ? on
            ? { dark: '#2a2150', lit: '#f2c14e' }
            : { dark: '#3d346d', lit: '#d3cbec' }
          : on
            ? { dark: '#cfc6f3', lit: '#3a2ca6' }
            : { dark: '#e2ddf4', lit: '#8f84c8' };
        return (
          <button
            key={word}
            type="button"
            aria-pressed={on}
            aria-label={`${label}: ${word}`}
            onClick={() => onChange(on ? null : level)}
            className={cn(
              'flex min-h-[96px] min-w-0 flex-col items-center justify-start gap-2.5 rounded-[16px] border px-1 pb-2.5 pt-4 text-center transition-colors duration-200',
              night
                ? on
                  ? 'border-gold-bright bg-night-3 text-gold-bright'
                  : 'border-night-line bg-night-2 text-night-ink-2 hover:border-[#5c5197] hover:text-night-ink'
                : on
                  ? 'border-violet bg-violet-wash text-ink'
                  : 'border-line-strong bg-vellum text-ink-2 hover:border-[#c4b9ec] hover:text-ink',
            )}
          >
            <MoonDisc angle={LEVEL_ANGLES[i]} size={32} {...colours} />
            <span className="text-[13.5px] font-semibold leading-tight sm:text-[14.5px]">{word}</span>
          </button>
        );
      })}
    </div>
  );
}

function ScaleField({ label, question, words, value, onChange }: { label: string; question: string; words: string[]; value: number | null; onChange: (value: number | null) => void }) {
  return (
    <div className="flex flex-col gap-3">
      <p className="text-[16px] font-semibold text-ink">{question}</p>
      <PhaseScale label={label} words={words} value={value} onChange={onChange} />
    </div>
  );
}

/* ─── Reflections ──────────────────────────────────────────────────────── */

/** The planets (and sign) a reflection is about, read from its id and basis. */
function ReflectionMarks({ item }: { item: Reflection }) {
  const parts = item.id.split('-');
  const sign = item.basis.match(/ in ([A-Z][a-z]+)/)?.[1];
  let content: ReactNode = null;
  if (parts.length === 4) {
    content = (
      <>
        <PlanetGlyph name={parts[1]} size={20} title={parts[1]} />
        <span>{parts[2].toLowerCase()}</span>
        <PlanetGlyph name={parts[3]} size={20} title={parts[3]} />
      </>
    );
  } else if (parts[0] === 'natal' && parts.length === 2) {
    content = (
      <>
        <PlanetGlyph name={parts[1]} size={20} title={parts[1]} />
        {sign && (
          <>
            <span>in</span>
            <SignGlyph sign={sign} size={18} title={sign} />
          </>
        )}
      </>
    );
  } else if (item.id === 'sixth-house') {
    content = (
      <>
        <span>6th house</span>
        {sign && <SignGlyph sign={sign} size={18} title={sign} />}
      </>
    );
  }
  return <p className="flex min-h-5 items-center gap-2 text-[14px] font-semibold text-ink-muted">{content}</p>;
}

/** Parallel cards share a subgrid on wide screens, so every row lines up. */
function ReflectionCard({ item, onJournal }: { item: Reflection; onJournal: (prompt: string) => void }) {
  return (
    <Card className="flex flex-col gap-4 md:row-span-5 md:grid md:grid-rows-subgrid">
      <h3 className="font-display text-[24px] leading-[1.15] text-ink md:text-[26px]">{item.title}</h3>
      <p className="font-display text-[20px] italic leading-snug text-ink-soft">{item.prompt}</p>
      <p className="text-[16px] leading-relaxed text-ink-2">{item.action}</p>
      {/* The planets behind the theme, as a quiet line before the actions. */}
      <ReflectionMarks item={item} />
      <div className="flex flex-col gap-1 md:self-start">
        <ReadMore label="Why this theme">
          <div className="flex flex-col gap-2 text-[16px] leading-relaxed text-ink-2">
            <p>{item.text}</p>
            <p className="text-[14px] text-ink-muted">{item.basis}</p>
          </div>
        </ReadMore>
        <Button variant="quiet" icon="edit" onClick={() => onJournal(item.prompt)} className="mt-1 self-start">
          Reflect in my journal
        </Button>
      </div>
    </Card>
  );
}

function EmptyChart({ title, children, onOpenChart }: { title: string; children: ReactNode; onOpenChart: () => void }) {
  return (
    <Card className="flex flex-col items-start gap-4 md:flex-row md:items-center md:justify-between md:gap-10">
      <div className="flex max-w-[60ch] flex-col gap-1.5">
        <h3 className="font-display text-[26px] leading-tight text-ink">{title}</h3>
        <p className="text-[16px] leading-relaxed text-ink-2">{children}</p>
      </div>
      <Button onClick={onOpenChart} className="shrink-0">
        Set up my chart
      </Button>
    </Card>
  );
}

/* ─── Sign-in ──────────────────────────────────────────────────────────── */

type WellbeingProps = { dailyLine?: DayLine; birthData: StoredBirthData | null; onOpenChart: () => void; onUnsavedChange?: (dirty: boolean) => void };

export function WellbeingSection({ dailyLine, birthData, onOpenChart, onUnsavedChange }: WellbeingProps) {
  const [token, setToken] = useState(getAuthToken);
  useEffect(() => {
    const update = () => setToken(getAuthToken());
    window.addEventListener('auth-token-changed', update);
    window.addEventListener('storage', update);
    return () => {
      window.removeEventListener('auth-token-changed', update);
      window.removeEventListener('storage', update);
    };
  }, []);
  // TODO(redesign): unlocked by the mock. Mock mode stores a session token, so
  // this sign-in check (and App's Pro check around this screen) always passes.
  if (!token) {
    return (
      <Page>
        <PageHeader title="Wellbeing" />
        <Card className="flex max-w-[640px] flex-col gap-2">
          <h2 className="font-display text-[26px] leading-tight text-ink">Your journal is private</h2>
          <p className="text-[16px] leading-relaxed text-ink-2">Sign in to use your private Wellbeing journal.</p>
        </Card>
      </Page>
    );
  }
  return <WellbeingContent dailyLine={dailyLine} key={token} token={token} birthData={birthData} onOpenChart={onOpenChart} onUnsavedChange={onUnsavedChange} />;
}

/* ─── The page ─────────────────────────────────────────────────────────── */

/** The mood picked on the Today panel, carried into that day's check-in. */
type Seed = { date: string; mood: number; version: number };
/** A request to open a day's check-in on its note step (a reflection or idea to write about). */
type WriteRequest = { date: string; version: number };

function WellbeingContent({ token, dailyLine, birthData, onOpenChart, onUnsavedChange }: WellbeingProps & { token: string }) {
  const [today, setToday] = useState(dateKey);
  const [reflectionDate] = useState(() => journalReflectionDate(window.location.search, today));
  const hermeticLink = new URLSearchParams(window.location.search).get('journal') === 'hermetic';
  const [view, setView] = useState<View>(reflectionDate || hermeticLink ? 'journal' : 'today');
  const [kind, setKind] = useState<Kind>(() => reflectionDate ? 'wellbeing' : hermeticLink ? 'hermetic' : storedKind());
  const [journalDate, setJournalDate] = useState(reflectionDate ?? today);
  const [prompt, setPrompt] = useState('');
  const [revealed, setRevealed] = useState(false);
  const [houses, setHouses] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState(false);
  const [entries, setEntries] = useState<SavedEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadedMonth, setLoadedMonth] = useState('');
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [exportNotice, setExportNotice] = useState('');
  const [reload, setReload] = useState(0);
  const [calendarVersion, setCalendarVersion] = useState(0);
  const [seed, setSeed] = useState<Seed | null>(null);
  const [write, setWrite] = useState<WriteRequest | null>(() => reflectionDate ? { date: reflectionDate, version: 1 } : null);
  const [picking, setPicking] = useState(false);
  const [pickDate, setPickDate] = useState(today);
  const viewsRef = useRef<HTMLDivElement>(null);
  const handleDirty = useCallback((value: boolean) => {
    setDirty(value);
    if (value) setNotice('');
  }, []);
  const month = journalDate.slice(0, 7);
  const chart = useMemo(() => personalChart(birthData), [birthData]);
  const lunar = useMemo(() => lunarDay(today), [today]);
  const daily = useMemo(() => transitReflections(chart, today), [chart, today]);
  const patterns = useMemo(() => natalReflections(chart, houses), [chart, houses]);
  const journalSky = useMemo(() => transitReflections(chart, journalDate), [chart, journalDate]);
  const saved = entries.find((r) => r.entry.date === journalDate);
  const summary = journalSummary(entries);
  const todayKnown = loadedMonth === today.slice(0, 7);
  const todaySaved = todayKnown ? entries.find((r) => r.entry.date === today) : undefined;
  const zodiacLabel = getZodiacMode() === 'vedic' ? 'Sidereal · Lahiri' : 'Western · Tropical';

  useEffect(() => {
    const sync = () => setToday(dateKey());
    const timer = window.setInterval(sync, 60_000);
    document.addEventListener('visibilitychange', sync);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', sync);
    };
  }, []);
  useEffect(() => {
    const controller = new AbortController();
    let active = true;
    const timeout = setTimeout(() => controller.abort(), 20_000);
    setLoading(true);
    setError('');
    loadJournal(token, month, controller.signal)
      .then((rows) => {
        if (active) {
          setEntries(rows);
          setLoadedMonth(month);
        }
      })
      .catch((e) => {
        if (active) setError(controller.signal.aborted ? 'The journal took too long to load. Please retry.' : message(e));
      })
      .finally(() => {
        clearTimeout(timeout);
        if (active) setLoading(false);
      });
    return () => {
      active = false;
      clearTimeout(timeout);
      controller.abort();
    };
  }, [month, token, reload]);
  useEffect(() => {
    const warn = (e: BeforeUnloadEvent) => {
      if (dirty) {
        e.preventDefault();
        e.returnValue = '';
      }
    };
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [dirty]);
  useEffect(() => {
    onUnsavedChange?.(dirty);
  }, [dirty, onUnsavedChange]);
  useEffect(() => () => onUnsavedChange?.(false), [onUnsavedChange]);

  // A quiet cue when a view is swapped in (compared by value, so a double mount never fires it).
  const shownView = useRef(view);
  useLayoutEffect(() => {
    if (view === shownView.current) return;
    shownView.current = view;
    const shown = viewsRef.current?.querySelector<HTMLElement>(`[data-view="${view}"]`);
    if (shown) riseIn(shown);
  }, [view]);

  /** Bring the top of the views into sight when an action elsewhere on the page opens one. */
  const showViews = () =>
    requestAnimationFrame(() => {
      const el = viewsRef.current;
      if (!el) return;
      const top = el.getBoundingClientRect().top + window.scrollY - 96;
      if (window.scrollY > top) window.scrollTo({ top, behavior: reducedMotion() ? 'auto' : 'smooth' });
    });

  const canLeave = () => !busy && (!dirty || window.confirm('Discard your unsaved journal changes?'));
  /** Switches between the two journals, after asking about unsaved changes. */
  const chooseKind = (next: Kind) => {
    if (next === kind) return true;
    if (!canLeave()) return false;
    setDirty(false);
    setNotice('');
    setKind(next);
    try {
      localStorage.setItem('astradia.journal', next);
    } catch {
      /* the choice is only a convenience */
    }
    return true;
  };
  /**
   * Opens the journal on a day. `write` is for the "reflect in my journal"
   * actions: the check-in opens on its note step with the prompt beside it.
   */
  const openJournal = (date = today, nextPrompt = '', refreshEntries = false, write = false) => {
    if ((date !== journalDate || refreshEntries) && !canLeave()) return false;
    if (date !== journalDate || refreshEntries) {
      setDirty(false);
      setNotice('');
      setSeed(null);
    }
    if (refreshEntries) setReload((n) => n + 1);
    setJournalDate(date);
    setPrompt(nextPrompt);
    setWrite((current) => (write ? { date, version: (current?.version ?? 0) + 1 } : date === current?.date ? current : null));
    setView('journal');
    showViews();
    return true;
  };
  const startCheckIn = (mood: number | null) => {
    if (mood === null) return;
    if (openJournal(today)) setSeed((current) => ({ date: today, mood, version: (current?.version ?? 0) + 1 }));
  };
  const reloadJournal = () => {
    if (canLeave()) {
      setDirty(false);
      setReload((x) => x + 1);
    }
  };
  const exportEntries = async () => {
    setBusy(true);
    setExportNotice('');
    try {
      const { entries: rows, hermetic } = await exportJournal(token);
      const blob = new Blob([JSON.stringify({ format: 'astradia-wellbeing-v2', exportedAt: new Date().toISOString(), entries: rows, hermetic }, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `astradia-journal-${today}.json`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      const count = rows.length + hermetic.length;
      setExportNotice(`Exported ${count} ${count === 1 ? 'entry' : 'entries'}. Keep the downloaded file private.`);
    } catch (e) {
      setExportNotice(message(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Page>
      <PageHeader
        title="Wellbeing"
        lead="Check in with yourself, notice your patterns and keep time with the Moon."
        aside={
          <p className="hidden items-center gap-2 text-[14.5px] font-semibold text-ink-muted sm:flex">
            <Icon name="lock" size={18} />
            Private to you
          </p>
        }
      >
        <Segmented label="Wellbeing views" options={VIEWS} value={view} onChange={setView} />
      </PageHeader>

      <div ref={viewsRef} className="flex min-w-0 flex-col">
        {/* ── Today ─────────────────────────────────────────────────────── */}
        <div hidden={view !== 'today'} data-view="today">
          <div className="flex flex-col gap-14 md:gap-20">
            <NightPanel className="lg:flex lg:min-h-[min(760px,calc(100svh_-_372px))] lg:flex-col lg:justify-center lg:p-12">
              <div className="grid items-center gap-8 lg:grid-cols-[minmax(0,0.85fr)_minmax(0,1.15fr)] lg:gap-14">
                <div className="flex items-center gap-5 lg:flex-col lg:items-start lg:gap-7">
                  <span className="lg:hidden">
                    <SkyMoon angle={lunar.angle} size={92} />
                  </span>
                  <span className="hidden lg:block">
                    <SkyMoon angle={lunar.angle} size={208} />
                  </span>
                  <div className="flex min-w-0 flex-col gap-1">
                    <p className="text-[15px] text-night-muted">{longDate(today)}</p>
                    <p className="font-display text-[28px] leading-tight text-night-ink md:text-[34px]">{lunar.phase}</p>
                    <p className="text-[15px] text-night-ink-2">{lunar.illumination}% illuminated at local noon</p>
                  </div>
                </div>

                <div className="flex min-w-0 flex-col gap-6">
                  {!todayKnown && loading ? (
                    <div role="status" className="flex flex-col gap-5">
                      <span className="sr-only">Checking today’s entry</span>
                      <Skeleton tone="night" className="h-10 w-[70%]" />
                      <div className="grid grid-cols-5 gap-2 sm:gap-3">
                        {[0, 1, 2, 3, 4].map((i) => (
                          <Skeleton key={i} tone="night" className="h-[96px] rounded-[16px]" />
                        ))}
                      </div>
                    </div>
                  ) : todaySaved ? (
                    <>
                      <h2 className="font-display text-[32px] leading-[1.08] text-night-ink md:text-[42px]">You checked in today</h2>
                      <TodayValues entry={todaySaved.entry} />
                    </>
                  ) : (
                    <>
                      <h2 className="font-display text-[32px] leading-[1.08] text-night-ink md:text-[42px]">How are you feeling today?</h2>
                      <PhaseScale tone="night" label="Mood" words={MOOD_WORDS} value={null} onChange={startCheckIn} />
                    </>
                  )}
                  <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
                    <Button variant="night" size="lg" icon="edit" onClick={() => openJournal()}>
                      {todaySaved ? 'Open today’s entry' : 'Take a daily check-in'}
                    </Button>
                    {!todaySaved && <p className="text-[14.5px] text-night-muted">A minute is enough. Every field is optional.</p>}
                  </div>
                </div>
              </div>
            </NightPanel>

            <Section title="A moment with your chart" actions={<span className="text-[14px] font-semibold text-ink-muted">{zodiacLabel}</span>}>
              {!chart ? (
                <EmptyChart title="Make this space personal" onOpenChart={onOpenChart}>
                  Save your birth details to explore natal themes and current aspects. Your journal and lunar calendar are ready now.
                </EmptyChart>
              ) : !(revealed || todaySaved) ? (
                <Card className="flex flex-col items-start gap-4 md:flex-row md:items-center md:justify-between md:gap-10">
                  <div className="flex max-w-[60ch] flex-col gap-1.5">
                    <h3 className="font-display text-[26px] leading-tight text-ink">Check in with yourself first</h3>
                    <p className="text-[16px] leading-relaxed text-ink-2">Notice your day in your own words before reading its astrological themes.</p>
                  </div>
                  <Button variant="quiet" onClick={() => setRevealed(true)} className="shrink-0">
                    Reveal my reflection
                  </Button>
                </Card>
              ) : (
                <div className="flex flex-col gap-4">
                  {daily.length ? (
                    <div className={cn('grid gap-5', daily.length > 1 && 'md:grid-cols-2', daily.length > 2 && 'xl:grid-cols-3')}>
                      {daily.map((item) => (
                        <ReflectionCard key={item.id} item={item} onJournal={(p) => openJournal(today, p, false, true)} />
                      ))}
                    </div>
                  ) : (
                    <Card className="flex flex-col items-start gap-3">
                      <h3 className="font-display text-[26px] leading-tight text-ink">Space for your own story</h3>
                      <p className="max-w-[60ch] text-[16px] leading-relaxed text-ink-2">
                        No close aspects in this reflection library today. That does not say anything about your health or how your day should feel.
                      </p>
                      <Button variant="quiet" onClick={() => setView('patterns')}>
                        Explore my natal patterns
                      </Button>
                    </Card>
                  )}
                  <Disclosure title="How these are chosen">
                    <p className="max-w-[64ch] pb-1 text-[15px] leading-relaxed text-ink-2">
                      Aspects within 3° at local noon. These are symbolic prompts, not predictions of how you will feel.
                    </p>
                  </Disclosure>
                </div>
              )}
            </Section>

            <HermeticToday
              token={token}
              today={today}
              onOpen={() => {
                if (chooseKind('hermetic')) openJournal(today);
              }}
            />

            <Section title="Small acts of care" description="General ideas, so choose what suits you. Your chart does not determine medical needs.">
              <div className="rd-noscrollbar -mx-4 flex snap-x snap-mandatory scroll-px-4 gap-4 overflow-x-auto px-4 pb-1 sm:-mx-6 sm:scroll-px-6 sm:px-6 md:mx-0 md:grid md:grid-cols-2 md:gap-5 md:overflow-visible md:px-0 md:pb-0">
                {WELLNESS.map((card) => (
                  <Card key={card.title} className="flex w-[84%] max-w-[360px] shrink-0 snap-start flex-col gap-3 md:row-span-4 md:grid md:w-auto md:max-w-none md:grid-rows-subgrid">
                    <h3 className="font-display text-[24px] leading-tight text-ink md:text-[26px]">{card.title}</h3>
                    <p className="text-[16px] leading-relaxed text-ink-2">{card.text}</p>
                    <Button variant="text" icon="edit" onClick={() => openJournal(today, card.action, false, true)} className="self-start justify-self-start">
                      Bring this to my journal
                    </Button>
                    {/* Kind and source share one quiet line at the foot of the card. */}
                    <p className="mt-auto flex min-h-9 flex-wrap items-center gap-x-2 text-[14px] text-ink-muted">
                      <span className="mr-1 font-semibold text-ink-2">{card.category}</span>
                      {card.url ? (
                        <a href={card.url} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 font-semibold hover:text-violet-ink">
                          {card.source}
                          <Icon name="arrowUpRight" size={15} />
                        </a>
                      ) : (
                        <span className="font-semibold">{card.source}</span>
                      )}
                    </p>
                  </Card>
                ))}
              </div>
            </Section>
          </div>
        </div>

        {/* ── My patterns ───────────────────────────────────────────────── */}
        <div hidden={view !== 'patterns'} data-view="patterns">
          <Section
            title="Patterns to get curious about"
            description="Themes from your birth chart to compare with your own experience. They do not assess health, personality or medical risk."
          >
            {chart ? (
              <>
                <Switch
                  checked={houses}
                  onChange={setHouses}
                  label="Include house themes"
                  description="Only if you know your birth time is accurate."
                  className="max-w-[560px] rounded-[18px] border border-line bg-vellum p-4 md:p-5"
                />
                <div className="grid gap-5 md:grid-cols-2">
                  {patterns.map((item) => (
                    <ReflectionCard key={item.id} item={item} onJournal={(p) => openJournal(today, p, false, true)} />
                  ))}
                </div>
              </>
            ) : (
              <EmptyChart title="Your story starts with your chart" onOpenChart={onOpenChart}>
                Add your birth details to see personal reflections here.
              </EmptyChart>
            )}
          </Section>
        </div>

        {/* ── Journal ───────────────────────────────────────────────────── */}
        <div hidden={view !== 'journal'} data-view="journal">
          <div className="flex flex-col gap-14 md:gap-20">
            <section aria-label="Your daily journal" className="flex min-w-0 flex-col gap-6">
              <div className="flex flex-col gap-2">
                <div className="flex min-w-0 flex-col gap-2">
                  <div className="flex flex-wrap items-center gap-1">
                    <IconButton icon="chevronLeft" label="Previous day" disabled={busy || journalDate <= '1900-01-01'} onClick={() => openJournal(shiftDate(journalDate, -1))} />
                    <button
                      type="button"
                      aria-haspopup="dialog"
                      disabled={busy}
                      onClick={() => {
                        setPickDate(journalDate);
                        setPicking(true);
                      }}
                      className="inline-flex min-h-11 items-center gap-2 rounded-[12px] px-2 font-display text-[26px] leading-tight text-ink transition-colors hover:bg-mist md:text-[32px]"
                    >
                      {longDate(journalDate)}
                      <Icon name="chevronDown" size={20} className="text-ink-muted" />
                    </button>
                    <IconButton icon="chevronRight" label="Next day" disabled={busy || journalDate >= today} onClick={() => openJournal(shiftDate(journalDate, 1))} />
                    {journalDate !== today && (
                      <Button variant="text" size="sm" disabled={busy} onClick={() => openJournal(today)} className="ml-2">
                        Today
                      </Button>
                    )}
                  </div>
                  <p className="flex flex-wrap items-center gap-x-3 gap-y-1 pl-1 text-[14.5px] text-ink-muted">
                    <span>Private to your account and encrypted in storage. Entries are not posted to your profile or sent to AI services.</span>
                    {dirty && (
                      <span className="inline-flex items-center gap-1.5 font-semibold text-violet-ink">
                        <span aria-hidden="true" className="size-2 rounded-full bg-violet" />
                        Unsaved changes
                      </span>
                    )}
                  </p>
                </div>
              </div>

              <Segmented label="Journal" options={KINDS} value={kind} onChange={chooseKind} size="sm" className="self-start" />

              {kind === 'hermetic' ? (
                <HermeticJournal token={token} date={journalDate} busy={busy} setBusy={setBusy} onDirty={handleDirty} onOpenDay={(date) => openJournal(date)} />
              ) : (
                <>
                  {notice && (
                    <p role="status" className="flex items-center gap-2 text-[15.5px] font-semibold text-ink-2">
                      <Icon name="check" size={18} className="text-violet-ink" />
                      {notice}
                    </p>
                  )}

              {loading ? (
                <JournalSkeleton />
              ) : error ? (
                <Card role="alert" className="flex flex-col items-start gap-3">
                  <p className="max-w-[60ch] text-[16px] leading-relaxed text-ink-2">{error}</p>
                  <Button variant="quiet" icon="refresh" onClick={reloadJournal}>
                    Retry
                  </Button>
                </Card>
              ) : (
                loadedMonth === month && (
                  <JournalEditor
                    key={`${journalDate}:${saved?.revision || 'new'}:${reload}`}
                    token={token}
                    date={journalDate}
                    saved={saved}
                    reflections={journalSky}
                    suggestedPrompt={prompt}
                    dailyReading={reflectionDate === journalDate ? (
                      <JournalDailyReading date={journalDate} birth={birthData} line={dailyLine?.date === journalDate ? dailyLine : undefined} />
                    ) : undefined}
                    seed={seed}
                    write={write}
                    busy={busy}
                    setBusy={setBusy}
                    onDirty={handleDirty}
                    onSave={(row) => {
                      setEntries((old) => [...old.filter((r) => r.entry.date !== journalDate), row].sort((a, b) => b.entry.date.localeCompare(a.entry.date)));
                      setDirty(false);
                      setPrompt('');
                      setSeed(null);
                      setWrite(null);
                      setCalendarVersion((n) => n + 1);
                      setNotice('Your entry is saved. Your reading appears below.');
                    }}
                    onDelete={() => {
                      setEntries((old) => old.filter((r) => r.entry.date !== journalDate));
                      setDirty(false);
                      setPrompt('');
                      setSeed(null);
                      setWrite(null);
                      setCalendarVersion((n) => n + 1);
                      setNotice('Entry deleted.');
                    }}
                  />
                )
              )}
                </>
              )}
            </section>

            {kind === 'wellbeing' && !loading && !error && loadedMonth === month && (
              <>
                {saved ? (
                  <WellbeingReading
                    key={`reading:${journalDate}:${saved.revision}:${reload}`}
                    token={token}
                    saved={saved}
                    dirty={dirty}
                    onPrompt={(value) => {
                      setPrompt(value);
                      setWrite((current) => ({ date: journalDate, version: (current?.version ?? 0) + 1 }));
                    }}
                  />
                ) : (
                  <Card className="flex flex-col gap-2">
                    <h3 className="font-display text-[26px] leading-tight text-ink">Your wellbeing reading starts here</h3>
                    <p className="max-w-[62ch] text-[16px] leading-relaxed text-ink-2">
                      Save your check-in to see a personal reading of your ratings and recent patterns, with a separate reflection on your birth chart and current transits.
                    </p>
                  </Card>
                )}

              </>
            )}

            {kind === 'wellbeing' && (
            <Section
              title={monthName(month)}
              actions={
                <>
                  <Button variant="text" icon="refresh" disabled={busy} onClick={reloadJournal}>
                    Reload journal
                  </Button>
                  <Button variant="quiet" icon="download" disabled={busy} onClick={() => void exportEntries()} className="ml-2">
                    Export journal
                  </Button>
                </>
              }
            >
              <p role="status" className="-mt-3 flex flex-wrap items-center gap-x-2 text-[13.5px] text-ink-muted md:justify-end">
                {exportNotice ? (
                  <>
                    <Icon name="check" size={16} className="text-violet-ink" />
                    <span className="font-semibold text-ink-2">{exportNotice}</span>
                  </>
                ) : (
                  'Exports contain readable personal data.'
                )}
              </p>
              {loading ? (
                <div aria-hidden="true" className="flex flex-col gap-3">
                  <div className="grid grid-cols-1 gap-2 md:grid-cols-3 md:gap-5">
                    {[0, 1, 2].map((i) => (
                      <Skeleton key={i} className="h-[62px] rounded-[20px] md:h-[118px]" />
                    ))}
                  </div>
                  <Skeleton className="h-[220px] rounded-[24px]" />
                </div>
              ) : (
                !error &&
                loadedMonth === month && (
                  <>
                    <MonthSummary summary={summary} />
                    <History entries={entries} current={journalDate} onOpen={(date) => openJournal(date)} />
                  </>
                )
              )}
            </Section>
            )}
          </div>
        </div>

        {/* ── Lunar calendar ────────────────────────────────────────────── */}
        <div hidden={view !== 'calendar'} data-view="calendar">
          <div className="flex flex-col gap-8">
            <Segmented label="Calendar" options={CALENDARS} value={kind} onChange={chooseKind} size="sm" className="self-start" />
            {kind === 'hermetic' ? (
              <HermeticCalendar token={token} today={today} active={view === 'calendar'} onOpenDay={(date) => openJournal(date)} />
            ) : (
              <LunarCalendar token={token} active={view === 'calendar'} version={calendarVersion + reload} today={today} onJournal={(date) => openJournal(date, lunarDay(date).prompt, true)} />
            )}
          </div>
        </div>
      </div>

      <p className="flex max-w-[72ch] items-start gap-3 text-[14px] leading-relaxed text-ink-muted">
        <Icon name="wellbeing" size={20} className="mt-0.5" />
        <span>
          Astrology here is for reflection only. For health concerns or treatment decisions, speak with a qualified healthcare professional.{' '}
          <a
            href="https://www.ices.on.ca/publications/journal-articles/testing-multiple-statistical-hypotheses-resulted-in-spurious-associations-a-study-of-astrological-signs-and-health/"
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1 font-semibold text-violet-ink hover:text-violet-deep"
          >
            About the evidence
            <Icon name="arrowUpRight" size={15} />
          </a>
        </span>
      </p>

      <Sheet
        open={picking}
        onClose={() => setPicking(false)}
        title="Choose a day"
        footer={
          <Button
            onClick={() => {
              setPicking(false);
              if (pickDate !== journalDate) openJournal(pickDate);
            }}
          >
            Open this day
          </Button>
        }
      >
        <DateWheels value={pickDate} onChange={setPickDate} minYear={1900} maxDate={today} />
      </Sheet>
    </Page>
  );
}

/* ─── Today's values, on the night panel ───────────────────────────────── */

function TodayValues({ entry }: { entry: JournalEntry }) {
  const sleep = [entry.sleepHours !== null ? `${entry.sleepHours} h` : '', entry.sleepQuality ? SLEEP_WORDS[entry.sleepQuality - 1] : ''].filter(Boolean).join(', ');
  const items: { label: string; level: number | null; text: string | null }[] = [
    { label: 'Mood', level: entry.mood, text: entry.mood ? MOOD_WORDS[entry.mood - 1] : null },
    { label: 'Sleep', level: entry.sleepQuality, text: sleep || null },
    { label: 'Energy', level: entry.energy, text: entry.energy ? ENERGY_WORDS[entry.energy - 1] : null },
  ];
  return (
    <dl className="grid grid-cols-3 gap-2 sm:gap-3">
      {items.map((item) => (
        <div key={item.label} className="flex min-w-0 flex-col gap-2 rounded-[16px] bg-night-2 p-3 sm:p-4">
          <dt className="text-[14px] text-night-muted">{item.label}</dt>
          <dd className={cn('flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-[15px] font-semibold leading-snug sm:text-[17px]', item.text ? 'text-night-ink' : 'font-normal text-night-muted')}>
            {item.level && <LevelMoon level={item.level} tone="night" size={22} />}
            <span className="min-w-0">{item.text ?? 'Not recorded'}</span>
          </dd>
        </div>
      ))}
    </dl>
  );
}

/* ─── The journal: a check-in, one question at a time ──────────────────── */

const STEP_INDEX = { mood: 0, sleep: 1, energy: 2, note: 3 } as const;

function JournalSkeleton() {
  return (
    <div role="status" className="flex flex-col gap-7 rounded-[26px] border border-line bg-vellum p-5 md:rounded-[32px] md:p-10">
      <span className="sr-only">Opening your journal</span>
      <div className="flex flex-col gap-3">
        <Skeleton className="h-3.5 w-24" />
        <div className="flex gap-1.5">
          {[0, 1, 2, 3].map((i) => (
            <Skeleton key={i} className="h-1.5 flex-1 rounded-full" />
          ))}
        </div>
      </div>
      <Skeleton className="h-10 w-[55%] max-w-[420px]" />
      <div className="grid max-w-[640px] grid-cols-5 gap-2 sm:gap-3">
        {[0, 1, 2, 3, 4].map((i) => (
          <Skeleton key={i} className="h-[96px] rounded-[16px]" />
        ))}
      </div>
      <Skeleton className="h-12 w-40 rounded-[12px]" />
    </div>
  );
}

function HabitToggles({ value, onToggle }: { value: string[]; onToggle: (id: string) => void }) {
  return (
    <div role="group" aria-label="What was part of your day?" className="grid grid-cols-2 gap-2.5 lg:grid-cols-3">
      {HABITS.map((habit) => {
        const on = value.includes(habit.id);
        return (
          <button
            key={habit.id}
            type="button"
            aria-pressed={on}
            onClick={() => onToggle(habit.id)}
            className={cn(
              'flex min-h-12 items-center gap-3 rounded-[14px] border px-3.5 text-left text-[15.5px] font-semibold transition-colors duration-200',
              on ? 'border-violet bg-violet-wash text-ink' : 'border-line-strong bg-vellum text-ink-2 hover:border-[#c4b9ec] hover:text-ink',
            )}
          >
            <span
              aria-hidden="true"
              className={cn('inline-flex size-5 shrink-0 items-center justify-center rounded-[6px] border-2 transition-colors', on ? 'border-violet bg-violet text-vellum' : 'border-[#b7aee0]')}
            >
              {on && <Icon name="check" size={14} strokeWidth={2.4} />}
            </span>
            <span className="min-w-0">{habit.label}</span>
          </button>
        );
      })}
    </div>
  );
}

/** A saved entry read back: the answers, the note, the diary, then Edit or Delete. */
function EntrySummary({ entry }: { entry: JournalEntry }) {
  const values: { label: string; level: number | null; text: string }[] = [
    { label: 'Mood', level: entry.mood, text: entry.mood ? MOOD_WORDS[entry.mood - 1] : 'Not recorded' },
    { label: 'Stress', level: entry.stress, text: entry.stress ? STRESS_WORDS[entry.stress - 1] : 'Not recorded' },
    { label: 'Hours slept', level: null, text: entry.sleepHours !== null ? `${entry.sleepHours} h` : 'Not recorded' },
    { label: 'Sleep quality', level: entry.sleepQuality, text: entry.sleepQuality ? SLEEP_WORDS[entry.sleepQuality - 1] : 'Not recorded' },
    { label: 'Energy', level: entry.energy, text: entry.energy ? ENERGY_WORDS[entry.energy - 1] : 'Not recorded' },
  ];
  return (
    <div className="flex flex-col gap-7">
      <dl className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5 [&>*:last-child]:col-span-2 sm:[&>*:last-child]:col-span-1">
        {values.map((item) => (
          <div key={item.label} className="flex min-w-0 flex-col gap-2 rounded-[16px] bg-mist/60 p-4">
            <dt className="text-[14px] text-ink-muted">{item.label}</dt>
            <dd className={cn('flex min-w-0 items-center gap-2 text-[16.5px] font-semibold', item.text === 'Not recorded' ? 'font-normal text-ink-muted' : 'text-ink')}>
              {item.level && <LevelMoon level={item.level} size={20} />}
              <span className="truncate tabular-nums">{item.text}</span>
            </dd>
          </div>
        ))}
      </dl>
      {entry.habits.length > 0 && (
        <p className="text-[16px] text-ink-2">
          <span className="font-semibold text-ink">Part of your day: </span>
          {entry.habits.map((id) => HABITS.find((h) => h.id === id)?.label || id).join(', ')}
        </p>
      )}
      {entry.prompt && <p className="max-w-[52ch] font-display text-[20px] italic leading-snug text-ink-soft">{entry.prompt}</p>}
      {entry.notes ? (
        <p className="max-w-[66ch] whitespace-pre-line text-[17px] leading-relaxed text-ink">{entry.notes}</p>
      ) : (
        <p className="text-[16px] text-ink-muted">No note for this day.</p>
      )}
      {entry.sleepDiary && <SleepDiaryPreview diary={entry.sleepDiary} />}
      <p className="text-[14px] text-ink-muted">
        Saved sky: {entry.sky.phase} · {entry.sky.illumination}% illuminated · {entry.sky.zodiac === 'vedic' ? 'Sidereal' : 'Tropical'}
      </p>
    </div>
  );
}

function JournalEditor({
  token,
  date,
  saved,
  reflections,
  suggestedPrompt,
  dailyReading,
  seed,
  write,
  busy,
  setBusy,
  onDirty,
  onSave,
  onDelete,
}: {
  token: string;
  date: string;
  saved?: SavedEntry;
  reflections: Reflection[];
  suggestedPrompt: string;
  dailyReading?: ReactNode;
  seed: Seed | null;
  write: WriteRequest | null;
  busy: boolean;
  setBusy: (value: boolean) => void;
  onDirty: (value: boolean) => void;
  onSave: (value: SavedEntry) => void;
  onDelete: () => void;
}) {
  const initial = useMemo(() => saved?.entry ?? emptyEntry(date, reflections), [saved, date, reflections]);
  const [entry, setEntry] = useState<JournalEntry>(() => (seed && seed.date === date && !saved ? { ...initial, mood: seed.mood } : initial));
  const [error, setError] = useState('');
  const [confirmDelete, setConfirmDelete] = useState(false);
  // A saved entry opens read back; a new one opens on its first question, or on
  // the note when the member came here to write about a reflection.
  const [editing, setEditing] = useState(() => !saved || write?.date === date);
  const [step, setStep] = useState(() => (write?.date === date ? STEP_INDEX.note : 0));
  const panel = useRef<HTMLDivElement>(null);
  const readingContext = useRef<HTMLDivElement>(null);
  const dirty = JSON.stringify(initial) !== JSON.stringify(entry);
  useEffect(() => onDirty(dirty), [dirty, onDirty]);
  const change = <K extends keyof JournalEntry>(key: K, value: JournalEntry[K]) => {
    setError('');
    setEntry((old) => ({ ...old, [key]: value }));
  };
  const lunar = useMemo(() => lunarDay(date), [date]);

  const goTo = (index: number) => {
    setError('');
    setStep(index);
    requestAnimationFrame(() => {
      const top = (panel.current?.getBoundingClientRect().top ?? 0) + window.scrollY - 96;
      if (window.scrollY > top) window.scrollTo({ top, behavior: reducedMotion() ? 'auto' : 'smooth' });
    });
  };
  const focusNotes = () => requestAnimationFrame(() => requestAnimationFrame(() => {
    const notes = document.getElementById('wb-journal-notes');
    if (!notes) return;
    if (readingContext.current) {
      readingContext.current.scrollIntoView({ block: 'start' });
      notes.focus({ preventScroll: true });
    } else {
      notes.focus();
    }
  }));

  // The mood picked on the Today panel starts (or updates) this check-in.
  const seenSeed = useRef(seed?.version ?? 0);
  useEffect(() => {
    if (!seed || seed.version === seenSeed.current) return;
    seenSeed.current = seed.version;
    if (seed.date !== date || saved) return;
    setEntry((old) => ({ ...old, mood: seed.mood }));
    setEditing(true);
    setStep(0);
  }, [seed, date, saved]);
  // Writing about a reflection, an idea or the reading's question: open the note
  // step (and put the cursor in the note) on this already open day.
  const seenWrite = useRef(write?.version ?? 0);
  useEffect(() => {
    if (!write || write.version === seenWrite.current) return;
    seenWrite.current = write.version;
    if (write.date !== date) return;
    setEditing(true);
    goTo(STEP_INDEX.note);
    focusNotes();
  }, [write, date]);
  // Opened on the note from elsewhere on the page: the cursor waits in the note.
  useEffect(() => {
    if (write?.date === date) focusNotes();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const hasContent =
    (entry.sleepDiary && Object.values(entry.sleepDiary).some((v) => v !== null)) ||
    entry.notes.trim() ||
    entry.habits.length ||
    [entry.mood, entry.energy, entry.stress, entry.sleepHours, entry.sleepQuality].some((x) => x !== null);

  const submit = async () => {
    if (busy) return;
    if (!hasContent) return setError('Add at least one answer, then save.');
    if (!dirty) return setError('Nothing has changed since your last save.');
    setBusy(true);
    setError('');
    try {
      onSave(await saveJournal(token, entry, saved?.revision ?? null));
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  const remove = async () => {
    if (!saved || busy) return;
    setBusy(true);
    setError('');
    try {
      await deleteJournal(token, saved);
      onDelete();
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  const stopEditing = () => {
    if (dirty && !window.confirm('Discard your unsaved journal changes?')) return;
    setEntry(initial);
    setError('');
    setEditing(false);
  };

  const promptShown = suggestedPrompt || entry.prompt || lunar.prompt;
  const promptAction =
    suggestedPrompt && suggestedPrompt !== entry.prompt
      ? { label: 'Keep this new prompt with my entry', run: () => change('prompt', suggestedPrompt) }
      : entry.prompt
        ? { label: 'Remove saved prompt', run: () => change('prompt', '') }
        : { label: 'Keep this prompt with my entry', run: () => change('prompt', lunar.prompt) };

  const steps: StepDef[] = [
    {
      id: 'mood',
      title: 'How are you feeling?',
      description: 'Every answer is optional. Tap a chosen answer again to clear it.',
      content: (
        <div className="flex flex-col gap-7">
          <ScaleField label="Mood" question="Your mood" words={MOOD_WORDS} value={entry.mood} onChange={(n) => change('mood', n)} />
          <ScaleField label="Stress" question="Your stress" words={STRESS_WORDS} value={entry.stress} onChange={(n) => change('stress', n)} />
        </div>
      ),
    },
    {
      id: 'sleep',
      title: 'How did you sleep?',
      content: (
        <div className="flex flex-col gap-8">
          <AmountField label="Hours slept" unit="h" value={entry.sleepHours} max={24} step={0.5} precision={0.25} start={7.5} hint="Leave out naps." onChange={(n) => change('sleepHours', n)} />
          <ScaleField label="Sleep quality" question="How rested do you feel?" words={SLEEP_WORDS} value={entry.sleepQuality} onChange={(n) => change('sleepQuality', n)} />
          <SleepTimes date={date} value={entry.sleepDiary} onChange={(value) => change('sleepDiary', value)} />
          <SleepDiaryFields date={date} value={entry.sleepDiary} onChange={(value) => change('sleepDiary', value)} />
        </div>
      ),
    },
    {
      id: 'energy',
      title: 'How is your energy?',
      content: (
        <div className="flex flex-col gap-7">
          <ScaleField label="Energy" question="Your energy" words={ENERGY_WORDS} value={entry.energy} onChange={(n) => change('energy', n)} />
          <div className="flex flex-col gap-3">
            <p className="text-[16px] font-semibold text-ink">What was part of your day?</p>
            <HabitToggles value={entry.habits} onToggle={(id) => setEntry((old) => ({ ...old, habits: old.habits.includes(id) ? old.habits.filter((h) => h !== id) : [...old.habits, id] }))} />
          </div>
        </div>
      ),
    },
    {
      id: 'note',
      title: 'Anything you want to remember?',
      content: (
        <div className="flex flex-col gap-7">
          {(!dailyReading || suggestedPrompt || entry.prompt) && (
            <div className="flex flex-col items-start gap-2.5 rounded-[20px] bg-violet-wash p-5">
              <Label>Optional writing prompt</Label>
              <p className="max-w-[48ch] font-display text-[21px] italic leading-snug text-ink">{promptShown}</p>
              <Button variant="text" size="sm" icon={promptAction.label.startsWith('Remove') ? 'close' : 'plus'} onClick={promptAction.run}>
                {promptAction.label}
              </Button>
            </div>
          )}
          {dailyReading && <div ref={readingContext} className="scroll-mt-24">{dailyReading}</div>}
          <Field label="What would you like to remember?" htmlFor="wb-journal-notes" hint={`${entry.notes.length}/5000 characters`}>
            <TextArea
              id="wb-journal-notes"
              rows={6}
              maxLength={5000}
              value={entry.notes}
              placeholder="What happened, what helped, what you need…"
              onChange={(e) => change('notes', e.target.value)}
            />
          </Field>
          <Disclosure title="Sky snapshot saved with this entry">
            <div className="flex flex-col gap-1.5 pb-1 text-[15px] leading-relaxed text-ink-2">
              <p>
                {entry.sky.phase} · {entry.sky.illumination}% illuminated · {entry.sky.zodiac === 'vedic' ? 'Sidereal' : 'Tropical'} · local noon in {entry.timeZone}
              </p>
              {entry.sky.aspects.map((a) => (
                <p key={a}>{a}</p>
              ))}
              <p className="text-ink-muted">This records astrological context, not a cause of your experience.</p>
            </div>
          </Disclosure>
        </div>
      ),
    },
  ];
  steps[step] = { ...steps[step], error: error || undefined };

  const answers: { label: string; value: string | null; to: number }[] = [
    { label: 'Mood', value: entry.mood ? MOOD_WORDS[entry.mood - 1] : null, to: 0 },
    { label: 'Stress', value: entry.stress ? STRESS_WORDS[entry.stress - 1] : null, to: 0 },
    { label: 'Sleep', value: [entry.sleepHours !== null ? `${entry.sleepHours} h` : '', entry.sleepQuality ? SLEEP_WORDS[entry.sleepQuality - 1] : ''].filter(Boolean).join(', ') || null, to: 1 },
    { label: 'Energy', value: entry.energy ? ENERGY_WORDS[entry.energy - 1] : null, to: 2 },
    { label: 'Your day', value: entry.habits.length ? entry.habits.map((id) => HABITS.find((h) => h.id === id)?.label || id).join(', ') : null, to: 2 },
    { label: 'Note', value: entry.notes.trim() ? `${entry.notes.trim().split(/\s+/).length} words` : null, to: 3 },
  ];

  const aside = (
    <div className="sticky top-24 hidden flex-col gap-5 rounded-[24px] bg-mist/60 p-6 lg:flex">
      <div className="flex items-center gap-3.5">
        <MoonDisc angle={lunar.angle} size={46} rim={LIGHT_RIM} />
        <div className="flex min-w-0 flex-col">
          <p className="font-display text-[21px] leading-tight text-ink">{shortDate(date)}</p>
          <p className="text-[14px] text-ink-muted">{lunar.phase}</p>
        </div>
      </div>
      <dl className="flex flex-col">
        {answers.map((answer) => (
          <div key={answer.label}>
            <button
              type="button"
              onClick={() => goTo(answer.to)}
              className="flex min-h-11 w-full items-baseline justify-between gap-4 rounded-[10px] px-2 text-left transition-colors hover:bg-haze/60"
            >
              <dt className="shrink-0 text-[14.5px] text-ink-muted">{answer.label}</dt>
              <dd className={cn('min-w-0 truncate text-right text-[15px] font-semibold', answer.value ? 'text-ink' : 'font-normal text-[#8f88b3]')}>{answer.value ?? 'Not yet'}</dd>
            </button>
          </div>
        ))}
      </dl>
    </div>
  );

  const savedAt = saved && (
    <p className="flex items-center gap-2 text-[14.5px] font-semibold text-ink-muted">
      <Icon name="check" size={17} className="text-violet-ink" />
      Saved {new Date(saved.updatedAt).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' })}
    </p>
  );

  return (
    <div ref={panel} className="flex min-w-0 flex-col gap-6 rounded-[26px] border border-line bg-vellum p-5 md:rounded-[32px] md:p-10">
      {saved && editing && (
        <div className="flex flex-wrap items-center justify-between gap-3">
          {savedAt}
          <Button variant="text" size="sm" icon="close" disabled={busy} onClick={stopEditing}>
            Stop editing
          </Button>
        </div>
      )}

      {editing ? (
        <Stepper
          steps={steps}
          index={step}
          onBack={() => goTo(Math.max(0, step - 1))}
          onContinue={() => (step < steps.length - 1 ? goTo(step + 1) : void submit())}
          finishLabel={saved ? 'Save changes' : 'Save entry'}
          busy={busy}
          busyLabel="Saving…"
          aside={aside}
        />
      ) : (
        saved && (
          <div className="flex flex-col gap-7">
            <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
              <h3 className="font-display text-[28px] leading-tight text-ink md:text-[34px]">Your check-in</h3>
              {savedAt}
            </div>
            <EntrySummary entry={entry} />
            <div className="flex flex-wrap items-center gap-3">
              <Button
                icon="edit"
                disabled={busy}
                onClick={() => {
                  setEditing(true);
                  goTo(0);
                }}
              >
                Edit entry
              </Button>
              <Button variant="text" icon="trash" disabled={busy} onClick={() => setConfirmDelete(true)} className="text-rose-ink hover:text-[#8c2a3d]">
                Delete entry
              </Button>
            </div>
            {confirmDelete && (
              <div role="alert" className="flex flex-col items-start gap-3 rounded-[18px] bg-rose-soft p-4 md:flex-row md:items-center md:justify-between md:p-5">
                <p className="text-[16px] font-semibold text-rose-ink">Delete this entry permanently? This cannot be undone.</p>
                <div className="flex flex-wrap items-center gap-2">
                  <Button variant="danger" disabled={busy} onClick={() => void remove()} className="bg-vellum">
                    Delete this entry
                  </Button>
                  <Button variant="text" disabled={busy} onClick={() => setConfirmDelete(false)}>
                    Keep entry
                  </Button>
                </div>
              </div>
            )}
            {error && (
              <p role="alert" className="text-[15px] font-medium text-rose-ink">
                {error}
              </p>
            )}
          </div>
        )
      )}
    </div>
  );
}

/* ─── The month at a glance ────────────────────────────────────────────── */

function MonthSummary({ summary }: { summary: ReturnType<typeof journalSummary> }) {
  const stats = [
    { value: String(summary.count), unit: '', label: summary.count === 1 ? 'saved entry' : 'saved entries' },
    { value: summary.sleep.value ?? 'None', unit: summary.sleep.value ? 'h' : '', label: `average sleep · ${summary.sleep.count} ${summary.sleep.count === 1 ? 'log' : 'logs'}` },
    { value: summary.mood.value ?? 'None', unit: summary.mood.value ? '/5' : '', label: `average mood · ${summary.mood.count} ${summary.mood.count === 1 ? 'log' : 'logs'}` },
  ];
  return (
    <div className="flex flex-col gap-3">
      {/* A row per figure on phones, three side by side from tablets up. */}
      <dl className="grid grid-cols-1 gap-2 md:grid-cols-3 md:gap-5">
        {stats.map((stat) => (
          <div key={stat.label} className="flex min-w-0 items-baseline gap-4 rounded-[20px] border border-line bg-vellum px-5 py-4 md:flex-col md:gap-1 md:p-6">
            <dd className="order-1 flex min-w-[4.5rem] items-baseline gap-1 font-display text-[30px] leading-none text-ink tabular-nums md:min-w-0 md:text-[44px]">
              {stat.value}
              {stat.unit && <span className="text-[16px] text-ink-muted md:text-[20px]">{stat.unit}</span>}
            </dd>
            <dt className="order-2 text-[14.5px] leading-snug text-ink-muted">{stat.label}</dt>
          </div>
        ))}
      </dl>
      <p className="text-[13.5px] text-ink-muted">Summaries describe only what you recorded. They are not health scores or evidence of planetary effects.</p>
    </div>
  );
}

function History({ entries, current, onOpen }: { entries: SavedEntry[]; current: string; onOpen: (date: string) => void }) {
  if (!entries.length) return <p className="text-[16px] text-ink-muted">Your saved entries will appear here.</p>;
  return (
    <ul className="flex flex-col gap-1 rounded-[24px] border border-line bg-vellum p-2 md:p-3">
      {entries.map((row) => {
        const on = row.entry.date === current;
        const moon = lunarDay(row.entry.date);
        return (
          <li key={row.entry.date}>
            <button
              type="button"
              aria-pressed={on}
              onClick={() => onOpen(row.entry.date)}
              className={cn('flex min-h-[68px] w-full items-center gap-4 rounded-[16px] px-3 text-left transition-colors md:px-4', on ? 'bg-violet-wash' : 'hover:bg-mist/70')}
            >
              <MoonDisc angle={moon.angle} size={30} rim={LIGHT_RIM} />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="text-[16px] font-semibold text-ink">{longDate(row.entry.date)}</span>
                <span className="truncate text-[14.5px] text-ink-muted">{row.entry.notes ? row.entry.notes.slice(0, 95) : 'A moment to check in'}</span>
              </span>
              <span className="hidden shrink-0 text-[14px] text-ink-muted sm:block">{row.entry.sky.phase}</span>
              {row.entry.mood && (
                <span className="flex shrink-0 items-center gap-1.5 text-[14.5px] font-semibold text-ink-2">
                  <LevelMoon level={row.entry.mood} size={18} />
                  <span className="hidden md:inline">{MOOD_WORDS[row.entry.mood - 1]}</span>
                </span>
              )}
              <Icon name="chevronRight" size={18} className="shrink-0 text-ink-muted" />
            </button>
          </li>
        );
      })}
    </ul>
  );
}

/* ─── The lunar calendar ───────────────────────────────────────────────── */

function SavedJournalPreview({ saved, onOpen }: { saved: SavedEntry; onOpen: () => void }) {
  const entry = saved.entry;
  const values: [string, number | null, string][] = [
    ['Mood', entry.mood, entry.mood ? MOOD_WORDS[entry.mood - 1] : ''],
    ['Energy', entry.energy, entry.energy ? ENERGY_WORDS[entry.energy - 1] : ''],
    ['Stress', entry.stress, entry.stress ? STRESS_WORDS[entry.stress - 1] : ''],
    ['Sleep', null, entry.sleepHours !== null ? `${entry.sleepHours} h` : ''],
    ['Sleep quality', entry.sleepQuality, entry.sleepQuality ? SLEEP_WORDS[entry.sleepQuality - 1] : ''],
  ];
  return (
    <div className="flex flex-col gap-5">
      <p className="flex items-center gap-2 text-[14.5px] font-semibold text-gold-bright">
        <Icon name="check" size={17} />
        Saved journal entry
      </p>
      <dl className="grid grid-cols-2 gap-x-4 gap-y-3">
        {values.map(([label, level, text]) => (
          <div key={label} className="flex min-w-0 flex-col gap-0.5">
            <dt className="text-[13.5px] text-night-muted">{label}</dt>
            <dd className={cn('flex items-center gap-2 text-[15.5px] font-semibold', text ? 'text-night-ink' : 'font-normal text-night-muted')}>
              {level && <LevelMoon level={level} tone="night" size={18} />}
              {text || 'Not recorded'}
            </dd>
          </div>
        ))}
      </dl>
      {entry.habits.length > 0 && <p className="text-[15px] text-night-ink-2">{entry.habits.map((id) => HABITS.find((h) => h.id === id)?.label || id).join(' · ')}</p>}
      {entry.sleepDiary && <SleepDiaryPreview diary={entry.sleepDiary} tone="night" />}
      {entry.prompt && <p className="font-display text-[19px] italic leading-snug text-night-ink-2">{entry.prompt}</p>}
      {entry.notes &&
        (entry.notes.length > 220 ? (
          <div className="flex flex-col">
            <p className="whitespace-pre-line text-[16px] leading-relaxed text-night-ink">{entry.notes.slice(0, 200).trimEnd()}…</p>
            <ReadMore tone="night" label="Read the whole note">
              <p className="whitespace-pre-line text-[16px] leading-relaxed text-night-ink">{entry.notes}</p>
            </ReadMore>
          </div>
        ) : (
          <p className="whitespace-pre-line text-[16px] leading-relaxed text-night-ink">{entry.notes}</p>
        ))}
      <p className="text-[13.5px] text-night-muted">
        Saved sky: {entry.sky.phase} · {entry.sky.illumination}% illuminated · {entry.sky.zodiac === 'vedic' ? 'Sidereal' : 'Tropical'}
      </p>
      <Button variant="night" icon="edit" onClick={onOpen} className="self-start">
        Open entry and reading
      </Button>
    </div>
  );
}

function LunarCalendar({ token, active, version, today, onJournal }: { token: string; active: boolean; version: number; today: string; onJournal: (date: string) => void }) {
  const [month, setMonth] = useState(today.slice(0, 7));
  const [selected, setSelected] = useState(today);
  const [retry, setRetry] = useState(0);
  // The answer to a request for a month's saved entries, tagged with the request
  // it answers: a newer month, save or retry is "loading" until its own answer lands.
  const [answer, setAnswer] = useState<{ key: string; entries: SavedEntry[]; error: string } | null>(null);
  const request = `${month}:${version}:${retry}`;
  const grid = useRef<HTMLDivElement>(null);
  const detail = useRef<HTMLDivElement>(null);
  const data = useMemo(() => lunarMonth(month), [month]);
  const lunar = useMemo(() => lunarDay(selected), [selected]);
  useEffect(() => {
    if (!active) return;
    const controller = new AbortController();
    let current = true;
    const timeout = window.setTimeout(() => controller.abort(), 20_000);
    loadJournal(token, month, controller.signal)
      .then((rows) => {
        if (current) setAnswer({ key: request, entries: rows, error: '' });
      })
      .catch((e) => {
        if (current) setAnswer({ key: request, entries: [], error: controller.signal.aborted ? 'Saved entries took too long to load. Please retry.' : message(e) });
      })
      .finally(() => clearTimeout(timeout));
    return () => {
      current = false;
      clearTimeout(timeout);
      controller.abort();
    };
  }, [token, month, active, request]);
  const answered = answer?.key === request ? answer : null;
  const loading = !answered;
  const error = answered?.error ?? '';
  const loadedMonth = answered && !error ? month : '';
  const visibleEntries = answered && !error ? answered.entries : [];
  const saved = visibleEntries.find((row) => row.entry.date === selected);
  const nav = (delta: number) => {
    const [year, m] = month.split('-').map(Number);
    const next = dateKey(new Date(year, m - 1 + delta, 1));
    setMonth(next.slice(0, 7));
    setSelected(next);
  };
  const choose = (date: string) => setSelected(date);
  // A quiet cue when the month or the chosen day is swapped in place.
  const shownMonth = useRef(month);
  const shownDay = useRef(selected);
  useLayoutEffect(() => {
    if (month !== shownMonth.current && grid.current) riseIn(grid.current);
    if (selected !== shownDay.current && detail.current) riseIn(detail.current);
    shownMonth.current = month;
    shownDay.current = selected;
  }, [month, selected]);
  const keyPhases = new Set(data.events.map((event) => event.date));

  return (
    <Section title="Your lunar calendar">
      <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_400px] lg:gap-8">
        <Card className="flex flex-col gap-5 p-4 md:p-7">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-1">
              <IconButton icon="chevronLeft" label="Previous month" disabled={month <= '1900-01'} onClick={() => nav(-1)} />
              <h3 className="min-w-[9.5ch] text-center font-display text-[24px] leading-tight text-ink md:text-[28px]">{monthName(month)}</h3>
              <IconButton icon="chevronRight" label="Next month" disabled={month >= '2100-12'} onClick={() => nav(1)} />
            </div>
            <Button
              variant="text"
              size="sm"
              onClick={() => {
                setMonth(today.slice(0, 7));
                choose(today);
              }}
            >
              Back to today
            </Button>
          </div>

          <div ref={grid} role="group" aria-label={`Lunar days for ${monthName(month)}`} className="grid grid-cols-7 gap-1 md:gap-2">
            {['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((d) => (
              <span key={d} aria-hidden="true" className="pb-1 text-center text-[13px] font-semibold text-ink-muted">
                {d}
              </span>
            ))}
            {Array.from({ length: data.offset }, (_, i) => (
              <span key={`blank-${i}`} aria-hidden="true" />
            ))}
            {data.days.map((day) => {
              const hasEntry = visibleEntries.some((row) => row.entry.date === day.date);
              const isKey = keyPhases.has(day.date);
              const on = selected === day.date;
              const isToday = day.date === today;
              return (
                <button
                  key={day.date}
                  type="button"
                  aria-pressed={on}
                  aria-label={`${longDate(day.date)}, ${day.phase}${hasEntry ? ', saved journal entry' : ''}${isKey ? ', key phase' : ''}${isToday ? ', today' : ''}`}
                  onClick={() => choose(day.date)}
                  className={cn(
                    'relative flex min-h-[64px] min-w-0 flex-col items-center justify-start gap-1.5 rounded-[12px] border pb-2 pt-1.5 transition-colors md:min-h-[86px] md:gap-2 md:rounded-[14px] md:pt-2.5',
                    on ? 'border-violet bg-violet-wash' : 'border-transparent hover:bg-mist/70',
                  )}
                >
                  <span className={cn('flex items-center gap-1 text-[13px] tabular-nums md:text-[14.5px]', isToday ? 'font-bold text-ink' : 'text-ink-2')}>
                    {Number(day.date.slice(-2))}
                    {isToday && <span aria-hidden="true" className="size-1.5 rounded-full bg-gold-ring" />}
                  </span>
                  <span className={cn('rounded-full p-[3px]', isKey ? 'ring-[1.5px] ring-violet' : '')}>
                    <span className="md:hidden">
                      <MoonDisc angle={day.angle} size={22} rim={LIGHT_RIM} />
                    </span>
                    <span className="hidden md:block">
                      <MoonDisc angle={day.angle} size={30} rim={LIGHT_RIM} />
                    </span>
                  </span>
                  {hasEntry && <span aria-hidden="true" className="absolute bottom-1.5 size-[5px] rounded-full bg-violet md:bottom-2 md:size-1.5" />}
                </button>
              );
            })}
          </div>

          <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-[13.5px] text-ink-muted">
            <span className="inline-flex items-center gap-2">
              <span aria-hidden="true" className="size-1.5 rounded-full bg-violet" />
              Saved entry
            </span>
            <span className="inline-flex items-center gap-2">
              <span aria-hidden="true" className="size-3 rounded-full ring-[1.5px] ring-violet" />
              Key phase
            </span>
            <span className="inline-flex items-center gap-2">
              <span aria-hidden="true" className="size-1.5 rounded-full bg-gold-ring" />
              Today
            </span>
            <span>Phases at local noon</span>
            {loading && <span className="sr-only" role="status">Checking saved days</span>}
          </div>
          {error && (
            <div role="alert" className="flex flex-col items-start gap-2 rounded-[16px] bg-rose-soft p-4">
              <p className="text-[15px] text-rose-ink">{error}</p>
              <Button variant="text" size="sm" icon="refresh" onClick={() => setRetry((n) => n + 1)}>
                Retry saved entries
              </Button>
            </div>
          )}
        </Card>

        <NightPanel className="md:p-9">
          <div ref={detail} className="flex flex-col gap-7">
            <div className="flex items-center gap-5">
              <MoonDisc angle={lunar.angle} size={96} dark="#2e2559" rim="#463c80" detail />
              <div className="flex min-w-0 flex-col gap-0.5">
                <p className="text-[15px] text-night-muted">{longDate(selected)}</p>
                <p className="font-display text-[28px] leading-tight text-night-ink md:text-[30px]">{lunar.phase}</p>
                <p className="text-[15px] text-night-ink-2">{lunar.illumination}% illuminated</p>
              </div>
            </div>
            {loading || error || loadedMonth !== month ? (
              error ? (
                <p className="text-[15px] text-night-ink-2">Retry to check for a saved entry on this day.</p>
              ) : (
                <div aria-hidden="true" className="flex flex-col gap-4">
                  <Skeleton tone="night" className="h-6 w-[60%]" />
                  <SkeletonText tone="night" lines={3} />
                  <Skeleton tone="night" className="h-11 w-48 rounded-[12px]" />
                </div>
              )
            ) : saved ? (
              <SavedJournalPreview saved={saved} onOpen={() => onJournal(selected)} />
            ) : (
              <div className="flex flex-col items-start gap-3">
                <p className="font-display text-[23px] leading-tight text-night-ink">{lunar.title}</p>
                <p className="font-display text-[19px] italic leading-snug text-night-ink-2">{lunar.prompt}</p>
                <p className="text-[14.5px] text-night-muted">{selected <= today ? 'No saved entry for this day yet.' : 'Journal entries open on their date.'}</p>
                <Button
                  variant="night"
                  icon="edit"
                  disabled={selected > today}
                  onClick={() => onJournal(selected)}
                  className="mt-2"
                  style={selected > today ? { opacity: 1, background: 'var(--color-night-3)', color: 'var(--color-night-ink-2)' } : undefined}
                >
                  {selected > today ? 'Journal on this day' : 'Write an entry for this day'}
                </Button>
              </div>
            )}
          </div>
        </NightPanel>
      </div>

      <div className="flex flex-col gap-3">
        <h3 className="text-[16px] font-semibold text-ink">Key phases in {monthName(month)}</h3>
        <div className="rd-noscrollbar -mx-4 flex snap-x scroll-px-4 gap-3 overflow-x-auto px-4 sm:-mx-6 sm:scroll-px-6 sm:px-6 md:mx-0 md:grid md:grid-cols-[repeat(auto-fit,minmax(190px,1fr))] md:overflow-visible md:px-0">
          {data.events.map((event) => {
            const on = event.date === selected;
            return (
              <button
                key={event.instant.toISOString()}
                type="button"
                aria-pressed={on}
                onClick={() => choose(event.date)}
                className={cn(
                  'flex min-h-[72px] shrink-0 snap-start items-center gap-3.5 rounded-[18px] border px-4 text-left transition-colors',
                  on ? 'border-violet bg-violet-wash' : 'border-line bg-vellum hover:border-[#c4b9ec]',
                )}
              >
                <MoonDisc angle={event.angle} size={36} rim={LIGHT_RIM} />
                <span className="flex flex-col">
                  <span className="text-[15.5px] font-semibold text-ink">{event.phase}</span>
                  <span className="text-[14px] tabular-nums text-ink-muted">
                    {event.instant.toLocaleString(undefined, { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' })}
                  </span>
                </span>
              </button>
            );
          })}
        </div>
        <p className="text-[13.5px] text-ink-muted">Times are in {timeZone()}.</p>
      </div>
    </Section>
  );
}
