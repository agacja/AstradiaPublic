import { test, mock } from 'node:test';
import assert from 'node:assert/strict';
import { setImmediate } from 'node:timers/promises';
import { retryingRead } from '../src/utils/retry-read.ts';

// Lets a read that has been started finish and decide what happens next.
const settle = () => setImmediate();

test('a read that fails is tried again after 3s, then 6s, then 12s, and stops once it works', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const answers = [false, false, false, true];
    let reads = 0;
    const reader = retryingRead(async () => answers[reads++]);
    assert.equal(await reader.run(), false);
    assert.equal(reads, 1);

    for (const [wait, expected] of [[3000, 2], [6000, 3], [12000, 4]] as const) {
      mock.timers.tick(wait - 1);
      await settle();
      assert.equal(reads, expected - 1, `read ${expected} must wait ${wait}ms`);
      mock.timers.tick(1);
      await settle();
      assert.equal(reads, expected);
    }

    // The fourth read worked: nothing is waiting any more.
    mock.timers.tick(10 * 60 * 1000);
    await settle();
    assert.equal(reads, 4);
    reader.stop();
  } finally { mock.timers.reset(); }
});

test('a server that stays down is asked at most every 30 seconds, not more and more rarely', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    let reads = 0;
    const reader = retryingRead(async () => { reads++; return false; });
    await reader.run();
    for (const wait of [3000, 6000, 12000, 24000]) { mock.timers.tick(wait); await settle(); }
    assert.equal(reads, 5);
    for (let i = 0; i < 4; i++) { mock.timers.tick(30000); await settle(); }
    assert.equal(reads, 9);
    reader.stop();
  } finally { mock.timers.reset(); }
});

test('a read that throws counts as failed and is tried again', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    let reads = 0;
    const reader = retryingRead(async () => { if (++reads === 1) throw new Error('offline'); return true; });
    assert.equal(await reader.run(), false);
    mock.timers.tick(3000);
    await settle();
    assert.equal(reads, 2);
    reader.stop();
  } finally { mock.timers.reset(); }
});

test('asking again by hand replaces the retry that was waiting, and success starts the count again', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const answers = [false, false, true, false];
    let reads = 0;
    const reader = retryingRead(async () => answers[reads++] ?? true);
    await reader.run();                       // fails: a retry waits 3s
    assert.equal(await reader.run(), false);  // by hand: fails again, the next waits 6s
    assert.equal(reads, 2);
    mock.timers.tick(3000);
    await settle();
    assert.equal(reads, 2, 'the first waiting retry was replaced, not added to');
    mock.timers.tick(3000);
    await settle();
    assert.equal(reads, 3);                   // works: the count starts again

    assert.equal(await reader.run(), false);  // a later failure waits 3s again, not 12s
    mock.timers.tick(3000);
    await settle();
    assert.equal(reads, 5);
    reader.stop();
  } finally { mock.timers.reset(); }
});

test('once stopped, nothing that was waiting runs and a read in flight schedules nothing', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    let reads = 0;
    let finish!: (ok: boolean) => void;
    const reader = retryingRead(() => { reads++; return new Promise<boolean>(resolve => { finish = resolve; }); });
    const inFlight = reader.run();
    reader.stop();
    finish(false);
    await inFlight;
    mock.timers.tick(60 * 1000);
    await settle();
    assert.equal(reads, 1);

    const second = retryingRead(async () => { reads++; return false; });
    await second.run();
    second.stop();
    mock.timers.tick(60 * 1000);
    await settle();
    assert.equal(reads, 2);
  } finally { mock.timers.reset(); }
});
