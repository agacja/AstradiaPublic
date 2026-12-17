import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { coinSwitchFailureText, coinSwitchRefused, saveCoinSwitch, coinSwitchLanded } from '../src/utils/coin-switch.ts';

type Answer = Response | Error;

// Runs a save against a server that answers the two requests as given.
async function save(first: Answer, second?: Answer) {
  const original = globalThis.fetch;
  const requests: Array<{ url: string; body: unknown; auth: string | null }> = [];
  const answers = [first, second];
  globalThis.fetch = async (url, options) => {
    requests.push({
      url: String(url),
      body: JSON.parse(String(options?.body)),
      auth: new Headers(options?.headers).get('Authorization'),
    });
    const answer = answers[requests.length - 1];
    if (!answer) throw new Error('unexpected request');
    if (answer instanceof Error) throw answer;
    return answer;
  };
  try {
    return { result: await saveCoinSwitch('isolated-test', 'alice', 'BTC', true), requests };
  } finally { globalThis.fetch = original; }
}

const ok = (body: unknown) => Response.json(body);
const failed = (status: number) => Response.json({ success: false, error: 'no' }, { status });

test('a switch is saved only when both requests succeed, and then shows the server\'s own list', async () => {
  const { result, requests } = await save(ok({ success: true }), ok({ success: true, enabledCoins: ['BTC', 'ETH'] }));
  assert.deepEqual(result, { saved: true, enabledCoins: ['BTC', 'ETH'] });
  assert.deepEqual(requests.map(r => r.url), ['/api/bot-internal/signal/update', '/api/trading-config/toggle-coin']);
  assert.deepEqual(requests[0].body, { userId: 'alice', coin: 'BTC', enabled: true });
  assert.deepEqual(requests[1].body, { coin: 'BTC', enabled: true });
  assert.ok(requests.every(r => r.auth === 'Bearer isolated-test'));
});

test('when the second request fails, the switch is not reported as saved', async () => {
  // This used to be logged and then reported as a success.
  for (const second of [failed(503), failed(500), failed(429), failed(400), new TypeError('Failed to fetch')]) {
    const { result } = await save(ok({ success: true }), second);
    assert.equal(result.saved, false);
    assert.equal(!result.saved && result.step, 'list');
    // Part of the change is on the server: what it holds is not known here.
    assert.equal(!result.saved && coinSwitchRefused(result), false);
  }
});

test('a first request the server turned down saves nothing and sends nothing more', async () => {
  for (const status of [400, 401, 403, 404]) {
    const { result, requests } = await save(failed(status));
    assert.deepEqual(result, { saved: false, step: 'choice', status });
    assert.equal(requests.length, 1);
    assert.equal(!result.saved && coinSwitchRefused(result), true, String(status));
  }
});

test('a first request with no answer, a server failure, a timeout or a rate limit leaves the switch unknown', async () => {
  for (const first of [new TypeError('Failed to fetch'), failed(500), failed(503), failed(408), failed(429)]) {
    const { result, requests } = await save(first);
    assert.equal(result.saved, false);
    assert.equal(requests.length, 1);
    assert.equal(!result.saved && coinSwitchRefused(result), false);
  }
});

test('the member is told it failed only when it is known to have failed', () => {
  const refused = coinSwitchFailureText('BTC', { saved: false, step: 'choice', status: 403 });
  assert.match(refused, /Toggle failed for BTC/);
  assert.match(refused, /did not save it \(HTTP 403\)/);

  for (const failure of [
    { saved: false, step: 'list', status: 503 },
    { saved: false, step: 'list', status: 'network' },
    { saved: false, step: 'choice', status: 502 },
    { saved: false, step: 'choice', status: 'network' },
  ] as const) {
    const unsure = coinSwitchFailureText('BTC', failure);
    assert.match(unsure, /The change to BTC may not have been saved/);
    assert.match(unsure, /check the switch before trying again/i);
    assert.ok(!/did not save/.test(unsure), unsure);
  }
  assert.match(coinSwitchFailureText('BTC', { saved: false, step: 'list', status: 'network' }), /\(no answer\)/);
});

test('after a switch that may be half saved, the hook shows what the server has', () => {
  const hook = readFileSync(join(import.meta.dirname, '..', 'src', 'hooks', 'useBotSignals.ts'), 'utf8');
  const update = hook.slice(hook.indexOf('const updateSignal'), hook.indexOf('return {\n    loading,'));
  assert.ok(update.includes('await saveCoinSwitch('));
  const failure = update.slice(update.indexOf('NEVER fake success'));
  // The enabled coins are read again; if that fails too they are shown as not known.
  assert.ok(failure.includes('readEnabledCoins()') && failure.includes('setEnabledCoinsLoaded(false)'));
  assert.ok(failure.includes('alert(coinSwitchFailureText(coin, result))') && failure.includes('return false'));
  // No write to the coin list happens outside the helper, where a failure could be skipped again.
  assert.ok(!hook.includes("'/api/trading-config/toggle-coin'") && !hook.includes("'/api/bot-internal/signal/update'"));
});

test('a change the server lists as made was saved, whatever the second request was told', () => {
  // Switched on while the account was in the middle of a trade: the choice
  // was recorded by the first request, and the list read afterwards shows it.
  assert.equal(coinSwitchLanded('SOL', true, new Set(['BTC', 'SOL'])), true);
  assert.equal(coinSwitchLanded('SOL', false, new Set(['BTC'])), true);
  // The list still shows the old state: not saved.
  assert.equal(coinSwitchLanded('SOL', true, new Set(['BTC'])), false);
  assert.equal(coinSwitchLanded('SOL', false, new Set(['BTC', 'SOL'])), false);
  // The list could not be read: nothing is known, and nothing is claimed.
  assert.equal(coinSwitchLanded('SOL', true, null), false);
});
