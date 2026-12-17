import type { CalendarDay, ChineseDay, DayLine, MedicalReading } from '../../utils/api';
import type { StoredBirthData } from '../../utils/birthData';
import type { lunarDay } from '../../utils/wellbeing';
import type { TabType } from '../../redesign/shell/nav';
import type { IconName, MarkKind } from '../../redesign/ui';

/** Every widget Your day can show. */
export type WidgetId = 'line' | 'challenge' | 'dos' | 'today' | 'place' | 'money' | 'transits' | 'kabbalah' | 'body' | 'chinese' | 'ahead' | 'wellbeing' | 'moon';

/** A widget's cells on the board: one square, two side by side, or two by two. */
export type WidgetSize = 'small' | 'wide' | 'large';

export interface WidgetInfo {
  name: string;
  /** One line for the list of widgets to add. */
  about: string;
  size: WidgetSize;
  /** The page with the whole reading, which the widget opens. */
  tab: TabType;
  icon: IconName;
  pro?: boolean;
}

export const WIDGETS: Record<WidgetId, WidgetInfo> = {
  line: { name: 'Daily reading', about: 'One sentence for your day, and the reason for it.', size: 'wide', tab: 'today', icon: 'line' },
  challenge: { name: 'Play your daily chart game', about: 'One question a day about the sky and your own birth chart.', size: 'small', tab: 'today', icon: 'natal' },
  dos: { name: 'Today’s timing', about: 'Three things to do today and three to leave, each with its reason and its hours.', size: 'large', tab: 'today', icon: 'check' },
  today: { name: 'Day outlook', about: 'How the day reads for you, with the Moon.', size: 'large', tab: 'mycalendar', icon: 'sun' },
  place: { name: 'Where you are', about: 'Your astro map where you are now: what the place is good for and what to watch for.', size: 'large', tab: 'astromap', icon: 'pin', pro: true },
  money: { name: 'Money', about: 'Bullish, neutral or bearish for you today.', size: 'small', tab: 'mycalendar', icon: 'wallet' },
  transits: { name: 'Your transits', about: 'How many transits flow and how many test you.', size: 'small', tab: 'personal', icon: 'natal' },
  kabbalah: { name: 'Kabbalah', about: 'The day through the mazalot, and its ruler.', size: 'small', tab: 'kabbalah', icon: 'kabbalah' },
  body: { name: 'Body & Moon', about: 'The part of your body the Moon passes today.', size: 'small', tab: 'medical', icon: 'medical', pro: true },
  chinese: { name: 'Chinese day', about: 'The day’s pillar for you: its god, its animal and the almanac.', size: 'small', tab: 'chinese', icon: 'chinese' },
  ahead: { name: 'The days ahead', about: 'Your next two weeks, day by day.', size: 'wide', tab: 'mycalendar', icon: 'calendar', pro: true },
  wellbeing: { name: 'Wellbeing today', about: 'The Moon’s theme for today and a small act of care.', size: 'wide', tab: 'wellbeing', icon: 'wellbeing', pro: true },
  moon: { name: 'The Moon', about: 'Today’s phase and how much of it is lit.', size: 'small', tab: 'mycalendar', icon: 'moon' },
};

/** The board a member starts with. */
export const DEFAULT_BOARD: WidgetId[] = ['line', 'dos', 'today', 'challenge', 'place', 'money', 'transits', 'kabbalah', 'body', 'chinese', 'ahead', 'wellbeing'];

/** Widgets added after members had saved boards: each joins a saved board once. */
export const ADDED_WIDGETS: WidgetId[] = ['chinese', 'place', 'line', 'challenge', 'dos'];

/** Where an added widget joins a saved board: first, or after this one when the board has it, else at the end. */
export const JOINS_AFTER: Partial<Record<WidgetId, WidgetId | 'first'>> = { place: 'today', line: 'first', challenge: 'today', dos: 'line' };

/** The game's place is under the day: a board that has it above the day is given back with it moved there. */
export function gameUnderDay(board: WidgetId[]): WidgetId[] {
  const game = board.indexOf('challenge');
  const day = board.indexOf('today');
  if (game === -1 || day === -1 || game > day) return board;
  const moved: WidgetId[] = board.filter((id) => id !== 'challenge');
  moved.splice(moved.indexOf('today') + 1, 0, 'challenge');
  return moved;
}

/** Whether stored text names a widget. Own keys only: "constructor" is not one. */
export const isWidget = (id: unknown): id is WidgetId => typeof id === 'string' && Object.hasOwn(WIDGETS, id);

/** The address of each page a widget opens, so a widget is a real link. */
export const TAB_PATH: Partial<Record<TabType, string>> = {
  today: '/today',
  mycalendar: '/calendar',
  personal: '/personal',
  kabbalah: '/kabbalah',
  medical: '/medical',
  chinese: '/chinese',
  astromap: '/astromap',
  wellbeing: '/wellbeing',
  upgrade: '/upgrade',
};

export type Load<T> = T | null | 'failed';

/** What the widgets read: loaded once for the page, shared by every widget. */
export interface DayData {
  today: string;
  /** The member's birth, for the widgets that read their own chart on the page. */
  birth: StoredBirthData;
  /** The day's sentence. */
  line: Load<DayLine>;
  /** Today and the next two weeks, in the Western reading. */
  days: Load<CalendarDay[]>;
  day: CalendarDay | null;
  kabbalah: Load<CalendarDay>;
  body: Load<MedicalReading['now']>;
  chinese: Load<ChineseDay>;
  lunar: ReturnType<typeof lunarDay>;
  subscribed: boolean;
  /** The page's readings are done, so a widget may ask the server for its own. */
  settled: boolean;
  retry: () => void;
}

// The calendar page's own thresholds: a day reads good from +10 and hard from
// -10, money reads good from +5 and hard from -5.
export const dayKind = (score: number): MarkKind => (score >= 10 ? 'flow' : score > -10 ? 'rest' : 'test');
export const moneyRead = (score: number): { word: string; kind: MarkKind } =>
  score >= 5 ? { word: 'Bullish', kind: 'flow' } : score > -5 ? { word: 'Neutral', kind: 'rest' } : { word: 'Bearish', kind: 'test' };
export const leanKind = (score: number): MarkKind => (score > 0 ? 'flow' : score < 0 ? 'test' : 'rest');
// The step of the five the server names, hardest first ("Difficult day" to
// "Excellent day", "Avoid big money moves" to "Strong for money moves").
export const dayStep = (score: number) => (score >= 30 ? 4 : score >= 10 ? 3 : score > -10 ? 2 : score > -30 ? 1 : 0);
export const moneyStep = (score: number) => (score >= 15 ? 4 : score >= 5 ? 3 : score > -5 ? 2 : score > -15 ? 1 : 0);
/** "Waning Gibbous" as the calendar writes it: "Waning gibbous moon". */
export const moonName = (phase: string) => `${phase.charAt(0)}${phase.slice(1).toLowerCase()}${phase.endsWith('Moon') ? '' : ' moon'}`;
/** The day's contacts with the chart, without the model's own correction rows. */
export const contacts = (day: CalendarDay) => day.aspects.filter((a) => a.aspect !== 'cancellation');

/** The two widgets without a destination use their full area to retry. */
export function retryReading(id: WidgetId, line: Load<DayLine>) {
  if (line === 'failed') return id === 'line' || id === 'dos';
  return id === 'dos' && line !== null && (!line.dos || !line.donts);
}
