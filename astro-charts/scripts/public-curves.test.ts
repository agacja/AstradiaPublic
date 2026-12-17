import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { monthEndPoints, roundSignificant, PUBLIC_DIR, type CurveFile, type CurvePoint } from './public-curves.js';

const significantDigits = (value: number) => {
  if (value === 0) return 0;
  const digits = value.toExponential().split('e')[0].replace(/[-.]/g, '').replace(/0+$/, '');
  return digits.length;
};

test('rounding keeps three significant digits', () => {
  assert.equal(roundSignificant(4.804854194009757), 4.8);
  assert.equal(roundSignificant(1.7849277010741238), 1.78);
  assert.equal(roundSignificant(0.9882744611638224), 0.988);
  assert.equal(roundSignificant(123456), 123000);
});

test('a daily series becomes the first day plus one point per month', () => {
  const daily: CurvePoint[] = [];
  let bot = 2, hold = 5;
  for (let day = 0; day < 400; day++) {
    const t = new Date(Date.UTC(2020, 0, 15 + day)).toISOString().slice(0, 10);
    bot *= 1 + ((day % 7) - 3) * 0.004;
    hold *= 1 + ((day % 5) - 2) * 0.006;
    daily.push({ t, bot, hold });
  }
  const reduced = monthEndPoints(daily);
  assert.equal(reduced[0].t, '2020-01-15');
  assert.deepEqual([reduced[0].bot, reduced[0].hold], [1, 1]);
  const months = new Set(reduced.slice(1).map(p => p.t.slice(0, 7)));
  assert.equal(months.size, reduced.length - 1, 'never two points in one month after the first day');
  assert.equal(reduced[reduced.length - 1].t, daily[daily.length - 1].t);
  for (const p of reduced) {
    assert.ok(significantDigits(p.bot) <= 3 && significantDigits(p.hold) <= 3);
  }
});

test('no published curve carries day-level information', () => {
  for (const name of readdirSync(PUBLIC_DIR).filter(f => f.endsWith('.json'))) {
    const shipped = JSON.parse(readFileSync(join(PUBLIC_DIR, name), 'utf8')) as CurveFile;
    for (const window of [shipped.full, shipped.test]) {
      const perMonth = new Map<string, number>();
      for (const p of window.slice(1)) perMonth.set(p.t.slice(0, 7), (perMonth.get(p.t.slice(0, 7)) ?? 0) + 1);
      assert.ok([...perMonth.values()].every(n => n === 1), `${name}: more than one point in a month`);
      for (const p of window) {
        assert.ok(significantDigits(p.bot) <= 3 && significantDigits(p.hold) <= 3, `${name}: unrounded value at ${p.t}`);
        assert.deepEqual(Object.keys(p).sort(), ['bot', 'hold', 't'], `${name}: unexpected field at ${p.t}`);
      }
    }
  }
});
