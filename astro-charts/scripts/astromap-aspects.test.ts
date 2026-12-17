import test from 'node:test';
import assert from 'node:assert/strict';
import type { Sky } from '../src/utils/astrocartography.js';
import { ASPECT_ORB, angleAspectStrength, angleAspects, aspectLines, localAngles } from '../src/utils/astromap-aspects.js';

const sky: Sky = {
  gmst: 123.4,
  planets: [
    { name: 'Sun', ra: 84.1, dec: 23.3, lon: 84.6 },
    { name: 'Moon', ra: 200.5, dec: -10.2, lon: 199.2 },
    { name: 'Venus', ra: 40.8, dec: 15.6, lon: 43.1 },
    { name: 'Mars', ra: 10.2, dec: 3.4, lon: 11.0 },
  ],
};
const gap = (a: number, b: number) => Math.abs(((((a - b + 180) % 360) + 360) % 360) - 180);

test('a place\'s angles: Aries culminating at the equator puts Cancer rising, and the MC ignores latitude', () => {
  const at = (longitude: number, latitude: number) => localAngles({ gmst: 0, planets: [] }, latitude, longitude);
  const equator = at(0, 0);
  assert.ok(gap(equator.mc, 0) < 1e-9 && gap(equator.asc, 90) < 1e-9, JSON.stringify(equator));
  assert.ok(gap(at(90, 0).asc, 180) < 1e-9);
  assert.ok(gap(at(0, 50).mc, at(0, -30).mc) < 1e-9);
  // Further north, the same sidereal time raises a later degree when Aries culminates.
  assert.ok(at(0, 50).asc > at(0, 0).asc);
});

test('on every drawn aspect line, the aspect is exact', () => {
  const lines = aspectLines(sky);
  // Four planets, three aspects, two sides: one meridian each, and a curve unless it never rises.
  assert.ok(lines.filter(line => line.angle === 'MC').length === 24);
  assert.ok(lines.filter(line => line.angle === 'ASC').length >= 20);
  for (const line of lines) {
    for (const point of line.points.filter((_, i) => i % 7 === 0)) {
      if (Math.abs(point.latitude) > 84) continue;
      const found = angleAspects(sky, point.latitude, point.longitude, 0.05).find(a => a.planet === line.planet && a.kind === line.kind && a.angle === line.angle);
      assert.ok(found, `${line.id} at ${point.latitude.toFixed(2)}, ${point.longitude}`);
    }
  }
  assert.equal(aspectLines(sky, new Set(['Mars'])).every(line => line.planet === 'Mars'), true);
});

test('aspects to angles count within 3°, below a main line, and fade with distance from exact', () => {
  assert.equal(angleAspectStrength('Square', 0), 0.45);
  assert.ok(angleAspectStrength('Trine', 0) < 0.45 && angleAspectStrength('Sextile', 0) < angleAspectStrength('Trine', 0));
  assert.equal(angleAspectStrength('Square', ASPECT_ORB), 0);
  assert.ok(angleAspectStrength('Square', 1) > angleAspectStrength('Square', 2));
  const near = angleAspects(sky, 30, 40);
  assert.ok(near.every((a, i) => a.orb <= ASPECT_ORB && (i === 0 || (near[i - 1]?.orb ?? 0) <= a.orb)));
});
