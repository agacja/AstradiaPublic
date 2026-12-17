import test from 'node:test';
import assert from 'node:assert/strict';
import { planReview } from '../src/components/payment/plan-review.js';

const review = (path: string) => planReview(new URL(path, 'https://astradia.xyz'));

test('either tier can come from either welcome page', () => {
  for (const tier of ['pro', 'markets']) {
    assert.deepEqual(review(`/upgrade?tier=${tier}&from=life`), { tier, backToPlans: '/#pricing' });
    assert.deepEqual(review(`/upgrade?from=markets&tier=${tier}`), { tier, backToPlans: '/markets#pricing' });
  }
});

test('plan review ignores unrelated pages and invalid plans and only returns local links', () => {
  for (const path of ['/upgrade', '/upgrade?tier=free', '/upgrade?tier=unknown', '/signals?tier=pro', '/personal?tier=markets']) {
    assert.equal(review(path), null);
  }
  assert.equal(review('/upgrade?tier=pro&from=//example.org')?.backToPlans, '/#pricing');
});
