// Manual Trading - Orderbook and Order Form (the Alchemy desk)
// Direct trading interface for Hyperliquid perpetuals, signed in the browser
// by the member's Alchemy signer.
//
// REDESIGN: the logic below is unchanged. The desk is built from the same
// trading kit as the Privy desk (./bot/): market bar, chart, order book,
// order form, positions and a funds sheet. The mock build never mounts this
// desk (it has no Alchemy signer; App shows PrivyManualTrading instead).
import { useState, useCallback, useMemo, useId } from 'react';
import { useHyperliquid } from '../hooks/useHyperliquid';
import { useAuth } from '../contexts/AuthContext';
import { useSigner, useSignerStatus } from '@account-kit/react';
import { HyperliquidChart } from './HyperliquidChart';
import { MOCK_MODE } from '../mocks/mode';
import {
  AssetLogo, AssetWatermark, Button, Card, ChoiceCards, Field, Icon, IconButton, Mark, NightPanel, Page, PageHeader, Panel, ReadMore,
  Segmented, Sheet, StateLabel, Switch, TextInput,
} from '../redesign/ui';
import { COIN_NAMES } from './bot/calls';
import { price as fmtPrice, qty, shortAddress, signedUsd, usd } from './bot/format';
import { MarketBar, TarotGuidance } from './bot/MarketBar';
import { OrderBook } from './bot/OrderBook';
import { AmountInput, ChoiceRow, CopyButton, Notice, TransferIcon, useMediaQuery } from './bot/ui';

const PRIORITY = ['BTC', 'ETH', 'SOL', 'ARB', 'DOGE', 'AVAX', 'LINK', 'OP', 'HYPE'];
const LEVERAGES = [1, 5, 10, 20, 50];
const PRESETS = [50, 100, 250, 500, 1000];
type FundsAction = 'withdraw' | 'toPerp' | 'toSpot' | 'sendHL' | 'sendExternal';

// TODO(redesign): the mock build answers no signing request. If this desk is
// ever mounted there, nothing may reach https://api.hyperliquid.xyz/exchange.
const MOCK_REFUSAL = 'The redesign build does not send orders or transfers from this desk.';

export function ManualTrading() {
  // signerAddress = EOA for Hyperliquid trading (also displayed in UI)
  const { signerAddress, isAuthenticated } = useAuth();
  const alchemySigner = useSigner();
  const signerStatus = useSignerStatus(); // Get signer authentication status

  // Check if signer is actually ready to use
  // Only pass signer to useHyperliquid if it's authenticated
  // Note: signerAddress being set means the signer worked at least once (address was discovered)
  const isSignerReady = useMemo(() => {
    // Must have a signer object
    if (!alchemySigner) return false;
    // Must be authenticated via our auth context
    if (!isAuthenticated) return false;
    // Must have a signerAddress (discovered EOA) - this proves the signer worked
    if (!signerAddress) return false;
    // signerStatus.isConnected should also be true
    if (!signerStatus.isConnected) return false;
    return true;
  }, [alchemySigner, isAuthenticated, signerStatus.isConnected, signerAddress]);

  const {
    accountState,
    openOrders,
    orderbook,
    selectedCoin,
    loading,
    error,
    markets, // All available perps from Hyperliquid API
    setSelectedCoin,
    placeOrder,
    cancelOrder,
    cancelAllOrders,
    getPrice,
    getMarketInfo,
    withdraw,
    spotTransfer,
    spotSend,
    sendUSDC,
    getArbitrumUSDCBalance,
  } = useHyperliquid(signerAddress, isSignerReady ? alchemySigner : undefined); // Use EOA signer only if ready

  // Display the EOA signer address (same address used for trading)
  const displayAddress = signerAddress;

  // Order form state
  const [orderSide, setOrderSide] = useState<'buy' | 'sell'>('buy');
  const [orderType, setOrderType] = useState<'limit' | 'market'>('limit');
  const [price, setPrice] = useState('');
  const [size, setSize] = useState('');
  const [leverage, setLeverage] = useState(10);
  const [reduceOnly, setReduceOnly] = useState(false);
  const [orderError, setOrderError] = useState<string | null>(null);
  const [orderSuccess, setOrderSuccess] = useState<string | null>(null);

  // Withdraw/Transfer state
  const [showFundsModal, setShowFundsModal] = useState(false);
  const [fundsAction, setFundsAction] = useState<FundsAction>('toPerp');
  const [fundsAmount, setFundsAmount] = useState('');
  const [fundsDestination, setFundsDestination] = useState(''); // External address for sendExternal
  const [arbUsdcBalance, setArbUsdcBalance] = useState<string>('0'); // USDC balance on Arbitrum
  const [fundsError, setFundsError] = useState<string | null>(null);
  const [fundsSuccess, setFundsSuccess] = useState<string | null>(null);

  const priceId = useId();
  const sizeId = useId();
  const amountId = useId();
  const destinationId = useId();
  const phone = useMediaQuery('(max-width: 767px)');
  const wide = useMediaQuery('(min-width: 1280px)');

  // Calculate notional value
  const notionalValue = useMemo(() => {
    const priceNum = orderType === 'market' ? getPrice(selectedCoin) : parseFloat(price);
    const sizeNum = parseFloat(size);
    if (!priceNum || !sizeNum || isNaN(priceNum) || isNaN(sizeNum)) return 0;
    return priceNum * sizeNum;
  }, [price, size, orderType, selectedCoin, getPrice]);

  // Get current position for selected coin
  const currentPosition = useMemo(() => {
    if (!accountState?.assetPositions) return null;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    return accountState.assetPositions.find((p: any) => p.position.coin === selectedCoin);
  }, [accountState, selectedCoin]);

  // Handle order submission
  const handleSubmitOrder = useCallback(async () => {
    setOrderError(null);
    setOrderSuccess(null);

    if (MOCK_MODE) {
      setOrderError(MOCK_REFUSAL);
      return;
    }

    if (!signerAddress) {
      setOrderError('Please connect your wallet first');
      return;
    }

    if (!isSignerReady) {
      setOrderError('Signer not ready. Please wait for authentication to complete.');
      return;
    }

    const currentPrice = getPrice(selectedCoin);
    const orderPrice = orderType === 'market' ? currentPrice?.toString() || '0' : price;

    if (!orderPrice || parseFloat(orderPrice) <= 0) {
      setOrderError('Invalid price');
      return;
    }

    if (!size || parseFloat(size) <= 0) {
      setOrderError('Invalid size');
      return;
    }

    try {
      await placeOrder({
        coin: selectedCoin,
        isBuy: orderSide === 'buy',
        price: orderPrice,
        size,
        reduceOnly,
        orderType,
        timeInForce: 'Gtc',
      });

      setOrderSuccess(`${orderSide === 'buy' ? 'Buy' : 'Sell'} order placed.`);
      setSize('');
      if (orderType === 'limit') setPrice('');
    } catch (err) {
      setOrderError(err instanceof Error ? err.message : 'Order failed');
    }
  }, [signerAddress, isSignerReady, selectedCoin, orderSide, orderType, price, size, reduceOnly, placeOrder, getPrice]);

  // Handle close position (market or limit)
  const handleClosePosition = useCallback(async (closeType: 'market' | 'limit') => {
    setOrderError(null);
    setOrderSuccess(null);

    if (MOCK_MODE) {
      setOrderError(MOCK_REFUSAL);
      return;
    }

    if (!currentPosition || !signerAddress) {
      setOrderError('No position to close');
      return;
    }

    const positionSize = parseFloat(currentPosition.position.szi);
    if (positionSize === 0) {
      setOrderError('Position size is zero');
      return;
    }

    const isLong = positionSize > 0;
    const closeSize = Math.abs(positionSize).toString();

    try {
      let closePrice: string;

      if (closeType === 'market') {
        // For market orders, use aggressive pricing with slippage to ensure fill
        const currentPrice = getPrice(selectedCoin);
        if (!currentPrice) {
          setOrderError('Cannot get current price');
          return;
        }

        // Add 5% slippage in the direction that ensures fill (matches Python SDK DEFAULT_SLIPPAGE)
        // Close long (sell) = use price 5% lower
        // Close short (buy) = use price 5% higher
        const slippage = 0.05; // 5% - matches Python SDK DEFAULT_SLIPPAGE
        const slippagePrice = isLong
          ? currentPrice * (1 - slippage)  // Sell lower to fill
          : currentPrice * (1 + slippage); // Buy higher to fill

        closePrice = slippagePrice.toString();
      } else {
        // For limit orders, use the entered price
        closePrice = price;
        if (!closePrice || parseFloat(closePrice) <= 0) {
          setOrderError('Please enter a valid limit price');
          return;
        }
      }

      await placeOrder({
        coin: selectedCoin,
        isBuy: !isLong, // Close long = sell, close short = buy
        price: closePrice,
        size: closeSize,
        reduceOnly: true, // Always reduce-only when closing
        orderType: closeType,
        timeInForce: 'Gtc',
      });

      setOrderSuccess(`Position closed with a ${closeType} order.`);
      setSize('');
      setPrice('');
    } catch (err) {
      setOrderError(err instanceof Error ? err.message : 'Failed to close position');
    }
  }, [currentPosition, signerAddress, selectedCoin, price, placeOrder, getPrice]);

  // Set price from orderbook
  const setOrderbookPrice = useCallback((px: string) => {
    setPrice(px);
    setOrderType('limit');
  }, []);

  // Fetch Arbitrum USDC balance when needed
  const refreshArbBalance = useCallback(async () => {
    if (isSignerReady && getArbitrumUSDCBalance) {
      const balance = await getArbitrumUSDCBalance();
      setArbUsdcBalance(balance);
    }
  }, [isSignerReady, getArbitrumUSDCBalance]);

  // Handle funds action (withdraw/transfer)
  const handleFundsAction = useCallback(async () => {
    setFundsError(null);
    setFundsSuccess(null);

    if (MOCK_MODE) {
      setFundsError(MOCK_REFUSAL);
      return;
    }

    if (!isSignerReady) {
      setFundsError('Signer not ready. Please wait for authentication to complete.');
      return;
    }

    if (!fundsAmount || parseFloat(fundsAmount) <= 0) {
      setFundsError('Please enter a valid amount');
      return;
    }

    try {
      if (fundsAction === 'withdraw') {
        await withdraw(fundsAmount);
        setFundsSuccess(`Withdrew $${fundsAmount} USDC to your wallet on Arbitrum.`);
        // Refresh Arbitrum balance after withdrawal
        setTimeout(() => refreshArbBalance(), 2000);
      } else if (fundsAction === 'toPerp') {
        await spotTransfer(fundsAmount, true);
        setFundsSuccess(`Moved $${fundsAmount} to Perps.`);
      } else if (fundsAction === 'toSpot') {
        await spotTransfer(fundsAmount, false);
        setFundsSuccess(`Moved $${fundsAmount} to Spot.`);
      } else if (fundsAction === 'sendHL') {
        // Send USDC to another address on Hyperliquid L1
        if (!fundsDestination || !fundsDestination.startsWith('0x') || fundsDestination.length !== 42) {
          setFundsError('Please enter a valid address (0x...)');
          return;
        }
        await spotSend(fundsDestination, fundsAmount);
        setFundsSuccess(`Sent $${fundsAmount} USDC on Hyperliquid L1 to ${fundsDestination.slice(0, 6)}…${fundsDestination.slice(-4)}.`);
        setFundsDestination('');
      } else if (fundsAction === 'sendExternal') {
        // Send USDC from Arbitrum to external address
        if (!fundsDestination || !fundsDestination.startsWith('0x') || fundsDestination.length !== 42) {
          setFundsError('Please enter a valid Arbitrum address (0x...)');
          return;
        }
        const result = await sendUSDC(fundsDestination, fundsAmount);
        setFundsSuccess(`Sent $${fundsAmount} USDC on Arbitrum to ${fundsDestination.slice(0, 6)}…${fundsDestination.slice(-4)}. Transaction ${result.hash.slice(0, 10)}…`);
        setFundsDestination('');
        // Refresh balance after send
        setTimeout(() => refreshArbBalance(), 2000);
      }
      setFundsAmount('');
    } catch (err) {
      setFundsError(err instanceof Error ? err.message : 'Action failed');
    }
  }, [isSignerReady, fundsAction, fundsAmount, fundsDestination, withdraw, spotTransfer, spotSend, sendUSDC, refreshArbBalance]);

  // Get all available perps from Hyperliquid API
  // Priority coins shown first, then rest alphabetically
  const allCoins = useMemo(() => {
    const priorityCoins = PRIORITY;

    if (markets.length === 0) {
      // Fallback while loading
      return priorityCoins;
    }

    // Get all coin names from API
    const apiCoins = markets.map(m => m.name);

    // Sort: priority coins first, then rest alphabetically
    const prioritySet = new Set(priorityCoins);
    const otherCoins = apiCoins.filter(c => !prioritySet.has(c)).sort();

    return [...priorityCoins.filter(c => apiCoins.includes(c)), ...otherCoins];
  }, [markets]);

  const currentPrice = getPrice(selectedCoin);
  const marketInfo = getMarketInfo(selectedCoin);
  const positionSize = currentPosition ? parseFloat(currentPosition.position.szi) : 0;
  const hasPosition = !!currentPosition && positionSize !== 0;
  const coinOrders = openOrders.filter(o => o.coin === selectedCoin);
  const sizeNum = parseFloat(size);
  const destinationNeeded = fundsAction === 'sendExternal' || fundsAction === 'sendHL';

  const fundsLabel: Record<FundsAction, string> = {
    toPerp: 'Move to Perps',
    toSpot: 'Move to Spot',
    withdraw: 'Withdraw to Arbitrum',
    sendHL: 'Send on Hyperliquid',
    sendExternal: 'Send on Arbitrum',
  };

  return (
    <Page wide>
      {/* The selected market's mark, faded, behind the page's header. */}
      <div className="relative isolate">
        <AssetWatermark symbol={selectedCoin} className="right-[150px] top-1/2 -mt-[86px] hidden size-[172px] translate-y-0 xl:block" />
        <PageHeader
          className="relative"
          title="Trade"
          lead="Limit and market orders on Hyperliquid, signed by your own wallet."
          aside={
            displayAddress ? (
              <div className="flex flex-col items-start gap-2 md:items-end">
                <p className="flex items-center gap-0.5 text-[14px] text-ink-muted">
                  <span className="mr-1 font-semibold">Your wallet</span>
                  <code title={displayAddress}>{shortAddress(displayAddress)}</code>
                  <CopyButton text={displayAddress} />
                </p>
                <Button variant="quiet" onClick={() => setShowFundsModal(true)}>
                  <TransferIcon />
                  Move funds
                </Button>
              </div>
            ) : (
              <Notice tone="error">Connect your wallet to trade.</Notice>
            )
          }
        />
      </div>

      {error && <Notice tone="error">{error}</Notice>}

      <div className="flex flex-col gap-6">
        <MarketBar universe={allCoins} favorites={PRIORITY} selected={selectedCoin} onSelect={setSelectedCoin} priceOf={getPrice} showAll />

        <div className="flex flex-col gap-6 xl:grid xl:grid-cols-[minmax(0,1fr)_360px] xl:items-start">
          <div className="contents xl:flex xl:min-w-0 xl:flex-col xl:gap-6">
            <Panel className="order-1 flex min-w-0 flex-col gap-4 p-4 md:p-6">
              <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1 px-1">
                <AssetLogo symbol={selectedCoin} size={34} className="text-ink-2" />
                <h2 className="font-display text-[40px] leading-none text-ink md:text-[48px]">{selectedCoin}</h2>
                <span className="pt-2 text-[15px] text-ink-muted max-sm:basis-full max-sm:pt-0">
                  {COIN_NAMES[selectedCoin] ?? `${selectedCoin}-USD`}
                  {marketInfo ? ` · up to ${marketInfo.maxLeverage}× leverage` : ''}
                </span>
              </div>
              <div className="min-w-0 overflow-hidden rounded-[18px]">
                <HyperliquidChart key={selectedCoin} symbol={selectedCoin} height={phone ? 320 : wide ? 440 : 400} interval="15m" bare />
              </div>
            </Panel>

            {/* Position and open orders for the selected market */}
            <NightPanel className="order-3 p-5 sm:p-7">
              <div className="flex flex-col gap-8">
                <section aria-label={`Your ${selectedCoin} position`} className="flex flex-col gap-5">
                  <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
                    <h2 className="font-display text-[26px] leading-none text-night-ink md:text-[30px]">Position</h2>
                    {hasPosition && (
                      <StateLabel kind={positionSize >= 0 ? 'up' : 'down'} tone="night">
                        {positionSize >= 0 ? 'Long' : 'Short'}
                      </StateLabel>
                    )}
                  </div>
                  {hasPosition ? (
                    <>
                      <dl className="grid grid-cols-2 gap-x-6 gap-y-4 sm:grid-cols-5">
                        {[
                          { label: 'Size', value: `${qty(positionSize)} ${selectedCoin}` },
                          { label: 'Entry', value: fmtPrice(parseFloat(currentPosition.position.entryPx)) },
                          { label: 'Mark', value: fmtPrice(currentPrice) },
                          { label: 'Liquidation', value: currentPosition.position.liquidationPx ? fmtPrice(parseFloat(currentPosition.position.liquidationPx)) : '—' },
                        ].map(f => (
                          <div key={f.label} className="flex min-w-0 flex-col gap-1">
                            <dt className="text-[13.5px] text-night-muted">{f.label}</dt>
                            <dd className="truncate text-[16px] tabular-nums text-night-ink-2">{f.value}</dd>
                          </div>
                        ))}
                        <div className="flex min-w-0 flex-col gap-1">
                          <dt className="text-[13.5px] text-night-muted">Profit</dt>
                          <dd className={`text-[17px] font-semibold tabular-nums ${parseFloat(currentPosition.position.unrealizedPnl) >= 0 ? 'text-gold-bright' : 'text-rose-bright'}`}>
                            {signedUsd(parseFloat(currentPosition.position.unrealizedPnl))}
                          </dd>
                        </div>
                      </dl>
                      <div className="flex flex-wrap gap-2">
                        <Button variant="night" onClick={() => handleClosePosition('market')} disabled={loading}>
                          Close at market
                        </Button>
                        <Button variant="textNight" onClick={() => handleClosePosition('limit')} disabled={loading}>
                          Close at the limit price
                        </Button>
                      </div>
                    </>
                  ) : (
                    <p className="text-[16px] text-night-ink-2">No {selectedCoin} position.</p>
                  )}
                </section>

                <section aria-label={`Open ${selectedCoin} orders`} className="flex flex-col gap-4">
                  <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
                    <h2 className="font-display text-[26px] leading-none text-night-ink md:text-[30px]">
                      Open orders <span className="text-[18px] tabular-nums text-night-muted">{coinOrders.length}</span>
                    </h2>
                    {coinOrders.length > 0 && (
                      <Button variant="textNight" onClick={cancelAllOrders} disabled={loading}>Cancel all</Button>
                    )}
                  </div>
                  {coinOrders.length > 0 ? (
                    <ul className="flex flex-col gap-2">
                      {coinOrders.map((order) => (
                        <li key={order.oid} className="flex items-center justify-between gap-4 rounded-[14px] bg-night-2 px-4 py-3">
                          <StateLabel kind={order.side === 'B' ? 'up' : 'down'} tone="night" className="text-[15px]">
                            {order.side === 'B' ? 'Long' : 'Short'}
                          </StateLabel>
                          <span className="flex-1 text-[15px] tabular-nums text-night-ink-2">
                            {qty(parseFloat(order.sz))} at {fmtPrice(parseFloat(order.limitPx))}
                          </span>
                          <IconButton icon="close" label="Cancel this order" tone="night" onClick={() => cancelOrder(order.coin, order.oid)} disabled={loading} />
                        </li>
                      ))}
                    </ul>
                  ) : (
                    <p className="text-[16px] text-night-ink-2">No open orders.</p>
                  )}
                </section>
              </div>
            </NightPanel>

            {/* Account */}
            <Card className="order-5 flex flex-col gap-5">
              <div className="flex items-center justify-between gap-4">
                <h2 className="font-display text-[26px] leading-none text-ink md:text-[30px]">Account</h2>
                {displayAddress && (
                  <a href="https://app.hyperliquid.xyz/trade" target="_blank" rel="noopener noreferrer" className="inline-flex min-h-11 items-center gap-1.5 text-[15px] font-semibold text-violet-ink hover:text-violet-deep">
                    Hyperliquid
                    <Icon name="arrowUpRight" size={18} />
                  </a>
                )}
              </div>
              {accountState ? (
                <dl className="grid grid-cols-2 gap-x-6 gap-y-4 sm:grid-cols-3">
                  {[
                    { label: 'Account value', value: usd(parseFloat(accountState.marginSummary.accountValue)) },
                    { label: 'Available', value: usd(parseFloat(accountState.withdrawable || accountState.marginSummary.withdrawable || '0')) },
                    { label: 'Margin used', value: usd(parseFloat(accountState.marginSummary.totalMarginUsed)) },
                  ].map(f => (
                    <div key={f.label} className="flex flex-col gap-1.5">
                      <dt className="text-[14px] font-semibold text-ink-muted">{f.label}</dt>
                      <dd className="text-[24px] font-semibold leading-none tabular-nums text-ink">{f.value}</dd>
                    </div>
                  ))}
                </dl>
              ) : displayAddress ? (
                <div aria-hidden="true" className="grid grid-cols-3 gap-6">
                  {[0, 1, 2].map(i => (
                    <div key={i} className="flex flex-col gap-2">
                      <span className="h-3.5 w-20 animate-skeleton rounded-[8px] bg-haze" />
                      <span className="h-6 w-24 animate-skeleton rounded-[8px] bg-haze" />
                    </div>
                  ))}
                </div>
              ) : (
                <p className="text-[16px] text-ink-2">Connect your wallet to see your account.</p>
              )}
            </Card>
          </div>

          <div className="contents xl:flex xl:min-w-0 xl:flex-col xl:gap-6">
            {/* The order form */}
            <Card className="order-2 flex flex-col gap-6">
              <div className="flex items-center justify-between gap-4">
                <h2 className="font-display text-[26px] leading-none text-ink md:text-[30px]">Order</h2>
                <span className="flex items-center gap-2 text-[15px] font-semibold text-ink-2">
                  <AssetLogo symbol={selectedCoin} size={18} />
                  {selectedCoin}
                </span>
              </div>
              <div className="flex flex-wrap gap-3">
                <Segmented
                  label="Side"
                  value={orderSide}
                  onChange={setOrderSide}
                  options={[
                    { value: 'buy', label: <><Mark kind="up" />Long</> },
                    { value: 'sell', label: <><Mark kind="down" />Short</> },
                  ]}
                />
                <Segmented
                  label="Order type"
                  value={orderType}
                  onChange={setOrderType}
                  options={[
                    { value: 'limit', label: 'Limit' },
                    { value: 'market', label: 'Market' },
                  ]}
                />
              </div>

              {orderType === 'limit' && (
                <Field label="Price" htmlFor={priceId} hint="Pick a row in the order book to use its price.">
                  <AmountInput id={priceId} value={price} onChange={setPrice} unit="USD" placeholder={currentPrice?.toFixed(2) || '0.00'} />
                </Field>
              )}

              <div className="flex flex-col gap-3">
                <Field label="Size" htmlFor={sizeId}>
                  <AmountInput id={sizeId} value={size} onChange={setSize} prefix={null} unit={selectedCoin} placeholder="0.00" />
                </Field>
                <div className="grid grid-cols-5 gap-1.5" role="group" aria-label="Quick sizes in dollars">
                  {PRESETS.map(p => (
                    <Button
                      key={p}
                      variant="quiet"
                      disabled={!currentPrice}
                      onClick={() => currentPrice && setSize((p / currentPrice).toFixed(5))}
                      className="px-0 tabular-nums"
                    >
                      ${p.toLocaleString('en-US')}
                    </Button>
                  ))}
                </div>
              </div>

              <div className="flex flex-col gap-2">
                <span className="text-[15px] font-semibold text-ink">Leverage</span>
                <ChoiceRow
                  label="Leverage"
                  value={String(leverage)}
                  onChange={v => setLeverage(Number(v))}
                  options={LEVERAGES.map(l => ({ value: String(l), label: `${l}×` }))}
                />
              </div>

              {/* The order in one line, before it is placed */}
              <div className="flex flex-col gap-1 rounded-[14px] bg-mist px-4 py-3 text-[15px] leading-relaxed text-ink-2">
                {sizeNum > 0 ? (
                  <p>
                    {orderSide === 'buy' ? 'Long' : 'Short'} <span className="font-semibold tabular-nums text-ink">{qty(sizeNum, 5)} {selectedCoin}</span>
                    {orderType === 'limit' ? <> at <span className="font-semibold tabular-nums text-ink">{price ? fmtPrice(parseFloat(price)) : 'your price'}</span></> : ' at market'}
                    {reduceOnly ? ', reduce only.' : '.'}
                  </p>
                ) : (
                  <p>Enter a size to see your order here.</p>
                )}
                <p className="flex flex-wrap gap-x-5 tabular-nums">
                  <span>Notional <span className="font-semibold text-ink">{usd(notionalValue)}</span></span>
                  <span>Margin <span className="font-semibold text-ink">{usd(notionalValue / leverage)}</span></span>
                </p>
              </div>

              <Switch checked={reduceOnly} onChange={setReduceOnly} label="Reduce only" description="Only shrinks or closes a position. It never opens or adds." />

              {orderError && <Notice tone="error">{orderError}</Notice>}
              {orderSuccess && <Notice tone="ok">{orderSuccess}</Notice>}

              <Button size="lg" className="w-full" onClick={handleSubmitOrder} disabled={loading || !signerAddress || !isSignerReady}>
                {loading ? 'Placing…' : `${orderSide === 'buy' ? 'Long' : 'Short'} ${selectedCoin}`}
              </Button>

              <ReadMore label="How these orders work">
                <p className="text-[15px] leading-relaxed text-ink-2">
                  Your wallet signs each order in the browser and sends it to Hyperliquid. A market order is an immediate-or-cancel limit order; a limit order rests in the book until it fills or you cancel it.
                </p>
              </ReadMore>
            </Card>

            <OrderBook className="order-4" coin={selectedCoin} bids={orderbook.bids} asks={orderbook.asks} mid={currentPrice} levels={phone ? 7 : 10} onPick={setOrderbookPrice} />
          </div>
        </div>
      </div>

      <TarotGuidance />

      {/* Funds */}
      <Sheet
        open={showFundsModal}
        onClose={() => setShowFundsModal(false)}
        title="Move funds"
        size="lg"
        footer={
          <Button
            size="lg"
            onClick={handleFundsAction}
            disabled={loading || !fundsAmount || !isSignerReady || (destinationNeeded && !fundsDestination)}
            className="w-full sm:w-auto"
          >
            <TransferIcon />
            {loading ? 'Working…' : fundsLabel[fundsAction]}
          </Button>
        }
      >
        <div className="flex flex-col gap-6">
          <ChoiceCards<FundsAction>
            label="What to do"
            value={fundsAction}
            onChange={(next) => {
              setFundsAction(next);
              if (next === 'sendExternal') refreshArbBalance();
            }}
            options={[
              { value: 'toPerp', title: 'Spot to Perps', description: 'Margin for trading' },
              { value: 'toSpot', title: 'Perps to Spot', description: 'Out of trading margin' },
              { value: 'withdraw', title: 'Withdraw to Arbitrum', description: 'To your wallet on Arbitrum' },
              { value: 'sendHL', title: 'Send on Hyperliquid', description: 'From Spot to another address' },
              { value: 'sendExternal', title: 'Send on Arbitrum', description: 'From your Arbitrum wallet' },
            ]}
          />

          {displayAddress && (
            <div className="flex flex-col gap-1.5 rounded-[16px] bg-mist px-4 py-3">
              <p className="text-[14px] font-semibold text-ink-muted">Your trading wallet</p>
              <div className="flex items-center gap-1">
                <code className="min-w-0 flex-1 break-all text-[14px] text-ink-2">{displayAddress}</code>
                <CopyButton text={displayAddress} />
              </div>
              {fundsAction === 'sendExternal' && (
                <p className="text-[14px] text-ink-2">USDC on Arbitrum: <span className="font-semibold tabular-nums">{usd(parseFloat(arbUsdcBalance))}</span></p>
              )}
              {fundsAction !== 'sendExternal' && fundsAction !== 'sendHL' && (
                <p className="text-[14px] text-ink-2">
                  Deposit through the{' '}
                  <a href="https://app.hyperliquid.xyz" target="_blank" rel="noopener noreferrer" className="font-semibold text-violet-ink hover:text-violet-deep">Hyperliquid bridge</a>.
                </p>
              )}
            </div>
          )}

          {destinationNeeded && (
            <Field label={fundsAction === 'sendExternal' ? 'Destination on Arbitrum' : 'Destination on Hyperliquid'} htmlFor={destinationId}>
              <TextInput id={destinationId} value={fundsDestination} onChange={(e) => setFundsDestination(e.target.value.trim())} placeholder="0x…" autoComplete="off" spellCheck={false} className="font-mono text-[15px]" />
            </Field>
          )}

          <Field label="Amount" htmlFor={amountId}>
            <div className="flex gap-2">
              <AmountInput id={amountId} value={fundsAmount} onChange={setFundsAmount} unit="USDC" placeholder="0.00" className="min-w-0 flex-1" />
              {fundsAction === 'sendExternal' ? (
                <Button variant="quiet" className="h-14" onClick={() => setFundsAmount(parseFloat(arbUsdcBalance).toFixed(2))}>Max</Button>
              ) : accountState && (
                <Button
                  variant="quiet"
                  className="h-14"
                  onClick={() => {
                    const available = parseFloat(accountState.withdrawable || accountState.marginSummary?.withdrawable || '0');
                    setFundsAmount(available.toFixed(2));
                  }}
                >
                  Max
                </Button>
              )}
            </div>
          </Field>

          {fundsAction === 'sendHL' && (
            <Notice tone="info">Sends USDC from your Hyperliquid Spot balance to another address on Hyperliquid. The funds must be on Spot first.</Notice>
          )}
          {fundsAction === 'sendExternal' && (
            <Notice tone="info">Sends USDC from your wallet on Arbitrum to any address. Withdraw from Hyperliquid first if you need to.</Notice>
          )}

          {fundsError && <Notice tone="error">{fundsError}</Notice>}
          {fundsSuccess && <Notice tone="ok">{fundsSuccess}</Notice>}
        </div>
      </Sheet>
    </Page>
  );
}
