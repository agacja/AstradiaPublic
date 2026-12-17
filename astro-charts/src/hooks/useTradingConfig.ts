import { useState, useCallback, useEffect, useRef } from 'react';
import { getAuthToken } from '../utils/api';
import { retryingRead, type RetryingRead } from '../utils/retry-read';
import { balancesAnswer } from '../utils/balance-text';
import { actionOutcome, refusalReason, TRANSFER_UNSURE } from '../utils/action-outcome';

interface TradingConfigStatus {
  hasApiKey: boolean;
  botEnabled: boolean;
  enabledCoins: string[];
  apiWalletAddress?: string | null;    // The API wallet that signs transactions
  masterWalletAddress?: string | null; // The master wallet that holds the funds
  tradingWalletAddress?: string | null; // Legacy - same as apiWalletAddress
  ignorePersonalLuck?: boolean;         // Asset-only signal mode (no personal chart impact)
  warning?: string;                     // Warning if master wallet not set
  // Whether the service lets positions be opened right now: 'allowed', 'held'
  // (it is holding them back for every member) or 'unknown'. The placeholder
  // below has no word, and nothing but the server's own 'allowed' may be
  // shown as trading (see bot-status-view).
  newPositions?: string;
}

interface WalletBalances {
  perpBalance: number;
  spotBalance: number;
}

/** How a transfer ended. Anything but "done" comes with the sentence to show. */
export type TransferResult =
  | { outcome: 'done' }
  | { outcome: 'refused' | 'unsure'; message: string };

export function useTradingConfig() {
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Until the server has answered, `status` is only a placeholder: it says
  // "no key, bot off" about a member whose bot may be trading. `statusLoaded`
  // says whether it is the server's answer; `statusError` says the last read
  // failed. Nothing may present `status` as fact while `statusLoaded` is false.
  const [status, setStatus] = useState<TradingConfigStatus>({ hasApiKey: false, botEnabled: false, enabledCoins: ['BTC'] });
  const [statusLoaded, setStatusLoaded] = useState(false);
  const [statusError, setStatusError] = useState(false);
  // The zeros here are a placeholder too. `balancesLoaded` says whether the
  // figures were read; until they are they are shown as a dash, never as $0.00.
  const [balances, setBalances] = useState<WalletBalances>({ perpBalance: 0, spotBalance: 0 });
  const [balancesLoaded, setBalancesLoaded] = useState(false);

  // One read of the bot configuration. Resolves to whether the server answered
  // with a status; anything else (no session, 429, 5xx, no connection, an
  // answer that is not a status) leaves what is shown as it was.
  const statusRequest = useRef(0);
  const readStatus = useCallback(async (): Promise<boolean> => {
    const request = ++statusRequest.current;
    let answer: TradingConfigStatus | null = null;
    try {
      const authToken = getAuthToken();
      if (authToken) {
        const response = await fetch('/api/trading-config/status', {
          headers: {
            'Authorization': `Bearer ${authToken}`,
          },
        });
        if (response.ok) {
          const data = await response.json();
          if (typeof data?.hasApiKey === 'boolean') answer = data;
        }
      }
    } catch (err) {
      console.error('Failed to fetch bot status:', err);
    }
    // A newer read has started (after a change, or a retry): its answer is
    // the current one, so this older one must not be shown over it.
    if (request !== statusRequest.current) return answer !== null;
    if (!answer) {
      setStatusError(true);
      return false;
    }
    setStatus(answer);
    setStatusLoaded(true);
    setStatusError(false);
    return true;
  }, []);

  // A read that fails is tried again, less and less often, until one works.
  const statusReader = useRef<RetryingRead | null>(null);
  useEffect(() => {
    const reader = retryingRead(readStatus);
    statusReader.current = reader;
    void reader.run();
    return () => {
      reader.stop();
      statusReader.current = null;
    };
  }, [readStatus]);

  // Fetch bot configuration status
  const fetchStatus = useCallback(async () => {
    await (statusReader.current ? statusReader.current.run() : readStatus());
  }, [readStatus]);

  // The member asked to try again: show it as being checked, not as failed.
  const retryStatus = useCallback(async () => {
    setStatusError(false);
    await fetchStatus();
  }, [fetchStatus]);

  // Set API key (Hyperliquid Agent Wallet private key)
  // `onRefused` receives the reason a save failed, so the dialog the member
  // is looking at can show it.
  const setApiKey = useCallback(async (apiKey: string, walletAddress?: string, onRefused?: (message: string) => void) => {
    const authToken = getAuthToken();
    if (!authToken) {
      setError('Not authenticated. Please sign in first.');
      return false;
    }

    setLoading(true);
    setError(null);

    try {
      const setKeyResponse = await fetch('/api/trading-config/set-key', {
        method: 'POST',
        headers: {
          'Authorization': `Bearer ${authToken}`,
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({ apiKey, walletAddress }),
      });

      if (!setKeyResponse.ok) {
        const errorData = await setKeyResponse.json();
        throw new Error(errorData.error || 'Failed to store API key');
      }

      // Auto-enable bot after setting key
      const enableResponse = await fetch('/api/trading-config/enable', {
        method: 'POST',
        headers: {
          'Authorization': `Bearer ${authToken}`,
        },
      });

      if (!enableResponse.ok) {
        const errorData = await enableResponse.json();
        throw new Error(errorData.error || 'Failed to enable bot');
      }

      await fetchStatus();
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : 'Failed to save API key';
      setError(message);
      onRefused?.(message);
      return false;
    } finally {
      setLoading(false);
    }
  }, [fetchStatus]);

  // Enable trading bot (key must already be set)
  const enableBot = useCallback(async () => {
    const authToken = getAuthToken();
    if (!authToken) {
      setError('Not authenticated');
      return false;
    }

    setLoading(true);
    setError(null);

    try {
      const response = await fetch('/api/trading-config/enable', {
        method: 'POST',
        headers: {
          'Authorization': `Bearer ${authToken}`,
        },
      });

      if (!response.ok) {
        const errorData = await response.json();
        throw new Error(errorData.error || 'Failed to enable bot');
      }

      await fetchStatus();
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : 'Failed to enable bot';
      setError(message);
      return false;
    } finally {
      setLoading(false);
    }
  }, [fetchStatus]);

  // Disable trading bot
  const disableBot = useCallback(async () => {
    const authToken = getAuthToken();
    if (!authToken) {
      setError('Not authenticated');
      return false;
    }

    setLoading(true);
    setError(null);

    try {
      // Stopping the bot only switches it off. The saved trading key stays,
      // so open positions remain visible and closable here and the bot can
      // be started again. (This used to delete the key.)
      const response = await fetch('/api/trading-config/disable', {
        method: 'POST',
        headers: {
          'Authorization': `Bearer ${authToken}`,
        },
      });

      if (!response.ok) {
        const errorData = await response.json();
        throw new Error(errorData.error || 'Failed to disable bot');
      }

      await fetchStatus();
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : 'Failed to disable bot';
      setError(message);
      return false;
    } finally {
      setLoading(false);
    }
  }, [fetchStatus]);

  // Fetch wallet balances (spot and perp). Resolves to whether the figures
  // were read. A read that fails leaves what is shown as it was: figures read
  // earlier stay, and figures never read stay unknown.
  const fetchBalances = useCallback(async (): Promise<boolean> => {
    const authToken = getAuthToken();
    if (!authToken) return false;

    try {
      const response = await fetch('/api/trading-config/balances', {
        headers: { 'Authorization': `Bearer ${authToken}` },
      });
      const answer = balancesAnswer(response.ok, await response.json());
      if (answer) {
        setBalances(answer);
        setBalancesLoaded(true);
        return true;
      }
    } catch (err) {
      console.error('Failed to fetch balances:', err);
    }
    return false;
  }, []);

  // Transfer between spot and perp. Resolves to what is known once the
  // request has ended, with the sentence to show when it is not "done". A
  // transfer whose answer was lost is not a failed transfer: the server may
  // have made it, so the member is told to check before trying again.
  const transfer = useCallback(async (amount: number, toPerp: boolean): Promise<TransferResult> => {
    const authToken = getAuthToken();
    if (!authToken) {
      setError('Not authenticated');
      return { outcome: 'refused', message: 'Not authenticated' };
    }

    setLoading(true);
    setError(null);

    let status: number | 'network' = 'network';
    let answer: unknown = null;
    try {
      const response = await fetch('/api/trading-config/transfer', {
        method: 'POST',
        headers: {
          'Authorization': `Bearer ${authToken}`,
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({ amount, toPerp }),
      });
      status = response.status;
      answer = await response.json().catch(() => null);
    } catch {
      // No answer at all. The request may have reached the server.
    }
    setLoading(false);

    const outcome = actionOutcome(status, answer);
    if (outcome === 'done') {
      // A transfer answers with the balances after it. An answer without
      // them leaves the figures as they were, never at zero.
      const after = balancesAnswer(true, answer);
      if (after) {
        setBalances(after);
        setBalancesLoaded(true);
      }
      return { outcome };
    }
    const message = outcome === 'unsure' ? TRANSFER_UNSURE : refusalReason(answer) ?? 'Transfer failed';
    setError(message);
    return { outcome, message };
  }, []);

  // Set master wallet address (the wallet with funds on Hyperliquid)
  const setMasterWallet = useCallback(async (walletAddress: string) => {
    const authToken = getAuthToken();
    if (!authToken) {
      setError('Not authenticated');
      return false;
    }

    setLoading(true);
    setError(null);

    try {
      const response = await fetch('/api/trading-config/set-wallet', {
        method: 'POST',
        headers: {
          'Authorization': `Bearer ${authToken}`,
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({ walletAddress }),
      });

      if (!response.ok) {
        const errorData = await response.json();
        throw new Error(errorData.error || 'Failed to set wallet address');
      }

      await fetchStatus();
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : 'Failed to set wallet address';
      setError(message);
      return false;
    } finally {
      setLoading(false);
    }
  }, [fetchStatus]);

  // Toggle bot for a specific coin
  const toggleCoin = useCallback(async (coin: string, enabled: boolean) => {
    const authToken = getAuthToken();
    if (!authToken) {
      setError('Not authenticated');
      return false;
    }

    setLoading(true);
    setError(null);

    try {
      const response = await fetch('/api/trading-config/toggle-coin', {
        method: 'POST',
        headers: {
          'Authorization': `Bearer ${authToken}`,
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({ coin, enabled }),
      });

      if (!response.ok) {
        const errorData = await response.json();
        throw new Error(errorData.error || 'Failed to toggle coin');
      }

      const data = await response.json();
      setStatus(prev => ({ ...prev, enabledCoins: data.enabledCoins }));
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : 'Failed to toggle coin';
      setError(message);
      return false;
    } finally {
      setLoading(false);
    }
  }, []);

  // Toggle ignore personal luck mode (asset-only signals)
  const toggleIgnorePersonalLuck = useCallback(async (ignore: boolean) => {
    const authToken = getAuthToken();
    if (!authToken) {
      setError('Not authenticated');
      return false;
    }

    setLoading(true);
    setError(null);

    try {
      const response = await fetch('/api/trading-config/ignore-personal-luck', {
        method: 'POST',
        headers: {
          'Authorization': `Bearer ${authToken}`,
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({ ignore }),
      });

      if (!response.ok) {
        const errorData = await response.json();
        throw new Error(errorData.error || 'Failed to update setting');
      }

      const data = await response.json();
      setStatus(prev => ({ ...prev, ignorePersonalLuck: data.ignorePersonalLuck }));
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : 'Failed to update setting';
      setError(message);
      return false;
    } finally {
      setLoading(false);
    }
  }, []);

  return {
    status,
    statusLoaded,
    statusError,
    retryStatus,
    balances,
    balancesLoaded,
    loading,
    error,
    setApiKey,
    setMasterWallet,
    enableBot,
    disableBot,
    toggleCoin,
    toggleIgnorePersonalLuck,
    transfer,
    fetchBalances,
    refreshStatus: fetchStatus,
  };
}
