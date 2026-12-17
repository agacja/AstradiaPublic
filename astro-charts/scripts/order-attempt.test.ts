import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { answerCode, answeredUnseen, nextAttempt, orderIntent, outcomeUnknown, refusalOf, type OrderAttempt, type OrderBody } from '../src/utils/order-attempt.ts';

const body = (size: number): OrderBody => ({ coin: 'BTC', isBuy: true, size, leverage: 3, reduceOnly: false });
let made = 0;
const newKey = () => `key-${++made}`;

// The server's answer to an order it did not place because new positions are
// being held back, as the page receives it.
const HELD = { success: false, code: 'NEW_POSITIONS_HELD', error: 'The order was not placed. Astradia is holding new positions back for now. You can still close open positions.' };

/**
 * The manual-trading page's memory of an order whose outcome is unknown, kept
 * the way the page keeps it: every press sends `nextAttempt`, a success
 * forgets, and anything else does what `refusalOf` says.
 */
function page() {
  let unknown: OrderAttempt | null = null;
  return {
    /** One press of the order button, and the server's answer to it. */
    press(intent: string, size: number, answer: 'placed' | { status: number | 'network'; body?: unknown }): OrderAttempt {
      const attempt = nextAttempt(unknown, intent, body(size), newKey);
      if (answer === 'placed') {
        unknown = null;
        return attempt;
      }
      const refusal = refusalOf(attempt === unknown, answer.status, answerCode(answer.body));
      if (refusal === 'unknown') unknown = attempt;
      else if (refusal === 'refused') unknown = null;
      return attempt;
    },
    remembered: () => unknown,
  };
}

test('repeating an order whose outcome is unknown sends the first attempt again, exactly', () => {
  const intent = orderIntent('BTC', true, '500', 3, false);
  const first = nextAttempt(null, intent, body(0.005), newKey);
  // The price moved, so the size worked out now differs. The retry must not use it.
  const retry = nextAttempt(first, orderIntent('BTC', true, ' 500 ', 3, false), body(0.0051), newKey);
  assert.equal(retry.key, first.key);
  assert.deepEqual(retry.body, first.body);
});

test('a different order, or an order after a settled one, gets a new key', () => {
  const first = nextAttempt(null, orderIntent('BTC', true, '500', 3, false), body(0.005), newKey);
  for (const other of [
    orderIntent('ETH', true, '500', 3, false),
    orderIntent('BTC', false, '500', 3, false),
    orderIntent('BTC', true, '600', 3, false),
    orderIntent('BTC', true, '500', 5, false),
    orderIntent('BTC', true, '500', 3, true),
  ]) {
    assert.notEqual(nextAttempt(first, other, body(0.005), newKey).key, first.key, other);
  }
  // Settled: the caller forgets the attempt, and the same order is a new one.
  assert.notEqual(nextAttempt(null, first.intent, body(0.005), newKey).key, first.key);
});

test('only a success or a refusal before sending settles whether an order was placed', () => {
  for (const unknown of ['network', 500, 502, 503, 504, 408, 409, 429] as const) {
    assert.equal(outcomeUnknown(unknown), true, String(unknown));
  }
  for (const settled of [200, 400, 401, 402, 403, 404]) {
    assert.equal(outcomeUnknown(settled), false, String(settled));
  }
});

test('an answer that says nothing was done settles the order, whatever its status', () => {
  // The account was busy: the request never got as far as an order.
  assert.equal(outcomeUnknown(409, answerCode({ success: false, code: 'ACCOUNT_BUSY', error: 'busy' })), false);
  // The order was stopped before sending or refused by the exchange.
  assert.equal(outcomeUnknown(422, answerCode({ success: false, code: 'ORDER_NOT_PLACED' })), false);
  assert.equal(outcomeUnknown(503, 'ORDER_NOT_PLACED'), false);
  // Any other 409, and a 409 without a code, stay unknown.
  assert.equal(outcomeUnknown(409, answerCode({ success: false, error: 'conflict' })), true);
  assert.equal(outcomeUnknown(409, answerCode({ code: 'SOMETHING_ELSE' })), true);
  assert.equal(outcomeUnknown(409, answerCode(null)), true);
  assert.equal(outcomeUnknown(409, answerCode({ code: 7 })), true);
  // A code never turns a lost answer into a known one.
  assert.equal(outcomeUnknown('network'), true);
});

test('a repeat that is turned away unseen never makes the page forget the first attempt', () => {
  // The first send is still running and holds the account: the repeat is told
  // the account is busy. That is no word on the first send.
  assert.equal(answeredUnseen(409, 'ACCOUNT_BUSY'), true);
  // Turned away for the session or the membership before any order was looked up.
  for (const status of [401, 402, 403]) assert.equal(answeredUnseen(status), true, String(status));
  // Answers that come from the order's own record do speak for it.
  assert.equal(answeredUnseen(422, 'ORDER_NOT_PLACED'), false);
  assert.equal(answeredUnseen(400), false);
  assert.equal(answeredUnseen(404), false);
  assert.equal(answeredUnseen(200), false);

  // What the page does with it: the unknown attempt is the one sent again, and
  // it is still the one remembered afterwards.
  const first = nextAttempt(null, orderIntent('BTC', true, '500', 3, false), body(0.005), newKey);
  const again = nextAttempt(first, orderIntent('BTC', true, '500', 3, false), body(0.0051), newKey);
  assert.equal(again, first);
  const settled = !outcomeUnknown(409, 'ACCOUNT_BUSY') && !(again === first && answeredUnseen(409, 'ACCOUNT_BUSY'));
  assert.equal(settled, false);
  // A first press that is turned away has nothing earlier to protect.
  const fresh = nextAttempt(null, orderIntent('ETH', true, '100', 2, false), body(0.03), newKey);
  assert.equal(!outcomeUnknown(409, 'ACCOUNT_BUSY') && !(fresh === null && answeredUnseen(409, 'ACCOUNT_BUSY')), true);
});

test('what the page does with an answer that is not a success is decided in one place', () => {
  for (const [repeat, status, code, expected] of [
    // Lost, failed, late or "too many requests": the order may be there.
    [false, 'network', undefined, 'unknown'],
    [true, 'network', undefined, 'unknown'],
    [false, 503, undefined, 'unknown'],
    [true, 409, undefined, 'unknown'],
    [true, 429, undefined, 'unknown'],
    // Turned away without a look at the order: only a repeat has an earlier
    // send to protect.
    [true, 409, 'ACCOUNT_BUSY', 'unseen'],
    [false, 409, 'ACCOUNT_BUSY', 'refused'],
    [true, 401, undefined, 'unseen'],
    [true, 402, 'SUBSCRIPTION_REQUIRED', 'unseen'],
    [true, 403, undefined, 'unseen'],
    [false, 403, undefined, 'refused'],
    // Answers that come from the order's own record.
    [true, 422, 'ORDER_NOT_PLACED', 'refused'],
    [false, 422, 'ORDER_NOT_PLACED', 'refused'],
    [true, 422, 'NEW_POSITIONS_HELD', 'refused'],
    [false, 422, 'NEW_POSITIONS_HELD', 'refused'],
    [true, 400, undefined, 'refused'],
    [true, 404, undefined, 'refused'],
  ] as const) {
    assert.equal(refusalOf(repeat, status, code), expected, `${repeat} ${status} ${code}`);
  }
});

test('an order held back by the service reads as not placed, in a sentence of its own', () => {
  const code = answerCode(HELD);
  assert.equal(code, 'NEW_POSITIONS_HELD');
  // Nothing was placed, whatever status carries the code.
  for (const status of [422, 409, 408, 429, 500, 503] as const) {
    assert.equal(outcomeUnknown(status, code), false, String(status));
  }
  // A page loaded before the code existed goes by the status alone, and reads the same.
  assert.equal(outcomeUnknown(422), false);
  assert.equal(answeredUnseen(422), false);
  // The server looks the order up before it gives this answer, so it speaks for the order.
  assert.equal(answeredUnseen(422, code), false);
  // The code and the sentence are the ones the server sends.
  const server = readFileSync(new URL('../server-rust/src/platform/mod.rs', import.meta.url), 'utf8');
  assert.ok(server.includes(`"${HELD.error}"`), 'the sentence');
  assert.ok(server.includes(`body["code"] = "${HELD.code}".into()`), 'the code');
  // It still begins as every order that was not placed does, then says what
  // is held back and what still works. It gives no reason.
  assert.match(HELD.error, /^The order was not placed\. /);
  assert.match(HELD.error, /holding new positions back for now\./);
  assert.match(HELD.error, /You can still close open positions\.$/);
  assert.ok(!/because|due to|stop|emergency|kill|store|armed|operator|maintenance/i.test(HELD.error));
});

test('a first press that is held back is over: nothing is remembered and pressing again is a new order', () => {
  const desk = page();
  const intent = orderIntent('BTC', true, '500', 3, false);
  const first = desk.press(intent, 0.005, { status: 422, body: HELD });
  assert.equal(desk.remembered(), null);
  // Pressed again later, at another price: a new key, sized from the price now.
  const second = desk.press(intent, 0.0051, { status: 422, body: HELD });
  assert.notEqual(second.key, first.key);
  assert.equal(second.body.size, 0.0051);
  assert.equal(desk.remembered(), null);
});

test('a repeat of an order whose outcome is unknown stays unknown while new positions are held back', () => {
  const intent = orderIntent('BTC', true, '500', 3, false);
  const desk = page();
  // The first send's answer never arrived. It may have been placed.
  const first = desk.press(intent, 0.005, { status: 'network' });
  assert.equal(desk.remembered(), first);
  // Every repeat is that attempt again, key and body, and the server looks
  // the key up before it looks at what is held back. While the first send
  // still holds the account, the repeat is turned away unseen.
  assert.equal(desk.press(intent, 0.0051, { status: 409, body: { success: false, code: 'ACCOUNT_BUSY' } }), first);
  assert.equal(desk.remembered(), first);
  // Once the first send is on record as sent and unanswered, the repeat is
  // told "already submitted", hold or no hold.
  assert.equal(desk.press(intent, 0.0052, { status: 409, body: { success: false, error: 'Account already exists or conflicts with this identity' } }), first);
  assert.equal(desk.remembered(), first);
  // A server that fails says nothing either way.
  assert.equal(desk.press(intent, 0.0053, { status: 503, body: { success: false, error: 'Service unavailable' } }), first);
  assert.equal(desk.remembered(), first);
  // If it was placed, the repeat is answered with that order, and only then is it forgotten.
  assert.equal(desk.press(intent, 0.0054, 'placed'), first);
  assert.equal(desk.remembered(), null);
});

test('a repeat is told that new positions are held back only when no order stands under its key', () => {
  const intent = orderIntent('BTC', true, '500', 3, false);
  const desk = page();
  const first = desk.press(intent, 0.005, { status: 'network' });
  // The first send never became an order. The server finds nothing under the
  // key and answers the repeat itself: held back, not placed. Now it is known.
  const again = desk.press(intent, 0.0051, { status: 422, body: HELD });
  assert.equal(again, first, 'what was sent was the first attempt, exactly');
  assert.equal(desk.remembered(), null);
  // So the next press is a new order, with a new key and the size of its own moment.
  const next = desk.press(intent, 0.0052, 'placed');
  assert.notEqual(next.key, first.key);
  assert.equal(next.body.size, 0.0052);
});

test('the manual-trading page keeps an unknown order the way these tests assume', () => {
  const manual = readFileSync(new URL('../src/components/PrivyManualTrading.tsx', import.meta.url), 'utf8');
  assert.ok(manual.includes('const repeat = attempt === unknownOrder.current;'));
  assert.ok(manual.includes('const refusal = refusalOf(repeat, r.status, answerCode(d));'));
  // Remembered when the outcome is unknown: by the answer, or for want of one.
  assert.equal(manual.split('unknownOrder.current = attempt;').length - 1, 2);
  // Forgotten on a success, on a refusal, and when the member says they have checked.
  assert.equal(manual.split('unknownOrder.current = null;').length - 1, 3);
  // Between `unseen` and the next branch nothing touches what is remembered.
  const unseen = manual.slice(manual.indexOf("refusal === 'unseen'"), manual.indexOf('// Nothing was placed, and the server says why'));
  assert.ok(unseen.length > 0 && !unseen.includes('unknownOrder.current'));
  // What the member reads is the server's own sentence.
  assert.ok(manual.includes('setMsg({ ok: false, text: d.error || `Order failed (HTTP ${r.status})` })'));
});
