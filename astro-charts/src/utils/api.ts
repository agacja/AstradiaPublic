// API client for communicating with backend endpoints
import { PLAN_PRICE, type Plan } from './plans';

// API base URL - uses environment variable in production
export const API_BASE = import.meta.env.VITE_API_URL || '/api';

export interface User {
  id: string;
  email: string;
  createdAt: string;
  token?: string; // JWT token for authenticated requests
  subscription: {
    status: 'active' | 'cancelled' | 'expired' | 'none';
    provider: 'stripe' | 'nowpayments' | 'apple' | 'daimo' | null;
    expiresAt: string | null;
    /** What the membership opens. `null` without one, and left out by a server that knows one plan. */
    plan?: Plan | null;
    /** How long it is a Markets one, if not for as long as it lasts. */
    marketsUntil?: string | null;
  };
}

export interface AuthResponse {
  success: boolean;
  user?: User;
  token?: string;
  error?: string;
}

// Birth data for personalized bot signals
export interface BirthDataInput {
  birthDate: string;        // YYYY-MM-DD
  birthTime: string;        // HH:MM
  birthLocation: string;
  birthLatitude: number;
  birthLongitude: number;
  birthTimezoneOffset: number;
  currentLocation?: string;
  currentLatitude?: number;
  currentLongitude?: number;
}

export interface BirthDataResponse {
  birthDate: string | null;
  birthTime: string | null;
  birthLocation: string | null;
  birthLatitude: number | null;
  birthLongitude: number | null;
  birthTimezoneOffset: number | null;
  currentLocation: string | null;
  currentLatitude: number | null;
  currentLongitude: number | null;
}

export interface CheckoutResponse {
  success: boolean;
  checkoutUrl?: string;
  sessionId?: string;
  error?: string;
}

export interface CryptoPaymentResponse {
  success: boolean;
  paymentId?: string;
  checkoutUrl?: string;
  error?: string;
}

export interface CryptoStatusResponse {
  success: boolean;
  status?: string;
  payment?: {
    id: string;
    status: string;
    payAddress?: string;
    payCurrency?: string;
    payAmount?: number;
    actuallyPaid?: number;
  };
  error?: string;
}

// Get stored auth token
export function getAuthToken(): string | null {
  return localStorage.getItem('auth_token');
}

// Set auth token
export function setAuthToken(token: string): void {
  localStorage.setItem('auth_token', token);
  window.dispatchEvent(new Event('auth-token-changed'));
}

// Clear auth token
export function clearAuthToken(): void {
  localStorage.removeItem('auth_token');
  window.dispatchEvent(new Event('auth-token-changed'));
}

/** Thrown by fetchWithAuth for a non-2xx answer. The message is unchanged (the
 *  server's text, or "HTTP <status>"); status and the server's machine-readable
 *  code are carried alongside so callers can tell a refusal from an outage. */
export class ApiError extends Error {
  status: number;
  code?: string;
  constructor(message: string, status: number, code?: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

// Generic fetch wrapper with auth
async function fetchWithAuth<T>(
  endpoint: string,
  options: RequestInit = {}
): Promise<T> {
  const token = getAuthToken();

  const headers: HeadersInit = {
    'Content-Type': 'application/json',
    ...(options.headers || {}),
  };

  if (token) {
    (headers as Record<string, string>)['Authorization'] = `Bearer ${token}`;
  }

  const response = await fetch(`${API_BASE}${endpoint}`, {
    ...options,
    headers,
  });

  if (!response.ok) {
    const errorData = await response.json().catch(() => ({ error: 'Request failed' }));
    throw new ApiError(
      errorData.error || `HTTP ${response.status}`,
      response.status,
      typeof errorData.code === 'string' ? errorData.code : undefined,
    );
  }

  return response.json();
}

// Auth API
export const authApi = {
  register: async (email: string, password: string): Promise<AuthResponse> => {
    return fetchWithAuth('/auth/register', {
      method: 'POST',
      body: JSON.stringify({ email, password }),
    });
  },

  login: async (email: string, password: string): Promise<AuthResponse> => {
    return fetchWithAuth('/auth/login', {
      method: 'POST',
      body: JSON.stringify({ email, password }),
    });
  },

  verify: async (): Promise<AuthResponse> => {
    return fetchWithAuth('/auth/verify', {
      method: 'GET',
    });
  },

  logout: (): void => {
    clearAuthToken();
  },

  // Alchemy Account Kit authentication
  // Creates or links user account based on Alchemy OAuth
  alchemyAuth: async (email: string, alchemyId: string, walletAddress?: string): Promise<AuthResponse> => {
    return fetchWithAuth('/auth/alchemy', {
      method: 'POST',
      body: JSON.stringify({ email, alchemyId, walletAddress }),
    });
  },

  // Privy authentication (Alchemy's migrated signer). The server verifies the
  // Privy access token (ES256) and keys the account on the verified DID —
  // email/walletAddress are attributes only.
  privyAuth: async (accessToken: string, email?: string, walletAddress?: string): Promise<AuthResponse> => {
    return fetchWithAuth('/auth/privy', {
      method: 'POST',
      body: JSON.stringify({ accessToken, email, walletAddress }),
    });
  },

  // One-time trading-wallet setup (no raw keys, nothing to paste). The server
  // creates a user-OWNED Privy wallet (exportable by the user anytime) with
  // the app's key as an additional signer so the bot trades automatically.
  setupPrivyAgent: async (): Promise<{ success: boolean; agentAddress?: string; masterAddress?: string; registered?: boolean; alreadySetup?: boolean; error?: string }> => {
    return fetchWithAuth('/trading-config/setup-privy-agent', {
      method: 'POST',
      body: JSON.stringify({}),
    });
  },

  // Save user's birth data for personalized bot signals
  saveBirthData: async (birthData: BirthDataInput): Promise<{ success: boolean; error?: string }> => {
    return fetchWithAuth('/auth/birth-data', {
      method: 'POST',
      body: JSON.stringify(birthData),
    });
  },

  // Get user's birth data from database
  getBirthData: async (): Promise<{ success: boolean; birthData: BirthDataResponse | null; error?: string }> => {
    return fetchWithAuth('/auth/birth-data', {
      method: 'GET',
    });
  },
};

/** The promo code the user validated before checking out. Both checkout
 *  routes accept one and apply the discount + record the affiliate referral;
 *  until this was wired, the code was validated, shown as applied, stored —
 *  and then never sent, so the customer paid full price and the affiliate
 *  earned nothing. */
export function storedPromoCode(): string | undefined {
  try { return localStorage.getItem('astradia_promo_code') || undefined; }
  catch { return undefined; }
}

// Stripe API
export const stripeApi = {
  createCheckout: async (plan: Plan, promoCode?: string): Promise<CheckoutResponse> => {
    const code = promoCode ?? storedPromoCode();
    return fetchWithAuth('/stripe/create-checkout', {
      method: 'POST',
      body: JSON.stringify({ plan, expectedPriceCents: Math.round(PLAN_PRICE[plan] * 100), promoCode: code || undefined }),
    });
  },

  /** Moves a membership paid by card from Pro to Markets. The card is charged the difference. */
  upgrade: (): Promise<{ success: boolean }> => fetchWithAuth('/stripe/upgrade', { method: 'POST', body: '{}' }),

  getSubscriptionStatus: async (): Promise<{ status: string; expiresAt: string | null }> => {
    return fetchWithAuth('/stripe/subscription-status', {
      method: 'GET',
    });
  },
};

// Two charts compared (server-rust, compare.rs).
export type CompareTone = 'flows' | 'tests' | 'mixed' | 'quiet';
export interface CompareBirth {
  /** The moment of birth, in UTC. */
  birthDate: string;
  latitude: number;
  longitude: number;
  hourKnown: boolean;
}
export interface CompareReading {
  success: boolean;
  /** -100 to 100. */
  score: number;
  label: string;
  summary: string;
  parts: Array<{ name: string; tone: CompareTone; text: string }>;
  contacts: Array<{ mine: string; theirs: string; aspect: string; tone: CompareTone; orb?: number; meaning: string }>;
  /** What the sky touches in both charts now. */
  together: string[];
}
/** One person's planet in its sign, and what it says of them. */
export interface DepthSign {
  planet: string;
  sign: string;
  text: string;
}
/** Two charts read in depth, for members with Pro (server-rust, compare/depth.rs). */
export interface DepthReading {
  success: boolean;
  score: number;
  label: string;
  opening: string[];
  parts: Array<{
    name: string;
    tone: CompareTone;
    lead: string;
    you?: DepthSign;
    they?: DepthSign;
    /** What the two signs say of each other. */
    between?: string;
    contacts: Array<{ mine: string; theirs: string; aspect: string; tone: CompareTone; orb: number; text: string; way?: string }>;
    helps: string;
  }>;
  /** Where each one's planets fall in the other's houses: none without the other's hour. */
  houses: Array<{ whose: 'you' | 'they'; placed: Array<{ planet: string; house: number; area: string; text: string }> }>;
  /** The chart of the midpoints. */
  bond: {
    planets: Array<DepthSign & { house?: number }>;
    aspects: Array<{ planets: [string, string]; aspect: string; tone: CompareTone; text: string }>;
  };
  ahead: Array<{ month: string; days: Array<{ date: string; tone: CompareTone; title: string; text: string }> }>;
}
export interface CompareLink {
  success: boolean;
  code: string | null;
  /** How often the link was read. */
  read: number;
}
/** How many minutes the reader's clock is ahead of UTC. */
const clockOffset = () => -new Date().getTimezoneOffset();

export const compareApi = {
  two: (mine: CompareBirth, theirs: CompareBirth): Promise<CompareReading> =>
    fetchWithAuth('/compare', { method: 'POST', body: JSON.stringify({ mine, theirs }) }),
  /** The same two births in depth. Needs Pro. */
  depth: (mine: CompareBirth, theirs: CompareBirth): Promise<DepthReading> =>
    fetchWithAuth('/compare/depth', { method: 'POST', body: JSON.stringify({ mine, theirs, offset: clockOffset() }) }),
  /** With a friend, once both have said yes to comparing. Needs Pro. */
  depthWithFriend: (userId: string): Promise<DepthReading> =>
    fetchWithAuth(`/compare/friends/${encodeURIComponent(userId)}/depth`, { method: 'POST', body: JSON.stringify({ offset: clockOffset() }) }),
  link: (): Promise<CompareLink> => fetchWithAuth('/compare/link'),
  makeLink: (renew = false): Promise<CompareLink> => fetchWithAuth('/compare/link', { method: 'POST', body: JSON.stringify(renew ? { renew } : {}) }),
  endLink: (): Promise<{ success: boolean }> => fetchWithAuth('/compare/link', { method: 'DELETE' }),
  /** Whose link a code is. */
  whose: (code: string): Promise<{ success: boolean; nick: string }> => fetchWithAuth(`/compare/with/${encodeURIComponent(code)}`),
  withMember: (code: string, birth: CompareBirth): Promise<CompareReading & { nick: string }> =>
    fetchWithAuth(`/compare/with/${encodeURIComponent(code)}/reading`, { method: 'POST', body: JSON.stringify(birth) }),
};

// A page made to be found by searching (server-rust, pages.rs).
export interface FoundLink {
  path: string;
  name: string;
  note?: string;
  symbol?: string;
}
export interface FoundPageData {
  path: string;
  title: string;
  description: string;
  h1: string;
  lead: string;
  /** The screen the page opens. */
  opens?: string;
  button?: string;
  symbol?: string;
  sky: Array<{ planet: string; sign: string; text: string }>;
  sections: Array<{ head: string; text: string[] }>;
  groups: Array<{ head: string; links: FoundLink[] }>;
  faq: Array<{ q: string; a: string }>;
}
export const pagesApi = {
  get: (path: string): Promise<{ success: boolean; page: FoundPageData }> => fetchWithAuth(`/pages?path=${encodeURIComponent(path)}`),
};

// NOWPayments API (crypto payments)
export const cryptoApi = {
  // Create a payment (returns checkout URL)
  createPayment: async (plan: Plan, promoCode?: string): Promise<CryptoPaymentResponse> => {
    const code = promoCode ?? storedPromoCode();
    return fetchWithAuth('/nowpayments/create-payment', {
      method: 'POST',
      body: JSON.stringify({ plan, expectedPriceCents: Math.round(PLAN_PRICE[plan] * 100), promoCode: code || undefined }),
    });
  },

  // Check payment status
  getPaymentStatus: async (paymentId: string): Promise<CryptoStatusResponse> => {
    return fetchWithAuth(`/nowpayments/payment-status/${paymentId}`, {
      method: 'GET',
    });
  },

  reconcilePayment: async (paymentId: string): Promise<{ success: boolean; status: string; subscriptionActive: boolean; expiresAt: string | null }> => {
    return fetchWithAuth('/nowpayments/reconcile', {
      method: 'POST',
      body: JSON.stringify({ paymentId }),
    });
  },
};

// Analysis API - Proprietary weighted scoring algorithm (server-side protected).
// The server computes the sky itself. A page sends the two display hints whose
// models still run in the browser, and nothing else.
export interface AnalysisInput {
  fibonacciPlanetary?: {
    activeFibSignals: string[];
    fibConfluence: boolean;
  };
  bradleySiderograph?: {
    nearTurningPoint: boolean;
  };
}

export interface WeightedIndicator {
  indicator: string;
  weight: number;
  impact: 'BULLISH' | 'BEARISH' | 'VOLATILE' | 'NEUTRAL';
  importance: 'CRITICAL' | 'HIGH' | 'MODERATE' | 'LOW';
  description: string;
}

export interface AnalysisResponse {
  success: boolean;
  weightedIndicators?: {
    indicators: WeightedIndicator[];
    totalBullishWeight: number;
    totalBearishWeight: number;
    totalVolatileWeight: number;
    netScore: number;
    dominantSignal: 'BULLISH' | 'BEARISH' | 'VOLATILE' | 'NEUTRAL';
  };
  overallCaution?: 'EXTREME' | 'HIGH' | 'MODERATE' | 'LOW';
  summary?: string;
  outlook?: 'bullish' | 'bearish' | 'volatile' | 'neutral';
  error?: string;
}

// Asset types for specialized weight calculations
export type AssetType = 'crypto' | 'gold' | 'silver' | 'oil' | 'personal';

export interface SocialWidget {
  id: string;
  type: 'asset' | 'personal-today' | 'transits' | 'kabbalah-basics' | 'pnl';
  symbol?: string;
  shared: boolean;
}

/** A scored day from the Go day-scoring engine. */
export interface ScoredDay {
  date: string; score: number; label: string;
  love: number; money: number; health: number;
  hits: Array<{ transit: string; natal: string; aspect: string; orb: number; score: number; areas: string[] }>;
}
export interface UpcomingInsights {
  success: boolean;
  days: number;
  today: ScoredDay;
  best: ScoredDay[];
  worst: ScoredDay[];
  byArea: { love: ScoredDay[]; money: ScoredDay[]; health: ScoredDay[] };
  all: ScoredDay[];
  error?: string;
}

export type SynastryConsentState = 'none' | 'pending-out' | 'pending-in' | 'accepted' | 'declined';

// Self-published "share your status" blob — today's calendar score in the
// focus the user chose. Computed by the TS calendar engine, stored by Go.
export interface SharedStatus {
  focus: 'daily' | 'finances';
  score: number;
  label: string;
  date: string; // YYYY-MM-DD, sharer's local day
  /** Which tradition produced the score — friends see the label. */
  system?: 'western' | 'vedic' | 'kabbalah';
  highlights?: string[];
  updatedAt?: string;
}

/** A member's PnL as they chose to show it to friends: what their own page
 *  read from their trading account, in USD, and when. */
export interface SharedPnl {
  open: number;
  realized: number;
  trades: number;
  updatedAt?: string;
}

// MySpace-style profile layer: headline, blurbs, interests, Top 8, frequency.
export interface SocialProfile {
  headline?: string;
  aboutMe?: string;
  whoToMeet?: string;
  interests?: Partial<Record<'general' | 'music' | 'movies' | 'books' | 'heroes', string>>;
  frequency?: string;
}

export interface SocialPrefsDoc {
  widgets: SocialWidget[];
  profile?: SocialProfile;
  top8?: string[];
}

export interface WallComment {
  id: string;
  authorId: string;
  authorNick: string;
  /** Only from a social service older than `WallPage.pictures`. */
  authorAvatar?: string;
  body: string;
  createdAt: string;
}

/** One page of a wall. Asked for with ?pictures=map, the social service sends
 *  each author's picture once, in `pictures` (author id -> data URL; an author
 *  without a picture is absent), and none on the comments. A service older
 *  than that parameter ignores it and sends the picture on every comment.
 *  Draw pictures with wallPicture (utils/wall-post), which reads either. */
export interface WallPage {
  comments: WallComment[];
  pictures?: Record<string, string>;
}

/** Live Hyperliquid position state for the signed-in user. `manualCoins`
 *  lists the coins whose open position was opened by hand, which is what
 *  separates bot PnL from manual PnL. */
export interface LivePositions {
  success: boolean;
  positions: Array<{
    coin: string; side: string; size: number; entryPrice: number; currentPrice: number;
    leverage: number; pnl: number; pnlPercent: number; positionValue: number;
    marginUsed: number; returnOnEquity: number;
  }>;
  manualCoins: string[];
  accountSummary: {
    accountValue: number; totalMarginUsed: number; totalNtlPos: number;
    withdrawable: number; totalUnrealizedPnl: number;
  };
  error?: string;
}

/** Realized performance, computed in Go from Hyperliquid's own fill history
 *  and attributed by who OPENED each position (see server-go/internal/track). */
export interface TrackBucket {
  owner: 'bot' | 'manual' | 'unattributed';
  netPnl: number; grossPnl: number; fees: number;
  trades: number; wins: number; losses: number; winRate: number;
  bestPnl: number; worstPnl: number; volume: number;
}
export interface TrackRecord {
  success: boolean;
  hasWallet: boolean;
  days: number;
  report: {
    bot: TrackBucket; manual: TrackBucket; unattributed: TrackBucket;
    net: number; fills: number;
    byCoin: Array<{ coin: string; bot: number; manual: number; unattributed: number; net: number }>;
    recent: Array<{ coin: string; owner: 'bot' | 'manual' | 'unattributed'; pnl: number; gross: number; fees: number; openedAt: number; closedAt: number }>;
    openOwners: Record<string, 'bot' | 'manual' | 'unattributed'>;
    /** The fill history was read only in part: the newest fills are missing. */
    truncated?: boolean;
  } | null;
  botLog: Array<{ coin: string; action: string; side: string; size: number; price: number; leverage: number; status: string; createdAt: string }>;
  error?: string;
}

export const tradingApi = {
  livePositions: () => fetchWithAuth<LivePositions>('/bot-internal/live-positions'),
  trackRecord: (days = 90) => fetchWithAuth<TrackRecord>(`/track-record?days=${days}`),
};

// Social domain — served by the Go service through the /api/social proxy.
export const socialApi = {
  getPrefs: () => fetchWithAuth<{ success: boolean; prefs: SocialPrefsDoc | null }>('/social/prefs'),
  setPrefs: (doc: SocialPrefsDoc) =>
    fetchWithAuth<{ success: boolean }>('/social/prefs', { method: 'PUT', body: JSON.stringify(doc) }),
  getWall: () => fetchWithAuth<{ success: boolean } & WallPage>('/social/wall?pictures=map'),
  friendWall: (userId: string) =>
    fetchWithAuth<{ success: boolean } & WallPage>(`/social/friends/${userId}/wall?pictures=map`),
  postWall: (userId: string, body: string) =>
    fetchWithAuth<{ success: boolean; id: string }>(`/social/friends/${userId}/wall`, {
      method: 'POST', body: JSON.stringify({ body }),
    }),
  deleteWall: (commentId: string) =>
    fetchWithAuth<{ success: boolean }>(`/social/wall/${commentId}`, { method: 'DELETE' }),
  // A picture is optional on every row: pending requests (incoming and
  // outgoing) carry none, and a friend may have none. A request the other
  // member declined is not marked as such for the member who sent it; it
  // stays in `outgoing`, so nothing here may expect to see a decline.
  getFriends: () => fetchWithAuth<{
    success: boolean;
    friends: {
      accepted: Array<{ userId: string; nick: string; since?: string; synastry: SynastryConsentState; avatar?: string | null }>;
      incoming: Array<{ requestId: string; userId: string; nick: string; avatar?: string | null }>;
      outgoing: Array<{ requestId: string; userId: string; nick: string; avatar?: string | null }>;
    };
  }>('/social/friends'),
  /** Friends are added by nick only (what the app shows). Never send an email:
   *  the service rejects a request that carries one. */
  requestFriend: (nick: string) =>
    fetchWithAuth<{ success: boolean; result?: string; error?: string }>('/social/friends/request', {
      method: 'POST',
      body: JSON.stringify({ nick }),
    }),
  getUnread: () => fetchWithAuth<{
    success: boolean;
    unread: { friendRequests: number; synastryRequests: number; wallComments: number; total: number };
  }>('/social/unread'),
  markSeen: (scope: 'friends' | 'synastry' | 'wall' | 'all' = 'all') =>
    fetchWithAuth<{ success: boolean }>('/social/seen', { method: 'POST', body: JSON.stringify({ scope }) }),
  bestDaysWith: (userId: string, days = 21) => fetchWithAuth<{
    success: boolean; with: string; days: number;
    best: Array<{ date: string; mine: number; theirs: number; both: number; label: string }>;
    all: Array<{ date: string; mine: number; theirs: number; both: number; label: string }>;
    error?: string;
  }>(`/social/friends/${userId}/best-days?days=${days}`),
  respondFriend: (requestId: string, accept: boolean) =>
    fetchWithAuth<{ success: boolean }>('/social/friends/respond', {
      method: 'POST', body: JSON.stringify({ requestId, accept }),
    }),
  /** Ends a friendship, and also withdraws a friend request this member sent
   *  to that person. `success` is false when there was nothing to remove;
   *  either way nothing is left, so callers treat both answers as done. */
  removeFriend: (userId: string) =>
    fetchWithAuth<{ success: boolean }>(`/social/friends/${userId}`, { method: 'DELETE' }),
  /** Withdraws one friend request this member sent, and nothing else: if the
   *  other member has accepted it meanwhile, the friendship is left alone.
   *  `success` is false when that request was no longer waiting. */
  withdrawFriendRequest: (userId: string, requestId: string) =>
    fetchWithAuth<{ success: boolean }>(`/social/friends/${userId}?request=${encodeURIComponent(requestId)}`, { method: 'DELETE' }),
  friendDashboard: (userId: string) =>
    fetchWithAuth<{
      success: boolean; nick: string;
      widgets: Array<{ id: string; type: string; symbol?: string }>;
      today: { score: number; label: string; highlights: string[] } | null;
      status: SharedStatus | null;
      /** Their PnL, only while they show it to friends. */
      pnl: SharedPnl | null;
      avatar: string | null;
      profile: SocialProfile | null;
      top8: Array<{ userId: string; nick: string; avatar?: string | null }>;
    }>(`/social/friends/${userId}/dashboard`),
  requestSynastry: (userId: string) =>
    fetchWithAuth<{ success: boolean; result: 'requested' | 'accepted' | 'already-requested' | 'already-accepted' }>(
      `/social/friends/${userId}/synastry/request`, { method: 'POST', body: '{}' }),
  respondSynastry: (userId: string, accept: boolean) =>
    fetchWithAuth<{ success: boolean }>(`/social/friends/${userId}/synastry/respond`, {
      method: 'POST', body: JSON.stringify({ accept }),
    }),
  revokeSynastry: (userId: string) =>
    fetchWithAuth<{ success: boolean }>(`/social/friends/${userId}/synastry`, { method: 'DELETE' }),
  getNick: () => fetchWithAuth<{ success: boolean; nick: string | null; display: string }>('/social/nick'),
  setNick: (nick: string) =>
    fetchWithAuth<{ success: boolean }>('/social/nick', { method: 'PUT', body: JSON.stringify({ nick }) }),
  getAvatar: () => fetchWithAuth<{ success: boolean; avatar: string | null }>('/social/avatar'),
  setAvatar: (image: string) =>
    fetchWithAuth<{ success: boolean }>('/social/avatar', { method: 'PUT', body: JSON.stringify({ image }) }),
  clearAvatar: () => fetchWithAuth<{ success: boolean }>('/social/avatar', { method: 'DELETE' }),
  getStatus: () => fetchWithAuth<{ success: boolean; status: SharedStatus | null }>('/social/status'),
  /** The member's own PnL as friends see it, or null while it is not shared. */
  getPnl: () => fetchWithAuth<{ success: boolean; pnl: SharedPnl | null }>('/social/pnl'),
  setPnl: (pnl: Omit<SharedPnl, 'updatedAt'>) =>
    fetchWithAuth<{ success: boolean }>('/social/pnl', { method: 'PUT', body: JSON.stringify(pnl) }),
  clearPnl: () => fetchWithAuth<{ success: boolean }>('/social/pnl', { method: 'DELETE' }),
  setStatus: (status: Omit<SharedStatus, 'updatedAt'>) =>
    fetchWithAuth<{ success: boolean }>('/social/status', { method: 'PUT', body: JSON.stringify(status) }),
  clearStatus: () => fetchWithAuth<{ success: boolean }>('/social/status', { method: 'DELETE' }),
  friendSynastry: (userId: string) =>
    fetchWithAuth<{
      success: boolean; with: string;
      synastry: {
        score: number; label: string; headline: string;
        natalAspects: Array<{ aPlanet: string; bPlanet: string; aspect: string; orb: number; score: number; meaning: string }>;
        sharedTransits: Array<{ transitPlanet: string; hitsA: string; hitsB: string; meaning: string }>;
      };
      error?: string;
    }>(`/social/friends/${userId}/synastry`),
};

/** The published birth-period entry for a local calendar date. */
export interface BirthTotem {
  animal: string;
  moon: string;
  span: string;
  stone: string;
  clan: string;
  element: string;
  direction: string;
  spiritKeeper: string;
  nature: string;
  gifts: string;
  challenge: string;
  source: string;
}

/** One pillar of a Four Pillars (BaZi) chart. */
export interface ChinesePillar {
  name: 'Year' | 'Month' | 'Day' | 'Hour';
  meaning: string;
  stem: string;
  stemGlyph: string;
  branch: string;
  branchGlyph: string;
  animal: string;
  element: string;
  branchElement: string;
  yang: boolean;
  hours?: string;
}

/** Chinese astrology for one birth, as the server reads it. */
export interface ChineseReading {
  zodiac: {
    year: number;
    animal: string;
    element: string;
    yang: boolean;
    stem: string;
    stemGlyph: string;
    branch: string;
    branchGlyph: string;
    newYear: string | null;
    nature: string;
    strengths: string;
    watch: string;
    love: string;
    elementNote: string;
    bestMatches: string[];
    clash: string;
  };
  pillars: ChinesePillar[];
  dayMaster: { stem: string; glyph: string; element: string; yang: boolean; image: string; core: string; best: string; pressure: string };
  elements: { element: string; count: number }[];
  strong: { element: string; text: string }[];
  missing: { element: string; text: string }[];
  thisYear: { year: number; animal: string; element: string; stemGlyph: string; branchGlyph: string; title: string; text: string };
  today: ChineseDay;
  solarTime: string;
  solarMinusClock: number;
}

/** The member's day in Chinese astrology: the day's pillar against their chart. */
export interface ChineseDay {
  /** The member's own date, "2026-11-30". */
  date: string;
  /** "Fire Horse". */
  pillar: string;
  stemGlyph: string;
  branchGlyph: string;
  animal: string;
  element: string;
  /** The month of the solar calendar the day falls in: "Fire Rat". */
  month: string;
  score: number;
  label: string;
  /** What the day's stem is to the Day Master: one of the Ten Gods. */
  god: { name: string; glyph: string; short: string; text: string };
  /** What the day's animal does to the member's own; absent when they have no tie. */
  withYou?: string;
  /** Said when the day's animal clashes with the day pillar of birth. */
  selfClash?: string;
  /** The Tong Shu almanac's officer of the day. */
  officer: { name: string; glyph: string; text: string };
}

export const chineseApi = {
  /**
   * The zodiac animal and Four Pillars of a birth, read on the server from the
   * Sun's exact place, with the member's day on `today`, their own date.
   */
  reading: (birth: Date, latitude: number, longitude: number, timezoneOffset: number, today: string): Promise<ChineseReading & { success: boolean }> =>
    fetchWithAuth('/astrology/chinese', {
      method: 'POST',
      body: JSON.stringify({ birthDate: birth.toISOString(), latitude, longitude, timezoneOffset, today }),
    }),
};

/** Tarot birth cards: the Major Arcana cards of a birth date, as the server finds and reads them. */
export interface BirthCards {
  /** The sums that found the cards, as written out: "10 + 24 + 19 + 92 = 145". */
  sums: string[];
  /** The personality card first and the soul card last; a bridge card between when there are three. */
  cards: { number: number; name: string; role: 'Personality' | 'Bridge' | 'Soul'; roleText: string; essence: string; gift: string; lesson: string }[];
  path: { name: string; text: string };
}

/** When a spread that waits for the Moon is open: now, or the next time. */
export interface TarotWindow {
  open: boolean;
  opensAt: string;
  exactAt: string;
  closesAt: string;
  /** The sign the Moon is in at the exact moment. */
  sign: string;
}

/** A tarot spread as the server offers it: what it is for and how it lies. */
export interface TarotSpreadOffer {
  requiresPro?: boolean;
  id: string;
  name: string;
  /** What it is for, in a few words. */
  short: string;
  purpose: string;
  when: string;
  cards: number;
  /** Whether it can be asked about one area of life. */
  area: boolean;
  moon: 'new' | 'full' | null;
  window: TarotWindow | null;
  /** The table in card widths. A card is 1 wide and 5/3 high. */
  width: number;
  height: number;
  /** The places in the order they are dealt: the middle of each card. */
  places: { title: string; asks: string; x: number; y: number; turned: boolean }[];
}

/** A spread as the server drew and read it. */
export interface TarotSpreadReading {
  spread: { id: string; name: string };
  /** The area of life it was asked about. */
  about: string | null;
  headline: string;
  story: { title: string; text: string }[];
  balance: string;
  advice: { when: string; text: string }[];
  cards: {
    number: number;
    place: string;
    asks: string;
    name: string;
    reversed: boolean;
    mark: { kind: 'flow' | 'test' | 'rest'; text: string };
    /** What the card says in this place. */
    headline: string;
    /** What it means anywhere. */
    meaning: string;
    /** What it means for such a card to lie here. */
    here: string;
    /** Empty when the headline is the advice. */
    advice: string;
    question: string;
    picture: string;
    why: string;
  }[];
}

export const tarotApi = {
  spreads: (): Promise<{ spreads: TarotSpreadOffer[] }> => fetchWithAuth('/tarot/spreads?includePro=true'),
  /** Draws and reads a spread. A spread that waits for the Moon answers 409 while it is closed. */
  reading: (spread: string, area?: string): Promise<TarotSpreadReading> =>
    fetchWithAuth('/tarot/reading', { method: 'POST', body: JSON.stringify(area ? { spread, area } : { spread }) }),
};

export const astroMapApi = {
  /** The member's map read from their chart (Pro): the answer the Astro Map reads its lines and places from, as it came. */
  readings: (): Promise<unknown> => fetchWithAuth('/astrology/astrocartography-interpretations'),
};

export const birthCardsApi = {
  /** The birth cards of a civil date of birth, "1992-10-24". */
  reading: (date: string): Promise<BirthCards & { success: boolean }> =>
    fetchWithAuth('/astrology/birth-cards', { method: 'POST', body: JSON.stringify({ date }) }),
};

export type MedicalTone = 'sensitive' | 'supported' | 'emphasised' | 'quiet';

/** One sign's part of the body, read for one chart. */
export interface MedicalZone {
  sign: string;
  symbol: string;
  area: string;
  parts: string;
  tone: MedicalTone;
  toneLabel: string;
  factors: string[];
  governs: string;
  /** What the chart puts here, one sentence each, never empty. */
  chart: string[];
  care: string;
  partner: string;
}

/** A part of the body in the summary, with why it stands out. */
export interface MedicalPart {
  sign: string;
  area: string;
  parts: string;
  /** Why, in one short sentence. */
  why: string;
  /** What to do for it, on the weaker parts only. */
  care?: string;
}

/** Medical astrology for one birth, as the server reads it from the natal chart. */
export interface MedicalReading {
  ascendant: { sign: string; symbol: string };
  title: string;
  lead: string;
  /** The sign whose part of the body to show first. */
  focus: string;
  /** The reading said straight: the weaker parts, the stronger ones, and what helps most. */
  summary: { weaker: MedicalPart[]; stronger: MedicalPart[]; advice: string[] };
  zones: MedicalZone[];
  temperament: {
    name: string;
    secondary: string | null;
    qualities: string;
    /** Hot, cold, moist and dry: how many factors give each. */
    tally: { name: string; count: number }[];
    /** The factors tallied: hot and cold, and moist and dry, each add up to it. */
    testimonies: number;
    /** The simple count: one vote per factor for a finished temperament. */
    scores: { name: string; count: number; qualities: string }[];
    total: number;
    text: string;
    strain: string;
    restore: string;
    factors: { factor: string; qualities: string; temperament: string }[];
  };
  energy: { title: string; text: string; reserves: string };
  planets: { name: string; symbol: string; placement: string; rules: string; text: string; condition: 'strong' | 'weak' | 'neutral' }[];
  sixth: { sign: string; symbol: string; text: string; ruler: string; planets: { name: string; text: string }[] };
  /** The rulers of the body (Ascendant) and of daily health (sixth house), and how they meet. */
  rulers: {
    planets: { role: string; name: string; symbol: string; placement: string; condition: 'strong' | 'weak' | 'neutral'; text: string }[];
    title: string;
    text: string;
  } | null;
  contacts: { title: string; kind: 'pressure' | 'support'; text: string }[];
  /** The sky this hour against the chart. */
  now: {
    moon: { sign: string; symbol: string; area: string; until: string; text: string };
    transits: {
      title: string;
      planet: string;
      symbol: string;
      kind: 'pressure' | 'support';
      phase: 'building' | 'peak' | 'easing';
      phaseLabel: string;
      text: string;
    }[];
    houses: { planet: string; symbol: string; house: number; title: string; text: string }[];
    quiet: string | null;
  };
  /** Chiron, the modern wounded healer; null when the server has no Chiron. */
  chiron: {
    sign: string;
    signSymbol: string;
    symbol: string;
    house: number;
    placement: string;
    area: string;
    intro: string;
    text: string;
    houseText: string;
  } | null;
  sources: string[];
}

export const medicalApi = {
  /** The body read through the birth chart: the server computes the chart and the whole reading. */
  reading: (birth: Date, latitude: number, longitude: number): Promise<MedicalReading & { success: boolean }> =>
    fetchWithAuth('/astrology/medical', {
      method: 'POST',
      body: JSON.stringify({ birthDate: birth.toISOString(), latitude, longitude }),
    }),
};

/** The sentence of a day, read on the server from the birth chart, and what it rests on. */
export interface DayLine {
  date: string;
  line: string;
  /** "The Moon flows to your Venus". */
  why: string;
  /** The part of life it touches: Love, Work, Mind. */
  theme: string;
  /** How the planet stands to the point of the chart; none on a day of the Moon's sign. */
  stand: 'meets' | 'flows' | 'tests' | null;
  /** How long it is felt. */
  pace: 'hours' | 'days' | 'weeks' | 'months' | 'day';
  /** When it is exact. */
  at: string | null;
  planet: string;
  /** The point of the chart, or the sign the Moon is in. */
  point: string;
  aspect: string | null;
  reading: string;
  /** The day's contacts in order, and the waking hours the Moon makes easy or tense: the first day only. */
  moments?: { at: string; why: string; theme: string; stand: 'meets' | 'flows' | 'tests' }[];
  best?: { from: string; until: string; theme: string };
  slow?: { from: string; until: string; theme: string };
  /** Three things to do today and three to leave: the first day only. */
  dos?: DayAdvice[];
  donts?: DayAdvice[];
}

/** Something to do or to leave today, and what it rests on. */
export interface DayAdvice {
  text: string;
  /** For a thing to leave: what to do instead. */
  instead?: string;
  /** "The Moon flows to your Venus", or "The Moon is in Taurus". */
  why: string;
  /** What the planet brings, what the point is and what the angle means. */
  reading: string;
  pace: DayLine['pace'];
  /** The hours it is for, when it is a contact of the Moon. */
  from?: string;
  until?: string;
}

export interface ChartChallenge {
  version: 1;
  date: string;
  skyAt: string;
  question: string;
  targetPlanet: string;
  targetLongitude: number;
  targetAngle: 0 | 120 | 180;
  choices: { id: string; label: string; longitude: number; degrees: number }[];
  answerId: string;
  acceptedIds: string[];
  explanation: string;
}

export function readChartChallenge(birthDate: string, latitude: number, longitude: number, date: string, signal: AbortSignal) {
  return fetchWithAuth<{ success: boolean; challenge: ChartChallenge }>('/astrology/chart-challenge', {
    method: 'POST',
    body: JSON.stringify({ version: 1, birthDate, latitude, longitude, date }),
    signal,
  });
}

export const dayLineApi = {
  /** The lines of `days` days from `date`, a day on the clock that is `offset` minutes ahead of UTC. Open to guests. */
  lines: (birth: Date, latitude: number, longitude: number, date: string, offset: number, days = 1): Promise<{ success: boolean; days: DayLine[] }> =>
    fetchWithAuth('/astrology/day-lines', {
      method: 'POST',
      body: JSON.stringify({ birthDate: birth.toISOString(), latitude, longitude, date, offset, days }),
    }),
};

/** One day of the member's calendar, read on the server from the birth data on the account. */
export interface CalendarDay {
  date: string;
  overallScore: number;
  overallLabel: string;
  financialScore: number;
  financialLabel: string;
  aspects: { transitPlanet: string; aspect: string; natalPoint: string; orb: number; house: number; plain: string; financial: boolean; score: number }[];
  moneyHouseTransits: { planet: string; house: number; plain: string; score: number }[];
  moonPhase: string;
  /** Kabbalah only: the planet that rules the day and what that means. */
  dayRuler?: { planet: string; plain: string };
}

export const calendarApi = {
  /** A month of the member's days, by the Western or the Kabbalah reading. */
  month: (year: number, month: number, system: 'western' | 'kabbalah') =>
    fetchWithAuth<{ success: boolean; days: CalendarDay[] }>(`/astrology/personal-calendar?year=${year}&month=${month}&system=${system}`),
};

/** What a day is chosen for. The ids are the server's. */
export type DayPlan = 'date' | 'talk' | 'ask' | 'trip' | 'start' | 'sign' | 'party' | 'wedding' | 'rest';
export type DayGrade = 'good' | 'fair' | 'avoid';

/** One day of a month read for a plan. A day comes without the lists it has nothing for. */
export interface PickedDay {
  /** `YYYY-MM-DD`, on the member's own clock. */
  date: string;
  /** For everyone the day is chosen with: the day of the one it suits least. */
  grade: DayGrade;
  label: string;
  past: boolean;
  /** Its place among the month's best days left, from 1. */
  rank?: number;
  /** What the day is for the member alone, when it is chosen with friends. */
  you?: DayGrade;
  reasons?: { text: string; tone: 'helps' | 'harms' }[];
  hours?: { from: string; until: string; note: string }[];
  /** The part of the waking day in which the Moon makes no contact. */
  idle?: { from: string; until: string };
  /** What the day is for each friend: one word, and why. The reasons are what
   *  the sky does to their chart that day and to what ties it to the member's. */
  friends?: { id: string; grade: DayGrade; reasons?: { text: string; tone: 'helps' | 'harms' }[] }[];
  /** A planet that reaches the member's chart and a friend's on the same day. */
  together?: { planet: string; tone: 'helps' | 'harms'; friends: string[] }[];
}

export interface PickedMonth {
  success: boolean;
  purpose: DayPlan;
  name: string;
  about: string;
  year: number;
  month: number;
  days: PickedDay[];
  /** The best days left of the month, the best first. */
  best: string[];
  /** Where the planetary hours are counted: "where you are", or "at your birthplace". */
  hoursAt?: string;
  /** What ties the member's chart to each friend's for the plan, whatever the day. */
  company?: { id: string; ties: { text: string; tone: 'helps' | 'harms' }[] }[];
}

export const pickApi = {
  /** A month read for a plan, from the birth details on the account. Needs Pro.
   *  Each friend named has to have agreed with the member to compare charts.
   *  `place` is where the member is, for the hours of the day. */
  month: (plan: DayPlan, year: number, month: number, friends: string[], place: { latitude: number; longitude: number } | null, signal?: AbortSignal) =>
    fetchWithAuth<PickedMonth>('/astrology/pick-a-day', {
      method: 'POST',
      body: JSON.stringify({
        year,
        month,
        purpose: plan,
        // The clock of the middle of the month: a change of summer time inside
        // it moves half its days by an hour, never a day by a day.
        offset: -new Date(year, month - 1, 15, 12).getTimezoneOffset(),
        friends: [...friends].sort(),
        ...(place ?? {}),
      }),
      signal,
    }),
};

export const totemApi = {
  birthTotem: (birthDate: string): Promise<{ success: boolean; totem: BirthTotem }> =>
    fetchWithAuth('/astrology/birth-totem', {
      method: 'POST',
      body: JSON.stringify({ birthDate }),
    }),
};

/** A part of the Medicine Wheel reading: its title, a sentence under it, and its rows. */
export interface WheelRows {
  title: string;
  description: string;
  rows: { label: string; title: string; text: string; note?: string; figure?: string }[];
}

/** One of the wheel's thirty-six stones, placed in a square of 1 with north at the top. */
export interface WheelStone {
  kind: 'creator' | 'centre' | 'keeper' | 'path' | 'moon';
  name: string;
  x: number;
  y: number;
  /** The member's own stones: the birth moon, the clan, the spirit keeper and the path from it. */
  mark?: 'birth' | 'clan' | 'keeper' | 'path';
  /** The member's planets on this moon, by the sign they stand in. */
  planets: string[];
  detail: { title: string; subtitle: string; sections: { head: string; body: string }[] };
}

/** An animal drawn as a constellation in a box of 100: lines through stars, and its bright stars by size. */
export interface WheelFigure {
  lines: [number, number][][];
  circles?: [number, number, number][];
  stars: [number, number, number][];
}

/** The Medicine Wheel read from a birth chart, with the drawings of the animals it names. */
export interface WheelReading {
  animal: { name: string; wheelName: string; figure: string; moon: string; span: string; clan: string; direction: string };
  lead: string;
  identity: WheelRows;
  wheel: { stones: WheelStone[] };
  path: WheelRows;
  relations: WheelRows;
  source: string;
  footnote: string;
  figures: Record<string, WheelFigure>;
}

export const wheelApi = {
  reading: (birthDate: string): Promise<WheelReading & { success: boolean }> =>
    fetchWithAuth('/astrology/medicine-wheel', {
      method: 'POST',
      body: JSON.stringify({ birthDate }),
    }),
};

/** A sign found in the member's chart, as the Oracle shows it: never how it was weighed. */
export interface OracleSign {
  id: string;
  title: string;
  /** What kind of sign it is, where the reading names kinds ("Billionaire aspect", "Wealth yoga"). */
  tag?: string;
  /** How strong it is in this chart, in a word. */
  power: 'Very strong' | 'Strong' | 'Moderate' | 'Light';
  detail: string;
  text: string;
  /** Famous people born with it, by date alone. */
  famous?: string[];
}
/** A wealth reading, Western or Vedic. */
export interface WealthReading {
  score: number;
  label: string;
  lead: string;
  signs: OracleSign[];
}
/** A path of work the chart points to, with the placements behind it. */
export interface CareerPick {
  id: string;
  title: string;
  fit: string;
  roles: string[];
  text: string;
  reasons: string[];
}
/** A career reading, Western or Vedic: the three paths that fit best. */
export interface CareerReading {
  lead: string;
  style: string | null;
  paths: CareerPick[];
  /** Paths close behind the third. */
  close?: string[];
  /** Careers the chart rates highest, the best first. */
  careers?: RatedCareer[];
}
/** A career rated from the member's chart: one to five, with the placement behind it. */
export interface RatedCareer {
  title: string;
  rating: number;
  fit: string;
  field: string;
  why: string;
}
/** A love reading, Western or Vedic: the score, what it means, and for a low one, which wolf. */
export interface LoveReading {
  score: number;
  verdict: { id: 'partner' | 'patient' | 'sigma' | 'lone' | 'open'; title: string; text: string };
  helps: OracleSign[];
  hinders: OracleSign[];
  alone: { content: OracleSign[]; lonely: OracleSign[] };
}
/** A reading by both traditions. The Vedic one needs the rising sign, which every chart made on the server has. */
export interface BothTraditions<T> {
  western: T;
  vedic: T | null;
}
/** The Oracle: wealth, career and love, each by Western and by Vedic astrology. */
export interface OracleReading {
  wealth: BothTraditions<WealthReading>;
  career: BothTraditions<CareerReading>;
  love: BothTraditions<LoveReading>;
  caveat: string;
}

export const oracleApi = {
  /** Wealth, career and love, read on the server from one chart of the birth. Part of Pro. */
  reading: (birth: Date, latitude: number, longitude: number): Promise<OracleReading & { success: boolean }> =>
    fetchWithAuth('/astrology/oracle', {
      method: 'POST',
      body: JSON.stringify({ birthDate: birth.toISOString(), latitude, longitude }),
    }),
};

export const analysisApi = {
  marketWheel: (symbol: string, zodiac: 'western' | 'vedic', signal: AbortSignal) =>
    fetchWithAuth<{ success: boolean; symbol: string; chart: import('./astrology').NatalChart; approximate: boolean }>(
      `/astrology/assets/${encodeURIComponent(symbol)}/wheel?zodiac=${zodiac}`, { signal },
    ),

  customCharts: (signal: AbortSignal) =>
    fetchWithAuth<{ coins: Array<{ symbol: string; birthDate: string; latitude: number; longitude: number }> }>(
      '/bot-internal/custom-assets', { signal },
    ),

  // Calculate weighted financial analysis using server-side proprietary algorithm
  calculateWeightedAnalysis: async (input: AnalysisInput): Promise<AnalysisResponse> => {
    // Built field by field: the server refuses a request that carries a field
    // it does not read.
    const { fibonacciPlanetary: fib, bradleySiderograph: bradley } = input;
    const hints: AnalysisInput = {
      fibonacciPlanetary: fib && { activeFibSignals: fib.activeFibSignals, fibConfluence: fib.fibConfluence },
      bradleySiderograph: bradley && { nearTurningPoint: bradley.nearTurningPoint },
    };
    return fetchWithAuth('/analysis/calculate', {
      method: 'POST',
      body: JSON.stringify(hints),
    });
  },

  // The server sends names, directions and a score in steps of five. The
  // points behind each row, the three sums, the house weight and the asset's
  // birth data stay on the server (kabbalah_card in display/browser.rs), so
  // they are not listed here and a page cannot read them.
  kabbalahScores: async (): Promise<{
    success: boolean;
    modelVersion?: string;
    evidenceStatus?: string;
    calculatedAt?: string;
    calendarConvention?: string;
    globalScore?: number;
    hebrewDate?: string;
    monthMazal?: string;
    shemitahYear?: number;
    dayRuler?: string;
    globalIndicators?: Array<{ indicator: string; impact: string; description: string }>;
    results?: Record<string, {
      score: number; outlook: string; summary: string;
      modelVersion: string; evidenceStatus: string;
      indicators: Array<{ indicator: string; impact: string; description: string }>;
      /** What the asset is and when it was born. */
      asset?: { name: string; kind: string; born: string; market?: string };
    }>;
    error?: string;
  }> => {
    return fetchWithAuth('/analysis/kabbalah-scores', { method: 'POST', body: '{}' });
  },

  // Scores for several assets in one call. The server scores the account's own
  // saved chart and each asset's own chart: a request names the symbols and the
  // zodiac, and carries nothing else.
  calculateNatalTransitScoreBatch: async (input: {
    assets: Array<{ symbol: string }>;
    zodiac?: 'western' | 'vedic';
  }): Promise<{
    success: boolean;
    results: Record<string, {
      success: boolean;
      action?: string;
      confidence?: number;
      direction?: number;
      scoringVersion?: string;
      evidenceStatus?: string;
      forecastHorizon?: string;
      confidenceKind?: string;
      risk?: string;
      yourLuck?: number;
      transitScore?: number;
      synastryScore?: number;
      bullishScore?: number;
      bearishScore?: number;
      volatilityScore?: number;
      netScore?: number;
      natalNetScore?: number;
      outlook?: string;
      indicators?: Array<{
        indicator: string;
        impact: string;
        description: string;
      }>;
      error?: string;
    }>;
  }> => {
    const body = { assets: input.assets.map(({ symbol }) => ({ symbol })), zodiac: input.zodiac };
    return fetchWithAuth('/analysis/natal-transit-scores-batch', {
      method: 'POST',
      body: JSON.stringify(body),
    });
  },

  // Trump market impact analysis. The server computes it from the chart and
  // sky it holds itself, so the request carries no body.
  calculateTrumpMarketImpact: async (): Promise<TrumpMarketImpactResponse> => {
    return fetchWithAuth('/analysis/trump-market-impact', {
      method: 'POST',
    });
  },

  // The member's chart and every listed asset's, read by one engine.
  chartComparison: (): Promise<ChartComparison> => fetchWithAuth('/analysis/chart-comparison'),
  chartComparisonWith: (symbol: string): Promise<ChartMeetingInDepth> => fetchWithAuth(`/analysis/chart-comparison/${encodeURIComponent(symbol)}`),

  // Get future transit predictions for exit timing
  getFutureTransits: async (coin: string, hoursAhead: number = 48): Promise<FutureTransitsResponse> => {
    const params = new URLSearchParams({ coin, hoursAhead: hoursAhead.toString() });
    return fetchWithAuth(`/bot-internal/future-transits?${params.toString()}`, {
      method: 'GET',
    });
  },
};

/** What a moment brings a chart: the three sides as parts of a whole, and how far it leans. */
export interface ChartDay {
  bullish: number;
  bearish: number;
  volatility: number;
  net: number;
  outlook: 'bullish' | 'bearish' | 'neutral' | 'volatile';
}
/** How a planet of today's sky touches a chart. */
export interface ChartTouch {
  angle: string;
  natal: string;
  flows: boolean;
}
/** Whether the same planets touch the member's chart and an asset's, and the same way. */
export interface ChartSync {
  score: number;
  shared: number;
  aligned: number;
  opposed: number;
  pairs: Array<{ planet: string; inSync: boolean; you: ChartTouch; it: ChartTouch }>;
}
/** One asset's chart beside the member's. */
export interface ChartMeeting {
  symbol: string;
  name: string;
  kind: string;
  fit: number;
  today: ChartDay;
  sync: ChartSync;
  /** The houses of its chart the planets of `ChartComparison` are in, in their order. */
  houses: number[];
}
/** How every listed asset's chart meets the member's (server-rust, comparison.rs). */
export interface ChartComparison {
  success: boolean;
  at: string;
  you: ChartDay;
  planets: Array<{ planet: string; sign: string; degree: number; retrograde: boolean; house: number }>;
  assets: ChartMeeting[];
}
export type ChartTone = 'bullish' | 'bearish' | 'neutral' | 'volatile';
export interface ChartTransit {
  planet: string;
  natal: string;
  angle: string;
  orb: number;
  tone: ChartTone;
}
/** One asset's chart and the member's, in depth. */
export interface ChartMeetingInDepth {
  success: boolean;
  at: string;
  symbol: string;
  name: string;
  kind: string;
  /** "First traded 22 Jan 1999, based in Santa Clara". */
  born: string;
  fit: number;
  words: string;
  today: ChartDay;
  harmonious: number;
  onBoth: number;
  aspects: Array<{ yours: string; its: string; angle: string; orb: number; tone: ChartTone; text: string }>;
  houses: Array<{ house: number; yours: string[]; its: string[]; text: string }>;
  passing: Array<{ planet: string; yourHouse: number | null; itsHouse: number | null; text: string }>;
  yourTransits: ChartTransit[];
  itsTransits: ChartTransit[];
  verdict: { tone: ChartTone; text: string };
  fibonacci: {
    signal: string;
    tone: ChartTone;
    text: string;
    confluence: number | null;
    points: Array<{ planet: string; natal: string; point: string; orb: number; moving: 'exact' | 'approaching' | 'separating' }>;
    dates: Array<{ date: string; text: string; high: boolean }>;
  };
  neptune: { risk: 'none' | 'low' | 'moderate' | 'high'; text: string; aspects: string[] };
  pluto: { sign: string; active: boolean; text: string; aspects: string[] };
}

// Future transits response for exit predictions
export interface FutureTransitsResponse {
  success: boolean;
  predictions?: Array<{
    timestamp: string;
    luckScore: number;
    direction: number;
    volatility: number;
    riskLevel: string;
    action: string;
    confidence: number;
  }>;
  signalChanges?: Array<{
    currentSignal: string;
    newSignal: string;
    changeTime: string;
    reason: string;
  }>;
  summary?: {
    currentAction: string;
    nextChangeIn: string | null;
    nextChangeReason: string;
  };
  error?: string;
}

// Trump Market Impact types
export interface TrumpMarketImpactResponse {
  success: boolean;
  bullishFactors?: string[];
  bearishFactors?: string[];
  volatilityFactors?: string[];
  overallSentiment?: number;
  hardWeightedScore?: number;
  softWeightedScore?: number;
  netScore?: number;
  criticalBearishAspects?: Array<{ aspect: string; weight: number; meaning: string }>;
  criticalBullishAspects?: Array<{ aspect: string; weight: number; meaning: string }>;
  sectorPredictions?: {
    stocks: string;
    crypto: string;
    gold: string;
    usd: string;
  };
  error?: string;
}

// ==========================================
// AFFILIATE API
// ==========================================

export interface AffiliateCodeResponse {
  valid: boolean;
  code?: string;
  discountPercent?: number;
  originalPrice?: number;
  discountAmount?: number;
  finalPrice?: number;
  error?: string;
}

export const affiliateApi = {
  // Validate promo code and get discount info (no auth required)
  validateCode: async (code: string): Promise<AffiliateCodeResponse> => {
    const response = await fetch(`${API_BASE}/affiliate/validate-code`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code }),
    });
    return response.json();
  },
};
