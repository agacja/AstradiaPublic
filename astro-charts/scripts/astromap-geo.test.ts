import test from 'node:test';
import assert from 'node:assert/strict';
import type { AstroLine } from '../src/utils/astrocartography.js';
import { MERIDIAN_LATITUDE, labelLatitude, lineOfFeature, splitAtAntimeridian, toLineCollection, toLineLabels } from '../src/utils/astromap-geo.js';

const line = (lineType: AstroLine['lineType'], points: [number, number][]): AstroLine => ({
  planet: 'Venus',
  planetSymbol: '♀',
  lineType,
  color: '#000',
  points: points.map(([longitude, latitude]) => ({ longitude, latitude })),
});
const colorOf = () => '#d4569b';

test('a curve is cut where it crosses the antimeridian, never drawn across the world', () => {
  const segments = splitAtAntimeridian(line('ASC', [[170, 10], [176, 12], [-178, 14], [-172, 16]]).points);
  assert.deepEqual(segments, [[[170, 10], [176, 12]], [[-178, 14], [-172, 16]]]);
});

test('a lone point left by a cut is dropped, it cannot be drawn as a line', () => {
  const segments = splitAtAntimeridian(line('DSC', [[170, 10], [-178, 14], [-172, 16]]).points);
  assert.deepEqual(segments, [[[-178, 14], [-172, 16]]]);
});

test('MC and IC lines are meridians from pole to pole; ASC and DSC follow their points', () => {
  const collection = toLineCollection([
    line('MC', [[21, -80], [21, 0], [21, 80]]),
    line('IC', [[-159, -80], [-159, 80]]),
    line('ASC', [[0, 10], [2, 12], [4, 14]]),
  ], colorOf);
  assert.deepEqual(collection.features.map(f => f.geometry.coordinates), [
    [[[21, -MERIDIAN_LATITUDE], [21, MERIDIAN_LATITUDE]]],
    [[[-159, -MERIDIAN_LATITUDE], [-159, MERIDIAN_LATITUDE]]],
    [[[0, 10], [2, 12], [4, 14]]],
  ]);
  assert.deepEqual(collection.features.map(f => f.properties), [
    { planet: 'Venus', lineType: 'MC', color: '#d4569b', dashed: false },
    { planet: 'Venus', lineType: 'IC', color: '#d4569b', dashed: true },
    { planet: 'Venus', lineType: 'ASC', color: '#d4569b', dashed: false },
  ]);
});

test('a line with nothing to draw is left out', () => {
  assert.equal(toLineCollection([line('MC', []), line('DSC', [[5, 5]])], colorOf).features.length, 0);
});

test('each label has a latitude of its own, so labels of lines close together stay readable', () => {
  // Venus is the fourth planet: its MC label at 26°N, its ASC label 3° further, on the curve's nearest point.
  const curve = Array.from({ length: 32 }, (_, i): [number, number] => [i * 2, -31 + i * 2]);
  const labels = toLineLabels([line('MC', [[21, -80], [21, 80]]), line('ASC', curve), line('DSC', curve.slice(0, 10))], colorOf);
  assert.deepEqual(labels, [
    { key: 'Venus-MC', text: '♀ MC', color: '#d4569b', lngLat: [21, 26] },
    { key: 'Venus-ASC', text: '♀ ASC', color: '#d4569b', lngLat: [60, 29] },
  ]);
  // MC and ASC labels in the north, IC and DSC in the south; no two planets share a latitude.
  assert.deepEqual(['MC', 'IC', 'ASC', 'DSC'].map(type => labelLatitude('Venus', type as AstroLine['lineType'])), [26, -26, 29, -29]);
  const planets = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'];
  assert.equal(new Set(planets.map(planet => labelLatitude(planet, 'ASC'))).size, 10);
  assert.ok(planets.every(planet => labelLatitude(planet, 'MC') !== 0));
});

test('a click is read back only from a feature that is one of the planet lines', () => {
  assert.deepEqual(lineOfFeature({ planet: 'Mars', lineType: 'DSC', color: '#f00', dashed: true }), { planet: 'Mars', lineType: 'DSC' });
  assert.equal(lineOfFeature({ planet: 'Mars', lineType: 'XYZ' }), null);
  assert.equal(lineOfFeature({ name: 'Warsaw', class: 'city' }), null);
  assert.equal(lineOfFeature(null), null);
});
