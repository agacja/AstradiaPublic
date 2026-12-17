import { useState, useEffect, useCallback, useMemo, useRef, type ReactNode } from 'react';
import { usePrivy, useWallets } from '@privy-io/react-auth';
import { authApi, setAuthToken, clearAuthToken, getAuthToken, type User } from '../utils/api';
import { refreshSession, signInRefused } from '../utils/session-refresh';
import { retryingRead } from '../utils/retry-read';
import { defaultSubscriptionInfo, subscriptionInfo as computeSubscriptionInfo, type Plan } from '../utils/plans';
import { AuthContext, type AuthState } from './AuthContext';

// Privy-backed implementation of the SAME AuthContext the Alchemy provider
// supplies. main.tsx mounts exactly one of the two based on VITE_AUTH_PROVIDER,
// so every useAuth() consumer works unchanged. Identity is proven server-side:
// we hand the Privy access token to POST /api/auth/privy, which verifies it
// (ES256) and returns our own session token.

interface PrivyAuthProviderProps {
  children: ReactNode;
  /**
   * Set when a guest pressed "Sign in" and this provider was mounted for it
   * (main.tsx serves guests without Privy). The visitor is then known to be a
   * guest, so the app is shown at once, and the sign-in dialog opens as soon
   * as Privy is ready.
   */
  openSignIn?: boolean;
}

export function PrivyAuthProvider({ children, openSignIn = false }: PrivyAuthProviderProps) {
  const { ready, authenticated, user: privyUser, login, logout: privyLogout, getAccessToken } = usePrivy();
  // BUG FIXED: previously only destructured `wallets`, so the sync below fired
  // as soon as `authenticated` flipped true — before wallets had actually
  // loaded. walletAddress was then undefined on the first (and only) sync
  // call, so the backend's wallet-based migration bridge had nothing to match
  // against and created a brand-new account instead of linking the existing
  // one (observed live). `ready` here reports when wallets have finished
  // loading — the sync effect below now waits for it.
  const { wallets, ready: walletsReady } = useWallets();

  // The embedded wallet is both the display address and the EOA signer.
  const walletAddress = useMemo(
    () => privyUser?.wallet?.address || wallets[0]?.address,
    [privyUser?.wallet?.address, wallets]
  );

  const [state, setState] = useState<AuthState>({
    user: null,
    isAuthenticated: false,
    isSubscribed: false,
    subscriptionInfo: defaultSubscriptionInfo,
    loading: !openSignIn,
    alchemyUser: null,
  });

  const applyUser = useCallback((user: User) => {
    const info = computeSubscriptionInfo(user);
    setState({
      user,
      isAuthenticated: true,
      isSubscribed: info.isActive,
      subscriptionInfo: info,
      loading: false,
      alchemyUser: null,
    });
  }, []);

  const clearState = useCallback(() => {
    setState({
      user: null,
      isAuthenticated: false,
      isSubscribed: false,
      subscriptionInfo: defaultSubscriptionInfo,
      loading: false,
      alchemyUser: null,
    });
  }, []);

  // Exchange the verified Privy session for our backend session.
  //
  // Only the server turning the sign-in down shows the member as signed out.
  // An exchange that could not be completed (no connection, a server failure,
  // "too many requests") changes nothing and rejects, so the caller tries
  // again: it used to show the member as signed out, and with that drop the
  // chart saved in this browser.
  const syncPrivyUser = useCallback(async () => {
    const accessToken = await getAccessToken();
    if (!accessToken) {
      clearState();
      return;
    }
    // Social logins carry the address under their provider key, not email.address
    const email = privyUser?.email?.address ?? privyUser?.google?.email ?? privyUser?.apple?.email;
    // A sign-in answers with the session token beside the member; both are
    // needed, so an answer missing either names no member.
    const exchange = authApi.privyAuth(accessToken, email, walletAddress).then((response) =>
      response.success && response.token && response.user
        ? { success: true, user: { token: response.token, user: response.user } }
        : { success: false }
    );
    await refreshSession(
      () => exchange,
      {
        valid: (session) => {
          setAuthToken(session.token);
          applyUser(session.user);
        },
        invalid: clearState,
      },
      signInRefused
    );
  }, [getAccessToken, privyUser?.email?.address, privyUser?.google?.email, privyUser?.apple?.email, walletAddress, applyUser, clearState]);

  // Check the backend session. Only the server refusing it ends it (401 or
  // 403, or an answer that names no member). A check that could not be
  // completed leaves the member signed in and rejects, so the caller knows
  // the membership was not refreshed and can try again.
  const verifySession = useCallback(
    () =>
      refreshSession(authApi.verify, {
        valid: applyUser,
        invalid: () => {
          clearAuthToken();
          clearState();
        },
      }),
    [applyUser, clearState]
  );

  // React to Privy auth state.
  useEffect(() => {
    if (!ready) return;
    let check: () => Promise<void>;
    if (authenticated && privyUser) {
      // Wait for wallets to finish loading (and any Alchemy->Privy key
      // migration to land) before syncing — otherwise walletAddress is
      // empty on this first call and the backend can't link the user's
      // existing account.
      if (!walletsReady) return;
      check = syncPrivyUser;
    } else if (getAuthToken()) {
      // Not authenticated with Privy. Honor an existing backend token (page
      // reload) via verify.
      check = verifySession;
    } else {
      clearState();
      return;
    }
    // A check that cannot reach the server says nothing about the member.
    // What is shown stays as it is (the loading screen on a page load, the
    // signed-in app otherwise) and the check is tried again, less and less
    // often, until the server answers.
    const checking = retryingRead(() =>
      check().then(
        () => true,
        (error) => {
          console.error('Could not check the session with the backend:', error);
          return false;
        }
      )
    );
    void checking.run();
    return () => checking.stop();
  }, [ready, authenticated, privyUser, walletsReady, syncPrivyUser, verifySession, clearState]);

  const refreshAuth = useCallback(async () => {
    const token = getAuthToken();
    if (!token) {
      if (authenticated && privyUser) await syncPrivyUser();
      else clearState();
      return;
    }
    // This runs right after a payment is confirmed: a network blip there used
    // to sign the member out. It now rejects instead, and the caller retries.
    await verifySession();
  }, [authenticated, privyUser, syncPrivyUser, verifySession, clearState]);

  // Legacy email/password (unchanged backend endpoints).
  const login_ = useCallback(async (email: string, password: string) => {
    try {
      const response = await authApi.login(email, password);
      if (response.success && response.token && response.user) {
        setAuthToken(response.token);
        applyUser(response.user);
        return { success: true };
      }
      return { success: false, error: response.error || 'Login failed' };
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Login failed' };
    }
  }, [applyUser]);

  const register = useCallback(async (email: string, password: string) => {
    try {
      const response = await authApi.register(email, password);
      if (response.success && response.token && response.user) {
        setAuthToken(response.token);
        applyUser(response.user);
        return { success: true };
      }
      return { success: false, error: response.error || 'Registration failed' };
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Registration failed' };
    }
  }, [applyUser]);

  const logout = useCallback(() => {
    privyLogout().catch(() => {});
    authApi.logout();
    clearState();
  }, [privyLogout, clearState]);

  const setSubscribed = useCallback((status: boolean, expiresAt?: string, plan?: Plan) => {
    const expiration = expiresAt || (status ? new Date(Date.now() + 30 * 24 * 60 * 60 * 1000).toISOString() : null);
    setState((prev) => {
      const newUser: User | null = prev.user
        ? { ...prev.user, subscription: { ...prev.user.subscription, status: status ? 'active' : 'none', expiresAt: expiration, ...(plan && { plan, marketsUntil: null }) } }
        : null;
      return { ...prev, isSubscribed: status, subscriptionInfo: computeSubscriptionInfo(newUser), user: newUser };
    });
  }, []);

  // Privy's modal handles method selection; direct social opens the same modal.
  const openAuthModal = useCallback(() => login(), [login]);

  // The press that mounted this provider: open the dialog it asked for, once.
  const dialogOpened = useRef(false);
  useEffect(() => {
    if (!openSignIn || dialogOpened.current || !ready || authenticated) return;
    dialogOpened.current = true;
    login();
  }, [openSignIn, ready, authenticated, login]);

  return (
    <AuthContext.Provider
      value={{
        ...state,
        login: login_,
        register,
        logout,
        refreshAuth,
        setSubscribed,
        openAuthModal,
        loginWithGoogle: openAuthModal,
        loginWithApple: openAuthModal,
        walletAddress,
        signerAddress: walletAddress,
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}
