import { beforeEach, test } from 'node:test';
import assert from 'node:assert/strict';
import { compareBirth, loadPeople, personFrom, removePerson, savePerson } from '../src/utils/people.ts';
import { isFreeTab } from '../src/utils/feature-access.ts';
import type { StoredBirthData } from '../src/utils/birthData.ts';

const kept = new Map<string, string>();
Object.assign(globalThis, {
  localStorage: {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
    removeItem: (key: string) => void kept.delete(key),
  },
});
beforeEach(() => kept.clear());

const birth: StoredBirthData = {
  date: '1992-10-24', time: '08:30', location: 'Warsaw, Poland', latitude: 52.2297, longitude: 21.0122, timezoneOffset: 1,
  currentLocation: 'Lisbon, Portugal', currentLatitude: 38.72, currentLongitude: -9.14,
};

test('a person keeps their birth and nothing of where they live', () => {
  const ana = personFrom('  Ana  ', birth, true, 'a');
  assert.deepEqual(ana, {
    id: 'a', name: 'Ana', date: '1992-10-24', time: '08:30', timeKnown: true, place: 'Warsaw, Poland',
    latitude: 52.2297, longitude: 21.0122, timezoneOffset: 1,
  });
  assert.equal(personFrom('x'.repeat(90), birth, true, 'b').name.length, 40);
});

test('people are kept in the browser, the newest first, and removed', () => {
  const [a, b] = ['a', 'b'].map((id) => personFrom(id, birth, true, id));
  let people = savePerson(savePerson(loadPeople(), a), b);
  assert.deepEqual(people.map((one) => one.id), ['b', 'a']);
  assert.deepEqual(loadPeople(), people);
  // Saved again, one is there once, with what is newest.
  people = savePerson(people, { ...a, name: 'Ana' });
  assert.deepEqual(loadPeople().map((one) => [one.id, one.name]), [['a', 'Ana'], ['b', 'b']]);
  assert.deepEqual(removePerson(people, 'a').map((one) => one.id), ['b']);
  assert.deepEqual(loadPeople().map((one) => one.id), ['b']);
});

test('what is not a person in the store is left out, and a broken store is empty', () => {
  const ana = personFrom('Ana', birth, true, 'a');
  kept.set('astradia:people', JSON.stringify([ana, null, 5, { ...ana, latitude: 'north' }, { name: 'Ben' }]));
  assert.deepEqual(loadPeople(), [ana]);
  for (const broken of ['not json', '{"a":1}', 'null']) {
    kept.set('astradia:people', broken);
    assert.deepEqual(loadPeople(), []);
  }
});

test('a birth is sent as its moment and place, and whether the hour is known', () => {
  assert.deepEqual(compareBirth(birth), { birthDate: '1992-10-24T07:30:00.000Z', latitude: 52.2297, longitude: 21.0122, hourKnown: true });
  assert.equal(compareBirth(personFrom('Ana', birth, false, 'a'), false).hourKnown, false);
  // The server refuses a body with a field it does not know: no name goes with it.
  assert.deepEqual(Object.keys(compareBirth(personFrom('Ana', birth, true, 'a'))).sort(), ['birthDate', 'hourKnown', 'latitude', 'longitude']);
});

test('comparing charts, a member’s link and the pages found by searching need no membership', () => {
  for (const tab of ['compare', 'with', 'found']) assert.ok(isFreeTab(tab), tab);
});
