import type { User } from '../utils/api';
import { subscriptionInfo } from '../utils/plans';

const DAY = 86_400_000;

// TODO(redesign): mock sign-in. Every visitor is a signed-in member so every
// screen renders without Alchemy, Privy or the API. Swap back to the real
// provider tree in main.tsx when porting.
//
// Preview other membership states with a URL parameter (it sticks for the
// tab): ?plan=markets (default), ?plan=pro, ?plan=free, ?plan=expiring, ?plan=expired.
export type Plan = 'markets' | 'pro' | 'free' | 'expiring' | 'expired';
export const PLANS: Plan[] = ['markets', 'pro', 'free', 'expiring', 'expired'];

export function initialPlan(): Plan {
  try {
    const fromUrl = new URLSearchParams(window.location.search).get('plan') as Plan | null;
    if (fromUrl && PLANS.includes(fromUrl)) {
      sessionStorage.setItem('mock_plan', fromUrl);
      return fromUrl;
    }
    const saved = sessionStorage.getItem('mock_plan') as Plan | null;
    return saved && PLANS.includes(saved) ? saved : 'markets';
  } catch {
    return 'markets';
  }
}

export function membership(plan: Plan) {
  const days = plan === 'markets' || plan === 'pro' ? 27 : plan === 'expiring' ? 2 : plan === 'expired' ? -3 : null;
  const expiresAt = days === null ? null : new Date(Date.now() + days * DAY);
  const subscription = (plan === 'free'
    ? { status: 'none', provider: null, expiresAt: null, plan: null }
    : {
        status: plan === 'expired' ? 'expired' : 'active',
        provider: plan === 'expiring' ? 'nowpayments' : 'stripe',
        expiresAt: expiresAt!.toISOString(),
        plan: plan === 'expired' ? null : plan === 'pro' ? 'pro' : 'markets',
      }) as User['subscription'];
  const info = subscriptionInfo({ subscription });
  // TODO(redesign): a membership is unlocked by the mock. Wire this to the real subscription.
  return { isSubscribed: info.isActive, subscriptionInfo: info, subscription };
}

export const MOCK_USER: User = {
  id: 'mock-user',
  email: 'maya@example.com',
  createdAt: '2025-01-12T09:00:00.000Z',
  subscription: membership('markets').subscription,
};

export const MOCK_WALLET = '0x7d3a9c1f4b2e8a6d5c0f9e3b1a7d4c2e8f6b9a01';

