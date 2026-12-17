import test from 'node:test';
import assert from 'node:assert/strict';
import type { Sky } from '../src/utils/astrocartography.js';
import { angleAspects } from '../src/utils/astromap-aspects.js';
import { readPlaceNow } from '../src/utils/astromap-here.js';
import {
  THEMES,
  crossingsNear,
  findCrossings,
  linesNear,
  paransNear,
  placeInfluences,
  placeThemes,
  replyThemes,
  type LineRef,
  type PersonalTheme,
  type ThemeId,
} from '../src/utils/astromap-zones.js';

// A sky like a real one, the same as in astromap-zones.test.ts.
const sky: Sky = {
  gmst: 123.4,
  planets: [
    { name: 'Sun', ra: 84.1, dec: 23.3, lon: 84.6 },
    { name: 'Moon', ra: 200.5, dec: -10.2, lon: 199.2 },
    { name: 'Mercury', ra: 70.3, dec: 22.1, lon: 71.0 },
    { name: 'Venus', ra: 40.8, dec: 15.6, lon: 43.1 },
    { name: 'Mars', ra: 10.2, dec: 3.4, lon: 11.0 },
    { name: 'Jupiter', ra: 100.7, dec: 23.1, lon: 99.2 },
    { name: 'Saturn', ra: 290.4, dec: -21.3, lon: 291.5 },
    { name: 'Uranus', ra: 278.2, dec: -23.5, lon: 277.6 },
    { name: 'Neptune', ra: 284.9, dec: -21.6, lon: 284.0 },
    { name: 'Pluto', ra: 226.3, dec: -1.5, lon: 226.0 },
  ],
};
const wrap = (degrees: number) => ((((degrees + 180) % 360) + 360) % 360) - 180;

const theme = (id: ThemeId, score: number): PersonalTheme => {
  const info = THEMES.find(t => t.id === id);
  assert.ok(info, id);
  return { id, kind: info.kind, score, level: score >= 60 ? 'strong' : score >= 45 ? 'moderate' : 'mild', why: [] };
};

/** A server answer as /astrology/astrocartography-interpretations sends it, with these themes and pairs. */
function reply(lines: Record<string, PersonalTheme[]>, pairs: Record<string, PersonalTheme[]> = {}) {
  const interpretations: Record<string, Record<string, unknown>> = { MC: {}, IC: {}, ASC: {}, DSC: {} };
  for (const lineType of Object.keys(interpretations)) {
    for (const { name } of sky.planets) {
      interpretations[lineType]![name] = { title: `${name} ${lineType}`, themes: lines[`${name} ${lineType}`] ?? [] };
    }
  }
  const crossings = Object.fromEntries(Object.entries(pairs).map(([pair, themes]) => [pair, { text: 'Together.', aspect: null, note: 'A note.', themes }]));
  return { success: true, interpretations, crossings };
}

// Every line of the chart has themes, and every pair too, so any place reads something.
const everywhere = reply(
  Object.fromEntries(
    sky.planets.flatMap(({ name }, i) =>
      (['MC', 'IC', 'ASC', 'DSC'] as const).map((lineType, j) => [
        `${name} ${lineType}`,
        [theme(THEMES[(i + j) % THEMES.length]!.id, 40 + ((i * 7 + j * 11) % 50)), theme(THEMES[(i * 3 + j + 5) % THEMES.length]!.id, 35 + ((i + j * 5) % 40))],
      ]),
    ),
  ),
  Object.fromEntries(sky.planets.flatMap((a, i) => sky.planets.slice(i + 1).map((b, j) => [`${a.name}-${b.name}`, [theme(THEMES[(i + j) % THEMES.length]!.id, 55)]]))),
);

test('the widget reads a place exactly as the map\'s place reading does', () => {
  const themes = replyThemes(everywhere);
  const crossings = findCrossings(sky);
  let named = 0;
  for (let latitude = -60; latitude <= 60; latitude += 7.5) {
    for (let longitude = -180; longitude < 180; longitude += 11.25) {
      // The map's own steps, as AstroCartography.tsx took them before they were shared.
      const lines = linesNear(sky, latitude, longitude);
      const near = crossingsNear(crossings, latitude, longitude);
      const parans = paransNear(crossings, latitude, new Set(near.map(({ crossing }) => crossing.id))).slice(0, 4);
      const aspects = angleAspects(sky, latitude, longitude);
      const reaching = lines.filter(line => line.band !== null);
      const map = placeThemes({ lines: reaching, crossings: near, parans, aspects }, themes.lineThemes, themes.pairThemes);

      assert.deepEqual(placeInfluences(sky, crossings, latitude, longitude), { lines, reaching, crossings: near, parans, aspects });
      const here = readPlaceNow(sky, everywhere, latitude, longitude);
      assert.deepEqual(here.reaching, reaching);
      assert.deepEqual(here.nearest, lines[0]);
      if (reaching.length === 0) {
        assert.deepEqual([here.good, here.caution], [[], []]);
        continue;
      }
      assert.deepEqual(here.good, map.filter(t => t.kind === 'good').slice(0, 4), `${latitude}, ${longitude}`);
      assert.deepEqual(here.caution, map.filter(t => t.kind === 'caution').slice(0, 3), `${latitude}, ${longitude}`);
      if (here.good.length + here.caution.length > 0) named++;
    }
  }
  assert.ok(named > 100, `${named} places named an area of life`);
});

test('on a Venus line a place is good for love; on a Mars line, watch for accidents', () => {
  const answer = reply({ 'Venus MC': [theme('love', 70), theme('friendship', 50)], 'Mars MC': [theme('accidents', 65)] });
  const venus = readPlaceNow(sky, answer, 40, wrap(40.8 - 123.4));
  assert.equal(venus.themesReady, true);
  assert.deepEqual(venus.reaching[0] && [venus.reaching[0].planet, venus.reaching[0].lineType, venus.reaching[0].band], ['Venus', 'MC', 'line']);
  assert.deepEqual(venus.good.map(t => [t.id, t.level]), [['love', 'strong'], ['friendship', 'moderate']]);
  assert.deepEqual(venus.good[0]?.from, ['Venus MC']);
  const mars = readPlaceNow(sky, answer, 40, wrap(10.2 - 123.4));
  assert.deepEqual(mars.caution.map(t => t.id), ['accidents']);
});

test('without the member\'s readings, or far from every line, no area of life is named', () => {
  const at: [number, number] = [40, wrap(40.8 - 123.4)];
  for (const free of [null, { success: false }, { success: true, interpretations: null }, 'nonsense']) {
    const place = readPlaceNow(sky, free, ...at);
    assert.equal(place.themesReady, false);
    assert.deepEqual([place.good, place.caution], [[], []]);
    assert.equal(place.reaching[0]?.planet, 'Venus', 'the lines are known without Pro');
  }
  // A place no line reaches: the nearest is still known, and nothing is named.
  const far = [...Array(73).keys()].flatMap(i => [...Array(37).keys()].map(j => [-72 + j * 4, -180 + i * 5] as const))
    .find(([latitude, longitude]) => linesNear(sky, latitude, longitude).every(line => line.band === null));
  assert.ok(far, 'some place on the map is out of every line\'s reach');
  const place = readPlaceNow(sky, everywhere, ...far);
  assert.deepEqual([place.reaching, place.good, place.caution], [[], [], []]);
  assert.ok(place.nearest && place.nearest.km > 1100);
});

test('a reply is read as far as it is sound', () => {
  const lineRef: LineRef = { planet: 'Venus', lineType: 'MC' };
  const themes = replyThemes({ success: true, interpretations: { MC: { Venus: { themes: [theme('love', 70), { id: 'nothing' }] } }, IC: null }, crossings: { 'Venus-Jupiter': { text: 'Luck.', aspect: null, note: 'Easy.', themes: [theme('travel', 55)] } } });
  assert.equal(themes.ready, true);
  assert.deepEqual(themes.lineThemes(lineRef).map(t => t.id), ['love']);
  assert.deepEqual(themes.lineThemes({ planet: 'Mars', lineType: 'IC' }), []);
  assert.deepEqual(themes.pairThemes('Venus-Jupiter').map(t => t.id), ['travel']);
  assert.deepEqual(themes.pairThemes('Sun-Moon'), []);
});
