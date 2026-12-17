import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ownValue } from '../src/utils/own-value.ts';

const charts: Record<string, { birthDate: Date }> = { BTC: { birthDate: new Date('2009-01-03T12:00:00Z') } };
// Names every object answers to without holding them itself.
const inherited = ['constructor', 'toString', 'valueOf', 'hasOwnProperty', 'isPrototypeOf', '__proto__', '__defineGetter__', 'toLocaleString'];

test('a symbol the table holds is found', () => {
  assert.equal(ownValue(charts, 'BTC'), charts.BTC);
});

test('a symbol that names something every object inherits is not found', () => {
  for (const symbol of inherited) {
    // What the dashboard used to do: this is a function or a prototype, and
    // reading a chart from it threw and blanked the app.
    assert.ok((charts as Record<string, unknown>)[symbol] !== undefined, `${symbol} is inherited`);
    assert.equal(ownValue(charts, symbol), undefined, symbol);
  }
});

test('an unknown symbol, a missing table and a symbol that is not text are all "not found"', () => {
  assert.equal(ownValue(charts, 'DOGE'), undefined);
  assert.equal(ownValue(charts, ''), undefined);
  assert.equal(ownValue(undefined, 'BTC'), undefined);
  assert.equal(ownValue(null, 'BTC'), undefined);
  for (const notText of [undefined, null, 0, {}, ['BTC']]) assert.equal(ownValue(charts, notText), undefined);
});

test('a row stored under an inherited name is still found when the table itself holds it', () => {
  // What a server answer looks like once parsed: its keys are its own.
  const results = JSON.parse('{"constructor":{"score":1},"__proto__":{"score":2}}') as Record<string, { score: number }>;
  assert.deepEqual(ownValue(results, 'constructor'), { score: 1 });
  assert.deepEqual(ownValue(results, '__proto__'), { score: 2 });
});

test('the dashboard never indexes a table with a widget symbol directly', () => {
  const page = readFileSync(join(import.meta.dirname, '..', 'src', 'components', 'SocialDashboard.tsx'), 'utf8');
  for (const direct of ['charts[symbol]', 'charts[s]', 'assetScores[w.symbol]', 'results[s]', 'results?.[s]', 'results?.[symbol]', 'ASSET_CHARTS[symbol]', 'ASSET_CHARTS[w.symbol']) {
    assert.ok(!page.includes(direct), `${direct} looks a member-supplied symbol up among inherited names`);
  }
  // A friend's widget with a symbol that has no chart is not shown at all.
  assert.ok(page.includes("w.type === 'asset' && ownValue(ASSET_CHARTS, w.symbol)"));
});
