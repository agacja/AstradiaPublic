import test from 'node:test';
import assert from 'node:assert/strict';
import { RULERS, carryEverywhere, closeAspects, tensePatterns, type CarryInput } from '../src/utils/astromap-carry.js';

const order = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'];
// A made-up chart: Aries on the 7th house, so Mars rules partners; Venus in the 7th.
const input = (changes: Partial<CarryInput> = {}): CarryInput => ({
  houses: { Sun: 4, Moon: 2, Mercury: 4, Venus: 7, Mars: 11, Jupiter: 9, Saturn: 10, Uranus: 5, Neptune: 5, Pluto: 3 },
  cuspSigns: ['Libra', 'Scorpio', 'Sagittarius', 'Capricorn', 'Aquarius', 'Pisces', 'Aries', 'Taurus', 'Gemini', 'Cancer', 'Leo', 'Virgo'],
  aspects: [
    { planet1: 'Moon', planet2: 'Saturn', type: 'Opposition', orb: 7.5 },
    { planet1: 'Moon', planet2: 'Jupiter', type: 'Trine', orb: 1.2 },
    { planet1: 'Moon', planet2: 'Pluto', type: 'Square', orb: 2.0 },
    { planet1: 'Venus', planet2: 'Mars', type: 'Opposition', orb: 3.1 },
    { planet1: 'Mars', planet2: 'Saturn', type: 'Square', orb: 6.5 },
    { planet1: 'Mars', planet2: 'Uranus', type: 'Conjunction', orb: 4.0 },
    { planet1: 'Venus', planet2: 'Jupiter', type: 'Sextile', orb: 5.5 },
  ],
  turnedUp: [{ planet: 'Moon', lineType: 'MC', km: 120 }],
  order,
  pairText: pair => `[${pair}]`,
  ...changes,
});

test('every sign has a ruler, and the three late signs their modern one too', () => {
  assert.equal(Object.keys(RULERS).length, 12);
  assert.deepEqual(RULERS.Scorpio, ['Mars', 'Pluto']);
  assert.deepEqual(RULERS.Gemini, ['Mercury']);
});

test('only close aspects count: tense ones within 6° (8° with the lights), easy ones within 4°, tense first', () => {
  const moon = closeAspects('Moon', input().aspects);
  // The 7.5° opposition to Saturn counts for the Moon (8°), the 2° square first.
  assert.deepEqual(moon.map(a => [a.other, a.type]), [['Pluto', 'Square'], ['Saturn', 'Opposition'], ['Jupiter', 'Trine']]);
  const mars = closeAspects('Mars', input().aspects);
  // The 6.5° square to Saturn is too wide for Mars; a conjunction with Uranus is tense.
  assert.deepEqual(mars.map(a => [a.other, a.type, a.tense]), [['Venus', 'Opposition', true], ['Uranus', 'Conjunction', true]]);
  // A 5.5° sextile is too wide to name.
  assert.ok(!closeAspects('Venus', input().aspects).some(a => a.type === 'Sextile'));
});

test('partners are read from the 7th house: its sign, its ruler and the planets in it', () => {
  const [partners] = carryEverywhere(input());
  assert.equal(partners?.title, 'Partners (your 7th house)');
  const text = partners?.lines.join('\n') ?? '';
  assert.match(text, /^Your 7th house, partners, is in Aries here, ruled by your Mars\./);
  assert.match(text, /Your Mars is in your 11th house here \(friends, groups and hopes\)\./);
  // The pair's meaning is looked up in chart order.
  assert.match(text, /Your Mars opposes your Venus \(3\.1° from exact\): you feel pulled between the two, and balance is the work\. \[Venus-Mars\]/);
  assert.match(text, /Your Venus is in your 7th house here \(partners and contracts\)\./);
});

test('Venus and Mars are not told twice, and the Moon says when a line turns it up', () => {
  const sections = carryEverywhere(input());
  assert.deepEqual(sections.map(s => s.title), ['Partners (your 7th house)', 'Feelings (your Moon)']);
  const feelings = sections[1]?.lines ?? [];
  assert.equal(feelings[0], 'Your Moon is in your 2nd house here (money and possessions). A line in reach turns it up here: your Moon MC line, 120 km (75 mi) away.');
  assert.equal(feelings.length, 4);
  // With Libra on the 7th, Venus rules it, and Mars gets its own love section.
  const libra = carryEverywhere(input({ cuspSigns: ['Aries', 'Taurus', 'Gemini', 'Cancer', 'Leo', 'Virgo', 'Libra', 'Scorpio', 'Sagittarius', 'Capricorn', 'Aquarius', 'Pisces'] }));
  assert.deepEqual(libra.map(s => s.title), ['Partners (your 7th house)', 'Love and desire (Venus and Mars)', 'Feelings (your Moon)']);
  assert.match(libra[1]?.lines[0] ?? '', /^Your Mars is in your 11th house here/);
});

test('tense patterns bind planets through tense aspects and say where they fall here', () => {
  const { aspects, houses } = input();
  const patterns = tensePatterns(aspects, houses, order);
  // Moon-Saturn (7.5°, lights), Moon-Pluto, Venus-Mars, Mars-Uranus: Saturn and Pluto join the Moon, Venus and Uranus join Mars.
  assert.deepEqual(patterns.map(p => p.planets), [['Moon', 'Saturn', 'Pluto'], ['Venus', 'Mars', 'Uranus']]);
  const [, love] = patterns;
  assert.equal(love?.partners, true);
  assert.match(love?.text ?? '', /^Your Venus, your Mars and your Uranus are tied together by tense aspects at birth: Venus opposes Mars \(3\.1°\) and Mars is conjunct Uranus \(4\.0°\)\./);
  assert.match(love?.text ?? '', /your 7th house \(partners and contracts\) for your Venus/);
  assert.match(love?.text ?? '', /so here it plays out in your relationships and romance\. /);
  // Moved so nothing falls in the 5th or 7th: no relationship line.
  const elsewhere = tensePatterns(aspects, { ...houses, Venus: 9, Uranus: 3 }, order);
  assert.ok(!elsewhere.some(p => /relationships/.test(p.text)));
  // No line in reach: quieter. A Uranus line on the Descendant nearby: louder, in relationships most of all.
  assert.match(love?.text ?? '', /No line in reach turns any of it up here, so it stays quieter here\.$/);
  const loud = tensePatterns(aspects, houses, order, [{ planet: 'Uranus', lineType: 'DSC', km: 150 }]);
  assert.match(loud[1]?.text ?? '', /Here your Uranus DSC line \(150 km \(95 mi\)\) turns it up, on the Descendant, the partner angle, so it reaches your relationships most of all: this pattern is louder here than elsewhere\.$/);
  const faint = tensePatterns(aspects, houses, order, [{ planet: 'Mars', lineType: 'MC', km: 900 }]);
  assert.match(faint[1]?.text ?? '', /Your Mars MC line \(900 km \(560 mi\)\) turns it up only faintly here\.$/);
});
