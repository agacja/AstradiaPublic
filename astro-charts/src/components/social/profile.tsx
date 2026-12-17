import {
  Children, Fragment, cloneElement, isValidElement, useEffect, useRef, useState, useSyncExternalStore,
  type FormEvent, type ReactElement, type ReactNode,
} from 'react';
import type { WallComment, WallPage } from '../../utils/api';
import { wallPicture } from '../../utils/wall-post';
import { Button, IconButton, NightPanel, cn } from '../../redesign/ui';
import { Avatar } from './avatar';
import { parseTime, stamp } from './format';

/** The most a note on a wall may say: the social service's own limit. */
const NOTE_MAX = 500;

/**
 * The top of a profile, as the big social pages open one: the person large on
 * the night sky, their headline, the facts of their page, what they can do
 * here, and a row of counts.
 */
export function ProfileCover({ avatar, name, headline, facts, actions, controls, stats }: {
  avatar: ReactNode;
  name: ReactNode;
  headline?: string | null;
  /** Mood, the Sun, Moon and rising, the frequency: short facts in a row. */
  facts?: ReactNode;
  /** The page's main actions, beside the name on a wide screen. */
  actions?: ReactNode;
  /** Quiet changes to the profile itself, under the facts. */
  controls?: ReactNode;
  stats?: { value: ReactNode; label: string }[];
}) {
  return (
    <NightPanel data-settle>
      <div className="flex flex-col gap-6 md:flex-row md:items-center md:gap-9">
        <div className="shrink-0">{avatar}</div>
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          <h1 className="break-words font-display text-[34px] leading-[1.04] text-night-ink md:text-[52px] md:leading-[1.02]">{name}</h1>
          {headline && <p className="max-w-[60ch] text-[17px] leading-relaxed text-night-ink-2 md:text-[19px]">{headline}</p>}
          {facts && <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-[15px] text-night-ink-2">{facts}</div>}
          {controls && <div className="mt-1 flex flex-wrap items-center gap-x-5 gap-y-2">{controls}</div>}
        </div>
        {actions && <div className="flex flex-wrap items-center gap-2 md:self-start">{actions}</div>}
      </div>
      {stats && stats.length > 0 && (
        <dl
          className="mt-8 grid gap-px overflow-hidden rounded-[20px] bg-night-line/70"
          style={{ gridTemplateColumns: `repeat(${stats.length}, minmax(0, 1fr))` }}
        >
          {stats.map((stat) => (
            <div key={stat.label} className="flex min-w-0 flex-col gap-1.5 bg-night-2 px-4 py-4 md:px-6">
              <dt className="order-2 text-[14px] leading-snug text-night-muted">{stat.label}</dt>
              <dd className="order-1 m-0 font-display text-[28px] leading-none text-night-ink md:text-[34px]">{stat.value}</dd>
            </div>
          ))}
        </dl>
      )}
    </NightPanel>
  );
}

/** Someone a profile shows: in a Top 8, or as the writer of a note. */
export interface Person {
  userId: string;
  nick: string;
  avatar?: string | null;
  linked?: boolean;
}

/**
 * The Top 8: eight places in order, each a picture and a name, the way the
 * first social pages showed a person's favourite people, small enough to sit
 * beside the wall. On your own page the empty places are there to fill.
 */
export function Top8Grid({ people, onOpen, onChoose }: { people: Person[]; onOpen?: (person: Person) => void; onChoose?: () => void }) {
  const empty = onChoose ? Math.max(0, 8 - people.length) : 0;
  return (
    <ol className="m-0 grid list-none grid-cols-4 gap-2 p-0">
      {people.map((person, i) => {
        const body = (
          <>
            <span className="absolute left-1.5 top-1 text-[11px] font-semibold tabular-nums text-ink-muted">{i + 1}</span>
            <Avatar src={person.avatar} email={person.nick} size={44} linked={person.linked} />
            <span className="w-full truncate text-center text-[13px] font-semibold text-ink">{person.nick}</span>
          </>
        );
        const tile = 'relative flex aspect-square w-full flex-col items-center justify-center gap-1.5 rounded-[14px] border border-line bg-vellum px-1 pt-2';
        return (
          <li key={person.userId} className="min-w-0">
            {onOpen ? (
              <button type="button" onClick={() => onOpen(person)} title={person.nick} className={cn(tile, 'transition-colors duration-200 hover:border-violet/40 hover:bg-violet-wash')}>
                {body}
              </button>
            ) : (
              <div title={person.nick} className={tile}>
                {body}
              </div>
            )}
          </li>
        );
      })}
      {Array.from({ length: empty }, (_, i) => (
        <li key={`empty-${i}`} className="min-w-0">
          <button
            type="button"
            onClick={onChoose}
            aria-label={`Choose your number ${people.length + i + 1}`}
            className="flex aspect-square w-full items-center justify-center rounded-[14px] border-[1.5px] border-dashed border-line-strong font-display text-[18px] text-ink-muted transition-colors duration-200 hover:border-violet hover:bg-violet-wash hover:text-violet-ink"
          >
            {people.length + i + 1}
          </button>
        </li>
      ))}
    </ol>
  );
}

/**
 * A wall as a feed: each note from its writer's picture, as a speech bubble,
 * newest first as the service sends them, with the date and hour it was
 * written. The writer's picture and nick open their profile. The wall is as
 * tall as its notes and scrolls once they outgrow most of the screen; a new
 * note at the top brings it back to the top.
 */
export function WallFeed({ page, canRemove, onRemove, onOpenAuthor }: {
  page: WallPage;
  canRemove: (note: WallComment) => boolean;
  onRemove: (note: WallComment) => void;
  onOpenAuthor?: (author: Person) => void;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const newest = page.comments[0]?.id;
  useEffect(() => {
    scroller.current?.scrollTo({ top: 0 });
  }, [newest]);
  return (
    <div ref={scroller} tabIndex={0} aria-label="Notes on the wall" className="-mr-2 max-h-[min(36rem,65vh)] overflow-y-auto rounded-[22px] pr-2">
    <ol className="m-0 flex list-none flex-col gap-4 p-0">
      {page.comments.map((note) => {
        const picture = wallPicture(page, note);
        const author: Person = { userId: note.authorId, nick: note.authorNick, avatar: picture };
        return (
        <li key={note.id} className="flex gap-3 md:gap-4">
          {onOpenAuthor ? (
            <button type="button" onClick={() => onOpenAuthor(author)} aria-label={`Open ${note.authorNick}’s profile`} className="mt-1 shrink-0 self-start rounded-full">
              <Avatar src={picture} email={note.authorNick} size={44} />
            </button>
          ) : (
            <Avatar src={picture} email={note.authorNick} size={44} className="mt-1" />
          )}
          <div className="min-w-0 flex-1 rounded-[22px] rounded-tl-[6px] border border-line bg-vellum px-4 py-3 md:px-5 md:py-4">
            <div className="flex min-h-8 items-center gap-2.5">
              {onOpenAuthor ? (
                <button type="button" onClick={() => onOpenAuthor(author)} className="min-w-0 truncate text-left text-[16px] font-semibold text-ink transition-colors hover:text-violet-ink">
                  {note.authorNick}
                </button>
              ) : (
                <p className="min-w-0 truncate text-[16px] font-semibold text-ink">{note.authorNick}</p>
              )}
              <time dateTime={parseTime(note.createdAt)?.toISOString()} className="shrink-0 text-[14px] text-ink-muted">{stamp(note.createdAt)}</time>
              {canRemove(note) && (
                <IconButton icon="close" size="sm" label="Remove this note" onClick={() => onRemove(note)} className="-my-1 -mr-2 ml-auto" />
              )}
            </div>
            <p className="mt-1 whitespace-pre-wrap break-words text-[17px] leading-relaxed text-ink-soft">{note.body}</p>
          </div>
        </li>
        );
      })}
    </ol>
    </div>
  );
}

/** Writing on a friend's wall, in place at the top of their feed. */
export function WallComposer({ nick, myAvatar, myNick, value, onChange, onPost, error }: {
  nick: string;
  myAvatar?: string | null;
  myNick: string;
  value: string;
  onChange: (value: string) => void;
  onPost: () => Promise<void>;
  error: string | null;
}) {
  const [posting, setPosting] = useState(false);
  const post = async (event?: FormEvent) => {
    event?.preventDefault();
    if (!value.trim() || posting) return;
    setPosting(true);
    await onPost();
    setPosting(false);
  };
  const left = NOTE_MAX - value.length;
  return (
    <form onSubmit={post} className="flex gap-3 md:gap-4">
      <Avatar src={myAvatar} email={myNick} size={44} className="mt-1" />
      <div className="min-w-0 flex-1 rounded-[22px] rounded-tl-[6px] border border-line bg-vellum p-3 transition-colors focus-within:border-violet md:p-4">
        <label htmlFor="wall-note" className="sr-only">
          A note for {nick}
        </label>
        <textarea
          id="wall-note"
          value={value}
          maxLength={NOTE_MAX}
          rows={3}
          placeholder={`Write something on ${nick}’s wall`}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) post();
          }}
          className="block w-full resize-none bg-transparent px-1 text-[17px] leading-relaxed text-ink outline-none placeholder:text-ink-muted"
        />
        <div className="mt-2 flex flex-wrap items-center justify-between gap-3 pl-1">
          <p role={error ? 'alert' : undefined} className={cn('text-[14px] leading-snug', error ? 'text-rose-ink' : 'text-ink-muted')}>
            {error ?? (left < 80 ? `${left} characters left` : 'Up to 500 characters.')}
          </p>
          <Button type="submit" size="sm" icon="send" disabled={!value.trim() || posting}>
            {posting ? 'Posting' : 'Post note'}
          </Button>
        </div>
      </div>
    </form>
  );
}

/** The gaps of the two columns in px: between cards (gap-5) and between the
 * blocks of the right column (gap-12). */
const CARD_GAP = 20;
const BLOCK_GAP = 48;
/** A card changes column only when that brings the two bottoms at least this much closer. */
const SLACK = 24;
const WIDE = '(min-width: 1024px)';

const watchWide = (onChange: () => void) => {
  const media = window.matchMedia(WIDE);
  media.addEventListener('change', onChange);
  return () => media.removeEventListener('change', onChange);
};
const isWide = () => window.matchMedia(WIDE).matches;

/** Each card as its own element: fragments are opened so every card can change column on its own. */
function cardsOf(children: ReactNode, prefix = ''): ReactElement[] {
  return Children.toArray(children).flatMap((child) => {
    if (!isValidElement(child)) return [];
    const key = `${prefix}${child.key ?? ''}`;
    return child.type === Fragment
      ? cardsOf((child.props as { children?: ReactNode }).children, `${key}/`)
      : [cloneElement(child, { key })];
  });
}

/**
 * How many of the last cards should sit under the right column for the two
 * columns to end closest, read from the page as it is laid out now. The
 * current count stays unless another is better by more than SLACK, so a card
 * never swings back and forth.
 */
function levelled(left: HTMLElement, right: HTMLElement): number {
  const moved = right.querySelector<HTMLElement>(':scope > [data-moved]');
  const heights = [...left.children, ...(moved?.children ?? [])].map((card) => (card as HTMLElement).offsetHeight);
  const base = right.offsetHeight - (moved ? moved.offsetHeight + BLOCK_GAP : 0);
  const stack = (cards: number[]) => (cards.length ? cards.reduce((sum, h) => sum + h, 0) + CARD_GAP * (cards.length - 1) : 0);
  const apart = (k: number) =>
    Math.abs(stack(heights.slice(0, heights.length - k)) - (base + (k ? BLOCK_GAP + stack(heights.slice(heights.length - k)) : 0)));
  let best = moved?.childElementCount ?? 0;
  for (let k = 0; k < heights.length; k++) if (apart(k) < apart(best) - SLACK) best = k;
  return best;
}

/**
 * The profile cards beside the wall, ending level with it on a wide screen:
 * when the cards run longer than the wall and what follows it, the last ones
 * move under the right column, and they come back when the right side grows,
 * so neither column ends in a long empty stretch. On a phone it is one
 * column: the wall, the cards, then the rest.
 */
export function LevelColumns({ label, wall, rest, children }: {
  /** Names the cards' column for screen readers. */
  label: string;
  wall: ReactNode;
  /** What sits under the wall: friends on your page, their day on a friend's. */
  rest: ReactNode;
  /** The profile cards, top to bottom. */
  children: ReactNode;
}) {
  const wide = useSyncExternalStore(watchWide, isWide, () => true);
  const [want, setWant] = useState(0);
  const leftRef = useRef<HTMLElement>(null);
  const rightRef = useRef<HTMLDivElement>(null);
  const cards = cardsOf(children);
  const moved = Math.min(want, Math.max(cards.length - 1, 0));

  useEffect(() => {
    const left = leftRef.current;
    const right = rightRef.current;
    if (!wide || !left || !right) return;
    const observer = new ResizeObserver(() => setWant(levelled(left, right)));
    observer.observe(left);
    observer.observe(right);
    return () => observer.disconnect();
  }, [wide]);

  if (!wide) {
    return (
      <div className="flex flex-col gap-12">
        {wall}
        <aside data-settle aria-label={label} className="flex min-w-0 flex-col gap-5">{cards}</aside>
        {rest}
      </div>
    );
  }
  return (
    <div className="grid grid-cols-[minmax(0,340px)_minmax(0,1fr)] items-start gap-10">
      <aside ref={leftRef} data-settle aria-label={label} className="flex min-w-0 flex-col gap-5">
        {cards.slice(0, cards.length - moved)}
      </aside>
      <div ref={rightRef} className="flex min-w-0 flex-col gap-12">
        {wall}
        {rest}
        {moved > 0 && (
          <div data-moved className="flex flex-col gap-5">
            {cards.slice(cards.length - moved)}
          </div>
        )}
      </div>
    </div>
  );
}
