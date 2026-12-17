import type { StoredBirthData } from './birthData';
import { birthUtcOffset } from './birth-timezone';

/** What the birth data form holds while it is being filled in. */
export interface BirthFormValues {
  /** `YYYY-MM-DD`, empty until chosen. */
  date: string;
  /** `HH:MM` on the clock at the birthplace. */
  time: string;
  place: string;
  /** Null until a place is picked from the search or typed in by hand. */
  latitude: number | null;
  longitude: number | null;
  /** True when the visitor still lives where they were born. */
  livesAtBirthplace: boolean;
  currentPlace: string;
  currentLatitude: number | null;
  currentLongitude: number | null;
}

/** The fields a message can belong to, in the order they appear on the page. */
export const BIRTH_FORM_FIELDS = ['date', 'time', 'place', 'currentPlace'] as const;
export type BirthFormField = (typeof BIRTH_FORM_FIELDS)[number];
export type BirthFormErrors = Partial<Record<BirthFormField, string>>;

export const EARLIEST_BIRTH_DATE = '1900-01-01';

const pad = (n: number) => String(n).padStart(2, '0');

/** A date as the visitor's own calendar shows it, `YYYY-MM-DD`. */
export function localDateString(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

function isCalendarDate(value: string): boolean {
  const parts = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!parts) return false;
  const [year, month, day] = [Number(parts[1]), Number(parts[2]), Number(parts[3])];
  const date = new Date(Date.UTC(year, month - 1, day));
  return date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day;
}

function isClockTime(value: string): boolean {
  const parts = /^(\d{2}):(\d{2})$/.exec(value);
  return !!parts && Number(parts[1]) < 24 && Number(parts[2]) < 60;
}

/** Null when the pair is a point on the globe, otherwise what is wrong with it. */
function coordinatesFault(latitude: number | null, longitude: number | null): 'missing' | 'range' | null {
  if (latitude === null || longitude === null) return 'missing';
  if (!Number.isFinite(latitude) || !Number.isFinite(longitude)) return 'missing';
  if (Math.abs(latitude) > 90 || Math.abs(longitude) > 180) return 'range';
  return null;
}

const OUT_OF_RANGE = 'latitude runs from -90 to 90 and longitude from -180 to 180.';

/**
 * What still stops the form from being saved, keyed by the field each message
 * belongs under. Every message starts with the name of its own field, so one
 * about the current city cannot be read as one about the birthplace.
 */
export function checkBirthForm(values: BirthFormValues, today: string): BirthFormErrors {
  const errors: BirthFormErrors = {};

  if (!values.date) errors.date = 'Date of birth: choose the day you were born.';
  else if (!isCalendarDate(values.date)) errors.date = 'Date of birth: this is not a date on the calendar.';
  else if (values.date > today) errors.date = 'Date of birth: this day has not come yet.';
  else if (values.date < EARLIEST_BIRTH_DATE) errors.date = 'Date of birth: the earliest year is 1900.';

  if (!isClockTime(values.time)) errors.time = 'Time of birth: enter the time, or 12:00 if you do not know it.';

  const birthFault = coordinatesFault(values.latitude, values.longitude);
  if (birthFault === 'missing') errors.place = 'Birthplace: type the town, then pick it from the list.';
  else if (birthFault === 'range') errors.place = `Birthplace: ${OUT_OF_RANGE}`;

  if (!values.livesAtBirthplace) {
    const currentFault = coordinatesFault(values.currentLatitude, values.currentLongitude);
    if (currentFault === 'missing') errors.currentPlace = 'Current city: type it, then pick it from the list. Or choose "Where I was born".';
    else if (currentFault === 'range') errors.currentPlace = `Current city: ${OUT_OF_RANGE}`;
  }

  return errors;
}

/** The first field with a message, in page order: the one to bring into view. */
export function firstInvalidField(errors: BirthFormErrors): BirthFormField | null {
  return BIRTH_FORM_FIELDS.find((field) => errors[field]) ?? null;
}

/**
 * The record the rest of the app stores. Call it only for values that
 * `checkBirthForm` passed: it throws rather than save a chart for nowhere.
 * The time zone is not asked for: it follows from the birthplace and the day.
 */
export function toBirthData(values: BirthFormValues): StoredBirthData {
  const { latitude, longitude } = values;
  if (latitude === null || longitude === null) throw new Error('birth form saved without a birthplace');
  const birthplace = values.place.trim() || 'Custom Location';
  const timezoneOffset = birthUtcOffset(latitude, longitude, values.date, values.time);
  if (values.livesAtBirthplace) {
    return {
      date: values.date,
      time: values.time,
      location: birthplace,
      latitude,
      longitude,
      timezoneOffset,
      currentLocation: birthplace,
      currentLatitude: latitude,
      currentLongitude: longitude,
    };
  }
  const { currentLatitude, currentLongitude } = values;
  if (currentLatitude === null || currentLongitude === null) throw new Error('birth form saved without a current city');
  return {
    date: values.date,
    time: values.time,
    location: birthplace,
    latitude,
    longitude,
    timezoneOffset,
    currentLocation: values.currentPlace.trim() || 'Custom Location',
    currentLatitude,
    currentLongitude,
  };
}
