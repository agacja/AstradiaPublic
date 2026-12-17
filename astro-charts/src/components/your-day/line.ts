import type { DayAdvice, DayLine } from '../../utils/api';
import type { MarkKind } from '../../redesign/ui';

/** How a line's planet stands, in the marks of the site: flowing, tested, or the two together. */
export const standKind = (stand: DayLine['stand']): MarkKind => (stand === 'flows' ? 'flow' : stand === 'tests' ? 'test' : stand === 'meets' ? 'live' : 'rest');

/** A moment on the reader's own clock: "4:40 pm", "16:40". */
export const clock = (iso: string): string => new Date(iso).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });

/** When a line is felt, in a few words. */
export function whenText(line: Pick<DayLine, 'pace' | 'at'>): string {
  if (!line.at) return 'All day';
  switch (line.pace) {
    case 'hours':
      return `Strongest around ${clock(line.at)}`;
    case 'weeks':
      return 'Exact today, felt for weeks';
    case 'months':
      return 'Exact today, felt for months';
    default:
      return `Exact at ${clock(line.at)}`;
  }
}

/** A span of hours: "2 pm to 5 pm". */
export const hoursText = (hours: { from: string; until: string }): string => `${clock(hours.from)} to ${clock(hours.until)}`;

/** When a thing to do or to leave is for: its hours, or the whole day. */
export const adviceWhen = (advice: DayAdvice): string => (advice.from && advice.until ? hoursText({ from: advice.from, until: advice.until }) : 'All day');
