import { API_BASE } from './api';
import type { JournalEntry, SavedEntry } from './wellbeing';

async function request<T>(path: string, token: string, init: RequestInit = {}): Promise<T> {
  const response = await fetch(`${API_BASE}/wellbeing${path}`, {
    ...init, cache: 'no-store', signal: init.signal ?? AbortSignal.timeout(20_000),
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
  });
  const data = await response.json().catch(() => null);
  if (!response.ok || !data?.success) throw new Error(data?.error || 'The journal is unavailable. Please try again.');
  return data as T;
}
export async function loadJournal(token: string, month: string, signal?: AbortSignal): Promise<SavedEntry[]> {
  return (await request<{ entries: SavedEntry[] }>(`/entries?month=${month}`, token, { signal })).entries;
}
export async function saveJournal(token: string, entry: JournalEntry, revision: string | null): Promise<SavedEntry> {
  return (await request<{ saved: SavedEntry }>(`/entries/${entry.date}`, token, { method: 'PUT', body: JSON.stringify({ entry, revision }) })).saved;
}
export async function deleteJournal(token: string, entry: SavedEntry): Promise<void> {
  await request(`/entries/${entry.entry.date}`, token, { method: 'DELETE', body: JSON.stringify({ revision: entry.revision }) });
}
/** Every entry of both journals: the check-ins and the Hermetic ones. */
export async function exportJournal(token: string): Promise<{ entries: SavedEntry[]; hermetic: SavedHermetic[] }> {
  const { entries, hermetic } = await request<{ entries: SavedEntry[]; hermetic?: SavedHermetic[] }>('/export', token);
  return { entries, hermetic: hermetic ?? [] };
}

export interface ReadingCard { title: string; text: string; source?: string }
export interface JournalReading {
  date: string; revision: string; generatedAt: string; periodStart: string; periodEnd: string;
  entryCount: number; title: string; summary: string; observations: ReadingCard[];
  sleepObservations: ReadingCard[]; suggestions: ReadingCard[]; prompt: string; method: string;
  astrology: { status: 'missing' | 'unavailable' | 'available'; explanation: string; at?: string; zodiac?: string; reflections: ReadingCard[] };
}
export async function loadJournalReading(token: string, date: string, signal: AbortSignal): Promise<JournalReading> {
  return (await request<{ reading: JournalReading }>(`/entries/${date}/reading`, token, { signal })).reading;
}

/* ─── The Hermetic journal ─────────────────────────────────────────────── */

/** One of the seven principles of The Kybalion, as the server gives it. */
export interface HermeticLaw {
  id: string; name: string; keyword: string; planet: string; day: string;
  axiom: string; meaning: string; how: string; life: string; practice: string; watch: string; intention: string;
  /** The chapter of the book, its teaching in plain words, and its exercise as steps. */
  chapter: string; study: string; steps: string[];
}
/** A day's law with the three prompts the server chose for it, and a saying from the book. */
export interface HermeticDay {
  date: string; law: HermeticLaw; prompts: string[]; saying: { text: string; chapter: string }; source: string;
  /** What the page is, in a sentence, and the law of every day of the week, Monday first. */
  about?: string; week?: HermeticWeekLaw[];
}
/** A day of the week with its planet and its law, for the table of the week. */
export interface HermeticWeekLaw { day: string; planet: string; law: string; name: string; keyword: string }
/** The day read for the member from their chart. */
export interface HermeticPersonal {
  today: { law: string; name: string; planet: string; title: string; text: string };
  where: { planet: string; house: number; text: string };
  lifelong: { law: string; name: string; planet: string; text: string } | null;
}
/** One planetary hour and what the old books say it is good for. */
export interface HermeticHour { planet: string; law: string; start: string; end: string; night: boolean; good?: string }
/** The planetary hours of the day, from sunrise where the member is (or was born). */
export interface HermeticHours {
  place: string; sunrise: string; sunset: string; hours: HermeticHour[];
  /** The hours between midnight and sunrise: still the night of the day before. */
  before?: HermeticHour[];
  /** What planetary hours are, and how they are counted. */
  about?: string; count?: string;
}
export interface HermeticReading { day: HermeticDay; personal: HermeticPersonal | null; hours: HermeticHours | null }
export interface HermeticInsights {
  entries: number; practiced: number; streak: number;
  laws: { law: string; name: string; planet: string; count: number }[];
  note: string; question: string | null;
}
export interface HermeticEntry { date: string; timeZone: string; law: string; intention: string; notes: string; prompt: string; practiced: boolean }
export interface SavedHermetic { entry: HermeticEntry; revision: string; updatedAt: string }
/** A month of entries, with the law of every day of the month. */
export interface HermeticMonth {
  entries: SavedHermetic[];
  days: { date: string; law: string; name: string; keyword: string; planet: string }[];
  week?: HermeticWeekLaw[];
}
export async function loadHermeticMonth(token: string, month: string, signal?: AbortSignal): Promise<HermeticMonth> {
  const { entries, days, week } = await request<HermeticMonth>(`/hermetic/entries?month=${month}`, token, { signal });
  return { entries, days, week };
}
/**
 * A day read for the member: the day, their own law, where it works, the law
 * of their chart and the hours. A place, rounded, is sent only when given.
 */
export async function loadHermeticReading(token: string, date: string, place: { latitude: number; longitude: number } | null, signal?: AbortSignal): Promise<HermeticReading> {
  const offsetMinutes = -localNoonOffset(date);
  const { day, personal, hours } = await request<HermeticReading>(`/hermetic/days/${date}`, token, { method: 'POST', body: JSON.stringify({ offsetMinutes, ...(place ?? {}) }), signal });
  return { day, personal, hours };
}
/** Minutes behind UTC at local noon of a day, as Date gives them. */
function localNoonOffset(date: string): number {
  return new Date(`${date}T12:00:00`).getTimezoneOffset();
}
export async function loadHermeticInsights(token: string, signal?: AbortSignal): Promise<HermeticInsights> {
  return (await request<{ insights: HermeticInsights }>('/hermetic/insights', token, { signal })).insights;
}
export async function loadHermeticDay(token: string, date: string, signal?: AbortSignal): Promise<HermeticDay> {
  return (await request<{ day: HermeticDay }>(`/hermetic/days/${date}`, token, { signal })).day;
}
export async function saveHermetic(token: string, entry: HermeticEntry, revision: string | null): Promise<SavedHermetic> {
  return (await request<{ saved: SavedHermetic }>(`/hermetic/entries/${entry.date}`, token, { method: 'PUT', body: JSON.stringify({ entry, revision }) })).saved;
}
export async function deleteHermetic(token: string, saved: SavedHermetic): Promise<void> {
  await request(`/hermetic/entries/${saved.entry.date}`, token, { method: 'DELETE', body: JSON.stringify({ revision: saved.revision }) });
}
