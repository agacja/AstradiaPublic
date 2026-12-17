// ═══════════════════════════════════════════════════════════════════════════
// TAROT. Choose a spread, shuffle and draw. The three cards (past,
// present, future) are about one of the twelve areas of life the astrological
// houses stand for, and are drawn and read here (../utils/tarot). The other
// spreads, from the Celtic Cross to the Moon's own, are drawn and read by the
// server, which knows when the Moon is full and new.
//
// The draw is the screen's signature: a night table with a deck of Astradia's
// own card backs (a Sirius star inside the twelve houses, the chosen house lit
// gold), a riffle, a deal to the spread's places and a flip. The faces are the
// 1909 Rider-Waite-Smith scans printed in the palette's violet ink. The deal is
// drawn back from the final layout, and a timer lands it there if frames stop
// (a hidden tab), so the cards always end face up; reduced motion skips it all.
// ═══════════════════════════════════════════════════════════════════════════
import { useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import {
  LIFE_AREAS,
  drawSpread,
  interpretCard,
  ordinal,
  readSpread,
  type Affinity,
  type DrawnCard,
  type LifeArea,
  type LifeAreaId,
} from '../utils/tarot';
import { ApiError, tarotApi, type TarotSpreadReading } from '../utils/api';
import { PlanetGlyph, SignGlyph } from './ui/Glyph';
import { Button, Card, cn, Label, NightPanel, Page, PageHeader, Panel, ReadMore, reducedMotion, Section, StateLabel, type MarkKind } from '../redesign/ui';
import { DuotoneDefs, TarotDeck, TarotSpread } from './tarot/cards';
import { POSITIONS } from './tarot/positions';
import { SpreadChooser } from './tarot/SpreadChooser';
import { Passage, SpreadReadingSection } from './tarot/SpreadReading';
import { SpreadList, SpreadTable } from './tarot/SpreadTable';
import { cardCount, THREE, useSpreads } from './tarot/spreads';

/** How long the deck riffles before the deal. */
const SHUFFLE_MS = 1250;

/** The twelve areas in a word each, for the house grid; the full title shows once chosen. */
const SHORT: Readonly<Record<LifeAreaId, string>> = {
  self: 'Self',
  money: 'Money',
  communication: 'Learning',
  home: 'Home',
  romance: 'Romance',
  health: 'Health',
  partnership: 'Partners',
  transformation: 'Change',
  travel: 'Travel',
  career: 'Career',
  friends: 'Friends',
  inner: 'Inner life',
};

/** How a card sits in the house, in a word and a mark: gold supports, rose tests. */
const AFFINITY: Readonly<Record<Affinity, { kind: MarkKind; text: string }>> = {
  home: { kind: 'flow', text: 'At home in this house' },
  same: { kind: 'flow', text: 'Speaks directly to this' },
  friendly: { kind: 'flow', text: 'A helpful influence' },
  contrary: { kind: 'test', text: 'Brings friction' },
  neutral: { kind: 'rest', text: 'Neutral here' },
};

const isLifeAreaId = (id: string): id is LifeAreaId => LIFE_AREAS.some((area) => area.id === id);
const firstSentence = (text: string) => text.match(/^.+?[.!?](?=\s|$)/)?.[0] ?? text;

/* ═══ The page ════════════════════════════════════════════════════════════ */

/**
 * The twelve houses as a radio grid. Arrow keys move the choice, as in any radio
 * group. With `anything`, a spread can also be asked about nothing in particular.
 */
function HouseGrid({ value, onChange, anything, disabled }: { value: LifeAreaId | ''; onChange: (id: LifeAreaId | '') => void; anything?: boolean; disabled?: boolean }) {
  const wrap = useRef<HTMLDivElement>(null);
  const index = LIFE_AREAS.findIndex((area) => area.id === value);
  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = LIFE_AREAS[(Math.max(index, 0) + step + LIFE_AREAS.length) % LIFE_AREAS.length];
    onChange(next.id);
    requestAnimationFrame(() => wrap.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  };
  return (
    <div ref={wrap} role="radiogroup" aria-label="Area of life" onKeyDown={move} className="grid grid-cols-3 gap-2 sm:grid-cols-4 lg:grid-cols-3 xl:grid-cols-4">
      {anything && (
        <button
          type="button"
          role="radio"
          aria-checked={value === ''}
          tabIndex={index < 0 ? 0 : -1}
          disabled={disabled}
          onClick={() => onChange('')}
          className={cn(
            'col-span-full flex min-h-[48px] items-center rounded-[14px] border px-3 py-2 text-left text-[15px] font-semibold transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-60',
            value === '' ? 'border-gold-bright bg-night-3 text-night-ink' : 'border-night-line bg-night-2 text-night-ink-2 hover:border-[#5c5197]',
          )}
        >
          Anything, my life as a whole
        </button>
      )}
      {LIFE_AREAS.map((area, i) => {
        const on = area.id === value;
        return (
          <button
            key={area.id}
            type="button"
            role="radio"
            aria-checked={on}
            aria-label={`${ordinal(area.house)} house: ${area.title}`}
            tabIndex={on || (index < 0 && i === 0 && !anything) ? 0 : -1}
            disabled={disabled}
            onClick={() => onChange(area.id)}
            className={cn(
              'flex min-h-[60px] min-w-0 flex-col items-start justify-center gap-1 rounded-[14px] border px-3 py-2 text-left transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-60',
              on ? 'border-gold-bright bg-night-3' : 'border-night-line bg-night-2 hover:border-[#5c5197]',
            )}
          >
            <span className={cn('font-display text-[15px] leading-none tabular-nums', on ? 'text-gold-bright' : 'text-night-muted')}>{ordinal(area.house)}</span>
            <span className={cn('w-full truncate text-[15px] font-semibold leading-tight', on ? 'text-night-ink' : 'text-night-ink-2')}>{SHORT[area.id]}</span>
          </button>
        );
      })}
    </div>
  );
}

/** The house in full: its Latin name, what it covers, its sign, ruler and element. */
function AreaMeta({ area, className }: { area: LifeArea; className?: string }) {
  return (
    <div className={cn('flex flex-col gap-1.5', className)}>
      <p className="max-w-[56ch] text-[15.5px] leading-relaxed text-night-ink-2">
        <span className="font-semibold text-night-ink">{area.latin}</span> ({area.latinMeaning}): {area.covers}.
      </p>
      <p className="flex flex-wrap items-center gap-x-1.5 gap-y-1 text-[14.5px] text-night-muted">
        <SignGlyph sign={area.sign} size={16} title={area.sign} />
        <span>{area.sign}, ruled by</span>
        <PlanetGlyph name={area.ruler} size={16} title={area.ruler} />
        <span>{area.ruler}; element {area.element}</span>
      </p>
    </div>
  );
}

export function TarotSection({ subscribed, onUpgrade }: { subscribed: boolean; onUpgrade: () => void }) {
  const spreads = useSpreads();
  const [spreadId, setSpreadId] = useState(THREE.id);
  const [areaId, setAreaId] = useState<LifeAreaId | ''>('');
  const [cards, setCards] = useState<DrawnCard[]>([]);
  const [reading, setReading] = useState<TarotSpreadReading | null>(null);
  const [failed, setFailed] = useState('');
  const [shuffling, setShuffling] = useState(false);
  const [membershipRequired, setMembershipRequired] = useState(false);
  const [from, setFrom] = useState<DOMRect | null>(null);
  const deck = useRef<HTMLDivElement>(null);
  // Emptied in place, never replaced, so the unmount cleanup sees what is pending.
  const timers = useRef<number[]>([]);
  /** Which draw is on its way: an answer to an earlier one is dropped. */
  const asked = useRef(0);
  const chosen = spreads.find((candidate) => candidate.id === spreadId) ?? THREE;
  const three = chosen.id === THREE.id;
  const preview = membershipRequired || (!subscribed && chosen.requiresPro === true);
  const area = chosen.area ? (LIFE_AREAS.find((candidate) => candidate.id === areaId) ?? null) : null;
  // The three cards are about an area; the other spreads may be.
  const ready = !preview && (!three || area !== null);

  // Timers still pending when the tab closes must not touch it.
  useEffect(() => {
    const pending = timers.current;
    const draws = asked;
    return () => {
      for (const id of pending) window.clearTimeout(id);
      draws.current += 1;
    };
  }, []);

  const later = (ms: number) => new Promise<void>((done) => timers.current.push(window.setTimeout(done, ms)));

  const clearReading = () => {
    for (const id of timers.current) window.clearTimeout(id);
    timers.current.length = 0;
    asked.current += 1;
    setCards([]);
    setReading(null);
    setFailed('');
    setMembershipRequired(false);
    setShuffling(false);
  };

  const draw = async () => {
    if (!ready || shuffling) return;
    clearReading();
    const mine = asked.current;
    setShuffling(true);
    const riffle = later(reducedMotion() ? 0 : SHUFFLE_MS);
    if (three) {
      await riffle;
      if (mine !== asked.current) return;
      setFrom(deck.current?.getBoundingClientRect() ?? null);
      setCards(drawSpread());
    } else {
      try {
        const [answer] = await Promise.all([tarotApi.reading(chosen.id, area?.id), riffle]);
        if (mine !== asked.current) return;
        setFrom(deck.current?.getBoundingClientRect() ?? null);
        setReading(answer);
      } catch (error) {
        if (mine !== asked.current) return;
        if (error instanceof ApiError && (error.code === 'SUBSCRIPTION_REQUIRED' || (error.status === 401 && chosen.requiresPro))) {
          setMembershipRequired(true);
        } else {
          setFailed(
            error instanceof ApiError && error.code === 'MOON_NOT_THERE'
              ? 'This spread opens with the Moon, and the Moon is not there yet.'
              : 'The cards could not be drawn just now. Please try again in a moment.',
          );
        }
      }
    }
    setShuffling(false);
  };

  // A reading answers one question: a new area or a new spread starts a new draw.
  const chooseArea = (id: string) => {
    clearReading();
    setAreaId(isLifeAreaId(id) ? id : '');
  };
  const chooseSpread = (id: string) => {
    clearReading();
    setSpreadId(id);
  };

  const readings = useMemo(() => (area ? cards.map((drawn) => ({ drawn, ...interpretCard(drawn, area) })) : []), [area, cards]);
  const spread = useMemo(() => (area ? readSpread(cards, area) : null), [area, cards]);
  const drawn = reading !== null || (cards.length > 0 && area !== null);

  return (
    <Page>
      <PageHeader
        title="Tarot"
        lead={subscribed
          ? 'Your plan includes every spread. Draw as often as you like.'
          : 'Four spreads are free. Pro opens all twelve. No credits or fees per reading.'}
      />

      <NightPanel className="lg:p-12">
        <DuotoneDefs />
        {!drawn ? (
          <div className="grid items-start gap-8 lg:grid-cols-[minmax(0,0.8fr)_minmax(0,1.2fr)] lg:gap-14">
            <div className="flex justify-center pt-1 lg:sticky lg:top-6 lg:py-6">
              <TarotDeck ref={deck} shuffling={shuffling} house={area?.house ?? null} />
            </div>
            <div className="flex min-w-0 flex-col gap-6">
              <div className="flex flex-col gap-3">
                <h2 className="font-display text-[30px] leading-[1.08] text-night-ink [text-wrap:balance] md:text-[40px]">Choose your spread</h2>
                <SpreadChooser spreads={spreads} subscribed={subscribed} chosen={chosen} onChoose={chooseSpread} disabled={shuffling} />
              </div>
              {preview ? (
                <div className="flex flex-col gap-3" aria-live="polite">
                  <p className="max-w-[44ch] text-[16px] leading-relaxed text-night-ink-2">
                    {membershipRequired
                      ? 'Check your membership to open this spread, or try a free reading.'
                      : 'Pro includes all eight advanced spreads. Save the surprises for the cards.'}
                  </p>
                  <div className="flex flex-wrap items-center gap-x-5 gap-y-1">
                    <Button variant="night" size="lg" onClick={onUpgrade}>{membershipRequired ? 'Check membership' : 'Explore Pro'}</Button>
                    <Button variant="textNight" onClick={() => chooseSpread(THREE.id)}>Try three cards free</Button>
                  </div>
                </div>
              ) : chosen.area ? (
                <>
                  <h3 className="font-display text-[24px] leading-[1.1] text-night-ink [text-wrap:balance] md:text-[28px]">What would you like to ask about?</h3>
                  <HouseGrid value={areaId} onChange={chooseArea} anything={!three} disabled={shuffling} />
                </>
              ) : (
                <p className="max-w-[56ch] text-[16px] leading-relaxed text-night-ink-2">{chosen.when}</p>
              )}
              {!preview && area && (
                <div className="flex flex-col gap-2 rounded-[18px] border border-night-line bg-night-2/60 p-4 md:p-5">
                  <p className="font-display text-[22px] leading-tight text-night-ink">
                    {area.title} <span className="text-[17px] text-night-muted">· {ordinal(area.house)} house</span>
                  </p>
                  <AreaMeta area={area} />
                </div>
              )}
              {failed && (
                <p role="alert" className="text-[16px] font-semibold text-rose-bright">
                  {failed}
                </p>
              )}
              {!preview && (
                <Button
                  variant="night"
                  size="lg"
                  onClick={() => void draw()}
                  disabled={!ready || shuffling}
                  className="self-stretch sm:self-start"
                  // Waiting reads as a quiet night tone, never a dimmed, muddy gold.
                  style={!ready || shuffling ? { opacity: 1, background: 'var(--color-night-3)', color: 'var(--color-night-ink-2)' } : undefined}
                >
                  {shuffling ? 'Shuffling…' : ready ? `Shuffle and draw ${cardCount(chosen.cards)}` : 'Choose an area first'}
                </Button>
              )}
            </div>
          </div>
        ) : (
          <div className="flex flex-col gap-9">
            <div className="flex flex-wrap items-end justify-between gap-x-8 gap-y-4">
              <div className="flex min-w-0 flex-col gap-1.5">
                <p className="text-[15px] text-night-muted">
                  {reading ? (reading.about ? `You asked about ${reading.about.toLowerCase()}` : 'Your spread') : `You asked about the ${ordinal(area?.house ?? 1)} house`}
                </p>
                <h2 className="font-display text-[30px] leading-[1.08] text-night-ink md:text-[40px]">{reading ? reading.spread.name : area?.title}</h2>
              </div>
              <Button variant="night" icon="refresh" onClick={clearReading}>
                New reading
              </Button>
            </div>
            {reading ? (
              <div className={cn('grid items-center gap-8', 'lg:grid-cols-[minmax(0,1fr)_minmax(220px,300px)] lg:gap-12')}>
                <SpreadTable spread={chosen} reading={reading} from={from} />
                <div className="hidden lg:block">
                  <SpreadList reading={reading} />
                </div>
              </div>
            ) : (
              area && (
                <>
                  <TarotSpread cards={cards} from={from} house={area.house} />
                  <AreaMeta area={area} className="items-center text-center [&>p]:justify-center" />
                </>
              )
            )}
          </div>
        )}
      </NightPanel>

      {reading && <SpreadReadingSection reading={reading} />}

      {area && spread && (
        <Section title="Your reading">
          <Panel className="flex flex-col gap-8">
            <p className="max-w-[36ch] font-display text-[21px] leading-[1.25] text-ink [text-wrap:balance] md:text-[31px] md:leading-[1.22]">{firstSentence(spread.story)}</p>
            <div className={cn('grid gap-4', spread.advice.length > 2 ? 'md:grid-cols-3' : 'md:grid-cols-2')}>
              {spread.advice.map(({ when, text }) => (
                <div key={when} className="flex flex-col gap-1.5 rounded-[18px] bg-violet-wash p-4 md:p-5">
                  <Label>{when}</Label>
                  <p className="text-[17px] leading-snug text-ink">{text}</p>
                </div>
              ))}
            </div>
            <ReadMore label="Read the whole story">
              <div className="flex max-w-[68ch] flex-col gap-5 pt-1">
                <Passage title="The story">{spread.story}</Passage>
                <Passage title="The balance">{spread.balance}</Passage>
              </div>
            </ReadMore>
          </Panel>

          <div className="grid gap-5 md:grid-cols-3">
            {readings.map(({ drawn, image, essence, meaning, question, advice, why, note, affinity }) => {
              const headline = firstSentence(essence);
              const rest = essence.slice(headline.length).trim();
              const fit = AFFINITY[affinity];
              return (
                <Card key={drawn.position} className="flex flex-col gap-4 md:row-span-5 md:grid md:grid-rows-subgrid">
                  <h3 className="font-display text-[26px] leading-[1.1] text-ink">{drawn.card.name}</h3>
                  <p className="text-[15px] text-ink-muted">
                    <span className="font-semibold text-violet-ink">{POSITIONS[drawn.position].word}</span>, {POSITIONS[drawn.position].line.toLowerCase()}
                  </p>
                  <div className="flex flex-wrap gap-x-4 gap-y-1.5 text-[14.5px]">
                    <StateLabel kind={fit.kind}>{fit.text}</StateLabel>
                    {drawn.reversed && <StateLabel kind="test">Reversed</StateLabel>}
                  </div>
                  <p className="text-[17px] leading-relaxed text-ink-soft">{headline}</p>
                  <ReadMore className="md:self-start">
                    <div className="flex flex-col gap-4 pt-1">
                      {rest && <p className="text-[16px] leading-relaxed text-ink-2">{rest}</p>}
                      {image && (
                        <Passage title="The picture">
                          <em>{image}</em>
                        </Passage>
                      )}
                      <Passage title={`In this area`}>{meaning}</Passage>
                      {question && <Passage title="Ask yourself">{question}</Passage>}
                      {advice && <Passage title="Advice">{advice}</Passage>}
                      <Passage title="Why">
                        {why} {note}
                      </Passage>
                    </div>
                  </ReadMore>
                </Card>
              );
            })}
          </div>
        </Section>
      )}
    </Page>
  );
}
