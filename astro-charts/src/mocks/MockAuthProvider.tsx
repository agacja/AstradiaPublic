import { useCallback, useMemo, useState, type ReactNode } from 'react';
import { AuthContext } from '../contexts/AuthContext';
import { initialPlan, membership, MOCK_USER, MOCK_WALLET, type Plan } from './user';

export function MockAuthProvider({ children }: { children: ReactNode }) {
  const [plan, setPlan] = useState<Plan>(initialPlan);
  // A finished mock payment opens everything for the rest of the tab.
  const setSubscribed = useCallback((value: boolean) => {
    const next: Plan = value ? 'markets' : 'free';
    try {
      sessionStorage.setItem('mock_plan', next);
    } catch {
      /* private mode */
    }
    setPlan(next);
  }, []);

  const value = useMemo(() => {
    const m = membership(plan);
    return {
      user: { ...MOCK_USER, subscription: m.subscription },
      isAuthenticated: true,
      isSubscribed: m.isSubscribed,
      subscriptionInfo: m.subscriptionInfo,
      loading: false,
      alchemyUser: null,
      login: async () => ({ success: true }),
      register: async () => ({ success: true }),
      // TODO(redesign): sign-out is a no-op in the mock build.
      logout: () => {},
      refreshAuth: async () => {},
      setSubscribed,
      openAuthModal: () => {},
      loginWithGoogle: () => {},
      loginWithApple: () => {},
      walletAddress: MOCK_WALLET,
      signerAddress: MOCK_WALLET,
    };
  }, [plan, setSubscribed]);
  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}
