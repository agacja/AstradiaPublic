// ═══════════════════════════════════════════════════════════════════════════
// FRIENDS & SYNASTRY (/dashboard): the member's social home. A profile in the
// manner of the first social pages (picture, nick, mood, About, Interests, Top
// 8 and a wall), friends (add, accept, open, or anyone met on a wall), synastry
// between two members (a mutual yes, then the two charts compared), and on a
// wide screen the member's PnL, which friends see only when the member says
// so. The member's day lives on Your day, not here. The social domain lives
// in the Go service behind /api/social.
// Presentation: the redesign toolkit (src/redesign/ui) on the design tokens.
// Pieces without data logic live in ./social/.
// ═══════════════════════════════════════════════════════════════════════════
import { useState, useEffect, useCallback, useMemo, useRef, type ReactNode } from 'react';
import { socialApi, analysisApi, compareApi, tradingApi, getAuthToken, ApiError } from '../utils/api';
import { useAuth } from '../contexts/AuthContext';
import { prefsDocToSave } from '../utils/social-prefs';
import { ownValue } from '../utils/own-value';
import { wallPostFailureText } from '../utils/wall-post';
import { TRACK_PARTIAL } from '../utils/positions-view';
import type { SocialWidget, SocialProfile, WallPage, SharedStatus, SynastryConsentState, LivePositions, TrackRecord } from '../utils/api';
import {
  calculateNatalChart, getZodiacMode, setZodiacMode,
  getSignFromLongitude, CRYPTO_CHARTS, COMMODITY_CHARTS,
} from '../utils/astrology';
import { hebrewBirth, birthHourAnalysis, treeBalance } from '../utils/kabbalah-personal';
import {
  getReadingSystem, SYSTEM_META, ZODIAC_OF, CALENDAR_OF,
} from '../utils/reading-system';
import type { ReadingSystem } from '../utils/reading-system';
import { birthInstant } from '../utils/birthData';
import {
  Button, Card, cn, Delta, Icon, Label, Mark, NightPanel, Page, PageHeader, Panel, ReadMore,
  Section, Segmented, Sheet, Skeleton, SkeletonText, StateLabel, Switch, type MarkKind,
} from '../redesign/ui';
import { PlanetGlyph } from './ui/Glyph';
import { ShareButton } from './ShareButton';
import { DepthSection } from './compare/Depth';
import { ContactList, SynastryWeave } from './social/SynastryWeave';
import {
  AboutSheet, AddFriendSheet, BlockHead, FrequencySheet, InterestsSheet, NickSheet,
  Notice, RemoveFriendSheet,
} from './social/sheets';
import { StarIcon } from './social/icons';
import { Avatar } from './social/avatar';
import { LevelColumns, ProfileCover, Top8Grid, WallComposer, WallFeed, type Person } from './social/profile';
import {
  aDay, INTEREST_QUESTIONS, longDay, signed, sinceLabel, undash, when,
} from './social/format';

/** Today's calendar day, kept whole: the status reads its scores and the
 *  Western/Vedic transit widget reads its aspects. */
interface CalToday {
  date: string;
  overallScore: number; overallLabel: string;
  financialScore: number; financialLabel: string;
  aspects: Array<{
    transitPlanet: string; aspect: string; natalPoint: string;
    orb: number; house: number; plain: string; score: number; financial: boolean;
  }>;
}

const INTEREST_KEYS = ['general', 'music', 'movies', 'books', 'heroes'] as const;
const FREQUENCIES = ['432 Hz', '528 Hz', '639 Hz', '741 Hz', '852 Hz', '963 Hz'];

/** "Today" / "Tomorrow" / "Mon 3 Sep": dates read better than ISO strings. */
function dayLabel(iso: string): string {
  const [y, m, d] = iso.split('-').map(Number);
  const date = new Date(y, m - 1, d);
  const today = new Date(); today.setHours(0, 0, 0, 0);
  const diff = Math.round((date.getTime() - today.getTime()) / 86400000);
  if (diff === 0) return 'Today';
  if (diff === 1) return 'Tomorrow';
  return date.toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' });
}

const localToday = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

// Every asset that has a natal chart, by symbol. A widget's symbol is stored
// text and can be anything, so it is looked up with ownValue and never by
// indexing this table: "constructor" would find Object, not a chart.
const ASSET_CHARTS: Record<string, { birthDate: Date; latitude: number; longitude: number }> = { ...CRYPTO_CHARTS, ...COMMODITY_CHARTS };

const DEFAULT_WIDGETS: SocialWidget[] = [
  { id: 'w-today', type: 'personal-today', shared: false },
  { id: 'w-transits', type: 'transits', shared: false },
  { id: 'w-kabbalah', type: 'kabbalah-basics', shared: false },
];

interface AssetScore { score: number; outlook: string }

/** The stored birth data as text, read on every render: App writes it once
 *  the account's birth details arrive, and the reading follows. */
function readBirthRaw(): string | null {
  try { return localStorage.getItem('astrocharts_birth_data'); } catch { return null; }
}

function loadBirth(raw: string | null): { birthUTC: Date; lat: number; lon: number } | null {
  try {
    if (!raw) return null;
    const d = JSON.parse(raw);
    if (!d.date || !d.time || d.latitude === undefined) return null;
    return {
      birthUTC: birthInstant({ date: d.date, time: d.time, timezoneOffset: d.timezoneOffset ?? 0 }),
      lat: d.latitude, lon: d.longitude,
    };
  } catch { return null; }
}

/** An asset outlook as a state: up, down or level, shown in form and colour. */
const outlookKind = (o: string): MarkKind => (o === 'bullish' ? 'up' : o === 'bearish' ? 'down' : 'neutral');
const outlookWord = (o: string) => (o === 'bullish' ? 'Bullish' : o === 'bearish' ? 'Bearish' : 'Neutral');

/** How a friend's synastry consent reads on their card. A request the other
 *  member declined is worded like no request at all. */
const SYNASTRY_STATE: Record<SynastryConsentState, { kind: MarkKind | null; text: string }> = {
  accepted: { kind: 'flow', text: 'Charts linked' },
  'pending-in': { kind: 'live', text: 'Wants to compare charts' },
  'pending-out': { kind: 'rest', text: 'Waiting for their yes' },
  none: { kind: null, text: 'Charts not linked yet' },
  declined: { kind: null, text: 'Charts not linked yet' },
};

function SynastryLine({ state }: { state: SynastryConsentState }) {
  const { kind, text } = SYNASTRY_STATE[state];
  return kind ? <StateLabel kind={kind} className="text-[15px]">{text}</StateLabel> : <span className="text-[15px] text-ink-muted">{text}</span>;
}

/** A signed dollar amount on the night board: "▲ +$12.40", "▼ −$3.10". */
function MoneyDelta({ value, className }: { value: number; className?: string }) {
  return (
    <span className={cn('inline-flex items-center gap-1 font-semibold tabular-nums', value > 0 ? 'text-gold-bright' : value < 0 ? 'text-rose-bright' : 'text-night-muted', className)}>
      <span aria-hidden="true" className="text-[0.7em]">{value > 0 ? '▲' : value < 0 ? '▼' : '•'}</span>
      {value > 0 ? '+' : value < 0 ? '−' : ''}${Math.abs(value).toFixed(2)}
    </span>
  );
}

/** A board widget's heading: what it is, and quietly which engine reads it. */
function CellHead({ title, meta, children }: { title: string; meta?: ReactNode; children?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
      <p className="text-[15px] font-semibold text-night-ink-2">
        {title}
        {meta && <span className="ml-2 font-normal text-night-muted">{meta}</span>}
      </p>
      {children}
    </div>
  );
}

/** The social service stores a profile picture only if its decoded image bytes
 *  are at most 32 KB. Staying under 32,000 satisfies either reading of "KB". */
const AVATAR_MAX_BYTES = 32_000;
/** Tried in order, largest and sharpest first; the last pair is the floor. */
const AVATAR_SIZES = [144, 128, 112, 96, 80, 64];
const AVATAR_QUALITIES = [0.85, 0.75, 0.65, 0.55, 0.45];
/** Also the code the service answers with when an upload is over the limit. */
const AVATAR_TOO_LARGE = 'AVATAR_TOO_LARGE';

/** Decoded byte length of a base64 data URL: the number the server checks. */
function dataUrlBytes(dataUrl: string): number {
  const b64 = dataUrl.slice(dataUrl.indexOf(',') + 1);
  const padding = b64.endsWith('==') ? 2 : b64.endsWith('=') ? 1 : 0;
  return Math.floor((b64.length * 3) / 4) - padding;
}

/** Turn any picked graphic into a cover-cropped square JPEG that fits the
 *  avatar limit: start at 144px and step the size and quality down until it
 *  does. A GIF already under the limit passes through untouched so its
 *  animation survives. Rejects with AVATAR_TOO_LARGE if even the floor is too big. */
function fileToAvatarDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    if (file.type === 'image/gif' && file.size <= AVATAR_MAX_BYTES) {
      const fr = new FileReader();
      fr.onload = () => resolve(String(fr.result));
      fr.onerror = () => reject(new Error('read failed'));
      fr.readAsDataURL(file);
      return;
    }
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      URL.revokeObjectURL(url);
      try {
        const c = document.createElement('canvas');
        const ctx = c.getContext('2d');
        if (!ctx) { reject(new Error('canvas unavailable')); return; }
        const s = Math.min(img.width, img.height);
        for (const px of AVATAR_SIZES) {
          c.width = px; c.height = px; // resizing also clears the canvas
          ctx.drawImage(img, (img.width - s) / 2, (img.height - s) / 2, s, s, 0, 0, px, px);
          for (const quality of AVATAR_QUALITIES) {
            const out = c.toDataURL('image/jpeg', quality);
            if (dataUrlBytes(out) <= AVATAR_MAX_BYTES) { resolve(out); return; }
          }
        }
        reject(new Error(AVATAR_TOO_LARGE));
      } catch { reject(new Error('not an image')); }
    };
    img.onerror = () => { URL.revokeObjectURL(url); reject(new Error('not an image')); };
    img.src = url;
  });
}

/* ─── Skeletons shaped like what is coming ─────────────────────────────── */

function FriendsSkeleton() {
  return (
    <div aria-hidden="true" className="grid gap-3 md:grid-cols-3 md:gap-5 xl:grid-cols-4">
      {Array.from({ length: 4 }, (_, i) => (
        <div key={i} className={cn('flex items-center gap-4 rounded-[22px] border border-line bg-vellum p-4 md:flex-col md:items-start md:p-6', i > 1 && 'hidden md:flex')}>
          <Skeleton className="size-[52px] shrink-0 rounded-full" />
          <div className="flex w-full flex-col gap-2.5">
            <Skeleton className="h-6 w-[60%]" />
            <Skeleton className="h-3.5 w-[75%]" />
          </div>
        </div>
      ))}
    </div>
  );
}

function NotesSkeleton() {
  return (
    <div aria-hidden="true" className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
      {Array.from({ length: 2 }, (_, i) => (
        <div key={i} className={cn('flex flex-col gap-3 rounded-[22px] border border-line bg-vellum p-5', i === 1 && 'hidden md:flex')}>
          <div className="flex items-center gap-2.5">
            <Skeleton className="size-6 rounded-full" />
            <Skeleton className="h-3.5 w-28" />
          </div>
          <SkeletonText lines={2} />
        </div>
      ))}
    </div>
  );
}

function FriendPageSkeleton() {
  return (
    <div aria-hidden="true" className="flex flex-col gap-14 md:gap-20">
      <div className="flex flex-col gap-6">
        <Skeleton className="h-9 w-56" />
        <div className="rounded-[26px] bg-night p-5 md:rounded-[32px] md:p-11">
          <div className="grid gap-8 md:grid-cols-2">
            <div className="flex flex-col gap-3"><Skeleton tone="night" className="h-3.5 w-28" /><Skeleton tone="night" className="h-9 w-[60%]" /></div>
            <div className="flex flex-col gap-3"><Skeleton tone="night" className="h-3.5 w-28" /><SkeletonText tone="night" lines={2} /></div>
          </div>
        </div>
      </div>
      <div className="flex flex-col gap-6">
        <Skeleton className="h-9 w-64" />
        <div className="h-[320px] rounded-[26px] border border-line bg-vellum md:rounded-[32px]" />
      </div>
    </div>
  );
}

export function SocialDashboard({ onCompare, onUpgrade }: { onCompare: () => void; onUpgrade: () => void }) {
  // What is about assets on a member's page is part of Markets.
  const markets = useAuth().subscriptionInfo.plan === 'markets';
  const [widgets, setWidgets] = useState<SocialWidget[] | null>(null);
  const [friends, setFriends] = useState<Awaited<ReturnType<typeof socialApi.getFriends>>['friends'] | null>(null);
  const [serviceDown, setServiceDown] = useState(false);
  // Whether the stored widgets, profile and Top 8 were read. Until they are,
  // what this page holds for them is a placeholder and nothing may be saved:
  // a save sends the whole document and would replace what the member stored.
  const [prefsLoaded, setPrefsLoaded] = useState(false);
  const [prefsFailed, setPrefsFailed] = useState(false);
  const prefsRead = useRef<'idle' | 'busy' | 'done'>('idle');
  const [friendNick, setFriendNick] = useState('');
  const [notice, setNotice] = useState<string | null>(null);
  // friend view
  const [viewing, setViewing] = useState<{ userId: string; nick: string; synastry: SynastryConsentState } | null>(null);
  // Someone who is not a friend yet, opened from a note or a Top 8: their
  // picture and nick, and the way to become friends.
  const [visiting, setVisiting] = useState<Person | null>(null);
  const [friendData, setFriendData] = useState<Awaited<ReturnType<typeof socialApi.friendDashboard>> | null>(null);
  const [synastry, setSynastry] = useState<Awaited<ReturnType<typeof socialApi.friendSynastry>> | null>(null);
  const [busy, setBusy] = useState(false);
  const [comparing, setComparing] = useState(false);
  const [selectedContact, setSelectedContact] = useState(0);
  const listScroll = useRef(0);
  // profile picture
  const [myAvatar, setMyAvatar] = useState<string | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const myUserId = useMemo(() => {
    try { return JSON.parse(atob((getAuthToken() ?? '').split('.')[1] ?? '')).userId as string ?? ''; }
    catch { return ''; }
  }, []);
  const [myNick, setMyNick] = useState<{ raw: string | null; display: string }>({ raw: null, display: '…' });
  const [copied, setCopied] = useState(false);
  // The reading system chosen elsewhere in the app: it makes the shared mood.
  const [system] = useState<ReadingSystem>(getReadingSystem());
  // share-your-status
  const [myStatus, setMyStatus] = useState<SharedStatus | null>(null);
  const [todayCal, setTodayCal] = useState<(CalToday & { engine: 'western' | 'kabbalah' }) | null>(null);
  const todayGen = useRef(0);
  // Live PnL: fetched for a member's own PnL on a wide screen.
  const [live, setLive] = useState<LivePositions | null>(null);
  const [liveState, setLiveState] = useState<'idle' | 'loading' | 'failed'>('idle');
  // Realized track record: Hyperliquid's own record of what actually closed.
  const [track, setTrack] = useState<TrackRecord | null>(null);
  const [trackState, setTrackState] = useState<'idle' | 'loading' | 'failed'>('idle');
  const [pnlView, setPnlView] = useState<'open' | 'realized'>('open');
  // The PnL is a desktop tool: on a phone this page shows nobody's figures.
  const [desktop] = useState(() => {
    try { return window.matchMedia('(min-width: 1024px)').matches; } catch { return true; }
  });
  // Whether friends see the member's PnL; null until the service has said.
  const [pnlShared, setPnlShared] = useState<boolean | null>(null);
  const pnlPublished = useRef(false);
  const [statusFocus, setStatusFocus] = useState<'daily' | 'finances'>('daily');
  // MySpace layer: profile blurbs, Top 8, comment walls
  const [profile, setProfile] = useState<SocialProfile>({});
  const [top8, setTop8] = useState<string[]>([]);
  // A wall page keeps each author's picture once, in its `pictures` map.
  const [wall, setWall] = useState<WallPage>({ comments: [] });
  const [wallState, setWallState] = useState<'loading' | 'ready'>('loading');
  const [friendWall, setFriendWall] = useState<WallPage>({ comments: [] });
  const [friendWallLoaded, setFriendWallLoaded] = useState(false);
  const [wallInput, setWallInput] = useState('');
  const [wallError, setWallError] = useState<string | null>(null);
  // unread marks
  const [unread, setUnread] = useState<{ friendRequests: number; synastryRequests: number; wallComments: number; total: number } | null>(null);
  const [sharedDays, setSharedDays] = useState<Awaited<ReturnType<typeof socialApi.bestDaysWith>> | null>(null);
  // the sheets
  const [addFriendOpen, setAddFriendOpen] = useState(false);
  const [nickOpen, setNickOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [interestsOpen, setInterestsOpen] = useState(false);
  const [frequencyOpen, setFrequencyOpen] = useState(false);
  const [top8Open, setTop8Open] = useState(false);
  const [removeOpen, setRemoveOpen] = useState(false);



  // ── load prefs (widgets + profile + top8) + friends + my wall ──
  // The stored document is read once. A read that fails can be tried again,
  // and is never treated as "nothing stored".
  const loadPrefs = useCallback(() => {
    if (!getAuthToken() || prefsRead.current !== 'idle') return;
    prefsRead.current = 'busy';
    socialApi.getPrefs()
      .then(r => {
        prefsRead.current = 'done';
        setWidgets(r.prefs?.widgets?.length ? r.prefs.widgets : DEFAULT_WIDGETS);
        setProfile(r.prefs?.profile ?? {});
        setTop8(r.prefs?.top8 ?? []);
        setPrefsLoaded(true);
        setPrefsFailed(false);
      })
      .catch(() => {
        prefsRead.current = 'idle';
        setPrefsFailed(true);
        // The starter widgets keep the page readable. They are not the
        // member's own and are never saved.
        setWidgets(prev => prev ?? DEFAULT_WIDGETS);
      });
  }, []);
  const loadFriends = useCallback(() => {
    socialApi.getFriends()
      .then(r => { setFriends(r.friends); setServiceDown(false); })
      .catch(() => setServiceDown(true));
  }, []);
  useEffect(() => {
    if (!getAuthToken()) return;
    loadPrefs();
    loadFriends();
    socialApi.getWall().then(setWall).catch(() => {}).finally(() => setWallState('ready'));
    socialApi.getUnread().then(r => setUnread(r.unread)).catch(() => {});
  }, [loadPrefs, loadFriends]);

  // What failed to load is read again when the member returns to the page, or
  // asks for it in the offline notice.
  const retryLoad = useCallback(() => {
    loadPrefs();
    if (!friends) loadFriends();
  }, [loadPrefs, loadFriends, friends]);
  useEffect(() => {
    if (!prefsFailed && !serviceDown) return;
    const onReturn = () => { if (document.visibilityState !== 'hidden') retryLoad(); };
    window.addEventListener('focus', onReturn);
    document.addEventListener('visibilitychange', onReturn);
    return () => {
      window.removeEventListener('focus', onReturn);
      document.removeEventListener('visibilitychange', onReturn);
    };
  }, [prefsFailed, serviceDown, retryLoad]);

  // ── live PnL, split by who opened each position ──
  // `manualCoins` is the app's existing bot/manual marker: a coin lands there
  // when the position was opened by hand, and is cleared when it closes. So
  // this is an OPEN-POSITION split: unrealized, not lifetime realized PnL.
  // TODO(redesign): unlocked by the mock (it has Markets).
  const wantsPnl = markets && desktop;
  useEffect(() => {
    if (!wantsPnl) return;
    let cancelled = false;
    const load = () => {
      setLiveState(prev => (prev === 'idle' ? 'loading' : prev));
      tradingApi.livePositions()
        .then(r => {
          if (cancelled) return;
          if (r.success) { setLive(r); setLiveState('idle'); }
          else setLiveState('failed');
        })
        .catch(() => { if (!cancelled) setLiveState('failed'); });
    };
    load();
    const t = setInterval(load, 30_000);   // the endpoint caches 3s server-side
    return () => { cancelled = true; clearInterval(t); };
  }, [wantsPnl]);

  useEffect(() => {
    if (!wantsPnl) return;
    let cancelled = false;
    setTrackState('loading');
    tradingApi.trackRecord(90)
      .then(r => { if (!cancelled) { setTrack(r); setTrackState('idle'); } })
      .catch(() => { if (!cancelled) setTrackState('failed'); });
    return () => { cancelled = true; };
  }, [wantsPnl]);

  const pnlSplit = useMemo(() => {
    if (!live) return null;
    const manual = new Set(live.manualCoins ?? []);
    const bucket = (want: boolean) => {
      const rows = (live.positions ?? []).filter(p => manual.has(p.coin) === want);
      const pnl = rows.reduce((a, p) => a + p.pnl, 0);
      const margin = rows.reduce((a, p) => a + (p.marginUsed || 0), 0);
      // Return on the margin actually deployed in this bucket: 0 positions
      // means 0%, never a divide-by-zero NaN.
      return { rows, pnl, margin, pct: margin > 0 ? (pnl / margin) * 100 : 0 };
    };
    const bot = bucket(false);
    const man = bucket(true);
    return { bot, man, total: bot.pnl + man.pnl };
  }, [live]);

  // ── the PnL friends may see: published by the member on purpose ──
  useEffect(() => {
    if (!wantsPnl) return;
    let cancelled = false;
    socialApi.getPnl()
      .then(r => { if (!cancelled) setPnlShared(!!r.pnl); })
      .catch(() => { if (!cancelled) setPnlShared(false); });
    return () => { cancelled = true; };
  }, [wantsPnl]);
  const cents = (v: number) => Math.round(v * 100) / 100;
  const pnlSnapshot = useMemo(() => {
    if (!pnlSplit || !track?.report) return null;
    const rep = track.report;
    return { open: cents(pnlSplit.total), realized: cents(rep.net), trades: rep.bot.trades + rep.manual.trades + rep.unattributed.trades };
  }, [pnlSplit, track]);
  // While it is shared, what friends see is brought up to date once a visit.
  useEffect(() => {
    if (!pnlShared || !pnlSnapshot || pnlPublished.current) return;
    pnlPublished.current = true;
    socialApi.setPnl(pnlSnapshot).catch(() => { pnlPublished.current = false; });
  }, [pnlShared, pnlSnapshot]);
  const sharePnl = async (on: boolean) => {
    try {
      if (on) {
        if (!pnlSnapshot) return;
        await socialApi.setPnl(pnlSnapshot);
        pnlPublished.current = true;
        setPnlShared(true);
        setNotice('Friends now see your PnL on your page.');
      } else {
        await socialApi.clearPnl();
        setPnlShared(false);
      }
    } catch { setNotice('Could not update. The social service is offline.'); }
  };

  // ── personal computations (client-side, tropical), memoized: a full chart
  // rebuild on every re-render was the old behavior and pure waste. It
  // follows the stored birth data, which can arrive after the page opens. ──
  const birthRaw = readBirthRaw();
  const personal = useMemo(() => {
    const birth = loadBirth(birthRaw);
    if (!birth) return null;
    const saved = getZodiacMode();
    try {
      setZodiacMode(ZODIAC_OF[system]);
      const chart = calculateNatalChart(birth.birthUTC, birth.lat, birth.lon);
      const heb = hebrewBirth(birth.birthUTC);
      const hour = birthHourAnalysis(birth.birthUTC, birth.lat, birth.lon);
      const tree = treeBalance(chart);
      const signs = {
        sun: chart.sun.sign, moon: chart.moon.sign,
        rising: getSignFromLongitude(chart.ascendant).sign,
      };
      // Every planet's sign, for your side of a synastry comparison.
      const planetSigns: Record<string, string> = {
        Sun: chart.sun.sign, Moon: chart.moon.sign, Mercury: chart.mercury.sign, Venus: chart.venus.sign,
        Mars: chart.mars.sign, Jupiter: chart.jupiter.sign, Saturn: chart.saturn.sign, Uranus: chart.uranus.sign,
        Neptune: chart.neptune.sign, Pluto: chart.pluto.sign,
      };
      return { heb, hour, tree, signs, planetSigns };
    } catch { return null; }
    finally { setZodiacMode(saved); }
  }, [system, birthRaw]);

  // Today from the calendar, in the reading the member uses: what the shared
  // mood is made of.
  const dayEngine = CALENDAR_OF[system];
  const day = todayCal?.engine === dayEngine ? todayCal : null;

  // ── share-your-status: my current share + today's calendar scores ──
  // fetchToday always re-reads for the CURRENT local date, so a tab left open
  // past midnight can never publish yesterday's score stamped with today.
  const fetchToday = useCallback(async () => {
    const token = getAuthToken();
    if (!token) return null;
    const gen = ++todayGen.current;           // a switch mid-flight retires this
    const engine = CALENDAR_OF[system];
    const now = new Date();
    try {
      const r = await fetch(`/api/astrology/personal-calendar?year=${now.getFullYear()}&month=${now.getMonth() + 1}&system=${engine}`, {
        headers: { Authorization: `Bearer ${token}` },
      });
      const d = await r.json();
      if (gen !== todayGen.current) return null;  // superseded: never publish
      if (!r.ok || !d.success) return null;
      const day = (d.days as CalToday[]).find(x => x.date === localToday()) ?? null;
      const stamped = day ? { ...day, engine } : null;
      setTodayCal(stamped);
      return stamped;
    } catch {
      return null;
    }
  }, [system]);

  useEffect(() => {
    if (!getAuthToken()) return;
    socialApi.getStatus()
      .then(r => {
        setMyStatus(r.status);
        if (r.status) setStatusFocus(r.status.focus);
      })
      .catch(() => {});
    socialApi.getAvatar().then(r => setMyAvatar(r.avatar)).catch(() => {});
    socialApi.getNick().then(r => setMyNick({ raw: r.nick, display: r.display })).catch(() => {});
    fetchToday();
  }, [fetchToday]);

  const onAvatarFile = async (file: File | undefined) => {
    if (!file) return;
    try {
      const dataUrl = await fileToAvatarDataUrl(file);
      await socialApi.setAvatar(dataUrl);
      setMyAvatar(dataUrl);
      setNotice(file.type === 'image/gif' && !dataUrl.startsWith('data:image/gif')
        ? 'Profile picture updated. Friends see it too. GIFs over 32 KB are saved as a still image.'
        : 'Profile picture updated. Friends see it too.');
    } catch (e) {
      const tooLarge = (e instanceof ApiError && e.code === AVATAR_TOO_LARGE) || (e as Error)?.message === AVATAR_TOO_LARGE;
      setNotice(tooLarge
        ? 'That picture could not be brought under the 32 KB limit. Try a simpler or smaller image.'
        : 'Could not use that file. Try a PNG, JPEG, WebP or GIF.');
    }
    finally { if (fileRef.current) fileRef.current.value = ''; }
  };
  const removeAvatar = async () => {
    try { await socialApi.clearAvatar(); setMyAvatar(null); }
    catch { setNotice('Could not update. The social service is offline.'); }
  };

  const shareStatus = async () => {
    // Re-fetch when the cached day is no longer today (tab open past midnight).
    const fresh = day?.date === localToday() ? day : await fetchToday();
    if (!fresh) { setNotice('Could not read today from your calendar. Try again.'); return; }
    const status: Omit<SharedStatus, 'updatedAt'> = statusFocus === 'finances'
      ? { focus: 'finances', score: fresh.financialScore, label: fresh.financialLabel, date: fresh.date, system: fresh.engine }
      : { focus: 'daily', score: fresh.overallScore, label: fresh.overallLabel, date: fresh.date, system: fresh.engine };
    try {
      await socialApi.setStatus(status);
      setMyStatus({ ...status });
      setNotice('Status shared. Friends see it on your page.');
    } catch { setNotice('Could not share. The social service is offline.'); }
  };
  const stopSharing = async () => {
    try { await socialApi.clearStatus(); setMyStatus(null); }
    catch { setNotice('Could not update. The social service is offline.'); }
  };

  // Top 8 holds current friends only. Once the friends list has loaded, anyone
  // no longer on it is left out of what is shown, counted and saved.
  const top8Friends = useMemo(() => {
    if (!friends) return top8;
    const ids = new Set(friends.accepted.map(f => f.userId));
    return top8.filter(id => ids.has(id));
  }, [top8, friends]);

  // One document holds widgets + profile + top8: always save it whole so no
  // field silently clobbers another. Nothing is saved, or changed on screen,
  // until the stored document has been read: the whole of it would be replaced
  // by placeholders.
  const saveDoc = useCallback((next: { widgets?: SocialWidget[]; profile?: SocialProfile; top8?: string[] }) => {
    const doc = prefsDocToSave(prefsLoaded, { widgets, profile, top8: top8Friends }, next);
    if (!doc) {
      setNotice('Your saved dashboard has not loaded, so this change was not saved.');
      return;
    }
    if (next.widgets) setWidgets(next.widgets);
    if (next.profile) setProfile(next.profile);
    if (next.top8) setTop8(next.top8);
    socialApi.setPrefs(doc).catch((e) => {
      if (e instanceof ApiError && e.code === 'TOP8_NOT_FRIENDS') {
        setNotice('Top 8 can only include people who are your friends right now. Not saved.');
        // Re-read the friends list so the Top 8 shown matches what the service accepts.
        socialApi.getFriends().then(r => setFriends(r.friends)).catch(() => {});
        return;
      }
      setNotice('Could not save. The social service is offline.');
    });
  }, [prefsLoaded, widgets, profile, top8Friends]);
  const setProfileField = (patch: Partial<SocialProfile>) => saveDoc({ profile: { ...profile, ...patch } });
  const toggleTop8 = (userId: string) => {
    const next = top8Friends.includes(userId) ? top8Friends.filter(x => x !== userId)
      : top8Friends.length >= 8 ? top8Friends : [...top8Friends, userId];
    if (!top8Friends.includes(userId) && top8Friends.length >= 8) { setNotice('Top 8 is full. Remove someone first.'); return; }
    saveDoc({ top8: next });
  };

  const openFriend = async (f: { userId: string; nick: string; synastry: SynastryConsentState }) => {
    // The page opens at its top; going back returns to where the list was.
    if (!viewing) listScroll.current = window.scrollY;
    window.scrollTo({ top: 0 });
    setViewing(f); setFriendData(null); setSynastry(null); setFriendWall({ comments: [] }); setFriendWallLoaded(false); setWallInput(''); setWallError(null); setBusy(true);
    try {
      setFriendData(await socialApi.friendDashboard(f.userId));
      socialApi.friendWall(f.userId).then(setFriendWall).catch(() => {}).finally(() => setFriendWallLoaded(true));
      setSharedDays(null);
      if (f.synastry === 'accepted') {
        socialApi.bestDaysWith(f.userId, 21).then(setSharedDays).catch(() => {});
      }
    }
    catch { setNotice('Could not load their page.'); }
    finally { setBusy(false); }
  };
  const closeFriend = () => {
    setViewing(null);
    requestAnimationFrame(() => window.scrollTo({ top: listScroll.current }));
  };
  /** A person's profile, from their note or their place in a Top 8: a friend's
   *  whole page, your own page, or for anyone else the way to become friends. */
  const openPerson = (person: Person) => {
    if (person.userId === myUserId) {
      setVisiting(null);
      if (viewing) closeFriend();
      return;
    }
    const friend = friends?.accepted.find(f => f.userId === person.userId);
    if (friend) {
      setVisiting(null);
      openFriend(friend);
      return;
    }
    if (!viewing && !visiting) listScroll.current = window.scrollY;
    window.scrollTo({ top: 0 });
    setVisiting(person);
  };
  const leaveVisit = () => {
    setVisiting(null);
    requestAnimationFrame(() => window.scrollTo({ top: viewing ? 0 : listScroll.current }));
  };
  const addPerson = async (nick: string) => {
    try {
      await socialApi.requestFriend(nick);
      setNotice(`Request sent to ${nick}.`);
      setFriends((await socialApi.getFriends()).friends);
    } catch (e) {
      setNotice(e instanceof ApiError && e.code === 'TOO_MANY_REQUESTS_WAITING'
        ? 'You have 50 friend requests waiting. Cancel some to send more.'
        : 'The request did not go through. Try again in a moment.');
    }
  };
  const postOnWall = async () => {
    if (!viewing || !wallInput.trim()) return;
    try {
      await socialApi.postWall(viewing.userId, wallInput.trim());
    } catch (e) {
      // The server says why it refused a post (posting too fast, the wall is
      // full of this member's comments, no longer friends). A comment of
      // one's own can be deleted here only when the page knows who "one" is.
      setWallError(wallPostFailureText(e instanceof ApiError ? e : null, !!myUserId));
      return;
    }
    // The comment is posted. Failing to read the wall again is not a failure
    // to post, and saying so would have the member post it twice.
    setWallInput('');
    setWallError(null);
    socialApi.friendWall(viewing.userId).then(setFriendWall).catch(() => {});
  };
  const deleteWallComment = async (commentId: string, own: boolean) => {
    try {
      await socialApi.deleteWall(commentId);
      if (own) setWall(await socialApi.getWall());
      else if (viewing) setFriendWall(await socialApi.friendWall(viewing.userId));
    } catch { setNotice('Could not delete. The social service is offline.'); }
  };
  const runSynastry = async (userId = viewing?.userId) => {
    if (!userId) return;
    setBusy(true);
    setComparing(true);
    try {
      const r = await socialApi.friendSynastry(userId);
      if (r.success) {
        setSynastry(r);
        // Open on the strongest contact, the one most worth reading first.
        const contacts = r.synastry?.natalAspects ?? [];
        setSelectedContact(contacts.reduce((best, c, i) => (Math.abs(c.score) > Math.abs(contacts[best].score) ? i : best), 0));
      }
      else setNotice(r.error ?? 'Synastry failed');
    } catch (e) { setNotice(String((e as Error).message || 'Synastry failed. Do you both have birth details saved?')); }
    finally { setBusy(false); setComparing(false); }
  };
  // synastry consent actions: refresh the friends list and the open view after
  const clearUnread = async (scope: 'friends' | 'synastry' | 'wall' | 'all') => {
    try {
      await socialApi.markSeen(scope);
      setUnread((await socialApi.getUnread()).unread);
    } catch { /* the badge is cosmetic; never block on it */ }
  };

  const refreshFriends = async (openUserId?: string) => {
    try {
      const fr = (await socialApi.getFriends()).friends;
      setFriends(fr);
      if (openUserId) {
        const f = fr.accepted.find(x => x.userId === openUserId);
        if (f) setViewing(f);
      }
    } catch { /* keep current state */ }
  };
  // Withdraw a friend request this member sent, which frees one of the slots
  // for requests that are waiting. The server answers the same way whether it
  // withdrew something or there was nothing to withdraw, and both are "done":
  // the list is read again and shows what is left. Every sent request is
  // offered this in the same words, whatever has become of it.
  const cancelFriendRequest = async (userId: string, requestId: string) => {
    try {
      // Only this request is withdrawn. The list on screen can be old: if the
      // other member accepted meanwhile, the friendship must not be ended.
      await socialApi.withdrawFriendRequest(userId, requestId);
      await refreshFriends();
    } catch { setNotice('Could not cancel the request. Try again in a moment.'); }
  };
  const askSynastry = async (userId: string) => {
    setBusy(true);
    try {
      const r = await socialApi.requestSynastry(userId);
      setNotice(r.result === 'accepted'
        ? 'Synastry unlocked. You both accepted.'
        : 'Synastry requested. It unlocks when they accept.');
      await refreshFriends(userId);
    } catch { setNotice('Could not request synastry. The social service is offline.'); }
    finally { setBusy(false); }
  };
  // Answered from the friend's page, the page stays on them. Answered from the
  // list, a yes opens their page with the comparison; a no stays on the list.
  const answerSynastry = async (userId: string, accept: boolean, from: 'page' | 'list' = 'page') => {
    setBusy(true);
    try {
      if (!accept) { setSynastry(null); setSharedDays(null); }
      const r = await socialApi.respondSynastry(userId, accept);
      setNotice(!r.success
        ? 'That request is no longer active. Refreshing.'
        : accept ? 'Synastry unlocked. You both accepted.' : 'Synastry declined.');
      await refreshFriends(from === 'page' ? userId : undefined);
      if (from === 'list' && accept && r.success) {
        const f = friends?.accepted.find(x => x.userId === userId);
        if (f) {
          await openFriend({ ...f, synastry: 'accepted' });
          await runSynastry(userId);
        }
      }
    } catch { setNotice('Could not respond. The social service is offline.'); }
    finally { setBusy(false); }
  };
  const dropSynastry = async (userId: string, kind: 'revoke' | 'cancel') => {
    setBusy(true);
    // Clear anything the consent unlocked before the round-trip, so revoking
    // never leaves both charts' days on screen.
    setSynastry(null);
    setSharedDays(null);
    try {
      await socialApi.revokeSynastry(userId);
      setNotice(kind === 'revoke' ? 'Synastry consent revoked.' : 'Synastry request cancelled.');
      await refreshFriends(userId);
    } catch { setNotice('Could not update. The social service is offline.'); }
    finally { setBusy(false); }
  };

  // A friend request this member received: accept, or decline it.
  const answerFriend = async (requestId: string, accept: boolean) => {
    try { await socialApi.respondFriend(requestId, accept); await refreshFriends(); }
    catch { setNotice('Could not respond. The social service is offline.'); }
  };
  // Ending a friendship also takes them out of the Top 8.
  const removeFriendNow = async (userId: string) => {
    try {
      await socialApi.removeFriend(userId);
      setTop8(prev => prev.filter(id => id !== userId));
      await refreshFriends();
      setRemoveOpen(false);
      closeFriend();
    } catch { setNotice('Could not remove. The social service is offline.'); }
  };
  // Friends are added by nick only. The answer is the sentence the sheet
  // shows when the request was refused, or null when it went out.
  const sendFriendRequest = async (): Promise<string | null> => {
    // A leading @ is how nicks are displayed, so accept and drop it.
    const nick = friendNick.trim().replace(/^@/, '');
    if (nick.length < 3) return null;
    if (!/^[a-zA-Z0-9._-]{3,24}$/.test(nick)) {
      return 'Friends are added by nick only: 3 to 24 letters, numbers, dots, dashes or underscores. Emails are not accepted.';
    }
    try {
      await socialApi.requestFriend(nick);
      setNotice(`Request sent to ${nick}.`);
      setFriendNick('');
      setAddFriendOpen(false);
      setFriends((await socialApi.getFriends()).friends);
      return null;
    } catch (e) {
      return e instanceof ApiError && e.code === 'EMAIL_NOT_SUPPORTED'
        ? 'Friends are added by nick only. Enter their nick, not an email.'
        : e instanceof ApiError && e.code === 'NO_SUCH_NICK'
          ? `No one goes by ${nick}. Check the spelling.`
          : e instanceof ApiError && e.code === 'TOO_MANY_REQUESTS_WAITING'
            ? 'You have 50 friend requests waiting. Cancel some to send more.'
            : e instanceof ApiError && e.status === 400
              ? 'That request was not accepted. Check the nick and try again.'
              : 'Friends are temporarily unavailable. Try again in a moment.';
    }
  };
  const saveNick = async (v: string): Promise<string | null> => {
    if (!/^[a-zA-Z0-9._-]{3,24}$/.test(v)) return 'Nicks are 3 to 24 letters, numbers, dots, dashes or underscores.';
    try {
      await socialApi.setNick(v);
      setMyNick({ raw: v, display: v });
      setNotice('Nick saved.');
      setNickOpen(false);
      return null;
    } catch (e) { return String((e as Error).message).includes('taken') ? 'That nick is taken. Try another.' : 'Could not save nick.'; }
  };
  // Copies the nick so it can be sent to a friend. Some browsers refuse the
  // clipboard; then the older copy command is tried, and failing that the
  // member is told, with the nick in the sentence.
  const copyNick = async () => {
    let ok = false;
    try {
      await navigator.clipboard.writeText(myNick.display);
      ok = true;
    } catch {
      try {
        const area = document.createElement('textarea');
        area.value = myNick.display;
        area.setAttribute('readonly', '');
        area.style.position = 'fixed';
        area.style.opacity = '0';
        document.body.appendChild(area);
        area.select();
        ok = document.execCommand('copy');
        area.remove();
      } catch { ok = false; }
    }
    if (ok) {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } else setNotice(`Copying is blocked in this browser. Your nick is ${myNick.display}.`);
  };

  const dismissNotice = useCallback(() => setNotice(null), []);
  // Friends in the order members expect: the Top 8 first, as chosen, then everyone by name.
  const orderedFriends = useMemo(() => {
    if (!friends) return [];
    const rank = (id: string) => { const i = top8Friends.indexOf(id); return i < 0 ? 99 : i; };
    return [...friends.accepted].sort((a, b) => rank(a.userId) - rank(b.userId) || a.nick.localeCompare(b.nick));
  }, [friends, top8Friends]);

  if (!getAuthToken()) {
    return (
      <Page>
        <PageHeader title="Your people" lead="Log in to build your dashboard." />
      </Page>
    );
  }

  // ═══ SOMEONE NOT A FRIEND YET ═══
  if (visiting) {
    const friend = friends?.accepted.find(f => f.userId === visiting.userId);
    const sent = friends?.outgoing.find(r => r.userId === visiting.userId);
    const asked = friends?.incoming.find(r => r.userId === visiting.userId);
    return (
      <Page>
        <div data-settle className="-mb-8 md:-mb-14">
          <Button variant="text" icon="arrowLeft" onClick={leaveVisit}>Back</Button>
        </div>
        <ProfileCover
          avatar={<Avatar src={visiting.avatar} email={visiting.nick} size={112} surface="night" />}
          name={visiting.nick}
          facts={
            <span>
              {friend ? 'You are friends now.' : sent ? 'Your friend request is waiting for them.' : asked ? `${visiting.nick} asked to be your friend.` : 'Not your friend yet.'}
            </span>
          }
          actions={
            friend ? (
              <Button variant="night" icon="friends" onClick={() => { setVisiting(null); openFriend(friend); }}>Open their page</Button>
            ) : asked ? (
              <>
                <Button variant="night" icon="check" onClick={() => answerFriend(asked.requestId, true)}>Accept</Button>
                <Button variant="textNight" onClick={() => answerFriend(asked.requestId, false)}>Decline</Button>
              </>
            ) : sent ? (
              <Button variant="night" icon="check" disabled>Request sent</Button>
            ) : (
              <Button variant="night" icon="plus" onClick={() => addPerson(visiting.nick)} disabled={!friends}>Add to friends</Button>
            )
          }
        />
        {!friend && (
          <Card data-settle>
            <p className="text-[17px] leading-relaxed text-ink-2">
              Their page, their wall and comparing your charts open once you are friends.
            </p>
          </Card>
        )}
        <Notice text={notice} onDismiss={dismissNotice} />
      </Page>
    );
  }

  // ═══ FRIEND VIEW ═══
  if (viewing) {
    // A friend's shared widget is shown only if its symbol is an asset this
    // app has a chart for. The symbol is their stored text, not a known name.
    const friendAssets = (friendData?.widgets ?? []).filter(w => w.type === 'asset' && ownValue(ASSET_CHARTS, w.symbol));
    const fp = friendData?.profile ?? null;
    const theirInterests = INTEREST_QUESTIONS.filter(q => fp?.interests?.[q.key]);
    const since = friends?.accepted.find(f => f.userId === viewing.userId)?.since;
    const linked = viewing.synastry === 'accepted';
    const result = synastry?.synastry ?? null;
    const contacts = result?.natalAspects ?? [];
    const flows = contacts.filter(c => c.score > 0).length;
    const tests = contacts.filter(c => c.score < 0).length;
    const scoreKind: MarkKind = result ? (result.score >= 25 ? 'flow' : result.score >= -10 ? 'rest' : 'test') : 'rest';
    const youHead = (
      <span className="flex min-w-0 items-center gap-2">
        <span className="truncate text-[15px] font-semibold text-ink">You</span>
        <Avatar src={myAvatar} email={myNick.display} size={26} />
      </span>
    );
    const themHead = (
      <span className="flex min-w-0 items-center gap-2">
        <Avatar src={friendData?.avatar} email={viewing.nick} size={26} />
        <span className="truncate text-[15px] font-semibold text-ink" title={viewing.nick}>{viewing.nick}</span>
      </span>
    );
    const ghostWeave = (
      <div className="pointer-events-none select-none" aria-hidden="true">
        <SynastryWeave contacts={[]} selected={-1} onSelect={() => {}} mySigns={personal?.planetSigns} left={youHead} right={themHead} />
      </div>
    );

    return (
      <Page>
        <div data-settle className="-mb-8 md:-mb-14">
          <Button variant="text" icon="arrowLeft" onClick={closeFriend}>Your people</Button>
        </div>
        <ProfileCover
          avatar={<Avatar src={friendData?.avatar} email={viewing.nick} size={112} linked={linked} surface="night" />}
          name={viewing.nick}
          headline={fp?.headline}
          facts={
            <>
              {friendData && (
                <span className="inline-flex flex-wrap items-center gap-x-2">
                  {friendData.status ? (
                    <>
                      Mood: <span className="font-semibold text-night-ink">{friendData.status.label}</span>
                      <Delta value={friendData.status.score} digits={0} suffix="" tone="night" />
                    </>
                  ) : 'Mood: not shared'}
                </span>
              )}
              {sinceLabel(since) && <span>{sinceLabel(since)}</span>}
              {fp?.frequency && <span>Tuned to {fp.frequency}</span>}
              {top8Friends.includes(viewing.userId) && (
                <span className="inline-flex items-center gap-1.5"><StarIcon filled size={15} className="text-gold-bright" />In your Top 8</span>
              )}
            </>
          }
          actions={friendData && (
            <Button variant="night" icon="edit" onClick={() => document.getElementById('wall-note')?.focus()}>Write on their wall</Button>
          )}
          stats={friendData ? [
            { value: friendWallLoaded ? friendWall.comments.length : '…', label: 'Notes on their wall' },
            { value: friendData.top8.length, label: 'In their Top 8' },
          ] : undefined}
        />

        {busy && !friendData && <FriendPageSkeleton />}
        {!busy && !friendData && (
          <Card data-settle className="flex flex-wrap items-center justify-between gap-4">
            <p className="text-[17px] text-ink-2">Their page could not be loaded.</p>
            <Button variant="quiet" icon="refresh" onClick={() => openFriend(viewing)}>Try again</Button>
          </Card>
        )}

        {friendData && (
          <>
            {/* Their page: who they are beside their wall and their day, the two columns ending level */}
            <LevelColumns
              label={`About ${viewing.nick}`}
              wall={
                <Section title={`${viewing.nick}’s wall`}>
                  <div className="flex flex-col gap-5">
                    <WallComposer
                      nick={viewing.nick}
                      myAvatar={myAvatar}
                      myNick={myNick.display}
                      value={wallInput}
                      onChange={(v) => { setWallInput(v); setWallError(null); }}
                      onPost={postOnWall}
                      error={wallError && undash(wallError)}
                    />
                    {!friendWallLoaded ? <NotesSkeleton /> : friendWall.comments.length ? (
                      <WallFeed page={friendWall} canRemove={(note) => note.authorId === myUserId} onRemove={(note) => deleteWallComment(note.id, false)} onOpenAuthor={openPerson} />
                    ) : (
                      <p className="text-[17px] text-ink-2">Be the first to write on their wall.</p>
                    )}
                  </div>
                </Section>
              }
              rest={
                // Their day: status (mood), the day itself, and what they trade
                <Section title={`${viewing.nick} today`}>
                  <NightPanel>
                    {/* TODO(redesign): unlocked by the mock (it has Markets). */}
                    {(!markets || friendAssets.length === 0) && !friendData.today && !friendData.status ? (
                      <p className="text-[17px] text-night-ink-2">They have not shared anything yet.</p>
                    ) : (
                      <div className="grid gap-10 md:grid-cols-2">
                        {friendData.status && (
                          <div className="flex flex-col gap-2">
                            <CellHead
                              title={`Their status · ${friendData.status.focus === 'finances' ? 'Finances' : 'Daily life'}`}
                              meta={friendData.status.system && SYSTEM_META[friendData.status.system].label}
                            />
                            <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                              <p className="font-display text-[30px] leading-tight text-night-ink md:text-[38px]">{friendData.status.label}</p>
                              <Delta value={friendData.status.score} digits={0} suffix="" tone="night" className="text-[18px]" />
                            </div>
                            {friendData.status.date !== localToday() && (
                              <p className="text-[15px] text-night-muted">From {longDay(friendData.status.date)}</p>
                            )}
                          </div>
                        )}
                        {friendData.today && (
                          <div className="flex flex-col gap-2">
                            <CellHead title="Their day today" />
                            <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                              <p className="font-display text-[30px] leading-tight text-night-ink md:text-[38px]">{friendData.today.label}</p>
                              <Delta value={friendData.today.score} digits={0} suffix="" tone="night" className="text-[18px]" />
                            </div>
                            {friendData.today.highlights.length > 0 && (
                              <ul className="mt-1 flex flex-col gap-2">
                                {friendData.today.highlights.map((h, i) => (
                                  <li key={i} className="flex gap-2.5 text-[16px] leading-snug text-night-ink-2">
                                    <Mark kind="rest" tone="night" className="mt-1.5" />
                                    {undash(h)}
                                  </li>
                                ))}
                              </ul>
                            )}
                          </div>
                        )}
                        {markets && friendAssets.length > 0 && (
                          <div className="flex flex-col gap-3 md:col-span-2">
                            <CellHead title="They trade" />
                            <div className="flex flex-wrap gap-3">
                              {friendAssets.map(w => (
                                <div key={w.id} className="flex min-w-[168px] flex-col gap-1 rounded-[20px] bg-night-2 px-5 py-4">
                                  <p className="text-[24px] font-semibold text-night-ink">{w.symbol}</p>
                                  <AssetLine symbol={w.symbol!} />
                                </div>
                              ))}
                            </div>
                          </div>
                        )}
                      </div>
                    )}
                  </NightPanel>
                </Section>
              }
            >
              {friendData.top8.length > 0 && (
                <div className="flex flex-col gap-3">
                  <BlockHead title="Their Top 8" />
                  <Top8Grid people={friendData.top8} onOpen={openPerson} />
                </div>
              )}
              {desktop && friendData.pnl && (
                <NightPanel className="p-5 md:p-6">
                  <div className="flex flex-col gap-3">
                    <p className="text-[15px] font-semibold text-night-ink-2">Their PnL</p>
                    <dl className="m-0 grid grid-cols-2 gap-4">
                      <div className="flex flex-col gap-1">
                        <dt className="text-[14px] text-night-muted">Open now</dt>
                        <dd className="m-0"><MoneyDelta value={friendData.pnl.open} className="text-[22px]" /></dd>
                      </div>
                      <div className="flex flex-col gap-1">
                        <dt className="text-[14px] text-night-muted">Last 90 days</dt>
                        <dd className="m-0"><MoneyDelta value={friendData.pnl.realized} className="text-[22px]" /></dd>
                      </div>
                    </dl>
                    <p className="text-[14px] text-night-muted">
                      {friendData.pnl.trades} closed in 90 days{friendData.pnl.updatedAt && ` · updated ${when(friendData.pnl.updatedAt)}`}
                    </p>
                  </div>
                </NightPanel>
              )}
              {fp?.aboutMe && (
                <Card className="flex flex-col gap-2">
                  <BlockHead title="About me" />
                  <p className="whitespace-pre-wrap text-[17px] leading-relaxed text-ink-soft">{fp.aboutMe}</p>
                </Card>
              )}
              {fp?.whoToMeet && (
                <Card className="flex flex-col gap-2">
                  <BlockHead title="Who I’d like to meet" />
                  <p className="whitespace-pre-wrap text-[17px] leading-relaxed text-ink-soft">{fp.whoToMeet}</p>
                </Card>
              )}
              {theirInterests.length > 0 && (
                <Card className="flex flex-col gap-3">
                  <BlockHead title="Interests" />
                  <InterestRows interests={fp?.interests} />
                </Card>
              )}
              {!fp?.aboutMe && !fp?.whoToMeet && !theirInterests.length && (
                <Card>
                  <p className="text-[16px] leading-relaxed text-ink-2">{viewing.nick} has not written about themselves yet.</p>
                </Card>
              )}
            </LevelColumns>

            {/* Synastry: a mutual yes, then the two charts side by side */}
            <Section title={`You and ${viewing.nick}`}>
              {viewing.synastry === 'accepted' && result && (
                <div className="flex flex-col gap-6">
                  <Panel>
                    <div className="flex flex-col gap-3">
                      <div className="flex flex-wrap items-baseline gap-x-4 gap-y-2">
                        <h3 className="font-display text-[30px] leading-tight text-ink md:text-[42px]">{result.label}</h3>
                        <StateLabel kind={scoreKind} className="text-[18px] tabular-nums">{signed(result.score)}</StateLabel>
                      </div>
                      <p className="max-w-[62ch] text-[17px] leading-relaxed text-ink-2 md:text-[18px]">{undash(result.headline)}</p>
                      <p className="flex flex-wrap gap-x-6 gap-y-1 text-[15px]">
                        <StateLabel kind="flow">{flows} {flows === 1 ? 'contact flows' : 'contacts flow'}</StateLabel>
                        <StateLabel kind="test">{tests} {tests === 1 ? 'contact tests' : 'contacts test'}</StateLabel>
                      </p>
                    </div>
                    {contacts.length > 0 && (
                      <div className="mt-9 grid gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,400px)] lg:gap-12">
                        <SynastryWeave
                          contacts={contacts}
                          selected={selectedContact}
                          onSelect={setSelectedContact}
                          mySigns={personal?.planetSigns}
                          left={youHead}
                          right={themHead}
                        />
                        <div className="flex min-w-0 flex-col gap-2">
                          <Label>Between your birth charts</Label>
                          <ContactList contacts={contacts} selected={selectedContact} onSelect={setSelectedContact} theirName={viewing.nick} />
                        </div>
                      </div>
                    )}
                    <div className="mt-8 flex flex-wrap items-center gap-x-6 gap-y-2">
                      {/* The friend agreed to the comparison, not to being shown with it: the picture does not name them. */}
                      <ShareButton variant="quiet" card={{ over: 'Two charts, compared', title: `${undash(result.label)}, ${signed(result.score)}`, under: contacts[0] ? `${contacts[0].aPlanet} ${contacts[0].aspect} ${contacts[0].bPlanet}` : '' }} name="astradia-synastry" />
                      <Button variant="text" icon="refresh" onClick={() => runSynastry()} disabled={busy}>Compare again</Button>
                      <Button variant="text" onClick={() => dropSynastry(viewing.userId, 'revoke')} disabled={busy}
                        title="Withdraw your consent. Synastry locks again for both of you.">
                        Revoke consent
                      </Button>
                    </div>
                  </Panel>
                  {result.sharedTransits.length > 0 && (
                    <NightPanel>
                      <div className="flex flex-col gap-6">
                        <h3 className="font-display text-[26px] leading-tight text-night-ink md:text-[30px]">Shared weather right now</h3>
                        <ul className="grid gap-6 md:grid-cols-2">
                          {result.sharedTransits.map((t, i) => (
                            <li key={i} className="flex gap-4">
                              <PlanetGlyph name={t.transitPlanet} size={26} className="mt-0.5 text-gold-bright" />
                              <div className="flex min-w-0 flex-col gap-1.5">
                                <p className="text-[16px] font-semibold text-night-ink">
                                  {t.transitPlanet} touches your {t.hitsA} and {viewing.nick}’s {t.hitsB}
                                </p>
                                <p className="text-[16px] leading-relaxed text-night-ink-2">{undash(t.meaning)}</p>
                              </div>
                            </li>
                          ))}
                        </ul>
                      </div>
                    </NightPanel>
                  )}
                </div>
              )}

              {viewing.synastry === 'accepted' && !result && (
                <Panel className="grid items-center gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,460px)]">
                  <div className="flex flex-col items-start gap-5">
                    <p className="max-w-[44ch] font-display text-[26px] leading-snug text-ink md:text-[30px]">Your charts are linked. See where they meet.</p>
                    <Button size="lg" onClick={() => runSynastry()} disabled={busy}>{comparing ? 'Comparing your charts' : 'Compare your charts'}</Button>
                    <Button variant="text" onClick={() => dropSynastry(viewing.userId, 'revoke')} disabled={busy}
                      title="Withdraw your consent. Synastry locks again for both of you.">
                      Revoke consent
                    </Button>
                  </div>
                  <div className={cn('hidden lg:block', comparing && 'animate-skeleton')}>{ghostWeave}</div>
                </Panel>
              )}

              {(viewing.synastry === 'none' || viewing.synastry === 'declined') && (
                <Panel className="grid items-center gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,460px)]">
                  <div className="flex flex-col items-start gap-5">
                    <p className="max-w-[48ch] text-[17px] leading-relaxed text-ink-2">
                      Synastry compares both birth charts. It unlocks only when you both accept.
                    </p>
                    <Button onClick={() => askSynastry(viewing.userId)} disabled={busy}>Ask to compare charts</Button>
                  </div>
                  <div className="hidden lg:block">{ghostWeave}</div>
                </Panel>
              )}

              {viewing.synastry === 'pending-out' && (
                <Panel className="grid items-center gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,460px)]">
                  <div className="flex flex-col items-start gap-4">
                    <StateLabel kind="rest" className="text-[17px]">Waiting for {viewing.nick} to accept</StateLabel>
                    <Button variant="text" onClick={() => dropSynastry(viewing.userId, 'cancel')} disabled={busy}>Cancel the request</Button>
                  </div>
                  <div className="hidden lg:block">{ghostWeave}</div>
                </Panel>
              )}

              {viewing.synastry === 'pending-in' && (
                <Panel className="grid items-center gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,460px)]">
                  <div className="flex flex-col items-start gap-5">
                    <p className="text-[19px] leading-snug text-ink"><span className="font-semibold">{viewing.nick}</span> wants to compare charts.</p>
                    <div className="flex flex-wrap items-center gap-3">
                      <Button icon="check" onClick={() => answerSynastry(viewing.userId, true)} disabled={busy}>Accept</Button>
                      <Button variant="text" onClick={() => answerSynastry(viewing.userId, false)} disabled={busy}>Decline</Button>
                    </div>
                  </div>
                  <div className="hidden lg:block">{ghostWeave}</div>
                </Panel>
              )}
            </Section>

            {viewing.synastry === 'accepted' && result && (
              <DepthSection key={viewing.userId} ask={() => compareApi.depthWithFriend(viewing.userId)} name={viewing.nick} onUpgrade={onUpgrade} />
            )}

            {viewing.synastry === 'accepted' && sharedDays?.best?.length ? (
              <Section
                title="Good days together"
                description="Ranked by whichever of you has the weaker day. A day only counts as good for the pair if it is good for both."
              >
                <ul className="rd-noscrollbar -mx-4 flex snap-x snap-mandatory list-none gap-4 overflow-x-auto px-4 pb-1 scroll-px-4 sm:-mx-6 sm:px-6 md:mx-0 md:grid md:grid-cols-3 md:gap-5 md:overflow-visible md:px-0">
                  {sharedDays.best.map(d => (
                    <li key={d.date} className="flex w-[80%] shrink-0 snap-start flex-col gap-3 rounded-[24px] border border-line bg-vellum p-5 md:w-auto md:p-7">
                      <p className="font-display text-[26px] leading-tight text-ink">{dayLabel(d.date)}</p>
                      <p className="text-[16px] leading-snug text-ink-2">{d.label}</p>
                      <div className="mt-auto flex flex-wrap gap-x-5 gap-y-1 pt-2 text-[15px] text-ink-2">
                        <span className="inline-flex items-center gap-1.5">You <Delta value={d.mine} digits={0} suffix="" /></span>
                        <span className="inline-flex min-w-0 items-center gap-1.5"><span className="truncate">{viewing.nick}</span> <Delta value={d.theirs} digits={0} suffix="" /></span>
                      </div>
                    </li>
                  ))}
                </ul>
              </Section>
            ) : null}

            <div data-settle>
              <Button variant="text" icon="trash" onClick={() => setRemoveOpen(true)} className="text-rose-ink hover:text-rose">
                Remove {viewing.nick} from your friends
              </Button>
            </div>
          </>
        )}

        <RemoveFriendSheet open={removeOpen} onClose={() => setRemoveOpen(false)} nick={viewing.nick} onRemove={() => removeFriendNow(viewing.userId)} />
        <Notice text={notice} onDismiss={dismissNotice} />
      </Page>
    );
  }

  // ═══ OWN DASHBOARD ═══
  const top8People = top8Friends.flatMap(id => {
    const f = friends?.accepted.find(x => x.userId === id);
    return f ? [{ userId: f.userId, nick: f.nick, avatar: f.avatar, linked: f.synastry === 'accepted' }] : [];
  });
  const incomingRequests = friends?.incoming ?? [];
  const synastryAsks = (friends?.accepted ?? []).filter(f => f.synastry === 'pending-in');
  const waitingNew = unread ? unread.friendRequests + unread.synastryRequests : 0;

  return (
    <Page>
      <input ref={fileRef} type="file" accept="image/png,image/jpeg,image/webp,image/gif" className="hidden"
        onChange={e => onAvatarFile(e.target.files?.[0])} />
      <ProfileCover
        avatar={
          <button type="button" onClick={() => fileRef.current?.click()} className="relative block rounded-full"
            title="Change profile picture. Any graphic works; it is shrunk to fit the 32 KB limit.">
            <Avatar src={myAvatar} email={myNick.display} size={112} surface="night" />
            <span aria-hidden="true" className="absolute bottom-0.5 right-0.5 flex size-9 items-center justify-center rounded-full border-2 border-night bg-gold-bright text-night">
              <Icon name="edit" size={16} />
            </span>
          </button>
        }
        name={myNick.display === '…' ? <Skeleton tone="night" className="h-10 w-56 md:h-12" /> : `@${myNick.display}`}
        headline={profile.headline}
        facts={
          <>
            <span className="inline-flex flex-wrap items-center gap-x-2">
              {myStatus ? (
                <>
                  Mood: <span className="font-semibold text-night-ink">{myStatus.label}</span>
                  <Delta value={myStatus.score} digits={0} suffix="" tone="night" />
                </>
              ) : 'Mood: not shared'}
            </span>
            {personal && (
              <span className="inline-flex flex-wrap items-center gap-x-3 gap-y-1">
                <span className="inline-flex items-center gap-1.5"><PlanetGlyph name="Sun" size={16} className="text-gold-bright" title="Sun" />{personal.signs.sun}</span>
                <span className="inline-flex items-center gap-1.5"><PlanetGlyph name="Moon" size={16} className="text-gold-bright" title="Moon" />{personal.signs.moon}</span>
                <span className="inline-flex items-center gap-1.5"><PlanetGlyph name="Ascendant" size={16} className="text-gold-bright" title="Rising" />{personal.signs.rising}</span>
              </span>
            )}
            {profile.frequency && <span>Tuned to {profile.frequency}</span>}
            {!myNick.raw && myNick.display !== '…' && <span>Your nick is what friends see. Your email stays private.</span>}
            {!!unread?.total && <span className="font-semibold text-gold-bright">{unread.total} new since you last looked</span>}
          </>
        }
        controls={
          <>
            <Button variant="textNight" size="sm" onClick={() => setNickOpen(true)}>{myNick.raw ? 'Change nick' : 'Choose your nick'}</Button>
            {myNick.raw && (
              <Button variant="textNight" size="sm" icon={copied ? 'check' : 'copy'} onClick={copyNick}>{copied ? 'Copied' : 'Copy your nick'}</Button>
            )}
            <Button variant="textNight" size="sm" onClick={() => fileRef.current?.click()}>Change picture</Button>
            {myAvatar && <Button variant="textNight" size="sm" onClick={removeAvatar}>Remove picture</Button>}
            {!!unread?.total && <Button variant="textNight" size="sm" onClick={() => clearUnread('all')}>Mark as seen</Button>}
            {myStatus ? (
              <>
                {day && myStatus.date !== localToday() && <Button variant="textNight" size="sm" onClick={shareStatus}>Update your mood to today</Button>}
                <Button variant="textNight" size="sm" onClick={stopSharing}>Stop sharing your mood</Button>
              </>
            ) : day ? (
              <span className="inline-flex flex-wrap items-center gap-3">
                <Segmented tone="night" size="sm" label="What to share" value={statusFocus} onChange={setStatusFocus}
                  options={[{ value: 'daily', label: 'Daily life' }, { value: 'finances', label: 'Finances' }]} />
                <Button variant="textNight" size="sm" icon="send" onClick={shareStatus}>Share your mood</Button>
              </span>
            ) : null}
          </>
        }
        actions={
          <>
            <Button variant="night" icon="plus" onClick={() => setAddFriendOpen(true)}>Add a friend</Button>
            <Button variant="textNight" icon="edit" onClick={() => setAboutOpen(true)} disabled={!prefsLoaded}>Edit your page</Button>
          </>
        }
        stats={[
          { value: friends ? friends.accepted.length : '…', label: 'Friends' },
          { value: top8Friends.length, label: 'In your Top 8' },
          { value: wallState === 'loading' ? '…' : wall.comments.length, label: 'Notes on your wall' },
        ]}
      />

      {(serviceDown || prefsFailed) && (
        <div data-settle role="alert" className="flex flex-wrap items-center gap-4 rounded-[22px] border border-line bg-vellum p-5 md:px-7">
          <Icon name="alert" className="text-rose-ink" />
          <p className="min-w-0 flex-1 basis-[280px] text-[16px] leading-relaxed text-ink-soft">
            Friends and profiles are temporarily unavailable. Try again in a moment.
            {prefsFailed && ' Your saved dashboard and profile could not be loaded, so changes are switched off until they are.'}
          </p>
          <Button variant="quiet" size="sm" icon="refresh" onClick={retryLoad}>Retry</Button>
        </div>
      )}

      {(incomingRequests.length > 0 || synastryAsks.length > 0) && (
        <Section title="Waiting for you" description={waitingNew ? `${waitingNew} new` : undefined}>
          <div className="grid gap-4 md:grid-cols-2">
            {incomingRequests.map(r => (
              <Card key={r.requestId} className="flex items-stretch gap-4">
                <Avatar src={r.avatar} email={r.nick} size={48} />
                <div className="flex min-w-0 flex-1 flex-col gap-3 [&>div:last-child]:mt-auto">
                  <p className="text-[17px] leading-snug text-ink"><span className="font-semibold">{r.nick}</span> wants to connect</p>
                  <div className="flex flex-wrap items-center gap-2">
                    <Button size="sm" icon="check" onClick={() => answerFriend(r.requestId, true)}>Accept</Button>
                    <Button size="sm" variant="text" onClick={() => answerFriend(r.requestId, false)}>Decline</Button>
                  </div>
                </div>
              </Card>
            ))}
            {synastryAsks.map(f => (
              <Card key={f.userId} className="flex items-stretch gap-4">
                <Avatar src={f.avatar} email={f.nick} size={48} />
                <div className="flex min-w-0 flex-1 flex-col gap-3 [&>div:last-child]:mt-auto">
                  <p className="text-[17px] leading-snug text-ink"><span className="font-semibold">{f.nick}</span> wants to compare charts</p>
                  <div className="flex flex-wrap items-center gap-2">
                    <Button size="sm" onClick={() => answerSynastry(f.userId, true, 'list')} disabled={busy}>Compare charts</Button>
                    <Button size="sm" variant="text" onClick={() => answerSynastry(f.userId, false, 'list')} disabled={busy}>Decline</Button>
                  </div>
                </div>
              </Card>
            ))}
          </div>
        </Section>
      )}

      {/* Your page: who you are beside your wall and your friends, the two columns ending level */}
      <LevelColumns
        label="About you"
        wall={
          <Section
            title="Your wall"
            description={unread?.wallComments ? `${unread.wallComments} new` : undefined}
            actions={!!unread?.wallComments && <Button variant="text" size="sm" onClick={() => clearUnread('wall')}>Mark as seen</Button>}
          >
            {wallState === 'loading' ? <NotesSkeleton /> : wall.comments.length ? (
              <WallFeed page={wall} canRemove={() => true} onRemove={(note) => deleteWallComment(note.id, true)} onOpenAuthor={openPerson} />
            ) : (
              <p className="text-[17px] text-ink-2">Nothing here yet. Walls get written on when you visit your friends.</p>
            )}
          </Section>
        }
        rest={
          <Section
            title="Friends"
            description={friends?.accepted.length ? `${friends.accepted.length} ${friends.accepted.length === 1 ? 'friend' : 'friends'}` : undefined}
            actions={<Button icon="plus" onClick={() => setAddFriendOpen(true)}>Add a friend</Button>}
          >
            {!friends && (serviceDown
              ? <p className="text-[17px] text-ink-2">Your friends will appear here once the connection is back.</p>
              : <FriendsSkeleton />)}
            {friends && (
              <div className="flex flex-col gap-6">
                {orderedFriends.length > 0 && (
                  <ul className="m-0 grid list-none gap-3 p-0 md:grid-cols-3 md:gap-5 xl:grid-cols-4">
                    {orderedFriends.map(f => {
                      const inTop8 = top8Friends.includes(f.userId);
                      return (
                        <li key={f.userId} className="relative min-w-0">
                          <button type="button" onClick={() => openFriend(f)}
                            className="flex h-full w-full items-center gap-4 rounded-[22px] border border-line bg-vellum p-4 pr-16 text-left transition-colors duration-200 hover:border-line-strong hover:bg-violet-wash md:flex-col md:items-start md:gap-5 md:p-6 md:pr-6">
                            <Avatar src={f.avatar} email={f.nick} size={52} linked={f.synastry === 'accepted'} />
                            <span className="flex min-w-0 max-w-full flex-col gap-1.5">
                              <span className="truncate font-display text-[22px] leading-tight text-ink md:text-[24px]">{f.nick}</span>
                              <SynastryLine state={f.synastry} />
                              {sinceLabel(f.since) && <span className="hidden text-[14px] text-ink-muted md:block">{sinceLabel(f.since)}</span>}
                            </span>
                          </button>
                          <button type="button" aria-pressed={inTop8} disabled={!prefsLoaded}
                            aria-label={inTop8 ? `Remove ${f.nick} from your Top 8` : `Add ${f.nick} to your Top 8`}
                            title={inTop8 ? 'Remove from Top 8' : 'Add to Top 8'}
                            onClick={() => toggleTop8(f.userId)}
                            className={cn('absolute right-2 top-1/2 inline-flex size-11 -translate-y-1/2 items-center justify-center rounded-[12px] transition-colors duration-200 disabled:opacity-40 md:right-3 md:top-3 md:translate-y-0',
                              inTop8 ? 'text-violet-deep hover:bg-violet-soft' : 'text-ink-muted hover:bg-mist hover:text-ink')}>
                            <StarIcon filled={inTop8} />
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                )}
                {friends.outgoing.length > 0 && (
                  <div className="flex flex-col gap-1">
                    {friends.outgoing.map(r => (
                      <div key={r.requestId} className="flex min-h-12 flex-wrap items-center gap-x-3 gap-y-1">
                        <Avatar src={r.avatar} email={r.nick} size={32} />
                        <p className="text-[16px] text-ink-2">Request pending: {r.nick}</p>
                        <Button variant="text" size="sm" onClick={() => cancelFriendRequest(r.userId, r.requestId)}>
                          Cancel
                        </Button>
                      </div>
                    ))}
                  </div>
                )}
                {!friends.accepted.length && !friends.incoming.length && !friends.outgoing.length && (
                  <p className="text-[17px] text-ink-2">No friends yet. Add someone by their nick, or share yours so they can add you.</p>
                )}
                <div className="flex flex-col items-start gap-3 rounded-[22px] bg-violet-wash p-5 md:flex-row md:items-center md:justify-between md:gap-8 md:p-7">
                  <p className="max-w-[52ch] text-[17px] leading-relaxed text-ink-2">Someone who is not on Astradia? Compare your chart with anyone’s, or send your compare link.</p>
                  <Button variant="quiet" icon="compare" onClick={onCompare} className="shrink-0">Compare charts</Button>
                </div>
              </div>
            )}
          </Section>
        }
      >
        <div className="flex flex-col gap-3">
          <BlockHead title="Your Top 8" action={<Button variant="text" size="sm" onClick={() => setTop8Open(true)} disabled={!prefsLoaded || !friends}>Choose</Button>} />
          <Top8Grid people={top8People} onOpen={openPerson} onChoose={prefsLoaded && friends ? () => setTop8Open(true) : undefined} />
          {!top8Friends.length && <p className="text-[15px] text-ink-2">No Top 8 yet. Star your favourite people in Friends.</p>}
        </div>
        {!prefsLoaded && !prefsFailed ? (
          <div aria-hidden="true" className="flex flex-col gap-8 rounded-[24px] border border-line bg-vellum p-5 md:p-7">
            {[3, 2, 1].map((lines, i) => (
              <div key={i} className="flex flex-col gap-4">
                <Skeleton className="h-6 w-32" />
                <SkeletonText lines={lines} />
              </div>
            ))}
          </div>
        ) : (
          <>
            <Card className="flex flex-col gap-3">
              <BlockHead title="About you" action={<Button variant="text" size="sm" icon="edit" onClick={() => setAboutOpen(true)} disabled={!prefsLoaded} aria-label="Edit about you">Edit</Button>} />
              {profile.aboutMe || profile.whoToMeet ? (
                <div className="flex flex-col gap-4">
                  {profile.aboutMe && <p className="whitespace-pre-wrap text-[17px] leading-relaxed text-ink-soft">{profile.aboutMe}</p>}
                  {profile.whoToMeet && (
                    <div className="flex flex-col gap-1">
                      <p className="text-[15px] font-semibold text-violet-ink">Who I’d like to meet</p>
                      <p className="whitespace-pre-wrap text-[17px] leading-relaxed text-ink-soft">{profile.whoToMeet}</p>
                    </div>
                  )}
                </div>
              ) : (
                <p className="text-[16px] text-ink-2">Tell friends who you are and who you would like to meet.</p>
              )}
            </Card>
            <Card className="flex flex-col gap-3">
              <BlockHead title="Interests" action={<Button variant="text" size="sm" icon="edit" onClick={() => setInterestsOpen(true)} disabled={!prefsLoaded} aria-label="Edit your interests">Edit</Button>} />
              {INTEREST_KEYS.some(k => profile.interests?.[k])
                ? <InterestRows interests={profile.interests} />
                : <p className="text-[16px] text-ink-2">Nothing yet. Music, films, books and heroes all show on your page.</p>}
            </Card>
            <Card className="flex flex-col gap-2">
              <BlockHead title="Profile frequency" action={<Button variant="text" size="sm" icon="edit" onClick={() => setFrequencyOpen(true)} disabled={!prefsLoaded} aria-label="Edit your profile frequency">Edit</Button>} />
              <p className="text-[17px] text-ink-soft">{profile.frequency ? `Tuned to ${profile.frequency}` : 'None picked'}</p>
            </Card>
          </>
        )}
        {personal && (
          <Card className="flex flex-col gap-3">
            <BlockHead title="Your chart" />
            <ul className="m-0 flex list-none flex-col gap-2 p-0 text-[16px] text-ink-soft">
              <li className="flex items-center gap-2.5"><PlanetGlyph name="Sun" size={17} className="text-violet-ink" />Sun in {personal.signs.sun}</li>
              <li className="flex items-center gap-2.5"><PlanetGlyph name="Moon" size={17} className="text-violet-ink" />Moon in {personal.signs.moon}</li>
              <li className="flex items-center gap-2.5"><PlanetGlyph name="Ascendant" size={17} className="text-violet-ink" />{personal.signs.rising} rising</li>
            </ul>
            <p className="text-[15px] leading-relaxed text-ink-2">
              Born on {aDay(personal.hour.dayTrait.day)}{personal.hour.hourRuler && `, in the hour of ${personal.hour.hourRuler}`}.
              {personal.heb.table && ` Mazal ${personal.heb.table.mazal}, ${personal.heb.formatted}.`}
            </p>
          </Card>
        )}
      </LevelColumns>

      {/* Your PnL: desktop only, and seen by friends only when the member says so */}
      {wantsPnl && (
        <Section
          title="Your PnL"
          description={pnlShared ? 'Friends see it on your page.' : 'Only you see it.'}
          actions={
            <Switch
              label="Friends can see it"
              checked={!!pnlShared}
              onChange={sharePnl}
              disabled={pnlShared === null || (!pnlShared && !pnlSnapshot)}
            />
          }
        >
          <NightPanel>
            <div className="flex flex-col gap-5">
              <Segmented tone="night" size="sm" label="Which results" value={pnlView} onChange={setPnlView}
                options={[{ value: 'open', label: 'Open' }, { value: 'realized', label: '90d realized' }]} className="self-start" />
              {pnlView === 'realized' ? (
                track?.report ? (
                  (() => {
                    const rep = track.report;
                    const rows = [
                      { label: 'Bot', b: rep.bot },
                      { label: 'Manual', b: rep.manual },
                      ...(rep.unattributed.trades > 0 || rep.unattributed.netPnl !== 0
                        ? [{ label: 'Unknown', b: rep.unattributed }]
                        : []),
                    ];
                    if (rep.bot.trades + rep.manual.trades + rep.unattributed.trades === 0) {
                      return <p className="text-[16px] text-night-ink-2">{rep.truncated ? TRACK_PARTIAL : 'Nothing has closed in the last 90 days.'}</p>;
                    }
                    return (
                      <>
                        <MoneyDelta value={rep.net} className="text-[34px]" />
                        <ul className="flex flex-col gap-2">
                          {rows.map(({ label, b }) => (
                            <li key={label} className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5 text-[16px]">
                              <span className="w-16 font-semibold text-night-ink">{label}</span>
                              <MoneyDelta value={b.netPnl} />
                              <span className="text-[15px] text-night-muted">
                                {b.trades} {b.trades === 1 ? 'trade' : 'trades'}{b.wins + b.losses > 0 && ` · ${b.winRate}% won`}
                              </span>
                            </li>
                          ))}
                        </ul>
                        <ReadMore tone="night" label="How this is counted" lessLabel="Show less">
                          <p className="text-[15px] leading-relaxed text-night-ink-2">
                            Realized over 90 days, net of fees, from Hyperliquid’s own fill record, attributed by who opened each position.
                            {rep.unattributed.trades > 0 && ' “Unknown” opened before this window.'}
                          </p>
                        </ReadMore>
                        {rep.truncated && <p role="status" className="text-[15px] font-semibold leading-snug text-gold-bright">{TRACK_PARTIAL}</p>}
                      </>
                    );
                  })()
                ) : track && !track.hasWallet ? (
                  <p className="text-[16px] text-night-ink-2">Connect a trading wallet to see your realized record.</p>
                ) : trackState === 'failed' ? (
                  <p className="text-[16px] text-night-ink-2">Could not read your fill history right now.</p>
                ) : <SkeletonText tone="night" lines={2} />
              ) : pnlSplit ? (
                pnlSplit.bot.rows.length + pnlSplit.man.rows.length === 0 ? (
                  <p className="text-[16px] text-night-ink-2">No open positions right now.</p>
                ) : (
                  <>
                    <MoneyDelta value={pnlSplit.total} className="text-[34px]" />
                    <ul className="flex flex-col gap-2">
                      {([
                        { key: 'bot', label: 'Bot', b: pnlSplit.bot },
                        { key: 'manual', label: 'Manual', b: pnlSplit.man },
                      ] as const).map(({ key, label, b }) => (
                        <li key={key} className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5 text-[16px]">
                          <span className="w-16 font-semibold text-night-ink">{label}</span>
                          <Delta value={b.pnl >= 0 ? Math.abs(b.pct) : -Math.abs(b.pct)} digits={1} tone="night" />
                          <MoneyDelta value={b.pnl} className="text-[15px]" />
                          {b.rows.length > 0 && <span className="text-[15px] text-night-muted">{b.rows.map(p => p.coin).join(', ')}</span>}
                        </li>
                      ))}
                    </ul>
                    <ReadMore tone="night" label="How this is counted" lessLabel="Show less">
                      <p className="text-[15px] leading-relaxed text-night-ink-2">
                        Unrealized, on open positions only. The percentage is the return on the margin deployed in each bucket.
                      </p>
                    </ReadMore>
                  </>
                )
              ) : liveState === 'failed' ? (
                <p className="text-[16px] text-night-ink-2">Could not read your positions. Connect a trading wallet in the bot tab.</p>
              ) : <SkeletonText tone="night" lines={2} />}
            </div>
          </NightPanel>
        </Section>
      )}

      {/* ── Sheets ── */}
      <AddFriendSheet open={addFriendOpen} onClose={() => setAddFriendOpen(false)} value={friendNick} onChange={setFriendNick} onSend={sendFriendRequest} />
      <NickSheet open={nickOpen} onClose={() => setNickOpen(false)} current={myNick.raw ?? ''} onSave={saveNick} />
      <AboutSheet open={aboutOpen} onClose={() => setAboutOpen(false)} profile={profile}
        onSave={(patch) => { setProfileField(patch); setAboutOpen(false); }} />
      <InterestsSheet open={interestsOpen} onClose={() => setInterestsOpen(false)} interests={profile.interests ?? {}}
        onSave={(interests) => { setProfileField({ interests }); setInterestsOpen(false); }} />
      <FrequencySheet open={frequencyOpen} onClose={() => setFrequencyOpen(false)} value={profile.frequency ?? ''} options={FREQUENCIES}
        onSave={(frequency) => { setProfileField({ frequency }); setFrequencyOpen(false); }} />
      <Sheet open={top8Open} onClose={() => setTop8Open(false)} title="Your Top 8"
        description={`Friends see them on your page. ${top8Friends.length} of 8 chosen.`}
        footer={<Button onClick={() => setTop8Open(false)}>Done</Button>}>
        {friends?.accepted.length ? (
          <ul className="m-0 flex list-none flex-col gap-1 p-0">
            {friends.accepted.map(f => {
              const on = top8Friends.includes(f.userId);
              return (
                <li key={f.userId}>
                  <button type="button" aria-pressed={on} onClick={() => toggleTop8(f.userId)}
                    className={cn('flex min-h-12 w-full items-center gap-3 rounded-[14px] px-3 text-left transition-colors duration-200', on ? 'bg-violet-wash' : 'hover:bg-violet-wash/60')}>
                    <Avatar src={f.avatar} email={f.nick} size={24} />
                    <span className="min-w-0 flex-1 truncate text-[16px] text-ink">{f.nick}</span>
                    <StarIcon filled={on} className={on ? 'text-violet-deep' : 'text-ink-muted'} />
                  </button>
                </li>
              );
            })}
          </ul>
        ) : (
          <p className="text-[16px] text-ink-2">Add friends first. Your Top 8 is chosen from them.</p>
        )}
      </Sheet>
      <Notice text={notice} onDismiss={dismissNotice} />
    </Page>
  );
}

/** A profile's interests, each under its own name: music, films, books, heroes. */
function InterestRows({ interests }: { interests: SocialProfile['interests'] }) {
  return (
    <dl className="m-0 flex flex-col divide-y divide-line">
      {INTEREST_QUESTIONS.filter(q => interests?.[q.key]).map(q => (
        <div key={q.key} className="flex flex-col gap-1 py-3 first:pt-0 last:pb-0">
          <dt className="text-[14px] font-semibold text-violet-ink">{q.label}</dt>
          <dd className="m-0 text-[16px] leading-relaxed text-ink-soft">{interests?.[q.key]}</dd>
        </div>
      ))}
    </dl>
  );
}

/** Small async score line for a friend's asset widget (public asset data). */
function AssetLine({ symbol }: { symbol: string }) {
  const [s, setS] = useState<AssetScore | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!ownValue(ASSET_CHARTS, symbol)) return;
    analysisApi.calculateNatalTransitScoreBatch({ assets: [{ symbol }] }).then(r => {
      const row = ownValue(r.results, symbol);
      if (row?.success) setS({ score: row.transitScore ?? 0, outlook: row.outlook ?? 'neutral' });
      else setFailed(true);
    }).catch(() => setFailed(true));
  }, [symbol]);
  if (!s) return failed
    ? <p className="text-[15px] text-night-muted">No signal right now.</p>
    : <Skeleton tone="night" className="mt-1 h-5 w-28" />;
  return (
    <p className="flex flex-wrap items-center gap-x-2.5 text-[16px]">
      <StateLabel kind={outlookKind(s.outlook)} tone="night">{outlookWord(s.outlook)}</StateLabel>
      <span className="tabular-nums text-night-ink-2">{signed(s.score)}</span>
    </p>
  );
}
