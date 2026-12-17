import type { MockRoute } from '../fetch';
import { dateKey, localNoon, lunarDay } from '../../utils/wellbeing';
import type { JournalEntry, SavedEntry, SleepDiary } from '../../utils/wellbeing';
import type { JournalReading, ReadingCard } from '../../utils/wellbeing-api';

// Mock answers for the wellbeing endpoints (src/utils/wellbeing-api.ts). Shapes
// follow JournalEntry / SavedEntry / JournalReading exactly. The journal lives
// in memory for the session: a saved entry persists until the page reloads.
// TODO(redesign): delete with src/mocks; the real Rust API stores encrypted
// entries and computes the reading on the server.

const NHLBI_HABITS = 'https://www.nhlbi.nih.gov/health/sleep-deprivation/healthy-sleep-habits';
const NHLBI_DIARY = 'https://www.nhlbi.nih.gov/resources/sleep-diary';

const zone = (() => {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone;
  } catch {
    return 'UTC';
  }
})();

/** The date `days` before today, as YYYY-MM-DD in local time. */
const daysAgo = (days: number) => {
  const d = new Date();
  d.setDate(d.getDate() - days);
  return dateKey(d);
};
const shift = (key: string, days: number) => {
  const d = localNoon(key);
  d.setDate(d.getDate() + days);
  return dateKey(d);
};

/** A local wall time with this browser's UTC offset, the way SleepDiaryFields saves it. */
function stamp(key: string, time: string): string {
  const local = new Date(`${key}T${time}:00`);
  const minutes = -local.getTimezoneOffset();
  const sign = minutes < 0 ? '-' : '+';
  const hh = String(Math.floor(Math.abs(minutes) / 60)).padStart(2, '0');
  const mm = String(Math.abs(minutes) % 60).padStart(2, '0');
  return `${key}T${time}:00${sign}${hh}:${mm}`;
}

function sky(key: string, aspects: string[] = []): JournalEntry['sky'] {
  const moon = lunarDay(key);
  return { phase: moon.phase, illumination: moon.illumination, zodiac: 'tropical', aspects };
}

type Seed = Omit<JournalEntry, 'date' | 'timeZone' | 'sky' | 'prompt'> & { prompt?: string; aspects?: string[] };

function entry(key: string, seed: Seed): JournalEntry {
  const { aspects, prompt = '', ...rest } = seed;
  return { date: key, timeZone: zone, prompt, sky: sky(key, aspects), ...rest };
}

const fullDiary = (key: string): SleepDiary => ({
  bedtime: stamp(shift(key, -1), '23:10'),
  outOfBed: stamp(key, '07:05'),
  hoursInBed: 8,
  fallAsleepMinutes: 15,
  awakenings: 1,
  awakeMinutes: 10,
  medicines: '',
  morningAlertness: 2,
  daytimeAlertness: 3,
  caffeine: [{ at: stamp(key, '08:30'), count: 1 }, { at: stamp(key, '13:15'), count: 1 }],
  alcohol: [],
  naps: [],
  exercise: [{ at: stamp(key, '18:00'), minutes: 40 }],
});

/** A few weeks of a fictional member's check-ins, so every view has something to show. */
function seedJournal(): Map<string, SavedEntry> {
  const rows: JournalEntry[] = [
    entry(daysAgo(1), {
      mood: 4, energy: 3, stress: 2, sleepHours: 7.25, sleepQuality: 4, habits: ['movement', 'outdoors'],
      notes: 'Walked to the river after work. The light on the water was the best part of the day, and I slept well after a quiet evening.',
      sleepDiary: fullDiary(daysAgo(1)), aspects: ['Transit Venus trine Natal Moon · 1.4° orb'],
    }),
    entry(daysAgo(2), {
      mood: 3, energy: 2, stress: 4, sleepHours: 6, sleepQuality: 2, habits: ['rest'],
      notes: 'Long meetings and a deadline moved up. Took a proper lunch break, which helped more than I expected.',
      prompt: 'Which expectation could I make more realistic?', sleepDiary: null,
      aspects: ['Transit Saturn square Natal Sun · 0.8° orb'],
    }),
    entry(daysAgo(3), {
      mood: 3, energy: 3, stress: 3, sleepHours: 6.75, sleepQuality: 3, habits: ['connection'],
      notes: 'Called Marta. We talked for an hour about nothing in particular and it was exactly right.', sleepDiary: null,
    }),
    entry(daysAgo(5), {
      mood: 4, energy: 4, stress: 2, sleepHours: 8, sleepQuality: 5, habits: ['movement', 'routine'],
      notes: 'Swam before work. Phone off by ten.', prompt: 'What made me feel cared for today?', sleepDiary: null,
    }),
    entry(daysAgo(7), {
      mood: 2, energy: 2, stress: 4, sleepHours: 5.5, sleepQuality: 2, habits: [],
      notes: 'Restless night, head full of the move. I wrote a list and it felt smaller on paper.', sleepDiary: null,
    }),
    entry(daysAgo(9), {
      mood: 4, energy: 4, stress: 2, sleepHours: 7.5, sleepQuality: 4, habits: ['outdoors', 'connection'],
      notes: 'Market in the morning, dinner with friends in the evening.', sleepDiary: null,
    }),
    entry(daysAgo(12), {
      mood: 3, energy: 3, stress: 3, sleepHours: 7, sleepQuality: 3, habits: ['routine'], notes: '', sleepDiary: null,
    }),
    entry(daysAgo(33), {
      mood: 3, energy: 4, stress: 2, sleepHours: 7.5, sleepQuality: 4, habits: ['movement'],
      notes: 'First cold morning of the year. Ran anyway.', sleepDiary: null,
    }),
    entry(daysAgo(40), {
      mood: 4, energy: 3, stress: 3, sleepHours: 6.5, sleepQuality: 3, habits: ['connection', 'rest'],
      notes: 'Sunday with my sister. Slow and good.', sleepDiary: null,
    }),
  ];
  const map = new Map<string, SavedEntry>();
  rows.forEach((row, i) => {
    const saved = new Date(`${row.date}T21:${String(10 + i).padStart(2, '0')}:00`);
    map.set(row.date, { entry: row, revision: `rev-${row.date}-1`, updatedAt: saved.toISOString() });
  });
  return map;
}

let journal: Map<string, SavedEntry> | null = null;
const store = () => (journal ??= seedJournal());
let revisions = 1;

const newestFirst = (rows: SavedEntry[]) => [...rows].sort((a, b) => b.entry.date.localeCompare(a.entry.date));
const dateFrom = (path: string) => path.match(/\/entries\/(\d{4}-\d{2}-\d{2})/)?.[1] ?? '';

/* ─── The reading, worked out from the saved entries ───────────────────── */

const mean = (values: number[]) => (values.length ? values.reduce((a, b) => a + b, 0) / values.length : null);
const one = (value: number | null) => (value === null ? '' : value.toFixed(1).replace(/\.0$/, ''));
const longDay = (key: string) => localNoon(key).toLocaleDateString(undefined, { day: 'numeric', month: 'long' });
const clock = (at: string) => at.slice(11, 16);

function readingFor(saved: SavedEntry): JournalReading {
  const end = saved.entry.date;
  const start = shift(end, -13);
  const recent = newestFirst([...store().values()].filter((row) => row.entry.date >= start && row.entry.date <= end)).reverse();
  const rows = recent.map((row) => row.entry);
  const pick = (key: 'mood' | 'energy' | 'stress' | 'sleepHours' | 'sleepQuality') =>
    rows.map((row) => row[key]).filter((value): value is number => value !== null);

  const mood = mean(pick('mood'));
  const sleep = mean(pick('sleepHours'));
  const rested = rows.filter((row) => row.sleepHours !== null && row.sleepHours >= 7 && row.energy !== null);
  const short = rows.filter((row) => row.sleepHours !== null && row.sleepHours < 7 && row.energy !== null);
  const restedEnergy = mean(rested.map((row) => row.energy as number));
  const shortEnergy = mean(short.map((row) => row.energy as number));
  const moved = rows.filter((row) => row.habits.includes('movement') || row.habits.includes('outdoors'));
  const movedMood = mean(moved.map((row) => row.mood).filter((value): value is number => value !== null));
  const stillMood = mean(rows.filter((row) => !moved.includes(row)).map((row) => row.mood).filter((value): value is number => value !== null));

  const title =
    mood === null ? 'A first look at your check-ins' : mood >= 3.6 ? 'A steady stretch, with room to rest' : mood >= 2.8 ? 'Ups and downs, noticed with care' : 'A heavier stretch, noticed kindly';

  const parts = [`You checked in ${rows.length} ${rows.length === 1 ? 'time' : 'times'} between ${longDay(rows[0]?.date ?? end)} and ${longDay(end)}.`];
  if (mood !== null) parts.push(`Your mood averaged ${one(mood)} of 5${sleep !== null ? ` and you slept about ${one(sleep)} hours a night` : ''}.`);
  if (restedEnergy !== null && shortEnergy !== null && restedEnergy > shortEnergy) parts.push('Your energy was higher after nights of seven hours or more.');

  const observations: ReadingCard[] = [];
  if (restedEnergy !== null && shortEnergy !== null) {
    observations.push({
      title: 'Sleep and energy',
      text: `On the ${rested.length} days after seven hours or more of sleep, you rated your energy ${one(restedEnergy)} of 5 on average, compared with ${one(shortEnergy)} after shorter nights.`,
    });
  }
  if (movedMood !== null && stillMood !== null) {
    observations.push({
      title: 'Moving and getting outside',
      text: `You logged movement or time outdoors on ${moved.length} of ${rows.length} days. Your mood on those days averaged ${one(movedMood)}, and ${one(stillMood)} on the others.`,
    });
  }
  const stress = pick('stress');
  if (stress.length) {
    observations.push({
      title: 'Stress',
      text: `Your stress ratings ranged from ${Math.min(...stress)} to ${Math.max(...stress)}. The highest days were also the ones where you wrote about deadlines or a restless night.`,
    });
  }

  const sleepObservations: ReadingCard[] = [];
  const diary = saved.entry.sleepDiary;
  if (diary?.bedtime && diary.outOfBed) {
    const inBed = (new Date(diary.outOfBed).getTime() - new Date(diary.bedtime).getTime()) / 3_600_000;
    const asleep = saved.entry.sleepHours;
    sleepObservations.push({
      title: 'Time in bed',
      text: `You went to bed at ${clock(diary.bedtime)} and got up at ${clock(diary.outOfBed)}: about ${one(inBed)} hours in bed${asleep !== null ? `, with ${one(asleep)} of them asleep` : ''}. A regular wake time, even on free days, is one of the simplest habits to keep.`,
      source: NHLBI_HABITS,
    });
  }
  if (diary?.caffeine?.length && diary.bedtime) {
    const last = [...diary.caffeine].filter((drink) => drink.at).sort((a, b) => (a.at ?? '').localeCompare(b.at ?? '')).pop();
    if (last?.at) {
      sleepObservations.push({
        title: 'Caffeine',
        text: `Your last caffeine was at ${clock(last.at)}. General guidance is to avoid caffeine in the hours before bed, so an earlier last cup is worth trying if sleep feels light.`,
        source: NHLBI_DIARY,
      });
    }
  }

  return {
    date: end,
    revision: saved.revision,
    generatedAt: new Date().toISOString(),
    periodStart: rows[0]?.date ?? end,
    periodEnd: end,
    entryCount: rows.length,
    title,
    summary: parts.join(' '),
    observations,
    sleepObservations,
    suggestions: [
      { title: 'Keep what helped', text: 'Pick one thing from your better days, a walk, a call or an early night, and plan it into the next two days.' },
      { title: 'A softer landing', text: 'On two evenings this week, put your phone away half an hour before bed and note how you sleep.', source: NHLBI_HABITS },
    ],
    prompt: 'What helped most this week, and how could you make a little more room for it?',
    method:
      'This reading compares the ratings you saved over the last 14 days. Averages include only the days you recorded, and a single entry is never treated as a trend. Sleep notes follow general NHLBI guidance.',
    astrology: {
      status: 'available',
      explanation: 'Read symbolically, alongside your own words. Transits describe the sky on that day; they do not cause how you feel.',
      at: `${end}T12:00:00`,
      zodiac: 'tropical',
      reflections: [
        { title: 'Room for support', text: 'Moon and Saturn together explore emotional needs alongside obligations. Consider where a little support could make your week easier.' },
        { title: 'Enjoy what supports you', text: 'Venus and Jupiter invite you to notice what feels satisfying within your own limits.' },
      ],
    },
  };
}

/* ─── Routes ───────────────────────────────────────────────────────────── */

const ENTRY = /^\/wellbeing\/entries\/\d{4}-\d{2}-\d{2}$/;

export const wellbeingRoutes: MockRoute[] = [
  // TODO(redesign): GET /api/wellbeing/entries?month=YYYY-MM → { entries: SavedEntry[] }
  {
    method: 'GET',
    path: '/wellbeing/entries',
    handler: ({ url }) => {
      const month = url.searchParams.get('month') ?? dateKey().slice(0, 7);
      return { success: true, entries: newestFirst([...store().values()].filter((row) => row.entry.date.startsWith(month))) };
    },
  },
  // TODO(redesign): GET /api/wellbeing/entries/:date/reading → { reading: JournalReading }
  {
    method: 'GET',
    path: /^\/wellbeing\/entries\/\d{4}-\d{2}-\d{2}\/reading$/,
    delay: 900,
    handler: ({ path }) => {
      const saved = store().get(dateFrom(path));
      return saved ? { success: true, reading: readingFor(saved) } : { success: false, error: 'Save an entry for this day to see its reading.' };
    },
  },
  // TODO(redesign): PUT /api/wellbeing/entries/:date { entry, revision } → { saved: SavedEntry }
  {
    method: 'PUT',
    path: ENTRY,
    handler: ({ path, body }) => {
      const date = dateFrom(path);
      const { entry: next, revision } = (body ?? {}) as { entry?: JournalEntry; revision?: string | null };
      if (!next || next.date !== date) return { success: false, error: 'This entry could not be saved. Please try again.' };
      const current = store().get(date);
      if (current && revision !== current.revision) {
        return { success: false, error: 'This entry changed on another device. Reload the journal to see its latest version.' };
      }
      revisions += 1;
      const saved: SavedEntry = { entry: next, revision: `rev-${date}-${revisions}`, updatedAt: new Date().toISOString() };
      store().set(date, saved);
      return { success: true, saved };
    },
  },
  // TODO(redesign): DELETE /api/wellbeing/entries/:date { revision } → {}
  {
    method: 'DELETE',
    path: ENTRY,
    handler: ({ path, body }) => {
      const date = dateFrom(path);
      const current = store().get(date);
      const { revision } = (body ?? {}) as { revision?: string };
      if (current && revision !== current.revision) {
        return { success: false, error: 'This entry changed on another device. Reload the journal before deleting it.' };
      }
      store().delete(date);
      return { success: true };
    },
  },
  // TODO(redesign): GET /api/wellbeing/export → { entries: SavedEntry[] } (every entry, readable)
  {
    method: 'GET',
    path: '/wellbeing/export',
    handler: () => ({ success: true, entries: newestFirst([...store().values()]) }),
  },
];
