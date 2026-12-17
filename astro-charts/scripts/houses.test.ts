// The house cusps the browser draws (src/utils/houses.ts) against Swiss
// Ephemeris, which the server uses: Placidus up to 66 degrees of latitude,
// and beyond it Porphyry between angles that still agree with Swiss Ephemeris.
import test from 'node:test';
import assert from 'node:assert/strict';
import { houses, porphyryCusps, PLACIDUS_MAX_LATITUDE } from '../src/utils/houses.ts';

/** Within this of Swiss Ephemeris, in arcminutes: six arcseconds. */
const TOLERANCE = 0.1;

const arcmin = (a: number, b: number) => Math.abs(((a - b + 540) % 360) - 180) * 60;
const julianDay = (iso: string) => Date.parse(iso) / 86400000 + 2440587.5;

async function swiss() {
  const { default: SwissEph } = await import('swisseph-wasm');
  const swe = new SwissEph();
  await swe.initSwissEph();
  return (jd: number, latitude: number, longitude: number) => {
    const h = swe.houses(jd, latitude, longitude, 'P');
    return { ascendant: h.ascmc[0], midheaven: h.ascmc[1], cusps: Array.from({ length: 12 }, (_, i) => h.cusps[i + 1]) };
  };
}

/** The charts the pages draw for the listed assets (CRYPTO_CHARTS, COMMODITY_CHARTS),
 *  at noon of the day: the hour of a birth is not in the public source. */
const ASSETS: [string, string, number, number][] = [
  ['BTC', '2009-01-03T12:00:00Z', 51.5074, -0.1278],
  ['ETH', '2015-07-30T12:00:00Z', 47.1724, 8.5175],
  ['ZEC', '2016-10-28T12:00:00Z', 39.7392, -104.9903],
  ['HYPE', '2024-11-29T12:00:00Z', 1.3521, 103.8198],
  ['GOLD', '1974-12-31T12:00:00Z', 40.7128, -74.006],
  ['SILVER', '1933-07-05T12:00:00Z', 40.7128, -74.006],
  ['OIL', '1983-03-30T12:00:00Z', 40.7128, -74.006],
];

/** Charts spread over 1900 to 2035, every longitude, and latitudes up to `maxLat`. */
function charts(count: number, maxLat: number, seed: number): [number, number, number][] {
  let state = seed;
  const next = () => (state = (state * 1103515245 + 12345) % 2147483648) / 2147483648;
  return Array.from({ length: count }, () => [
    2415020.5 + next() * (2464328.5 - 2415020.5),
    -maxLat + next() * 2 * maxLat,
    -180 + next() * 360,
  ]);
}

test('the listed assets get the Placidus houses Swiss Ephemeris gives them', async () => {
  const reference = await swiss();
  for (const [name, iso, latitude, longitude] of ASSETS) {
    const jd = julianDay(iso);
    const ours = houses(jd, latitude, longitude);
    const theirs = reference(jd, latitude, longitude);
    assert.ok(arcmin(ours.ascendant, theirs.ascendant) < TOLERANCE, `${name} ascendant`);
    assert.ok(arcmin(ours.midheaven, theirs.midheaven) < TOLERANCE, `${name} midheaven`);
    ours.cusps.forEach((cusp, i) => assert.ok(arcmin(cusp, theirs.cusps[i]) < TOLERANCE, `${name} cusp ${i + 1}`));
  }
});

test('every cusp is within six arcseconds of Swiss Ephemeris up to 66 degrees of latitude', async () => {
  const reference = await swiss();
  for (const [jd, latitude, longitude] of charts(3000, PLACIDUS_MAX_LATITUDE, 20261126)) {
    const ours = houses(jd, latitude, longitude);
    const theirs = reference(jd, latitude, longitude);
    const where = JSON.stringify({ jd, latitude, longitude });
    assert.ok(arcmin(ours.ascendant, theirs.ascendant) < TOLERANCE, `ascendant ${where}`);
    assert.ok(arcmin(ours.midheaven, theirs.midheaven) < TOLERANCE, `midheaven ${where}`);
    ours.cusps.forEach((cusp, i) => assert.ok(arcmin(cusp, theirs.cusps[i]) < TOLERANCE, `cusp ${i + 1} ${where}`));
    // The angles are the cusps of houses 1, 4, 7 and 10.
    assert.equal(ours.cusps[0], ours.ascendant);
    assert.equal(ours.cusps[9], ours.midheaven);
  }
});

test('inside the polar circles the quadrants are divided in three, between the same angles', async () => {
  const reference = await swiss();
  for (const [jd, latitude, longitude] of charts(500, 89, 7)) {
    if (Math.abs(latitude) <= PLACIDUS_MAX_LATITUDE) continue;
    const ours = houses(jd, latitude, longitude);
    const theirs = reference(jd, latitude, longitude);
    assert.deepEqual(ours.cusps, porphyryCusps(ours.ascendant, ours.midheaven));
    assert.ok(arcmin(ours.midheaven, theirs.midheaven) < TOLERANCE);
    // Near the poles the ascendant turns fast: half an arcminute.
    assert.ok(arcmin(ours.ascendant, theirs.ascendant) < 0.5, JSON.stringify({ jd, latitude, longitude }));
  }
});

test('the cusps go round the zodiac in order', () => {
  for (const [jd, latitude, longitude] of charts(1000, 89, 99)) {
    const { cusps } = houses(jd, latitude, longitude);
    let total = 0;
    for (let i = 0; i < 12; i++) total += (cusps[(i + 1) % 12] - cusps[i] + 360) % 360;
    assert.ok(Math.abs(total - 360) < 1e-6, JSON.stringify({ jd, latitude, longitude, cusps }));
  }
});
