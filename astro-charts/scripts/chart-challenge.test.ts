import test from 'node:test';
import assert from 'node:assert/strict';
import {
  challengeAnswerKey, challengeDate, challengeLink, dailyChallengePath,
  savedChoice, saveFirstChoice, shareChallenge,
} from '../src/components/your-day/challenge.js';
import { ADDED_WIDGETS, DEFAULT_BOARD, JOINS_AFTER, WIDGETS, gameUnderDay } from '../src/components/your-day/catalogue.js';

const day = '2026-12-03';
const born = '1988-03-16T09:30:00.000Z';
const choices = [{ id: 'sun' }, { id: 'venus' }, { id: 'saturn' }];

test('the public URL contains only the version and civil date, even for an old link', () => {
  const url = new URL(challengeLink('2000-02-29'));
  assert.equal(url.href, 'https://astradia.xyz/challenge/v1/2000-02-29');
  assert.equal(challengeDate(url.pathname), '2000-02-29');
  assert.equal(challengeDate('/challenge/v1/2100-12-31'), '2100-12-31');
  for (const invalid of ['/challenge/v2/2026-12-03', '/challenge/v1/2026-02-29', '/challenge/v1/02-29', '/challenge/v1/2101-01-01', '/challenge/v1/2026-12-03/venus', dailyChallengePath]) {
    assert.equal(challengeDate(invalid), null);
  }
});

test('both new and existing boards receive the free daily challenge', () => {
  assert.equal(WIDGETS.challenge.tab, 'today');
  assert.equal(WIDGETS.challenge.pro, undefined);
  assert.equal(DEFAULT_BOARD[DEFAULT_BOARD.indexOf('today') + 1], 'challenge');
  assert.ok(ADDED_WIDGETS.includes('challenge'));
  assert.equal(JOINS_AFTER.challenge, 'today');
});

test('a board kept with the game above the day has it moved under the day', () => {
  assert.deepEqual(gameUnderDay(['line', 'challenge', 'dos', 'today', 'place']), ['line', 'dos', 'today', 'challenge', 'place']);
  const under = ['line', 'today', 'money', 'challenge'] as const;
  assert.equal(gameUnderDay([...under]).join(), under.join());
  assert.deepEqual(gameUnderDay(['challenge', 'line']), ['challenge', 'line']);
  assert.deepEqual(gameUnderDay(['line', 'today']), ['line', 'today']);
});

test('progress follows the chart, active account and edition without exposing birth details', async () => {
  const key = await challengeAnswerKey(null, born, 51.507, -0.127, day);
  assert.ok(key);
  assert.equal(key, await challengeAnswerKey(null, born, 51.507, -0.127, day));
  assert.equal(new Set(await Promise.all([
    key,
    challengeAnswerKey('member', born, 51.507, -0.127, day),
    challengeAnswerKey(null, '1988-03-16T08:30:00.000Z', 51.507, -0.127, day),
    challengeAnswerKey(null, born, 51.507, -0.128, day),
    challengeAnswerKey(null, born, 51.508, -0.127, day),
    challengeAnswerKey(null, born, 51.507, -0.127, '2026-12-04'),
  ])).size, 6);
  assert.doesNotMatch(key, /1988-03-16|51\.507|-0\.127/);
});

test('a visit restores the first answer only for the same key and valid choice', () => {
  const values = new Map<string, string>();
  const original = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, v: string) => values.set(key, v),
  } });
  try {
    assert.equal(saveFirstChoice('profile-a', choices, 'sun'), 'sun');
    assert.equal(saveFirstChoice('profile-a', choices, 'venus'), 'sun');
    assert.equal(savedChoice('profile-a', choices), 'sun');
    assert.equal(savedChoice('profile-b', choices), null);
    values.set('profile-b', 'bad-saved-choice');
    assert.equal(savedChoice('profile-b', choices), null);
    assert.equal(saveFirstChoice('profile-b', choices, 'saturn'), 'saturn');
    assert.equal(savedChoice(null, choices), null);
    assert.equal(saveFirstChoice(null, choices, 'venus'), 'venus');
  } finally {
    if (original) Object.defineProperty(globalThis, 'localStorage', original);
    else Reflect.deleteProperty(globalThis, 'localStorage');
  }
});

test('native sharing sends the common question and URL, and cancellation leaves the clipboard alone', async () => {
  const payloads: ShareData[] = [];
  assert.equal(await shareChallenge(day, 'Which is closest?', {
    async share(data) { payloads.push(data!); },
  }), 'idle');
  assert.deepEqual(payloads, [{ title: 'Read Your Chart', text: 'Which is closest?', url: challengeLink(day) }]);
  let copied = false;
  assert.equal(await shareChallenge(day, '', {
    async share() { throw new DOMException('Canceled', 'AbortError'); },
    clipboard: { async writeText() { copied = true; } },
  }), 'idle');
  assert.equal(copied, false);
});

test('desktop sharing copies a usable link, and leaves it selectable when clipboard access is unavailable', async () => {
  const copied: string[] = [];
  const clipboard = { async writeText(text: string) { copied.push(text); } };
  assert.equal(await shareChallenge(day, '', { clipboard }), 'copied');
  assert.equal(await shareChallenge(day, '', {
    async share() { throw Error('unavailable'); }, clipboard,
  }), 'copied');
  assert.deepEqual(copied, [challengeLink(day), challengeLink(day)]);
  assert.equal(await shareChallenge(day, '', {}), 'manual');
  assert.equal(await shareChallenge(day, '', { clipboard: { async writeText() { throw Error('denied'); } } }), 'manual');
});
