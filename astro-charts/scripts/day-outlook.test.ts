import test from 'node:test';
import assert from 'node:assert/strict';
import { dayExplained, dayForecast, dayNet, daySides, dayStars, type DayScores, type DayTone } from '../src/utils/day-outlook.js';

const scores = (net: number, outlook: DayTone, [bullish, bearish, volatility] = [100, 0, 0]): DayScores => ({ net, outlook, bullish, bearish, volatility });
const TONES: DayTone[] = ['bullish', 'bearish', 'neutral', 'volatile'];

test('the stars are on the side of the word, and reach both ends', () => {
  const table: Array<[number, DayTone, number]> = [
    [20, 'bullish', 4], [35, 'bullish', 4], [55, 'bullish', 4], [60, 'bullish', 5], [100, 'bullish', 5],
    [0, 'neutral', 3], [15, 'neutral', 3], [-15, 'neutral', 3], [40, 'volatile', 3],
    [-20, 'bearish', 2], [-55, 'bearish', 2], [-60, 'bearish', 1], [-100, 'bearish', 1],
  ];
  for (const [net, outlook, stars] of table) assert.equal(dayStars({ net, outlook }), stars, `${outlook} ${net}`);
});

test('the three sides are parts of a whole and say so', () => {
  assert.deepEqual(daySides(scores(35, 'bullish')).map((s) => [s.label, s.value]), [['Bullish', '100%'], ['Bearish', '0%'], ['Volatile', '0%']]);
  assert.deepEqual(daySides(scores(-10, 'neutral', [35, 45, 20])).map((s) => s.percent), [35, 45, 20]);
  // A score is never more than the whole bar, and never less than none of it.
  assert.deepEqual(daySides(scores(0, 'neutral', [180, -40, Number.MIN_VALUE])).map((s) => s.percent), [100, 40, 0]);
});

test('a day that is all one side and light says both', () => {
  // The card the owner asked about: 100, 0 and 0 with a net of +35.
  assert.equal(dayExplained(scores(35, 'bullish')), 'Everything that counts today is favorable. Together it comes to +35 of 100, a moderate day.');
  assert.equal(dayExplained(scores(-20, 'bearish', [0, 100, 0])), 'Everything that counts today is testing. Together it comes to −20 of 100, a light day.');
  assert.equal(dayExplained(scores(0, 'volatile', [0, 0, 100])), 'Everything that counts today is unsettled. Together it comes to 0 of 100, an unsettled day.');
  assert.match(dayExplained(scores(70, 'bullish', [80, 15, 5])), /^The bars show how today’s aspects split\..*\+70 of 100, a strong day\.$/);
  assert.equal(dayExplained(scores(0, 'neutral', [0, 0, 0])), 'Nothing that counts touches this chart today.');
});

test('the net keeps its sign, and nothing is neither plus nor minus', () => {
  assert.deepEqual([35, -20, 0, -0, 0.4, -0.4].map(dayNet), ['+35', '−20', '0', '0', '0', '0']);
});

test('only a strong day is called strong', () => {
  assert.equal(dayForecast({ net: 35, outlook: 'bullish' }, []).title, 'Favorable');
  assert.equal(dayForecast({ net: 60, outlook: 'bullish' }, []).title, 'Strongly favorable');
  assert.equal(dayForecast({ net: -35, outlook: 'bearish' }, []).title, 'Caution advised');
  assert.equal(dayForecast({ net: -60, outlook: 'bearish' }, []).title, 'Strong caution advised');
});

test('a planet in a money house is named on the days it helps or tests', () => {
  assert.match(dayForecast({ net: 35, outlook: 'bullish' }, ['Jupiter', 'Venus']).body, /Jupiter.*Venus/);
  assert.doesNotMatch(dayForecast({ net: 35, outlook: 'bullish' }, ['Saturn', 'Mars']).body, /Saturn|Mars/);
  assert.match(dayForecast({ net: -35, outlook: 'bearish' }, ['Saturn', 'Mars']).body, /Saturn.*Mars/);
});

test('every text is plain: no dash, no exclamation mark, no semicolon', () => {
  for (const outlook of TONES) {
    for (const net of [-100, -60, -30, -10, 0, 10, 30, 60, 100]) {
      const all = scores(net, outlook, [40, 40, 20]);
      const { title, body } = dayForecast(all, ['Jupiter', 'Venus', 'Saturn', 'Mars']);
      for (const text of [title, body, dayExplained(all), dayExplained(scores(net, outlook))]) {
        assert.doesNotMatch(text, /[—–!;]| - /, text);
        assert.ok(text.length > 4);
      }
    }
  }
});
