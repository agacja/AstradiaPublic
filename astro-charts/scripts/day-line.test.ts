import test from 'node:test';
import assert from 'node:assert/strict';
import { standKind, whenText } from '../src/components/your-day/line.js';
import { wrapped } from '../src/utils/share-card.js';
import { DEFAULT_BOARD, JOINS_AFTER, WIDGETS } from '../src/components/your-day/catalogue.js';
import { isFreeTab } from '../src/utils/feature-access.js';

const at = new Date(2026, 11, 1, 16, 40).toISOString();

test('a line says when it is felt, by how fast its planet moves', () => {
  assert.match(whenText({ pace: 'hours', at }), /^Strongest around \d/);
  assert.match(whenText({ pace: 'days', at }), /^Exact at \d/);
  assert.equal(whenText({ pace: 'weeks', at }), 'Exact today, felt for weeks');
  assert.equal(whenText({ pace: 'months', at }), 'Exact today, felt for months');
  assert.equal(whenText({ pace: 'day', at: null }), 'All day');
});

test('a line takes the mark of how its planet stands', () => {
  assert.equal(standKind('flows'), 'flow');
  assert.equal(standKind('tests'), 'test');
  assert.equal(standKind('meets'), 'live');
  assert.equal(standKind(null), 'rest');
});

test('a sentence on a picture is broken where it fits, and no word is lost', () => {
  const measure = (text: string) => text.length;
  assert.deepEqual(wrapped('You talk with your whole face today.', 14, measure), ['You talk with', 'your whole', 'face today.']);
  assert.deepEqual(wrapped('One', 14, measure), ['One']);
  assert.deepEqual(wrapped('', 14, measure), []);
  // A word longer than the line stands alone rather than disappearing.
  assert.deepEqual(wrapped('a supercalifragilistic day', 8, measure), ['a', 'supercalifragilistic', 'day']);
});

test('the line is the first widget of a new board and of a saved one, and is free', () => {
  assert.equal(DEFAULT_BOARD[0], 'line');
  assert.equal(JOINS_AFTER.line, 'first');
  assert.equal(WIDGETS.line.pro, undefined);
  assert.equal(isFreeTab(WIDGETS.line.tab), true);
});
