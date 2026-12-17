import type { Plan } from '../../utils/plans';

/** Only the comparison page reads this hint. Checkout still requires a separate plan choice. */
export function planReview({ pathname, search }: Pick<URL, 'pathname' | 'search'>): { tier: Plan; backToPlans: string } | null {
  if (pathname !== '/upgrade') return null;
  const params = new URLSearchParams(search);
  const tier = params.get('tier');
  if (tier !== 'markets' && tier !== 'pro') return null;
  return { tier, backToPlans: params.get('from') === 'markets' ? '/markets#pricing' : '/#pricing' };
}
