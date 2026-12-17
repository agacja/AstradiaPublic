import { useEffect, useMemo, useState } from 'react';
import {
  deleteHermetic,
  loadHermeticDay,
  loadHermeticInsights,
  loadHermeticMonth,
  loadHermeticReading,
  saveHermetic,
  type HermeticDay,
  type HermeticEntry,
  type HermeticHour,
  type HermeticHours,
  type HermeticInsights,
  type HermeticMonth,
  type HermeticPersonal,
  type HermeticReading,
  type HermeticWeekLaw,
  type SavedHermetic,
} from '../utils/wellbeing-api';
import { localNoon } from '../utils/wellbeing';
import { placeIfAllowed } from '../utils/place';
import { PlanetGlyph } from './ui/Glyph';
import { Button, Card, cn, Disclosure, Field, Icon, IconButton, Label, NightPanel, Section, Skeleton, SkeletonText, Switch, TextArea, TextInput } from '../redesign/ui';

/**
 * The Hermetic journal: the day's law from The Kybalion, read on the night
 * panel and for the member from their chart, written about below, beside the
 * wellbeing check-ins. The server chooses the law, reads the chart and keeps
 * the entries encrypted.
 */

const message = (e: unknown) => (e instanceof Error ? e.message : 'The journal is unavailable. Please try again.');
const zone = () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
const monthLabel = (month: string) => localNoon(`${month}-01`).toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
const shortDate = (date: string) => localNoon(date).toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' });
const clock = (iso: string) => new Date(iso).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
function shiftMonth(month: string, by: number): string {
  const [y, m] = month.split('-').map(Number);
  const d = new Date(y, m - 1 + by, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`;
}
/** "the Sun", "the Moon", "Mars". */
const planetName = (planet: string) => (planet === 'Sun' || planet === 'Moon' ? `the ${planet}` : planet);

/** The day's law: its planet, its name, the law in one word and in the book's own words, what it means and the day's practice. */
function LawPanel({ day }: { day: HermeticDay }) {
  const { law } = day;
  return (
    <NightPanel>
      <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)] lg:gap-12">
        <div className="flex flex-col gap-4">
          <p className="flex items-center gap-2.5 text-[15px] font-semibold text-night-muted">
            <PlanetGlyph name={law.planet} size={20} title="" className="text-gold-bright" />
            {law.day}, the day of {planetName(law.planet)}
          </p>
          <div className="flex flex-col gap-2">
            <h2 className="font-display text-[34px] leading-[1.05] text-night-ink md:text-[46px]">The Principle of {law.name}</h2>
            <p className="text-[16px] font-semibold text-gold-bright">In a word: {law.keyword.toLowerCase()}</p>
          </div>
          <p className="max-w-[34ch] font-display text-[22px] italic leading-[1.3] text-night-ink [text-wrap:balance] md:text-[26px]">“{law.axiom}”</p>
          <p className="text-[14px] text-night-muted">The Kybalion, 1908</p>
        </div>
        <div className="flex flex-col gap-5">
          <p className="text-[17px] leading-[1.6] text-night-ink-2">{law.meaning}</p>
          <div className="flex flex-col gap-2 rounded-[18px] bg-night-2 p-[18px] md:rounded-[20px] md:px-[22px] md:py-5">
            <p className="text-[15px] font-semibold text-gold-bright">Today’s practice</p>
            <p className="text-[16px] leading-[1.55] text-night-ink-2">{law.practice}</p>
          </div>
        </div>
      </div>
    </NightPanel>
  );
}

/** The seven laws in the order of the week: each day, its planet and its law in one word. It says why a day has the law it has. */
function WeekLaws({ week, marked }: { week: HermeticWeekLaw[]; marked?: string }) {
  return (
    <ul className="m-0 grid list-none gap-1 p-0 sm:grid-cols-2 sm:gap-x-6">
      {week.map((d) => {
        const on = d.law === marked;
        return (
          <li key={d.law} aria-current={on ? 'true' : undefined} className={cn('flex items-center gap-3 rounded-[14px] px-2.5 py-2', on && 'bg-violet-wash')}>
            <span className={cn('grid size-9 shrink-0 place-items-center rounded-full text-violet-ink', on ? 'bg-vellum' : 'bg-violet-wash')}>
              <PlanetGlyph name={d.planet} size={16} title="" />
            </span>
            <span className="flex min-w-0 flex-col">
              <span className="text-[13.5px] text-ink-muted">
                {d.day}, the day of {planetName(d.planet)}
              </span>
              <span className="text-[16px] text-ink-2">
                <span className="font-semibold text-ink">{d.name}</span> · {d.keyword.toLowerCase()}
              </span>
            </span>
          </li>
        );
      })}
    </ul>
  );
}

/** Under the day's law, three things to open: more about the law, the law of every day of the week, and where the laws come from. */
function LearnCard({ day }: { day: HermeticDay }) {
  const { law } = day;
  return (
    <Card className="flex flex-col gap-4">
      <Disclosure title="More about this law">
        <div className="flex max-w-[70ch] flex-col gap-4 pb-1 pt-1">
          <p className="text-[14.5px] text-ink-muted">From the chapter {law.chapter}</p>
          <p className="text-[16px] leading-relaxed text-ink-2">{law.how}</p>
          <p className="text-[16px] leading-relaxed text-ink-2">
            <span className="font-semibold text-ink">Watch for: </span>
            {law.watch}
          </p>
          <p className="text-[16px] leading-relaxed text-ink-2">{law.study}</p>
          <ol className="m-0 flex list-decimal flex-col gap-2 pl-5 text-[16px] leading-relaxed text-ink-2">
            {law.steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
        </div>
      </Disclosure>
      {day.week && (
        <Disclosure title="The seven laws of the week" className="border-t border-line pt-4">
          <div className="flex flex-col gap-3 pb-1 pt-1">
            <p className="text-[14.5px] text-ink-muted">Each day has its planet, and each planet its law.</p>
            <WeekLaws week={day.week} marked={law.id} />
          </div>
        </Disclosure>
      )}
      <Disclosure title="Where the laws come from" className="border-t border-line pt-4">
        <p className="max-w-[70ch] pb-1 pt-1 text-[15px] leading-relaxed text-ink-2">{day.source}</p>
      </Disclosure>
    </Card>
  );
}

/** One reading from the member's chart: what it is, its law when it has one, and the reading. */
function Reading({ planet, label, name, word, title, text }: { planet: string; label: string; name?: string; word?: string; title?: string; text: string }) {
  return (
    <Card className="flex flex-col gap-3">
      <div className="flex items-center gap-3.5">
        <span className="grid size-11 shrink-0 place-items-center rounded-full bg-violet-wash text-violet-ink">
          <PlanetGlyph name={planet} size={20} title="" />
        </span>
        <div className="flex min-w-0 flex-col gap-0.5">
          <Label>{label}</Label>
          {name && <h4 className="font-display text-[24px] leading-tight text-ink">The Principle of {name}</h4>}
          {word && <p className="text-[14px] text-ink-muted">In a word: {word}</p>}
        </div>
      </div>
      {title && <p className="text-[16px] font-semibold leading-snug text-ink">{title}</p>}
      <p className="text-[16px] leading-[1.6] text-ink-soft">{text}</p>
    </Card>
  );
}

/** The day read for the member, one card for each reading: where the day's law works, their own law for the day, and the law of their chart. */
function PersonalCards({ personal, week }: { personal: HermeticPersonal | null; week: HermeticWeekLaw[] }) {
  if (!personal) {
    return (
      <Card>
        <p className="max-w-[62ch] text-[16px] leading-relaxed text-ink-2">Add your birth details on your birth chart to see your own law each day, where it works in your life and the law of your chart.</p>
      </Card>
    );
  }
  const { today, where, lifelong } = personal;
  const word = (law: string) => week.find((d) => d.law === law)?.keyword.toLowerCase();
  return (
    <div className="flex flex-col gap-4 pt-3">
      <div className="flex flex-col gap-1.5">
        <h3 className="font-display text-[28px] leading-tight text-ink md:text-[34px]">For you</h3>
        <p className="max-w-[60ch] text-[16px] leading-relaxed text-ink-2">The day’s law is the same for everyone. These three are read from your birth chart.</p>
      </div>
      <div className="grid gap-4 lg:grid-cols-3">
        <Reading planet={where.planet} label="Where the day’s law works for you" text={where.text} />
        <Reading planet={today.planet} label="Your own law today" name={today.name} word={word(today.law)} title={today.title} text={today.text} />
        {lifelong && <Reading planet={lifelong.planet} label="Your law for life" name={lifelong.name} word={word(lifelong.law)} text={lifelong.text} />}
      </div>
    </div>
  );
}

/**
 * The planetary hours of the day: the hour now and what it is good for, then
 * every hour, what each planet's hours are good for and how they are counted.
 */
function HoursCard({ hours, mine, today }: { hours: HermeticHours; mine: string | null; today: boolean }) {
  // The hour now, looked at again each minute.
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!today) return;
    const timer = window.setInterval(() => setNow(Date.now()), 60_000);
    return () => window.clearInterval(timer);
  }, [today]);
  const before = hours.before ?? [];
  const whole = [...before, ...hours.hours];
  const at = today ? whole.findIndex((h) => Date.parse(h.start) <= now && now < Date.parse(h.end)) : -1;
  const current = at >= 0 ? whole[at] : null;
  const next = at >= 0 ? whole[at + 1] : undefined;
  // The seven planets in the order of the day's hours.
  const goods = hours.hours.slice(0, 7).filter((h) => h.good);
  const parts: [string, HermeticHour[]][] = [
    ['Before sunrise, still the night of the day before', before],
    [`Day, from ${clock(hours.sunrise)}`, hours.hours.filter((h) => !h.night)],
    [`Night, from ${clock(hours.sunset)}`, hours.hours.filter((h) => h.night)],
  ];
  return (
    <Section title="Planetary hours" description={hours.about ?? 'Twelve hours from sunrise to sunset and twelve through the night, each belonging to a planet.'}>
      {current && (
        <NightPanel className="md:p-9">
          <div className="flex flex-col gap-4">
            <p className="text-[15px] font-semibold text-gold-bright">Now, {hours.place}</p>
            <div className="flex items-center gap-4">
              <PlanetGlyph name={current.planet} size={34} title="" className="shrink-0 text-gold-bright" />
              <div className="flex min-w-0 flex-col gap-1">
                <h3 className="font-display text-[30px] leading-[1.08] text-night-ink md:text-[40px]">The hour of {planetName(current.planet)}</h3>
                <p className="text-[15px] text-night-muted">Until {clock(current.end)}</p>
              </div>
            </div>
            {current.good && <p className="max-w-[52ch] text-[18px] leading-[1.5] text-night-ink">{current.good}</p>}
            {next && (
              <p className="text-[14px] text-night-muted">
                Next: {planetName(next.planet)}, from {clock(next.start)}
              </p>
            )}
          </div>
        </NightPanel>
      )}
      <Card className="flex flex-col gap-4 p-4 md:p-7">
        <Disclosure title="All the hours of the day" defaultOpen={!current}>
          <div className="flex flex-col gap-5 pb-1 pt-1">
            {mine && <p className="text-[15px] text-ink-muted">The hours of {planetName(mine)}, the planet of your law today, are filled.</p>}
            {parts.map(
              ([title, part]) =>
                part.length > 0 && (
                  <div key={title} className="flex flex-col gap-3">
                    <p className="text-[15px] font-semibold text-ink">{title}</p>
                    <div className="grid grid-cols-3 gap-2 sm:grid-cols-4 md:grid-cols-6">
                      {part.map((h) => {
                        const yours = h.planet === mine;
                        return (
                          <div
                            key={h.start}
                            title={h.good}
                            className={cn(
                              'flex flex-col gap-1 rounded-[14px] border px-3 py-2.5',
                              yours ? 'border-violet bg-violet-wash' : 'border-line bg-vellum',
                              h === current && 'ring-2 ring-violet ring-offset-2 ring-offset-vellum',
                            )}
                          >
                            <span className="text-[13px] tabular-nums text-ink-muted">{clock(h.start)}</span>
                            <span className={cn('flex items-center gap-1.5 text-[15px] font-semibold', yours ? 'text-violet-ink' : 'text-ink')}>
                              <PlanetGlyph name={h.planet} size={15} title="" />
                              {h.planet}
                            </span>
                          </div>
                        );
                      })}
                    </div>
                  </div>
                ),
            )}
          </div>
        </Disclosure>
        {goods.length > 0 && (
          <Disclosure title="What each hour is good for" className="border-t border-line pt-4">
            <ul className="m-0 grid list-none gap-x-10 gap-y-3 p-0 pb-1 pt-1 md:grid-cols-2">
              {goods.map((h) => (
                <li key={h.planet} className="flex items-baseline gap-3">
                  <PlanetGlyph name={h.planet} size={16} title="" className="shrink-0 translate-y-[2px] text-violet-ink" />
                  <p className="text-[16px] leading-[1.5] text-ink-2">
                    <span className="font-semibold text-ink">{h.planet}. </span>
                    {h.good}
                  </p>
                </li>
              ))}
            </ul>
          </Disclosure>
        )}
        {hours.count && (
          <Disclosure title="How the hours are counted" className="border-t border-line pt-4">
            <p className="max-w-[70ch] pb-1 pt-1 text-[16px] leading-relaxed text-ink-2">{hours.count}</p>
          </Disclosure>
        )}
      </Card>
    </Section>
  );
}

/** What the journal shows over four months, and a question from the quietest law. */
function InsightsCard({ insights }: { insights: HermeticInsights }) {
  const most = Math.max(1, ...insights.laws.map((l) => l.count));
  return (
    <Card className="flex flex-col gap-5">
      <p className="max-w-[64ch] text-[17px] leading-[1.6] text-ink">{insights.note}</p>
      {insights.entries > 0 && (
        <ul className="m-0 grid list-none grid-cols-1 gap-x-8 gap-y-2.5 p-0 sm:grid-cols-2">
          {insights.laws.map((l) => (
            <li key={l.law} className="grid grid-cols-[22px_minmax(0,9rem)_minmax(0,1fr)_28px] items-center gap-2 text-[15px]">
              <PlanetGlyph name={l.planet} size={16} title="" className="text-violet-ink" />
              <span className="truncate text-ink">{l.name}</span>
              <span className="h-2 rounded-full bg-mist">
                <span className="block h-2 rounded-full bg-violet" style={{ width: `${(l.count / most) * 100}%` }} />
              </span>
              <span className="text-right tabular-nums text-ink-muted">{l.count}</span>
            </li>
          ))}
        </ul>
      )}
      {insights.question && <p className="max-w-[60ch] font-display text-[20px] italic leading-snug text-ink-2">{insights.question}</p>}
    </Card>
  );
}

/** Today's law, small, on the Today view of Wellbeing. */
export function HermeticToday({ token, today, onOpen }: { token: string; today: string; onOpen: () => void }) {
  const [day, setDay] = useState<HermeticDay | null | 'failed'>(null);
  useEffect(() => {
    const controller = new AbortController();
    loadHermeticDay(token, today, controller.signal)
      .then(setDay)
      .catch(() => !controller.signal.aborted && setDay('failed'));
    return () => controller.abort();
  }, [token, today]);
  if (day === 'failed') return null;
  return (
    <Section title="Today’s Hermetic law" description="One of the seven principles of The Kybalion for each day of the week, with a practice and questions for your Hermetic journal.">
      <Card className="flex flex-col gap-5 md:flex-row md:items-center md:justify-between md:gap-10">
        {day ? (
          <div className="flex min-w-0 items-start gap-4">
            <span className="mt-1 grid size-12 shrink-0 place-items-center rounded-full bg-violet-wash text-violet-ink">
              <PlanetGlyph name={day.law.planet} size={22} title="" />
            </span>
            <div className="flex min-w-0 flex-col gap-1.5">
              <p className="text-[15px] font-semibold text-violet-ink">
                {day.law.day} · {day.law.keyword}
              </p>
              <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">The Principle of {day.law.name}</h3>
              <p className="max-w-[56ch] font-display text-[19px] italic leading-snug text-ink-2">“{day.law.axiom}”</p>
            </div>
          </div>
        ) : (
          <div className="flex min-w-0 flex-1 flex-col gap-3">
            <Skeleton className="h-5 w-40" />
            <Skeleton className="h-8 w-3/4" />
            <SkeletonText lines={1} />
          </div>
        )}
        <Button variant="quiet" icon="edit" onClick={onOpen} className="shrink-0 self-start md:self-center">
          Write in the Hermetic journal
        </Button>
      </Card>
    </Section>
  );
}

interface JournalProps {
  token: string;
  date: string;
  busy: boolean;
  setBusy: (busy: boolean) => void;
  onDirty: (dirty: boolean) => void;
  onOpenDay: (date: string) => void;
}

/** A day of the Hermetic journal: its law, the member's own reading, the entry, the hours, and the month. */
export function HermeticJournal({ token, date, busy, setBusy, onDirty, onOpenDay }: JournalProps) {
  const month = date.slice(0, 7);
  const [reading, setReading] = useState<HermeticReading | null | 'failed'>(null);
  const [list, setList] = useState<HermeticMonth | null | 'failed'>(null);
  const [insights, setInsights] = useState<HermeticInsights | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [saves, setSaves] = useState(0);

  useEffect(() => {
    const controller = new AbortController();
    placeIfAllowed()
      .then((place) => loadHermeticReading(token, date, place, controller.signal))
      .then(setReading)
      .catch(() => !controller.signal.aborted && setReading('failed'));
    return () => controller.abort();
  }, [token, date, attempt]);
  useEffect(() => {
    const controller = new AbortController();
    loadHermeticMonth(token, month, controller.signal)
      .then(setList)
      .catch(() => !controller.signal.aborted && setList('failed'));
    return () => controller.abort();
  }, [token, month, attempt]);
  useEffect(() => {
    const controller = new AbortController();
    loadHermeticInsights(token, controller.signal)
      .then(setInsights)
      .catch(() => undefined);
    return () => controller.abort();
  }, [token, saves]);

  if (reading === 'failed' || list === 'failed') {
    return (
      <Card role="alert" className="flex flex-col items-start gap-3">
        <p className="max-w-[60ch] text-[16px] leading-relaxed text-ink-2">The Hermetic journal could not be loaded. Please try again.</p>
        <Button
          variant="quiet"
          icon="refresh"
          onClick={() => {
            setReading(null);
            setList(null);
            setAttempt((n) => n + 1);
          }}
        >
          Retry
        </Button>
      </Card>
    );
  }
  if (!reading || !list || reading.day.date !== date) {
    return (
      <div className="flex flex-col gap-6">
        <Skeleton tone="night" className="h-[300px] rounded-[26px] md:rounded-[32px]" />
        <Card className="flex flex-col gap-4">
          <Skeleton className="h-6 w-48" />
          <SkeletonText lines={3} />
        </Card>
      </div>
    );
  }
  const { day, personal, hours } = reading;
  const saved = list.entries.find((row) => row.entry.date === date);
  const isToday = date === new Date().toLocaleDateString('en-CA');
  return (
    <div className="flex flex-col gap-14 md:gap-20">
      <div className="flex flex-col gap-6">
        {day.about && <p className="max-w-[64ch] text-[17px] leading-relaxed text-ink-2">{day.about}</p>}
        <LawPanel day={day} />
        <LearnCard day={day} />
        <PersonalCards personal={personal} week={day.week ?? []} />
        <HermeticEditor
          key={`${date}:${saved?.revision ?? 'new'}`}
          token={token}
          day={day}
          saved={saved}
          busy={busy}
          setBusy={setBusy}
          onDirty={onDirty}
          onSaved={(row) => {
            setSaves((n) => n + 1);
            setList((old) =>
              old && old !== 'failed' ? { ...old, entries: [...old.entries.filter((r) => r.entry.date !== date), row].sort((a, b) => b.entry.date.localeCompare(a.entry.date)) } : old,
            );
          }}
          onDeleted={() => {
            setSaves((n) => n + 1);
            setList((old) => (old && old !== 'failed' ? { ...old, entries: old.entries.filter((r) => r.entry.date !== date) } : old));
          }}
        />
        <Card className="flex flex-col gap-2">
          <Label tone="muted">A saying for today</Label>
          <p className="max-w-[56ch] font-display text-[22px] italic leading-snug text-ink [text-wrap:balance] md:text-[24px]">“{day.saying.text}”</p>
          <p className="text-[14px] text-ink-muted">The Kybalion, {day.saying.chapter}</p>
        </Card>
      </div>

      {hours && <HoursCard hours={hours} mine={personal?.today.planet ?? null} today={isToday} />}

      <Section title={monthLabel(month)} description="Your Hermetic entries this month. Open one to read or change it.">
        {insights && <InsightsCard insights={insights} />}
        {list.entries.length ? (
          <ul className="m-0 flex list-none flex-col gap-3 p-0">
            {list.entries.map((row) => {
              const law = list.days.find((d) => d.date === row.entry.date);
              return (
                <li key={row.entry.date}>
                  <button
                    type="button"
                    onClick={() => onOpenDay(row.entry.date)}
                    className={cn(
                      'flex w-full min-w-0 items-start gap-4 rounded-[20px] border border-line bg-vellum p-4 text-left transition-colors hover:border-[#c4b9ec] md:p-5',
                      row.entry.date === date && 'border-violet',
                    )}
                  >
                    <span className="grid size-10 shrink-0 place-items-center rounded-full bg-violet-wash text-violet-ink">
                      <PlanetGlyph name={law?.planet ?? 'Sun'} size={18} title="" />
                    </span>
                    <span className="flex min-w-0 flex-col gap-1">
                      <span className="text-[14px] font-semibold text-ink-muted">
                        {shortDate(row.entry.date)} · {law?.name ?? ''}
                      </span>
                      <span className="line-clamp-2 text-[16px] leading-snug text-ink">{row.entry.intention || row.entry.notes || 'Practice done'}</span>
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        ) : (
          (!insights || insights.entries > 0) && (
            <Card>
              <p className="text-[16px] leading-relaxed text-ink-2">No Hermetic entries yet this month. Your first one starts above.</p>
            </Card>
          )
        )}
      </Section>
    </div>
  );
}

function HermeticEditor({
  token,
  day,
  saved,
  busy,
  setBusy,
  onDirty,
  onSaved,
  onDeleted,
}: {
  token: string;
  day: HermeticDay;
  saved: SavedHermetic | undefined;
  busy: boolean;
  setBusy: (busy: boolean) => void;
  onDirty: (dirty: boolean) => void;
  onSaved: (row: SavedHermetic) => void;
  onDeleted: () => void;
}) {
  const initial: HermeticEntry = useMemo(
    () => saved?.entry ?? { date: day.date, timeZone: zone(), law: day.law.id, intention: '', notes: '', prompt: '', practiced: false },
    [saved, day],
  );
  const [entry, setEntry] = useState<HermeticEntry>(initial);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const dirty = entry.intention !== initial.intention || entry.notes !== initial.notes || entry.prompt !== initial.prompt || entry.practiced !== initial.practiced;
  useEffect(() => onDirty(dirty), [dirty, onDirty]);
  useEffect(() => () => onDirty(false), [onDirty]);
  const empty = !entry.intention.trim() && !entry.notes.trim() && !entry.practiced;
  const change = (patch: Partial<HermeticEntry>) => {
    setNotice('');
    setEntry((e) => ({ ...e, ...patch }));
  };

  const save = async () => {
    setBusy(true);
    setError('');
    try {
      const row = await saveHermetic(token, { ...entry, timeZone: zone(), law: day.law.id }, saved?.revision ?? null);
      onDirty(false);
      onSaved(row);
      setNotice('Your Hermetic entry is saved.');
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  const remove = async () => {
    if (!saved || !window.confirm('Delete this Hermetic entry? This cannot be undone.')) return;
    setBusy(true);
    setError('');
    try {
      await deleteHermetic(token, saved);
      onDirty(false);
      onDeleted();
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card className="flex flex-col gap-6">
      <div className="flex flex-col gap-1.5">
        <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">Your Hermetic entry</h3>
        <p className="text-[15px] leading-relaxed text-ink-muted">Private to your account and encrypted in storage, like your check-ins. Write as much or as little as you like.</p>
      </div>

      <Field label="Your intention for the day" htmlFor="hermetic-intention" hint={`For example: ${day.law.intention}`}>
        <TextInput id="hermetic-intention" value={entry.intention} maxLength={300} disabled={busy} placeholder={day.law.intention} onChange={(e) => change({ intention: e.target.value })} />
      </Field>

      <div className="flex flex-col gap-3">
        <p className="text-[15px] font-semibold text-ink">Questions for today</p>
        <div className="flex flex-col gap-2">
          {day.prompts.map((prompt) => {
            const on = entry.prompt === prompt;
            return (
              <button
                key={prompt}
                type="button"
                aria-pressed={on}
                disabled={busy}
                onClick={() => change({ prompt: on ? '' : prompt })}
                className={cn(
                  'flex items-start gap-3 rounded-[16px] border px-4 py-3 text-left text-[16px] leading-snug transition-colors',
                  on ? 'border-violet bg-violet-wash text-ink' : 'border-line bg-vellum text-ink-2 hover:border-[#c4b9ec]',
                )}
              >
                <Icon name={on ? 'check' : 'edit'} size={18} className={cn('mt-0.5 shrink-0', on ? 'text-violet-ink' : 'text-ink-muted')} />
                {prompt}
              </button>
            );
          })}
        </div>
      </div>

      <Field label={entry.prompt ? entry.prompt : 'Your reflection'} htmlFor="hermetic-notes">
        <TextArea id="hermetic-notes" rows={6} value={entry.notes} maxLength={5000} disabled={busy} placeholder="What did the law show you today?" onChange={(e) => change({ notes: e.target.value })} />
      </Field>

      <Switch checked={entry.practiced} onChange={(practiced) => change({ practiced })} label="I did today’s practice" description={day.law.practice} />

      {error && (
        <p role="alert" className="text-[15px] font-medium text-rose-ink">
          {error}
        </p>
      )}
      {notice && (
        <p role="status" className="flex items-center gap-2 text-[15.5px] font-semibold text-ink-2">
          <Icon name="check" size={18} className="text-violet-ink" />
          {notice}
        </p>
      )}

      <div className="flex flex-wrap items-center gap-3">
        <Button icon="check" disabled={busy || empty || !dirty} onClick={() => void save()}>
          {saved ? 'Save changes' : 'Save entry'}
        </Button>
        {saved && (
          <Button variant="text" icon="trash" disabled={busy} onClick={() => void remove()}>
            Delete entry
          </Button>
        )}
      </div>
    </Card>
  );
}

/** The Hermetic calendar: every day of the month with its law, and the days written in. */
export function HermeticCalendar({ token, today, active, onOpenDay }: { token: string; today: string; active: boolean; onOpenDay: (date: string) => void }) {
  const [month, setMonth] = useState(today.slice(0, 7));
  const [answer, setAnswer] = useState<{ month: string; data: HermeticMonth | 'failed' } | null>(null);
  useEffect(() => {
    if (!active) return;
    const controller = new AbortController();
    loadHermeticMonth(token, month, controller.signal)
      .then((data) => setAnswer({ month, data }))
      .catch(() => !controller.signal.aborted && setAnswer({ month, data: 'failed' }));
    return () => controller.abort();
  }, [token, month, active]);
  const data = answer?.month === month ? answer.data : null;
  const first = localNoon(`${month}-01`);
  // Monday first, as the week of the laws begins with the Moon's day.
  const lead = (first.getDay() + 6) % 7;
  const written = new Set(data && data !== 'failed' ? data.entries.map((r) => r.entry.date) : []);
  return (
    <Section
      title={monthLabel(month)}
      description="Each day of the week has its planet, and each planet its law. A filled mark is a day you wrote in."
      actions={
        <div className="flex items-center gap-1">
          <IconButton icon="chevronLeft" label="Previous month" onClick={() => setMonth((m) => shiftMonth(m, -1))} />
          <IconButton icon="chevronRight" label="Next month" disabled={month >= today.slice(0, 7)} onClick={() => setMonth((m) => shiftMonth(m, 1))} />
        </div>
      }
    >
      {data && data !== 'failed' && data.week && (
        <Card className="flex flex-col gap-3">
          <p className="text-[16px] font-semibold text-ink">The seven laws of the week</p>
          <WeekLaws week={data.week} marked={data.days.find((d) => d.date === today)?.law} />
        </Card>
      )}
      {data === 'failed' ? (
        <Card role="alert">
          <p className="text-[16px] text-ink-2">The calendar could not be loaded. Please try again.</p>
        </Card>
      ) : !data ? (
        <Skeleton className="h-[420px] rounded-[24px]" />
      ) : (
        <Card className="p-3 md:p-6">
          <div className="grid grid-cols-7 gap-1.5 md:gap-3">
            {['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((d) => (
              <p key={d} className="pb-1 text-center text-[13px] font-semibold text-ink-muted">
                {d}
              </p>
            ))}
            {Array.from({ length: lead }, (_, i) => (
              <span key={`lead-${i}`} aria-hidden="true" />
            ))}
            {data.days.map((d) => {
              const has = written.has(d.date);
              const isToday = d.date === today;
              const future = d.date > today;
              return (
                <button
                  key={d.date}
                  type="button"
                  disabled={future}
                  onClick={() => onOpenDay(d.date)}
                  aria-label={`${shortDate(d.date)}, ${d.name}${has ? ', written' : ''}`}
                  className={cn(
                    'flex min-h-[64px] flex-col items-center justify-center gap-1 rounded-[14px] border px-1 py-2 transition-colors md:min-h-[92px] md:gap-1.5',
                    has ? 'border-violet bg-violet-wash' : 'border-line bg-vellum hover:border-[#c4b9ec]',
                    isToday && 'ring-2 ring-violet ring-offset-2 ring-offset-paper',
                    future && 'opacity-45',
                  )}
                >
                  <span className="text-[15px] font-semibold tabular-nums text-ink">{Number(d.date.slice(8))}</span>
                  <PlanetGlyph name={d.planet} size={16} title="" className={has ? 'text-violet-ink' : 'text-ink-muted'} />
                  <span className="hidden text-[12.5px] leading-tight text-ink-muted md:block">{d.keyword}</span>
                </button>
              );
            })}
          </div>
        </Card>
      )}
    </Section>
  );
}
