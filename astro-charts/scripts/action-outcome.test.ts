import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { actionOutcome, refusalReason, CLOSE_UNSURE, TRANSFER_UNSURE } from '../src/utils/action-outcome.ts';

const src = join(import.meta.dirname, '..', 'src');

test('an answer that says the action was done is "done"', () => {
  assert.equal(actionOutcome(200, { success: true, perpBalance: 10, spotBalance: 5 }), 'done');
  assert.equal(actionOutcome(201, { success: true }), 'done');
});

test('a lost answer, a server failure, a timeout or a rate limit is never reported as a failure', () => {
  // The server may have closed the position or moved the funds all the same.
  assert.equal(actionOutcome('network', null), 'unsure');
  for (const status of [500, 502, 503, 504, 408, 429]) {
    assert.equal(actionOutcome(status, { success: false, error: 'Service unavailable' }), 'unsure', String(status));
    assert.equal(actionOutcome(status, null), 'unsure', String(status));
  }
  // An answer that says "done" with a failure status is not believed either way.
  assert.equal(actionOutcome(503, { success: true }), 'unsure');
});

test('only the server saying no is a failure', () => {
  for (const status of [400, 401, 402, 403, 404]) {
    assert.equal(actionOutcome(status, { success: false, error: 'Invalid request' }), 'refused', String(status));
  }
  // A 200 that says it was not done is the server saying no.
  assert.equal(actionOutcome(200, { success: false, error: 'Insufficient balance' }), 'refused');
});

test('an accepted request whose answer cannot be read is not the server saying no', () => {
  for (const unreadable of [null, undefined, 'OK', {}, { success: 'yes' }]) {
    assert.equal(actionOutcome(200, unreadable), 'unsure', JSON.stringify(unreadable));
  }
});

test('the member is told it may have gone through and what to check', () => {
  assert.match(CLOSE_UNSURE('BTC'), /BTC may have gone through/);
  assert.match(CLOSE_UNSURE('BTC'), /check your positions before trying again/i);
  assert.match(TRANSFER_UNSURE, /may have gone through/);
  assert.match(TRANSFER_UNSURE, /check your balances before trying again/i);
  for (const said of [CLOSE_UNSURE('BTC'), TRANSFER_UNSURE]) assert.ok(!/fail/i.test(said), said);
});

test('a refusal shows the reason the server gave, when it gave one', () => {
  assert.equal(refusalReason({ success: false, error: 'Insufficient balance' }), 'Insufficient balance');
  for (const none of [null, undefined, {}, { error: '' }, { error: 42 }, 'nope']) assert.equal(refusalReason(none), null);
});

test('closing a position and transferring both report through that outcome', () => {
  const clanker = readFileSync(join(src, 'components', 'AstroClanker.tsx'), 'utf8');
  // The close handler runs from its request to the next section of the page.
  const closeAt = clanker.indexOf("fetch('/api/trading-config/close-position'");
  const closeEnd = clanker.indexOf('// ── Clearing the daily-loss pause ──');
  assert.ok(closeAt > -1 && closeEnd > closeAt, 'the close handler is where the test looks');
  const close = clanker.slice(closeAt, closeEnd);
  assert.ok(close.includes('actionOutcome(answered, d)') && close.includes('CLOSE_UNSURE(pos.coin)'));
  assert.ok(!clanker.includes('Close failed — try directly'), 'a lost answer must not be reported as a failed close');

  // The transfer's own sentence, not the error left over from an earlier action.
  // The bot page's transfer lives in bot/TransferSheet.tsx.
  const sheet = readFileSync(join(src, 'components', 'bot', 'TransferSheet.tsx'), 'utf8');
  const transferAt = sheet.indexOf('const handleTransfer');
  const transferEnd = sheet.indexOf('const fillMax');
  assert.ok(transferAt > -1 && transferEnd > transferAt, 'the transfer handler is where the test looks');
  const transfer = sheet.slice(transferAt, transferEnd);
  assert.ok(transfer.includes('setTransferError(result.message)'));
  assert.ok(!/setTransferError\(error\b/.test(transfer), 'the transfer error must not be read from stale state');

  const hook = readFileSync(join(src, 'hooks', 'useTradingConfig.ts'), 'utf8');
  const move = hook.slice(hook.indexOf('const transfer = useCallback'), hook.indexOf('// Set master wallet address'));
  assert.ok(move.includes('actionOutcome(status, answer)') && move.includes('TRANSFER_UNSURE'));
});

test('a busy account or an order that was not placed is a refusal, never "may have gone through"', () => {
  const busy = { success: false, code: 'ACCOUNT_BUSY', error: 'Your account is in the middle of a trade. Try again in a few seconds.' };
  assert.equal(actionOutcome(409, busy), 'refused');
  assert.equal(refusalReason(busy), busy.error);
  assert.equal(actionOutcome(422, { success: false, code: 'ORDER_NOT_PLACED', error: 'The order was not placed.' }), 'refused');
  // A 409 that does not say so stays unsure.
  assert.equal(actionOutcome(409, { success: false, error: 'conflict' }), 'unsure');
});
