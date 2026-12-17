import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  ASPECT_KIND,
  ASPECT_PAIRS,
  HOUSE_NAME,
  NATAL_BODIES,
  PLANET_IN_HOUSE,
  PLANET_IN_SIGN,
  RETROGRADE_AT_BIRTH,
  RISING_SIGN,
  aspectName,
  houseHeading,
  natalAspectReading,
  natalPlacementReading,
  ordinal,
  threeSignsReading,
  threeSignsTitle,
} from '../src/utils/natal-reading/index.ts';

const SIGNS = ['Aries', 'Taurus', 'Gemini', 'Cancer', 'Leo', 'Virgo', 'Libra', 'Scorpio', 'Sagittarius', 'Capricorn', 'Aquarius', 'Pisces'];

// Pairs the sky can only form some ways: Mercury stays within 28° of the Sun,
// Venus within 47°, so neither ever trines, squares or opposes it, and the two
// together never get further apart than a sextile.
const ONLY_MEET = new Set(['Sun-Mercury', 'Sun-Venus']);
const NEVER_TESTED = new Set([...ONLY_MEET, 'Mercury-Venus']);

function allTexts(): string[] {
  const out: string[] = [];
  for (const signs of Object.values(PLANET_IN_SIGN)) out.push(...Object.values(signs));
  for (const houses of Object.values(PLANET_IN_HOUSE)) out.push(...Object.values(houses));
  for (const pair of Object.values(ASPECT_PAIRS)) out.push(...Object.values(pair).filter((t): t is string => !!t));
  out.push(...Object.values(ASPECT_KIND), ...Object.values(RETROGRADE_AT_BIRTH), ...Object.values(RISING_SIGN));
  return out;
}

test('every planet has a reading in every sign and every house', () => {
  for (const planet of NATAL_BODIES) {
    for (const sign of SIGNS) assert.ok(PLANET_IN_SIGN[planet]?.[sign], `${planet} in ${sign}`);
    for (let house = 1; house <= 12; house++) assert.ok(PLANET_IN_HOUSE[planet]?.[house], `${planet} in house ${house}`);
  }
});

test('every house has a name for the heading over the house reading', () => {
  for (let house = 1; house <= 12; house++) assert.ok(HOUSE_NAME[house], `name of house ${house}`);
  assert.equal(houseHeading(11), 'In your 11th house · Friends');
  assert.equal(houseHeading(1), 'In your 1st house · Self');
});

test('every pair of planets reads every way the sky can join them', () => {
  for (let i = 0; i < NATAL_BODIES.length; i++) {
    for (let j = i + 1; j < NATAL_BODIES.length; j++) {
      const key = `${NATAL_BODIES[i]}-${NATAL_BODIES[j]}`;
      const pair = ASPECT_PAIRS[key];
      assert.ok(pair?.fused, `${key} conjunction`);
      if (!ONLY_MEET.has(key)) assert.ok(pair.flowing, `${key} trine or sextile`);
      if (!NEVER_TESTED.has(key)) assert.ok(pair.testing, `${key} square or opposition`);
    }
  }
  assert.equal(Object.keys(ASPECT_PAIRS).length, 45);
});

test('the texts follow the house style: plain sentences, no em dashes, no exclamations', () => {
  for (const text of allTexts()) {
    assert.doesNotMatch(text, /[—–]/, text);
    assert.doesNotMatch(text, /!/, text);
    assert.doesNotMatch(text, /\bnot\b[^.]*,\s*but\b/i, text);
    assert.match(text, /^[A-Z]/, text);
    assert.match(text, /\.$/, text);
    assert.doesNotMatch(text, /\s{2,}/, text);
  }
});

test('no two readings are the same words', () => {
  const texts = allTexts();
  const seen = new Map<string, number>();
  for (const text of texts) seen.set(text, (seen.get(text) ?? 0) + 1);
  const repeated = [...seen].filter(([, count]) => count > 1).map(([text]) => text);
  assert.deepEqual(repeated, []);
});

test('a placement reads its sign, its house and its aspects, tightest first', () => {
  const reading = natalPlacementReading({
    planet: 'Mercury',
    sign: 'Scorpio',
    house: 12,
    retrograde: true,
    aspects: [
      { other: 'Mars', type: 'Square', orb: 3.2 },
      { other: 'Jupiter', type: 'Trine', orb: 0.8 },
      { other: 'Sun', type: 'Conjunction', orb: 5 },
    ],
  });
  assert.ok(reading);
  assert.equal(reading.inSign, PLANET_IN_SIGN.Mercury!.Scorpio);
  assert.equal(reading.inHouse, PLANET_IN_HOUSE.Mercury![12]);
  assert.equal(reading.retrograde, RETROGRADE_AT_BIRTH.Mercury);
  assert.deepEqual(reading.aspects.map(a => a.head), ['Trine Jupiter', 'Square Mars', 'Conjunct Sun']);
  assert.deepEqual(reading.aspects.map(a => a.nature), ['flowing', 'testing', 'fused']);
  assert.equal(reading.aspects[1]!.meaning, ASPECT_PAIRS['Mercury-Mars']!.testing);
  // The Sun comes before Mercury in the pair's key, whichever planet is asked about.
  assert.equal(reading.aspects[2]!.meaning, ASPECT_PAIRS['Sun-Mercury']!.fused);
});

test('a planet born direct says nothing about retrograde', () => {
  const reading = natalPlacementReading({ planet: 'Sun', sign: 'Leo', house: 10, retrograde: false, aspects: [] });
  assert.equal(reading?.retrograde, null);
  assert.deepEqual(reading?.aspects, []);
});

test('the slow planets say that a generation shares their sign', () => {
  for (const planet of ['Uranus', 'Neptune', 'Pluto']) {
    const reading = natalPlacementReading({ planet, sign: 'Capricorn', house: 4, retrograde: false, aspects: [] });
    assert.match(reading!.inSign, /everyone born around the same time/);
  }
  const personal = natalPlacementReading({ planet: 'Saturn', sign: 'Capricorn', house: 4, retrograde: false, aspects: [] });
  assert.doesNotMatch(personal!.inSign, /everyone born/);
});

test('an aspect the texts do not know is left out, never shown empty', () => {
  assert.equal(natalAspectReading('Mercury', 'Jupiter', 'Quincunx'), null);
  assert.equal(natalAspectReading('Mercury', 'Chiron', 'Trine'), null);
  assert.equal(natalAspectReading('Sun', 'Mercury', 'Square'), null);
  assert.equal(natalPlacementReading({ planet: 'Chiron', sign: 'Aries', house: 1, retrograde: false, aspects: [] }), null);
});

test('a pair reads the same from either planet', () => {
  assert.equal(natalAspectReading('Venus', 'Moon', 'Square')!.meaning, natalAspectReading('Moon', 'Venus', 'Opposition')!.meaning);
  assert.equal(natalAspectReading('Venus', 'Moon', 'Square')!.head, 'Square Moon');
  assert.equal(natalAspectReading('Moon', 'Venus', 'Opposition')!.head, 'Opposite Venus');
});

test('names and numbers read the way an astrologer says them', () => {
  assert.equal(aspectName('Mercury', 'Jupiter', 'Trine'), 'Mercury trine Jupiter');
  assert.equal(aspectName('Sun', 'Moon', 'Opposition'), 'Sun opposite Moon');
  assert.equal(aspectName('Venus', 'Mars', 'Conjunction'), 'Venus conjunct Mars');
  assert.deepEqual([1, 2, 3, 4, 11, 12].map(ordinal), ['1st', '2nd', '3rd', '4th', '11th', '12th']);
});

test('the three signs are named and read for every sign, each in its own words', () => {
  assert.equal(threeSignsTitle({ sun: 'Scorpio', moon: 'Virgo', rising: 'Sagittarius' }), 'Scorpio Sun, Virgo Moon, Sagittarius rising');
  const bodies = new Set<string>();
  for (const sign of SIGNS) {
    const parts = threeSignsReading({ sun: sign, moon: sign, rising: sign });
    assert.deepEqual(parts.map((part) => part.head), [`${sign} Sun`, `${sign} Moon`, `${sign} rising`]);
    for (const part of parts) {
      assert.match(part.body, /[.?]$/, part.body);
      // The Sun and the Moon give their first sentence only.
      if (!part.head.endsWith('rising')) assert.equal(part.body.match(/[.?](?=\s|$)/g)?.length, 1, part.body);
      assert.ok(part.body.length < 190, part.body);
      bodies.add(part.body);
    }
  }
  assert.equal(bodies.size, 36);
});

test('a sign without texts is left out of the three rather than shown empty', () => {
  assert.deepEqual(threeSignsReading({ sun: 'Ophiuchus', moon: 'Virgo', rising: 'Ophiuchus' }).map((part) => part.head), ['Virgo Moon']);
});
