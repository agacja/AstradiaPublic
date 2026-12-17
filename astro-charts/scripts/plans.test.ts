import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { discounted, offerOf, opens, PLAN_HAS, PLAN_PRICE, planPrice, renewsItself, subscriptionInfo, type Plan } from '../src/utils/plans.js';
import { planFor } from '../src/utils/feature-access.js';
import { ALL_ITEMS } from '../src/redesign/shell/nav.js';
import type { User } from '../src/utils/api.js';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const now = new Date('2026-12-10T12:00:00Z');
const inDays = (days: number) => new Date(now.getTime() + days * 86_400_000).toISOString();
const member = (subscription: Partial<User['subscription']>) =>
  subscriptionInfo({ subscription: { status: 'active', provider: 'nowpayments', expiresAt: inDays(20), ...subscription } }, now);

test('a membership from before there were two plans has everything', () => {
  for (const before of [member({}), member({ plan: undefined }), member({ expiresAt: null })]) {
    assert.equal(before.plan, 'markets');
    assert.ok(before.isActive && opens(before.plan, 'markets') && opens(before.plan, 'pro'));
  }
});

test('Markets is all of Pro, Pro is none of Markets, and no membership is neither', () => {
  const table: Array<[Plan | null, boolean, boolean]> = [[null, false, false], ['pro', true, false], ['markets', true, true]];
  for (const [has, pro, markets] of table) {
    assert.equal(opens(has, 'pro'), pro, `${has}`);
    assert.equal(opens(has, 'markets'), markets, `${has}`);
  }
});

test('what a member has ends when their plan does, which can be sooner than the membership', () => {
  const both = member({ plan: 'markets', marketsUntil: inDays(2), expiresAt: inDays(20) });
  assert.equal(both.daysRemaining, 2);
  assert.ok(both.isExpiringSoon);
  assert.equal(both.expiresAt?.toISOString(), inDays(20));
  assert.equal(both.endsAt?.toISOString(), inDays(2));
  // Once it has ended the server says Pro, and the old date says nothing.
  const pro = member({ plan: 'pro', marketsUntil: inDays(-1), expiresAt: inDays(18) });
  assert.equal(pro.plan, 'pro');
  assert.equal(pro.daysRemaining, 18);
  assert.ok(!pro.isExpiringSoon);
  const lifelong = member({ plan: 'markets', expiresAt: null });
  assert.deepEqual([lifelong.daysRemaining, lifelong.endsAt, lifelong.isExpiringSoon], [null, null, false]);
});

test('a membership that has ended, or never was, opens nothing', () => {
  for (const none of [
    member({ expiresAt: inDays(-1) }),
    member({ status: 'cancelled' }),
    member({ status: 'expired', expiresAt: null }),
    member({ status: 'none', provider: null, expiresAt: null, plan: null }),
    subscriptionInfo(null, now),
  ]) {
    assert.equal(none.plan, null);
    assert.ok(!none.isActive && !none.isExpiringSoon && !opens(none.plan, 'pro'));
  }
  assert.ok(member({ expiresAt: inDays(-1) }).isExpired);
  assert.ok(member({ status: 'expired', expiresAt: null }).isExpired);
  assert.ok(!member({ status: 'none', provider: null, expiresAt: null }).isExpired);
});

test('every screen is free, part of Pro or part of Markets, and the menu says which', () => {
  const of = (tab: string) => planFor(tab);
  for (const tab of ['today', 'personal', 'kabbalah', 'chinese', 'native', 'astromap', 'tarot', 'birthcards', 'dashboard', 'compare', 'with', 'found', 'market', 'backtest']) assert.equal(of(tab), null, tab);
  for (const tab of ['medical', 'mycalendar', 'wellbeing', 'astromap-live', 'oracle', 'upgrade']) assert.equal(of(tab), 'pro', tab);
  for (const tab of ['signals', 'crypto', 'commodities', 'comparison', 'custom', 'trump', 'clanker', 'manual-trade', 'anything-new']) assert.equal(of(tab), 'markets', tab);
  assert.equal(ALL_ITEMS.filter((item) => planFor(item.id) === 'pro').length, 5);
  assert.equal(ALL_ITEMS.filter((item) => planFor(item.id) === 'markets').length, 8);
});

test('the prices shown are the ones the server charges', () => {
  const server = read('server-rust/src/platform/billing.rs');
  const cents = (name: string) => Number(server.match(new RegExp(`Self::${name} => ([\\d_]+),`))?.[1]?.replace('_', ''));
  assert.equal(cents('Pro'), Math.round(PLAN_PRICE.pro * 100));
  assert.equal(cents('Markets'), Math.round(PLAN_PRICE.markets * 100));
  assert.deepEqual([planPrice('pro'), planPrice('markets')], ['$11.99', '$19.99']);
  // With a promo code, rounded as the server rounds it.
  for (const percent of [0, 1, 5, 10, 15, 20, 33, 50, 100]) {
    for (const plan of ['pro', 'markets'] as const) {
      assert.equal(discounted(plan, percent), (Math.round(PLAN_PRICE[plan] * (1 - percent / 100) * 100) / 100).toFixed(2));
    }
  }
  assert.equal(discounted('markets', 20), '15.99');
  assert.equal(discounted('pro', 20), '9.59');
  // No page writes a price of its own.
  for (const page of ['src/components/payment/PaywallPage.tsx', 'src/components/payment/PaymentModal.tsx', 'src/components/landing/LandingPage.tsx', 'src/components/landing/doors.tsx']) {
    assert.doesNotMatch(read(page), /\b(19|15|11|7)\.99\b/, page);
  }
});

test('a member is offered what they can have, and told what they have', () => {
  const offer = (plan: Plan, subscription: Partial<User['subscription']>) => offerOf(plan, member(subscription), () => '30 December');
  // Without a membership both can be chosen.
  for (const plan of ['pro', 'markets'] as const) assert.deepEqual(offer(plan, { status: 'none', plan: null, expiresAt: null }), { action: `Choose ${plan === 'pro' ? 'Pro' : 'Markets'}`, note: null });
  // With Pro, Markets can be had at any time.
  assert.deepEqual(offer('pro', { plan: 'pro' }), { action: null, note: 'Your plan. Paid through 30 December.' });
  assert.equal(offer('markets', { plan: 'pro' }).action, 'Change to Markets');
  assert.equal(offer('markets', { plan: 'pro', provider: 'stripe' }).action, 'Change to Markets');
  assert.equal(offer('pro', { plan: 'pro', expiresAt: inDays(2) }).action, 'Renew');
  // What renews by itself is not paid for again here, and an App Store membership is changed there.
  assert.equal(offer('pro', { plan: 'pro', provider: 'stripe', expiresAt: inDays(2) }).action, null);
  assert.equal(offer('markets', { plan: 'pro', provider: 'apple' }).action, null);
  assert.match(offer('markets', { plan: 'pro', provider: 'apple' }).note ?? '', /App Store/);
  // With Markets, Pro is part of it, and can follow on it in the last days.
  assert.deepEqual(offer('pro', { plan: 'markets' }), { action: null, note: 'Included in your plan.' });
  assert.equal(offer('pro', { plan: 'markets', expiresAt: inDays(2) }).action, 'Choose Pro');
  assert.equal(offer('markets', { plan: 'markets', expiresAt: inDays(2) }).action, 'Renew');
  for (const provider of ['stripe', 'apple'] as const) {
    assert.ok(renewsItself(member({ provider })));
    assert.equal(offer('pro', { plan: 'markets', provider, expiresAt: inDays(2) }).action, null);
  }
  assert.ok(!renewsItself(member({})));
});

test('what each plan has is written once, and every list says what the owner decided', () => {
  const has = (plan: keyof typeof PLAN_HAS) => PLAN_HAS[plan].join('\n');
  assert.match(has('free'), /daily reading/);
  assert.match(has('free'), /Three Cards, Four Elements and two Moon spreads/);
  assert.doesNotMatch(has('free'), /medical astrology|oracle|in-depth transit/i);
  assert.match(has('pro'), /Medical astrology and the Oracle/);
  assert.match(has('pro'), /All 12 tarot spreads/);
  assert.match(has('pro'), /in-depth transit interpretations/);
  assert.doesNotMatch(has('free'), /calendar|bot|trading/i);
  assert.match(has('pro'), /Personal calendar/);
  assert.match(has('markets'), /Add a custom asset for a reading/);
  // Short: each is one line on a page.
  for (const line of [...PLAN_HAS.free, ...PLAN_HAS.pro, ...PLAN_HAS.markets]) assert.ok(line.length <= 64, line);
  for (const page of ['src/components/payment/PaywallPage.tsx', 'src/components/landing/LandingPage.tsx']) assert.match(read(page), /PLAN_HAS/, page);
});

test('the words of the two plans keep the house style', () => {
  const texts = [read('src/components/payment/PaywallPage.tsx'), read('src/utils/plans.ts')];
  for (const text of texts) {
    for (const [, words] of text.matchAll(/'([^'\n]*[a-z] [^'\n]*)'/g)) assert.doesNotMatch(words, /[–—!;]/, words);
  }
});
