import { useId, useState } from 'react';
import { emptySleepDiary, localNoon } from '../utils/wellbeing';
import type { SleepActivity, SleepDiary, SleepDrink } from '../utils/wellbeing';
import { Button, ChoiceCards, Disclosure, IconButton, Segmented, Switch, TextArea, TimeWheels, cn } from '../redesign/ui';

/**
 * The NHLBI sleep diary, as calm controls: wheels for clock times, steppers for
 * amounts, choice cards for alertness. Every field stays optional: empty means
 * unknown, "None" means there were none.
 */

const MORNING = ['Alert', 'Alert but a little tired', 'Sleepy'];
const DAYTIME = ['Struggling to stay awake for much of the day', 'Somewhat tired', 'Fairly alert', 'Alert'];
const NHLBI_DIARY_PDF = 'https://www.nhlbi.nih.gov/sites/default/files/publications/Sleep_Diary_508.pdf';

// Time encoding only. All interpretation, comparisons and derived sleep metrics
// live in Rust. Preserve recorded wall time and offset when reopening an entry.
export function sleepTimestamp(local: string): string | null {
  if (!local) return null;
  const date = new Date(local);
  if (!Number.isFinite(date.getTime())) return null;
  const minutes = -date.getTimezoneOffset();
  const sign = minutes < 0 ? '-' : '+';
  return `${local}:00${sign}${String(Math.floor(Math.abs(minutes) / 60)).padStart(2, '0')}:${String(Math.abs(minutes) % 60).padStart(2, '0')}`;
}

const offsetOf = (at: string) => `UTC${at.endsWith('Z') ? '+00:00' : at.slice(-6)}`;
const dayLabel = (key: string) => localNoon(key).toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' });
const shiftDay = (key: string, days: number) => {
  const d = localNoon(key);
  d.setDate(d.getDate() + days);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};
function recordedTime(at: string | null) {
  return at ? `${dayLabel(at.slice(0, 10))}, ${at.slice(11, 16)} (${offsetOf(at)})` : 'Time not recorded';
}
const zone = () => {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone;
  } catch {
    return 'your time zone';
  }
};

/* ─── Amounts ──────────────────────────────────────────────────────────── */

const roundTo = (value: number, precision: number) => Math.round(value / precision) * precision;
const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));
const show = (value: number | null) => (value === null ? '' : String(Number(value.toFixed(2))));

/**
 * A number with − and + either side and an editable middle, so any amount can
 * be typed as well as stepped. Empty means "not recorded" unless `required`.
 */
export function AmountField({
  label,
  value,
  onChange,
  unit,
  step = 1,
  precision = step,
  min = 0,
  max,
  start,
  hint,
  required,
}: {
  label: string;
  value: number | null;
  onChange: (value: number | null) => void;
  unit: string;
  /** What − and + add or take away. */
  step?: number;
  /** What a typed value is rounded to. */
  precision?: number;
  min?: number;
  max: number;
  /** Where + or − starts from an empty field. */
  start: number;
  hint?: string;
  required?: boolean;
}) {
  const id = useId();
  const hintId = useId();
  const [draft, setDraft] = useState(show(value));
  // When the value changes from outside (−, +, Clear), the typed draft follows it.
  const [shownValue, setShownValue] = useState(value);
  if (value !== shownValue) {
    setShownValue(value);
    setDraft(show(value));
  }

  const settle = (next: number) => clamp(Number(roundTo(next, precision).toFixed(2)), min, max);
  const commit = (text: string) => {
    const trimmed = text.trim().replace(',', '.');
    if (trimmed === '') {
      if (required) setDraft(show(value));
      else onChange(null);
      return;
    }
    const n = Number(trimmed);
    if (!Number.isFinite(n)) return setDraft(show(value));
    const next = settle(n);
    setDraft(show(next));
    if (next !== value) onChange(next);
  };
  const nudge = (direction: 1 | -1) => onChange(value === null ? start : settle(value + direction * step));

  return (
    <div className="flex min-w-0 flex-col gap-2">
      <label htmlFor={id} className="text-[15px] font-semibold text-ink">
        {label}
      </label>
      <div className="flex flex-wrap items-center gap-2">
        <IconButton icon="minus" label={`Less: ${label}`} onClick={() => nudge(-1)} disabled={value !== null && value <= min} className="border border-line-strong bg-vellum" />
        <div className="flex h-12 items-center gap-1.5 rounded-[12px] border border-line-strong bg-vellum px-3 transition-colors focus-within:border-violet focus-within:ring-4 focus-within:ring-[rgb(86_70_209_/_0.14)]">
          <input
            id={id}
            type="text"
            inputMode="decimal"
            autoComplete="off"
            value={draft}
            placeholder="Not set"
            aria-describedby={hint ? hintId : undefined}
            onChange={(event) => setDraft(event.target.value)}
            onBlur={(event) => commit(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter') {
                event.preventDefault();
                commit(draft);
              }
            }}
            className="w-[4.5rem] bg-transparent text-center text-[18px] font-semibold tabular-nums text-ink outline-none placeholder:text-[15px] placeholder:font-normal placeholder:text-ink-muted"
          />
          <span className="text-[15px] text-ink-muted">{unit}</span>
        </div>
        <IconButton icon="plus" label={`More: ${label}`} onClick={() => nudge(1)} disabled={value !== null && value >= max} className="border border-line-strong bg-vellum" />
        {!required && value !== null && (
          <Button variant="text" size="sm" onClick={() => onChange(null)} className="ml-1">
            Clear
          </Button>
        )}
      </div>
      {hint && (
        <p id={hintId} className="text-[14px] leading-snug text-ink-muted">
          {hint}
        </p>
      )}
    </div>
  );
}

/* ─── Bed and wake times ───────────────────────────────────────────────── */

function ClockTime({
  title,
  at,
  days,
  fallback,
  onChange,
}: {
  title: string;
  at: string | null;
  /** The calendar days this time can fall on. */
  days: string[];
  /** Day and time used when the member adds a time ("YYYY-MM-DDTHH:MM"). */
  fallback: string;
  onChange: (at: string | null) => void;
}) {
  const day = (at ?? fallback).slice(0, 10);
  const time = (at ?? fallback).slice(11, 16);
  const options = [...new Set([...days, day])].sort().map((key) => ({ value: key, label: dayLabel(key) }));
  const set = (nextDay: string, nextTime: string) => onChange(sleepTimestamp(`${nextDay}T${nextTime}`));
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <div className="flex items-baseline justify-between gap-3">
        <p className="text-[16px] font-semibold text-ink">{title}</p>
        {at && <span className="text-[13px] tabular-nums text-ink-muted">{offsetOf(at)}</span>}
      </div>
      {at ? (
        <>
          <Segmented size="sm" label={`${title}: day`} options={options} value={day} onChange={(next) => set(next, time)} className="self-start" />
          <TimeWheels value={time} onChange={(next) => set(day, next)} />
          <Button variant="text" size="sm" onClick={() => onChange(null)} className="self-start">
            Remove this time
          </Button>
        </>
      ) : (
        <Button variant="quiet" size="sm" icon="plus" onClick={() => set(day, time)} className="self-start">
          Add the time
        </Button>
      )}
    </div>
  );
}

/** When the member went to bed and got up: the first two fields of the NHLBI diary. */
export function SleepTimes({ date, value, onChange }: { date: string; value?: SleepDiary | null; onChange: (diary: SleepDiary) => void }) {
  const d = value ?? emptySleepDiary();
  const on = d.bedtime !== null || d.outOfBed !== null;
  const before = shiftDay(date, -1);
  const toggle = (next: boolean) =>
    onChange({
      ...d,
      bedtime: next ? d.bedtime ?? sleepTimestamp(`${before}T23:00`) : null,
      outOfBed: next ? d.outOfBed ?? sleepTimestamp(`${date}T07:00`) : null,
    });
  return (
    <div className="flex flex-col gap-5">
      <Switch
        checked={on}
        onChange={toggle}
        label="Add bed and wake times"
        description="Pick the day you went to bed, even when it was the day before. If you work nights, record your main sleep."
      />
      {on && (
        <div className="grid gap-6 rounded-[18px] bg-mist/70 p-4 sm:grid-cols-2 md:p-5">
          <ClockTime title="Went to bed" at={d.bedtime} days={[before, date]} fallback={`${before}T23:00`} onChange={(at) => onChange({ ...d, bedtime: at })} />
          <ClockTime title="Got out of bed" at={d.outOfBed} days={[before, date]} fallback={`${date}T07:00`} onChange={(at) => onChange({ ...d, outOfBed: at })} />
          <p className="text-[13.5px] leading-snug text-ink-muted sm:col-span-2">
            New times use {zone()}. Saved times keep the UTC offset they were recorded with.
          </p>
        </div>
      )}
    </div>
  );
}

/* ─── Daytime events ───────────────────────────────────────────────────── */

type EventRow = SleepDrink | SleepActivity;
type EventState = 'unset' | 'none' | 'some';

const EVENT_TIME: Record<string, string> = { Caffeine: '09:00', Alcohol: '20:00', Naps: '14:00', Exercise: '18:00' };

function EventList({
  label,
  date,
  kind,
  value,
  onChange,
}: {
  label: string;
  date: string;
  kind: 'drinks' | 'minutes';
  value: EventRow[] | null;
  onChange: (rows: EventRow[] | null) => void;
}) {
  const headingId = useId();
  const rows = value ?? [];
  const state: EventState = value === null ? 'unset' : rows.length ? 'some' : 'none';
  const blank = (): EventRow => (kind === 'drinks' ? { at: null, count: 1 } : { at: null, minutes: 15 });
  const update = (index: number, row: EventRow) => onChange(rows.map((current, n) => (n === index ? row : current)));
  const remove = (index: number) => {
    const remaining = rows.filter((_, n) => n !== index);
    onChange(remaining.length ? remaining : null);
  };
  const pick = (next: EventState) => onChange(next === 'unset' ? null : next === 'none' ? [] : rows.length ? rows : [blank()]);

  return (
    <div role="group" aria-labelledby={headingId} className="flex min-w-0 flex-col gap-3">
      <p id={headingId} className="text-[16px] font-semibold text-ink">
        {label}
      </p>
      <Segmented
        size="sm"
        label={label}
        value={state}
        onChange={pick}
        className="self-start"
        options={[
          { value: 'unset', label: 'Not recorded' },
          { value: 'none', label: 'None' },
          { value: 'some', label: kind === 'drinks' ? 'Had some' : 'Some' },
        ]}
      />
      {rows.map((row, i) => (
        <div key={i} className="flex flex-col gap-4 rounded-[16px] border border-line bg-vellum p-4">
          <div className="flex items-center justify-between gap-3">
            <p className="text-[14px] font-semibold text-ink-2">
              {label} {i + 1}
            </p>
            <IconButton icon="trash" size="sm" label={`Remove ${label.toLowerCase()} record ${i + 1}`} onClick={() => remove(i)} />
          </div>
          {'count' in row ? (
            <AmountField
              label="Drinks"
              unit={row.count === 1 ? 'drink' : 'drinks'}
              value={row.count}
              required
              min={0.25}
              max={50}
              step={1}
              precision={0.25}
              start={1}
              onChange={(next) => next !== null && update(i, { ...row, count: next })}
            />
          ) : (
            <AmountField
              label="Minutes"
              unit="min"
              value={row.minutes}
              required
              min={1}
              max={1440}
              step={5}
              precision={1}
              start={15}
              onChange={(next) => next !== null && update(i, { ...row, minutes: next })}
            />
          )}
          {row.at ? (
            <div className="flex flex-col gap-2">
              <div className="flex items-baseline justify-between gap-3">
                <p className="text-[15px] font-semibold text-ink">Time</p>
                <span className="text-[13px] tabular-nums text-ink-muted">{offsetOf(row.at)}</span>
              </div>
              <TimeWheels value={row.at.slice(11, 16)} onChange={(time) => update(i, { ...row, at: sleepTimestamp(`${date}T${time}`) })} />
              <Button variant="text" size="sm" onClick={() => update(i, { ...row, at: null })} className="self-start">
                Remove the time
              </Button>
            </div>
          ) : (
            <Button
              variant="quiet"
              size="sm"
              icon="clock"
              onClick={() => update(i, { ...row, at: sleepTimestamp(`${date}T${EVENT_TIME[label] ?? '12:00'}`) })}
              className="self-start"
            >
              Add the time
            </Button>
          )}
        </div>
      ))}
      {state === 'some' && (
        <Button variant="text" icon="plus" disabled={rows.length >= 12} onClick={() => onChange([...rows, blank()])} className="self-start">
          Add another
        </Button>
      )}
    </div>
  );
}

/* ─── The full diary ───────────────────────────────────────────────────── */

const alertnessOptions = (choices: string[]) => [
  { value: '', title: 'Not recorded' },
  ...choices.map((text, i) => ({ value: String(i + 1), title: text })),
];

/** The rest of the NHLBI diary, behind one disclosure inside the sleep step. */
export function SleepDiaryFields({ date, value, onChange }: { date: string; value?: SleepDiary | null; onChange: (diary: SleepDiary) => void }) {
  const d = value ?? emptySleepDiary();
  const change = <K extends keyof SleepDiary>(key: K, next: SleepDiary[K]) => onChange({ ...d, [key]: next });
  const medicinesId = useId();
  const day = dayLabel(date);

  return (
    <Disclosure title="Full sleep diary">
      <div className="flex flex-col gap-9 pb-2 pt-3">
        <p className="max-w-[60ch] text-[15px] leading-relaxed text-ink-2">
          Every field is optional. Leave one empty when you don’t know, and choose “None” when there were none.{' '}
          <a href={NHLBI_DIARY_PDF} target="_blank" rel="noreferrer" className="font-semibold text-violet-ink underline decoration-[#c9c0f2] underline-offset-4 hover:text-violet-deep">
            The NHLBI diary
          </a>
        </p>

        <section aria-label={`Sleep ending on ${day}`} className="flex flex-col gap-6">
          <h3 className="font-display text-[24px] leading-tight text-ink">The night before {day}</h3>
          <div className="grid gap-6 sm:grid-cols-2">
            <AmountField label="Hours spent in bed" unit="h" value={d.hoursInBed} max={24} step={0.25} start={8} onChange={(n) => change('hoursInBed', n)} />
            <AmountField label="Minutes to fall asleep" unit="min" value={d.fallAsleepMinutes} max={1440} step={5} precision={1} start={15} onChange={(n) => change('fallAsleepMinutes', n)} />
            <AmountField label="Times you woke up" unit={d.awakenings === 1 ? 'time' : 'times'} value={d.awakenings} max={100} start={1} onChange={(n) => change('awakenings', n)} />
            <AmountField
              label="Minutes awake after falling asleep"
              unit="min"
              value={d.awakeMinutes}
              max={1440}
              step={5}
              precision={1}
              start={10}
              onChange={(n) => change('awakeMinutes', n)}
              hint="Count time awake until you got out of bed, but not the time it took to fall asleep."
            />
          </div>
          <div className="flex flex-col gap-3">
            <p className="text-[15px] font-semibold text-ink">How alert did you feel when you got up?</p>
            <ChoiceCards
              label="How alert did you feel when you got up?"
              columns={2}
              value={d.morningAlertness === null ? '' : String(d.morningAlertness)}
              onChange={(next) => change('morningAlertness', next ? Number(next) : null)}
              options={alertnessOptions(MORNING)}
            />
          </div>
          <div className="flex flex-col gap-3">
            <label htmlFor={medicinesId} className="text-[15px] font-semibold text-ink">
              Medicines taken before or during this sleep
            </label>
            <TextArea
              id={medicinesId}
              rows={2}
              maxLength={1000}
              className="min-h-20"
              placeholder="Names and any details you want to keep for your clinician"
              disabled={d.medicines === ''}
              value={d.medicines ?? ''}
              onChange={(event) => change('medicines', event.target.value || null)}
            />
            <Switch checked={d.medicines === ''} onChange={(none) => change('medicines', none ? '' : null)} label="No medicines for this sleep" />
          </div>
        </section>

        <section aria-label={`Activities on ${day}`} className="flex flex-col gap-6">
          <div className="flex flex-col gap-1.5">
            <h3 className="font-display text-[24px] leading-tight text-ink">During {day}</h3>
            <p className="max-w-[60ch] text-[15px] leading-relaxed text-ink-2">
              Log what happened on this date. It is compared with the sleep that follows, including tomorrow’s entry. Times are optional.
            </p>
          </div>
          <div className="grid gap-x-6 gap-y-8 md:grid-cols-2">
            <EventList label="Caffeine" date={date} kind="drinks" value={d.caffeine} onChange={(rows) => change('caffeine', rows as SleepDrink[] | null)} />
            <EventList label="Alcohol" date={date} kind="drinks" value={d.alcohol} onChange={(rows) => change('alcohol', rows as SleepDrink[] | null)} />
            <EventList label="Naps" date={date} kind="minutes" value={d.naps} onChange={(rows) => change('naps', rows as SleepActivity[] | null)} />
            <EventList label="Exercise" date={date} kind="minutes" value={d.exercise} onChange={(rows) => change('exercise', rows as SleepActivity[] | null)} />
          </div>
          <div className="flex flex-col gap-3">
            <p className="text-[15px] font-semibold text-ink">How sleepy did you feel during the day?</p>
            <ChoiceCards
              label="How sleepy did you feel during the day?"
              columns={1}
              value={d.daytimeAlertness === null ? '' : String(d.daytimeAlertness)}
              onChange={(next) => change('daytimeAlertness', next ? Number(next) : null)}
              options={alertnessOptions(DAYTIME)}
            />
          </div>
        </section>

        <p className="max-w-[64ch] text-[13.5px] leading-relaxed text-ink-muted">
          Sleep readings use Astradia’s own rules and general NHLBI guidance. They are not an NHLBI assessment or a medical diagnosis. Medicine names are saved
          without automated drug advice.
        </p>
      </div>
    </Disclosure>
  );
}

/* ─── A saved diary, read back ─────────────────────────────────────────── */

export function SleepDiaryPreview({ diary: d, tone = 'light' }: { diary: SleepDiary; tone?: 'light' | 'night' }) {
  const night = tone === 'night';
  const term = night ? 'text-night-muted' : 'text-ink-muted';
  const detail = night ? 'text-night-ink' : 'text-ink';
  const rows: [string, string][] = [];
  if (d.bedtime) rows.push(['Went to bed', recordedTime(d.bedtime)]);
  if (d.outOfBed) rows.push(['Got out of bed', recordedTime(d.outOfBed)]);
  if (d.hoursInBed !== null) rows.push(['Hours in bed', `${d.hoursInBed} h`]);
  if (d.fallAsleepMinutes !== null) rows.push(['Time to fall asleep', `${d.fallAsleepMinutes} min`]);
  if (d.awakenings !== null) rows.push(['Times woken', String(d.awakenings)]);
  if (d.awakeMinutes !== null) rows.push(['Awake after falling asleep', `${d.awakeMinutes} min`]);
  if (d.morningAlertness !== null) rows.push(['On getting up', MORNING[d.morningAlertness - 1] ?? '']);
  if (d.daytimeAlertness !== null) rows.push(['During the day', DAYTIME[d.daytimeAlertness - 1] ?? '']);
  if (d.medicines !== null) rows.push(['Medicines', d.medicines || 'None']);
  const events = ([['Caffeine', d.caffeine], ['Alcohol', d.alcohol], ['Naps', d.naps], ['Exercise', d.exercise]] as const).filter(([, list]) => list !== null);
  // One offset for the whole day reads cleanly; mixed offsets (travel) are named on each time.
  const offsets = new Set(events.flatMap(([, list]) => list!.flatMap((row) => (row.at ? [offsetOf(row.at)] : []))));
  const single = offsets.size <= 1;
  for (const [label, list] of events) {
    const text = list!.length
      ? list!
          .map((row) => {
            const amount = 'count' in row ? `${row.count} ${row.count === 1 ? 'drink' : 'drinks'}` : `${row.minutes} min`;
            return row.at ? `${amount} at ${row.at.slice(11, 16)}${single ? '' : ` (${offsetOf(row.at)})`}` : amount;
          })
          .join(', ')
      : 'None';
    rows.push([label, text]);
  }
  if (!rows.length) return null;
  return (
    <Disclosure title="Saved sleep diary" tone={tone}>
      <dl className="grid gap-x-6 gap-y-3 pb-1 pt-2 sm:grid-cols-2">
        {rows.map(([label, text]) => (
          <div key={label} className="flex min-w-0 flex-col gap-0.5">
            <dt className={cn('text-[13.5px] font-semibold', term)}>{label}</dt>
            <dd className={cn('text-[15.5px] leading-snug tabular-nums', detail)}>{text}</dd>
          </div>
        ))}
      </dl>
      {single && offsets.size === 1 && <p className={cn('pt-2 text-[13.5px]', term)}>Daytime times are in {[...offsets][0]}.</p>}
    </Disclosure>
  );
}
