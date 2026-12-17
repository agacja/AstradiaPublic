import { createContext, useContext, useState, useEffect, useCallback, type ReactNode } from 'react';
import { useAuthModal, useSignerStatus, useUser, useLogout, useAccount, useSigner, useAuthenticate } from '@account-kit/react';
import { authApi, setAuthToken, clearAuthToken, getAuthToken, type User } from '../utils/api';
import { refreshSession } from '../utils/session-refresh';
import { retryingRead } from '../utils/retry-read';
import { defaultSubscriptionInfo, subscriptionInfo as getSubscriptionInfo, type Plan, type SubscriptionInfo } from '../utils/plans';

// DEV MODE: Set to true to bypass auth during local development
const DEV_BYPASS_AUTH = false;

interface AuthState {
  user: User | null;
  isAuthenticated: boolean;
  isSubscribed: boolean;
  subscriptionInfo: SubscriptionInfo;
  loading: boolean;
  alchemyUser: ReturnType<typeof useUser> | null;
}

interface AuthContextType extends AuthState {
  login: (email: string, password: string) => Promise<{ success: boolean; error?: string }>;
  register: (email: string, password: string) => Promise<{ success: boolean; error?: string }>;
  logout: () => void;
  refreshAuth: () => Promise<void>;
  setSubscribed: (status: boolean, expiresAt?: string, plan?: Plan) => void;
  openAuthModal: () => void;
  loginWithGoogle: () => void; // Direct Google OAuth login
  loginWithApple: () => void; // Direct Apple OAuth login
  walletAddress: string | undefined; // Smart account address (for display)
  signerAddress: string | undefined; // EOA signer address (for Hyperliquid)
}

// Exported so an alternate provider (PrivyAuthProvider) can supply the SAME
// context — every useAuth() consumer then works unchanged regardless of which
// auth backend (Alchemy or Privy) is active, selected by VITE_AUTH_PROVIDER.
export const AuthContext = createContext<AuthContextType | null>(null);
export type { AuthState };

export function AuthProvider({ children }: { children: ReactNode }) {
  // Alchemy Account Kit hooks
  const alchemyUser = useUser();
  const { openAuthModal: alchemyOpenAuthModal } = useAuthModal();
  const { authenticate } = useAuthenticate();
  const signer = useSigner(); // The actual EOA signer for Hyperliquid

  const openAuthModal = useCallback(() => {
    console.log('Opening auth modal...');
    alchemyOpenAuthModal();
  }, [alchemyOpenAuthModal]);

  // Direct Google OAuth login using useAuthenticate
  const loginWithGoogle = useCallback(() => {
    console.log('🔐 Initiating Google OAuth login...');
    authenticate(
      {
        type: 'oauth',
        authProviderId: 'google',
        mode: 'popup',
      },
      {
        onSuccess: () => {
          console.log('✅ Google OAuth login successful');
        },
        onError: (error) => {
          console.error('❌ Google OAuth login failed:', error);
        },
      }
    );
  }, [authenticate]);

  // Direct Apple OAuth login using useAuthenticate
  const loginWithApple = useCallback(() => {
    console.log('🔐 Initiating Apple OAuth login...');
    authenticate(
      {
        type: 'oauth',
        authProviderId: 'apple',
        mode: 'popup',
      },
      {
        onSuccess: () => {
          console.log('✅ Apple OAuth login successful');
        },
        onError: (error) => {
          console.error('❌ Apple OAuth login failed:', error);
        },
      }
    );
  }, [authenticate]);

  const signerStatus = useSignerStatus();
  const { logout: alchemyLogout } = useLogout();
  const { address } = useAccount({ type: 'LightAccount' });

  // localStorage keys for persisting addresses
  const SIGNER_ADDRESS_KEY = 'astrocharts_signer_eoa_address';
  const WALLET_ADDRESS_KEY = 'astrocharts_wallet_address'; // Smart account (AA) address

  // State for the signer's EOA address (for Hyperliquid trading)
  // Initialize from localStorage to prevent address disappearing on refresh/reconnect
  const [signerEOAAddress, setSignerEOAAddress] = useState<string | undefined>(() => {
    try {
      const saved = localStorage.getItem(SIGNER_ADDRESS_KEY);
      return saved || undefined;
    } catch {
      return undefined;
    }
  });

  // State for the smart account (AA) address (for display in UI)
  // Initialize from localStorage to prevent address disappearing on refresh/reconnect
  const [cachedWalletAddress, setCachedWalletAddress] = useState<string | undefined>(() => {
    try {
      const saved = localStorage.getItem(WALLET_ADDRESS_KEY);
      return saved || undefined;
    } catch {
      return undefined;
    }
  });

  // Persist the AA address when it becomes available
  useEffect(() => {
    if (address) {
      localStorage.setItem(WALLET_ADDRESS_KEY, address);
      setCachedWalletAddress(address);
    }
  }, [address]);

  // Prepare popup OAuth when signer becomes available
  useEffect(() => {
    async function prepareOAuth() {
      if (signer && 'preparePopupOauth' in signer) {
        try {
          console.log('🔐 Preparing popup OAuth for social login...');
          await (signer as any).preparePopupOauth();
          console.log('✅ Popup OAuth prepared successfully');
        } catch (error) {
          console.error('Failed to prepare popup OAuth:', error);
        }
      }
    }
    prepareOAuth();
  }, [signer]);

  // Get the signer's address when signer is available
  useEffect(() => {
    async function getSignerAddress() {
      if (signer && signerStatus.isConnected) {
        try {
          // If we already have a cached address and signer is connected, use it immediately
          // This prevents the address from disappearing during brief reconnection states
          const cachedAddress = localStorage.getItem(SIGNER_ADDRESS_KEY);
          if (cachedAddress && !signerEOAAddress) {
            setSignerEOAAddress(cachedAddress);
          }

          const finalAddress = address || '';
          if (finalAddress) {
            localStorage.setItem(SIGNER_ADDRESS_KEY, finalAddress);
            setSignerEOAAddress(finalAddress);
          }
        } catch (error) {
          console.error('Failed to discover signer address:', error);
          // Don't clear the address on error - keep the cached value if available
          // Only clear on explicit logout
        }
      }
      // Removed the else clause that was clearing the address
      // The address will only be cleared on explicit logout
    }
    getSignerAddress();
  }, [signer, signerStatus.isConnected, address]);

  const [state, setState] = useState<AuthState>({
    user: DEV_BYPASS_AUTH ? {
      id: 'dev_user',
      email: 'dev@test.com',
      createdAt: new Date().toISOString(),
      subscription: { status: 'active', provider: null, expiresAt: null },
    } : null,
    isAuthenticated: DEV_BYPASS_AUTH,
    isSubscribed: DEV_BYPASS_AUTH,
    subscriptionInfo: defaultSubscriptionInfo,
    loading: !DEV_BYPASS_AUTH,
    alchemyUser: null,
  });

  // Check if user has an active subscription
  const checkSubscription = useCallback((user: User | null): boolean => {
    const info = getSubscriptionInfo(user);
    return info.isActive;
  }, []);

  // Sync Alchemy auth state with our backend
  const syncAlchemyUser = useCallback(async () => {
    if (!alchemyUser) return;

    try {
      // Get email from Alchemy user
      const email = alchemyUser.email || `${alchemyUser.userId}@alchemy.user`;
      const alchemyId = alchemyUser.userId;

      // Register or login with our backend using Alchemy credentials
      const response = await authApi.alchemyAuth(email, alchemyId, address || undefined);

      if (response.success && response.token && response.user) {
        setAuthToken(response.token);
        const subscribed = checkSubscription(response.user!);
        const subInfo = getSubscriptionInfo(response.user!);
        console.log('Backend auth response:', response.user);
        console.log('Subscription status:', response.user.subscription?.status);
        console.log('isSubscribed calculated:', subscribed);
        console.log('Subscription info:', subInfo);
        setState(prev => ({
          ...prev,
          user: response.user!,
          isAuthenticated: true,
          isSubscribed: subscribed,
          subscriptionInfo: subInfo,
          loading: false,
          alchemyUser: alchemyUser,
        }));
      }
    } catch (error) {
      console.error('Failed to sync Alchemy user with backend:', error);
      // Even if backend sync fails, user is authenticated via Alchemy
      // Set them as authenticated but not subscribed so they see the paywall
      setState(prev => ({
        ...prev,
        user: {
          id: alchemyUser.userId,
          email: alchemyUser.email || `${alchemyUser.userId}@alchemy.user`,
          createdAt: new Date().toISOString(),
          subscription: { status: 'none', provider: null, expiresAt: null },
        },
        isAuthenticated: true,
        isSubscribed: false,
        subscriptionInfo: defaultSubscriptionInfo,
        loading: false,
        alchemyUser: alchemyUser,
      }));
    }
  }, [alchemyUser, address, checkSubscription]);

  // Watch for Alchemy authentication changes
  useEffect(() => {
    if (DEV_BYPASS_AUTH) return;

    if (signerStatus.isConnected && alchemyUser) {
      syncAlchemyUser();
    } else if (!signerStatus.isConnected && !signerStatus.isInitializing) {
      // User logged out from Alchemy - clear everything including cached addresses
      const token = getAuthToken();
      if (!token) {
        localStorage.removeItem(SIGNER_ADDRESS_KEY);
        localStorage.removeItem(WALLET_ADDRESS_KEY);
        setSignerEOAAddress(undefined);
        setCachedWalletAddress(undefined);
        setState({
          user: null,
          isAuthenticated: false,
          isSubscribed: false,
          subscriptionInfo: defaultSubscriptionInfo,
          loading: false,
          alchemyUser: null,
        });
      }
    }
  }, [alchemyUser, signerStatus.isConnected, signerStatus.isInitializing, syncAlchemyUser]);

  // Verify token and refresh auth state
  const refreshAuth = useCallback(async () => {
    if (DEV_BYPASS_AUTH) return;

    const token = getAuthToken();
    if (!token) {
      // No backend token, check if Alchemy is authenticated
      if (signerStatus.isConnected && alchemyUser) {
        await syncAlchemyUser();
      } else {
        setState({
          user: null,
          isAuthenticated: false,
          isSubscribed: false,
          subscriptionInfo: defaultSubscriptionInfo,
          loading: false,
          alchemyUser: null,
        });
      }
      return;
    }

    // Only the server refusing the session ends it (401 or 403, or an answer
    // that names no member). A check that could not be completed (no
    // connection, a server failure) leaves the member signed in and rejects,
    // so the caller knows the membership was not refreshed and can try again.
    // It used to delete the sign-in on any failure.
    await refreshSession(authApi.verify, {
      valid: (user) => {
        const subscribed = checkSubscription(user);
        const subInfo = getSubscriptionInfo(user);
        console.log('Token verify response:', user);
        console.log('Subscription from verify:', user.subscription?.status);
        console.log('isSubscribed from verify:', subscribed);
        console.log('Subscription info from verify:', subInfo);
        setState({
          user,
          isAuthenticated: true,
          isSubscribed: subscribed,
          subscriptionInfo: subInfo,
          loading: false,
          alchemyUser: alchemyUser || null,
        });
      },
      invalid: () => {
        clearAuthToken();
        setState({
          user: null,
          isAuthenticated: false,
          isSubscribed: false,
          subscriptionInfo: defaultSubscriptionInfo,
          loading: false,
          alchemyUser: null,
        });
      },
    });
  }, [checkSubscription, alchemyUser, signerStatus.isConnected, syncAlchemyUser]);

  // Initial auth check on mount
  useEffect(() => {
    // Wait for Alchemy to initialize before checking auth
    if (signerStatus.isInitializing) return;
    // A check that cannot reach the server says nothing about the member: the
    // loading screen stays, and the check is tried again, less and less
    // often, until the server answers.
    const checking = retryingRead(() => refreshAuth().then(() => true, () => false));
    void checking.run();
    return () => checking.stop();
  }, [signerStatus.isInitializing]); // eslint-disable-line react-hooks/exhaustive-deps

  // Legacy login function (for backwards compatibility)
  const login = useCallback(async (email: string, password: string) => {
    try {
      const response = await authApi.login(email, password);
      if (response.success && response.token && response.user) {
        setAuthToken(response.token);
        setState(prev => ({
          ...prev,
          user: response.user!,
          isAuthenticated: true,
          isSubscribed: checkSubscription(response.user!),
          subscriptionInfo: getSubscriptionInfo(response.user!),
          loading: false,
        }));
        return { success: true };
      }
      return { success: false, error: response.error || 'Login failed' };
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Login failed' };
    }
  }, [checkSubscription, getSubscriptionInfo]);

  // Legacy register function (for backwards compatibility)
  const register = useCallback(async (email: string, password: string) => {
    try {
      const response = await authApi.register(email, password);
      if (response.success && response.token && response.user) {
        setAuthToken(response.token);
        setState(prev => ({
          ...prev,
          user: response.user!,
          isAuthenticated: true,
          isSubscribed: false,
          subscriptionInfo: defaultSubscriptionInfo,
          loading: false,
        }));
        return { success: true };
      }
      return { success: false, error: response.error || 'Registration failed' };
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Registration failed' };
    }
  }, []);

  // Logout function - handles both Alchemy and legacy auth
  const logout = useCallback(() => {
    // Logout from Alchemy
    alchemyLogout();
    // Clear backend token
    authApi.logout();
    // Clear cached addresses (both EOA signer and AA wallet)
    localStorage.removeItem(SIGNER_ADDRESS_KEY);
    localStorage.removeItem(WALLET_ADDRESS_KEY);
    setSignerEOAAddress(undefined);
    setCachedWalletAddress(undefined);
    setState({
      user: null,
      isAuthenticated: false,
      isSubscribed: false,
      subscriptionInfo: defaultSubscriptionInfo,
      loading: false,
      alchemyUser: null,
    });
  }, [alchemyLogout]);

  // Manual subscription update (after payment)
  // expiresAt should be an ISO date string, defaults to 30 days from now
  const setSubscribed = useCallback((status: boolean, expiresAt?: string, plan?: Plan) => {
    const expiration = expiresAt || (status ? new Date(Date.now() + 30 * 24 * 60 * 60 * 1000).toISOString() : null);
    const updatedUser = (prev: AuthState): User | null => {
      if (!prev.user) return null;
      return {
        ...prev.user,
        subscription: {
          ...prev.user.subscription,
          status: status ? 'active' : 'none',
          expiresAt: expiration,
          ...(plan && { plan, marketsUntil: null }),
        },
      };
    };

    setState(prev => {
      const newUser = updatedUser(prev);
      return {
        ...prev,
        isSubscribed: status,
        subscriptionInfo: getSubscriptionInfo(newUser),
        user: newUser,
      };
    });
  }, []);

  return (
    <AuthContext.Provider
      value={{
        ...state,
        login,
        register,
        logout,
        refreshAuth,
        setSubscribed,
        openAuthModal,
        loginWithGoogle,
        loginWithApple,
        walletAddress: address || cachedWalletAddress, // Use cached AA address if live one is unavailable
        signerAddress: signerEOAAddress, // Use the actual signer EOA address from useSigner().getAddress()
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}

// Custom hook to use auth context
export function useAuth() {
  const context = useContext(AuthContext);
  if (!context) {
    throw new Error('useAuth must be used within an AuthProvider');
  }
  return context;
}
