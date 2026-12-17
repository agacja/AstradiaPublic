import { test } from 'node:test';
import assert from 'node:assert/strict';
import { maxTransferAmount, perpsTransferable } from '../src/utils/transfer-amount.ts';

test('MAX is rounded down to cents, where rounding to the nearest cent went over the balance', () => {
  for (const [balance, max] of [
    [10.999, '10.99'], [0.999, '0.99'], [1.006, '1.00'], [99.996, '99.99'], [1234.5678, '1234.56'],
    [0.019999, '0.01'], [0.009, '0.00'], [123456.789, '123456.78'],
  ] as const) {
    assert.equal(maxTransferAmount(balance), max, String(balance));
    // What the old code put in the box for the same balance was more than is there.
    assert.ok(parseFloat(balance.toFixed(2)) > balance, `${balance} used to round up`);
  }
});

test('a balance already in whole cents is offered in full', () => {
  for (const [balance, max] of [
    [0.29, '0.29'], [0.57, '0.57'], [1.1, '1.10'], [1.15, '1.15'], [19.99, '19.99'], [100, '100.00'], [0.01, '0.01'], [4.35, '4.35'],
  ] as const) {
    assert.equal(maxTransferAmount(balance), max, String(balance));
  }
});

test('MAX never exceeds the balance, whatever the balance', () => {
  let seed = 42;
  const random = () => { seed = (seed * 1664525 + 1013904223) % 4294967296; return seed / 4294967296; };
  for (let i = 0; i < 20000; i++) {
    const balance = random() * 10 ** Math.floor(random() * 7);
    const max = parseFloat(maxTransferAmount(balance));
    assert.ok(max <= balance, `${max} > ${balance}`);
    assert.ok(balance - max < 0.01 + 1e-9, `${balance} lost more than a cent: ${max}`);
  }
});

test('nothing, a negative balance or a balance that is not a number offers 0.00', () => {
  for (const none of [0, -5, NaN, Infinity, -Infinity]) assert.equal(maxTransferAmount(none), '0.00', String(none));
});

test('To Spot offers what is free on Perps, not the account value that includes margin in use', () => {
  // $500 account value, $320 of it held as margin by open positions.
  assert.equal(perpsTransferable(500, 180), 180);
  assert.equal(maxTransferAmount(perpsTransferable(500, 180.129)), '180.12');
  // Never more than the balance shown, never below zero.
  assert.equal(perpsTransferable(100, 250), 100);
  assert.equal(perpsTransferable(100, -3), 0);
  // The free amount is not known yet: the balance is all there is to go on.
  for (const unknown of [undefined, null, NaN]) assert.equal(perpsTransferable(100, unknown), 100);
});
