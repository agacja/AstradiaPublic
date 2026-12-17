import tzlookup from '@photostructure/tz-lookup';

/**
 * The clock at a birthplace, worked out instead of asked for.
 *
 * The form used to guess the offset from longitude and leave the rest to a
 * dropdown: Paris came out as UTC, and a July birth in Poland an hour off
 * unless the visitor knew to correct it. An hour moves the Ascendant by about
 * fifteen degrees, often into the next sign.
 *
 * Two sources, neither of them ours: the place gives the time zone (a packed
 * map of the zones' borders), and the browser's own time zone database gives
 * that zone's offset on the day, summer time and its history included.
 */

/** The time zone at a point on the globe, "Europe/Warsaw". Null for a point that is not one. */
export function timeZoneAt(latitude: number, longitude: number): string | null {
  try {
    return tzlookup(latitude, longitude);
  } catch {
    return null;
  }
}

const formatters = new Map<string, Intl.DateTimeFormat>();

// Throws RangeError for a zone this browser has never heard of.
function clockOf(zone: string): Intl.DateTimeFormat {
  let clock = formatters.get(zone);
  if (!clock) {
    clock = new Intl.DateTimeFormat('en-US', {
      timeZone: zone,
      hourCycle: 'h23',
      year: 'numeric',
      month: 'numeric',
      day: 'numeric',
      hour: 'numeric',
      minute: 'numeric',
      second: 'numeric',
    });
    formatters.set(zone, clock);
  }
  return clock;
}

/** Seconds the clock in `zone` was ahead of UTC at `instant` (milliseconds, on a whole second). */
function secondsAhead(zone: string, instant: number): number {
  const shown: Record<string, number> = {};
  for (const part of clockOf(zone).formatToParts(instant)) {
    if (part.type !== 'literal') shown[part.type] = Number(part.value);
  }
  const asUtc = Date.UTC(shown.year, shown.month - 1, shown.day, shown.hour, shown.minute, shown.second);
  return (asUtc - instant) / 1000;
}

const DAY = 86_400_000;

/**
 * Hours the clock in `zone` was ahead of UTC when it showed `date` `time`
 * (`YYYY-MM-DD`, `HH:MM`), to the minute. Null when the date, the time or the
 * zone cannot be read.
 *
 * Two times of the year have no single answer. An hour the clocks skipped in
 * spring is read with the offset from before the change, and an hour they
 * repeated in autumn as its first occurrence: what a calendar does with them.
 */
export function utcOffsetHours(zone: string, date: string, time: string): number | null {
  const [year, month, day] = date.split('-').map(Number);
  const [hour, minute] = time.split(':').map(Number);
  // The time on the wall, written down as if it were UTC.
  const wall = Date.UTC(year, month - 1, day, hour, minute);
  if (!Number.isFinite(wall)) return null;
  try {
    // The offsets on either side of any change of the clocks that night.
    const before = secondsAhead(zone, wall - DAY);
    const after = secondsAhead(zone, wall + DAY);
    // An offset is the right one if the clock really showed this time under it.
    const fits = (offset: number) => secondsAhead(zone, wall - offset * 1000) === offset;
    const seconds = fits(before) || !fits(after) ? before : after;
    return Math.round(seconds / 60) / 60;
  } catch {
    return null;
  }
}

/**
 * The offset to draw a chart with: the birthplace's own clock on that day.
 * A place whose zone this browser does not know falls back to the sun's clock,
 * fifteen degrees of longitude to the hour.
 */
export function birthUtcOffset(latitude: number, longitude: number, date: string, time: string): number {
  const zone = timeZoneAt(latitude, longitude);
  const known = zone ? utcOffsetHours(zone, date, time) : null;
  return known ?? (Math.round(longitude / 15) || 0);
}

/** "UTC+2", "UTC-3:30", "UTC". */
export function formatUtcOffset(hours: number): string {
  const minutes = Math.round(Math.abs(hours) * 60);
  if (minutes === 0) return 'UTC';
  const rest = minutes % 60;
  return `UTC${hours < 0 ? '-' : '+'}${Math.floor(minutes / 60)}${rest ? `:${String(rest).padStart(2, '0')}` : ''}`;
}
