import { useState, useEffect, useMemo, type ReactNode } from 'react';
import { NatalChartWheel } from './NatalChartWheel';
import { SignGlyph, PlanetGlyph } from './ui/Glyph';
import { TransitTracker } from './TransitTracker';
import { RealTimeChart } from './RealTimeChart';
import { WeightedOutlook } from './WeightedOutlook';
import { AstroExplainModal } from './ui/AstroExplainModal';
import { calculateNatalChart, getPersonalizedFibonacciReport } from '../utils/astrology';
import type { NatalChart, PersonalizedFibonacciReport, PersonalizedFibAspect } from '../utils/astrology';
import { financialHouseReading, FINANCIAL_HOUSE_DEEP } from '../utils/astro-explain';
import type { FinancialHouseReading } from '../utils/astro-explain';
import '../styles/screens/crypto.css';
import {
  AssetLogo, AssetWatermark, Button, Card, cn, Collapse, DateWheels, Disclosure, Field, hasAssetLogo, Icon, IconButton,
  Label, Meter, Page, PageHeader, Panel, PlaceSearch, ReadMore, Section, StateLabel, Stepper, TextInput, TimeWheels,
  type MarkKind, type StepDef,
} from '../redesign/ui';
import { getAuthToken } from '../utils/api';

interface CustomCrypto {
  id: string;
  name: string;
  symbol: string;
  genesisDate: Date;
  latitude: number;
  longitude: number;
  location: string;
}

interface SavedCrypto extends CustomCrypto {
  chart: NatalChart;
  fibReport: PersonalizedFibonacciReport;
}

const MONEY_HOUSES_LIST = [2, 8, 11];

/** The engine's strings carry Unicode planet glyphs; the design draws glyphs as SVG only. */
function stripGlyphs(s: string): string {
  return s.replace(/[\u2600-\u26FF]|\uFE0E|\uFE0F/g, '').replace(/\s{2,}/g, ' ').trim();
}

const fmtGenesisDate = (d: Date) => d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric', timeZone: 'UTC' });
const fmtGenesisTime = (d: Date) =>
  `${d.toLocaleTimeString('en-US', { hour12: false, hour: '2-digit', minute: '2-digit', second: '2-digit', timeZone: 'UTC' })} UTC`;
const fmtCoord = (n: number) => `${n.toFixed(4)}°`.replace('-', '−');

// Common crypto genesis data for quick selection
const POPULAR_CRYPTOS: Omit<CustomCrypto, 'id'>[] = [
  {
    name: 'Litecoin',
    symbol: 'LTC',
    genesisDate: new Date('2011-10-07T07:31:05Z'),
    latitude: 37.7749,
    longitude: -122.4194,
    location: 'San Francisco, CA (Creator Location)',
  },
  {
    name: 'Dogecoin',
    symbol: 'DOGE',
    genesisDate: new Date('2013-12-06T22:00:00Z'),
    latitude: 34.0522,
    longitude: -118.2437,
    location: 'Los Angeles, CA (Creator Location)',
  },
  {
    name: 'Ripple (XRP)',
    symbol: 'XRP',
    genesisDate: new Date('2012-01-01T00:00:00Z'),
    latitude: 37.7749,
    longitude: -122.4194,
    location: 'San Francisco, CA (Ripple Labs)',
  },
  {
    name: 'Cardano',
    symbol: 'ADA',
    genesisDate: new Date('2017-09-29T21:44:51Z'),
    latitude: 47.5162,
    longitude: 14.5501,
    location: 'Zug, Switzerland (IOHK)',
  },
  {
    name: 'Solana',
    symbol: 'SOL',
    genesisDate: new Date('2020-03-16T00:00:00Z'),
    latitude: 37.7749,
    longitude: -122.4194,
    location: 'San Francisco, CA (Solana Labs)',
  },
  {
    name: 'Polkadot',
    symbol: 'DOT',
    genesisDate: new Date('2020-05-26T00:00:00Z'),
    latitude: 47.5162,
    longitude: 14.5501,
    location: 'Zug, Switzerland (Web3 Foundation)',
  },
  {
    name: 'Chainlink',
    symbol: 'LINK',
    genesisDate: new Date('2017-09-19T00:00:00Z'),
    latitude: 37.3861,
    longitude: -122.0839,
    location: 'Mountain View, CA',
  },
  {
    name: 'Avalanche',
    symbol: 'AVAX',
    genesisDate: new Date('2020-09-21T00:00:00Z'),
    latitude: 40.7128,
    longitude: -74.0060,
    location: 'New York, NY (Ava Labs)',
  },
];

// localStorage key for custom cryptos
const CUSTOM_CRYPTOS_STORAGE_KEY = 'astrocharts_custom_cryptos';

// Helper to save custom cryptos to localStorage (minimal data only)
function saveCustomCryptosToStorage(cryptos: SavedCrypto[]) {
  try {
    const toStore = cryptos.map(c => ({
      id: c.id,
      name: c.name,
      symbol: c.symbol,
      genesisDate: c.genesisDate.toISOString(),
      latitude: c.latitude,
      longitude: c.longitude,
      location: c.location,
    }));
    localStorage.setItem(CUSTOM_CRYPTOS_STORAGE_KEY, JSON.stringify(toStore));
  } catch (e) {
    console.error('Failed to save custom cryptos:', e);
  }
}

// A member's custom coins are kept with their account: only they see them and
// only their own readings and bot use them. The server reads a custom coin
// from the chart saved here, never from one sent with a later request.
type AccountCoin = { symbol: string; name?: string | null; birthDate: string; latitude: number; longitude: number };
type AccountReply = { ok: boolean; message?: string };

async function accountRequest(path: string, init: RequestInit): Promise<{ status: number; body: Record<string, unknown> } | null> {
  const token = getAuthToken();
  if (!token) return null;
  try {
    const res = await fetch(path, {
      ...init,
      headers: { 'Authorization': `Bearer ${token}`, 'Content-Type': 'application/json' },
    });
    const body = await res.json().catch(() => ({}));
    return { status: res.status, body: body && typeof body === 'object' ? body : {} };
  } catch {
    return null;
  }
}

// Coins whose chart this session has already sent, keyed by symbol and chart.
const sentToAccount = new Set<string>();

async function saveCoinToAccount(c: { symbol: string; name: string; genesisDate: Date; latitude: number; longitude: number }): Promise<AccountReply> {
  const key = `${c.symbol}|${c.genesisDate.toISOString()}|${c.latitude}|${c.longitude}|${c.name}`;
  if (sentToAccount.has(key)) return { ok: true };
  const reply = await accountRequest('/api/bot-internal/custom-asset', {
    method: 'POST',
    body: JSON.stringify({ symbol: c.symbol, birthDate: c.genesisDate.toISOString(), latitude: c.latitude, longitude: c.longitude, name: c.name }),
  });
  if (!reply) return { ok: false };
  if (reply.status === 200) {
    sentToAccount.add(key);
    return { ok: true };
  }
  // 409 = the account holds its maximum, or the bot is trading this coin on
  // another chart; 429 = too many chart changes this month.
  const limited = reply.status === 409 || reply.status === 429;
  return { ok: false, message: limited && typeof reply.body.error === 'string' ? reply.body.error : undefined };
}

async function removeCoinFromAccount(symbol: string): Promise<AccountReply> {
  // Signed out: the coin only ever lived in this browser.
  if (!getAuthToken()) return { ok: true };
  const reply = await accountRequest(`/api/bot-internal/custom-asset/${encodeURIComponent(symbol)}`, { method: 'DELETE' });
  if (reply && reply.status === 200) return { ok: true };
  // Not a member (any more): the account's coins are out of reach either way,
  // so the browser's list is the member's to edit.
  if (reply && (reply.status === 401 || reply.status === 402)) return { ok: true };
  // A symbol the account can never hold (it refuses the name itself), so the
  // coin only ever lived in this browser.
  if (reply && (reply.status === 400 || reply.status === 404)) return { ok: true };
  if (reply && reply.status === 409) {
    return { ok: false, message: typeof reply.body.error === 'string' ? reply.body.error : 'Turn the bot off for this coin before removing it.' };
  }
  // No answer, or the account is busy: the coin is still on the account, and
  // taking it off this page would only bring it back on the next visit.
  return { ok: false, message: 'Could not reach your account just now. Try again in a moment.' };
}

async function loadAccountCoins(): Promise<AccountCoin[] | null> {
  const reply = await accountRequest('/api/bot-internal/custom-assets', { method: 'GET' });
  if (!reply || reply.status !== 200 || !Array.isArray(reply.body.coins)) return null;
  return (reply.body.coins as AccountCoin[]).filter(c =>
    c && typeof c.symbol === 'string' && typeof c.birthDate === 'string'
    && Number.isFinite(c.latitude) && Number.isFinite(c.longitude)
    && !Number.isNaN(new Date(c.birthDate).getTime()));
}

// Helper to load custom cryptos from localStorage
function loadCustomCryptosFromStorage(): SavedCrypto[] {
  try {
    const stored = localStorage.getItem(CUSTOM_CRYPTOS_STORAGE_KEY);
    if (!stored) return [];

    const parsed = JSON.parse(stored) as Array<{
      id: string;
      name: string;
      symbol: string;
      genesisDate: string;
      latitude: number;
      longitude: number;
      location: string;
    }>;

    return parsed.map(item => {
      const genesisDate = new Date(item.genesisDate);
      const chart = calculateNatalChart(genesisDate, item.latitude, item.longitude);
      const fibReport = getPersonalizedFibonacciReport(chart, item.name, new Date());
      return {
        id: item.id,
        name: item.name,
        symbol: item.symbol,
        genesisDate,
        latitude: item.latitude,
        longitude: item.longitude,
        location: item.location,
        chart,
        fibReport,
      };
    });
  } catch (e) {
    console.error('Failed to load custom cryptos:', e);
    return [];
  }
}

// Export function to get custom cryptos from outside this component
export function getCustomCryptosFromStorage(): Array<{
  symbol: string;
  name: string;
  genesisDate: Date;
  latitude: number;
  longitude: number;
  location: string;
}> {
  try {
    const stored = localStorage.getItem(CUSTOM_CRYPTOS_STORAGE_KEY);
    if (!stored) return [];
    const parsed = JSON.parse(stored);
    return parsed.map((item: { symbol: string; name: string; genesisDate: string; latitude: number; longitude: number; location: string }) => ({
      ...item,
      genesisDate: new Date(item.genesisDate),
    }));
  } catch {
    return [];
  }
}

export function CustomCryptoSection() {
  const [savedCryptos, setSavedCryptos] = useState<SavedCrypto[]>(() => loadCustomCryptosFromStorage());
  const [selectedCryptoId, setSelectedCryptoId] = useState<string | null>(null);
  const [showForm, setShowForm] = useState(false);
  const [showQuickAdd, setShowQuickAdd] = useState(false);
  const [lastRefresh, setLastRefresh] = useState<number>(Date.now());
  const [notice, setNotice] = useState<string | null>(null);

  // Save to localStorage whenever cryptos change, including the empty list
  // after the last coin is removed.
  useEffect(() => {
    saveCustomCryptosToStorage(savedCryptos);
  }, [savedCryptos]);

  // Once per visit: show the coins saved with the account that this browser
  // does not have yet, and save this browser's coins to the account.
  useEffect(() => {
    let live = true;
    (async () => {
      const account = await loadAccountCoins();
      if (!live || !account) return;
      const local = loadCustomCryptosFromStorage();
      const have = new Set(local.map(c => c.symbol));
      const missing = account.filter(c => !have.has(c.symbol)).map(c => {
        const genesisDate = new Date(c.birthDate);
        const name = c.name || c.symbol;
        const chart = calculateNatalChart(genesisDate, c.latitude, c.longitude);
        return {
          id: `account-${c.symbol}`,
          name,
          symbol: c.symbol,
          genesisDate,
          latitude: c.latitude,
          longitude: c.longitude,
          location: 'Unknown',
          chart,
          fibReport: getPersonalizedFibonacciReport(chart, name, new Date()),
        };
      });
      if (missing.length > 0) {
        setSavedCryptos(current => {
          const present = new Set(current.map(c => c.symbol));
          return [...current, ...missing.filter(c => !present.has(c.symbol))];
        });
      }
      const onAccount = new Set(account.map(c => c.symbol));
      for (const coin of local) {
        if (!live) return;
        if (onAccount.has(coin.symbol)) continue;
        const reply = await saveCoinToAccount(coin);
        if (live && reply.message) {
          setNotice(`${coin.symbol} is saved on this device only. ${reply.message}`);
          break;
        }
      }
    })();
    return () => { live = false; };
  }, []);

  // Select first crypto if none selected but cryptos exist
  useEffect(() => {
    if (savedCryptos.length > 0 && !selectedCryptoId) {
      setSelectedCryptoId(savedCryptos[0].id);
    }
  }, [savedCryptos, selectedCryptoId]);

  // Auto-refresh every 60 seconds to keep Fibonacci reports fresh
  useEffect(() => {
    const refreshInterval = setInterval(() => {
      setLastRefresh(Date.now());
    }, 60000);
    return () => clearInterval(refreshInterval);
  }, []);

  // Recalculate Fibonacci reports when lastRefresh changes
  useEffect(() => {
    if (savedCryptos.length > 0) {
      const now = new Date();
      const updatedCryptos = savedCryptos.map(crypto => ({
        ...crypto,
        fibReport: getPersonalizedFibonacciReport(crypto.chart, crypto.name, now),
      }));
      setSavedCryptos(updatedCryptos);
    }
  }, [lastRefresh]); // Only re-run when lastRefresh changes, not when savedCryptos changes

  // Form state
  const [formData, setFormData] = useState({
    name: '',
    symbol: '',
    date: '',
    time: '00:00',
    location: '',
    latitude: 0,
    longitude: 0,
  });

  const handleAddCrypto = () => {
    if (!formData.name || !formData.symbol || !formData.date) {
      alert('Please fill in the name, symbol, and genesis date');
      return;
    }

    const symbol = formData.symbol.toUpperCase();
    if (savedCryptos.some(c => c.symbol === symbol)) {
      alert(`You already have ${symbol}. Remove it first to give it a different chart.`);
      return;
    }

    const [year, month, day] = formData.date.split('-').map(Number);
    const [hours, minutes] = formData.time.split(':').map(Number);
    const genesisDate = new Date(Date.UTC(year, month - 1, day, hours, minutes));

    const id = `custom-${Date.now()}`;
    const chart = calculateNatalChart(genesisDate, formData.latitude, formData.longitude);
    const fibReport = getPersonalizedFibonacciReport(chart, formData.name, new Date());

    const newCrypto: SavedCrypto = {
      id,
      name: formData.name,
      symbol: formData.symbol.toUpperCase(),
      genesisDate,
      latitude: formData.latitude,
      longitude: formData.longitude,
      location: formData.location || 'Unknown',
      chart,
      fibReport,
    };

    setSavedCryptos([...savedCryptos, newCrypto]);
    setSelectedCryptoId(id);
    keepOnAccount(newCrypto);
    setShowForm(false);
    setFormData({
      name: '',
      symbol: '',
      date: '',
      time: '00:00',
      location: '',
      latitude: 0,
      longitude: 0,
    });
  };

  // A coin the account cannot take stays usable on this device; say why.
  const keepOnAccount = (coin: SavedCrypto) => {
    setNotice(null);
    void saveCoinToAccount(coin).then(reply => {
      if (reply.message) setNotice(`${coin.symbol} is saved on this device only. ${reply.message}`);
    });
  };

  const handleQuickAdd = (crypto: Omit<CustomCrypto, 'id'>) => {
    if (savedCryptos.some(c => c.symbol === crypto.symbol)) return;
    const id = `popular-${crypto.symbol}-${Date.now()}`;
    const chart = calculateNatalChart(crypto.genesisDate, crypto.latitude, crypto.longitude);
    const fibReport = getPersonalizedFibonacciReport(chart, crypto.name, new Date());

    const newCrypto: SavedCrypto = {
      id,
      ...crypto,
      chart,
      fibReport,
    };

    setSavedCryptos([...savedCryptos, newCrypto]);
    setSelectedCryptoId(id);
    keepOnAccount(newCrypto);
    setShowQuickAdd(false);
  };

  const handleRemoveCrypto = async (id: string) => {
    const coin = savedCryptos.find(c => c.id === id);
    if (!coin) return;
    setNotice(null);
    // The account refuses while the bot is trading this coin.
    const reply = await removeCoinFromAccount(coin.symbol);
    if (!reply.ok) {
      setNotice(`${coin.symbol} was not removed. ${reply.message ?? ''}`.trim());
      return;
    }
    const next = savedCryptos.find(c => c.id !== id)?.id ?? null;
    setSavedCryptos(current => current.filter(c => c.id !== id));
    setSelectedCryptoId(selected => (selected === id ? next : selected));
  };

  const selectedCrypto = savedCryptos.find(c => c.id === selectedCryptoId);
  const genesisDate = selectedCrypto ? fmtGenesisDate(selectedCrypto.genesisDate) : '';

  // REDESIGN: the add form is a Stepper, one question per step. Back keeps what was typed;
  // Continue checks only its own step. handleAddCrypto runs unchanged at the end.
  const [step, setStep] = useState(0);
  const [stepError, setStepError] = useState<string | undefined>();
  const today = new Date().toISOString().slice(0, 10);
  const genesisValue = formData.date || DEFAULT_GENESIS;
  // From the date step on, the date on the wheels is the one shown in the summary.
  const shownDate = formData.date || (step >= 1 ? genesisValue : '');

  // A live reading of the chart being entered, for the summary beside the steps.
  const preview = useMemo(() => {
    if (!shownDate) return null;
    const [year, month, day] = shownDate.split('-').map(Number);
    const [hours, minutes] = formData.time.split(':').map(Number);
    return calculateNatalChart(new Date(Date.UTC(year, month - 1, day, hours, minutes)), formData.latitude, formData.longitude);
  }, [shownDate, formData.time, formData.latitude, formData.longitude]);

  const toggleForm = () => {
    setShowForm(!showForm);
    setStep(0);
    setStepError(undefined);
  };

  const continueStep = () => {
    if (step === 0) {
      if (!formData.symbol.trim() || !formData.name.trim()) {
        setStepError('Give the coin a symbol and a name.');
        return;
      }
      if (savedCryptos.some(c => c.symbol === formData.symbol.toUpperCase())) {
        setStepError(`You already have ${formData.symbol.toUpperCase()}. Remove it first to give it a different chart.`);
        return;
      }
    }
    // The wheels always show a date; the one on show is the one chosen.
    if (step === 1 && !formData.date) setFormData({ ...formData, date: genesisValue });
    setStepError(undefined);
    if (step < 2) {
      setStep(step + 1);
      return;
    }
    handleAddCrypto();
    setStep(0);
  };

  const steps: StepDef[] = [
    {
      id: 'coin',
      title: 'Which coin is it?',
      error: step === 0 ? stepError : undefined,
      content: (
        <div className="grid gap-5 sm:grid-cols-[minmax(0,180px)_minmax(0,1fr)]">
          <Field label="Symbol" htmlFor="cu-symbol">
            <TextInput
              id="cu-symbol"
              data-autofocus
              placeholder="PEPE"
              value={formData.symbol}
              onChange={(e) => setFormData({ ...formData, symbol: e.target.value.toUpperCase() })}
              maxLength={10}
              autoComplete="off"
              aria-invalid={!!stepError && !formData.symbol.trim()}
            />
          </Field>
          <Field label="Name" htmlFor="cu-name">
            <TextInput
              id="cu-name"
              placeholder="Pepe"
              value={formData.name}
              onChange={(e) => setFormData({ ...formData, name: e.target.value })}
              autoComplete="off"
              aria-invalid={!!stepError && !formData.name.trim()}
            />
          </Field>
        </div>
      ),
    },
    {
      id: 'genesis',
      title: 'When was its genesis block?',
      description: 'The genesis block’s timestamp is the token’s birth moment; its chart is cast from there.',
      content: (
        <div className="grid gap-6 md:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
          <div className="flex flex-col gap-2">
            <Label tone="muted">Date</Label>
            <DateWheels value={genesisValue} onChange={(date) => setFormData({ ...formData, date })} minYear={2008} maxDate={today} />
          </div>
          <div className="flex flex-col gap-2">
            <Label tone="muted">Time, UTC</Label>
            <TimeWheels value={formData.time} onChange={(time) => setFormData({ ...formData, time })} />
          </div>
        </div>
      ),
    },
    {
      id: 'place',
      title: 'Where was it launched?',
      description: 'The city of the first commit or token deploy. Without a place, the chart is cast at 0°, 0°.',
      content: (
        <div className="flex flex-col gap-5">
          <Field label="Launch place" htmlFor="cu-location">
            <PlaceSearch
              id="cu-location"
              value={formData.location}
              onType={(location) => setFormData({ ...formData, location })}
              onPick={(place) => setFormData({ ...formData, location: place.name, latitude: place.latitude, longitude: place.longitude })}
            />
          </Field>
          <Disclosure title="Enter the coordinates instead">
            <div className="grid gap-4 pt-1 sm:grid-cols-2">
              <Field label="Latitude" htmlFor="cu-lat" hint="North is positive, e.g. 37.7749">
                <CoordInput id="cu-lat" placeholder="37.7749" value={formData.latitude} onChange={(latitude) => setFormData({ ...formData, latitude })} />
              </Field>
              <Field label="Longitude" htmlFor="cu-lng" hint="East is positive, e.g. -122.4194">
                <CoordInput id="cu-lng" placeholder="-122.4194" value={formData.longitude} onChange={(longitude) => setFormData({ ...formData, longitude })} />
              </Field>
            </div>
          </Disclosure>
        </div>
      ),
    },
  ];

  const summary = (
    <div className="flex flex-col gap-5 rounded-[24px] bg-violet-wash p-5 md:p-6">
      <div className="flex items-center gap-2.5">
        <CoinMark sym={formData.symbol} size={22} />
        <p className="min-w-0 truncate font-display text-[26px] leading-tight text-ink">{formData.name || 'Your coin'}</p>
        {formData.symbol && <span className="text-[15px] font-bold text-ink-2">{formData.symbol}</span>}
      </div>
      <dl className="flex flex-col gap-3 text-[15px]">
        <div className="flex flex-col gap-0.5">
          <dt className="font-semibold text-ink-muted">Genesis</dt>
          <dd className="tabular-nums text-ink">{shownDate ? `${fmtGenesisDate(new Date(`${shownDate}T00:00:00Z`))}, ${formData.time} UTC` : 'Not chosen yet'}</dd>
        </div>
        <div className="flex flex-col gap-0.5">
          <dt className="font-semibold text-ink-muted">Place</dt>
          <dd className="text-ink">{formData.location || 'Not chosen'}</dd>
          <dd className="tabular-nums text-ink-2">{fmtCoord(formData.latitude)}, {fmtCoord(formData.longitude)}</dd>
        </div>
      </dl>
      {preview && (
        <dl className="grid grid-cols-3 gap-2">
          {([['Sun', preview.sun.sign], ['Moon', preview.moon.sign], ['Rising', preview.houses[0].sign]] as const).map(([what, sign]) => (
            <div key={what} className="flex min-w-0 flex-col gap-1">
              <dt className="text-[13px] font-semibold text-ink-muted">{what}</dt>
              <dd className="flex min-w-0 items-center gap-1.5 text-violet-ink">
                <SignGlyph sign={sign} size={15} />
                <span className="truncate text-[15px] font-semibold text-ink">{sign}</span>
              </dd>
            </div>
          ))}
        </dl>
      )}
    </div>
  );

  return (
    <Page wide>
      <PageHeader
        title="Custom crypto"
        lead="Cast the chart of any token from its genesis block, then follow its transits and Fibonacci timing."
      />

      <Section
        title="Your coins"
        actions={
          <>
            <Button size="sm" icon="plus" aria-expanded={showForm} onClick={toggleForm}>Add a coin</Button>
            <Button size="sm" variant="quiet" aria-expanded={showQuickAdd} onClick={() => setShowQuickAdd(!showQuickAdd)}>Quick add</Button>
          </>
        }
      >
        {notice && (
          <p role="status" className="flex items-start gap-2.5 rounded-[16px] bg-rose-soft px-4 py-3 text-[15px] leading-snug text-rose-ink">
            <Icon name="alert" size={18} className="mt-px" />
            {notice}
          </p>
        )}

        {/* Saved coins: tap one to read its chart below */}
        {savedCryptos.length > 0 ? (
          <div role="radiogroup" aria-label="Your coins" className="rd-noscrollbar -mx-4 flex snap-x snap-mandatory scroll-px-4 gap-3 overflow-x-auto px-4 pb-1 sm:-mx-6 sm:scroll-px-6 sm:px-6 md:mx-0 md:grid md:grid-cols-3 md:overflow-visible md:px-0 md:pb-0 xl:grid-cols-4">
            {savedCryptos.map((crypto) => {
              const selected = crypto.id === selectedCryptoId;
              return (
                <div key={crypto.id} className="relative w-[78%] max-w-[300px] shrink-0 snap-start md:w-auto md:max-w-none">
                  <button
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    onClick={() => setSelectedCryptoId(crypto.id)}
                    className={cn(
                      'flex h-full w-full flex-col gap-2 rounded-[20px] border p-4 pr-12 text-left transition-colors duration-200',
                      selected ? 'border-violet bg-violet-wash' : 'border-line bg-vellum hover:border-[#c4b9ec]',
                    )}
                  >
                    <span className="flex min-w-0 items-center gap-2">
                      <CoinMark sym={crypto.symbol} slot />
                      <span className="text-[17px] font-bold text-ink">{crypto.symbol}</span>
                      <span className="truncate text-[15px] text-ink-muted">{crypto.name}</span>
                    </span>
                    <span className="flex items-center gap-1.5 text-[15px] text-ink-2">
                      <SignGlyph sign={crypto.chart.sun.sign} size={15} className="text-violet-ink" />
                      Sun in {crypto.chart.sun.sign}
                    </span>
                    <span className="text-[14px] tabular-nums text-ink-muted">Born {fmtGenesisDate(crypto.genesisDate)}</span>
                  </button>
                  <IconButton
                    icon="trash"
                    size="sm"
                    label={`Remove ${crypto.symbol}`}
                    className="absolute right-2 top-2"
                    onClick={() => void handleRemoveCrypto(crypto.id)}
                  />
                </div>
              );
            })}
          </div>
        ) : !showForm && !showQuickAdd && (
          /* Empty state */
          <Panel className="flex flex-col items-start gap-3">
            <p className="font-display text-[28px] leading-tight text-ink">No custom coins yet</p>
            <p className="max-w-[56ch] text-[16px] leading-relaxed text-ink-2">
              Add any cryptocurrency to cast its natal chart from the genesis block, follow its transits and get its own Fibonacci timing. Use Add a coin, or Quick add for a popular one.
            </p>
          </Panel>
        )}

        {/* Add form */}
        {showForm && (
          <Panel className="flex flex-col gap-6">
            <div className="-mr-2 -mt-2 flex items-center justify-between gap-4">
              <h3 className="text-[19px] font-semibold text-ink">Add a coin</h3>
              <IconButton icon="close" label="Cancel adding a coin" onClick={toggleForm} />
            </div>
            <Stepper
              steps={steps}
              index={step}
              onBack={() => {
                setStepError(undefined);
                setStep(Math.max(0, step - 1));
              }}
              onContinue={continueStep}
              finishLabel="Cast the chart"
              aside={summary}
            />
          </Panel>
        )}

        {/* Quick add popular cryptos */}
        {showQuickAdd && (
          <Panel className="flex flex-col gap-6">
            <div className="-mr-2 -mt-2 flex items-start justify-between gap-4">
              <div className="flex flex-col gap-1">
                <h3 className="text-[19px] font-semibold text-ink">Quick add</h3>
                <p className="text-[16px] text-ink-2">Popular coins, their genesis data filled in.</p>
              </div>
              <IconButton icon="close" label="Close quick add" onClick={() => setShowQuickAdd(false)} />
            </div>
            <ul className="grid grid-cols-2 gap-3 md:grid-cols-4">
              {POPULAR_CRYPTOS.map((crypto) => {
                const isAdded = savedCryptos.some(s => s.symbol === crypto.symbol);
                return (
                  <li key={crypto.symbol} className="flex">
                    <button
                      type="button"
                      onClick={() => !isAdded && handleQuickAdd(crypto)}
                      disabled={isAdded}
                      className={cn(
                        'flex w-full flex-col gap-1.5 rounded-[18px] border p-4 text-left transition-colors duration-200',
                        isAdded ? 'cursor-default border-line bg-mist/60' : 'border-line bg-vellum hover:border-violet',
                      )}
                    >
                      <span className="flex items-center gap-2">
                        <CoinMark sym={crypto.symbol} slot />
                        <span className="text-[16px] font-bold text-ink">{crypto.symbol}</span>
                      </span>
                      <span className="text-[15px] leading-snug text-ink-2">{crypto.name}</span>
                      <span className="text-[14px] tabular-nums text-ink-muted">{fmtGenesisDate(crypto.genesisDate)}</span>
                      <span className="mt-auto pt-1">
                        {isAdded
                          ? <StateLabel kind="flow" className="text-[14px]">Added</StateLabel>
                          : <span className="inline-flex items-center gap-1 text-[14px] font-semibold text-violet-ink"><Icon name="plus" size={16} />Add</span>}
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </Panel>
        )}
      </Section>

      {/* Selected token: its full analysis */}
      {selectedCrypto && (
        <>
          {/* Genesis data: the coin's birth certificate */}
          <Section>
            <Panel className="relative isolate">
              <AssetWatermark symbol={selectedCrypto.symbol} />
              <div className="relative flex flex-col gap-8">
                <div className="flex flex-col gap-3">
                  <h2 className="flex flex-wrap items-baseline gap-x-4 gap-y-1">
                    <span className="font-display text-[40px] leading-[1.02] text-ink [text-wrap:balance] md:text-[60px]">{selectedCrypto.name}</span>
                    <span className="inline-flex items-center gap-2 self-center text-[18px] font-bold text-ink-2 md:mt-3">
                      <CoinMark sym={selectedCrypto.symbol} size={20} />
                      {selectedCrypto.symbol}
                    </span>
                  </h2>
                  <p className="flex flex-wrap gap-x-6 gap-y-2 text-[17px] text-ink-2">
                    <span className="inline-flex items-center gap-2"><SignGlyph sign={selectedCrypto.chart.sun.sign} size={17} className="text-violet-ink" />Sun in {selectedCrypto.chart.sun.sign}</span>
                    <span className="inline-flex items-center gap-2"><SignGlyph sign={selectedCrypto.chart.moon.sign} size={17} className="text-violet-ink" />Moon in {selectedCrypto.chart.moon.sign}</span>
                    <span className="inline-flex items-center gap-2"><SignGlyph sign={selectedCrypto.chart.houses[0].sign} size={17} className="text-violet-ink" />{selectedCrypto.chart.houses[0].sign} rising</span>
                  </p>
                </div>
                <dl className="grid grid-cols-2 gap-x-8 gap-y-5 lg:grid-cols-4 lg:max-w-[880px]">
                  <div className="flex flex-col gap-1">
                    <dt className="text-[14px] font-semibold text-ink-muted">Genesis date</dt>
                    <dd className="text-[17px] text-ink">{genesisDate}</dd>
                  </div>
                  <div className="flex flex-col gap-1">
                    <dt className="text-[14px] font-semibold text-ink-muted">Genesis time</dt>
                    <dd className="text-[17px] tabular-nums text-ink">{fmtGenesisTime(selectedCrypto.genesisDate)}</dd>
                  </div>
                  <div className="flex flex-col gap-1">
                    <dt className="text-[14px] font-semibold text-ink-muted">Location</dt>
                    <dd className="text-[17px] text-ink">{selectedCrypto.location}</dd>
                  </div>
                  <div className="flex flex-col gap-1">
                    <dt className="text-[14px] font-semibold text-ink-muted">Coordinates</dt>
                    <dd className="text-[17px] tabular-nums text-ink">{fmtCoord(selectedCrypto.latitude)}, {fmtCoord(selectedCrypto.longitude)}</dd>
                  </div>
                </dl>
              </div>
            </Panel>
          </Section>

          {/* Live price chart + weighted outlook */}
          <div className="grid items-start gap-5 xl:grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)]">
            <RealTimeChart symbol={selectedCrypto.symbol} height={240} interval="15m" variant="area" label={selectedCrypto.name} />
            <WeightedOutlook
              natalChart={selectedCrypto.chart}
              title={selectedCrypto.name}
              assetType="crypto"
              assetSymbol={selectedCrypto.symbol}
              assetBirthDate={selectedCrypto.genesisDate.toISOString()}
              assetLatitude={selectedCrypto.latitude}
              assetLongitude={selectedCrypto.longitude}
            />
          </div>

          {/* Natal wheel (it stays in view) + real-time transits */}
          <div className="grid gap-5 lg:grid-cols-2">
            <NatalChartWheel
              chart={selectedCrypto.chart}
              title={`${selectedCrypto.name} natal chart`}
              highlightMoneyHouses={true}
              showMoneyHouses={false}
              subject={selectedCrypto.name}
              centerLabel={selectedCrypto.symbol}
              centerSub={genesisDate}
              sticky
            />
            <TransitTracker
              assetSymbol={selectedCrypto.symbol}
              natalChart={selectedCrypto.chart}
              title={selectedCrypto.name}
              assetType="crypto"
            />
          </div>

          {/* Interpretation */}
          <Section title="Reading its chart">
            <CustomCryptoInterpretation crypto={selectedCrypto} />
          </Section>

          {/* Personalized Fibonacci analysis */}
          <PersonalizedFibCard report={selectedCrypto.fibReport} symbol={selectedCrypto.symbol} />
        </>
      )}
    </Page>
  );
}

const DEFAULT_GENESIS = '2021-01-01';

/** A coordinate field that keeps what is typed ("-", "37.") while the number follows it,
 *  and shows a place's coordinates when one is picked. */
function CoordInput({ id, value, onChange, placeholder }: { id: string; value: number; onChange: (value: number) => void; placeholder: string }) {
  const [text, setText] = useState(value ? String(value) : '');
  useEffect(() => {
    // A place was picked: show its coordinate. Typing never lands here.
    if ((parseFloat(text) || 0) !== value) setText(value ? String(value) : '');
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value]);
  return (
    <TextInput
      id={id}
      inputMode="decimal"
      placeholder={placeholder}
      value={text}
      onChange={(e) => {
        setText(e.target.value);
        onChange(parseFloat(e.target.value) || 0);
      }}
    />
  );
}

/** A coin's own mark before its ticker; `slot` keeps the space for coins without one. */
function CoinMark({ sym, size = 18, slot }: { sym: string; size?: number; slot?: boolean }) {
  if (hasAssetLogo(sym)) return <AssetLogo symbol={sym} size={size} className="text-ink-2" />;
  return slot ? <span aria-hidden="true" className="shrink-0" style={{ width: size, height: size }} /> : null;
}

interface PersonalizedFibCardProps {
  report: PersonalizedFibonacciReport;
  symbol: string;
}

/** Overall Fibonacci signal → state: bullish flows up, bearish is tested. */
function fibKind(signal: string): MarkKind {
  if (signal.includes('BULLISH')) return 'up';
  if (signal.includes('BEARISH')) return 'down';
  return 'rest';
}

const sentence = (s: string) => (s ? s.charAt(0).toUpperCase() + s.slice(1).toLowerCase() : s);

/** The engine shouts some phrases ("FIBONACCI CONFLUENCE: …"). Runs of two or more capitalised
 *  words, one of them four letters or longer, are set in sentence case; tickers stay. */
function calmCaps(s: string): string {
  return s.replace(/\b[A-Z][A-Z'-]+(?:\s+[A-Z][A-Z'-]+)+\b/g, (run: string, offset: number) => {
    if (!run.split(/\s+/).some((word) => word.replace(/[^A-Z]/g, '').length >= 4)) return run;
    const lower = run.toLowerCase();
    const opensSentence = offset === 0 || /[.:!?]\s*$/.test(s.slice(0, offset));
    return opensSentence ? lower.charAt(0).toUpperCase() + lower.slice(1) : lower;
  });
}
/** Engine text, ready to read: no pictographs, no shouting. */
const readable = (s: string) => calmCaps(stripGlyphs(s));

function FibPair({ aspect }: { aspect: PersonalizedFibAspect }) {
  return (
    <span className="inline-flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[16px] font-semibold text-ink">
      <span className="inline-flex items-center gap-1.5"><PlanetGlyph name={aspect.transitPlanet} size={16} strokeWidth={1.7} />{aspect.transitPlanet}</span>
      <span aria-hidden="true" className="px-0.5 text-violet-ink">→</span>
      <span className="inline-flex items-center gap-1.5"><PlanetGlyph name={aspect.natalPlanet} size={16} strokeWidth={1.7} />{aspect.natalPlanet}</span>
    </span>
  );
}

const FIB_DIRECTION: Record<PersonalizedFibAspect['direction'], string> = { EXACT: 'Exact', APPROACHING: 'Approaching', SEPARATING: 'Separating' };

/** The Fibonacci reading, closed until opened; its signal shows on the closed card. */
function PersonalizedFibCard({ report, symbol }: PersonalizedFibCardProps) {
  const [open, setOpen] = useState(false);
  const kind = fibKind(report.overallSignal);

  return (
    <Section>
      <Card className="flex flex-col">
        <button type="button" aria-expanded={open} onClick={() => setOpen(o => !o)} className="flex w-full flex-wrap items-center justify-between gap-x-6 gap-y-3 text-left">
          <span className="flex flex-col gap-2">
            <span className="font-display text-[28px] leading-tight text-ink md:text-[34px]">Fibonacci timing</span>
            <StateLabel kind={kind} className="text-[16px]">{sentence(report.overallSignal.replace('_', ' '))}</StateLabel>
          </span>
          <span className="inline-flex min-h-11 items-center gap-1.5 text-[16px] font-semibold text-violet-ink">
            {open ? 'Close' : 'Open the reading'}
            <Icon name="chevronDown" size={18} className="rd-chev rd-chev--nested" />
          </span>
        </button>

        <Collapse open={open}>
          <div className="flex flex-col gap-10 pt-8">
            <div className="flex flex-col gap-4">
              <p className="max-w-[64ch] text-[17px] leading-relaxed text-ink-2">Fibonacci planetary angles, tailored to {symbol}’s natal chart.</p>
              {report.fibConfluence && (
                <p className="flex items-start gap-2.5 rounded-[16px] bg-rose-soft px-4 py-3 text-[16px] font-medium leading-snug text-rose-ink">
                  <Icon name="alert" size={18} className="mt-0.5" />
                  {report.confluenceCount} Fibonacci points are converging: the reversal-zone alert is live.
                </p>
              )}
              <div className="flex flex-col gap-1.5 rounded-[18px] bg-violet-wash p-5">
                <Label>Trading insight</Label>
                <p className="text-[17px] leading-relaxed text-ink">{readable(report.tradingAdvice)}</p>
              </div>
            </div>

            {/* Active aspects */}
            {report.activeAspects.length > 0 && (
              <div className="flex flex-col gap-4">
                <h3 className="text-[19px] font-semibold text-ink">Active Fibonacci aspects ({report.activeAspects.length})</h3>
                <ul className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                  {report.activeAspects.map((aspect, idx) => (
                    <li key={idx} className="flex flex-col gap-2 rounded-[18px] border border-line p-4">
                      <FibPair aspect={aspect} />
                      <p className="flex flex-wrap items-baseline gap-x-3 gap-y-1 text-[14px] text-ink-muted">
                        <span className="font-semibold text-ink-2" title={`${aspect.exactAngle}°`}>{aspect.fibName}</span>
                        <span>orb <span className="tabular-nums">{aspect.orb.toFixed(1)}°</span></span>
                        <span className={cn('font-semibold', aspect.direction === 'EXACT' ? 'text-violet-ink' : 'text-ink-2')}>
                          {aspect.direction === 'APPROACHING' ? '→ ' : aspect.direction === 'SEPARATING' ? '← ' : ''}{FIB_DIRECTION[aspect.direction]}
                        </span>
                      </p>
                      <p className="text-[15px] leading-relaxed text-ink-2">{readable(aspect.significance)}</p>
                    </li>
                  ))}
                </ul>
              </div>
            )}

            <div className="grid gap-10 lg:grid-cols-2">
              {/* Upcoming aspects */}
              {report.upcomingAspects.length > 0 && (
                <div className="flex flex-col gap-3">
                  <h3 className="text-[19px] font-semibold text-ink">Coming Fibonacci aspects ({report.upcomingAspects.length})</h3>
                  <ul className="flex flex-col">
                    {report.upcomingAspects.slice(0, 5).map((aspect, idx) => (
                      <li key={idx} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-0.5 py-2">
                        <FibPair aspect={aspect} />
                        <span className="text-[15px] tabular-nums text-ink-2">{aspect.orb.toFixed(1)}° away</span>
                        <span className="text-[14px] text-ink-muted" title={`${aspect.exactAngle}°`}>{aspect.fibName}</span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              {/* Key dates */}
              {report.keyDates.length > 0 && (
                <div className="flex flex-col gap-3">
                  <h3 className="text-[19px] font-semibold text-ink">Dates to watch</h3>
                  <ul className="flex flex-col gap-3">
                    {report.keyDates.map((kd, idx) => (
                      <li key={idx} className="grid grid-cols-[64px_minmax(0,1fr)] gap-x-4 text-[15px]">
                        <span className="font-semibold tabular-nums text-ink">{kd.date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })}</span>
                        <span className="leading-snug text-ink-2">
                          {readable(kd.description)}
                          <span className={cn('font-semibold', kd.importance === 'HIGH' ? 'text-violet-ink' : 'text-ink-muted')}> · {sentence(kd.importance)} importance</span>
                        </span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
            </div>

            {/* Research & accuracy */}
            <FibonacciResearchSection />
          </div>
        </Collapse>
      </Card>
    </Section>
  );
}

function FibonacciResearchSection() {
  return (
    <Disclosure title="How reliable is Fibonacci astrology?">
      <div className="flex flex-col gap-8 pb-1 pt-3">
        <p className="max-w-[70ch] text-[16px] leading-relaxed text-ink-2">
          <strong className="font-semibold text-ink">Use it as one input, not the input.</strong>{' '}
          Fibonacci planetary aspects should carry <strong className="font-semibold text-ink">10-20% of your total analysis</strong>{' '}
          when you make trading decisions. Combine them with technical analysis, on-chain metrics and market sentiment.
        </p>

        <div className="grid gap-x-10 gap-y-8 md:grid-cols-2">
          <div className="flex flex-col gap-2.5">
            <h4 className="text-[16px] font-semibold text-ink">Historical accuracy</h4>
            <div className="flex items-center gap-3">
              <Meter value={55} tone="violet" className="flex-1" label="Historical accuracy, about 50 to 60%" />
              <span className="text-[15px] font-semibold tabular-nums text-ink">~50-60%</span>
            </div>
            <p className="text-[15px] leading-relaxed text-ink-2">
              Studies on financial astrology (W.D. Gann, Arch Crawford’s Crawford Perspectives) show
              <strong className="font-semibold text-ink"> 50-60% accuracy</strong> for major turning points when several indicators align.
              That is better than chance (50%) but not reliable alone.
            </p>
          </div>

          <div className="flex flex-col gap-2.5">
            <h4 className="text-[16px] font-semibold text-ink">Confluence means higher accuracy</h4>
            <p className="text-[15px] leading-relaxed text-ink-2">
              When <strong className="font-semibold text-ink">3 or more Fibonacci points converge</strong> (as now on this chart),
              historical studies show accuracy can rise to <strong className="font-semibold text-ink">65-70%</strong> for spotting
              reversal zones (not exact prices).
            </p>
            <ul className="flex flex-col gap-1 text-[15px] text-ink-2">
              <li>Single aspect: ~50% (barely better than chance)</li>
              <li>2 aspects: ~55%</li>
              <li>3+ aspects (confluence): ~65-70%</li>
            </ul>
          </div>

          <div className="flex flex-col gap-2.5">
            <h4 className="text-[16px] font-semibold text-ink">Key limitations</h4>
            <ul className="flex flex-col gap-1.5 text-[15px] leading-relaxed text-ink-2">
              <li><strong className="font-semibold text-ink">Timing is imprecise:</strong> events can come ±3 days from the exact aspect</li>
              <li><strong className="font-semibold text-ink">Direction is uncertain:</strong> Fibonacci points mark reversal zones, not direction</li>
              <li><strong className="font-semibold text-ink">Context matters:</strong> a bull or bear market changes the reading</li>
              <li><strong className="font-semibold text-ink">Selection bias:</strong> we remember hits and forget misses</li>
              <li><strong className="font-semibold text-ink">No peer-reviewed studies:</strong> most evidence is anecdotal</li>
            </ul>
          </div>

          <div className="flex flex-col gap-2.5">
            <h4 className="text-[16px] font-semibold text-ink">Suggested weighting for your analysis</h4>
            <dl className="flex flex-col gap-1.5 text-[15px]">
              {[
                ['Technical analysis', '40-50%'],
                ['On-chain metrics', '20-30%'],
                ['Market sentiment', '15-20%'],
                ['Fibonacci astrology', '10-20%'],
              ].map(([what, share], i) => (
                <div key={what} className={cn('flex items-baseline justify-between gap-4 rounded-[10px] px-3 py-1.5', i === 3 ? 'bg-violet-soft font-semibold text-ink' : 'text-ink-2')}>
                  <dt>{what}</dt>
                  <dd className="tabular-nums">{share}</dd>
                </div>
              ))}
            </dl>
          </div>

          <div className="flex flex-col gap-2.5">
            <h4 className="text-[16px] font-semibold text-ink">Notable research and practitioners</h4>
            <ul className="flex flex-col gap-1.5 text-[15px] leading-relaxed text-ink-2">
              <li><strong className="font-semibold text-ink">W.D. Gann (1878-1955):</strong> pioneer of Fibonacci and geometry in markets, claimed 85% accuracy (unverified)</li>
              <li><strong className="font-semibold text-ink">Arch Crawford:</strong> ranked first market timer by Timer Digest in several years, using astrology</li>
              <li><strong className="font-semibold text-ink">Ray Merriman:</strong> financial astrologer, founder of MMA Cycles, studies geocosmic correlations</li>
              <li><strong className="font-semibold text-ink">Bradley Siderograph:</strong> used since 1948, ~60% correlation with S&amp;P turning points</li>
            </ul>
          </div>

          <div className="flex flex-col gap-2.5">
            <h4 className="text-[16px] font-semibold text-ink">Best use</h4>
            <p className="text-[15px] leading-relaxed text-ink-2">Use Fibonacci aspects as a <strong className="font-semibold text-ink">heads-up alert system</strong>:</p>
            <ol className="flex list-decimal flex-col gap-1 pl-5 text-[15px] leading-relaxed text-ink-2">
              <li>When confluence appears, be extra alert for volatility</li>
              <li>Don’t trade the aspect; trade the price action around it</li>
              <li>Use it as confirmation, not to start a trade</li>
              <li>Keep stop losses tighter in high-confluence periods</li>
            </ol>
          </div>
        </div>

        <p className="text-[14px] leading-relaxed text-ink-muted">No scientific consensus supports financial astrology. Academic finance generally dismisses it.</p>
      </div>
    </Disclosure>
  );
}

interface CustomCryptoInterpretationProps {
  crypto: SavedCrypto;
}

function CustomCryptoInterpretation({ crypto }: CustomCryptoInterpretationProps) {
  const { chart } = crypto;
  const [houseOpen, setHouseOpen] = useState<{ houseNum: number; reading: FinancialHouseReading } | null>(null);

  // Generate dynamic interpretation based on the chart
  const sunSign = chart.sun.sign;
  const moonSign = chart.moon.sign;
  const risingSign = chart.houses[0].sign;

  const sunInterpretations: Record<string, string> = {
    Aries: `${crypto.name} has an Aries Sun, bringing pioneering energy, boldness, and a first-mover advantage. This crypto is likely to be aggressive in its growth and quick to adapt to market changes.`,
    Taurus: `${crypto.name} has a Taurus Sun, bringing stability, value preservation, and a focus on real-world utility. This crypto emphasizes long-term holding and steady growth over speculation.`,
    Gemini: `${crypto.name} has a Gemini Sun, bringing versatility, communication, and adaptability. This crypto may excel in bridging different ecosystems and facilitating information exchange.`,
    Cancer: `${crypto.name} has a Cancer Sun, bringing emotional security, community nurturing, and protective energy. This crypto may focus on building a loyal community and secure ecosystem.`,
    Leo: `${crypto.name} has a Leo Sun, bringing creativity, leadership, and self-expression. This crypto is built to stand out and lead innovation in its sector.`,
    Virgo: `${crypto.name} has a Virgo Sun, bringing analytical precision, attention to detail, and practical utility. This crypto likely focuses on efficiency and real-world problem-solving.`,
    Libra: `${crypto.name} has a Libra Sun, bringing balance, partnerships, and aesthetic appeal. This crypto may excel in creating harmonious ecosystems and fair governance.`,
    Scorpio: `${crypto.name} has a Scorpio Sun, bringing intensity, transformation, and privacy focus. This crypto may deal with deep financial transformation or privacy-preserving technology.`,
    Sagittarius: `${crypto.name} has a Sagittarius Sun, bringing expansion, optimism, and global reach. This crypto is built for growth and crossing borders.`,
    Capricorn: `${crypto.name} has a Capricorn Sun, bringing structure, ambition, and institutional appeal. This crypto may attract traditional finance and regulatory compliance.`,
    Aquarius: `${crypto.name} has an Aquarius Sun, bringing innovation, decentralization, and humanitarian ideals. This crypto embodies the true spirit of blockchain revolution.`,
    Pisces: `${crypto.name} has a Pisces Sun, bringing intuition, spirituality, and connection to collective consciousness. This crypto may focus on community-driven initiatives and creative applications.`,
  };

  const moonInterpretations: Record<string, string> = {
    Aries: `The Moon in Aries suggests an emotionally reactive community that responds quickly to market changes.`,
    Taurus: `The Moon in Taurus indicates an emotionally stable and loyal holder base that values security.`,
    Gemini: `The Moon in Gemini shows a community that thrives on communication and information sharing.`,
    Cancer: `The Moon in Cancer reveals a nurturing community with strong emotional bonds.`,
    Leo: `The Moon in Leo suggests a passionate community that takes pride in their investment.`,
    Virgo: `The Moon in Virgo indicates a community focused on practical analysis and careful evaluation.`,
    Libra: `The Moon in Libra shows a community that values harmony and fair decision-making.`,
    Scorpio: `The Moon in Scorpio reveals an intensely loyal community with deep conviction.`,
    Sagittarius: `The Moon in Sagittarius suggests an optimistic community with big dreams for the project.`,
    Capricorn: `The Moon in Capricorn indicates a disciplined community focused on long-term success.`,
    Aquarius: `The Moon in Aquarius shows a community driven by ideals and technological innovation.`,
    Pisces: `The Moon in Pisces reveals an intuitive community that often senses market moves early.`,
  };

  const risingInterpretations: Record<string, string> = {
    Aries: ' bold, pioneering energy that attracts risk-takers.',
    Taurus: ' stable, trustworthy vibes that attract long-term holders.',
    Gemini: ' versatile, communicative energy that spreads rapidly.',
    Cancer: ' protective, nurturing presence that builds community loyalty.',
    Leo: ' confident, attention-grabbing presence that draws investors.',
    Virgo: ' analytical, detail-oriented approach that appeals to researchers.',
    Libra: ' balanced, aesthetically pleasing presentation.',
    Scorpio: ' mysterious, powerful energy that intrigues investors.',
    Sagittarius: ' optimistic, expansive energy that suggests growth potential.',
    Capricorn: ' serious, professional image that attracts institutions.',
    Aquarius: ' innovative, revolutionary spirit that attracts tech enthusiasts.',
    Pisces: ' intuitive, creative energy that attracts visionaries.',
  };

  const openHouse = (houseNum: number) => {
    const house = chart.houses[houseNum - 1];
    if (!house) return;
    const reading = financialHouseReading(
      houseNum, house.sign,
      house.planets.map((p) => ({ name: p.name, symbol: p.symbol })),
      false, crypto.name
    );
    setHouseOpen({ houseNum, reading });
  };
  const openDeep = houseOpen ? FINANCIAL_HOUSE_DEEP[houseOpen.houseNum] : null;

  const reading = (glyph: ReactNode, title: string, placement: string, text: string) => (
    <Card className="flex h-full flex-col gap-3">
      <div className="flex flex-col gap-1">
        <h3 className="inline-flex items-center gap-2 font-display text-[26px] leading-tight text-ink">{glyph}{placement}</h3>
        <p className="text-[15px] text-ink-muted">{title}</p>
      </div>
      <p className="text-[16px] leading-relaxed text-ink-2">{text}</p>
    </Card>
  );

  return (
    <div className="flex flex-col gap-10">
      <div className="grid items-stretch gap-5 lg:grid-cols-3">
        {reading(
          <PlanetGlyph name="Sun" size={22} strokeWidth={1.6} className="text-violet-ink" />,
          'Core character', `Sun in ${sunSign}`,
          sunInterpretations[sunSign] || `${crypto.name} has a ${sunSign} Sun, bringing unique characteristics to its market behavior and community dynamics.`,
        )}
        {reading(
          <PlanetGlyph name="Moon" size={22} strokeWidth={1.6} className="text-violet-ink" />,
          'Emotional nature', `Moon in ${moonSign}`,
          moonInterpretations[moonSign] || `The Moon in ${moonSign} shapes how the ${crypto.name} community responds emotionally to market events.`,
        )}
        {reading(
          <SignGlyph sign={risingSign} size={22} strokeWidth={1.6} className="text-violet-ink" />,
          'Presentation', `${risingSign} rising`,
          `With ${risingSign} rising, ${crypto.name} presents itself to the market with${risingInterpretations[risingSign] || ' its own distinctive energy.'}`,
        )}
      </div>

      {/* Financial nature, then the money houses: tap one for its full reading */}
      <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.25fr)] lg:gap-12">
        <div className="flex flex-col gap-3">
          <h3 className="text-[19px] font-semibold text-ink">Financial nature</h3>
          <p className="text-[16px] leading-relaxed text-ink-2">
            {crypto.name}'s financial houses reveal its relationship with value creation and community wealth.
            The 2nd house in {chart.houses[1].sign} shows its intrinsic value proposition,
            the 8th house in {chart.houses[7].sign} represents shared resources and DeFi potential,
            and the 11th house in {chart.houses[10].sign} indicates community-driven gains and governance.
          </p>
          <ReadMore label="Transit significance" lessLabel="Show less">
            <p className="text-[16px] leading-relaxed text-ink-2">
              Current planetary transits through {crypto.name}'s financial houses can indicate periods of
              increased volatility, accumulation phases, or shifts in community momentum. The live transits
              above are read against this genesis chart.
            </p>
          </ReadMore>
        </div>

        <div className="flex flex-col gap-3">
          <h3 className="text-[19px] font-semibold text-ink">Financial house positions</h3>
          <ul className="grid gap-3 sm:grid-cols-3">
            {MONEY_HOUSES_LIST.map((houseNum) => {
              const house = chart.houses[houseNum - 1];
              if (!house) return null;
              return (
                <li key={houseNum} className="flex">
                  <button
                    type="button"
                    onClick={() => openHouse(houseNum)}
                    className="flex w-full flex-col gap-2 rounded-[18px] border border-line bg-vellum p-4 text-left transition-colors duration-200 hover:border-violet"
                  >
                    <span className="text-[14px] font-semibold text-violet-ink">House {houseNum}</span>
                    <span className="inline-flex items-center gap-1.5 font-display text-[22px] leading-tight text-ink">
                      <SignGlyph sign={house.sign} size={17} className="text-violet-ink" />
                      {house.sign}
                    </span>
                    <span className="text-[15px] text-ink-2">
                      {house.planets.length > 0 ? house.planets.map((p) => p.name).join(' · ') : 'Empty'}
                    </span>
                    <span className="mt-auto inline-flex items-center gap-1 pt-1 text-[14px] font-semibold text-violet-ink">
                      Full reading <Icon name="chevronRight" size={16} />
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      </div>

      {houseOpen && (
        <AstroExplainModal
          title={`${openDeep?.name ?? `House ${houseOpen.houseNum}`}${openDeep?.short ? `: ${openDeep.short}` : ''}`}
          subtitle={houseOpen.reading.headline}
          sections={[...houseOpen.reading.sections, ...houseOpen.reading.deepSections]}
          onClose={() => setHouseOpen(null)}
        />
      )}
    </div>
  );
}
