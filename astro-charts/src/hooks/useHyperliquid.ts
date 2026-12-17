// Hook for Hyperliquid trading
import { useState, useEffect, useCallback, useMemo } from 'react';
import {
  getAllMids,
  getL2Book,
  getAccountState,
  getSpotBalance,
  getOpenOrders,
  getMeta,
  getAssetIndex,
  subscribeToAllMids,
  subscribeToOrderbook,
  subscribeToUserState,
  signL1Action,
  type AbstractWallet,
  type OpenOrder,
  type MarketInfo,
  type OrderRequest,
  API_URL,
} from '../lib/hyperliquid';

// User-signed actions (transfers, withdrawals) use chainId 421614 (0x66eee)
// Note: L1 actions (orders, cancels) are now signed using the SDK's signL1Action
const HYPERLIQUID_USER_DOMAIN = {
  name: 'HyperliquidSignTransaction',
  version: '1',
  chainId: 421614,
  verifyingContract: '0x0000000000000000000000000000000000000000' as `0x${string}`,
};

export function useHyperliquid(walletAddress?: string, alchemySigner?: any) {
  // Accept Alchemy signer for trading
  // walletAddress should be the ACTUAL EOA address that signs (not the smart account address)

  const walletAdapter = useMemo((): AbstractWallet | null => {
    // If Alchemy signer is provided, use it
    if (alchemySigner && walletAddress) {
      console.log('Using Alchemy signer for trading');
      console.log('Expected address (from discovery):', walletAddress);

      // IMPORTANT: Use toViemAccount() to ensure consistent signing
      // This is the OFFICIAL approach per Alchemy docs
      const viemAccount = alchemySigner.toViemAccount();

      // CRITICAL: Hyperliquid requires lowercase addresses!
      // From docs: "Address fields must be lowercase before signing; uppercase characters break verification"
      // https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/signing
      const lowercaseAddress = viemAccount.address.toLowerCase() as `0x${string}`;

      console.log('Viem account address (original):', viemAccount.address);
      console.log('Lowercase address (for Hyperliquid):', lowercaseAddress);

      // Verify addresses match
      if (lowercaseAddress !== walletAddress.toLowerCase()) {
        console.error('❌ ADDRESS MISMATCH!');
        console.error('   Discovery found:', walletAddress);
        console.error('   But viemAccount uses:', lowercaseAddress);
        console.error('   Using viemAccount address (this is what Hyperliquid will see)');
      }

      // CRITICAL: Store the lowercase address we're using
      // This MUST match what signatures recover to
      const adapterAddress = lowercaseAddress;

      // Return the viem account as the wallet adapter
      // The SDK will use this address and signTypedData()
      return {
        address: adapterAddress,  // MUST be lowercase per Hyperliquid docs
        signTypedData: async (params: {
          domain: {
            name: string;
            version: string;
            chainId: number;
            verifyingContract: `0x${string}`;
          };
          types: {
            [key: string]: {
              name: string;
              type: string;
            }[];
          };
          primaryType: string;
          message: Record<string, unknown>;
        }): Promise<`0x${string}`> => {
          console.log('\n🔐 Signing EIP-712 message...');
          console.log('Domain:', JSON.stringify(params.domain));
          console.log('Primary Type:', params.primaryType);
          console.log('Message:', JSON.stringify(params.message));
          console.log('Using wallet address:', adapterAddress);

          const signature = await viemAccount.signTypedData(params);
          console.log('Signature generated:', signature);

          // CRITICAL DEBUG: Verify signature recovers to correct address
          const { hashTypedData, recoverAddress } = await import('viem');
          const hash = hashTypedData(params);
          console.log('EIP-712 hash:', hash);

          const recovered = await recoverAddress({
            hash,
            signature: signature as `0x${string}`,
          });

          console.log('Recovered address:', recovered.toLowerCase());
          console.log('Expected address:', adapterAddress);

          if (recovered.toLowerCase() !== adapterAddress) {
            console.error('❌ SIGNATURE RECOVERY MISMATCH!');
            console.error('   Signature recovers to:', recovered.toLowerCase());
            console.error('   But wallet.address is:', adapterAddress);
            console.error('   Hyperliquid will see:', recovered.toLowerCase());
            console.error('   EIP-712 params:', JSON.stringify(params, null, 2));
            throw new Error(`Signature mismatch: recovers to ${recovered.toLowerCase()} but using ${adapterAddress}`);
          } else {
            console.log('✅ Signature recovery matches wallet address');
          }

          return signature as `0x${string}`;
        },
      } as AbstractWallet;
    }

    // No wallet available - view-only mode
    return null;
  }, [alchemySigner, walletAddress]);

  // Helper function to sign typed data for user-signed actions (transfers, withdrawals)
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const signTypedData = useCallback(async (typedData: any): Promise<string> => {
    if (!alchemySigner) {
      throw new Error('Trading wallet not connected');
    }

    return await alchemySigner.signTypedData(typedData);
  }, [alchemySigner]);

  // State
  const [prices, setPrices] = useState<Record<string, string>>({});
  const [markets, setMarkets] = useState<MarketInfo[]>([]);
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const [accountState, setAccountState] = useState<any>(null);
  const [openOrders, setOpenOrders] = useState<OpenOrder[]>([]);
  const [orderbook, setOrderbook] = useState<{
    bids: Array<{ px: string; sz: string }>;
    asks: Array<{ px: string; sz: string }>;
  }>({ bids: [], asks: [] });
  const [selectedCoin, setSelectedCoin] = useState('BTC');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Fetch initial market data
  useEffect(() => {
    const fetchMarketData = async () => {
      try {
        const [mids, meta] = await Promise.all([getAllMids(), getMeta()]);
        setPrices(mids);
        setMarkets(meta.universe);
      } catch (err) {
        console.error('Error fetching market data:', err);
        setError('Failed to fetch market data');
      }
    };

    fetchMarketData();
  }, []);

  // Subscribe to real-time prices
  useEffect(() => {
    const unsubscribe = subscribeToAllMids((mids) => {
      setPrices(mids);
    });

    return () => unsubscribe();
  }, []);

  // Subscribe to orderbook for selected coin
  useEffect(() => {
    const unsubscribe = subscribeToOrderbook(selectedCoin, (data) => {
      if (data.levels && data.levels.length >= 2) {
        setOrderbook({
          bids: data.levels[0].map((l) => ({ px: l.px, sz: l.sz })),
          asks: data.levels[1].map((l) => ({ px: l.px, sz: l.sz })),
        });
      }
    });

    return () => unsubscribe();
  }, [selectedCoin]);

  // Fetch account data when wallet is connected
  useEffect(() => {
    // Use the actual address from the wallet adapter (lowercase, what Hyperliquid sees)
    const actualAddress = (walletAdapter as any)?.address || walletAddress;
    if (!actualAddress) return;

    console.log('Fetching account data for address:', actualAddress);

    const fetchAccountData = async () => {
      try {
        const [state, orders] = await Promise.all([
          getAccountState(actualAddress),
          getOpenOrders(actualAddress),
        ]);
        setAccountState(state);
        setOpenOrders(orders);

        // Log balance info for debugging
        if (state?.marginSummary) {
          console.log('Account Value:', state.marginSummary.accountValue);
          console.log('Total Margin Used:', state.marginSummary.totalMarginUsed);
        }
      } catch (err) {
        console.error('Error fetching account data:', err);
      }
    };

    fetchAccountData();

    // Subscribe to real-time account updates
    const unsubscribe = subscribeToUserState(actualAddress, (state) => {
      setAccountState(state);
    });

    return () => unsubscribe();
  }, [walletAddress, walletAdapter]);

  // Helper to round price to valid tick size
  const roundToTickSize = useCallback((price: string): string => {
    const priceNum = parseFloat(price);

    // Hyperliquid tick sizes (minimum price increments)
    // BTC uses 1.0 (whole numbers only)
    // ETH and other assets may use 0.1 or other tick sizes
    // For now, use 1.0 for all assets to be safe
    const tickSize = 1.0;

    // Round to nearest tick
    const rounded = Math.round(priceNum / tickSize) * tickSize;

    // CRITICAL: Must normalize like Python's float_to_wire!
    // toFixed(1) gives "88373.0" but we need "88373"
    // Python uses Decimal().normalize() which removes trailing zeros
    const fixed = rounded.toFixed(8);  // Get enough decimals
    const normalized = parseFloat(fixed).toString();  // Remove trailing zeros
    return normalized;
  }, []);

  // Sign and submit an order
  const placeOrder = useCallback(
    async (order: OrderRequest) => {
      if (!walletAddress || !walletAdapter) {
        throw new Error('Wallet not connected');
      }

      setLoading(true);
      setError(null);

      try {
        const assetIndex = await getAssetIndex(order.coin);
        const nonce = Date.now();

        // Round price to valid tick size
        const validPrice = roundToTickSize(order.price);

        // Normalize size (remove trailing zeros like Python's float_to_wire)
        const normalizedSize = parseFloat(order.size).toString();

        // Build the action
        // Note: Market orders are implemented as IOC (Immediate-Or-Cancel) limit orders
        const action = {
          type: 'order',
          orders: [
            {
              a: assetIndex,
              b: order.isBuy,
              p: validPrice, // Use normalized price (no trailing zeros)
              s: normalizedSize, // Use normalized size (no trailing zeros)
              r: order.reduceOnly || false,
              t: {
                limit: {
                  tif: order.orderType === 'market' ? 'Ioc' : (order.timeInForce || 'Gtc')
                }
              },
            },
          ],
          grouping: 'na',
        };

        console.log('Signing order action with SDK:', JSON.stringify(action, null, 2));
        console.log('Wallet adapter address:', (walletAdapter as any)?.address);

        // Sign the action using the SDK's signL1Action
        // DON'T pass vaultAddress at all - let SDK use its internal default
        const signature = await signL1Action({
          wallet: walletAdapter,
          action,
          nonce,
          isTestnet: false,
          // vaultAddress omitted - SDK defaults to undefined internally
          // expiresAfter omitted - SDK defaults to undefined internally
        });

        console.log('SDK signature:', signature);
        console.log('Signature should be for address:', walletAddress);

        // Submit to Hyperliquid API
        // CRITICAL: Python SDK ALWAYS includes vaultAddress and expiresAfter (even when None)
        // This tells Hyperliquid backend exactly what to use in hash calculation
        const requestBody = {
          action,
          nonce,
          signature,
          vaultAddress: null,  // Must match Python SDK: None -> JSON null
          expiresAfter: null,  // Must match Python SDK: None -> JSON null
        };

        const requestBodyString = JSON.stringify(requestBody);
        console.log('Placing order:', requestBodyString);
        console.log('Request body length:', requestBodyString.length);
        console.log('API URL:', API_URL);

        const response = await fetch(`${API_URL}/exchange`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: requestBodyString,
        });

        const result = await response.json();
        console.log('Order response:', JSON.stringify(result, null, 2));

        if (result.status !== 'ok') {
          const errorMsg = result.response?.data?.statuses?.[0]?.error || result.response || 'Order failed';
          console.error('Order failed:', errorMsg);
          throw new Error(errorMsg);
        }

        // Refresh orders
        const orders = await getOpenOrders(walletAddress);
        setOpenOrders(orders);

        return result;
      } catch (err) {
        const message = err instanceof Error ? err.message : 'Order failed';
        setError(message);
        throw err;
      } finally {
        setLoading(false);
      }
    },
    [walletAddress, walletAdapter, roundToTickSize]
  );

  // Cancel an order
  const cancelOrder = useCallback(
    async (coin: string, orderId: number) => {
      if (!walletAddress || !walletAdapter) {
        throw new Error('Wallet not connected');
      }

      setLoading(true);
      setError(null);

      try {
        const assetIndex = await getAssetIndex(coin);
        const nonce = Date.now();

        const action = {
          type: 'cancel',
          cancels: [{ a: assetIndex, o: orderId }],
        };

        // Sign using SDK
        const signature = await signL1Action({
          wallet: walletAdapter,
          action,
          nonce,
          isTestnet: false,
        });

        const response = await fetch(`${API_URL}/exchange`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            action,
            nonce,
            signature,
          }),
        });

        const result = await response.json();

        if (result.status !== 'ok') {
          throw new Error('Cancel failed');
        }

        // Refresh orders
        const orders = await getOpenOrders(walletAddress);
        setOpenOrders(orders);

        return result;
      } catch (err) {
        const message = err instanceof Error ? err.message : 'Cancel failed';
        setError(message);
        throw err;
      } finally {
        setLoading(false);
      }
    },
    [walletAddress, walletAdapter]
  );

  // Cancel all orders
  const cancelAllOrders = useCallback(async () => {
    if (!walletAddress) return;

    for (const order of openOrders) {
      await cancelOrder(order.coin, order.oid);
    }
  }, [walletAddress, openOrders, cancelOrder]);

  // Get current price for a coin
  const getPrice = useCallback(
    (coin: string) => {
      return prices[coin] ? parseFloat(prices[coin]) : null;
    },
    [prices]
  );

  // Get market info for a coin
  const getMarketInfo = useCallback(
    (coin: string) => {
      return markets.find((m) => m.name === coin);
    },
    [markets]
  );

  // Refresh orderbook
  const refreshOrderbook = useCallback(async () => {
    try {
      const book = await getL2Book(selectedCoin);
      if (book && book.levels && book.levels.length >= 2) {
        setOrderbook({
          bids: book.levels[0].map((l: { px: string; sz: string }) => ({ px: l.px, sz: l.sz })),
          asks: book.levels[1].map((l: { px: string; sz: string }) => ({ px: l.px, sz: l.sz })),
        });
      }
    } catch (err) {
      console.error('Error refreshing orderbook:', err);
    }
  }, [selectedCoin]);

  // Withdraw USDC from trading margin to wallet (on Hyperliquid L1)
  const withdraw = useCallback(
    async (amount: string) => {
      if (!walletAddress || !signTypedData) {
        throw new Error('Wallet not connected');
      }

      setLoading(true);
      setError(null);

      try {
        const nonce = Date.now();

        // Sign the withdraw message directly (NOT JSON stringified)
        const signature = await signTypedData({
          domain: HYPERLIQUID_USER_DOMAIN,
          types: {
            'HyperliquidTransaction:Withdraw': [
              { name: 'hyperliquidChain', type: 'string' },
              { name: 'destination', type: 'string' },
              { name: 'amount', type: 'string' },
              { name: 'time', type: 'uint64' },
            ],
          },
          primaryType: 'HyperliquidTransaction:Withdraw' as const,
          message: {
            hyperliquidChain: 'Mainnet',
            destination: walletAddress,
            amount,
            time: BigInt(nonce),
          },
        });

        // Action for API request
        const action = {
          type: 'withdraw3',
          hyperliquidChain: 'Mainnet',
          signatureChainId: '0x66eee',
          amount,
          time: nonce,
          destination: walletAddress,
        };

        const response = await fetch(`${API_URL}/exchange`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            action,
            nonce,
            signature: {
              r: signature.slice(0, 66),
              s: '0x' + signature.slice(66, 130),
              v: parseInt(signature.slice(130, 132), 16),
            },
          }),
        });

        const responseText = await response.text();
        console.log('Withdraw response:', responseText);

        let result;
        try {
          result = JSON.parse(responseText);
        } catch {
          throw new Error(`API Error: ${responseText}`);
        }

        if (result.status !== 'ok') {
          throw new Error(result.response?.data || 'Withdraw failed');
        }

        // Refresh account state
        const state = await getAccountState(walletAddress);
        setAccountState(state);

        return result;
      } catch (err) {
        const message = err instanceof Error ? err.message : 'Withdraw failed';
        setError(message);
        throw err;
      } finally {
        setLoading(false);
      }
    },
    [walletAddress, signTypedData]
  );

  // Transfer USDC between spot and perp (internal transfer within Hyperliquid)
  const spotTransfer = useCallback(
    async (amount: string, toPerp: boolean) => {
      if (!walletAddress || !signTypedData) {
        throw new Error('Wallet not connected');
      }

      setLoading(true);
      setError(null);

      try {
        // Log both perp and spot balances before transfer
        const [perpState, spotState] = await Promise.all([
          getAccountState(walletAddress),
          getSpotBalance(walletAddress)
        ]);
        console.log('Perp account state:', JSON.stringify(perpState, null, 2));
        console.log('Spot balance:', JSON.stringify(spotState, null, 2));

        const nonce = Date.now();

        // Sign the usdClassTransfer message directly (NOT JSON stringified)
        const signature = await signTypedData({
          domain: HYPERLIQUID_USER_DOMAIN,
          types: {
            'HyperliquidTransaction:UsdClassTransfer': [
              { name: 'hyperliquidChain', type: 'string' },
              { name: 'amount', type: 'string' },
              { name: 'toPerp', type: 'bool' },
              { name: 'nonce', type: 'uint64' },
            ],
          },
          primaryType: 'HyperliquidTransaction:UsdClassTransfer' as const,
          message: {
            hyperliquidChain: 'Mainnet',
            amount,
            toPerp,
            nonce: BigInt(nonce),
          },
        });

        // Action for API request
        const action = {
          type: 'usdClassTransfer',
          hyperliquidChain: 'Mainnet',
          signatureChainId: '0x66eee',
          amount,
          toPerp,
          nonce,
        };

        // Parse signature components
        const r = signature.slice(0, 66);
        const s = '0x' + signature.slice(66, 130);
        const v = parseInt(signature.slice(130, 132), 16);

        const requestBody = {
          action,
          nonce,
          signature: { r, s, v },
        };

        console.log('Sending usdClassTransfer to Hyperliquid:', JSON.stringify(requestBody, null, 2));

        const response = await fetch(`${API_URL}/exchange`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(requestBody),
        });

        // Get raw text first to handle non-JSON responses
        const responseText = await response.text();
        console.log('Hyperliquid response:', responseText);

        let result;
        try {
          result = JSON.parse(responseText);
        } catch {
          throw new Error(`API Error: ${responseText}`);
        }

        if (result.status !== 'ok') {
          throw new Error(result.response?.data || result.response || 'Transfer failed');
        }

        // Refresh account state
        const state = await getAccountState(walletAddress);
        setAccountState(state);

        return result;
      } catch (err) {
        const message = err instanceof Error ? err.message : 'Transfer failed';
        setError(message);
        throw err;
      } finally {
        setLoading(false);
      }
    },
    [walletAddress, signTypedData]
  );

  // Send USDC to another address on Hyperliquid L1 (spotSend)
  // This transfers USDC within Hyperliquid's spot system
  const spotSend = useCallback(
    async (destinationAddress: string, amount: string) => {
      if (!walletAddress || !signTypedData) {
        throw new Error('Wallet not connected');
      }

      setLoading(true);
      setError(null);

      try {
        const nonce = Date.now();

        // Sign the spotSend message
        const signature = await signTypedData({
          domain: HYPERLIQUID_USER_DOMAIN,
          types: {
            'HyperliquidTransaction:SpotSend': [
              { name: 'hyperliquidChain', type: 'string' },
              { name: 'destination', type: 'string' },
              { name: 'token', type: 'string' },
              { name: 'amount', type: 'string' },
              { name: 'time', type: 'uint64' },
            ],
          },
          primaryType: 'HyperliquidTransaction:SpotSend' as const,
          message: {
            hyperliquidChain: 'Mainnet',
            destination: destinationAddress.toLowerCase(),
            token: 'USDC:0',
            amount,
            time: BigInt(nonce),
          },
        });

        // Action for API request
        const action = {
          type: 'spotSend',
          hyperliquidChain: 'Mainnet',
          signatureChainId: '0x66eee',
          destination: destinationAddress.toLowerCase(),
          token: 'USDC:0',
          amount,
          time: nonce,
        };

        // Parse signature components
        const r = signature.slice(0, 66);
        const s = '0x' + signature.slice(66, 130);
        const v = parseInt(signature.slice(130, 132), 16);

        const requestBody = {
          action,
          nonce,
          signature: { r, s, v },
        };

        console.log('Sending spotSend to Hyperliquid:', JSON.stringify(requestBody, null, 2));

        const response = await fetch(`${API_URL}/exchange`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(requestBody),
        });

        const responseText = await response.text();
        console.log('SpotSend response:', responseText);

        let result;
        try {
          result = JSON.parse(responseText);
        } catch {
          throw new Error(`API Error: ${responseText}`);
        }

        if (result.status !== 'ok') {
          throw new Error(result.response?.data || result.response || 'SpotSend failed');
        }

        // Refresh account state
        const state = await getAccountState(walletAddress);
        setAccountState(state);

        return result;
      } catch (err) {
        const message = err instanceof Error ? err.message : 'SpotSend failed';
        setError(message);
        throw err;
      } finally {
        setLoading(false);
      }
    },
    [walletAddress, signTypedData]
  );

  // Send USDC from EOA signer to external Arbitrum address
  // This is for withdrawing from the trading wallet to user's personal wallet
  const sendUSDC = useCallback(
    async (destinationAddress: string, amount: string) => {
      if (!alchemySigner || !walletAddress) {
        throw new Error('Wallet not connected');
      }

      setLoading(true);
      setError(null);

      try {
        // USDC contract on Arbitrum One
        const USDC_ADDRESS = '0xaf88d065e77c8cC2239327C5EDb3A432268e5831';

        // Import viem utilities
        const { createWalletClient, http, encodeFunctionData, parseUnits } = await import('viem');
        const { arbitrum } = await import('viem/chains');

        // Get the viem account from Alchemy signer
        const viemAccount = alchemySigner.toViemAccount();

        // Create wallet client for Arbitrum
        const walletClient = createWalletClient({
          account: viemAccount,
          chain: arbitrum,
          transport: http(),
        });

        // ERC20 transfer ABI
        const ERC20_ABI = [
          {
            name: 'transfer',
            type: 'function',
            inputs: [
              { name: 'to', type: 'address' },
              { name: 'amount', type: 'uint256' },
            ],
            outputs: [{ type: 'bool' }],
          },
        ] as const;

        // Parse amount to USDC decimals (6)
        const amountInUnits = parseUnits(amount, 6);

        // Encode the transfer function call
        const data = encodeFunctionData({
          abi: ERC20_ABI,
          functionName: 'transfer',
          args: [destinationAddress as `0x${string}`, amountInUnits],
        });

        console.log(`Sending ${amount} USDC to ${destinationAddress}`);
        console.log('From address:', viemAccount.address);

        // Send the transaction
        const hash = await walletClient.sendTransaction({
          account: viemAccount,
          to: USDC_ADDRESS as `0x${string}`,
          data,
        });

        console.log('Transaction hash:', hash);

        return { hash };
      } catch (err) {
        const message = err instanceof Error ? err.message : 'USDC transfer failed';
        setError(message);
        throw err;
      } finally {
        setLoading(false);
      }
    },
    [alchemySigner, walletAddress]
  );

  // Get USDC balance on Arbitrum for the EOA signer
  const getArbitrumUSDCBalance = useCallback(
    async (): Promise<string> => {
      if (!walletAddress) {
        return '0';
      }

      try {
        const USDC_ADDRESS = '0xaf88d065e77c8cC2239327C5EDb3A432268e5831';

        const { createPublicClient, http, formatUnits } = await import('viem');
        const { arbitrum } = await import('viem/chains');

        const publicClient = createPublicClient({
          chain: arbitrum,
          transport: http(),
        });

        const ERC20_ABI = [
          {
            name: 'balanceOf',
            type: 'function',
            inputs: [{ name: 'account', type: 'address' }],
            outputs: [{ type: 'uint256' }],
          },
        ] as const;

        const balance = await publicClient.readContract({
          address: USDC_ADDRESS as `0x${string}`,
          abi: ERC20_ABI,
          functionName: 'balanceOf',
          args: [walletAddress as `0x${string}`],
        }) as bigint;

        return formatUnits(balance, 6);
      } catch (err) {
        console.error('Failed to get Arbitrum USDC balance:', err);
        return '0';
      }
    },
    [walletAddress]
  );

  return {
    // State
    prices,
    markets,
    accountState,
    openOrders,
    orderbook,
    selectedCoin,
    loading,
    error,

    // Actions
    setSelectedCoin,
    placeOrder,
    cancelOrder,
    cancelAllOrders,
    refreshOrderbook,
    withdraw,
    spotTransfer,
    spotSend,              // Send USDC to another address on Hyperliquid L1
    sendUSDC,              // Send USDC to external address on Arbitrum
    getArbitrumUSDCBalance, // Get USDC balance on Arbitrum

    // Helpers
    getPrice,
    getMarketInfo,
  };
}
