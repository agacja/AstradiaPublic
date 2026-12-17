import type { MarkKind } from '../../redesign/ui';

/** Small formatting helpers for Friends & synastry. Dates are local calendar days. */

/** One contact between two charts, as the social service sends it (a = you, b = them). */
export interface SynastryContact {
  aPlanet: string;
  bPlanet: string;
  aspect: string;
  /** By how many degrees it is not exact; unknown where the other chart is behind a link. */
  orb?: number;
  score: number;
  meaning: string;
}

/** Flowing, testing or quiet: a score's sign, shown in form as well as colour. */
export const contactKind = (score: number): MarkKind => (score > 0 ? 'flow' : score < 0 ? 'test' : 'rest');

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const MONTHS_SHORT = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const WEEKDAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];

export function parseDay(iso: string): Date {
  const [y, m, d] = iso.split('-').map(Number);
  return new Date(y, (m || 1) - 1, d || 1);
}

const startOfToday = () => {
  const d = new Date();
  d.setHours(0, 0, 0, 0);
  return d;
};

/** Whole days from today to that day (0 today, 1 tomorrow, -1 yesterday). */
export function daysFromToday(iso: string): number {
  return Math.round((parseDay(iso).getTime() - startOfToday().getTime()) / 86_400_000);
}

/** "Thursday 3 December", or "Today" / "Tomorrow" when it is. */
export function longDay(iso: string, relative = true): string {
  const diff = daysFromToday(iso);
  if (relative && diff === 0) return 'Today';
  if (relative && diff === 1) return 'Tomorrow';
  const d = parseDay(iso);
  return `${WEEKDAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}`;
}

/** "Thu 3 Dec". */
export function shortDay(iso: string): string {
  const d = parseDay(iso);
  return `${WEEKDAYS[d.getDay()].slice(0, 3)} ${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}`;
}

export const monthShort = (iso: string) => MONTHS_SHORT[parseDay(iso).getMonth()];
export const weekdayOf = (iso: string) => WEEKDAYS[parseDay(iso).getDay()];

/** A signed whole number with a true minus: "+12", "−5", "0". */
export function signed(n: number): string {
  return `${n > 0 ? '+' : n < 0 ? '−' : ''}${Math.abs(n)}`;
}

/** "Friends since June 2025". */
export function sinceLabel(iso?: string): string | null {
  if (!iso) return null;
  const d = parseDay(iso.slice(0, 10));
  if (Number.isNaN(d.getTime())) return null;
  return `Friends since ${MONTHS[d.getMonth()]} ${d.getFullYear()}`;
}

/**
 * A time from the social service as a Date. The service sends Postgres text
 * ("2026-11-30 01:38:01.861971+00"), which Safari cannot parse, so it is
 * rewritten into the ISO form every browser reads.
 */
export function parseTime(text: string): Date | null {
  const m = /^(\d{4}-\d{2}-\d{2})[T ](\d{2}:\d{2})(:\d{2})?(?:\.(\d+))?(Z|[+-]\d{2}(?::?\d{2})?)?$/.exec(text.trim());
  const zone = (z = 'Z') => (z === 'Z' ? z : z.length === 3 ? `${z}:00` : z.includes(':') ? z : `${z.slice(0, 3)}:${z.slice(3)}`);
  const iso = m ? `${m[1]}T${m[2]}${m[3] ?? ':00'}${m[4] ? `.${m[4].slice(0, 3).padEnd(3, '0')}` : ''}${zone(m[5])}` : text;
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? null : d;
}

/** The date and hour a note was written, in the reader's clock: "30 Nov, 14:05". */
export function stamp(text: string): string {
  const d = parseTime(text);
  if (!d) return text.slice(0, 10);
  const year = d.getFullYear() === new Date().getFullYear() ? '' : ` ${d.getFullYear()}`;
  return `${d.getDate()} ${MONTHS_SHORT[d.getMonth()]}${year}, ${d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`;
}

/** When something happened, the way people say it. */
export function when(isoTime: string): string {
  const then = parseTime(isoTime);
  if (!then) return isoTime.slice(0, 10);
  const minutes = Math.round((Date.now() - then.getTime()) / 60_000);
  if (minutes < 1) return 'Just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return hours === 1 ? 'An hour ago' : `${hours} hours ago`;
  const days = Math.round(hours / 24);
  if (days < 2) return 'Yesterday';
  if (days < 7) return `${days} days ago`;
  const sameYear = then.getFullYear() === new Date().getFullYear();
  return `${then.getDate()} ${MONTHS_SHORT[then.getMonth()]}${sameYear ? '' : ` ${then.getFullYear()}`}`;
}

/** A weekday name with its article for sentences: "a Tuesday". */
export const aDay = (day: string) => `a ${day}`;

/** The five interests, each asked as its own question. */
export const INTEREST_QUESTIONS: Array<{ key: 'general' | 'music' | 'movies' | 'books' | 'heroes'; label: string; question: string }> = [
  { key: 'general', label: 'In general', question: 'What are you into?' },
  { key: 'music', label: 'Music', question: 'What music do you love?' },
  { key: 'movies', label: 'Movies', question: 'Which films stay with you?' },
  { key: 'books', label: 'Books', question: 'What are you reading?' },
  { key: 'heroes', label: 'Heroes', question: 'Who are your heroes?' },
];

/**
 * Text from the engines and the server sometimes joins clauses with spaced em
 * dashes. On screen the first reads as a colon and any later ones as commas.
 */
export function undash(text: string): string {
  let first = true;
  return text.replace(/\s+—\s+/g, () => {
    if (first) {
      first = false;
      return ': ';
    }
    return ', ';
  });
}

/** A day inside a sentence: "today", "tomorrow" or "Thursday 3 December". */
export function dayInSentence(iso: string): string {
  const diff = daysFromToday(iso);
  return diff === 0 ? 'today' : diff === 1 ? 'tomorrow' : longDay(iso, false);
}
