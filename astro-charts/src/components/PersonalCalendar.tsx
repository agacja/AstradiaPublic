// ═══════════════════════════════════════════════════════════════════════════
// MY CALENDAR — the user's good/bad days, month by month, from their own chart.
// Two independent reads per day: OVERALL (full engine over the natal chart —
// every house, every retrograde) and FINANCIAL (money houses 2/8/11 + aspects
// to the natal money planets) — because a rough day can still be a great day
// to invest. Pick a day for a plain-language breakdown.
// Layout: today on a night panel with the Moon as it is tonight; then the
// month as a compact grid (tinted by the day, marked in form as well as
// colour), the month's best and hardest days, and the chosen day's reading.
// ═══════════════════════════════════════════════════════════════════════════
import { useState, useEffect, useId, useMemo, useRef, type CSSProperties } from 'react';
import { MoonPhase, NextMoonQuarter, SearchMoonQuarter } from 'astronomy-engine';
import { getAuthToken, type DayPlan } from '../utils/api';
import { GRADE, planReaches, usePickedMonth, type PlanFriend } from '../utils/day-plans';
import { BestDays, PlanDayReading, PlanPicker, RankBadge } from './DayPlans';
import { PlanetGlyph } from './ui/Glyph';
import {
  Button,
  IconButton,
  Mark,
  NightPanel,
  Page,
  PageHeader,
  Panel,
  ReadMore,
  Segmented,
  Skeleton,
  SkeletonText,
  StateLabel,
  cn,
  plainText,
  reducedMotion,
  refresh,
  type MarkKind,
} from '../redesign/ui';

interface CalAspect {
  transitPlanet: string; symbol: string; aspect: string; natalPoint: string;
  orb: number; house: number; lifeArea: string; plain: string; detail: string;
  financial: boolean; score: number;
}
interface CalDay {
  date: string;
  overallScore: number; overallLabel: string;
  financialScore: number; financialLabel: string;
  aspects: CalAspect[];
  moneyHouseTransits: Array<{ planet: string; symbol: string; house: number; plain: string; score: number }>;
  retrogrades: Array<{ planet: string; plain: string }>;
  moonPhase: string;
  dayRuler?: { planet: string; plain: string };
}
interface CalResponse {
  success: boolean; year: number; month: number; days: CalDay[];
  range: { start: string | null; end: string | null };
  error?: string;
}

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

// Tone keys (thresholds unchanged): the tint of a day, and its overall and money reads.
const overallTint = (s: number) =>
  s >= 30 ? 'excellent' : s >= 10 ? 'good' : s > -10 ? 'neutral' : s > -30 ? 'tense' : 'hard';
const overallTone = (s: number) => (s >= 10 ? 'good' : s > -10 ? 'neutral' : 'hard');
const finTone = (s: number) => (s >= 5 ? 'good' : s > -5 ? 'neutral' : 'hard');
const scoreTone = (s: number) => (s > 0 ? 'good' : s < 0 ? 'hard' : 'flat');
const signed = (s: number) => `${s > 0 ? '+' : s < 0 ? '−' : ''}${Math.abs(s)}`;

/** This page reads its good tones in green, not the app's gold: the gold tokens are
 * redefined as greens for everything inside the calendar, marks and labels included. */
const GREEN_TONES = {
  '--color-gold': '#3a9a5b',
  '--color-gold-ring': '#2f8f50',
  '--color-gold-ink': '#1f6b3a',
  '--color-gold-soft': '#e3f3e6',
  '--color-gold-bright': '#86dca0',
} as CSSProperties;

/** A day's cell: deeper green for a stronger good day, deeper rose for a harder one. */
const TINT: Readonly<Record<ReturnType<typeof overallTint>, string>> = {
  excellent: 'bg-[#cbe9d3] hover:bg-[#bce2c6]',
  good: 'bg-gold-soft hover:bg-[#d6eedc]',
  neutral: 'bg-paper hover:bg-mist',
  tense: 'bg-rose-soft hover:bg-[#f8d9df]',
  hard: 'bg-[#f5cdd6] hover:bg-[#f1bfca]',
};
/** The same read as a mark, so it shows in form as well as colour. */
const OVERALL_MARK: Readonly<Record<ReturnType<typeof overallTone>, MarkKind>> = { good: 'flow', neutral: 'rest', hard: 'test' };
const MONEY_INK: Readonly<Record<ReturnType<typeof finTone>, string>> = { good: 'text-gold-ink', neutral: 'text-ink-muted', hard: 'text-rose-ink' };
const SCORE_INK: Readonly<Record<ReturnType<typeof scoreTone>, string>> = { good: 'text-gold-ink', hard: 'text-rose-ink', flat: 'text-ink-muted' };

const phaseName = (phase: string) => {
  const words = phase.replace(/_/g, ' ').toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
};
const noonOf = (date: string) => new Date(`${date}T12:00:00Z`);
const longDate = (date: string) => noonOf(date).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });
const shortDate = (date: string) => noonOf(date).toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', timeZone: 'UTC' });
const withArticle = (label: string) => `${/^[aeiou]/i.test(label) ? 'an' : 'a'} ${label.toLowerCase()}`;

/** The Moon's phase angle (0 new, 90 first quarter, 180 full, 270 last quarter); null if it cannot be worked out. */
function moonAngle(date: Date): number | null {
  try {
    return MoonPhase(date);
  } catch {
    return null;
  }
}
const litShare = (angle: number) => Math.round(((1 - Math.cos((angle * Math.PI) / 180)) / 2) * 100);

/** The exact days of the new moon, first quarter, full moon and last quarter in a month (0, 1, 2, 3). */
function quarterDays(year: number, month: number): Map<string, number> {
  const days = new Map<string, number>();
  try {
    let quarter = SearchMoonQuarter(new Date(Date.UTC(year, month - 1, 1)));
    for (let guard = 0; guard < 6; guard++) {
      const at = quarter.time.date;
      if (at.getUTCFullYear() !== year || at.getUTCMonth() !== month - 1) break;
      days.set(at.toISOString().slice(0, 10), quarter.quarter);
      quarter = NextMoonQuarter(quarter);
    }
  } catch { /* the moons are a nicety; the calendar works without them */ }
  return days;
}
const QUARTER_NAMES = ['New moon', 'First quarter', 'Full moon', 'Last quarter'];

/** The near side's dark seas (maria), drawn roughly where they lie, so the large Moon reads as the Moon. */
const MARIA = [
  // Oceanus Procellarum and Mare Imbrium
  'M-8.6-2C-8.8-5.5-5.5-7.2-2.8-6.3C-.6-5.6-.4-3.4-1.9-2.2C-3.2-1.2-3.6.6-3.1 2.2C-2.6 3.9-4 5.6-5.8 5.2C-7.9 4.7-8.5 1.4-8.6-2Z',
  // Serenitatis and Tranquillitatis
  'M.6-4.6C2.2-5.6 3.9-4.6 3.6-3.1C5.2-2.6 5.4-.6 4.2.4C3.1 1.3 1.3.9.9-.4C.4-1.6-.6-3.5.6-4.6Z',
  // Crisium
  'M5.4-2.4a1.2.95 0 1 0 2.4 0a1.2.95 0 1 0-2.4 0Z',
  // Fecunditatis and Nectaris
  'M3.6 1.6C4.8 1 6.4 1.6 6.2 3C6 4.4 4.4 4.6 3.6 3.8C2.9 3.1 2.9 2.1 3.6 1.6Z',
  // Nubium
  'M-3.3 3.8a1.7 1.3 0 1 0 3.4 0a1.7 1.3 0 1 0-3.4 0Z',
];

/**
 * The Moon as it looks at a phase angle: the lit side bounded by the limb and
 * the terminator (a half-ellipse), on the dark disc. Waxing is lit on the
 * right, as seen from the northern hemisphere. With `maria`, the seas show on
 * the lit side.
 */
export function MoonDisc({ angle, size, lit, dark, ring, maria, className, label }: { angle: number; size: number; lit: string; dark: string; ring?: string; maria?: string; className?: string; label?: string }) {
  const clip = useId();
  const r = 10;
  const phase = ((angle % 360) + 360) % 360;
  const waxing = phase < 180;
  const k = Math.cos((phase * Math.PI) / 180);
  const rx = Math.abs(k) * r;
  const limb = waxing ? 1 : 0;
  const terminator = waxing ? (k > 0 ? 0 : 1) : k > 0 ? 1 : 0;
  const path = `M0 ${-r}A${r} ${r} 0 0 ${limb} 0 ${r}A${rx.toFixed(3)} ${r} 0 0 ${terminator} 0 ${-r}Z`;
  const shows = phase > 2 && phase < 358;
  return (
    <svg
      viewBox="-11.5 -11.5 23 23"
      width={size}
      height={size}
      className={cn('shrink-0', className)}
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      {maria && shows && (
        <defs>
          <clipPath id={clip}><path d={path} /></clipPath>
        </defs>
      )}
      <circle r={r} fill={dark} />
      {shows && <path d={path} fill={lit} />}
      {maria && shows && (
        <g clipPath={`url(#${clip})`} fill={maria}>
          {MARIA.map(d => <path key={d} d={d} />)}
        </g>
      )}
      {ring && <circle r={r} fill="none" stroke={ring} strokeWidth={1.6} />}
    </svg>
  );
}

/** Scrolls an element into view on phones, where the reading sits below the month. */
function revealBelow(element: HTMLElement | null) {
  if (!element || window.matchMedia('(min-width: 1024px)').matches) return;
  if (element.getBoundingClientRect().top < window.innerHeight * 0.8) return;
  element.scrollIntoView({ behavior: reducedMotion() ? 'auto' : 'smooth', block: 'start' });
}

export function PersonalCalendar() {
  const today = new Date();
  const [year, setYear] = useState(today.getUTCFullYear());
  const [month, setMonth] = useState(today.getUTCMonth() + 1); // 1-12
  const [data, setData] = useState<CalResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  // The chosen day, by date, so its reading always comes from the data on show.
  const [selectedDate, setSelectedDate] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  // Western ⇄ Kabbalah scoring system for the calendar (persisted)
  const [system, setSystem] = useState<'western' | 'kabbalah'>(() => {
    try { return localStorage.getItem('astro_cal_system') === 'kabbalah' ? 'kabbalah' : 'western'; }
    catch { return 'western'; }
  });
  // What the member is planning. A plan is read with the Western calendar:
  // another calendar shows its own month, so the plan is put away, and
  // choosing a plan turns the calendar to the Western one.
  const [plan, setPlan] = useState<DayPlan | null>(null);
  const switchSystem = (sys: 'western' | 'kabbalah') => {
    setSystem(sys);
    try { localStorage.setItem('astro_cal_system', sys); } catch { /* private mode */ }
    if (sys !== 'western') setPlan(null);
  };
  const choosePlan = (next: DayPlan | null) => {
    setPlan(next);
    if (next && system !== 'western') switchSystem('western');
  };
  const todayStr = today.toISOString().slice(0, 10);
  const currentYear = today.getUTCFullYear();
  const currentMonth = today.getUTCMonth() + 1;
  const showingCurrent = year === currentYear && month === currentMonth;
  const reading = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const token = getAuthToken();
    if (!token) { setError('login'); setLoading(false); return; }
    setLoading(true);
    setError(null);
    fetch(`/api/astrology/personal-calendar?year=${year}&month=${month}&system=${system}`, {
      headers: { Authorization: `Bearer ${token}` },
    })
      .then(async r => {
        const d = await r.json();
        if (!r.ok || !d.success) throw new Error(d.error || `HTTP ${r.status}`);
        setData(d);
        const todayInMonth = d.days.find((x: CalDay) => x.date === todayStr);
        if (todayInMonth) setTodayRead({ system, day: todayInMonth });
        // keep the chosen day if it is in the month on show; otherwise today, when it is
        setSelectedDate(prev => {
          if (prev && d.days.some((x: CalDay) => x.date === prev)) return prev;
          return d.days.some((x: CalDay) => x.date === todayStr) ? todayStr : null;
        });
      })
      .catch(e => setError(String(e.message || e)))
      .finally(() => setLoading(false));
  }, [year, month, system, attempt, todayStr]);

  // Today's reading for the night panel, kept while another month is on show.
  const [todayRead, setTodayRead] = useState<{ system: string; day: CalDay | null } | null>(null);
  useEffect(() => {
    if (showingCurrent || todayRead?.system === system) return;
    const token = getAuthToken();
    if (!token) return;
    let current = true;
    fetch(`/api/astrology/personal-calendar?year=${currentYear}&month=${currentMonth}&system=${system}`, { headers: { Authorization: `Bearer ${token}` } })
      .then(r => r.json())
      .then((d: CalResponse) => {
        if (current && d?.success) setTodayRead({ system, day: d.days.find(x => x.date === todayStr) ?? null });
      })
      .catch(() => { /* the panel keeps the Moon */ });
    return () => { current = false; };
  }, [showingCurrent, system, todayRead, currentYear, currentMonth, todayStr]);

  const nav = (delta: number) => {
    let m = month + delta, y = year;
    if (m < 1) { m = 12; y--; }
    if (m > 12) { m = 1; y++; }
    setYear(y); setMonth(m);
  };

  // bound navigation to the subscription window (with a month of slack each side)
  const bounds = useMemo(() => {
    const s = data?.range?.start ? new Date(data.range.start) : null;
    const e = data?.range?.end ? new Date(data.range.end) : null;
    return {
      minOk: !s || year * 12 + month > s.getUTCFullYear() * 12 + s.getUTCMonth(),
      maxOk: !e || year * 12 + month < e.getUTCFullYear() * 12 + e.getUTCMonth() + 2,
    };
  }, [data, year, month]);

  const firstWeekday = (new Date(Date.UTC(year, month - 1, 1)).getUTCDay() + 6) % 7; // Mon=0
  const daysInMonth = new Date(Date.UTC(year, month, 0)).getUTCDate();
  const shown = data && data.year === year && data.month === month && !loading ? data : null;
  const selected = shown?.days.find(d => d.date === selectedDate) ?? null;
  const quarters = useMemo(() => quarterDays(year, month), [year, month]);

  // Whom the plan is with: the month is then read for the plan too, once its
  // own days have come.
  const [company, setCompany] = useState<PlanFriend[]>([]);
  const companyIds = useMemo(() => company.map(f => f.id), [company]);
  const { picked, retry: retryPlan } = usePickedMonth(plan, year, month, companyIds, shown !== null);
  const planned = picked.state === 'read' && picked.month.year === year && picked.month.month === month ? picked.month : null;
  const plannedDays = useMemo(() => new Map((planned?.days ?? []).map(d => [d.date, d])), [planned]);

  const monthStats = useMemo(() => {
    if (!shown) return null;
    return {
      good: shown.days.filter(d => d.overallScore >= 10).length,
      bad: shown.days.filter(d => d.overallScore <= -10).length,
      finGood: shown.days.filter(d => d.financialScore >= 5).length,
    };
  }, [shown]);

  // The month's standouts, in date order: the best days, the hardest, the best for money.
  const standouts = useMemo(() => {
    if (!shown) return null;
    const byDate = (a: CalDay, b: CalDay) => a.date.localeCompare(b.date);
    const best = [...shown.days].filter(d => d.overallScore >= 10).sort((a, b) => b.overallScore - a.overallScore).slice(0, 5).sort(byDate);
    const hard = [...shown.days].filter(d => d.overallScore <= -10).sort((a, b) => a.overallScore - b.overallScore).slice(0, 5).sort(byDate);
    const money = [...shown.days].filter(d => d.financialScore >= 5).sort((a, b) => b.financialScore - a.financialScore).slice(0, 5).sort(byDate);
    return { best, hard, money };
  }, [shown]);

  const choose = (date: string) => {
    setSelectedDate(date);
    requestAnimationFrame(() => {
      revealBelow(reading.current);
      if (reading.current) refresh(reading.current);
    });
  };

  const todayDay = todayRead?.system === system ? todayRead.day : null;
  const todayKnown = todayRead?.system === system || (showingCurrent && shown !== null);
  const tonight = moonAngle(today);
  const readToday = () => {
    if (showingCurrent) {
      if (shown?.days.some(d => d.date === todayStr)) choose(todayStr);
      return;
    }
    setSelectedDate(todayStr);
    setYear(currentYear);
    setMonth(currentMonth);
  };

  // The month's best days for the plan: on a phone under the month, on a wide
  // screen beside it. `null` without a plan.
  const planBlock = planned ? (
    <BestDays month={planned} company={company} selected={selectedDate} onChoose={choose} onNextMonth={bounds.maxOk ? () => nav(1) : undefined} />
  ) : picked.state === 'failed' ? (
    <Panel className="flex flex-col items-start gap-3 md:p-8">
      <h3 className="font-display text-[24px] leading-tight text-ink">The days for your plan did not load</h3>
      <p className="text-[16px] leading-relaxed text-ink-2">{picked.message}</p>
      {picked.refused
        ? <Button variant="quiet" size="sm" onClick={() => setCompany([])}>Plan on your own</Button>
        : <Button variant="quiet" size="sm" icon="refresh" onClick={retryPlan}>Try again</Button>}
    </Panel>
  ) : picked.state !== 'off' ? (
    <Panel aria-hidden="true" className="flex flex-col gap-4 md:p-8">
      <Skeleton className="h-7 w-[60%]" />
      <SkeletonText lines={3} />
    </Panel>
  ) : null;

  const subline = system === 'kabbalah'
    ? 'Your days through the mazalot: seven channels, read by Ibn Ezra\'s rules.'
    : 'Your good and hard days, month by month, read from your own chart: one read for life, one for money.';

  return (
    <Page>
      <div className="flex flex-col gap-10 md:gap-12" style={GREEN_TONES}>
        <PageHeader
          title="Your calendar"
          lead={subline}
          aside={(
            <Segmented
              label="Scoring system"
              value={system}
              onChange={switchSystem}
              options={[{ value: 'western', label: 'Western' }, { value: 'kabbalah', label: 'Kabbalah' }]}
            />
          )}
        />

        {error !== 'login' && (
          <NightPanel data-settle>
            <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-5 gap-y-5 md:grid-cols-[auto_minmax(0,1fr)_auto] md:gap-x-9">
              {tonight !== null ? (
                <MoonDisc angle={tonight} size={96} lit="#eee8fb" dark="#31285a" maria="#ddd5f1" className="size-[64px] md:size-[96px]" label={`The Moon tonight, ${litShare(tonight)}% lit`} />
              ) : <span />}
              <div className="flex min-h-[112px] min-w-0 flex-col justify-center gap-1.5 md:min-h-[96px]">
                {todayKnown ? (
                  <>
                    <p className="font-display text-[26px] leading-[1.12] text-night-ink [text-wrap:balance] md:text-[36px]">
                      {todayDay ? `Today is ${withArticle(todayDay.overallLabel)}.` : longDate(todayStr)}
                    </p>
                    <p className="text-[16px] leading-relaxed text-night-ink-2 md:text-[17px]">
                      {todayDay && <span className={cn('font-semibold', finTone(todayDay.financialScore) === 'good' ? 'text-gold-bright' : finTone(todayDay.financialScore) === 'hard' ? 'text-rose-bright' : 'text-night-ink')}>{todayDay.financialLabel}. </span>}
                      {todayDay ? `${phaseName(todayDay.moonPhase)} moon` : 'The Moon tonight'}{tonight !== null ? `, ${litShare(tonight)}% lit.` : '.'}
                    </p>
                  </>
                ) : (
                  <div aria-hidden="true" className="flex flex-col gap-3">
                    <Skeleton tone="night" className="h-8 w-[70%] max-w-[360px]" />
                    <Skeleton tone="night" className="h-4 w-[50%] max-w-[260px]" />
                  </div>
                )}
              </div>
              <Button variant="night" onClick={readToday} iconEnd={showingCurrent ? 'chevronDown' : undefined} className="col-span-2 md:col-span-1 hover:bg-[#a3e6b6] active:bg-[#6fcf8c]">
                {showingCurrent ? 'Read today' : 'Back to today'}
              </Button>
            </div>
          </NightPanel>
        )}

        <section data-settle aria-labelledby="calendar-month" className="flex flex-col gap-6">
          <div className="flex items-center justify-between gap-4">
            <h2 id="calendar-month" className="font-display text-[28px] leading-[1.1] text-ink md:text-[38px]" aria-live="polite">
              {MONTHS[month - 1]} {year}
            </h2>
            <div className="flex items-center gap-1">
              <IconButton icon="chevronLeft" label="Previous month" onClick={() => nav(-1)} disabled={!bounds.minOk} className="disabled:cursor-not-allowed disabled:opacity-40" />
              <IconButton icon="chevronRight" label="Next month" onClick={() => nav(1)} disabled={!bounds.maxOk} className="disabled:cursor-not-allowed disabled:opacity-40" />
            </div>
          </div>

          {error === 'login' ? (
            <Panel className="flex max-w-[640px] flex-col gap-2">
              <h3 className="font-display text-[26px] leading-tight text-ink">Log in to see your calendar</h3>
              <p className="text-[17px] leading-relaxed text-ink-2">Your calendar is read from your own chart, so it needs your account.</p>
            </Panel>
          ) : error ? (
            <Panel className="flex max-w-[640px] flex-col items-start gap-4">
              {/birth data/i.test(error) ? (
                <>
                  <h3 className="font-display text-[26px] leading-tight text-ink">Your calendar needs your birth chart</h3>
                  <p className="text-[17px] leading-relaxed text-ink-2">Enter your birth data in Your chart first. The calendar is computed from your natal chart.</p>
                  <Button
                    iconEnd="arrowUpRight"
                    onClick={() => {
                      window.history.pushState({ tab: 'personal', crypto: null }, '', '/personal');
                      window.dispatchEvent(new PopStateEvent('popstate', { state: { tab: 'personal', crypto: null } }));
                    }}
                  >
                    Go to your chart
                  </Button>
                </>
              ) : (
                <>
                  <h3 className="font-display text-[26px] leading-tight text-ink">The calendar did not load</h3>
                  <p className="text-[17px] leading-relaxed text-ink-2">Try again in a moment.</p>
                  <p className="text-[14px] text-ink-muted">{error}</p>
                  <Button icon="refresh" onClick={() => setAttempt(n => n + 1)}>Try again</Button>
                </>
              )}
            </Panel>
          ) : (
            <>
            <PlanPicker plan={plan} onPlan={choosePlan} company={company} onCompany={setCompany} reaches={planReaches(year, month)} western={system === 'western'} />
            <div className="grid gap-8 lg:grid-cols-[minmax(0,1.08fr)_minmax(0,1fr)] lg:items-start lg:gap-10">
              <div className="flex flex-col gap-6 lg:sticky lg:top-[88px]">
                <Panel className="p-3 sm:p-5 md:p-6">
                  <div className="grid grid-cols-7 gap-1 sm:gap-1.5" role="presentation">
                    {WEEKDAYS.map(w => (
                      <p key={w} aria-hidden="true" className="pb-1.5 text-center text-[13px] font-semibold text-ink-muted">{w}</p>
                    ))}
                    {Array.from({ length: firstWeekday }, (_, i) => <span key={`pad-${i}`} aria-hidden="true" />)}
                    {shown
                      ? shown.days.map(d => {
                        const dayNum = parseInt(d.date.slice(8), 10);
                        const isToday = d.date === todayStr;
                        const isSel = selectedDate === d.date;
                        const quarter = quarters.get(d.date);
                        const money = finTone(d.financialScore);
                        // With a plan the day takes the plan's colour, and the best days carry their place.
                        const forPlan = plannedDays.get(d.date);
                        const read = forPlan ? `${forPlan.label}${forPlan.rank ? `, best day ${forPlan.rank}` : ''}` : `${d.overallLabel}, ${d.financialLabel}`;
                        return (
                          <button
                            key={d.date}
                            type="button"
                            onClick={() => choose(d.date)}
                            title={forPlan ? forPlan.label : `${d.overallLabel} · ${d.financialLabel}`}
                            aria-pressed={isSel}
                            aria-label={`${longDate(d.date)}${isToday ? ', today' : ''}: ${read}${quarter !== undefined ? `, ${QUARTER_NAMES[quarter]}` : ''}`}
                            className={cn(
                              'relative flex h-[54px] min-w-0 flex-col justify-between rounded-[12px] px-1.5 pb-1.5 pt-1 text-left transition-colors duration-200 sm:h-[64px] sm:rounded-[14px] sm:px-2 sm:pb-2 sm:pt-1.5 lg:h-[56px]',
                              forPlan ? GRADE[forPlan.grade].tint : TINT[overallTint(d.overallScore)],
                              isSel && 'shadow-[inset_0_0_0_2px_var(--color-violet)]',
                            )}
                          >
                            <span
                              className={cn(
                                'inline-grid place-items-center self-start text-[15px] font-semibold tabular-nums leading-none sm:text-[16px]',
                                isToday ? 'size-[24px] rounded-full bg-ink text-vellum sm:size-[26px]' : 'h-[24px] text-ink sm:h-[26px]',
                                forPlan?.past && 'opacity-50',
                              )}
                            >
                              {dayNum}
                            </span>
                            <span className="flex items-center justify-between gap-0.5">
                              {forPlan ? (
                                <span className={cn('flex items-center', forPlan.past && 'opacity-50')}>
                                  {forPlan.rank ? <RankBadge rank={forPlan.rank} /> : <Mark kind={GRADE[forPlan.grade].mark} className="size-[8px] sm:size-[10px]" />}
                                </span>
                              ) : (
                                <span className="flex items-center gap-1 sm:gap-1.5">
                                  <Mark kind={OVERALL_MARK[overallTone(d.overallScore)]} className="size-[8px] sm:size-[10px]" />
                                  <span className={cn('text-[11px] font-bold leading-none sm:text-[12.5px]', MONEY_INK[money])}>$</span>
                                </span>
                              )}
                              {quarter !== undefined && (
                                <MoonDisc angle={quarter * 90} size={11} lit="#fdfcff" dark="#6a6490" ring="#6a6490" />
                              )}
                            </span>
                          </button>
                        );
                      })
                      : Array.from({ length: daysInMonth }, (_, i) => (
                        <Skeleton key={i} className="h-[54px] rounded-[12px] sm:h-[64px] sm:rounded-[14px] lg:h-[56px]" />
                      ))}
                  </div>
                  {loading && <span role="status" className="sr-only">Reading your sky for {MONTHS[month - 1]}</span>}
                </Panel>

                <ul className="flex flex-wrap gap-x-5 gap-y-2 px-1 text-[14px] text-ink-2">
                  {planned ? (
                    <>
                      <li className="inline-flex items-center gap-2"><Mark kind="flow" />Good for it</li>
                      <li className="inline-flex items-center gap-2"><Mark kind="rest" />Fair</li>
                      <li className="inline-flex items-center gap-2"><Mark kind="test" />Better skipped</li>
                      {planned.best.length > 0 && <li className="inline-flex items-center gap-2"><RankBadge rank={1} />Best days left</li>}
                    </>
                  ) : (
                    <>
                      <li className="inline-flex items-center gap-2"><Mark kind="flow" />Good day</li>
                      <li className="inline-flex items-center gap-2"><Mark kind="rest" />Neutral</li>
                      <li className="inline-flex items-center gap-2"><Mark kind="test" />Hard day</li>
                      <li className="inline-flex items-center gap-2"><span aria-hidden="true" className="font-bold text-gold-ink">$</span>Money read, green when good</li>
                    </>
                  )}
                  <li className="inline-flex items-center gap-2"><MoonDisc angle={180} size={12} lit="#fdfcff" dark="#6a6490" ring="#6a6490" />Moon quarters</li>
                </ul>

                {planBlock && <div className="lg:hidden">{planBlock}</div>}

                {monthStats && standouts ? (
                  <div className="flex flex-col gap-3 px-1">
                    <Standout kind="flow" label={`${monthStats.good} good ${monthStats.good === 1 ? 'day' : 'days'}`} days={standouts.best} selected={selectedDate} onChoose={choose} />
                    <Standout kind="test" label={`${monthStats.bad} difficult ${monthStats.bad === 1 ? 'day' : 'days'}`} days={standouts.hard} selected={selectedDate} onChoose={choose} />
                    <Standout money label={`${monthStats.finGood} favourable for money`} days={standouts.money} selected={selectedDate} onChoose={choose} />
                  </div>
                ) : (
                  <div aria-hidden="true" className="flex flex-col gap-4 px-1">
                    {[0, 1, 2].map(i => <Skeleton key={i} className="h-5 w-[70%]" />)}
                  </div>
                )}
              </div>

              <div className="flex min-w-0 flex-col gap-6">
                {planBlock && <div className="hidden lg:block">{planBlock}</div>}
                <div ref={reading} className="flex scroll-mt-[88px] flex-col gap-6">
                  {!shown ? (
                    <Panel aria-hidden="true" className="flex flex-col gap-5">
                      <Skeleton className="h-9 w-[65%]" />
                      <Skeleton className="h-4 w-[45%]" />
                      <SkeletonText lines={4} />
                      <SkeletonText lines={3} />
                    </Panel>
                  ) : selected ? (
                    <>
                      {planned && plannedDays.has(selected.date) && (
                        <PlanDayReading month={planned} day={plannedDays.get(selected.date)!} company={company} />
                      )}
                      <DayReading day={selected} isToday={selected.date === todayStr} />
                    </>
                  ) : (
                    <Panel className="flex flex-col gap-2">
                      <h3 className="font-display text-[28px] leading-tight text-ink">Pick a day</h3>
                      <p className="text-[17px] leading-relaxed text-ink-2">Its full reading opens here.</p>
                    </Panel>
                  )}
                </div>
              </div>
            </div>
            </>
          )}
        </section>
      </div>
    </Page>
  );
}

/** One line of the month's standouts: the count, then the days themselves to open. */
function Standout({ kind, money, label, days, selected, onChoose }: {
  kind?: MarkKind;
  money?: boolean;
  label: string;
  days: CalDay[];
  selected: string | null;
  onChoose: (date: string) => void;
}) {
  return (
    <div className="flex flex-col gap-0.5">
      {money ? (
        <span className="inline-flex items-center gap-2 text-[15px] font-semibold text-gold-ink">
          <span aria-hidden="true" className="inline-grid w-[11px] place-items-center font-bold">$</span>{label}
        </span>
      ) : (
        <StateLabel kind={kind ?? 'rest'} className="text-[15px]">{label}</StateLabel>
      )}
      <span className="-ml-2 flex flex-wrap items-center">
        {days.length === 0 ? (
          <span className="py-2 pl-2 text-[15px] text-ink-muted">None this month</span>
        ) : (
          days.map(d => (
            <button
              key={d.date}
              type="button"
              onClick={() => onChoose(d.date)}
              aria-pressed={selected === d.date}
              className={cn(
                'inline-flex min-h-11 items-center rounded-[10px] px-2 text-[15px] font-semibold tabular-nums transition-colors duration-200',
                selected === d.date ? 'bg-violet-soft text-violet-deep' : 'text-violet-ink hover:bg-mist hover:text-violet-deep',
              )}
            >
              {shortDate(d.date)}
            </button>
          ))
        )}
      </span>
    </div>
  );
}

/** The chosen day: its two reads first, then what the sky does to the chart, the rest one tap away. */
function DayReading({ day, isToday }: { day: CalDay; isToday: boolean }) {
  const angle = moonAngle(noonOf(day.date));
  const overall = overallTone(day.overallScore);
  const money = finTone(day.financialScore);
  const takeaway = day.overallScore < -5 && day.financialScore >= 5
    ? { kind: 'flow' as const, text: 'Tense overall, while your money houses are well supported. Trade calmly and skip the drama elsewhere.' }
    : day.overallScore >= 5 && day.financialScore <= -5
      ? { kind: 'test' as const, text: 'A good day for living and a poor one for moving money. Enjoy it and let the portfolio rest.' }
      : null;
  const [first, rest] = [day.aspects.slice(0, 3), day.aspects.slice(3)];
  return (
    <Panel className="flex flex-col gap-8 md:p-9">
      <header className="flex flex-col gap-4">
        <h3 className="font-display text-[30px] leading-[1.08] text-ink [text-wrap:balance] md:text-[38px]">
          {isToday ? `Today, ${longDate(day.date)}` : longDate(day.date)}
        </h3>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2.5">
          <StateLabel kind={OVERALL_MARK[overall]} className="text-[16px]">
            {day.overallLabel} <span className="tabular-nums">{signed(day.overallScore)}</span>
          </StateLabel>
          <span className={cn('inline-flex items-center gap-2 text-[16px] font-semibold', MONEY_INK[money])}>
            <span aria-hidden="true" className="inline-grid w-[11px] place-items-center font-bold">$</span>
            {day.financialLabel}
          </span>
          <span className="inline-flex items-center gap-2 text-[16px] text-ink-2">
            {angle !== null && <MoonDisc angle={angle} size={18} lit="#fdfcff" dark="#6a6490" ring="#6a6490" />}
            {phaseName(day.moonPhase)}
          </span>
        </div>
      </header>

      {takeaway && (
        <p className="flex items-start gap-3 text-[18px] leading-relaxed text-ink [text-wrap:pretty]">
          <Mark kind={takeaway.kind} className="mt-[9px]" />
          <span>{takeaway.text}</span>
        </p>
      )}

      {day.dayRuler && (
        <p className="flex items-start gap-3 text-[17px] leading-relaxed text-ink-soft">
          <span aria-hidden="true" className="mt-1 text-violet-ink"><PlanetGlyph name={day.dayRuler.planet} size={20} /></span>
          <span>{plainText(day.dayRuler.plain)}</span>
        </p>
      )}

      <section className="flex flex-col gap-4">
        <h4 className="text-[17px] font-semibold text-ink">What the sky does to your chart</h4>
        {day.aspects.length === 0 ? (
          <p className="text-[16px] leading-relaxed text-ink-2">A quiet sky: no tight aspects to your chart today.</p>
        ) : (
          <>
            <ul className="flex flex-col gap-5">{first.map((a, i) => <AspectRow key={i} aspect={a} />)}</ul>
            {rest.length > 0 && (
              <ReadMore label={`All ${day.aspects.length} contacts`} lessLabel="Show fewer">
                <ul className="flex flex-col gap-5 pb-2">{rest.map((a, i) => <AspectRow key={i} aspect={a} />)}</ul>
              </ReadMore>
            )}
          </>
        )}
      </section>

      {day.retrogrades.length > 0 && (
        <section className="flex flex-col gap-3">
          <h4 className="text-[17px] font-semibold text-ink">Planets in retrograde</h4>
          <ul className="flex flex-col gap-3">
            {day.retrogrades.map(r => (
              <li key={r.planet} className="flex items-start gap-3 text-[16px] leading-relaxed text-ink-2">
                <span aria-hidden="true" className="mt-1 text-rose-ink"><PlanetGlyph name={r.planet} size={18} /></span>
                <span><span className="sr-only">{r.planet} retrograde: </span>{plainText(r.plain)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {day.moneyHouseTransits.length > 0 && (
        <section className="flex flex-col gap-3">
          <h4 className="text-[17px] font-semibold text-ink">In your money houses today</h4>
          <ul className="flex flex-col gap-3">
            {day.moneyHouseTransits.map(m => {
              const tone = scoreTone(m.score);
              return (
                <li key={m.planet} className="flex items-start gap-3 text-[16px] leading-relaxed text-ink-2">
                  <span aria-hidden="true" className={cn('mt-1 flex items-center gap-1.5', SCORE_INK[tone])}>
                    <span className="w-[10px] text-[11px]">{m.score > 0 ? '▲' : m.score < 0 ? '▼' : '•'}</span>
                    <PlanetGlyph name={m.planet} size={18} />
                  </span>
                  <span>
                    <span className="sr-only">{m.score > 0 ? 'Supports money: ' : m.score < 0 ? 'Presses on money: ' : ''}</span>
                    {plainText(m.plain)}
                  </span>
                </li>
              );
            })}
          </ul>
        </section>
      )}
    </Panel>
  );
}

function AspectRow({ aspect }: { aspect: CalAspect }) {
  const tone = scoreTone(aspect.score);
  return (
    <li className="flex items-start gap-3">
      <span aria-hidden="true" className={cn('mt-1', SCORE_INK[tone])}><PlanetGlyph name={aspect.transitPlanet} size={20} /></span>
      <div className="flex min-w-0 flex-col gap-1">
        <p className="text-[16px] leading-relaxed text-ink">
          {plainText(aspect.plain)}
          {aspect.financial && (
            <span className="ml-1.5 font-bold text-gold-ink" title="Counts toward the money read">
              <span aria-hidden="true">$</span>
              <span className="sr-only">(counts toward the money read)</span>
            </span>
          )}
        </p>
        <p className="text-[14px] leading-snug text-ink-muted">{plainText(aspect.detail)}</p>
      </div>
    </li>
  );
}
