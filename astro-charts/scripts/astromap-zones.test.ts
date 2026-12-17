import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import type { Sky } from '../src/utils/astrocartography.js';
import {
  KM_PER_DEGREE,
  THEMES,
  ZONE_KM,
  bandOf,
  crossingsNear,
  describeZones,
  findCrossings,
  HOUSE_AREAS,
  formatKm,
  houseMoves,
  linesNear,
  overlaps,
  paranStrength,
  rowLatitude,
  columnLongitude,
  zoneRaster,
  paransNear,
  parsePairs,
  parseThemes,
  placeThemes,
  zoneStrength,
  type LineRef,
  type NearLine,
  type PersonalTheme,
} from '../src/utils/astromap-zones.js';

// A sky like a real one: the planets' right ascension and declination, and sidereal time.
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
const DEG = Math.PI / 180;
const wrap = (degrees: number) => ((((degrees + 180) % 360) + 360) % 360) - 180;
const planet = (name: string) => {
  const found = sky.planets.find(p => p.name === name);
  assert.ok(found, name);
  return found;
};
const mcLongitude = (name: string) => wrap(planet(name).ra - sky.gmst);
const distanceTo = (latitude: number, longitude: number, { planet: name, lineType }: LineRef) =>
  linesNear(sky, latitude, longitude).find(line => line.planet === name && line.lineType === lineType)?.km ?? Infinity;

test('a place on a horizon line is on that line, by the line\'s own equation', () => {
  let checked = 0;
  for (const { name, ra, dec } of sky.planets) {
    for (let longitude = -170; longitude <= 170; longitude += 34) {
      // Where an ASC or DSC line crosses a longitude: tan(latitude) = -cos(H) / tan(declination).
      // (The points the map itself draws are checked in astromap-lines.test.ts.)
      const hour = wrap(sky.gmst + longitude - ra) * DEG;
      const latitude = Math.atan(-Math.cos(hour) / Math.tan(dec * DEG)) / DEG;
      if (Math.abs(latitude) > 70) continue;
      const lineType = Math.sin(hour) < 0 ? 'ASC' : 'DSC';
      assert.ok(distanceTo(latitude, longitude, { planet: name, lineType }) < 0.5, `${name} ${lineType} at ${latitude}, ${longitude}`);
      checked++;
    }
  }
  assert.ok(checked > 50);
});

test('an MC line is a meridian: 0 km on it, and 300 km east of it is 300 km at any latitude', () => {
  const venus = { planet: 'Venus', lineType: 'MC' } as const;
  assert.ok(distanceTo(0, mcLongitude('Venus'), venus) < 0.01);
  assert.ok(distanceTo(0, mcLongitude('Venus') + 180, { planet: 'Venus', lineType: 'IC' }) < 0.01);
  const away = 300 / KM_PER_DEGREE;
  assert.ok(Math.abs(distanceTo(0, mcLongitude('Venus') + away, venus) - 300) < 1);
  // At 60°N a degree of longitude is half as long, so the same 300 km is twice the longitude.
  const at60 = Math.asin(Math.sin(away * DEG) / Math.cos(60 * DEG)) / DEG;
  assert.ok(Math.abs(distanceTo(60, mcLongitude('Venus') - at60, venus) - 300) < 1);
});

test('a line is felt in bands that fade: strongest on it, gone past 700 miles', () => {
  assert.deepEqual([ZONE_KM.line, ZONE_KM.zone, ZONE_KM.edge].map(km => Math.round(km)), [241, 563, 1127]);
  assert.equal(zoneStrength(0), 1);
  assert.equal(zoneStrength(ZONE_KM.line), 0.8);
  assert.equal(zoneStrength(ZONE_KM.zone), 0.5);
  assert.ok(Math.abs(zoneStrength(ZONE_KM.edge) - 0.1) < 1e-9);
  assert.equal(zoneStrength(ZONE_KM.edge + 1), 0);
  const between = zoneStrength(400);
  assert.ok(between < 0.8 && between > 0.5);
  assert.deepEqual([100, 300, 800, 1200].map(bandOf), ['line', 'zone', 'edge', null]);
});

test('every crossing lies on both of its lines, and each is found once', () => {
  const crossings = findCrossings(sky);
  assert.ok(crossings.length > 100 && crossings.length <= 270, `${crossings.length}`);
  assert.equal(new Set(crossings.map(c => c.id)).size, crossings.length);
  const order = sky.planets.map(p => p.name);
  for (const crossing of crossings) {
    assert.notEqual(crossing.a.planet, crossing.b.planet);
    assert.ok(order.indexOf(crossing.a.planet) < order.indexOf(crossing.b.planet), crossing.id);
    assert.equal(crossing.pair, `${crossing.a.planet}-${crossing.b.planet}`);
    assert.ok(distanceTo(crossing.latitude, crossing.longitude, crossing.a) < 1, `${crossing.id} a`);
    assert.ok(distanceTo(crossing.latitude, crossing.longitude, crossing.b) < 1, `${crossing.id} b`);
  }
});

test('a crossing is read within 350 km of its point, and along its latitude as a paran', () => {
  const crossings = findCrossings(sky);
  const [crossing] = crossings;
  assert.ok(crossing);
  const [nearest] = crossingsNear(crossings, crossing.latitude, crossing.longitude);
  assert.equal(nearest?.crossing.id, crossing.id);
  assert.ok((nearest?.km ?? Infinity) < 0.01 && nearest?.strength === 1);
  // 100 km north of it, still near.
  const north = crossingsNear(crossings, crossing.latitude + 100 / KM_PER_DEGREE, crossing.longitude);
  assert.ok(north.some(near => near.crossing.id === crossing.id));
  // Half a world away on the same latitude (half a degree off): its paran, unless already read as a crossing.
  const far = wrap(crossing.longitude + 180);
  const parans = paransNear(crossings, crossing.latitude + 0.5);
  assert.ok(parans.some(paran => paran.crossing.id === crossing.id && paran.strength > 0.3 && paran.strength < 0.5));
  assert.ok(!paransNear(crossings, crossing.latitude, new Set([crossing.id])).some(paran => paran.crossing.id === crossing.id));
  assert.ok(paransNear(crossings, crossing.latitude + 0.5).every(paran => paran.degrees < 2));
  assert.ok(!crossingsNear(crossings, crossing.latitude, far).some(near => near.crossing.id === crossing.id));
});

const theme = (id: PersonalTheme['id'], score: number): PersonalTheme => ({
  id,
  kind: THEMES.find(t => t.id === id)?.kind ?? 'good',
  score,
  level: score >= 60 ? 'strong' : score >= 45 ? 'moderate' : 'mild',
  why: [],
});

test('lines whose zones overlap add up, each by its own distance; a line out of reach adds nothing', () => {
  const lines: NearLine[] = [
    { planet: 'Venus', lineType: 'DSC', km: 240, band: 'line', strength: 0.8 },
    { planet: 'Jupiter', lineType: 'MC', km: 560, band: 'zone', strength: 0.5 },
    { planet: 'Mars', lineType: 'ASC', km: 2000, band: null, strength: 0 },
  ];
  const themes: Record<string, PersonalTheme[]> = {
    'Venus DSC': [theme('love', 80)],
    'Jupiter MC': [theme('love', 50), theme('career', 70)],
    'Mars ASC': [theme('accidents', 90)],
  };
  const read = placeThemes({ lines, crossings: [], parans: [] }, line => themes[`${line.planet} ${line.lineType}`] ?? [], () => []);
  const love = read.find(t => t.id === 'love');
  // 1 - (1 - 0.8 × 0.8) × (1 - 0.5 × 0.5) = 0.73
  assert.equal(love?.score, 73);
  assert.equal(love?.level, 'strong');
  assert.deepEqual(love?.from, ['Venus DSC', 'Jupiter MC']);
  assert.equal(read.find(t => t.id === 'career')?.score, 35);
  assert.equal(read.find(t => t.id === 'accidents'), undefined);
  assert.equal(read[0]?.id, 'love');
});

test('the zone reading says which lines still reach a place, and how they share it', () => {
  const venus: NearLine = { planet: 'Venus', lineType: 'DSC', km: 380, band: 'zone', strength: 0.66 };
  const jupiter: NearLine = { planet: 'Jupiter', lineType: 'MC', km: 610, band: 'edge', strength: 0.47 };
  const far: NearLine = { planet: 'Saturn', lineType: 'IC', km: 1500, band: null, strength: 0 };
  const two = describeZones([venus, jupiter, far]);
  assert.match(two, /^2 of your lines reach here, and their zones overlap\./);
  assert.match(two, /Venus DSC line is the nearest, 380 km \(235 mi\) away and inside its zone, so it sets the tone/);
  assert.match(two, /Jupiter MC line, 610 km \(380 mi\) away, adds a fainter note/);
  assert.match(two, /does not cancel them/);
  assert.match(describeZones([venus, far]), /^Only your Venus DSC line reaches here, 380 km \(235 mi\) away: inside its zone/);
  assert.match(describeZones([far]), /^None of your lines reaches this place: the nearest, your Saturn IC line, is 1,500 km \(930 mi\) away, past the 1,130 km \(700 mi\)/);
  const mars: NearLine = { planet: 'Mars', lineType: 'ASC', km: 700, band: 'edge', strength: 0.4 };
  const sun: NearLine = { planet: 'Sun', lineType: 'IC', km: 1050, band: 'edge', strength: 0.15 };
  assert.match(describeZones([venus, jupiter, mars, sun]), /Further out, your Mars ASC line at 700 km and Sun IC line at 1,050 km add fainter notes\./);
  assert.equal(formatKm(4), 'under 10 km (6 mi)');
  assert.equal(formatKm(240), '240 km (150 mi)');
});

test('the themes are the ones the server scores, with the same good and caution sides', () => {
  const data = JSON.parse(readFileSync('server-rust/data/cartography-themes.json', 'utf8')) as {
    angles: Record<string, { weights: Record<string, number> }>;
    houses: Record<string, { good: string[]; caution: string[] }>;
  };
  for (const angle of Object.values(data.angles)) {
    assert.deepEqual(Object.keys(angle.weights).sort(), THEMES.map(t => t.id).sort());
  }
  const kind = (id: string) => THEMES.find(t => t.id === id)?.kind;
  for (const house of Object.values(data.houses)) {
    for (const id of house.good) assert.equal(kind(id), 'good', id);
    for (const id of house.caution) assert.equal(kind(id), 'caution', id);
  }
});

test('a malformed reply is read as far as it is sound', () => {
  const themes = parseThemes([
    { id: 'love', kind: 'good', score: 70, level: 'strong', why: ['Your Venus sits in your 7th house'] },
    { id: 'nothing', kind: 'good', score: 70, level: 'strong' },
    { id: 'travel', score: '70', level: 'strong' },
    null,
  ]);
  assert.deepEqual(themes, [{ id: 'love', kind: 'good', score: 70, level: 'strong', why: ['Your Venus sits in your 7th house'] }]);
  assert.deepEqual(parseThemes('love'), []);
  const pairs = parsePairs({ 'Venus-Jupiter': { text: 'Luck.', aspect: 'Trine', note: 'Easy.', themes: [] }, broken: { text: 1 } });
  assert.deepEqual(Object.keys(pairs), ['Venus-Jupiter']);
  assert.equal(pairs['Venus-Jupiter']?.aspect, 'Trine');
});

const nearLine = (latitude: number, longitude: number, name: string, lineType: string) =>
  linesNear(sky, latitude, longitude).find(line => line.planet === name && line.lineType === lineType);

test('west of a line the planet is still on the angular side; east of it, just past the angle', () => {
  const mc = mcLongitude('Venus');
  assert.deepEqual([nearLine(0, mc - 1, 'Venus', 'MC')?.side, nearLine(0, mc - 1, 'Venus', 'MC')?.house], ['west', 10]);
  assert.deepEqual([nearLine(0, mc + 1, 'Venus', 'MC')?.side, nearLine(0, mc + 1, 'Venus', 'MC')?.house], ['east', 9]);
  assert.deepEqual([nearLine(0, mc + 179, 'Venus', 'IC')?.side, nearLine(0, mc + 179, 'Venus', 'IC')?.house], ['west', 4]);
  assert.deepEqual([nearLine(0, mc - 179, 'Venus', 'IC')?.side, nearLine(0, mc - 179, 'Venus', 'IC')?.house], ['east', 3]);
  // On the horizon lines: a point on each, then a degree of longitude either way.
  const { ra, dec } = planet('Venus');
  for (const [lineType, west, east] of [['ASC', 1, 12], ['DSC', 7, 6]] as const) {
    const longitude = lineType === 'ASC' ? mc - 60 : mc + 60;
    const hour = wrap(sky.gmst + longitude - ra) * DEG;
    const latitude = Math.atan(-Math.cos(hour) / Math.tan(dec * DEG)) / DEG;
    assert.equal(nearLine(latitude, longitude - 1, 'Venus', lineType)?.house, west, `${lineType} west`);
    assert.equal(nearLine(latitude, longitude + 1, 'Venus', lineType)?.house, east, `${lineType} east`);
    assert.equal(nearLine(latitude, longitude - 1, 'Venus', lineType)?.side, 'west');
  }
});

test('overlapping zones pair up two different planets, the strongest blend first, named in chart order', () => {
  const line = (planetName: string, lineType: NearLine['lineType'], km: number): NearLine => ({
    planet: planetName, lineType, km, band: km <= 241 ? 'line' : km <= 563 ? 'zone' : km <= 1127 ? 'edge' : null,
    strength: zoneStrength(km), degrees: km / KM_PER_DEGREE, side: 'west', house: 10,
  });
  const order = sky.planets.map(p => p.name);
  const found = overlaps([line('Jupiter', 'MC', 300), line('Venus', 'DSC', 100), line('Venus', 'ASC', 900), line('Saturn', 'IC', 2000)], order);
  assert.deepEqual(found.map(o => o.pair), ['Venus-Jupiter']);
  assert.equal(found[0]?.a.lineType, 'DSC');
  assert.deepEqual(overlaps([line('Venus', 'DSC', 100)], order), []);
});

test('the relocated chart lists only the planets that change house', () => {
  const natal = { ascendantSign: 'Libra', midheavenSign: 'Cancer', houses: { Sun: 11, Moon: 5, Venus: 11 } };
  const here = { ascendantSign: 'Virgo', midheavenSign: 'Gemini', houses: { Sun: 12, Moon: 5, Venus: 10 } };
  assert.deepEqual(houseMoves(natal, here, ['Sun', 'Moon', 'Venus']), [
    { planet: 'Sun', from: 11, to: 12 },
    { planet: 'Venus', from: 11, to: 10 },
  ]);
  const data = JSON.parse(readFileSync('server-rust/data/cartography-themes.json', 'utf8')) as { houses: Record<string, { area: string }> };
  assert.deepEqual(HOUSE_AREAS, Array.from({ length: 12 }, (_, i) => data.houses[String(i + 1)]?.area));
});

test('the zone image shows a line strongest on it and nothing past 1,130 km, in Mercator rows', () => {
  const width = 360;
  const height = 360;
  assert.ok(Math.abs(rowLatitude(height / 2 - 0.5, height)) < 1e-9);
  assert.ok(rowLatitude(0, height) > 84 && rowLatitude(height - 1, height) < -84);
  const started = performance.now();
  const venus = zoneRaster(sky, (name, lineType) => (name === 'Venus' && lineType === 'MC' ? 1 : 0), width, height);
  const elapsed = performance.now() - started;
  const row = height / 2;
  const column = (longitude: number) => Math.round(((longitude + 180) / 360) * width - 0.5);
  const at = (longitude: number) => venus[row * width + column(longitude)] ?? -1;
  assert.ok(at(mcLongitude('Venus')) > 0.95, `${at(mcLongitude('Venus'))}`);
  assert.equal(at(wrap(mcLongitude('Venus') + 30)), 0);
  assert.ok(Math.abs(columnLongitude(column(mcLongitude('Venus')), width) - mcLongitude('Venus')) <= 0.5);
  assert.ok(venus.every(value => value >= 0 && value <= 1));
  assert.ok(zoneRaster(sky, () => 0, 36, 36).every(value => value === 0));
  // A paran colours its whole latitude, at every longitude alike, and nothing 2° away.
  const paran = zoneRaster(sky, () => 0, width, height, [], [{ latitude: 0, weight: 0.6 }]);
  const equator = Array.from({ length: width }, (_, x) => paran[row * width + x] ?? -1);
  const expected = 0.6 * paranStrength(Math.abs(rowLatitude(row, height)));
  assert.ok(expected > 0.2 && equator.every(value => Math.abs(value - expected) < 1e-6), `${equator[0]} vs ${expected}`);
  const north = Math.round(height / 2 - 0.5 - (3 / 360) * height * 1.2);
  assert.ok(rowLatitude(north, height) > 2 && (paran[north * width] ?? 1) === 0, `${rowLatitude(north, height)}`);
  // Every line at once, as an area of life is drawn: about 0.1 s here.
  const everything = performance.now();
  zoneRaster(sky, () => 0.6, width, height, [{ latitude: 10, longitude: 20, weight: 0.65 }]);
  console.log(`zone image ${width}x${height}: one line ${elapsed.toFixed(0)} ms, all lines ${(performance.now() - everything).toFixed(0)} ms`);
});

test('aspect lines shade the map only where an aspect to a place\'s angle is within 3°', () => {
  const width = 360;
  const height = 360;
  const values = zoneRaster(sky, () => 0, width, height, [], [], (planet, angle, kind) => (planet === 'Mars' && angle === 'MC' && kind === 'Square' ? 1 : 0));
  const row = height / 2;
  const lit = Array.from({ length: width }, (_, x) => values[row * width + x] ?? 0).map((value, x) => [value, columnLongitude(x, width)] as const).filter(([value]) => value > 0);
  // Mars squares the Midheaven on two meridians (ahead and behind), each a few degrees wide.
  assert.ok(lit.length > 0 && lit.length < 20, `${lit.length}`);
  assert.ok(lit.every(([value]) => value <= 0.45 + 1e-6));
  // The same latitude everywhere else stays clear.
  assert.ok(values.filter(value => value > 0).length < width * height * 0.06);
});
