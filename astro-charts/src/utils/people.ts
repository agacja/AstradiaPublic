import type { CompareBirth } from './api';
import { birthInstant, type StoredBirthData } from './birthData';

/** Someone a visitor compares their chart with. Kept in this browser and nowhere else. */
export interface SavedPerson {
  id: string;
  name: string;
  /** On the clock of the birthplace. */
  date: string;
  time: string;
  timeKnown: boolean;
  place: string;
  latitude: number;
  longitude: number;
  timezoneOffset: number;
}

const KEY = 'astradia:people';
const LIMIT = 60;

const isPerson = (value: unknown): value is SavedPerson => {
  if (typeof value !== 'object' || value === null) return false;
  const one = value as Record<string, unknown>;
  return (
    ['id', 'name', 'date', 'time', 'place'].every((key) => typeof one[key] === 'string') &&
    ['latitude', 'longitude', 'timezoneOffset'].every((key) => Number.isFinite(one[key])) &&
    typeof one.timeKnown === 'boolean'
  );
};

export function loadPeople(): SavedPerson[] {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(stored) ? stored.filter(isPerson) : [];
  } catch {
    return [];
  }
}

function store(people: SavedPerson[]): SavedPerson[] {
  try {
    localStorage.setItem(KEY, JSON.stringify(people));
  } catch {
    /* Storage can be unavailable: they stay for this visit. */
  }
  return people;
}

/** The newest first. */
export function savePerson(people: SavedPerson[], person: SavedPerson): SavedPerson[] {
  return store([person, ...people.filter((one) => one.id !== person.id)].slice(0, LIMIT));
}

export function removePerson(people: SavedPerson[], id: string): SavedPerson[] {
  return store(people.filter((one) => one.id !== id));
}

/** A person from what the birth form collects. */
export function personFrom(name: string, data: StoredBirthData, timeKnown: boolean, id: string): SavedPerson {
  return {
    id,
    name: name.trim().slice(0, 40),
    date: data.date,
    time: data.time,
    timeKnown,
    place: data.location,
    latitude: data.latitude,
    longitude: data.longitude,
    timezoneOffset: data.timezoneOffset,
  };
}

/** A birth as the server compares it. */
export function compareBirth(birth: Pick<StoredBirthData, 'date' | 'time' | 'timezoneOffset' | 'latitude' | 'longitude'>, hourKnown = true): CompareBirth {
  return { birthDate: birthInstant(birth).toISOString(), latitude: birth.latitude, longitude: birth.longitude, hourKnown };
}
