import type { MockRequest, MockRoute } from '../fetch';
import { astrologyRoutes } from './astrology';
import type {
  ScoredDay,
  SharedStatus,
  SocialPrefsDoc,
  SocialProfile,
  SynastryConsentState,
  UpcomingInsights,
  WallComment,
} from '../../utils/api';

// TODO(redesign): mock answers for the social service (/api/social/*), used by
// Friends & synastry (src/components/SocialDashboard.tsx). Every route keeps its
// state in memory for the session, so sending a request, answering one, posting
// a note or sharing a status visibly works. Delete with the rest of src/mocks.

/* ─── Dates and a steady pseudo-random ───────────────────────────────────── */

const pad = (n: number) => String(n).padStart(2, '0');
const isoDay = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const dayFromToday = (offset: number) => {
  const d = new Date();
  d.setHours(12, 0, 0, 0);
  d.setDate(d.getDate() + offset);
  return isoDay(d);
};
const hoursAgo = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString();
const dayNumber = (iso: string) => Math.round(Date.parse(`${iso}T12:00:00Z`) / 86_400_000);

/** The same answer for the same text, every time: a day keeps its score. */
function unit(text: string): number {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return ((h >>> 0) % 10_000) / 10_000;
}
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/** A day's overall score for a person: slow tides plus a little daily weather. */
function overallFor(iso: string, who = 'me'): number {
  const t = dayNumber(iso) + (who === 'me' ? 0 : unit(who) * 40);
  const wave = 27 * Math.sin(t / 3.4) + 12 * Math.sin(t / 1.6 + 0.8);
  return Math.round(clamp(wave + (unit(`${who}:${iso}`) - 0.5) * 14, -72, 68));
}
function financialFor(iso: string): number {
  const t = dayNumber(iso);
  return Math.round(clamp(15 * Math.sin(t / 4.1 + 2) + (unit(`fin:${iso}`) - 0.5) * 12, -34, 24));
}

// The calendar engine's own words for a score (see server-rust/tests/fixtures/calendar.json).
const overallLabel = (s: number) =>
  s >= 30 ? 'Excellent day' : s >= 10 ? 'Good day' : s > -10 ? 'Neutral day' : s > -30 ? 'Tense day' : 'Difficult day';
const financialLabel = (s: number) =>
  s >= 16 ? 'Strong for money moves' : s >= 5 ? 'Favorable for money' : s > -5 ? 'Neutral for money' : s > -16 ? 'Careful with money' : 'Avoid big money moves';

/* ─── Today's sky, in the calendar engine's plain words ──────────────────── */

const ROLE: Record<string, string> = {
  Sun: 'Sun (identity and vitality)',
  Moon: 'Moon (moods and instincts)',
  Mercury: 'Mercury (talk, plans and paperwork)',
  Venus: 'Venus (pleasure, attraction and money flow)',
  Mars: 'Mars (drive and temper)',
  Jupiter: 'Jupiter (luck, growth and generosity)',
  Saturn: 'Saturn (pressure, tests and discipline)',
};
const NATAL: Record<string, string> = {
  Sun: 'your sense of self',
  Moon: 'your emotions and sense of safety',
  Mercury: 'your thinking and how you speak',
  Venus: 'your relationships and personal finances',
  Mars: 'your energy and temper',
  Jupiter: 'your optimism and opportunities',
  Saturn: 'your structures and commitments',
};
const ASPECT_WORDS: Record<string, string> = {
  trine: 'flows smoothly with {n}: things click without forcing.',
  sextile: 'gently supports {n}: an open door if you act on it.',
  square: 'clashes with {n}: friction you can feel, so go slow.',
  opposition: 'pulls against {n}: a tug of war that asks for balance.',
  conjunction: 'sits right on {n}: the two energies fuse, strong for better or worse.',
};
const HOUSE_AREA: Record<number, string> = {
  1: 'self and body', 2: 'your own money and possessions', 3: 'talk, siblings and short trips', 4: 'home and family',
  5: 'creativity, fun and speculation', 6: 'work routines and health', 7: 'partners and close bonds',
  8: 'shared money, debt and leverage', 9: 'travel, study and belief', 10: 'career and reputation',
  11: 'friends, groups and income from work', 12: 'rest, retreat and what is hidden',
};
const SYMBOL: Record<string, string> = { Sun: '☉', Moon: '☽', Mercury: '☿', Venus: '♀', Mars: '♂', Jupiter: '♃', Saturn: '♄' };

type Contact = { transitPlanet: string; aspect: string; natalPoint: string; orb: number; house: number; financial: boolean; score: number };

function calendarAspect(c: Contact) {
  const plain = `${ROLE[c.transitPlanet]} ${ASPECT_WORDS[c.aspect].replace('{n}', NATAL[c.natalPoint])}`;
  return {
    ...c,
    symbol: SYMBOL[c.transitPlanet] ?? '',
    lifeArea: HOUSE_AREA[c.house] ?? '',
    plain,
    detail: `Transiting ${c.transitPlanet} ${c.aspect} your natal ${c.natalPoint} (${c.orb.toFixed(1)}° orb), moving through your ${c.house}${c.house === 1 ? 'st' : c.house === 2 ? 'nd' : c.house === 3 ? 'rd' : 'th'} house, the area of ${HOUSE_AREA[c.house] ?? 'daily life'}.`,
  };
}

/** Today: a few contacts that touch love, money and health, so the filters have something to show. */
const TODAY_CONTACTS: Contact[] = [
  { transitPlanet: 'Jupiter', aspect: 'trine', natalPoint: 'Sun', orb: 0.6, house: 9, financial: false, score: 9 },
  { transitPlanet: 'Moon', aspect: 'trine', natalPoint: 'Venus', orb: 1.1, house: 7, financial: false, score: 6 },
  { transitPlanet: 'Venus', aspect: 'sextile', natalPoint: 'Jupiter', orb: 1.8, house: 2, financial: true, score: 7 },
  { transitPlanet: 'Mars', aspect: 'square', natalPoint: 'Mercury', orb: 2.2, house: 3, financial: false, score: -5 },
  { transitPlanet: 'Saturn', aspect: 'conjunction', natalPoint: 'Moon', orb: 2.9, house: 4, financial: false, score: -4 },
  { transitPlanet: 'Sun', aspect: 'sextile', natalPoint: 'Mars', orb: 3.4, house: 1, financial: false, score: 4 },
];
const POOL: Contact[] = [
  ...TODAY_CONTACTS,
  { transitPlanet: 'Venus', aspect: 'square', natalPoint: 'Saturn', orb: 1.4, house: 8, financial: true, score: -6 },
  { transitPlanet: 'Mercury', aspect: 'trine', natalPoint: 'Moon', orb: 0.9, house: 5, financial: false, score: 5 },
  { transitPlanet: 'Mars', aspect: 'opposition', natalPoint: 'Venus', orb: 2.6, house: 6, financial: true, score: -7 },
  { transitPlanet: 'Jupiter', aspect: 'sextile', natalPoint: 'Venus', orb: 1.2, house: 11, financial: true, score: 8 },
  { transitPlanet: 'Saturn', aspect: 'square', natalPoint: 'Mars', orb: 0.7, house: 12, financial: false, score: -8 },
  { transitPlanet: 'Sun', aspect: 'conjunction', natalPoint: 'Jupiter', orb: 1.9, house: 10, financial: true, score: 6 },
];

function contactsFor(iso: string): Contact[] {
  if (iso === dayFromToday(0)) return TODAY_CONTACTS;
  const score = overallFor(iso);
  const sorted = [...POOL].sort((a, b) => unit(`${iso}:${a.transitPlanet}${a.natalPoint}`) - unit(`${iso}:${b.transitPlanet}${b.natalPoint}`));
  // A good day leads with what flows, a hard one with what tests.
  return sorted.sort((a, b) => (score >= 0 ? b.score - a.score : a.score - b.score)).slice(0, 4);
}

const MOON_PHASES = ['NEW_MOON', 'WAXING_CRESCENT', 'FIRST_QUARTER', 'WAXING_GIBBOUS', 'FULL_MOON', 'WANING_GIBBOUS', 'LAST_QUARTER', 'WANING_CRESCENT'];

/** GET /astrology/personal-calendar — one month of scored days, shaped like the calendar engine's answer. */
function personalCalendar(url: URL) {
  const year = Number(url.searchParams.get('year')) || new Date().getFullYear();
  const month = Number(url.searchParams.get('month')) || new Date().getMonth() + 1;
  const count = new Date(year, month, 0).getDate();
  const days = Array.from({ length: count }, (_, i) => {
    const date = `${year}-${pad(month)}-${pad(i + 1)}`;
    const overall = overallFor(date);
    const financial = financialFor(date);
    return {
      date,
      overallScore: overall,
      overallLabel: overallLabel(overall),
      financialScore: financial,
      financialLabel: financialLabel(financial),
      aspects: contactsFor(date).map(calendarAspect),
      moneyHouseTransits: [
        { planet: 'Moon', symbol: '☽', house: 2, plain: 'The Moon is passing through your 2nd house (your own money and possessions): moods and gut feelings lead there.', score: 2 },
      ],
      retrogrades: [],
      moonPhase: MOON_PHASES[Math.floor(((dayNumber(date) % 29.5) / 29.5) * 8) % 8],
    };
  });
  return { success: true, year, month, days, range: { start: '1900-01-01', end: '2100-12-31' } };
}

/* ─── Days ahead (the day-scoring engine) ────────────────────────────────── */

type CalendarDay = {
  date: string;
  overallScore: number;
  overallLabel: string;
  aspects?: Array<{ transitPlanet: string; aspect: string; natalPoint: string; orb: number; score: number; financial?: boolean }>;
};

/**
 * The member's scored days for one month, read through whichever calendar
 * route answers in this build (the astrology group's first, this file's
 * fallback otherwise), so "today" says the same thing everywhere on the page.
 */
async function calendarMonth(year: number, month: number): Promise<CalendarDay[]> {
  const url = new URL(`/api/astrology/personal-calendar?year=${year}&month=${month}&system=western`, 'http://mock.local');
  const route = astrologyRoutes.find((r) => r.path === '/astrology/personal-calendar' && (!r.method || r.method === 'GET'));
  try {
    const answer = (await (route ? route.handler({ url, method: 'GET', path: '/astrology/personal-calendar', body: undefined }) : personalCalendar(url))) as { days?: CalendarDay[] };
    if (answer?.days?.length) return answer.days;
  } catch {
    /* the fallback below */
  }
  return personalCalendar(url).days;
}

async function calendarDays(count: number): Promise<CalendarDay[]> {
  const wanted = Array.from({ length: count }, (_, i) => dayFromToday(i));
  const months = [...new Set(wanted.map((iso) => iso.slice(0, 7)))];
  const byDate = new Map<string, CalendarDay>();
  for (const ym of months) {
    const [y, m] = ym.split('-').map(Number);
    for (const day of await calendarMonth(y, m)) byDate.set(day.date, day);
  }
  return wanted.map((iso) => {
    const known = byDate.get(iso);
    if (known) return known;
    const score = overallFor(iso);
    return { date: iso, overallScore: score, overallLabel: overallLabel(score), aspects: contactsFor(iso).map(calendarAspect) };
  });
}

const AREA_OF: Record<string, Array<'love' | 'money' | 'health'>> = {
  Venus: ['love', 'money'], Moon: ['love'], Jupiter: ['money'], Saturn: ['money'], Mars: ['health'],
};

function scoredDay(day: CalendarDay): ScoredDay {
  const score = day.overallScore;
  // A good day leads with what flows, a hard one with what tests.
  const hits = [...(day.aspects ?? [])]
    .sort((a, b) => (score >= 0 ? b.score - a.score : a.score - b.score))
    .map((a) => ({
      transit: a.transitPlanet,
      natal: a.natalPoint,
      aspect: a.aspect.toLowerCase(),
      orb: a.orb,
      score: a.score,
      areas: [...(AREA_OF[a.natalPoint] ?? []), ...(a.financial && !(AREA_OF[a.natalPoint] ?? []).includes('money') ? (['money'] as const) : [])],
    }));
  const area = (name: 'love' | 'money' | 'health') =>
    Math.round(hits.filter((h) => h.areas.includes(name)).reduce((sum, h) => sum + h.score, 0) * 1.6 + score * 0.25);
  return { date: day.date, score, label: day.overallLabel, love: area('love'), money: area('money'), health: area('health'), hits };
}

async function upcoming(url: URL): Promise<UpcomingInsights> {
  const days = clamp(Number(url.searchParams.get('days')) || 21, 1, 60);
  const all = (await calendarDays(days)).map(scoredDay);
  const by = (key: 'score' | 'love' | 'money' | 'health') => [...all].sort((a, b) => b[key] - a[key]);
  return {
    success: true,
    days,
    today: all[0],
    best: by('score').slice(0, 4),
    worst: [...all].sort((a, b) => a.score - b.score).slice(0, 3),
    byArea: { love: by('love').slice(0, 3), money: by('money').slice(0, 3), health: by('health').slice(0, 3) },
    all,
  };
}

/* ─── People ─────────────────────────────────────────────────────────────── */

// TODO(redesign): the mock token is not a JWT, so the page reads its own user id
// as '' (see myUserId in SocialDashboard). Notes the member wrote carry that id
// here, which is what lets the page offer to remove them.
const ME = '';
let myNick = 'maya.sky';
let myAvatar: string | null = null;
let myStatus: SharedStatus | null = null;

interface Friend {
  userId: string;
  nick: string;
  since?: string;
  synastry: SynastryConsentState;
  avatar?: string | null;
}

const accepted: Friend[] = [
  { userId: 'u-leo', nick: 'leo.rising', since: '2025-06-14', synastry: 'accepted', avatar: null },
  { userId: 'u-noor', nick: 'noor', since: '2025-03-21', synastry: 'pending-in', avatar: null },
  { userId: 'u-yuki', nick: 'yuki.moon', since: '2025-09-02', synastry: 'accepted', avatar: null },
  { userId: 'u-ines', nick: 'ines_m', since: '2026-01-08', synastry: 'none', avatar: null },
  { userId: 'u-theo', nick: 'theo', since: '2026-04-30', synastry: 'pending-out', avatar: null },
];
let incoming = [{ requestId: 'rq-ari', userId: 'u-ari', nick: 'ari.k', avatar: null as string | null }];
let outgoing = [{ requestId: 'rq-jonah', userId: 'u-jonah', nick: 'jonah', avatar: null as string | null }];
let requestSeq = 1;

const unread = { friendRequests: 1, synastryRequests: 1, wallComments: 2 };
const unreadAnswer = () => ({ success: true, unread: { ...unread, total: unread.friendRequests + unread.synastryRequests + unread.wallComments } });

let prefs: SocialPrefsDoc = {
  widgets: [
    { id: 'w-today', type: 'personal-today', shared: true },
    { id: 'w-transits', type: 'transits', shared: false },
    { id: 'w-btc', type: 'asset', symbol: 'BTC', shared: true },
    { id: 'w-kabbalah', type: 'kabbalah-basics', shared: false },
  ],
  profile: {
    headline: 'Learning to read the sky, one transit at a time',
    aboutMe: 'Lisbon by way of Kraków. I keep a dream journal, a film camera and a very untidy bookshelf.',
    whoToMeet: 'People who like long walks, longer conversations and the odd night swim.',
    interests: {
      general: 'Night swims, film photography, slow mornings',
      music: 'Nils Frahm, Alice Coltrane, old bossa nova',
      movies: 'Past Lives, In the Mood for Love',
      books: 'The Left Hand of Darkness, anything by Olga Tokarczuk',
      heroes: 'Vera Rubin, my grandmother',
    },
    frequency: '528 Hz',
  },
  top8: ['u-leo', 'u-yuki', 'u-noor'],
};

/* ─── Walls ──────────────────────────────────────────────────────────────── */

let wallSeq = 100;
let myWall: WallComment[] = [
  { id: 'c-1', authorId: 'u-yuki', authorNick: 'yuki.moon', body: 'Full moon walk on Sunday? The sky says yes, I checked twice.', createdAt: hoursAgo(5) },
  { id: 'c-2', authorId: 'u-leo', authorNick: 'leo.rising', body: 'Your Venus and my Mars explain the karaoke night. No further questions.', createdAt: hoursAgo(28) },
  { id: 'c-3', authorId: 'u-noor', authorNick: 'noor', body: 'Belated happy solar return. Scorpio season suits you.', createdAt: hoursAgo(24 * 25) },
];
const friendWalls: Record<string, WallComment[]> = {
  'u-leo': [
    { id: 'c-11', authorId: ME, authorNick: 'maya.sky', body: 'Mercury goes direct on Friday. Your demo will be fine.', createdAt: hoursAgo(20) },
    { id: 'c-12', authorId: 'u-yuki', authorNick: 'yuki.moon', body: 'Saturday still on? I am bringing the good tea.', createdAt: hoursAgo(46) },
  ],
  'u-yuki': [{ id: 'c-21', authorId: 'u-leo', authorNick: 'leo.rising', body: 'Sent you the field recording from the harbour.', createdAt: hoursAgo(9) }],
  'u-noor': [],
  'u-ines': [{ id: 'c-41', authorId: 'u-noor', authorNick: 'noor', body: 'Welcome in. Your Jupiter return is coming up soon.', createdAt: hoursAgo(24 * 3) }],
  'u-theo': [],
};

/* ─── What each friend shares ────────────────────────────────────────────── */

interface FriendPage {
  widgets: Array<{ id: string; type: string; symbol?: string }>;
  today: { score: number; label: string; highlights: string[] } | null;
  status: SharedStatus | null;
  profile: SocialProfile | null;
  top8: Array<{ userId: string; nick: string; avatar?: string | null }>;
}

function friendPage(userId: string): FriendPage {
  const today = dayFromToday(0);
  switch (userId) {
    case 'u-leo':
      return {
        widgets: [{ id: 'w1', type: 'personal-today' }, { id: 'w2', type: 'asset', symbol: 'ETH' }, { id: 'w3', type: 'asset', symbol: 'GOLD' }],
        today: {
          score: 18,
          label: 'Good day',
          highlights: [
            'The Moon lights up your Venus: easy company tonight.',
            'Mars squares your Mercury: count to ten before you reply.',
          ],
        },
        status: { focus: 'daily', score: 18, label: 'Good day', date: today, system: 'western', updatedAt: hoursAgo(3) },
        profile: {
          headline: 'Sagittarius rising, always mid-plan',
          aboutMe: 'Sound engineer. I collect field recordings, bad puns and bus tickets from cities I loved.',
          whoToMeet: 'Anyone who will come to a synth meetup and stay for noodles after.',
          interests: { music: 'Field recordings, Burial, Delia Derbyshire', movies: 'Paris, Texas', heroes: 'Pauline Oliveros' },
          frequency: '432 Hz',
        },
        top8: [
          { userId: 'mock-user', nick: myNick },
          { userId: 'u-yuki', nick: 'yuki.moon' },
          { userId: 'u-sam', nick: 'sam_k' },
        ],
      };
    case 'u-yuki':
      return {
        widgets: [{ id: 'w1', type: 'personal-today' }],
        today: { score: -14, label: 'Tense day', highlights: ['Saturn sits on your Moon: a quiet, tender day. Keep plans small.'] },
        status: { focus: 'daily', score: -6, label: 'Neutral day', date: dayFromToday(-1), system: 'kabbalah', updatedAt: hoursAgo(30) },
        profile: {
          headline: 'Moon in Cancer, kettle always on',
          aboutMe: 'Ceramicist. Most evenings you will find me at the wheel or on the roof with a star map.',
          interests: { general: 'Clay, tea, roof terraces', books: 'Mary Oliver, Tove Jansson' },
          frequency: '639 Hz',
        },
        top8: [{ userId: 'mock-user', nick: myNick }, { userId: 'u-leo', nick: 'leo.rising' }],
      };
    case 'u-ines':
      return {
        widgets: [{ id: 'w1', type: 'asset', symbol: 'BTC' }],
        today: null,
        status: { focus: 'finances', score: 9, label: 'Favorable for money', date: today, system: 'western', updatedAt: hoursAgo(6) },
        profile: { headline: 'Capricorn sun, spreadsheet heart', whoToMeet: 'Other people who read the footnotes.' },
        top8: [],
      };
    default:
      return { widgets: [], today: null, status: null, profile: null, top8: [] };
  }
}

/* ─── Synastry ───────────────────────────────────────────────────────────── */

const SYNASTRY: Record<string, { score: number; label: string; headline: string; natalAspects: Array<{ aPlanet: string; bPlanet: string; aspect: string; orb: number; score: number; meaning: string }>; sharedTransits: Array<{ transitPlanet: string; hitsA: string; hitsB: string; meaning: string }> }> = {
  'u-leo': {
    score: 31,
    label: 'Warm and easy',
    headline: 'You two find each other easily. Venus and Jupiter do most of the talking, and one Saturn contact keeps it honest.',
    natalAspects: [
      { aPlanet: 'Venus', bPlanet: 'Mars', aspect: 'trine', orb: 0.8, score: 9, meaning: 'Attraction that does not have to try. You enjoy the same things at the same speed, and plans with Leo tend to happen rather than stay plans.' },
      { aPlanet: 'Moon', bPlanet: 'Jupiter', aspect: 'conjunction', orb: 1.6, score: 8, meaning: 'Leo makes you feel bigger than your worries. Their optimism lands right on your moods, which is why a bad day shrinks when they are around.' },
      { aPlanet: 'Sun', bPlanet: 'Moon', aspect: 'sextile', orb: 2.4, score: 6, meaning: 'Your sense of self and their instincts get along. They read you well, and you know how to cheer them without fuss.' },
      { aPlanet: 'Jupiter', bPlanet: 'Sun', aspect: 'trine', orb: 3.1, score: 6, meaning: 'You believe in what they are building and they feel it. A good pairing for travel, study or starting something together.' },
      { aPlanet: 'Mercury', bPlanet: 'Saturn', aspect: 'square', orb: 1.2, score: -7, meaning: 'Talk can feel like an exam. Leo hears your quick ideas as unfinished, and you hear their caution as a no. Say what you mean in writing when it matters.' },
      { aPlanet: 'Mars', bPlanet: 'Venus', aspect: 'opposition', orb: 4.2, score: -3, meaning: 'A small tug of war over pace: you push, they want to savour. It keeps things lively as long as nobody keeps score.' },
    ],
    sharedTransits: [
      { transitPlanet: 'Saturn', hitsA: 'Moon', hitsB: 'Venus', meaning: 'Saturn is pressing on your Moon and their Venus at the same time. A good week for an honest talk, a poor one for grand gestures.' },
      { transitPlanet: 'Jupiter', hitsA: 'Sun', hitsB: 'Mars', meaning: 'Jupiter is lifting your Sun and their Mars together. Say yes to the plan you keep postponing.' },
    ],
  },
  'u-yuki': {
    score: -4,
    label: 'A real mix',
    headline: 'Moon to Moon you understand each other without words, while Mars and Saturn ask you both for patience.',
    natalAspects: [
      { aPlanet: 'Moon', bPlanet: 'Moon', aspect: 'trine', orb: 1.1, score: 8, meaning: 'You feel things in the same key. Silence with Yuki is comfortable, and you rarely need to explain a mood.' },
      { aPlanet: 'Venus', bPlanet: 'Neptune', aspect: 'sextile', orb: 2.7, score: 4, meaning: 'A soft, dreamy thread: art, music and long evenings suit you two best.' },
      { aPlanet: 'Mars', bPlanet: 'Saturn', aspect: 'square', orb: 0.9, score: -9, meaning: 'Your drive meets their brakes. When you rush, Yuki slows down on purpose, which can feel like a block. Agree on timing early.' },
      { aPlanet: 'Saturn', bPlanet: 'Sun', aspect: 'opposition', orb: 2.0, score: -6, meaning: 'You can come across as the strict one. Lighten the tone and the respect between you shows.' },
      { aPlanet: 'Mercury', bPlanet: 'Mercury', aspect: 'conjunction', orb: 3.6, score: 2, meaning: 'You think alike, sometimes too alike: you can finish each other’s sentences and miss the same detail.' },
    ],
    sharedTransits: [],
  },
};

async function bestDays(userId: string, url: URL) {
  const days = clamp(Number(url.searchParams.get('days')) || 21, 1, 60);
  const friend = accepted.find((f) => f.userId === userId);
  const calendar = await calendarDays(days);
  const all = calendar.map(({ date, overallScore: mine }) => {
    // Friends' skies move with yours more often than not: part shared weather, part their own.
    const theirs = Math.round(mine * 0.6 + overallFor(date, userId) * 0.4);
    const both = Math.min(mine, theirs);
    return { date, mine, theirs, both, label: both >= 15 ? 'Good for both of you' : both >= 5 ? 'Easy together' : both > -10 ? 'Mixed' : 'Hard for one of you' };
  });
  const best = [...all].filter((d) => d.both > 0).sort((a, b) => b.both - a.both).slice(0, 3);
  return { success: true, with: friend?.nick ?? '', days, best, all };
}

/* ─── Routes ─────────────────────────────────────────────────────────────── */

const idIn = (path: string) => path.split('/')[3] ?? '';
const bodyOf = <T>(req: MockRequest) => (req.body ?? {}) as Partial<T>;

function synastryState(userId: string, next: SynastryConsentState) {
  const friend = accepted.find((f) => f.userId === userId);
  if (friend) friend.synastry = next;
}

export const socialRoutes: MockRoute[] = [
  // TODO(redesign): the stored widgets, profile and Top 8 (one document, saved whole).
  { method: 'GET', path: '/social/prefs', handler: () => ({ success: true, prefs }) },
  {
    method: 'PUT',
    path: '/social/prefs',
    handler: (req) => {
      const doc = bodyOf<SocialPrefsDoc>(req);
      prefs = { widgets: doc.widgets ?? prefs.widgets, profile: doc.profile ?? {}, top8: doc.top8 ?? [] };
      return { success: true };
    },
  },

  // TODO(redesign): nick, picture and shared status.
  { method: 'GET', path: '/social/nick', handler: () => ({ success: true, nick: myNick, display: myNick }) },
  {
    method: 'PUT',
    path: '/social/nick',
    handler: (req) => {
      myNick = String(bodyOf<{ nick: string }>(req).nick ?? myNick);
      return { success: true };
    },
  },
  { method: 'GET', path: '/social/avatar', handler: () => ({ success: true, avatar: myAvatar }) },
  {
    method: 'PUT',
    path: '/social/avatar',
    handler: (req) => {
      myAvatar = String(bodyOf<{ image: string }>(req).image ?? '') || null;
      return { success: true };
    },
  },
  { method: 'DELETE', path: '/social/avatar', handler: () => ((myAvatar = null), { success: true }) },
  { method: 'GET', path: '/social/status', handler: () => ({ success: true, status: myStatus }) },
  {
    method: 'PUT',
    path: '/social/status',
    handler: (req) => {
      myStatus = { ...(bodyOf<SharedStatus>(req) as SharedStatus), updatedAt: new Date().toISOString() };
      return { success: true };
    },
  },
  { method: 'DELETE', path: '/social/status', handler: () => ((myStatus = null), { success: true }) },

  // TODO(redesign): unread marks and the days-ahead insight.
  { method: 'GET', path: '/social/unread', handler: unreadAnswer },
  {
    method: 'POST',
    path: '/social/seen',
    handler: (req) => {
      const scope = bodyOf<{ scope: string }>(req).scope ?? 'all';
      if (scope === 'friends' || scope === 'all') unread.friendRequests = 0;
      if (scope === 'synastry' || scope === 'all') unread.synastryRequests = 0;
      if (scope === 'wall' || scope === 'all') unread.wallComments = 0;
      return { success: true };
    },
  },
  { method: 'GET', path: '/social/insights/upcoming', handler: ({ url }) => upcoming(url) },

  // TODO(redesign): the member's own wall (friends write on it, the member moderates).
  { method: 'GET', path: '/social/wall', handler: () => ({ success: true, comments: myWall, pictures: {} }) },
  {
    method: 'DELETE',
    path: /^\/social\/wall\/[^/]+$/,
    handler: ({ path }) => {
      const id = path.split('/')[3];
      myWall = myWall.filter((c) => c.id !== id);
      for (const key of Object.keys(friendWalls)) friendWalls[key] = friendWalls[key].filter((c) => c.id !== id);
      return { success: true };
    },
  },

  // TODO(redesign): friends, requests and the friend's page.
  { method: 'GET', path: '/social/friends', handler: () => ({ success: true, friends: { accepted, incoming, outgoing } }) },
  {
    method: 'POST',
    path: '/social/friends/request',
    handler: (req) => {
      const nick = String(bodyOf<{ nick: string }>(req).nick ?? '').trim();
      const asked = incoming.find((r) => r.nick.toLowerCase() === nick.toLowerCase());
      if (asked) {
        incoming = incoming.filter((r) => r !== asked);
        accepted.push({ userId: asked.userId, nick: asked.nick, since: dayFromToday(0), synastry: 'none', avatar: null });
        return { success: true, result: 'accepted' };
      }
      if (accepted.some((f) => f.nick.toLowerCase() === nick.toLowerCase())) return { success: true, result: 'already-friends' };
      if (!outgoing.some((r) => r.nick.toLowerCase() === nick.toLowerCase())) {
        outgoing.push({ requestId: `rq-${requestSeq++}`, userId: `u-${nick.toLowerCase()}`, nick, avatar: null });
      }
      return { success: true, result: 'requested' };
    },
  },
  {
    method: 'POST',
    path: '/social/friends/respond',
    handler: (req) => {
      const { requestId, accept } = bodyOf<{ requestId: string; accept: boolean }>(req);
      const request = incoming.find((r) => r.requestId === requestId);
      if (!request) return { success: false };
      incoming = incoming.filter((r) => r !== request);
      unread.friendRequests = 0;
      if (accept) accepted.push({ userId: request.userId, nick: request.nick, since: dayFromToday(0), synastry: 'none', avatar: null });
      return { success: true };
    },
  },
  {
    method: 'GET',
    path: /^\/social\/friends\/[^/]+\/dashboard$/,
    handler: ({ path }) => {
      const userId = idIn(path);
      const friend = accepted.find((f) => f.userId === userId);
      return { success: !!friend, nick: friend?.nick ?? '', avatar: friend?.avatar ?? null, ...friendPage(userId) };
    },
  },
  {
    method: 'GET',
    path: /^\/social\/friends\/[^/]+\/wall$/,
    handler: ({ path }) => ({ success: true, comments: friendWalls[idIn(path)] ?? [], pictures: {} }),
  },
  {
    method: 'POST',
    path: /^\/social\/friends\/[^/]+\/wall$/,
    handler: (req) => {
      const userId = idIn(req.path);
      const body = String(bodyOf<{ body: string }>(req).body ?? '').slice(0, 500);
      const comment: WallComment = { id: `c-${wallSeq++}`, authorId: ME, authorNick: myNick, body, createdAt: new Date().toISOString() };
      friendWalls[userId] = [comment, ...(friendWalls[userId] ?? [])];
      return { success: true, id: comment.id };
    },
  },
  { method: 'GET', path: /^\/social\/friends\/[^/]+\/best-days$/, handler: ({ path, url }) => bestDays(idIn(path), url) },

  // TODO(redesign): synastry consent (a mutual yes) and the comparison itself.
  {
    method: 'POST',
    path: /^\/social\/friends\/[^/]+\/synastry\/request$/,
    handler: ({ path }) => {
      const friend = accepted.find((f) => f.userId === idIn(path));
      if (!friend) return { success: false, result: 'requested' };
      if (friend.synastry === 'accepted') return { success: true, result: 'already-accepted' };
      if (friend.synastry === 'pending-out') return { success: true, result: 'already-requested' };
      if (friend.synastry === 'pending-in') {
        friend.synastry = 'accepted';
        return { success: true, result: 'accepted' };
      }
      friend.synastry = 'pending-out';
      return { success: true, result: 'requested' };
    },
  },
  {
    method: 'POST',
    path: /^\/social\/friends\/[^/]+\/synastry\/respond$/,
    handler: (req) => {
      const userId = idIn(req.path);
      const friend = accepted.find((f) => f.userId === userId);
      if (friend?.synastry !== 'pending-in') return { success: false };
      synastryState(userId, bodyOf<{ accept: boolean }>(req).accept ? 'accepted' : 'none');
      unread.synastryRequests = 0;
      return { success: true };
    },
  },
  {
    method: 'DELETE',
    path: /^\/social\/friends\/[^/]+\/synastry$/,
    handler: ({ path }) => (synastryState(idIn(path), 'none'), { success: true }),
  },
  {
    method: 'GET',
    path: /^\/social\/friends\/[^/]+\/synastry$/,
    handler: ({ path }) => {
      const userId = idIn(path);
      const friend = accepted.find((f) => f.userId === userId);
      if (friend?.synastry !== 'accepted') return { success: false, with: friend?.nick ?? '', error: 'Synastry opens when you both say yes.' };
      // A pair without a written reading gets a gentle, generic one.
      const reading = SYNASTRY[userId] ?? {
        score: 12,
        label: 'Easy company',
        headline: 'Mostly easy contacts between your charts, with one spot that asks for patience.',
        natalAspects: [
          { aPlanet: 'Sun', bPlanet: 'Venus', aspect: 'sextile', orb: 1.9, score: 6, meaning: 'You are easy to like for each other, and kindness comes without effort.' },
          { aPlanet: 'Saturn', bPlanet: 'Moon', aspect: 'square', orb: 2.3, score: -5, meaning: 'You can feel like the strict one. A little warmth goes a long way here.' },
        ],
        sharedTransits: [],
      };
      return { success: true, with: friend.nick, synastry: reading };
    },
  },

  // TODO(redesign): ending a friendship, or withdrawing one sent request (?request=id).
  {
    method: 'DELETE',
    path: /^\/social\/friends\/[^/]+$/,
    handler: ({ path, url }) => {
      const userId = idIn(path);
      const requestId = url.searchParams.get('request');
      if (requestId) {
        const before = outgoing.length;
        outgoing = outgoing.filter((r) => r.requestId !== requestId);
        return { success: outgoing.length < before };
      }
      const index = accepted.findIndex((f) => f.userId === userId);
      if (index >= 0) accepted.splice(index, 1);
      outgoing = outgoing.filter((r) => r.userId !== userId);
      prefs = { ...prefs, top8: (prefs.top8 ?? []).filter((id) => id !== userId) };
      return { success: index >= 0 };
    },
  },

  // TODO(redesign): fallbacks for routes other groups own. Those groups' tables
  // come first in handlers/index.ts, so their own mock answers whenever it exists.
  { method: 'GET', path: '/astrology/personal-calendar', handler: ({ url }) => personalCalendar(url) },
  { method: 'POST', path: '/analysis/kabbalah-scores', handler: () => kabbalahScores() },
];

/* ─── Kabbalah market scores (fallback for the Kabbalah group) ──────────── */

function kabbalahScores() {
  const today = dayFromToday(0);
  const rows: Record<string, unknown> = {};
  // Only the fields a page really gets: no sums, weights or birth data.
  for (const symbol of ['BTC', 'ETH', 'ZEC', 'GOLD', 'SILVER', 'OIL']) {
    const score = Math.round((unit(`kab:${symbol}:${today}`) - 0.45) * 40);
    const outlook = score > 6 ? 'bullish' : score < -6 ? 'bearish' : 'neutral';
    rows[symbol] = {
      score,
      outlook,
      summary: outlook === 'bullish' ? 'The month’s mazal favours this chart.' : outlook === 'bearish' ? 'Shabbatai presses on this chart this week.' : 'The channels are balanced for now.',
      modelVersion: 'mazalot-2026.09',
      evidenceStatus: 'experimental',
      indicators: [],
    };
  }
  return { success: true, modelVersion: 'mazalot-2026.09', evidenceStatus: 'experimental', calculatedAt: new Date().toISOString(), results: rows };
}
