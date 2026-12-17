// A day for a plan: what the member can plan, the month read for it, and the
// event file a chosen day is saved as. The reading itself is the server's.
import { useEffect, useState } from 'react';
import { ApiError, getAuthToken, pickApi, type DayGrade, type DayPlan, type PickedDay, type PickedMonth } from './api';
import { placeIfAllowed } from './place';

/** A friend a day can be chosen with: one who agreed to compare charts. */
export interface PlanFriend {
  id: string;
  nick: string;
  avatar?: string | null;
}

/** As many friends as the server reads a day for. */
export const MOST_FRIENDS = 5;

/** The plans, in the order they are listed: the name, the words after
 *  "Best days for", and what the plan is for. */
export const PLANS: readonly { id: DayPlan; name: string; of: string; about: string }[] = [
  { id: 'date', name: 'A date', of: 'a date', about: 'For a first date or an evening for two.' },
  { id: 'talk', name: 'A hard talk', of: 'a hard talk', about: 'For the talk you have been putting off.' },
  { id: 'ask', name: 'Asking for something', of: 'asking for something', about: 'For an interview, a raise or a favour.' },
  { id: 'trip', name: 'A trip', of: 'a trip', about: 'For the day you set off.' },
  { id: 'start', name: 'A fresh start', of: 'a fresh start', about: 'For the first day of something new.' },
  { id: 'sign', name: 'Signing something', of: 'signing something', about: 'For a contract, a lease or any paper.' },
  { id: 'party', name: 'A party', of: 'a party', about: 'For a party or a night with friends.' },
  { id: 'wedding', name: 'A wedding', of: 'a wedding', about: 'For the day you marry.' },
  { id: 'rest', name: 'A day off', of: 'a day off', about: 'For a day with nothing in it.' },
];

/** What a day is for a plan, as the month shows it: the cell's tint, its mark
 *  (so it reads in form as well as colour), and one word beside a name. */
export const GRADE: Readonly<Record<DayGrade, { tint: string; mark: 'flow' | 'rest' | 'test'; word: string }>> = {
  good: { tint: 'bg-[#cbe9d3] hover:bg-[#bce2c6]', mark: 'flow', word: 'good' },
  fair: { tint: 'bg-paper hover:bg-mist', mark: 'rest', word: 'fair' },
  avoid: { tint: 'bg-rose-soft hover:bg-[#f8d9df]', mark: 'test', word: 'not the day' },
};

/** A plan looks ahead: from this month to twelve months on, on the member's clock. */
export function planReaches(year: number, month: number, now = new Date()): boolean {
  const ahead = year * 12 + month - (now.getFullYear() * 12 + now.getMonth() + 1);
  return ahead >= 0 && ahead <= 12;
}

export type Picked =
  /** No plan, or a month a plan does not reach. */
  | { state: 'off' }
  | { state: 'loading' }
  | { state: 'read'; month: PickedMonth }
  /** `refused`: a friend named no longer compares charts with the member. */
  | { state: 'failed'; message: string; refused: boolean };

const OFF: Picked = { state: 'off' };
const LOADING: Picked = { state: 'loading' };

/** A month read for a plan is shown again for a few minutes without asking. */
const KEPT_MS = 5 * 60_000;
const kept = new Map<string, { month: PickedMonth; at: number }>();
let keptFor: string | null = null;

/** The months kept belong to one member: another signing in starts empty. */
function keptMonths(): typeof kept {
  const member = getAuthToken();
  if (member !== keptFor) {
    kept.clear();
    keptFor = member;
  }
  return kept;
}

/**
 * The month read for the plan and the friends chosen. `ready` holds the call
 * back until the calendar's own month has come: the server reads two things at
 * once for a member, and no more.
 */
export function usePickedMonth(plan: DayPlan | null, year: number, month: number, friends: readonly string[], ready: boolean): { picked: Picked; retry: () => void } {
  const [attempt, setAttempt] = useState(0);
  const [answer, setAnswer] = useState<{ key: string; picked: Picked } | null>(null);
  const ids = [...friends].sort().join(',');
  const asked = plan && ready && planReaches(year, month) ? `${plan}|${year}|${month}|${ids}` : null;
  const key = asked && `${asked}|${attempt}`;

  useEffect(() => {
    if (!plan || !asked || !key) return;
    const abort = new AbortController();
    (async () => {
      const months = keptMonths();
      const known = months.get(asked);
      if (known && Date.now() - known.at < KEPT_MS) {
        setAnswer({ key, picked: { state: 'read', month: known.month } });
        return;
      }
      try {
        const place = await placeIfAllowed();
        if (abort.signal.aborted) return;
        const read = await pickApi.month(plan, year, month, ids ? ids.split(',') : [], place, abort.signal);
        months.set(asked, { month: read, at: Date.now() });
        setAnswer({ key, picked: { state: 'read', month: read } });
      } catch (error) {
        if (abort.signal.aborted) return;
        setAnswer({
          key,
          picked: {
            state: 'failed',
            message: error instanceof Error ? error.message : 'The days for your plan did not load.',
            refused: error instanceof ApiError && error.code === 'SYNASTRY_NOT_GRANTED',
          },
        });
      }
    })();
    return () => abort.abort();
  }, [plan, year, month, ids, asked, key]);

  const picked = !key ? OFF : answer?.key === key ? answer.picked : LOADING;
  return { picked, retry: () => setAttempt((n) => n + 1) };
}

/** "9:40 AM to 10:15 AM" or "09:40 to 10:15", as the member's own clock writes it. */
export function hoursText(from: string, until: string): string {
  const clock = (iso: string) => new Date(iso).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
  return `${clock(from)} to ${clock(until)}`;
}

/** "Venus helps you and Ben.", with each friend's name by their account. */
export function togetherText(tie: NonNullable<PickedDay['together']>[number], names: ReadonlyMap<string, string>): string {
  const subject = tie.planet === 'Sun' || tie.planet === 'Moon' ? `The ${tie.planet}` : tie.planet;
  const who = tie.friends.map((id) => names.get(id) ?? 'a friend');
  const list = who.length > 1 ? `${who.slice(0, -1).join(', ')} and ${who[who.length - 1]}` : who[0] ?? 'a friend';
  return `${subject} ${tie.tone === 'helps' ? 'helps' : 'weighs on'} you and ${list}.`;
}

/** A line of an event file: its text escaped, and folded as the format asks. */
function eventLine(name: string, text: string): string {
  const escaped = text.replace(/\\/g, '\\\\').replace(/;/g, '\\;').replace(/,/g, '\\,').replace(/\r?\n/g, '\\n');
  const line = `${name}:${escaped}`;
  const parts: string[] = [];
  for (let at = 0; at < line.length; at += 72) parts.push(line.slice(at, at + 72));
  return parts.join('\r\n ');
}

/**
 * A day chosen for a plan, as an event file any calendar opens: its best hours
 * when it has them, the whole day when it has none. The file is made in the
 * page and saved by the member; nothing reads their calendar.
 */
export function eventFile(plan: Pick<PickedMonth, 'purpose' | 'name'>, day: PickedDay, now = new Date()): string {
  const stamp = (at: Date) => at.toISOString().replace(/[-:]/g, '').replace(/\.\d{3}/, '');
  const plain = (date: string) => date.replace(/-/g, '');
  const hours = day.hours?.[0];
  const next = new Date(`${day.date}T12:00:00Z`);
  next.setUTCDate(next.getUTCDate() + 1);
  const when = hours
    ? [`DTSTART:${stamp(new Date(hours.from))}`, `DTEND:${stamp(new Date(hours.until))}`]
    : [`DTSTART;VALUE=DATE:${plain(day.date)}`, `DTEND;VALUE=DATE:${plain(next.toISOString().slice(0, 10))}`];
  return [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//Astradia//A day for a plan//EN',
    'BEGIN:VEVENT',
    `UID:${day.date}-${plan.purpose}@astradia.xyz`,
    `DTSTAMP:${stamp(now)}`,
    ...when,
    eventLine('SUMMARY', plan.name),
    eventLine('DESCRIPTION', [day.label, ...(day.reasons ?? []).map((reason) => reason.text)].join('\n')),
    'END:VEVENT',
    'END:VCALENDAR',
    '',
  ].join('\r\n');
}

/** Hands the member the event file of a day to save or open. */
export function saveEvent(plan: Pick<PickedMonth, 'purpose' | 'name'>, day: PickedDay): void {
  const url = URL.createObjectURL(new Blob([eventFile(plan, day)], { type: 'text/calendar;charset=utf-8' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = `${plan.purpose}-${day.date}.ics`;
  document.body.append(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(url);
}
