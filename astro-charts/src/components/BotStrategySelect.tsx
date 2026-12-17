import { useCallback, useEffect, useRef, useState } from 'react';
import { getAuthToken } from '../utils/api';
import { BOT_SIGNALS_STORAGE_KEY, notifyBotSignalsChanged, strategyLabel, type BotStrategy } from '../utils/bot-signal';
import { loadBotStrategy, saveBotStrategy } from '../utils/bot-strategy-api';
import { Button, ChoiceCards, cn, ReadMore, Skeleton } from '../redesign/ui';

const STRATEGIES: { value: BotStrategy; title: string; description: string }[] = [
  { value: 'revised', title: 'Revised scorer', description: 'Holds position units, with the bot’s own risk controls.' },
  { value: 'archived-daily-v1', title: 'Archived daily', description: 'The historical daily scorer with the default bot guards.' },
  { value: 'website-backtest-v1', title: 'Website backtest', description: 'The original website rules, decided once a day.' },
];

/** Each strategy in full: what it trades and which guards still apply. */
const IN_FULL: Record<BotStrategy, string> = {
  'website-backtest-v1':
    'Original website rules for BTC, ETH, SOL, DOGE, ZEC and HYPE: asset-only signals and daily exposure adjustments. WAIT keeps the previous target; NO TRADE and volatile signals close it. This policy has no added price stop, confidence filter, daily-loss pause, personal-day filter or predicted exit schedule. Budget, allocation, position and exchange limits still apply. Other assets cannot open trades in this mode.',
  'archived-daily-v1':
    'Historical daily scorer with default bot guards. It shares its scoring rules with the website policy for most supported assets, so their scores can match even though execution rules differ. Stops, cooldowns and budget limits remain active.',
  revised: 'Revised astrology scorer with the bot’s existing position management and risk controls.',
};

export function BotStrategySelect({ onActiveChange }: {
  /** Hears the strategy the server holds (null while it is not known). */
  onActiveChange?: (active: BotStrategy | null) => void;
} = {}) {
  const [active, setActive] = useState<BotStrategy | null>(null);
  const [choice, setChoice] = useState<BotStrategy | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const generation = useRef(0);
  const saving = useRef(false);
  const heard = useRef(onActiveChange);
  useEffect(() => { heard.current = onActiveChange; });
  useEffect(() => { heard.current?.(active); }, [active]);

  const load = useCallback(async () => {
    const request = ++generation.current;
    const token = getAuthToken();
    saving.current = false;
    setBusy(false); setLoading(true); setActive(null); setChoice(null); setError('');
    try {
      if (!token) throw new Error('Sign in to choose a bot strategy.');
      const mode = await loadBotStrategy(token);
      if (request !== generation.current || getAuthToken() !== token) return;
      setActive(mode); setChoice(mode);
    } catch (e) {
      if (request === generation.current) setError(e instanceof Error ? e.message : 'Cannot load strategy');
    } finally {
      if (request === generation.current) setLoading(false);
    }
  }, []);

  useEffect(() => {
    const storage = (event: StorageEvent) => {
      if (event.key === 'auth_token' || event.key === BOT_SIGNALS_STORAGE_KEY) void load();
    };
    const focus = () => { if (!saving.current) void load(); };
    void load();
    window.addEventListener('auth-token-changed', load);
    window.addEventListener('storage', storage);
    window.addEventListener('focus', focus);
    return () => {
      ++generation.current;
      window.removeEventListener('auth-token-changed', load);
      window.removeEventListener('storage', storage);
      window.removeEventListener('focus', focus);
    };
  }, [load]);

  async function choose(mode: BotStrategy) {
    if (!active || mode === active || saving.current) return;
    const request = ++generation.current;
    const token = getAuthToken();
    saving.current = true;
    setChoice(mode); setBusy(true); setError('');
    try {
      if (!token) throw new Error('Sign in to change strategy');
      const confirmed = await saveBotStrategy(token, mode);
      if (request !== generation.current || getAuthToken() !== token) return;
      setActive(confirmed); setChoice(confirmed);
      notifyBotSignalsChanged();
    } catch (e) {
      if (request !== generation.current || getAuthToken() !== token) return;
      setError(e instanceof Error ? e.message : 'Strategy could not be saved');
      // The POST may have succeeded even if its response was lost. Resolve
      // the server's actual selection instead of asserting the old one.
      try {
        const confirmed = token ? await loadBotStrategy(token) : null;
        if (request !== generation.current || getAuthToken() !== token) return;
        setActive(confirmed); setChoice(confirmed);
      } catch {
        if (request === generation.current) { setActive(null); setChoice(null); }
      }
      if (request === generation.current) notifyBotSignalsChanged();
    } finally {
      if (request === generation.current) { saving.current = false; setBusy(false); }
    }
  }

  const locked = loading || busy || !active;
  return (
    <div className="flex w-full min-w-0 flex-col gap-4">
      {choice ? (
        <fieldset disabled={locked} className={cn('m-0 min-w-0 border-0 p-0 transition-opacity', busy && 'opacity-70')}>
          <legend className="sr-only">Bot strategy</legend>
          <ChoiceCards
            label="Bot strategy"
            value={choice}
            onChange={mode => void choose(mode)}
            columns={1}
            options={STRATEGIES.map(s => ({ value: s.value, title: s.title, description: s.description }))}
          />
        </fieldset>
      ) : loading ? (
        <div aria-hidden="true" className="flex flex-col gap-3">
          {STRATEGIES.map(s => <Skeleton key={s.value} className="h-[74px] w-full rounded-[16px]" />)}
        </div>
      ) : null}
      <p role="status" aria-live="polite" className={cn('text-[14px] font-semibold', active || busy ? 'text-ink-muted' : 'text-rose-ink')}>
        {busy ? `Saving ${strategyLabel(choice ?? undefined)}…`
          : loading ? <span className="sr-only">Checking your saved strategy</span>
          : active ? 'Saved to your account. A new choice applies to your live bot at once.' : 'Your strategy could not be checked.'}
      </p>
      {active && (
        <ReadMore label={`How ${strategyLabel(active).toLowerCase()} trades`}>
          <p className="max-w-[62ch] text-[15px] leading-relaxed text-ink-2">{IN_FULL[active]}</p>
        </ReadMore>
      )}
      {error && <p role="alert" className="text-[14px] font-medium text-rose-ink">{error}</p>}
      {!active && !loading && !busy && (
        <Button variant="quiet" icon="refresh" onClick={() => void load()} className="self-start">
          Reload saved strategy
        </Button>
      )}
    </div>
  );
}
