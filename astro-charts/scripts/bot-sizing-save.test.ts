import test from 'node:test';
import assert from 'node:assert/strict';
import { loadBotSizing, saveBotSizing, type BotSizing } from '../src/utils/bot-sizing-api.js';

test('fixed allocation and budget are confirmed by readback and survive a fresh load', async () => {
  const original = globalThis.fetch;
  let sizing: BotSizing = { budget: 1 };
  globalThis.fetch = async (_url, options) => {
    assert.equal(options?.cache, 'no-store');
    assert.equal(new Headers(options?.headers).get('Authorization'), 'Bearer isolated-test');
    if (options?.method === 'POST') {
      const change = JSON.parse(String(options.body));
      if ('budget' in change) sizing.budget = change.budget;
      else if (change.scale == null) delete sizing.perCoin?.[change.coin];
      else sizing = { ...sizing, perCoin: { ...sizing.perCoin, [change.coin]: change.scale } };
    }
    return Response.json({ success: true, sizing });
  };
  try {
    assert.equal((await saveBotSizing('isolated-test', { coin: 'BTC', scale: .5 })).perCoin?.BTC, .5);
    assert.equal((await saveBotSizing('isolated-test', { budget: .75 })).budget, .75);
    assert.deepEqual(await loadBotSizing('isolated-test'), { budget: .75, perCoin: { BTC: .5 } });
    assert.equal((await saveBotSizing('isolated-test', { coin: 'BTC', scale: null })).perCoin?.BTC, undefined);
  } finally { globalThis.fetch = original; }
});

test('POST success does not confirm an allocation that was never persisted', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async (_url, options) => Response.json({ success: true, sizing: { perCoin: { BTC: options?.method === 'POST' ? .5 : .25 } } });
  try {
    await assert.rejects(saveBotSizing('isolated-test', { coin: 'BTC', scale: .5 }), /not confirmed/);
  } finally { globalThis.fetch = original; }
});

test('POST success does not confirm a budget that was never persisted', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async (_url, options) => Response.json({ success: true, sizing: { budget: options?.method === 'POST' ? .5 : 1 } });
  try {
    await assert.rejects(saveBotSizing('isolated-test', { budget: .5 }), /not confirmed/);
  } finally { globalThis.fetch = original; }
});

for (const status of [401, 503]) {
  test(`HTTP ${status} cannot appear as saved`, async () => {
    const original = globalThis.fetch;
    globalThis.fetch = async () => Response.json({ success: false, error: 'Not saved' }, { status });
    try {
      await assert.rejects(saveBotSizing('isolated-test', { coin: 'BTC', scale: .5 }), /Not saved/);
    } finally { globalThis.fetch = original; }
  });
}
