import type { User } from './api';

/**
 * What a membership opens: Pro is everything about the person, Markets is all
 * of that and everything about the assets with it. The server decides
 * (server-rust, access.rs). A page only shows what it decided.
 */
export type Plan = 'pro' | 'markets';

export const PLAN_NAME: Readonly<Record<Plan, string>> = { pro: 'Pro', markets: 'Markets' };
/** What a month costs, in US dollars, as the server charges it (billing.rs). */
export const PLAN_PRICE: Readonly<Record<Plan, number>> = { pro: 11.99, markets: 19.99 };

export const PRO_HEADLINE = 'Your chart has twelve houses. Pro has one price.';
export const PRO_TERMS = 'No credits to buy. No extra charge per reading.';

export const planPrice = (plan: Plan) => `$${PLAN_PRICE[plan].toFixed(2)}`;
/** A plan's price with a promo code's discount taken off, as the server rounds it. */
export const discounted = (plan: Plan, percent: number) => (Math.round(PLAN_PRICE[plan] * (1 - percent / 100) * 100) / 100).toFixed(2);

/** What each plan has, in a line each: the same on every page that says it. */
export const PLAN_HAS: Readonly<Record<'free' | Plan, readonly string[]>> = {
  free: [
    'A daily reading with the reason behind it',
    'Birth chart, live planet positions and aspect names',
    'Kabbalah, Chinese astrology and Earth Astrology',
    'Birth cards, Three Cards, Four Elements and two Moon spreads',
    'Astro map: your lines and what they mean',
    'Friends, profiles and synastry',
    'Compare charts with anyone',
    'Daily chart challenge',
    'Market overview and backtests',
  ],
  pro: [
    'Personal calendar and in-depth transit interpretations',
    'All 12 tarot spreads, including Celtic Cross and Year Ahead',
    'Medical astrology and the Oracle for love, work and wealth',
    'Full synastry: houses, composite chart, next six months',
    'Astro map: advanced aspects, readings wherever you drop a pin',
    'A reading of the place you are in',
    'Wellbeing journal, sleep diary and lunar calendar',
    'Hermetic journal and the seven principles of the Kybalion',
    'Daily voice briefing with unlimited replays',
    'Live sky map: the energy of each place in the world right now',
  ],
  markets: [
    'Signals for crypto, stocks, indices and commodities',
    'Scores of their potential performance, for educational purposes',
    'Each asset read by Western astrology and by Kabbalah',
    'Birth chart and transits of every asset',
    'Your birth chart compared with each asset',
    'Crypto and commodity charts',
    'Trump analysis',
    'Add a custom asset for a reading',
    'The Magician bot and manual trading on desktop',
  ],
};

/** Whether a membership opens what a plan does. */
export const opens = (has: Plan | null, needs: Plan) => has === 'markets' || has === needs;

export interface SubscriptionInfo {
  isActive: boolean;
  isExpired: boolean;
  /** What the member has ends in three days or less. */
  isExpiringSoon: boolean;
  daysRemaining: number | null;
  /** The end of the membership. */
  expiresAt: Date | null;
  /** What it opens now. `null` without a membership. */
  plan: Plan | null;
  /** The end of what it opens now: sooner than the membership's for Markets that Pro follows on. */
  endsAt: Date | null;
  provider: string | null;
}

/** The last days in which a month can be paid for again in crypto (billing.rs, `RENEWAL_WINDOW_DAYS`). */
const SOON_DAYS = 3;

/** What each sign-in provider starts from. */
export const defaultSubscriptionInfo: SubscriptionInfo = {
  isActive: false,
  isExpired: false,
  isExpiringSoon: false,
  daysRemaining: null,
  expiresAt: null,
  plan: null,
  endsAt: null,
  provider: null,
};

/** Whether a membership is paid for again by itself: by its card, or by the App Store. */
export const renewsItself = (info: SubscriptionInfo) => info.provider === 'stripe' || info.provider === 'apple';

export interface Offer {
  /** What the button says. `null` when there is nothing to choose. */
  action: string | null;
  /** What a member should know about this plan. */
  note: string | null;
}

/** What a plan is to a member: one they have, could have, or have as part of the other. */
export function offerOf(plan: Plan, info: SubscriptionInfo, date: (at: Date) => string): Offer {
  const paid = info.endsAt ? ` Paid through ${date(info.endsAt)}.` : '';
  if (info.plan === null) return { action: `Choose ${PLAN_NAME[plan]}`, note: null };
  if (info.plan === plan) {
    if (renewsItself(info)) return { action: null, note: `Your plan. Renews ${info.provider === 'apple' ? 'through the App Store' : 'on your card'}.` };
    return { action: info.isExpiringSoon ? 'Renew' : null, note: `Your plan.${paid}` };
  }
  if (plan === 'markets') {
    return info.provider === 'apple'
      ? { action: null, note: 'Your membership renews through the App Store. Change it there.' }
      : { action: 'Change to Markets', note: null };
  }
  return info.isExpiringSoon && !renewsItself(info)
    ? { action: 'Choose Pro', note: 'Starts when your Markets time ends.' }
    : { action: null, note: 'Included in your plan.' };
}

const day = (text: string | null | undefined) => (text ? new Date(text) : null);
const daysTo = (date: Date, now: Date) => Math.ceil((date.getTime() - now.getTime()) / (1000 * 60 * 60 * 24));

/** A member's membership as the pages show it, from their account. */
export function subscriptionInfo(user: Pick<User, 'subscription'> | null, now = new Date()): SubscriptionInfo {
  const subscription = user?.subscription;
  if (!subscription) return defaultSubscriptionInfo;
  const expiresAt = day(subscription.expiresAt);
  const left = expiresAt ? daysTo(expiresAt, now) : null;
  const isExpired = left === null ? subscription.status === 'expired' : left <= 0;
  if (isExpired || subscription.status !== 'active') {
    return { ...defaultSubscriptionInfo, isExpired, daysRemaining: left === null ? null : Math.max(0, left), expiresAt };
  }
  // An account read from a server that knows one plan names none: it has everything.
  const plan = subscription.plan ?? 'markets';
  const endsAt = (plan === 'markets' ? day(subscription.marketsUntil) : null) ?? expiresAt;
  const daysRemaining = endsAt ? Math.max(0, daysTo(endsAt, now)) : null;
  return {
    isActive: true,
    isExpired: false,
    isExpiringSoon: daysRemaining !== null && daysRemaining <= SOON_DAYS,
    daysRemaining,
    expiresAt,
    plan,
    endsAt,
    provider: subscription.provider,
  };
}
