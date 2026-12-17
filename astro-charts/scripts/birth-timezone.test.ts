import { test } from 'node:test';
import assert from 'node:assert/strict';
import { birthUtcOffset, formatUtcOffset, timeZoneAt, utcOffsetHours } from '../src/utils/birth-timezone.ts';
import { birthInstant } from '../src/utils/birthData.ts';

// City centres, to two decimals. No real person's birth data belongs here.
const PLACES = {
  warsaw: [52.23, 21.01],
  paris: [48.86, 2.35],
  madrid: [40.42, -3.7],
  lisbon: [38.72, -9.14],
  london: [51.51, -0.13],
  newYork: [40.71, -74.01],
  losAngeles: [34.05, -118.24],
  phoenix: [33.45, -112.07],
  delhi: [28.61, 77.21],
  kathmandu: [27.72, 85.32],
  sydney: [-33.87, 151.21],
  adelaide: [-34.93, 138.6],
} as const;

const offset = (place: keyof typeof PLACES, date: string, time = '12:00') =>
  birthUtcOffset(PLACES[place][0], PLACES[place][1], date, time);

test('a place gives its time zone', () => {
  assert.equal(timeZoneAt(...PLACES.warsaw), 'Europe/Warsaw');
  assert.equal(timeZoneAt(...PLACES.paris), 'Europe/Paris');
  assert.equal(timeZoneAt(...PLACES.delhi), 'Asia/Kolkata');
  assert.equal(timeZoneAt(...PLACES.phoenix), 'America/Phoenix');
  assert.equal(timeZoneAt(95, 10), null, 'not a point on the globe');
});

test('winter and summer births get the clock that was really in force', () => {
  const cases: [keyof typeof PLACES, string, number][] = [
    ['warsaw', '1990-01-15', 1], ['warsaw', '1990-07-15', 2],
    ['paris', '2000-01-15', 1], ['paris', '2000-07-15', 2],
    ['madrid', '1995-01-15', 1], ['madrid', '1995-07-15', 2],
    ['lisbon', '2005-01-15', 0], ['lisbon', '2005-07-15', 1],
    ['london', '2001-01-15', 0], ['london', '2001-07-15', 1],
    ['newYork', '1985-01-15', -5], ['newYork', '1985-07-15', -4],
    ['losAngeles', '1985-01-15', -8], ['losAngeles', '1985-07-15', -7],
    ['sydney', '1995-01-15', 11], ['sydney', '1995-07-15', 10],
    ['adelaide', '1995-01-15', 10.5], ['adelaide', '1995-07-15', 9.5],
    ['delhi', '1988-06-15', 5.5],
  ];
  for (const [place, date, hours] of cases) assert.equal(offset(place, date), hours, `${place} ${date}`);
});

test('what the old guess from longitude got wrong is right now', () => {
  // Longitude alone put Paris and Madrid on Greenwich time and Lisbon an hour behind it.
  assert.equal(offset('paris', '2000-01-15'), 1);
  assert.equal(offset('madrid', '1995-01-15'), 1);
  assert.equal(offset('lisbon', '2005-01-15'), 0);
});

test('the history of each clock is followed, not today\'s rule', () => {
  assert.equal(offset('warsaw', '1970-07-15'), 1, 'Poland kept no summer time from 1965 to 1976');
  assert.equal(offset('paris', '1970-07-15'), 1, 'nor France before 1976');
  assert.equal(offset('london', '1970-01-15'), 1, 'Britain stayed an hour ahead all year from 1968 to 1971');
  assert.equal(offset('lisbon', '1994-01-15'), 1, 'Portugal kept Central European time from 1992 to 1996');
  assert.equal(offset('phoenix', '1985-07-15'), -7, 'Arizona keeps no summer time');
  assert.equal(offset('kathmandu', '1980-06-15'), 5.5, 'Nepal moved from +5:30');
  assert.equal(offset('kathmandu', '1990-06-15'), 5.75, 'to +5:45 in 1986');
});

test('the night the clocks change', () => {
  // 28 March 2021: at 02:00 Warsaw clocks went to 03:00. 31 October 2021: at 03:00 they went back to 02:00.
  assert.equal(utcOffsetHours('Europe/Warsaw', '2021-03-28', '01:59'), 1);
  assert.equal(utcOffsetHours('Europe/Warsaw', '2021-03-28', '03:00'), 2);
  assert.equal(utcOffsetHours('Europe/Warsaw', '2021-03-28', '02:30'), 1, 'an hour that did not happen is read with the clock before the change');
  assert.equal(utcOffsetHours('Europe/Warsaw', '2021-10-31', '01:59'), 2);
  assert.equal(utcOffsetHours('Europe/Warsaw', '2021-10-31', '02:30'), 2, 'an hour that happened twice is its first time round');
  assert.equal(utcOffsetHours('Europe/Warsaw', '2021-10-31', '03:00'), 1);
});

test('what cannot be read gives no offset, and the form falls back to the sun', () => {
  assert.equal(utcOffsetHours('Nowhere/Nothing', '1990-01-15', '12:00'), null);
  assert.equal(utcOffsetHours('Europe/Warsaw', '', '12:00'), null);
  assert.equal(utcOffsetHours('Europe/Warsaw', '1990-01-15', ''), null);
  // The middle of the Atlantic has no country's clock; the sea zones run fifteen degrees to the hour.
  assert.equal(birthUtcOffset(30, -40, '1990-01-15', '12:00'), -3);
});

test('offsets are written the short way', () => {
  assert.equal(formatUtcOffset(2), 'UTC+2');
  assert.equal(formatUtcOffset(-5), 'UTC-5');
  assert.equal(formatUtcOffset(5.5), 'UTC+5:30');
  assert.equal(formatUtcOffset(5.75), 'UTC+5:45');
  assert.equal(formatUtcOffset(-3.5), 'UTC-3:30');
  assert.equal(formatUtcOffset(0), 'UTC');
  assert.equal(formatUtcOffset(-0), 'UTC');
});

test('a birth becomes the right instant, half-hour zones included', () => {
  const at = (timezoneOffset: number) => birthInstant({ date: '2000-01-01', time: '10:30', timezoneOffset }).toISOString();
  assert.equal(at(1), '2000-01-01T09:30:00.000Z');
  assert.equal(at(-5), '2000-01-01T15:30:00.000Z');
  // These three were drawn 30 or 45 minutes early: the half hour was dropped.
  assert.equal(at(5.5), '2000-01-01T05:00:00.000Z');
  assert.equal(at(5.75), '2000-01-01T04:45:00.000Z');
  assert.equal(at(-3.5), '2000-01-01T14:00:00.000Z');
  assert.equal(birthInstant({ date: '2000-01-01', time: '00:15', timezoneOffset: 9.5 }).toISOString(), '1999-12-31T14:45:00.000Z');
});
