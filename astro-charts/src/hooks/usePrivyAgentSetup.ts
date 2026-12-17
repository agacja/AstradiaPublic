import { useCallback, useState } from 'react';
import { authApi } from '../utils/api';

// One-click onboarding for automated HL trading — SERVER-SIDE USER WALLET
// (docs.privy.io/recipes/wallets/server-side-user-wallets):
//   - the backend creates ONE dedicated trading wallet per user, OWNED by
//     their Privy account — they can export its key anytime and use it on
//     Hyperliquid directly if they want to
//   - the app's authorization key is an additional signer, so the bot trades
//     with it automatically; no delegation, no session-signer step, no popup
// The user then deposits USDC to the returned address; the bot sweeps
// spot→perp automatically and starts trading the enabled coins.
export function usePrivyAgentSetup() {
  const [status, setStatus] = useState<'idle' | 'registering' | 'done' | 'error'>('idle');
  const [error, setError] = useState<string | null>(null);
  const [agentAddress, setAgentAddress] = useState<string | null>(null);

  const setupAgent = useCallback(async () => {
    setError(null);
    try {
      setStatus('registering');
      const res = await authApi.setupPrivyAgent();
      if (!res.success) throw new Error(res.error || 'Trading wallet setup failed');
      setAgentAddress(res.agentAddress || null);
      setStatus('done');
      return res;
    } catch (e) {
      setStatus('error');
      setError(e instanceof Error ? e.message : 'Setup failed');
      throw e;
    }
  }, []);

  return {
    setupAgent,
    status,
    error,
    isSetup: status === 'done',
    agentAddress,
    // The trading wallet IS the funded master — deposit address = its address.
    masterAddress: agentAddress,
  };
}
