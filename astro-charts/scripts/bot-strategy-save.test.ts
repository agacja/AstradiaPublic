import test from 'node:test';
import assert from 'node:assert/strict';
import { loadBotStrategy, saveBotStrategy } from '../src/utils/bot-strategy-api.js';

test('selection is persisted by POST, read back, and retained on a fresh load', async () => {
  const original = globalThis.fetch;
  let stored = 'revised';
  const requests: string[] = [];
  globalThis.fetch = async (_url, options) => {
    assert.equal(options?.cache, 'no-store');
    assert.equal(new Headers(options?.headers).get('Authorization'), 'Bearer isolated-test');
    requests.push(options?.method ?? 'GET');
    if (options?.method === 'POST') stored = JSON.parse(String(options.body)).mode;
    return Response.json({ success: true, mode: stored });
  };
  try {
    assert.equal(await loadBotStrategy('isolated-test'), 'revised');
    assert.equal(await saveBotStrategy('isolated-test', 'website-backtest-v1'), 'website-backtest-v1');
    assert.equal(await loadBotStrategy('isolated-test'), 'website-backtest-v1');
    assert.deepEqual(requests, ['GET', 'POST', 'GET', 'GET']);
  } finally { globalThis.fetch = original; }
});

test('a successful POST response alone cannot falsely confirm persistence', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async (_url, options) => Response.json({
    success: true, mode: options?.method === 'POST' ? 'website-backtest-v1' : 'revised',
  });
  try {
    await assert.rejects(saveBotStrategy('isolated-test', 'website-backtest-v1'), /not confirmed/);
  } finally { globalThis.fetch = original; }
});

test('save failures surface the server error instead of claiming the mode is active', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async () => Response.json({ success: false, error: 'Strategy settings were not saved' }, { status: 503 });
  try {
    await assert.rejects(saveBotStrategy('isolated-test', 'website-backtest-v1'), /were not saved/);
  } finally { globalThis.fetch = original; }
});

test('unknown saved modes are rejected instead of defaulting the selector to revised', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async () => Response.json({ success: true, mode: 'unknown' });
  try {
    await assert.rejects(loadBotStrategy('isolated-test'), /Could not verify/);
  } finally { globalThis.fetch = original; }
});
