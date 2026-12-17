import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { build } from 'esbuild';
import type { AstroCartographyData, AstroLine, SkyPlanet } from '../src/utils/astrocartography.js';
import { toLineCollection, toLineLabels } from '../src/utils/astromap-geo.js';
import { distanceKm, linesNear } from '../src/utils/astromap-zones.js';

// The map's own calculation, as the page runs it. It reads the planets from
// Astronomy Engine, whose ESM build this test runner cannot load directly, so
// it is bundled first, the way Vite bundles it for the page (as
// scripts/test-wellbeing.mjs does for the wellbeing tests).
async function loadCalculation(): Promise<(date: Date, latitude: number, longitude: number) => AstroCartographyData> {
  const dir = await mkdtemp(join(tmpdir(), 'astradia-astromap-lines-'));
  try {
    const outfile = join(dir, 'astrocartography.mjs');
    await build({
      entryPoints: [fileURLToPath(new URL('../src/utils/astrocartography.ts', import.meta.url))],
      bundle: true,
      platform: 'node',
      format: 'esm',
      outfile,
      banner: { js: "import { createRequire } from 'node:module'; const require = createRequire(import.meta.url);" },
      logLevel: 'warning',
    });
    const module = await import(pathToFileURL(outfile).href) as typeof import('../src/utils/astrocartography.js');
    return module.calculateAstrocartography;
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}
const calculateAstrocartography = await loadCalculation();

const DEG = Math.PI / 180;
const PLANETS = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'];
const HORIZON_TYPES = ['ASC', 'DSC'] as const;
/** The curves are drawn between these latitudes, in steps of one degree along the line. */
const BAND = 75;
const STEP_KM = 111.195;
const wrap = (degrees: number) => ((((degrees + 180) % 360) + 360) % 360) - 180;
const colorOf = () => '#000';

// Every tenth day of thirty years: 1,096 skies, in which a planet stands within
// half a degree of the celestial equator 178 times (every planet but Pluto).
const DAY = 86_400_000;
const charts: AstroCartographyData[] = [];
for (let time = Date.UTC(2000, 0, 1); time < Date.UTC(2030, 0, 1); time += 10 * DAY) {
  charts.push(calculateAstrocartography(new Date(time), 0, 0));
}

const lineOf = (data: AstroCartographyData, planet: string, lineType: AstroLine['lineType']) =>
  data.lines.find(line => line.planet === planet && line.lineType === lineType);
/** The planet's hour angle at a longitude, in degrees: 0 on its MC line, negative where it is still rising. */
const hourAngle = (data: AstroCartographyData, planet: SkyPlanet, longitude: number) => wrap(data.sky.gmst + longitude - planet.ra);
/** The planet's height above the horizon at a place, in degrees. */
function altitude(data: AstroCartographyData, planet: SkyPlanet, latitude: number, longitude: number): number {
  const hour = hourAngle(data, planet, longitude) * DEG;
  return Math.asin(Math.max(-1, Math.min(1,
    Math.sin(latitude * DEG) * Math.sin(planet.dec * DEG) + Math.cos(latitude * DEG) * Math.cos(planet.dec * DEG) * Math.cos(hour)))) / DEG;
}
/** A curve the map cuts off starts and ends within one step of the band's edges. */
const reachesTheBand = (south: number, north: number) => south < 1 - BAND + 1e-9 && north > BAND - 1 - 1e-9;
/** The two points a curve gets where it crosses the antimeridian, one on each side of it. */
const onAntimeridian = (point: AstroLine['points'][number]) => Math.abs(point.longitude) === 180;
/** Each rising and setting line of each chart, with the planet it belongs to. */
function* horizonLines(): Generator<{ data: AstroCartographyData; planet: SkyPlanet; line: AstroLine; name: string }> {
  for (const data of charts) {
    for (const planet of data.sky.planets) {
      for (const lineType of HORIZON_TYPES) {
        const line = lineOf(data, planet.name, lineType);
        assert.ok(line, `${planet.name} ${lineType} is missing (declination ${planet.dec})`);
        yield { data, planet, line, name: `${planet.name} ${lineType} (declination ${planet.dec.toFixed(4)})` };
      }
    }
  }
}

test('every planet has all four of its lines, also when it stands near the celestial equator', () => {
  let nearEquator = 0;
  let closest = Infinity;
  for (const data of charts) {
    assert.deepEqual(data.sky.planets.map(planet => planet.name), PLANETS);
    assert.deepEqual(
      data.lines.map(line => `${line.planet} ${line.lineType}`),
      PLANETS.flatMap(planet => ['MC', 'IC', 'ASC', 'DSC'].map(lineType => `${planet} ${lineType}`)),
    );
    for (const planet of data.sky.planets) {
      if (Math.abs(planet.dec) < 0.5) nearEquator++;
      closest = Math.min(closest, Math.abs(planet.dec));
    }
  }
  // The planets that lost their lines when the curves were stepped by longitude: the sweep must keep including them.
  assert.ok(nearEquator > 100, `${nearEquator} planets within 0.5° of the celestial equator`);
  assert.ok(closest < 0.01, `closest to the celestial equator: ${closest}°`);
  // Mars 0.05° north of the celestial equator: before, neither its ASC nor its DSC line was drawn.
  const mars = calculateAstrocartography(new Date('1950-01-13T00:00:00Z'), 0, 0);
  assert.ok(Math.abs(mars.sky.planets[4]?.dec ?? 90) < 0.1);
  assert.ok((lineOf(mars, 'Mars', 'ASC')?.points.length ?? 0) > 150 && (lineOf(mars, 'Mars', 'DSC')?.points.length ?? 0) > 150);
});

test('at every point of a rising or setting line the planet is on the horizon, rising on ASC and setting on DSC', () => {
  let points = 0;
  for (const { data, planet, line, name } of horizonLines()) {
    for (const point of line.points) {
      const height = Math.abs(altitude(data, planet, point.latitude, point.longitude));
      // A point at the antimeridian lies on the straight piece between two points of the curve, under 2 km from it.
      assert.ok(height < (onAntimeridian(point) ? 2 / STEP_KM : 1e-9), `${name}: altitude ${height}° at ${point.latitude}, ${point.longitude}`);
      // Rising places are west of the planet's MC line (hour angle below 0), setting places east of it.
      const side = Math.sin(hourAngle(data, planet, point.longitude) * DEG) * (line.lineType === 'ASC' ? 1 : -1);
      assert.ok(side < 1e-9, `${name}: wrong side of the MC line at ${point.latitude}, ${point.longitude}`);
      points++;
    }
  }
  assert.ok(points > 3_000_000, `${points}`);
});

test('a place on a drawn line is on that line for the readings too', () => {
  let checked = 0;
  for (const { data, planet, line, name } of horizonLines()) {
    line.points.forEach((point, i) => {
      // The readings measure all ten planets at once: every 23rd point, and both ends.
      if (i % 23 !== 0 && i !== line.points.length - 1) return;
      const near = linesNear(data.sky, point.latitude, point.longitude)
        .find(found => found.planet === planet.name && (found.lineType === 'ASC' || found.lineType === 'DSC'));
      assert.ok(near && near.km < (onAntimeridian(point) ? 2 : 1e-6), `${name}: ${near?.km} km at ${point.latitude}, ${point.longitude}`);
      // Where the ASC and DSC lines meet, on the planet's MC or IC line, either name is right.
      const whereTheyMeet = Math.abs(Math.sin(hourAngle(data, planet, point.longitude) * DEG)) < 1e-9;
      if (!whereTheyMeet) assert.equal(near.lineType, line.lineType, `${name} at ${point.latitude}, ${point.longitude}`);
      checked++;
    });
  }
  assert.ok(checked > 150_000, `${checked}`);
});

test('a line runs from south to north in steps of one degree, as far as the planet rises and sets or the map draws it', () => {
  for (const { data, planet, line, name } of horizonLines()) {
    const { points } = line;
    const [first, last] = [points[0], points[points.length - 1]];
    assert.ok(first && last, name);
    points.forEach((point, i) => {
      assert.ok(Math.abs(point.latitude) <= BAND && Math.abs(point.longitude) <= 180, `${name}: off the map at ${point.latitude}, ${point.longitude}`);
      const previous = points[i - 1];
      if (!previous) return;
      assert.ok(point.latitude >= previous.latitude, `${name}: not south to north at ${point.latitude}`);
      // No gap: neighbours are one step apart, the short way round the world.
      assert.ok(distanceKm(previous.latitude, previous.longitude, point.latitude, point.longitude) < STEP_KM * 1.001, `${name}: a gap before ${point.latitude}, ${point.longitude}`);
      // A jump in longitude is a crossing of the antimeridian, with a point on each side of it.
      if (Math.abs(point.longitude - previous.longitude) > 4) {
        assert.ok(onAntimeridian(previous) && point.longitude === -previous.longitude && point.latitude === previous.latitude, `${name}: a jump before ${point.latitude}, ${point.longitude}`);
      }
    });
    // North of 90° minus its declination a planet never sets or never rises: there its two lines meet and end.
    const reach = 90 - Math.abs(planet.dec);
    if (reach <= BAND) {
      const other = lineOf(data, planet.name, line.lineType === 'ASC' ? 'DSC' : 'ASC');
      const [otherFirst, otherLast] = [other?.points[0], other?.points[other.points.length - 1]];
      assert.ok(otherFirst && otherLast, name);
      assert.ok(Math.abs(first.latitude + reach) < 1e-6 && Math.abs(last.latitude - reach) < 1e-6, `${name}: ${first.latitude} to ${last.latitude}`);
      assert.ok(distanceKm(first.latitude, first.longitude, otherFirst.latitude, otherFirst.longitude) < 1e-3, `${name}: open in the south`);
      assert.ok(distanceKm(last.latitude, last.longitude, otherLast.latitude, otherLast.longitude) < 1e-3, `${name}: open in the north`);
    } else {
      assert.ok(reachesTheBand(first.latitude, last.latitude), `${name}: ${first.latitude} to ${last.latitude}`);
    }
  }
});

test('the map draws every line whole and labels it', () => {
  for (const data of charts) {
    const collection = toLineCollection(data.lines, colorOf);
    assert.equal(collection.features.length, 40);
    collection.features.forEach((feature, i) => {
      const line = data.lines[i];
      assert.ok(line);
      if (line.lineType === 'MC' || line.lineType === 'IC') return;
      const paths = feature.geometry.coordinates;
      const name = `${line.planet} ${line.lineType}`;
      // One path, or two when the line crosses the antimeridian; no point is dropped and no path spans the world.
      assert.ok(paths.length === 1 || paths.length === 2, `${name}: ${paths.length} paths`);
      assert.equal(paths.reduce((count, path) => count + path.length, 0), line.points.length, name);
      for (const path of paths) {
        path.forEach((position, j) => {
          const previous = path[j - 1];
          if (previous) assert.ok(Math.abs((position[0] ?? 0) - (previous[0] ?? 0)) <= 4, `${name}: a segment across the map`);
        });
      }
    });
    assert.equal(toLineLabels(data.lines, colorOf).length, 40);
  }
});

test('a planet on the celestial equator rises and sets along the two meridians 90° either side of its MC line', () => {
  // The March equinox of 2024, found as the moment the Sun's declination passes zero.
  let before = Date.UTC(2024, 2, 19);
  let after = Date.UTC(2024, 2, 21);
  const sunAt = (time: number) => calculateAstrocartography(new Date(time), 0, 0);
  const declination = (data: AstroCartographyData) => data.sky.planets[0]?.dec ?? NaN;
  assert.ok(declination(sunAt(before)) < 0 && declination(sunAt(after)) > 0);
  while (after - before > 1) {
    const middle = Math.floor((before + after) / 2);
    if (declination(sunAt(middle)) < 0) before = middle; else after = middle;
  }
  const data = sunAt(after);
  const sun = data.sky.planets[0];
  assert.ok(sun && Math.abs(sun.dec) < 1e-6, `declination ${sun?.dec}`);
  const mc = wrap(sun.ra - data.sky.gmst);
  for (const [lineType, offset] of [['ASC', -90], ['DSC', 90]] as const) {
    const points = lineOf(data, 'Sun', lineType)?.points ?? [];
    // The whole band the map draws, south to north, on one meridian: not the equator.
    assert.ok(points.length >= 149, `Sun ${lineType}: ${points.length} points`);
    assert.ok(reachesTheBand(points[0]?.latitude ?? 0, points[points.length - 1]?.latitude ?? 0), `Sun ${lineType}`);
    for (const point of points) {
      assert.ok(Math.abs(wrap(point.longitude - mc - offset)) < 1e-4, `Sun ${lineType}: ${point.longitude} at ${point.latitude}, MC line at ${mc}`);
    }
  }
});
