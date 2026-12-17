import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from 'react';
import { Flip } from 'gsap/Flip';
import { calendarApi, chineseApi, dayLineApi, medicalApi, type CalendarDay, type ChineseDay, type DayLine, type MedicalReading } from '../utils/api';
import { birthInstant, type StoredBirthData } from '../utils/birthData';
import { dailyChallengePath } from './your-day/challenge';
import { useLocalDay } from '../hooks/useLocalDay';
import { dateKey, lunarDay } from '../utils/wellbeing';
import type { TabType } from '../redesign/shell/nav';
import { Button, Icon, Page, Panel, Sheet, cn, gsap, reducedMotion, useGSAP } from '../redesign/ui';
import { DAY_GRID, SPAN, DayHeading } from './your-day/DayLayout';
import { ADDED_WIDGETS, DEFAULT_BOARD, JOINS_AFTER, TAB_PATH, WIDGETS, retryReading, gameUnderDay, isWidget, type DayData, type Load, type WidgetId } from './your-day/catalogue';
import { WidgetFace } from './your-day/faces';
import { openMapHere } from './your-day/here';
import { AdviceSheet } from './your-day/AdviceSheet';
import { LineSheet } from './your-day/LineSheet';
import { DayStart } from './your-day/GuestDay';

gsap.registerPlugin(Flip);

/** How far ahead the days widget looks. */
const AHEAD_DAYS = 14;

/** The member's board is kept on this device, for each account. */
const storageKey = (member: string | null) => `astr-your-day:${member ?? 'me'}`;
/** The widgets added since that this board has already been given. */
const givenKey = (member: string | null) => `astr-your-day-given:${member ?? 'me'}`;

/** Set once a board has had the game moved under the day, or was kept after that. */
const movedKey = (member: string | null) => `astr-your-day-moved:${member ?? 'me'}`;

/** Keeps a board, and notes that it has been given every added widget. */
function keepBoard(member: string | null, board: WidgetId[]) {
  localStorage.setItem(storageKey(member), JSON.stringify(board));
  localStorage.setItem(givenKey(member), JSON.stringify(ADDED_WIDGETS));
  localStorage.setItem(movedKey(member), '1');
}

function savedBoard(member: string | null): WidgetId[] {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(storageKey(member)) ?? 'null');
    if (Array.isArray(stored)) {
      const board = [...new Set(stored.filter(isWidget))];
      // A widget added after this board was kept joins it once, after the
      // widget it belongs beside or at the end, and stays away if the member
      // then takes it off.
      const given: unknown = JSON.parse(localStorage.getItem(givenKey(member)) ?? '[]');
      const fresh = ADDED_WIDGETS.filter((id) => !(Array.isArray(given) && given.includes(id)) && !board.includes(id));
      const joined = [...board];
      for (const id of fresh) {
        const after = JOINS_AFTER[id];
        const at = after && after !== 'first' ? joined.indexOf(after) : -1;
        joined.splice(after === 'first' ? 0 : at === -1 ? joined.length : at + 1, 0, id);
      }
      // A board kept while the game stood above the day has it moved under the day, once.
      const settled = localStorage.getItem(movedKey(member)) !== null;
      const placed = settled ? joined : gameUnderDay(joined);
      if (fresh.length || !settled) keepBoard(member, placed);
      return placed;
    }
  } catch {
    /* private mode or a damaged value: the default board */
  }
  return DEFAULT_BOARD;
}

interface YourDayProps {
  birthData: StoredBirthData | null;
  subscribed: boolean;
  /** Whose board this is: each account keeps its own. */
  member: string | null;
  onNavigate: (tab: TabType) => void;
  onUpgrade: () => void;
  onChallenge: () => void;
  onReflect: (line: DayLine) => void;
  /** Birth details entered on the page by a member who has none yet. */
  onBirth: (data: StoredBirthData) => Promise<void> | void;
}

/**
 * Your day, the home page: the member's day as widgets they choose and
 * arrange, each showing only its takeaway and opening the page with the whole
 * reading. The calendar, Kabbalah and the body are read on the server; the
 * Moon on the page, as the Wellbeing page reads it.
 */
export function YourDay({ birthData, subscribed, member, onNavigate, onUpgrade, onReflect, onBirth, onChallenge }: YourDayProps) {
  const today = useLocalDay();
  const [line, setLine] = useState<Load<DayLine>>(null);
  const [days, setDays] = useState<Load<CalendarDay[]>>(null);
  const [kabbalah, setKabbalah] = useState<Load<CalendarDay>>(null);
  const [body, setBody] = useState<Load<MedicalReading['now']>>(null);
  const [chinese, setChinese] = useState<Load<ChineseDay>>(null);
  const [settled, setSettled] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (!birthData) return;
    let live = true;
    const [year, month, date] = today.split('-').map(Number);
    const last = new Date(year, month - 1, date + AHEAD_DAYS);
    const end = dateKey(last);
    const { date: born, time, timezoneOffset, latitude, longitude } = birthData;
    // One reading at a time: the server computes each one on a shared slot
    // and turns a request away when the slots are busy, so asking for all of
    // them at once would refuse some of the page's own requests.
    (async () => {
      try {
        const answer = await dayLineApi.lines(birthInstant({ date: born, time, timezoneOffset }), latitude, longitude, today, -new Date().getTimezoneOffset());
        if (live) setLine(answer.days[0] ?? 'failed');
      } catch {
        if (live) setLine('failed');
      }
      if (!live) return;
      try {
        let all = (await calendarApi.month(year, month, 'western')).days;
        // Without a plan the calendar answers with today alone.
        if (subscribed && last.getMonth() + 1 !== month) all = all.concat((await calendarApi.month(last.getFullYear(), last.getMonth() + 1, 'western')).days);
        if (live) setDays(all.filter((d) => d.date >= today && d.date <= end));
      } catch {
        if (live) setDays('failed');
      }
      if (!live) return;
      try {
        const answer = await calendarApi.month(year, month, 'kabbalah');
        if (live) setKabbalah(answer.days.find((d) => d.date === today) ?? 'failed');
      } catch {
        if (live) setKabbalah('failed');
      }
      if (!live) return;
      if (subscribed) {
        try {
          const answer = await medicalApi.reading(birthInstant({ date: born, time, timezoneOffset }), latitude, longitude);
          if (live) setBody(answer.now);
        } catch {
          if (live) setBody('failed');
        }
      }
      if (!live) return;
      try {
        const answer = await chineseApi.reading(birthInstant({ date: born, time, timezoneOffset }), latitude, longitude, timezoneOffset, today);
        if (live) setChinese(answer.today);
      } catch {
        if (live) setChinese('failed');
      }
      if (live) setSettled(true);
    })();
    return () => {
      live = false;
    };
  }, [birthData, today, attempt, subscribed]);

  const lunar = useMemo(() => lunarDay(today), [today]);

  if (!birthData) return <DayStart onSubmit={onBirth} />;

  const data: DayData = {
    today,
    birth: birthData,
    line,
    days,
    day: Array.isArray(days) ? (days.find((d) => d.date === today) ?? null) : null,
    kabbalah,
    body,
    chinese,
    lunar,
    subscribed,
    settled,
    retry: () => {
      setSettled(false);
      setLine(null);
      setDays(null);
      setKabbalah(null);
      setBody(null);
      setChinese(null);
      setAttempt((n) => n + 1);
    },
  };
  return <Board onChallenge={onChallenge} data={data} member={member} onNavigate={onNavigate} onUpgrade={onUpgrade} onReflect={onReflect} />;
}

/**
 * The widgets, as a phone's home screen keeps them, only bigger: squares on a
 * grid of two columns on a phone and four on a wide screen. Edit widgets
 * makes them rock; then a widget is dragged (or moved with the arrow keys) to
 * a new place, taken away with its minus, or added from the list. The rest of
 * the board glides to make room.
 */
function Board({ data, member, onNavigate, onUpgrade, onReflect, onChallenge }: { onChallenge: () => void; data: DayData; member: string | null; onNavigate: (tab: TabType) => void; onUpgrade: () => void; onReflect: (line: DayLine) => void }) {
  const [board, setBoard] = useState<WidgetId[]>(() => savedBoard(member));
  const [editing, setEditing] = useState(false);
  const original = useRef<WidgetId[] | null>(null);
  const [adding, setAdding] = useState(false);
  const [reading, setReading] = useState(false);
  const [advising, setAdvising] = useState(false);
  const [held, setHeld] = useState<WidgetId | null>(null);
  const grid = useRef<HTMLDivElement>(null);
  const before = useRef<Flip.FlipState | null>(null);
  const drag = useRef<{ id: WidgetId; over: WidgetId | null; until: number } | null>(null);

  const tiles = () => gsap.utils.toArray<HTMLElement>(grid.current?.querySelectorAll('[data-widget]') ?? []);
  const tile = (id: WidgetId) => grid.current?.querySelector<HTMLElement>(`[data-widget="${id}"]`) ?? null;

  /** A new board: kept on this device, and the widgets glide from where they were. */
  const arrange = (next: WidgetId[]) => {
    if (!reducedMotion() && grid.current) before.current = Flip.getState(tiles());
    setBoard(next);
    try {
      keepBoard(member, next);
    } catch {
      /* kept for this visit only */
    }
  };

  useLayoutEffect(() => {
    const from = before.current;
    before.current = null;
    if (!from || !grid.current) return;
    Flip.from(from, {
      targets: gsap.utils.toArray<HTMLElement>(grid.current.querySelectorAll('[data-widget]')),
      duration: 0.6,
      ease: 'power3.inOut',
      onEnter: (entering) => gsap.fromTo(entering, { scale: 0.7, y: 30 }, { scale: 1, y: 0, duration: 0.6, ease: 'power3.out', clearProps: 'transform' }),
    });
  }, [board]);

  // The board rises into place once, widget by widget.
  useGSAP(
    () => {
      if (reducedMotion() || !grid.current) return;
      gsap.from(tiles(), { y: 40, scale: 0.94, duration: 0.85, ease: 'power3.out', stagger: 0.07, clearProps: 'transform' });
    },
    { scope: grid },
  );

  // Commit immediately. A delayed removal could overwrite Cancel or a second
  // edit made while Flip is moving the remaining widgets into place.
  const remove = (id: WidgetId) => arrange(board.filter((w) => w !== id));

  const add = (id: WidgetId) => {
    setAdding(false);
    arrange([...board, id]);
    requestAnimationFrame(() => tile(id)?.scrollIntoView({ block: 'nearest', behavior: reducedMotion() ? 'auto' : 'smooth' }));
  };

  const moveTo = (id: WidgetId, index: number) => {
    const next = board.filter((w) => w !== id);
    next.splice(index, 0, id);
    arrange(next);
  };

  // Dragging: the held widget takes the place of the one under the pointer.
  // A short pause after each move keeps the gliding widgets from trading
  // places again under a still pointer.
  const hold = (event: PointerEvent<HTMLDivElement>, id: WidgetId) => {
    if (!editing || event.button !== 0 || (event.target as HTMLElement).closest('button')) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { id, over: null, until: 0 };
    setHeld(id);
  };
  const follow = (event: PointerEvent<HTMLDivElement>) => {
    const holding = drag.current;
    if (!holding) return;
    const over = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>('[data-widget]')?.dataset.widget;
    if (!isWidget(over)) return;
    if (over === holding.id) {
      holding.over = null;
      return;
    }
    if (over === holding.over || event.timeStamp < holding.until) return;
    holding.over = over;
    holding.until = event.timeStamp + 380;
    moveTo(holding.id, board.indexOf(over));
  };
  const release = () => {
    drag.current = null;
    setHeld(null);
  };

  const keys = (event: KeyboardEvent<HTMLDivElement>, id: WidgetId) => {
    if (!editing || event.target !== event.currentTarget) return;
    if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      remove(id);
      return;
    }
    const step = event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? -1 : event.key === 'ArrowRight' || event.key === 'ArrowDown' ? 1 : 0;
    const to = board.indexOf(id) + step;
    if (!step || to < 0 || to >= board.length) return;
    event.preventDefault();
    moveTo(id, to);
    requestAnimationFrame(() => tile(id)?.focus());
  };

  const open = (event: MouseEvent<HTMLAnchorElement>, id: WidgetId) => {
    // A modified click opens the page in a new tab, as any link does.
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    if (editing) return;
    const widget = WIDGETS[id];
    // The line has no page of its own: what it rests on opens over this one.
    if (id === 'challenge') return onChallenge();
    if (retryReading(id, data.line)) return data.retry();
    if (id === 'line') return data.line && data.line !== 'failed' ? setReading(true) : undefined;
    if (id === 'dos') return data.line && data.line !== 'failed' && data.line.dos ? setAdvising(true) : undefined;
    if (widget.pro && !data.subscribed) return onUpgrade();
    // The place widget opens the map on where the member is, with its reading.
    if (id === 'place') openMapHere();
    onNavigate(widget.tab);
  };

  const startEditing = () => {
    original.current = board;
    setEditing(true);
  };
  const finishEditing = (cancel = false) => {
    if (cancel && original.current) arrange(original.current);
    release();
    original.current = null;
    setEditing(false);
  };

  const hidden = (Object.keys(WIDGETS) as WidgetId[]).filter((id) => !board.includes(id));

  return (
    <Page className="gap-5 pb-0 md:gap-7">
      <DayHeading today={data.today}>
        {!editing && (
          <Button variant="quiet" icon="sliders" className="px-3 max-sm:text-[14px]" aria-label="Edit widgets" onClick={startEditing}>
            <span className="max-[380px]:hidden">Edit widgets</span>
            <span className="min-[380px]:hidden">Edit</span>
          </Button>
        )}
      </DayHeading>

      {editing && (
        <div className="sticky top-[calc(60px+env(safe-area-inset-top))] z-30 flex flex-wrap items-center justify-between gap-x-4 gap-y-2 border-b border-line bg-paper py-3">
          <p className="text-[15px] leading-snug text-ink-2">Drag to reorder. Tap minus to hide a widget.</p>
          <div className="flex flex-wrap items-center gap-2 max-sm:w-full">
            <Button variant="quiet" icon="plus" className="px-3" onClick={() => setAdding(true)}>Add widget</Button>
            <Button variant="text" className="ml-auto" onClick={() => finishEditing(true)}>Cancel</Button>
            <Button className="px-4" onClick={() => finishEditing()}>Done</Button>
          </div>
        </div>
      )}

      {board.length === 0 && !editing ? (
        <Panel data-settle className="flex flex-col items-start gap-4">
          <h2 className="font-display text-[28px] leading-tight text-ink md:text-[34px]">Your day has no widgets</h2>
          <Button
            icon="plus"
            onClick={() => {
              startEditing();
              setAdding(true);
            }}
          >
            Add widget
          </Button>
        </Panel>
      ) : (
        <div className="@container">
          <div
            ref={grid}
            role="list"
            aria-label="Your widgets"
            className={DAY_GRID}
          >
            {board.map((id, i) => {
              const widget = WIDGETS[id];
              const locked = widget.pro && !data.subscribed;
              const faceId = `your-day-${id}`;
              return (
                <div
                  key={id}
                  role="listitem"
                  data-widget={id}
                  data-flip-id={id}
                  tabIndex={editing ? 0 : undefined}
                  aria-label={editing ? `${widget.name}. Arrow keys move it, Delete takes it away.` : undefined}
                  onPointerDown={(event) => hold(event, id)}
                  onPointerMove={follow}
                  onPointerUp={release}
                  onPointerCancel={release}
                  onKeyDown={(event) => keys(event, id)}
                  className={cn(
                    'relative min-w-0 scroll-mt-56 scroll-mb-28 rounded-[24px] outline-none focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-violet',
                    SPAN[widget.size],
                    editing && 'cursor-grab touch-none select-none',
                    held === id && 'z-10 cursor-grabbing',
                  )}
                >
                  <div
                    className={cn('relative h-full transition-[scale] duration-200', editing && held !== id && 'rd-wiggle', held === id && 'scale-[1.04]')}
                    style={editing ? { animationDelay: `${-((i * 0.11) % 0.3)}s` } : undefined}
                  >
                    <div className="group relative h-full">
                      <a
                        href={id === 'challenge' ? dailyChallengePath : TAB_PATH[locked ? 'upgrade' : widget.tab]}
                        draggable={false}
                        aria-label={locked ? widget.name + ' · Pro' : widget.name}
                        aria-describedby={faceId}
                        tabIndex={editing ? -1 : undefined}
                        onClick={(event) => open(event, id)}
                        className="absolute inset-0 z-0 rounded-[24px] focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-violet"
                      />
                      <div className="pointer-events-none relative z-[1] h-full">
                        <WidgetFace id={id} data={data} faceId={faceId} />
                      </div>
                    </div>
                    {editing && (
                      <button
                        type="button"
                        aria-label={`Take ${widget.name} away`}
                        onClick={() => remove(id)}
                        className="absolute -left-2 -top-2 z-20 flex size-9 items-center justify-center rounded-full border-2 border-paper bg-ink text-vellum transition-colors hover:bg-rose-ink"
                      >
                        <Icon name="minus" size={16} />
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
            {editing && (
              <button
                type="button"
                onClick={() => setAdding(true)}
                className="flex flex-col items-center justify-center gap-2 rounded-[24px] border-2 border-dashed border-violet/35 text-violet-ink transition-colors hover:border-violet hover:bg-violet-wash"
              >
                <Icon name="plus" size={28} />
                <span className="text-[15px] font-semibold">Add widget</span>
              </button>
            )}
          </div>
        </div>
      )}

      {data.line && data.line !== 'failed' && <LineSheet canJournal={data.subscribed} onReflect={onReflect} line={data.line} open={reading} onClose={() => setReading(false)} />}
      {data.line && data.line !== 'failed' && data.line.dos && <AdviceSheet canJournal={data.subscribed} onReflect={onReflect} line={data.line} open={advising} onClose={() => setAdvising(false)} />}

      <Sheet open={adding} onClose={() => setAdding(false)} title="Add a widget" description="Add a reading to your day.">
        <div className="flex flex-col gap-4">
          {hidden.length ? (
            <ul className="m-0 flex list-none flex-col gap-2 p-0">
              {hidden.map((id) => {
                const widget = WIDGETS[id];
                return (
                  <li key={id} className="flex items-center gap-4 rounded-[18px] border border-line bg-vellum p-4">
                    <Icon name={widget.icon} size={24} className="shrink-0 text-violet-ink" />
                    <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <p className="flex flex-wrap items-center gap-2 text-[16px] font-semibold text-ink">
                        {widget.name}
                        {widget.pro && !data.subscribed && <span className="rounded-full bg-violet-wash px-2 py-0.5 text-[13px] font-semibold text-violet-ink">Pro</span>}
                      </p>
                      <p className="text-[15px] leading-snug text-ink-2">{widget.about}</p>
                    </div>
                    <Button variant="quiet" size="sm" icon="plus" onClick={() => add(id)}>
                      Add
                    </Button>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p className="text-[16px] text-ink-2">All widgets are already on your page.</p>
          )}
          <Button
            variant="text"
            icon="refresh"
            onClick={() => {
              setAdding(false);
              arrange(DEFAULT_BOARD);
            }}
            className="self-start"
          >
            Restore the default widgets
          </Button>
        </div>
      </Sheet>
    </Page>
  );
}
