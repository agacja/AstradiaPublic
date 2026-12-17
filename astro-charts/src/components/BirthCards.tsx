import { useEffect, useState } from 'react';
import { ShareButton } from './ShareButton';
import { birthCardsApi, type BirthCards } from '../utils/api';
import type { StoredBirthData } from '../utils/birthData';
import { TAROT_DECK } from '../utils/tarot';
import { CardFace, DuotoneDefs } from './tarot/cards';
import { Button, Card, cn, Mark, NightPanel, Page, Panel, Section, Skeleton, SkeletonText } from '../redesign/ui';

interface BirthCardsPageProps {
  birthData: StoredBirthData | null;
  onCreateChart?: () => void;
}

/** "The Sun, Wheel of Fortune and The Magician". */
const andList = (names: string[]) => (names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}` : (names[0] ?? ''));

/**
 * Tarot birth cards, a page of its own beside Tarot: the Major Arcana cards of
 * the member's birth date as the server finds and reads them, drawn with the
 * Tarot page's own cards, the path they make together, and the sums that
 * found them.
 */
export function BirthCardsPage({ birthData, onCreateChart }: BirthCardsPageProps) {
  const [read, setRead] = useState<BirthCards | null | 'failed'>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (!birthData) return;
    let live = true;
    birthCardsApi
      .reading(birthData.date)
      .then((answer) => live && setRead(answer))
      .catch(() => live && setRead('failed'));
    return () => {
      live = false;
    };
  }, [birthData, attempt]);

  if (!birthData) {
    return (
      <Page>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h2 className="max-w-[24ch] font-display text-[30px] leading-tight text-ink md:text-[40px]">Your birth cards start with your birth date</h2>
          <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2">
            Add your birth date, time and place once. Your tarot birth cards are worked out from the date.
          </p>
          {onCreateChart && (
            <Button icon="natal" onClick={onCreateChart}>
              Create your natal chart
            </Button>
          )}
        </Panel>
      </Page>
    );
  }

  if (read === 'failed') {
    return (
      <Page>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h2 className="font-display text-[30px] leading-tight text-ink md:text-[40px]">Your birth cards could not be drawn just now</h2>
          <Button
            variant="quiet"
            icon="refresh"
            onClick={() => {
              setRead(null);
              setAttempt((n) => n + 1);
            }}
          >
            Try again
          </Button>
        </Panel>
      </Page>
    );
  }

  if (!read) {
    return (
      <Page>
        <div className="flex flex-col gap-4">
          <Skeleton className="h-5 w-40" />
          <Skeleton className="h-14 w-3/4" />
          <SkeletonText lines={2} />
        </div>
        <div className="grid gap-5 md:grid-cols-2">
          {[0, 1].map((i) => (
            <Card key={i} className="flex flex-col gap-5">
              <Skeleton className="mx-auto aspect-[3/5] w-[150px] rounded-[10px] md:w-[176px]" />
              <SkeletonText lines={4} />
            </Card>
          ))}
        </div>
      </Page>
    );
  }

  return (
    <Page>
      <DuotoneDefs />
      <header data-settle className="flex flex-col gap-4">
        <p className="text-[15px] font-semibold text-violet-ink">Tarot birth cards</p>
        <h1 className="max-w-[22ch] font-display text-[34px] leading-[1.06] text-ink [text-wrap:balance] md:text-[60px] md:leading-[1.03]">
          {andList(read.cards.map((c) => c.name))}.
        </h1>
        <p className="max-w-[54ch] text-[18px] leading-normal text-ink-2 [text-wrap:pretty] md:text-[21px]">
          The Major Arcana cards of your birth date: {read.cards.length === 3 ? 'three cards, which few people have' : 'the card of your personality and the card of your soul'}, on {read.path.name.toLowerCase()}.
        </p>
        <ShareButton
          variant="quiet"
          className="mt-2 self-start"
          card={{ over: 'My birth cards', title: andList(read.cards.map((c) => c.name)), under: read.path.name }}
          name="astradia-birth-cards"
        />
      </header>

      <Section title="Your cards" description="What each card gives you and what it asks of you.">
        <div className={cn('grid grid-cols-1 gap-5', read.cards.length === 3 ? 'lg:grid-cols-3' : 'md:grid-cols-2')}>
          {read.cards.map((c) => (
            <Card key={c.number} className="flex flex-col gap-5">
              <div className="mx-auto aspect-[3/5] w-[150px] md:w-[176px]">
                <CardFace drawn={{ card: TAROT_DECK[c.number], reversed: false, position: 'present' }} />
              </div>
              <div className="flex flex-col gap-1.5">
                <p className="text-[15px] font-semibold text-violet-ink">
                  {c.role} card · {TAROT_DECK[c.number].symbol}
                </p>
                <h3 className="font-display text-[28px] leading-[1.1] text-ink md:text-[32px]">{c.name}</h3>
                <p className="text-[15px] leading-snug text-ink-muted">{c.roleText}</p>
              </div>
              <p className="text-[17px] leading-[1.6] text-ink-soft">{c.essence}</p>
              <ul className="m-0 flex list-none flex-col gap-3 p-0">
                <li className="flex gap-3 text-[16px] leading-relaxed text-ink-soft">
                  <Mark kind="flow" className="mt-[7px]" />
                  <span>
                    <span className="font-semibold text-ink">Your gift. </span>
                    {c.gift}
                  </span>
                </li>
                <li className="flex gap-3 text-[16px] leading-relaxed text-ink-soft">
                  <Mark kind="rest" className="mt-[7px]" />
                  <span>
                    <span className="font-semibold text-ink">Your lesson. </span>
                    {c.lesson}
                  </span>
                </li>
              </ul>
            </Card>
          ))}
        </div>
      </Section>

      <section data-settle aria-label="Your path">
        <NightPanel>
          <div className="flex flex-col gap-3">
            <p className="text-[15px] font-semibold text-night-ink-2">Your path</p>
            <h2 className="font-display text-[30px] leading-[1.08] text-night-ink md:text-[42px]">{read.path.name}</h2>
            <p className="max-w-[60ch] text-[17px] leading-[1.6] text-night-ink-2 md:text-[19px]">{read.path.text}</p>
          </div>
        </NightPanel>
      </section>

      <Section title="How your cards were found" description="Your birth date as four two-digit numbers, month, day and the two halves of the year, added and brought down to the Major Arcana.">
        <Card>
          <ol className="m-0 flex list-none flex-col gap-2 p-0">
            {read.sums.map((sum) => (
              <li key={sum} className="font-display text-[22px] leading-snug text-ink tabular-nums md:text-[26px]">
                {sum}
              </li>
            ))}
          </ol>
        </Card>
      </Section>
    </Page>
  );
}
