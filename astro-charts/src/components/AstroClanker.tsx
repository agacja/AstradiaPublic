// Astro Clanker - Bot Trading Interface (The Magician)
//
// REDESIGN: the data logic below is the screen's own and unchanged in what it
// reads, polls and sends. The markup lives in ./bot/: the hero (status and
// today's call), positions, activity, the 72-hour outlook, the coins, the
// settings, the wallet and the setup steps.
import { BotBudgetSlider } from './PositionSizeSelect';
import { BotStrategySelect } from './BotStrategySelect';
import { useState, useEffect, useCallback, useRef } from 'react';
import { usePrivyAuth } from '../config/privy';
import { PrivyAgentSetupButton } from './PrivyAgentSetupButton';
import { useTradingConfig } from '../hooks/useTradingConfig';
import { useBotSignals } from '../hooks/useBotSignals';
import { useCryptoSignals, findNextSignalChange } from '../hooks/useCryptoSignals';
import { coinHolding, isDailyStrategy, notifyBotSignalsChanged, strategyLabel, type BotStrategy } from '../utils/bot-signal';
import { botActionDone, botStatusView, STATUS_REREAD_MS, type BotAction } from '../utils/bot-status-view';
import { positionsAnswer, positionsView, type PositionsAnswer } from '../utils/positions-view';
import { actionOutcome, refusalReason, CLOSE_UNSURE } from '../utils/action-outcome';
import { retryingRead } from '../utils/retry-read';
import { getAuthToken } from '../utils/api';
import type { NatalChart } from '../utils/astrology';
import { MOCK_MODE } from '../mocks/mode';
import { Button, Card, IconButton, Page, PageHeader, reducedMotion, Section, Sheet, Switch, type MarkKind } from '../redesign/ui';
import { BotHero, type CallsState } from './bot/BotHero';
import { BotPositions, type AccountSummary } from './bot/BotPositions';
import { BotActivity, type BotTrade } from './bot/BotActivity';
import { BotOutlook, type OutlookRow } from './bot/BotOutlook';
import { BotCoins, type CoinsStatus } from './bot/BotCoins';
import { BotWallet } from './bot/BotWallet';
import { AgentKeyFields, BotSetup } from './bot/BotSetup';
import { TransferSheet } from './bot/TransferSheet';
import { callOf } from './bot/calls';
import { clock, price, qty, signedUsd } from './bot/format';
import { Notice } from './bot/ui';

interface ExitPrediction {
  nextChangeTime: Date | null;
  nextChangeReason: string;
  hoursUntil: number | null;
  /** The signal it changes to, when the forecast names one. */
  newAction?: string;
}

interface BotPosition {
  coin: string;
  side: 'LONG' | 'SHORT';
  size: number;
  entryPrice: number;
  currentPrice: number;
  leverage: number;
  pnl: number;
  pnlPercent: number;
  // Extended fields from live Hyperliquid data
  liquidationPx?: number | null;
  positionValue?: number;
  marginUsed?: number;
  returnOnEquity?: number;
}

// TODO(redesign): the mock build has no Privy provider but answers the Privy
// setup request, so it shows the one-tap wallet. `?agentkey` shows the
// Alchemy path (wallet address and agent key) instead.
const PRIVY_SETUP = usePrivyAuth || (MOCK_MODE && !new URLSearchParams(window.location.search).has('agentkey'));

const OUTLOOK_COINS = ['BTC', 'ETH', 'ZEC', 'HYPE'] as const;

export function AstroClanker() {
  const { status, statusLoaded, statusError, retryStatus, refreshStatus, balances, balancesLoaded, loading, error, setApiKey, enableBot, disableBot, transfer, fetchBalances, toggleIgnorePersonalLuck } = useTradingConfig();
  const { loading: botLoading, enabledCoins, enabledCoinsLoaded, enabledCoinsError, retryEnabledCoins, updateSignal } = useBotSignals();
  // What may be said about the bot. Until the server has answered, `status`
  // is a placeholder: it must not be shown as "offline" or offer wallet setup.
  const bot = botStatusView({ loaded: statusLoaded, failed: statusError }, status);

  // The status is read again every minute while this screen is open: whether
  // the service is holding new positions back can change at any moment and
  // without the member doing anything. A read that fails leaves what is
  // shown as it was.
  useEffect(() => {
    const id = setInterval(() => { void refreshStatus(); }, STATUS_REREAD_MS);
    return () => clearInterval(id);
  }, [refreshStatus]);

  // ── INTERACTIVE SIGNAL MATRIX ──
  // Default view = the coins the bot actually trades (toggled ON). The user can
  // PIN extra coins via search to watch them without enabling them — pins
  // persist, so the matrix is a personal dashboard rather than a fixed list.
  const [pinnedCoins, setPinnedCoins] = useState<string[]>(() => {
    try { return JSON.parse(localStorage.getItem('clanker_pinned_coins') || '[]'); } catch { return []; }
  });
  useEffect(() => {
    localStorage.setItem('clanker_pinned_coins', JSON.stringify(pinnedCoins));
  }, [pinnedCoins]);
  const pinCoin = (c: string) => {
    setPinnedCoins(prev => (prev.includes(c) ? prev : [...prev, c]));
  };
  const unpinCoin = (c: string) => setPinnedCoins(prev => prev.filter(x => x !== c));

  // Load user chart from localStorage with dynamic re-loading
  // Use a state + effect pattern to detect localStorage changes
  const [userChart, setUserChart] = useState<NatalChart | null>(() => {
    try {
      const saved = localStorage.getItem('astrocharts_natal_chart');
      if (!saved) return null;
      return JSON.parse(saved) as NatalChart;
    } catch {
      return null;
    }
  });

  // Listen for storage changes (happens when user clicks "Calculate New Chart" or enters new data)
  useEffect(() => {
    const handleStorageChange = () => {
      try {
        const saved = localStorage.getItem('astrocharts_natal_chart');
        if (!saved) {
          // Only update if we currently have a chart
          setUserChart(prev => prev === null ? prev : null);
        } else {
          const parsed = JSON.parse(saved) as NatalChart;
          // Only update if the chart actually changed (compare by sun longitude which is unique per chart)
          setUserChart(prev => {
            if (!prev) return parsed;
            if (prev.sun?.longitude === parsed.sun?.longitude &&
                prev.moon?.longitude === parsed.moon?.longitude) {
              return prev; // No change, don't trigger re-render
            }
            return parsed;
          });
        }
      } catch {
        setUserChart(prev => prev === null ? prev : null);
      }
    };

    // Listen for storage events (cross-tab)
    window.addEventListener('storage', handleStorageChange);

    // Poll less frequently (every 2 seconds) to catch same-tab localStorage changes
    const interval = setInterval(handleStorageChange, 2000);

    return () => {
      window.removeEventListener('storage', handleStorageChange);
      clearInterval(interval);
    };
  }, []);

  // Calculate signals using the same backend APIs as CryptoComparison
  // Pass ignorePersonalLuck to use asset-only signals if enabled
  const { signals, loading: signalsLoading, error: signalsError, refreshSignals } = useCryptoSignals(userChart, status.ignorePersonalLuck);
  const dailyStrategy = signals.some(s => isDailyStrategy(s.strategy));

  // Debug: log when signals change
  useEffect(() => {
    console.log('[AstroClanker] Signals updated:', signals.length, 'signals', signals.map(s => `${s.coin}:${s.action}`).join(', '));
  }, [signals]);

  // Debug: log when userChart changes
  useEffect(() => {
    console.log('[AstroClanker] userChart changed:', userChart ? 'present' : 'null');
  }, [userChart]);

  // Wallet setup (it used to be a dialog). It opens by itself for a member
  // without a trading wallet and stays open until they start the bot, even
  // after the wallet exists.
  const [setupActive, setSetupActive] = useState(false);
  const [setupStep, setSetupStep] = useState(0);
  const [setupError, setSetupError] = useState<string | null>(null);
  const [walletReady, setWalletReady] = useState(false);
  const [strategyActive, setStrategyActive] = useState<BotStrategy | null>(null);
  const [budgetPct, setBudgetPct] = useState<number | null>(null);
  useEffect(() => {
    if (bot.action === 'setup') setSetupActive(true);
  }, [bot.action]);
  // A new step starts at the top of the steps, as a new page would.
  const firstStep = useRef(true);
  useEffect(() => {
    if (firstStep.current) {
      firstStep.current = false;
      return;
    }
    if (window.scrollY > 0) window.scrollTo({ top: 0, behavior: reducedMotion() ? 'auto' : 'smooth' });
  }, [setupStep]);

  const [apiKeyInput, setApiKeyInput] = useState('');
  const [masterWalletInput, setMasterWalletInput] = useState('');
  const [keyError, setKeyError] = useState<string | null>(null);
  const [transferOpen, setTransferOpen] = useState(false);
  const [transferDirection, setTransferDirection] = useState<'toPerp' | 'toSpot'>('toPerp');
  // What the last action on the bot did, shown for a few seconds. It names the
  // action that was carried out; it is not worked out from the status, which
  // may not have been read again yet.
  const [actionDone, setActionDone] = useState<string | null>(null);
  const showDone = (action: BotAction) => {
    setActionDone(botActionDone(action));
    setTimeout(() => setActionDone(null), 3000);
  };

  // Exit predictions
  const [predictions, setPredictions] = useState<Record<string, ExitPrediction | null>>({
    BTC: null, ETH: null, ZEC: null, HYPE: null
  });

  // Active positions from the bot
  const [positions, setPositions] = useState<BotPosition[]>([]);
  const [trades, setTrades] = useState<BotTrade[]>([]);
  const [positionsLoading, setPositionsLoading] = useState(false);
  // Whether a read of the positions has ever answered, and whether the last
  // one failed. Until one has answered, the empty list above means "not
  // known", not "no positions".
  const [positionsLoaded, setPositionsLoaded] = useState(false);
  const [positionsFailed, setPositionsFailed] = useState(false);
  const [positionsPartial, setPositionsPartial] = useState(false);
  // Coins whose open position the member opened by hand. The bot leaves them
  // alone, so a signal card must not call such a position the bot's.
  const [manualCoins, setManualCoins] = useState<string[]>([]);
  const [accountSummary, setAccountSummary] = useState<AccountSummary | null>(null);
  const [lastPositionUpdate, setLastPositionUpdate] = useState<Date | null>(null);

  // Fetch live positions directly from Hyperliquid (real-time)
  const fetchLivePositions = useCallback(async () => {
    if (!status.hasApiKey) return;

    let answer: PositionsAnswer<BotPosition, AccountSummary> | null = null;
    try {
      const authToken = getAuthToken();
      const response = await fetch('/api/bot-internal/live-positions', {
        headers: {
          'Content-Type': 'application/json',
          ...(authToken && { 'Authorization': `Bearer ${authToken}` }),
        },
      });
      const data = await response.json();
      console.log('[AstroClanker] Live positions response:', data);
      answer = positionsAnswer<BotPosition, AccountSummary>(response.ok, data);
    } catch (err) {
      console.error('Failed to fetch live positions:', err);
    }
    // A read that failed changes nothing that is shown: positions read
    // earlier stay, and positions never read stay unknown.
    if (!answer) {
      setPositionsFailed(true);
      return;
    }
    setPositions(answer.positions);
    setPositionsPartial(answer.partial);
    setManualCoins(answer.manualCoins);
    if (answer.accountSummary) {
      setAccountSummary(answer.accountSummary);
    }
    setLastPositionUpdate(new Date());
    setPositionsLoaded(true);
    setPositionsFailed(false);
  }, [status.hasApiKey]);

  // The member asked to try again: show it as loading, not as failed.
  const retryPositions = () => {
    setPositionsFailed(false);
    void fetchLivePositions();
  };
  const positionsShown = positionsView({ loaded: positionsLoaded, failed: positionsFailed }, positions.length);

  // Fetch active positions and recent trades from the bot
  const fetchPositions = useCallback(async () => {
    if (!status.hasApiKey) return;

    setPositionsLoading(true);
    try {
      const authToken = getAuthToken();

      // Fetch trades from activity endpoint
      const activityResponse = await fetch('/api/bot-internal/activity', {
        headers: {
          'Content-Type': 'application/json',
          ...(authToken && { 'Authorization': `Bearer ${authToken}` }),
        },
      });
      const activityData = await activityResponse.json();
      console.log('[AstroClanker] Activity response:', activityData);
      if (activityData.success && activityData.trades) {
        setTrades(activityData.trades);
      }

      // Fetch live positions from Hyperliquid
      await fetchLivePositions();
    } catch (err) {
      console.error('Failed to fetch positions:', err);
    } finally {
      setPositionsLoading(false);
    }
  }, [status.hasApiKey, fetchLivePositions]);

  useEffect(() => {
    if (status.hasApiKey) {
      // The balances are read once. A read that fails is tried again, less
      // and less often, until one works; until then they show as a dash.
      const balancesReader = retryingRead(fetchBalances);
      void balancesReader.run();
      fetchPositions();
      // Poll positions every 10 seconds for real-time PNL updates
      const positionInterval = setInterval(fetchLivePositions, 10000);
      // Poll trades less frequently (every 30 seconds)
      const tradesInterval = setInterval(fetchPositions, 30000);
      return () => {
        balancesReader.stop();
        clearInterval(positionInterval);
        clearInterval(tradesInterval);
      };
    }
  }, [status.hasApiKey, fetchBalances, fetchPositions, fetchLivePositions]);

  // Track prediction loading state
  const [predictionsLoading, setPredictionsLoading] = useState(false);

  // Next signal change per coin, from the server's forecast of the engine the
  // bot trades (asset-only, the same for every member).
  useEffect(() => {
    let cancelled = false;
    let intervalId: ReturnType<typeof setInterval> | null = null;
    if (dailyStrategy) {
      setPredictions({ BTC: null, ETH: null, ZEC: null, HYPE: null });
      setPredictionsLoading(false);
      return;
    }

    const calculatePersonalizedPredictions = async () => {
      // Check for valid userChart at start
      if (!userChart) {
        setPredictions({ BTC: null, ETH: null, ZEC: null, HYPE: null });
        setPredictionsLoading(false);
        return;
      }

      // Check for valid signals
      if (signals.length === 0) {
        setPredictionsLoading(false);
        return;
      }

      setPredictionsLoading(true);
      console.log('[Predictions] Starting calculation for all coins...');

      const coins = OUTLOOK_COINS;
      const results: Record<string, ExitPrediction | null> = {};

      // Current action per coin: the starting point for the look-ahead below
      const currentSignals = signals.reduce((acc, s) => {
        acc[s.coin] = s.action;
        return acc;
      }, {} as Record<string, string>);

      // Calculate predictions sequentially to avoid overwhelming the API
      // Use 72h lookahead (not 168h) to reduce API calls
      for (const coin of coins) {
        if (cancelled) {
          console.log('[Predictions] Calculation cancelled');
          return; // Exit completely, don't update state
        }

        try {
          const currentAction = currentSignals[coin] || 'WAIT';
          console.log(`[Predictions] Calculating ${coin} (current: ${currentAction})...`);

          // One forecast request per coin, 72h ahead
          const prediction = await findNextSignalChange(userChart, coin, currentAction, 72);

          if (cancelled) {
            console.log('[Predictions] Calculation cancelled after coin');
            return; // Exit completely
          }

          console.log(`[Predictions] ${coin} result:`, prediction);

          if (prediction.changeTime && prediction.hoursUntil) {
            results[coin] = {
              nextChangeTime: prediction.changeTime,
              nextChangeReason: prediction.changeReason,
              hoursUntil: prediction.hoursUntil,
              newAction: prediction.newAction,
            };
          } else {
            results[coin] = {
              nextChangeTime: null,
              nextChangeReason: prediction.changeReason || 'Stable for 72h+',
              hoursUntil: null,
            };
          }
        } catch (err) {
          if (cancelled) return;
          console.error(`[Predictions] Failed to calculate prediction for ${coin}:`, err);
          results[coin] = null;
        }
      }

      if (!cancelled) {
        console.log('[Predictions] Final results:', results);
        setPredictions(results);
        setPredictionsLoading(false);
      }
    };

    // Only calculate if we have userChart and signals
    if (userChart && signals.length > 0) {
      calculatePersonalizedPredictions();
      // Refresh every 30 minutes
      intervalId = setInterval(() => {
        if (!cancelled) {
          calculatePersonalizedPredictions();
        }
      }, 30 * 60 * 1000);
    } else if (!userChart) {
      // No chart = clear predictions
      setPredictions({ BTC: null, ETH: null, ZEC: null, HYPE: null });
      setPredictionsLoading(false);
    } else {
      // No signals yet = show loading state
      setPredictionsLoading(true);
    }

    return () => {
      cancelled = true;
      if (intervalId) {
        clearInterval(intervalId);
      }
    };
  }, [signals, userChart, dailyStrategy]);

  const handleBotToggle = async () => {
    if (bot.action === 'wait') return;
    if (bot.action === 'retry') {
      await retryStatus();
    } else if (bot.action === 'setup') {
      setSetupActive(true);
    } else if (bot.action === 'stop') {
      const success = await disableBot();
      if (success) showDone('stop');
    } else {
      const success = await enableBot();
      if (success) showDone('start');
    }
  };

  // The wallet step's check, before anything is sent (it used to run on "Connect Wallet").
  const validateKeys = () => {
    setKeyError(null);

    // Validate API key (64 hex chars)
    if (!apiKeyInput.match(/^0x[a-fA-F0-9]{64}$/)) {
      setKeyError('That agent key does not look right. It is 0x followed by 64 hex characters.');
      return false;
    }

    // Validate master wallet address (40 hex chars)
    if (!masterWalletInput.match(/^0x[a-fA-F0-9]{40}$/)) {
      setKeyError('That wallet address does not look right. It is 0x followed by 40 hex characters.');
      return false;
    }
    return true;
  };

  const handleSaveApiKey = async () => {
    if (!validateKeys()) return false;
    // The key and its wallet are saved together, so a key the exchange does
    // not have for this wallet changes nothing. The reason is shown here.
    const success = await setApiKey(apiKeyInput, masterWalletInput, setKeyError);
    if (success) {
      setApiKeyInput('');
      setMasterWalletInput('');
      showDone('connect');
    }
    return success;
  };

  // One step of the setup: check this step, then go on, or start the bot.
  const continueSetup = async () => {
    setSetupError(null);
    if (setupStep === 0) {
      if (PRIVY_SETUP) {
        if (!walletReady && !status.hasApiKey) {
          setSetupError('Create your trading wallet first.');
          return;
        }
      } else if (!validateKeys()) {
        return;
      }
    }
    if (setupStep === 1 && !strategyActive) {
      setSetupError('Your strategy is not saved yet. Pick one, or reload the saved one.');
      return;
    }
    // No coin is allowed (the feed may be down, or the member may choose
    // later); the review step says the bot will not trade until one is on.
    if (setupStep < 4) {
      setSetupStep(setupStep + 1);
      return;
    }
    // Start. Saving an agent key starts the bot too; a Privy wallet is
    // already saved, so the bot is switched on.
    const started = PRIVY_SETUP ? await enableBot() : await handleSaveApiKey();
    if (started) {
      if (PRIVY_SETUP) showDone('start');
      setSetupActive(false);
      setSetupStep(0);
      window.scrollTo({ top: 0 });
    } else {
      setSetupError(PRIVY_SETUP ? 'The bot could not be started. Try again in a moment.' : null);
    }
  };

  // ── Closing a position (it used to confirm in a browser dialog, alert the
  // outcome and reload the page; the outcome now shows in place and what the
  // close changed is read again) ──
  const [confirmClose, setConfirmClose] = useState<BotPosition | null>(null);
  const [closing, setClosing] = useState<string | null>(null);
  const [closeNotice, setCloseNotice] = useState<{ tone: 'ok' | 'error'; text: string } | null>(null);
  const closePosition = async (pos: BotPosition) => {
    setConfirmClose(null);
    setClosing(pos.coin);
    setCloseNotice(null);
    let answered: number | 'network' = 'network';
    let d: unknown = null;
    try {
      const t = getAuthToken();
      const r = await fetch('/api/trading-config/close-position', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', ...(t ? { Authorization: `Bearer ${t}` } : {}) },
        body: JSON.stringify({ coin: pos.coin }),
      });
      answered = r.status;
      d = await r.json().catch(() => null);
    } catch {
      // No answer at all. The close may have reached the server.
    }
    setClosing(null);
    const outcome = actionOutcome(answered, d);
    if (outcome === 'done') {
      setCloseNotice({ tone: 'ok', text: `Closed ${pos.coin}. The bot is now off for ${pos.coin}, so it does not open it again.` });
      // Everything the close changed: positions and fills, the coin's switch,
      // the signals, the status and the balances.
      void fetchPositions();
      void retryEnabledCoins();
      notifyBotSignalsChanged();
      void refreshStatus();
      void fetchBalances();
    } else if (outcome === 'unsure') {
      // Not a failure: the server may have closed it although its
      // answer was lost. Show the positions as they are now.
      setCloseNotice({ tone: 'error', text: CLOSE_UNSURE(pos.coin) });
      void fetchLivePositions();
    } else setCloseNotice({ tone: 'error', text: `Close failed: ${refusalReason(d) ?? 'unknown error'}` });
  };

  // ── Clearing the daily-loss pause ──
  const [pauseOpen, setPauseOpen] = useState(false);
  const [pauseBusy, setPauseBusy] = useState(false);
  const [pauseResult, setPauseResult] = useState<{ tone: 'ok' | 'error'; text: string } | null>(null);
  const clearPause = async () => {
    setPauseBusy(true);
    setPauseResult(null);
    try {
      const t = getAuthToken();
      const r = await fetch('/api/bot-internal/reset-daily-loss', {
        method: 'POST',
        headers: { ...(t ? { Authorization: `Bearer ${t}` } : {}) },
      });
      const d = await r.json();
      setPauseResult(d.success ? { tone: 'ok', text: 'Pause cleared. The bot resumes within about a minute.' } : { tone: 'error', text: `Failed: ${d.error || 'unknown'}` });
    } catch {
      setPauseResult({ tone: 'error', text: 'Request failed. Try again in a moment.' });
    } finally {
      setPauseBusy(false);
    }
  };

  const formatTime = (pred: ExitPrediction | null) => {
    if (!pred) return '—';
    if (pred.hoursUntil) {
      if (pred.hoursUntil < 1) return 'within 1h';
      if (pred.hoursUntil < 24) return `in ${pred.hoursUntil}h`;
      return `in ${Math.round(pred.hoursUntil / 24)}d`;
    }
    return 'Stable';
  };

  const getDirection = (pred: ExitPrediction | null, coin: string): { text: string; mark: MarkKind } => {
    if (!pred) return { text: 'No forecast', mark: 'rest' };
    const r = pred.nextChangeReason;

    // If there's an upcoming change, show what it's changing TO
    if (r.includes('reversing to SHORT') || r.includes('→ SHORT')) {
      return { text: 'Turns short', mark: 'down' };
    }
    if (r.includes('reversing to LONG') || r.includes('→ LONG')) {
      return { text: 'Turns long', mark: 'up' };
    }
    // New opportunity emerging from WAIT
    if (r.includes('New SHORT opportunity')) {
      return { text: 'Turns short', mark: 'down' };
    }
    if (r.includes('New LONG opportunity')) {
      return { text: 'Turns long', mark: 'up' };
    }
    // Going to WAIT/EXIT
    if (r.includes('VOLATILE') || r.includes('WAIT') || r.includes('NO TRADE')) {
      return { text: 'Exits', mark: 'test' };
    }
    // Luck changes
    if (r.includes('NONE') || r.includes('bad luck')) {
      return { text: 'Caution', mark: 'test' };
    }
    if (r.includes('declining')) {
      return { text: 'Luck fading', mark: 'test' };
    }
    if (r.includes('improving')) {
      return { text: 'Luck improving', mark: 'flow' };
    }
    // Momentum building indicators
    if (r.includes('Bearish momentum')) {
      return { text: 'Bearish momentum', mark: 'down' };
    }
    if (r.includes('Bullish momentum')) {
      return { text: 'Bullish momentum', mark: 'up' };
    }

    // If hoursUntil is set but we didn't match a pattern, show what we're changing to
    // based on the newAction stored in the prediction
    if (pred.hoursUntil && pred.hoursUntil > 0) {
      // A change is predicted but we didn't match the reason - log it for debugging
      console.log(`[getDirection] Unmatched reason for ${coin}: "${r}"`);
      // Show a generic "change coming" indicator, naming the new signal when known
      return pred.newAction
        ? { text: `Changes to ${callOf(pred.newAction).word.toLowerCase()}`, mark: callOf(pred.newAction).mark }
        : { text: 'Changes', mark: 'neutral' };
    }

    // No change predicted ("Stable") - show current signal with checkmark
    const currentSignal = signals.find(s => s.coin === coin);
    if (currentSignal) {
      if (currentSignal.action.includes('LONG')) {
        return { text: 'Stays long', mark: 'up' };
      }
      if (currentSignal.action.includes('SHORT')) {
        return { text: 'Stays short', mark: 'down' };
      }
      if (currentSignal.action === 'WAIT' || currentSignal.action === 'NO TRADE') {
        return { text: 'Waiting', mark: 'rest' };
      }
    }
    return { text: 'Stable', mark: 'rest' };
  };

  // What the member holds in a coin, said only when both are known now:
  // whether the bot is on, and what is open. A stopped bot keeps nothing,
  // and positions from before a failed read are not stated as fact. A bot
  // that is on keeps looking after what it holds while new positions are
  // held back, so this goes by the member's switch.
  const holdingOf = (coin: string, isEnabled: boolean) =>
    bot.known
      ? coinHolding(coin, { loaded: positionsLoaded && !positionsFailed, partial: positionsPartial, positions, manualCoins }, isEnabled && bot.on)
      : undefined;

  const coinsMessage = 'The coins your bot trades could not be loaded. This does not stop or change your bot. Trying again…';
  const callsState: CallsState = signalsError
    ? { kind: 'error', message: signalsError, retry: refreshSignals }
    : !enabledCoinsLoaded
      ? enabledCoinsError ? { kind: 'error', message: coinsMessage, retry: retryEnabledCoins } : { kind: 'loading' }
      : signalsLoading && signals.length === 0
        ? { kind: 'loading' }
        : enabledCoins.size === 0
          ? { kind: 'empty' }
          : {
              kind: 'ready',
              calls: [
                ...signals.filter(s => enabledCoins.has(s.coin)).map(s => s.coin),
                ...[...enabledCoins].filter(c => !signals.some(s => s.coin === c)),
              ].map(coin => ({ coin, signal: signals.find(s => s.coin === coin), holding: holdingOf(coin, true) })),
            };

  const coinsStatus: CoinsStatus =
    signalsLoading && signals.length === 0
      ? { kind: 'loading' }
      : signalsError
        ? { kind: 'error', message: signalsError, retry: refreshSignals }
        : !userChart && !getAuthToken()
          ? { kind: 'noChart' }
          : !enabledCoinsLoaded
            // Which coins the bot trades is not known yet. Showing the matrix
            // now would list every coin as OFF while the bot may be trading it.
            ? enabledCoinsError ? { kind: 'error', message: coinsMessage, retry: retryEnabledCoins } : { kind: 'loading' }
            : { kind: 'ready' };

  const outlookRows: OutlookRow[] = OUTLOOK_COINS.map(coin => {
    const pred = predictions[coin];
    const current = signals.find(s => s.coin === coin);
    return {
      coin,
      now: current ? callOf(current.action).word : null,
      when: formatTime(pred),
      change: getDirection(pred, coin),
      reason: pred?.hoursUntil ? pred.nextChangeReason : null,
    };
  });

  const coinsRef = useRef<HTMLDivElement>(null);
  const coinsBoard = (wide: boolean, everyCoin = false) => (
    <BotCoins
      status={coinsStatus}
      signals={signals}
      enabledCoins={enabledCoins}
      pinnedCoins={pinnedCoins}
      onPin={pinCoin}
      onUnpin={unpinCoin}
      onToggle={(coin, on) => {
        // A coin switched off stays on the board as watched, so its card does
        // not vanish under the member's finger. They can stop watching it.
        if (!on) pinCoin(coin);
        void updateSignal(coin, on);
      }}
      toggling={botLoading}
      holdingOf={holdingOf}
      onRefresh={refreshSignals}
      refreshing={loading || signalsLoading}
      wide={wide}
      everyCoin={everyCoin}
    />
  );

  const chartSwitch = (
    <Switch
      checked={!status.ignorePersonalLuck}
      onChange={(withChart) => { void toggleIgnorePersonalLuck(!withChart); }}
      disabled={loading || !bot.known}
      label="Combine with your chart"
      description={status.ignorePersonalLuck
        ? 'Asset only: the coins’ own signals. Your natal chart is not factored in.'
        : 'Combined: each coin’s transits count 70%, your personal luck 30%.'}
    />
  );

  const outlook = (
    <Section title="Next 72 hours" className="min-w-0">
      <BotOutlook dailyStrategy={dailyStrategy} hasChart={!!userChart} loading={predictionsLoading} rows={outlookRows} />
    </Section>
  );

  // ── Setup: a member without a trading wallet ──
  if (bot.known && (setupActive || bot.action === 'setup')) {
    return (
      <Page>
        <PageHeader title="Set up the Magician" lead="Five short steps. Nothing trades until you press Start." />
        <BotSetup
          index={setupStep}
          onBack={() => { setSetupError(null); setSetupStep(step => Math.max(0, step - 1)); }}
          onContinue={() => { void continueSetup(); }}
          busy={loading}
          error={setupError ?? (setupStep === 0 || setupStep === 4 ? keyError : null)}
          privy={PRIVY_SETUP}
          wallet={PRIVY_SETUP
            ? <PrivyAgentSetupButton onDone={() => { setWalletReady(true); setSetupError(null); void refreshStatus(); }} />
            : (
              <AgentKeyFields
                masterWallet={masterWalletInput}
                onMasterWallet={setMasterWalletInput}
                apiKey={apiKeyInput}
                onApiKey={setApiKeyInput}
                invalid={!!keyError}
              />
            )}
          strategy={<div className="flex flex-col gap-8"><BotStrategySelect onActiveChange={setStrategyActive} />{chartSwitch}</div>}
          budget={<BotBudgetSlider balance={balancesLoaded ? balances.perpBalance : null} onBudgetChange={setBudgetPct} />}
          coins={coinsBoard(false, true)}
          summary={{
            wallet: status.masterWalletAddress ?? null,
            walletReady: walletReady || status.hasApiKey || (!PRIVY_SETUP && /^0x[a-fA-F0-9]{40}$/.test(masterWalletInput) && /^0x[a-fA-F0-9]{64}$/.test(apiKeyInput)),
            strategy: strategyActive ? strategyLabel(strategyActive) : null,
            budget: budgetPct,
            coins: [...enabledCoins],
            withChart: bot.known ? !status.ignorePersonalLuck : null,
          }}
        />
        {outlook}
      </Page>
    );
  }

  const closeTarget = confirmClose;
  return (
    <Page wide>
      <PageHeader title="The Magician" />

      <BotHero
        bot={bot}
        busy={loading}
        onToggle={() => { void handleBotToggle(); }}
        actionDone={actionDone}
        error={error}
        calls={callsState}
        onClearPause={() => { setPauseResult(null); setPauseOpen(true); }}
        onChooseCoins={() => coinsRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' })}
      />

      {/* The desk-style ledger needs the whole row. */}
      {status.hasApiKey && (
        <Section
          title={<>Open positions <span className="text-[0.62em] tabular-nums text-ink-muted">{positionsLoaded ? positions.length : "—"}</span></>}
          actions={
            <>
              {lastPositionUpdate && <span className="text-[14px] tabular-nums text-ink-muted">Updated {clock(lastPositionUpdate)}</span>}
              <IconButton icon="refresh" label="Read the positions again" onClick={() => { void fetchLivePositions(); }} disabled={positionsLoading} />
            </>
          }
        >
          <BotPositions
            shown={positionsShown}
            positions={positions}
            partial={positionsPartial}
            manualCoins={manualCoins}
            summary={accountSummary}
            onClose={(p) => setConfirmClose(positions.find(x => x.coin === p.coin) ?? null)}
            closing={closing}
            notice={closeNotice}
            onRetry={retryPositions}
          />
        </Section>
      )}

      <div className="grid gap-14 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)] lg:gap-8">
        {status.hasApiKey && (
          <Section
            title="Recent trades"
            actions={trades.length > 0 ? (
              <span className="text-[14px] tabular-nums text-ink-muted">
                {trades.length > 10 ? `Latest 10 of ${trades.length}` : `${trades.length} ${trades.length === 1 ? 'trade' : 'trades'}`}
              </span>
            ) : undefined}
            className="min-w-0"
          >
            <BotActivity trades={trades} />
          </Section>
        )}
        {outlook}
      </div>

      <Section title="Coins" id="bot-coins">
        <div ref={coinsRef} className="scroll-mt-24">{coinsBoard(true)}</div>
      </Section>

      <Section title="How it trades">
        <div className="grid gap-5 lg:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)]">
          <Card className="flex flex-col gap-5">
            <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">Strategy</h3>
            <BotStrategySelect />
          </Card>
          <div className="flex min-w-0 flex-col gap-5">
            <Card className="flex flex-col gap-5">
              <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">Budget</h3>
              <BotBudgetSlider balance={balancesLoaded ? balances.perpBalance : null} />
            </Card>
            <Card className="flex flex-1 flex-col gap-5">
              <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">Signals</h3>
              {chartSwitch}
            </Card>
          </div>
        </div>
      </Section>

      {status.hasApiKey && (
        <Section title="Wallet">
          <BotWallet
            balances={balances}
            balancesLoaded={balancesLoaded}
            refreshing={loading}
            onRefresh={() => { void fetchBalances(); }}
            masterWalletAddress={status.masterWalletAddress}
            apiWalletAddress={status.apiWalletAddress}
            onMove={(direction) => { setTransferDirection(direction); setTransferOpen(true); }}
          />
        </Section>
      )}

      <TransferSheet
        open={transferOpen}
        onClose={() => setTransferOpen(false)}
        direction={transferDirection}
        balances={balances}
        balancesLoaded={balancesLoaded}
        withdrawable={accountSummary?.withdrawable}
        loading={loading}
        transfer={transfer}
        fetchBalances={fetchBalances}
      />

      <Sheet
        open={!!closeTarget}
        onClose={() => setConfirmClose(null)}
        title={closeTarget ? `Close your ${closeTarget.coin} ${closeTarget.side === 'LONG' ? 'long' : 'short'}?` : ''}
        description={closeTarget ? `It closes at market on Hyperliquid, and the bot is switched off for ${closeTarget.coin} so it does not open it again.` : undefined}
        footer={
          <>
            <Button variant="text" onClick={() => setConfirmClose(null)} className="mr-auto sm:mr-0">Keep it open</Button>
            <Button variant="danger" size="lg" onClick={() => { if (closeTarget) void closePosition(closeTarget); }}>
              Close at market
            </Button>
          </>
        }
      >
        {closeTarget && (
          <dl className="grid grid-cols-2 gap-x-6 gap-y-4 rounded-[18px] bg-mist p-5">
            {[
              { label: 'Size', value: `${qty(closeTarget.size)} ${closeTarget.coin}` },
              { label: 'Entry', value: price(closeTarget.entryPrice) },
              { label: 'Mark', value: price(closeTarget.currentPrice) },
              { label: 'Profit now', value: signedUsd(closeTarget.pnl), tone: closeTarget.pnl >= 0 ? 'text-gold-ink' : 'text-rose-ink' },
            ].map(f => (
              <div key={f.label} className="flex flex-col gap-1">
                <dt className="text-[14px] text-ink-muted">{f.label}</dt>
                <dd className={`text-[18px] font-semibold tabular-nums ${f.tone ?? 'text-ink'}`}>{f.value}</dd>
              </div>
            ))}
          </dl>
        )}
      </Sheet>

      <Sheet
        open={pauseOpen}
        onClose={() => setPauseOpen(false)}
        title="Clear the daily-loss pause?"
        description="If the bot paused itself for the day after a false alarm, this clears the pause. It resumes trading within about a minute."
        footer={
          pauseResult?.tone === 'ok'
            ? <Button size="lg" onClick={() => setPauseOpen(false)}>Done</Button>
            : <Button size="lg" onClick={() => { void clearPause(); }} disabled={pauseBusy}>{pauseBusy ? 'Clearing…' : 'Clear the pause'}</Button>
        }
      >
        {pauseResult ? <Notice tone={pauseResult.tone}>{pauseResult.text}</Notice> : <span className="sr-only">Nothing has been cleared yet.</span>}
      </Sheet>

    </Page>
  );
}
