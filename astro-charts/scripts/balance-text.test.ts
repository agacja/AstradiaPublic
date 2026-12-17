import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { balanceText, balanceUsd, balancesAnswer } from '../src/utils/balance-text.ts';

const src = join(import.meta.dirname, '..', 'src');

test('a balance that was not read is shown as a dash, never as zero', () => {
  // The placeholder the page holds before any read is 0.
  assert.equal(balanceText(false, 0), '—');
  assert.equal(balanceText(false, 1234.5), '—');
  assert.ok(!balanceText(false, 0).includes('0'));
});

test('a balance that was read is shown as it is, a real zero included', () => {
  assert.equal(balanceText(true, 0), '$0.00');
  assert.equal(balanceText(true, 1234.5), '$1234.50');
  assert.equal(balanceText(true, 0.129), '$0.13');
  // A figure that is not a number is not a balance.
  assert.equal(balanceText(true, NaN), '—');
});

test('an answer carries balances only when both figures are in it', () => {
  assert.deepEqual(balancesAnswer(true, { success: true, perpBalance: 500.25, spotBalance: 0, tradingWalletAddress: '0xabc' }),
    { perpBalance: 500.25, spotBalance: 0 });
  // What used to become $0.00: a failure, or a body without the figures.
  assert.equal(balancesAnswer(false, { success: false, error: 'Service unavailable' }), null);
  assert.equal(balancesAnswer(false, { perpBalance: 500, spotBalance: 10 }), null, 'a failed request is not an answer, whatever its body');
  assert.equal(balancesAnswer(true, { success: true }), null);
  assert.equal(balancesAnswer(true, { perpBalance: 500 }), null);
  assert.equal(balancesAnswer(true, { perpBalance: '500', spotBalance: '10' }), null);
  assert.equal(balancesAnswer(true, { perpBalance: NaN, spotBalance: 10 }), null);
  for (const notAnAnswer of [null, undefined, 'ok', 42]) assert.equal(balancesAnswer(true, notAnAnswer), null);
});

test('every balance on the trading screens is drawn through that check, and MAX waits for it', () => {
  const hook = readFileSync(join(src, 'hooks', 'useTradingConfig.ts'), 'utf8');
  assert.ok(hook.includes('balancesLoaded,'), 'the hook must say whether the balances were read');
  assert.ok(!/Balance \|\| 0/.test(hook), 'a missing figure must not be read as zero');

  // The bot page's wallet and transfer sheet are drawn in bot/; the trade desk draws its own.
  const read = (file: string) => readFileSync(join(src, 'components', file), 'utf8');
  for (const file of ['AstroClanker.tsx', 'bot/BotWallet.tsx', 'bot/TransferSheet.tsx', 'PrivyManualTrading.tsx']) {
    const page = read(file);
    assert.ok(!/balances\.(perp|spot)Balance[^)\n]*\)?\.toFixed/.test(page), `${file} draws a balance without asking whether it was read`);
    assert.ok(!/balancesLoaded \? usd\(/.test(page), `${file} formats a balance outside the check`);
  }
  for (const file of ['bot/BotWallet.tsx', 'bot/TransferSheet.tsx', 'PrivyManualTrading.tsx']) {
    assert.ok(read(file).includes('balanceUsd(balancesLoaded,'), file);
  }
  const clanker = read('AstroClanker.tsx');
  assert.equal(clanker.split('balancesLoaded={balancesLoaded}').length - 1, 2, 'the bot page hands the read state to its wallet and its transfer sheet');

  const sheet = read('bot/TransferSheet.tsx');
  assert.ok(sheet.includes('setTransferAmount(maxTransferAmount(max))'));
  assert.match(sheet, /onClick=\{fillMax\} disabled=\{!balancesLoaded\}/, 'MAX must be off until the balances are read');
  assert.ok(read('bot/BotWallet.tsx').includes('balancesLoaded && balances.perpBalance < 10'), 'the "funds are on Spot" warning must not fire on placeholders');
});

test('the grouped form the redesigned screens use makes the same check', () => {
  assert.equal(balanceUsd(false, 0), '—');
  assert.equal(balanceUsd(false, 500.25), '—');
  assert.equal(balanceUsd(true, NaN), '—');
  assert.equal(balanceUsd(true, 0), '$0.00');
  assert.equal(balanceUsd(true, 12480.2), '$12,480.20');
});
