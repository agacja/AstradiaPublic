import type { ReactNode } from 'react';
import type { TarotSpreadReading } from '../../utils/api';
import { TAROT_DECK } from '../../utils/tarot';
import { Card, cn, Label, Panel, ReadMore, Section, StateLabel } from '../../redesign/ui';
import { ShareButton } from '../ShareButton';
import { CardFace } from './cards';
import { placeId } from './spreads';

export function Passage({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <p className="text-[14px] font-semibold text-violet-ink">{title}</p>
      <div className="text-[16px] leading-relaxed text-ink-2">{children}</div>
    </div>
  );
}

/** The card beside its reading, small, the way up it lies. */
function Picture({ name, reversed }: { name: string; reversed: boolean }) {
  const card = TAROT_DECK.find((candidate) => candidate.name === name);
  if (!card) return null;
  return (
    <div className="aspect-[3/5] w-[74px] shrink-0 md:w-[82px]">
      <CardFace drawn={{ card, reversed, position: 'present' }} />
    </div>
  );
}

/** The cards a reading came from, the first three by name. */
function drawn({ cards }: TarotSpreadReading): string {
  const names = cards.map((card) => (card.reversed ? `${card.name} reversed` : card.name));
  return names.length > 3 ? `${names.slice(0, 3).join(', ')} and ${names.length - 3} more` : names.join(', ');
}

/** A spread read: the cards together first, then each in its place. */
export function SpreadReadingSection({ reading }: { reading: TarotSpreadReading }) {
  return (
    <Section title="Your reading">
      <Panel className="flex flex-col gap-8">
        <p className="max-w-[38ch] font-display text-[21px] leading-[1.25] text-ink [text-wrap:balance] md:text-[31px] md:leading-[1.22]">{reading.headline}</p>
        <div className={cn('grid gap-4', reading.advice.length > 2 ? 'md:grid-cols-3' : 'md:grid-cols-2')}>
          {reading.advice.map(({ when, text }) => (
            <div key={when} className="flex flex-col gap-1.5 rounded-[18px] bg-violet-wash p-4 md:p-5">
              <Label>{when}</Label>
              <p className="text-[17px] leading-snug text-ink">{text}</p>
            </div>
          ))}
        </div>
        <ReadMore label="Read the whole story">
          <div className="flex max-w-[68ch] flex-col gap-5 pt-1">
            {reading.story.map(({ title, text }) => (
              <Passage key={title} title={title}>
                {text}
              </Passage>
            ))}
            <Passage title="The balance">{reading.balance}</Passage>
          </div>
        </ReadMore>
        <ShareButton
          variant="quiet"
          className="self-start"
          card={{ over: 'A tarot reading', title: reading.headline, under: drawn(reading) }}
          name="astradia-tarot"
        />
      </Panel>

      <div className={cn('grid items-start gap-5', reading.cards.length % 3 === 0 && reading.cards.length > 4 ? 'md:grid-cols-2 xl:grid-cols-3' : 'md:grid-cols-2')}>
        {reading.cards.map((card) => (
          <Card key={card.number} id={placeId(card.number)} tabIndex={-1} className="flex scroll-mt-6 flex-col gap-4 outline-none">
            <div className="flex items-start gap-5">
              <div className="flex min-w-0 flex-1 flex-col gap-1">
                <p className="text-[15px] font-semibold text-violet-ink">
                  {card.number}. {card.place}
                </p>
                <h3 className="font-display text-[26px] leading-[1.1] text-ink">{card.name}</h3>
                <p className="text-[15px] leading-snug text-ink-muted">{card.asks}</p>
                <div className="mt-2 flex flex-wrap gap-x-4 gap-y-1.5 text-[14.5px]">
                  <StateLabel kind={card.mark.kind}>{card.mark.text}</StateLabel>
                  {card.reversed && <StateLabel kind="test">Reversed</StateLabel>}
                </div>
              </div>
              <Picture name={card.name} reversed={card.reversed} />
            </div>
            <p className="text-[17px] leading-relaxed text-ink-soft">{card.headline}</p>
            <ReadMore className="md:self-start">
              <div className="flex flex-col gap-4 pt-1">
                <Passage title="In this place">{card.here}</Passage>
                <Passage title="The card">{card.meaning}</Passage>
                <Passage title="The picture">
                  <em>{card.picture}</em>
                </Passage>
                {card.advice && <Passage title="Advice">{card.advice}</Passage>}
                <Passage title="Ask yourself">{card.question}</Passage>
                <Passage title="Why">{card.why}</Passage>
              </div>
            </ReadMore>
          </Card>
        ))}
      </div>
    </Section>
  );
}
