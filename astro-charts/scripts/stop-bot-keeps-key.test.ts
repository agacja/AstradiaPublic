import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..', 'src');
function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return sources(path);
    return /\.(ts|tsx)$/.test(name) ? [path] : [];
  });
}

test('stopping the bot switches it off and never deletes the saved trading key', () => {
  const hook = readFileSync(join(root, 'hooks', 'useTradingConfig.ts'), 'utf8');
  const stop = hook.slice(hook.indexOf('const disableBot'), hook.indexOf('const toggleCoin'));
  assert.ok(stop.includes("'/api/trading-config/disable'"), 'Stop Bot must call the disable endpoint');
  // Nothing in the app deletes a member's key: a key that is gone leaves open
  // positions that the app can no longer show or close.
  for (const file of sources(root)) {
    assert.ok(!readFileSync(file, 'utf8').includes('trading-config/clear-key'), `${file} deletes the trading key`);
  }
});
