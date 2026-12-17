import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  checkBirthForm,
  firstInvalidField,
  localDateString,
  toBirthData,
  type BirthFormValues,
} from '../src/utils/birth-form.ts';

const TODAY = '2026-11-27';

// A made-up visitor: no real person's birth data belongs in a test.
const filled: BirthFormValues = {
  date: '1990-03-20',
  time: '08:45',
  place: 'Lisbon, Portugal',
  latitude: 38.7223,
  longitude: -9.1393,
  livesAtBirthplace: true,
  currentPlace: '',
  currentLatitude: null,
  currentLongitude: null,
};

test('a filled form has nothing to report', () => {
  assert.deepEqual(checkBirthForm(filled, TODAY), {});
  assert.equal(firstInvalidField({}), null);
});

test('a visitor who lives where they were born is never asked for a current city', () => {
  const errors = checkBirthForm({ ...filled, livesAtBirthplace: true, currentPlace: 'half typed', currentLatitude: null }, TODAY);
  assert.equal(errors.currentPlace, undefined);
});

test('a missing current city is reported under the current city, in its own words', () => {
  const errors = checkBirthForm({ ...filled, livesAtBirthplace: false }, TODAY);
  assert.deepEqual(Object.keys(errors), ['currentPlace']);
  assert.match(errors.currentPlace!, /^Current city: /);
  // The message that started this: it sat under the birthplace and read as if the birthplace were missing.
  assert.doesNotMatch(errors.currentPlace!, /birth ?(place|location)/i);
});

test('a missing birthplace is reported under the birthplace', () => {
  const errors = checkBirthForm({ ...filled, latitude: null, longitude: null }, TODAY);
  assert.deepEqual(Object.keys(errors), ['place']);
  assert.match(errors.place!, /^Birthplace: /);
});

test('every message names the field it sits under', () => {
  const errors = checkBirthForm(
    { ...filled, date: '', time: '', latitude: null, longitude: null, livesAtBirthplace: false },
    TODAY,
  );
  assert.match(errors.date!, /^Date of birth: /);
  assert.match(errors.time!, /^Time of birth: /);
  assert.match(errors.place!, /^Birthplace: /);
  assert.match(errors.currentPlace!, /^Current city: /);
  assert.equal(firstInvalidField(errors), 'date', 'the cursor goes to the first one on the page');
  assert.equal(firstInvalidField({ currentPlace: errors.currentPlace, place: errors.place }), 'place');
});

test('the date must be a real day, not in the future and not before 1900', () => {
  assert.match(checkBirthForm({ ...filled, date: '' }, TODAY).date!, /choose the day/);
  assert.match(checkBirthForm({ ...filled, date: '1990-02-30' }, TODAY).date!, /not a date/);
  assert.match(checkBirthForm({ ...filled, date: '2026-11-28' }, TODAY).date!, /not come yet/);
  assert.match(checkBirthForm({ ...filled, date: '1899-12-31' }, TODAY).date!, /1900/);
  assert.equal(checkBirthForm({ ...filled, date: TODAY }, TODAY).date, undefined);
  assert.equal(checkBirthForm({ ...filled, date: '1900-01-01' }, TODAY).date, undefined);
  assert.equal(checkBirthForm({ ...filled, date: '2000-02-29' }, TODAY).date, undefined);
});

test('the time must be a time on the clock', () => {
  for (const time of ['', '8:45', '24:00', '12:60', 'noon']) {
    assert.ok(checkBirthForm({ ...filled, time }, TODAY).time, time);
  }
  for (const time of ['00:00', '12:00', '23:59']) {
    assert.equal(checkBirthForm({ ...filled, time }, TODAY).time, undefined, time);
  }
});

test('coordinates typed by hand must be a point on the globe', () => {
  assert.match(checkBirthForm({ ...filled, latitude: 91 }, TODAY).place!, /^Birthplace: latitude runs/);
  assert.match(checkBirthForm({ ...filled, longitude: -181 }, TODAY).place!, /^Birthplace: latitude runs/);
  assert.match(checkBirthForm({ ...filled, latitude: Number.NaN }, TODAY).place!, /pick it from the list/);
  assert.equal(checkBirthForm({ ...filled, latitude: -90, longitude: 180 }, TODAY).place, undefined);
  const away = { ...filled, livesAtBirthplace: false, currentLatitude: 95, currentLongitude: 10 };
  assert.match(checkBirthForm(away, TODAY).currentPlace!, /^Current city: latitude runs/);
});

test('the saved record uses the birthplace as the current place when the visitor lives there', () => {
  assert.deepEqual(toBirthData(filled), {
    date: '1990-03-20',
    time: '08:45',
    location: 'Lisbon, Portugal',
    latitude: 38.7223,
    longitude: -9.1393,
    timezoneOffset: 0,
    currentLocation: 'Lisbon, Portugal',
    currentLatitude: 38.7223,
    currentLongitude: -9.1393,
  });
  // Anything left in the hidden current-city box is not used.
  const leftover = { ...filled, currentPlace: 'Oslo, Norway', currentLatitude: 59.91, currentLongitude: 10.75 };
  assert.equal(toBirthData(leftover).currentLocation, 'Lisbon, Portugal');
  assert.equal(toBirthData(leftover).currentLatitude, 38.7223);
});

test('the saved record keeps the current city of a visitor who moved', () => {
  const moved = { ...filled, livesAtBirthplace: false, currentPlace: 'Oslo, Norway', currentLatitude: 59.91, currentLongitude: 10.75 };
  const saved = toBirthData(moved);
  assert.equal(saved.location, 'Lisbon, Portugal');
  assert.equal(saved.latitude, 38.7223);
  assert.equal(saved.currentLocation, 'Oslo, Norway');
  assert.equal(saved.currentLatitude, 59.91);
  assert.equal(saved.currentLongitude, 10.75);
});

test('coordinates with no name are saved as a custom location', () => {
  assert.equal(toBirthData({ ...filled, place: '  ' }).location, 'Custom Location');
  const moved = { ...filled, livesAtBirthplace: false, currentPlace: '', currentLatitude: 1, currentLongitude: 2 };
  assert.equal(toBirthData(moved).currentLocation, 'Custom Location');
});

test('a form that was not checked is not saved', () => {
  assert.throws(() => toBirthData({ ...filled, latitude: null }), /without a birthplace/);
  assert.throws(() => toBirthData({ ...filled, livesAtBirthplace: false }), /without a current city/);
});

test('the time zone is not asked for: the saved offset is the birthplace clock on that day', () => {
  // Lisbon kept Greenwich time in March 1990 and went an hour ahead in summer.
  assert.equal(toBirthData(filled).timezoneOffset, 0);
  assert.equal(toBirthData({ ...filled, date: '1990-07-20' }).timezoneOffset, 1);
  // Where the visitor lives now does not move the birth clock.
  const moved = { ...filled, date: '1990-07-20', livesAtBirthplace: false, currentPlace: 'Delhi, India', currentLatitude: 28.61, currentLongitude: 77.21 };
  assert.equal(toBirthData(moved).timezoneOffset, 1);
});

test('today is read from the visitor\'s own calendar', () => {
  assert.equal(localDateString(new Date(2026, 0, 5, 23, 59)), '2026-01-05');
  assert.equal(localDateString(new Date(1999, 11, 31, 0, 0)), '1999-12-31');
});
