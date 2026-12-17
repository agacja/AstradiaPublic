import { useEffect, useMemo, type ReactNode } from 'react';
import { authApi, getAuthToken, setAuthToken } from '../utils/api';
import { defaultSubscriptionInfo } from '../utils/plans';
import { AuthContext } from './AuthContext';

interface GuestAuthProviderProps {
  children: ReactNode;
  /** The visitor pressed "Sign in": mount the sign-in library and open its dialog. */
  onSignIn: () => void;
  /** A session token appeared in this browser: mount the sign-in library to check it. */
  onSession: () => void;
}

type PasswordCall = typeof authApi.login;

/**
 * The AuthContext for a visitor with no sign-in to restore: a guest, at once,
 * with nothing loaded from the sign-in provider. main.tsx swaps it for the
 * full provider the moment the visitor asks to sign in.
 */
export function GuestAuthProvider({ children, onSignIn, onSession }: GuestAuthProviderProps) {
  // Whoever stores a session token announces it with this event.
  useEffect(() => {
    const check = () => {
      if (getAuthToken()) onSession();
    };
    window.addEventListener('auth-token-changed', check);
    return () => window.removeEventListener('auth-token-changed', check);
  }, [onSession]);

  const value = useMemo(() => {
    // Storing the token is what signs the visitor in: the listener above hands over to the full provider.
    const withPassword = (call: PasswordCall) => async (email: string, password: string) => {
      try {
        const response = await call(email, password);
        if (response.success && response.token && response.user) {
          setAuthToken(response.token);
          return { success: true };
        }
        return { success: false, error: response.error || 'Sign-in failed' };
      } catch (error) {
        return { success: false, error: error instanceof Error ? error.message : 'Sign-in failed' };
      }
    };
    return {
      user: null,
      isAuthenticated: false,
      isSubscribed: false,
      subscriptionInfo: defaultSubscriptionInfo,
      loading: false,
      alchemyUser: null,
      login: withPassword(authApi.login),
      register: withPassword(authApi.register),
      logout: () => {},
      refreshAuth: async () => {
        if (getAuthToken()) onSession();
      },
      setSubscribed: () => {},
      openAuthModal: onSignIn,
      loginWithGoogle: onSignIn,
      loginWithApple: onSignIn,
      walletAddress: undefined,
      signerAddress: undefined,
    };
  }, [onSignIn, onSession]);

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}
