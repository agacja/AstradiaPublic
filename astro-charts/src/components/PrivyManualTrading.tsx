// Manual trading desk (Trade). Orders are signed SERVER-SIDE via
// /api/trading-config/manual-order (Privy wallets have no browser signer; the
// app's authorization key signs — the same path the bot uses). useHyperliquid
// supplies signer-free public reads only.
//
// REDESIGN: the order logic below is unchanged. The desk is built from the
// trading kit in ./bot/ (market bar, order book, positions ledger, transfer
// sheet), shared with the Alchemy desk (ManualTrading) and The Magician.
import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import { getAuthToken } from '../utils/api';
import { answerCode, nextAttempt, orderIntent, refusalOf, type OrderAttempt } from '../utils/order-attempt';
import { positionsAnswer, positionsView, POSITIONS_PARTIAL } from '../utils/positions-view';
import { deskHoldNotice, holdNoticeOutdated, STATUS_REREAD_MS } from '../utils/bot-status-view';
import { retryingRead } from '../utils/retry-read';
import { balanceUsd } from '../utils/balance-text';
import { useTradingConfig } from '../hooks/useTradingConfig';
import { useHyperliquid } from '../hooks/useHyperliquid';
import { HyperliquidChart } from './HyperliquidChart';
import { AssetLogo, AssetWatermark, Button, Card, Field, Icon, IconButton, Mark, NightPanel, Page, PageHeader, Panel, ReadMore, Segmented, Skeleton, SkeletonCard } from '../redesign/ui';
import { COIN_NAMES } from './bot/calls';
import { shortAddress, signedUsd, usd } from './bot/format';
import { MarketBar, TarotGuidance } from './bot/MarketBar';
import { OrderBook } from './bot/OrderBook';
import { PositionsSkeleton, PositionsTable } from './bot/PositionsTable';
import { TransferSheet } from './bot/TransferSheet';
import { AmountInput, Callout, ChoiceRow, CopyButton, goTo, Notice, TransferIcon, useMediaQuery } from './bot/ui';

const FAVORITES = ['BTC', 'ETH', 'SOL', 'HYPE', 'ZEC', 'DOGE', 'LINK', 'AVAX', 'XRP'];
const LEVERAGES = [1, 2, 3, 5, 10, 20];
const PRESETS = [50, 100, 250, 500, 1000];
const DEPOSIT_URL = 'https://app.hyperliquid.xyz/trade';

interface LivePos {
  coin: string; side: 'LONG' | 'SHORT'; size: number;
  entryPrice: number; currentPrice: number; pnl: number; pnlPercent: number;
}

export function PrivyManualTrading() {
  const { status, statusLoaded, statusError, retryStatus, refreshStatus, balances, balancesLoaded, fetchBalances, transfer, loading } = useTradingConfig();
  // What the desk says, before the member tries, while the service holds new
  // positions back. Null until the server has said so in its own word.
  const holdNotice = deskHoldNotice({ loaded: statusLoaded }, status);
  const {
    orderbook, selectedCoin, setSelectedCoin, getPrice, getMarketInfo,
  } = useHyperliquid(status.masterWalletAddress || undefined);

  const [orderSide, setOrderSide] = useState<'buy' | 'sell'>('buy');
  const [usd$, setUsd] = useState('');
  const [leverage, setLeverage] = useState(1);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  // Where the answer is said: under the order form, or over the positions
  // when it answers a Close there (on a phone the form is a screen away).
  const [msgAt, setMsgAt] = useState<'ticket' | 'positions'>('ticket');
  // An order whose outcome is not known yet. Repeating it sends the same
  // attempt again, so it can never become a second order.
  const unknownOrder = useRef<OrderAttempt | null>(null);
  const [outcomeOpen, setOutcomeOpen] = useState(false);
  const [transferOpen, setTransferOpen] = useState(false);
  const amountId = useId();
  const phone = useMediaQuery('(max-width: 767px)');
  const wide = useMediaQuery('(min-width: 1280px)');

  // Full HL perp universe for search — every listed token is tradeable here.
  const [universe, setUniverse] = useState<string[]>(FAVORITES);
  useEffect(() => {
    fetch('https://api.hyperliquid.xyz/info', {
      method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ type: 'meta' }),
    }).then(r => r.json())
      .then(m => { if (m?.universe) setUniverse(m.universe.map((a: { name: string }) => a.name)); })
      .catch(() => {});
  }, []);

  // ── ALL open positions (bot + manual) ──
  const [livePositions, setLivePositions] = useState<LivePos[]>([]);
  const [manualCoins, setManualCoins] = useState<string[]>([]);
  const [totalPnl, setTotalPnl] = useState<number | null>(null);
  const [withdrawable, setWithdrawable] = useState<number | null>(null);
  // Whether a read of the positions has ever answered, and whether the last
  // one failed. Until one has answered, the empty list above means "not
  // known", not "no positions".
  const [positionsLoaded, setPositionsLoaded] = useState(false);
  const [positionsFailed, setPositionsFailed] = useState(false);
  const [positionsPartial, setPositionsPartial] = useState(false);

  const loadPositions = useCallback(() => {
    const t = getAuthToken();
    if (!t) return;
    fetch('/api/bot-internal/live-positions', { headers: { Authorization: `Bearer ${t}` } })
      .then(async r => positionsAnswer<LivePos, { totalUnrealizedPnl?: number; withdrawable?: number }>(r.ok, await r.json()))
      .catch(() => null)
      .then(answer => {
        // A read that failed changes nothing that is shown: positions read
        // earlier stay, and positions never read stay unknown.
        if (!answer) { setPositionsFailed(true); return; }
        setLivePositions(answer.positions);
        setPositionsPartial(answer.partial);
        setManualCoins(answer.manualCoins);
        setTotalPnl(answer.accountSummary?.totalUnrealizedPnl ?? null);
        setWithdrawable(answer.accountSummary?.withdrawable ?? null);
        setPositionsLoaded(true);
        setPositionsFailed(false);
      });
  }, []);
  // The member asked to try again: show it as loading, not as failed.
  const retryPositions = () => { setPositionsFailed(false); loadPositions(); };
  const positionsShown = positionsView({ loaded: positionsLoaded, failed: positionsFailed }, livePositions.length);

  useEffect(() => {
    if (!status.hasApiKey) return;
    // The wallet figure in the market bar is read here; it used to stay at its
    // placeholder until the first order. A read that fails is tried again,
    // less and less often, until one works; until then it shows as a dash.
    const balancesReader = retryingRead(fetchBalances);
    void balancesReader.run();
    loadPositions();
    const id = setInterval(loadPositions, 10000);
    return () => { balancesReader.stop(); clearInterval(id); };
  }, [status.hasApiKey, fetchBalances, loadPositions]);

  // The status is read again every minute while the desk is open, so the line
  // about new positions comes and goes with the hold. A read that fails leaves
  // what is shown as it was.
  useEffect(() => {
    const id = setInterval(() => { void refreshStatus(); }, STATUS_REREAD_MS);
    return () => clearInterval(id);
  }, [refreshStatus]);

  // Remember the selected market across renders.
  useEffect(() => {
    const saved = localStorage.getItem('hl_selected_coin');
    if (saved && saved !== selectedCoin) setSelectedCoin(saved);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    if (selectedCoin) localStorage.setItem('hl_selected_coin', selectedCoin);
  }, [selectedCoin]);

  const currentPrice = getPrice(selectedCoin);
  const marketInfo = getMarketInfo(selectedCoin);
  const sizeCoins = useMemo(() => {
    const u = parseFloat(usd$);
    if (!u || !currentPrice) return 0;
    return u / currentPrice;
  }, [usd$, currentPrice]);

  const submitOrder = async (opts: { reduceOnly?: boolean; coin?: string; isBuy?: boolean; size?: number }) => {
    setMsg(null);
    setMsgAt(opts.reduceOnly ? 'positions' : 'ticket');
    const coin = opts.coin ?? selectedCoin;
    console.log('[ManualTrade] submit', { coin, usd: usd$, sizeCoins, price: currentPrice, leverage, opts });
    const t = getAuthToken();
    if (!t) { setMsg({ ok: false, text: 'Not signed in. Please sign in again.' }); return; }
    if (!opts.size && !currentPrice) { setMsg({ ok: false, text: `The price for ${coin} is still on its way. Try again in a second.` }); return; }
    const size = opts.size ?? sizeCoins;
    if (!size || size <= 0) { setMsg({ ok: false, text: 'Enter a USD amount first.' }); return; }
    const isBuy = opts.isBuy ?? (orderSide === 'buy');
    const reduceOnly = opts.reduceOnly ?? false;
    const attempt = nextAttempt(
      unknownOrder.current,
      orderIntent(coin, isBuy, opts.size ?? usd$, leverage, reduceOnly),
      { coin, isBuy, size: Number(size.toFixed(6)), leverage, reduceOnly },
      () => crypto.randomUUID(),
    );
    const mayBePlaced = 'This order may already have been placed. Check your open positions before trying again.';
    // A repeat of an order whose outcome is not known yet.
    const repeat = attempt === unknownOrder.current;
    const refresh = () => setTimeout(() => { fetchBalances(); loadPositions(); }, 1500);
    setBusy(true);
    try {
      const r = await fetch('/api/trading-config/manual-order', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${t}`, 'Idempotency-Key': attempt.key },
        body: JSON.stringify(attempt.body),
      });
      const d = await r.json().catch(() => ({ success: false, error: `Server returned ${r.status}` }));
      // The answer may say what the line above the button does not: an order
      // refused as held back while no line is shown, or one that opens placed
      // while the line says none will be. Then the status is read at once.
      const answered = { placedOpening: d.success === true && !attempt.body.reduceOnly, heldBack: answerCode(d) === 'NEW_POSITIONS_HELD' };
      if (holdNoticeOutdated(holdNotice !== null, answered)) void refreshStatus();
      if (d.success) {
        unknownOrder.current = null;
        setOutcomeOpen(false);
        const filled = d.filledSize || attempt.body.size;
        const done = attempt.body.reduceOnly ? `Closed ${filled} ${coin}` : `${d.side === 'SHORT' ? 'Short' : d.side === 'LONG' ? 'Long' : d.side} ${filled} ${coin} filled`;
        setMsg({ ok: true, text: `${done}${d.avgPrice ? ` at $${parseFloat(d.avgPrice).toLocaleString()}` : ''}` });
        setUsd('');
        refresh();
      } else {
        const refusal = refusalOf(repeat, r.status, answerCode(d));
        if (refusal === 'unknown') {
          // The server finishes an order even when its answer does not arrive.
          unknownOrder.current = attempt;
          setOutcomeOpen(true);
          setMsg({ ok: false, text: mayBePlaced });
          refresh();
        } else if (refusal === 'unseen') {
          // This answer did not look at the earlier attempt, which may be what
          // is keeping the account busy. It stays unknown and keeps its key.
          setOutcomeOpen(true);
          setMsg({ ok: false, text: `${d.error || `Not sent (HTTP ${r.status})`} ${mayBePlaced}` });
          refresh();
        } else {
          // Nothing was placed, and the server says why in its own sentence:
          // an order it refused, or new positions it is holding back for now.
          unknownOrder.current = null;
          setOutcomeOpen(false);
          setMsg({ ok: false, text: d.error || `Order failed (HTTP ${r.status})` });
        }
      }
    } catch {
      unknownOrder.current = attempt;
      setOutcomeOpen(true);
      setMsg({ ok: false, text: mayBePlaced });
      refresh();
    } finally { setBusy(false); }
  };
  // The member has looked at their positions and wants to place the order
  // afresh: the earlier attempt is forgotten, and the next one is a new order.
  const startNewOrder = () => {
    unknownOrder.current = null;
    setOutcomeOpen(false);
    setMsg(null);
  };

  // Whether the member has a trading wallet is not known until the server has
  // answered. Telling them to set one up here would be wrong for a member who
  // has one, with positions open.
  if (!statusLoaded) {
    return (
      <Page wide>
        <PageHeader title="Trade" />
        {statusError ? (
          <Panel className="flex flex-col items-start gap-4">
            <Notice tone="error">Your trading wallet could not be loaded. This does not change your positions. Trying again…</Notice>
            <Button variant="quiet" icon="refresh" onClick={retryStatus}>Try again</Button>
          </Panel>
        ) : (
          <div role="status" aria-label="Opening your trading desk" className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
            <div aria-hidden="true" className="flex flex-col gap-4 rounded-[32px] border border-line bg-vellum p-6">
              <Skeleton className="h-10 w-40" />
              <Skeleton className="h-[320px] w-full md:h-[420px]" />
            </div>
            <SkeletonCard lines={6} />
          </div>
        )}
      </Page>
    );
  }

  if (!status.hasApiKey) {
    return (
      <Page>
        <PageHeader title="Trade" />
        <Panel className="flex flex-col items-start gap-4">
          <h2 className="font-display text-[28px] leading-tight text-ink md:text-[34px]">Set up a trading wallet first</h2>
          <p className="max-w-[52ch] text-[17px] leading-relaxed text-ink-2">Set up your trading wallet in The Magician, then trade by hand here.</p>
          <Button iconEnd="arrowUpRight" onClick={() => goTo('/clanker')}>Open The Magician</Button>
        </Panel>
      </Page>
    );
  }

  const total = balances.perpBalance + balances.spotBalance;
  const amount = parseFloat(usd$);
  const hasAmount = Number.isFinite(amount) && amount > 0;
  const side = orderSide === 'buy' ? 'Buy' : 'Sell';

  return (
    <Page wide>
      {/* The selected market's mark, faded, behind the page's header. */}
      <div className="relative isolate">
        {/* Centred with a margin, not a translate: the account-kit stylesheet
            doubles Tailwind's -translate-y-1/2 (see the report). */}
        <AssetWatermark symbol={selectedCoin} className="right-[150px] top-1/2 -mt-[86px] hidden size-[172px] translate-y-0 xl:block" />
        <PageHeader
          className="relative"
          title="Trade"
          lead="Market orders from your own wallet. What you open here is yours alone: the bot never touches it."
          aside={
            <div className="flex flex-col items-start gap-1 md:items-end">
              <p className="text-[14px] font-semibold text-ink-muted">Wallet</p>
              <p className="text-[30px] font-semibold leading-none tabular-nums text-ink">{balanceUsd(balancesLoaded, total)}</p>
              {status.masterWalletAddress && (
                <p className="flex items-center gap-0.5 text-[14px] text-ink-muted">
                  <code title={status.masterWalletAddress}>{shortAddress(status.masterWalletAddress)}</code>
                  <CopyButton text={status.masterWalletAddress} />
                </p>
              )}
            </div>
          }
        />
      </div>

      <div className="flex flex-col gap-6">
        <MarketBar universe={universe} favorites={FAVORITES} selected={selectedCoin} onSelect={setSelectedCoin} priceOf={getPrice} />

        {/* Phones: chart, order, positions, book, funds. Wide screens: two columns. */}
        <div className="flex flex-col gap-6 xl:grid xl:grid-cols-[minmax(0,1fr)_360px] xl:items-start">
          <div className="contents xl:flex xl:min-w-0 xl:flex-col xl:gap-6">
            <Panel className="order-1 flex min-w-0 flex-col gap-4 p-4 md:p-6">
              <div className="flex flex-wrap items-end justify-between gap-x-6 gap-y-2 px-1">
                <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
                  <AssetLogo symbol={selectedCoin} size={34} className="text-ink-2" />
                  <h2 className="font-display text-[40px] leading-none text-ink md:text-[48px]">{selectedCoin}</h2>
                  <span className="pt-2 text-[15px] text-ink-muted max-sm:basis-full max-sm:pt-0">
                    {COIN_NAMES[selectedCoin] ?? `${selectedCoin}-USD`}
                    {marketInfo ? ` · up to ${marketInfo.maxLeverage}× leverage` : ''}
                  </span>
                </div>
              </div>
              <div className="min-w-0 overflow-hidden rounded-[18px]">
                <HyperliquidChart key={selectedCoin} symbol={selectedCoin} height={phone ? 320 : wide ? 440 : 400} interval="15m" bare />
              </div>
            </Panel>

            {/* Positions: every open position, the bot's and yours */}
            <NightPanel className="order-3 p-5 sm:p-7">
              <div className="flex flex-col gap-6">
                <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
                  <h2 className="font-display text-[26px] leading-none text-night-ink md:text-[30px]">
                    Open positions <span className="text-[18px] tabular-nums text-night-muted">{positionsLoaded ? livePositions.length : '—'}</span>
                  </h2>
                  {totalPnl !== null && livePositions.length > 0 && (
                    <p className="text-[15px] text-night-muted">
                      Open profit{' '}
                      <span className={`font-semibold tabular-nums ${totalPnl >= 0 ? 'text-gold-bright' : 'text-rose-bright'}`}>{signedUsd(totalPnl)}</span>
                    </p>
                  )}
                </div>
                {msg && msgAt === 'positions' && (
                  <div className="flex flex-col items-start gap-1">
                    <Notice tone={msg.ok ? 'ok' : 'error'} night>{msg.text}</Notice>
                    {outcomeOpen && (
                      <Button variant="textNight" onClick={startNewOrder}>
                        I checked my positions. Start a new order
                      </Button>
                    )}
                  </div>
                )}
                {positionsShown === 'loading' ? (
                  <PositionsSkeleton rows={2} />
                ) : positionsShown === 'unread' ? (
                  // Nothing was ever read: saying "no positions" here would be a guess.
                  <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
                    <Notice tone="error" night>Your positions could not be loaded. This does not close or change them. Trying again…</Notice>
                    <Button variant="textNight" icon="refresh" onClick={retryPositions}>Try again</Button>
                  </div>
                ) : positionsShown === 'none' && !positionsPartial ? (
                  <p className="text-[16px] text-night-ink-2">No open positions. Place an order to get started.</p>
                ) : positionsShown === 'none' ? (
                  <p role="status" className="text-[15px] text-night-ink-2">
                    {positionsPartial ? POSITIONS_PARTIAL : null} No positions on the markets that could be read.
                  </p>
                ) : (
                  <div className="flex flex-col gap-3">
                    {positionsPartial && <p role="status" className="text-[14px] text-night-muted">{POSITIONS_PARTIAL}</p>}
                    <PositionsTable
                      positions={livePositions}
                      manualCoins={manualCoins}
                      selectedCoin={selectedCoin}
                      onSelect={setSelectedCoin}
                      closeDisabled={busy}
                      onClose={p => submitOrder({ reduceOnly: true, coin: p.coin, isBuy: p.side === 'SHORT', size: p.size })}
                    />
                  </div>
                )}
              </div>
            </NightPanel>

            {/* Funds: what is where, and moving it */}
            <Card className="order-5 flex flex-col gap-5">
              <div className="flex items-center justify-between gap-4">
                <h2 className="font-display text-[26px] leading-none text-ink md:text-[30px]">Funds</h2>
                <IconButton icon="refresh" label="Read the balances again" onClick={() => { void fetchBalances(); }} disabled={loading} />
              </div>
              <div className="flex flex-col gap-5 sm:flex-row sm:items-end sm:justify-between">
                <dl className="flex gap-12">
                  {[{ label: 'Perps', value: balances.perpBalance }, { label: 'Spot', value: balances.spotBalance }].map(b => (
                    <div key={b.label} className="flex flex-col gap-1.5">
                      <dt className="text-[15px] font-semibold text-ink-muted">{b.label}</dt>
                      <dd className="text-[26px] font-semibold leading-none tabular-nums text-ink">{balanceUsd(balancesLoaded, b.value)}</dd>
                    </div>
                  ))}
                </dl>
                <div className="flex flex-wrap items-center gap-2">
                  <Button variant="quiet" onClick={() => setTransferOpen(true)}>
                    <TransferIcon />
                    Move funds
                  </Button>
                  <a href={DEPOSIT_URL} target="_blank" rel="noopener noreferrer" className="inline-flex min-h-11 items-center gap-1.5 px-2 text-[16px] font-semibold text-violet-ink transition-colors hover:text-violet-deep">
                    Deposit
                    <Icon name="arrowUpRight" size={18} />
                  </a>
                </div>
              </div>
            </Card>
          </div>

          <div className="contents xl:flex xl:min-w-0 xl:flex-col xl:gap-6">
            {/* The order ticket */}
            <Card className="order-2 flex flex-col gap-6">
              <div className="flex items-center justify-between gap-4">
                <h2 className="font-display text-[26px] leading-none text-ink md:text-[30px]">Order</h2>
                <span className="flex items-center gap-2 text-[15px] font-semibold text-ink-2">
                  <AssetLogo symbol={selectedCoin} size={18} />
                  {selectedCoin}
                  <span className="font-normal text-ink-muted">at market</span>
                </span>
              </div>
              <Segmented
                label="Side"
                value={orderSide}
                onChange={setOrderSide}
                options={[
                  { value: 'buy', label: <><Mark kind="up" />Buy · Long</> },
                  { value: 'sell', label: <><Mark kind="down" />Sell · Short</> },
                ]}
                className="self-start"
              />
              <div className="flex flex-col gap-3">
                <Field label="Amount" htmlFor={amountId}>
                  <AmountInput id={amountId} value={usd$} onChange={setUsd} unit="USD" placeholder="0.00" />
                </Field>
                <div className="grid grid-cols-5 gap-1.5" role="group" aria-label="Quick amounts">
                  {PRESETS.map(p => (
                    <Button key={p} variant="quiet" aria-pressed={amount === p} onClick={() => setUsd(String(p))} className="px-0 tabular-nums aria-pressed:bg-ink aria-pressed:text-vellum">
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
              <p className="min-h-[3.25rem] rounded-[14px] bg-mist px-4 py-3 text-[15px] leading-relaxed text-ink-2">
                {hasAmount && sizeCoins ? (
                  <>
                    {side} <span className="font-semibold tabular-nums text-ink">{sizeCoins.toFixed(5)} {selectedCoin}</span>, about{' '}
                    <span className="font-semibold tabular-nums text-ink">{usd(amount)}</span>, at market
                    {leverage > 1 ? <> with {leverage}× leverage. Margin about <span className="font-semibold tabular-nums text-ink">{usd(amount / leverage)}</span>.</> : ', no leverage.'}
                  </>
                ) : (
                  'Enter an amount to see your order here.'
                )}
              </p>

              {/* Said before the member tries, while the service holds new
                  positions back. The button stays as it is: what the page read
                  may be a minute old, and the server's answer is what decides. */}
              {holdNotice && <Callout>{holdNotice}</Callout>}

              {/* Never silently disabled: the click always answers */}
              <Button size="lg" disabled={busy} onClick={() => submitOrder({})} className="w-full">
                {busy ? 'Placing…' : !currentPrice ? `Waiting for the ${selectedCoin} price` : `${orderSide === 'buy' ? 'Buy / Long' : 'Sell / Short'} ${selectedCoin}`}
              </Button>

              {msg && msgAt === 'ticket' && <Notice tone={msg.ok ? 'ok' : 'error'}>{msg.text}</Notice>}
              {outcomeOpen && msgAt === 'ticket' && (
                <Button variant="text" onClick={startNewOrder} className="-mt-3 self-start">
                  I checked my positions. Start a new order
                </Button>
              )}

              <ReadMore label="How these orders work">
                <p className="text-[15px] leading-relaxed text-ink-2">
                  Market orders on your own wallet, signed by the server, like trading on Hyperliquid itself. Positions you open here are yours alone: the bot never touches them. You can also close a bot position here; its signal is switched off, so the bot does not open it again.
                </p>
              </ReadMore>
            </Card>

            <OrderBook className="order-4" coin={selectedCoin} bids={orderbook.bids} asks={orderbook.asks} mid={currentPrice} levels={phone ? 7 : 10} />
          </div>
        </div>
      </div>

      <TarotGuidance />

      <TransferSheet
        open={transferOpen}
        onClose={() => setTransferOpen(false)}
        balances={balances}
        balancesLoaded={balancesLoaded}
        withdrawable={withdrawable}
        loading={loading}
        transfer={transfer}
        fetchBalances={fetchBalances}
      />
    </Page>
  );
}
