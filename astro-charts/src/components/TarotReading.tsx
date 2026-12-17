// Tarot Reading Component for Financial Guidance (the Trade tab). The deck and
// the draw live in ../utils/tarot, shared with the free Tarot tab; the card art
// and the deal (TarotDeck, TarotSpread) come from ./tarot/cards.
import { useState, useCallback, useEffect, useRef } from 'react';
import { type DrawnCard, drawSpread } from '../utils/tarot';
import { Button, NightPanel, ReadMore, reducedMotion, StateLabel } from '../redesign/ui';
import { DuotoneDefs, TarotDeck, TarotSpread } from './tarot/cards';

const SHUFFLE_MS = 1250;

export function TarotReading() {
  const [isShuffling, setIsShuffling] = useState(false);
  const [drawnCards, setDrawnCards] = useState<DrawnCard[]>([]);
  const [from, setFrom] = useState<DOMRect | null>(null);
  const deck = useRef<HTMLDivElement>(null);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const shuffleAndDraw = useCallback(() => {
    setIsShuffling(true);
    setDrawnCards([]);

    // The deck riffles, then three cards are dealt (each upright or reversed).
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(
      () => {
        setFrom(deck.current?.getBoundingClientRect() ?? null);
        setDrawnCards(drawSpread());
        setIsShuffling(false);
      },
      reducedMotion() ? 0 : SHUFFLE_MS,
    );
  }, []);

  const resetReading = useCallback(() => {
    setDrawnCards([]);
  }, []);

  const getPositionLabel = (position: 'past' | 'present' | 'future') => {
    switch (position) {
      case 'past': return 'Past influences';
      case 'present': return 'Current situation';
      case 'future': return 'Future outcome';
    }
  };

  const generateDetailedSummary = (cards: DrawnCard[]): string => {
    const past = cards[0];
    const present = cards[1];
    const future = cards[2];

    // Count major vs minor arcana
    const majorCount = cards.filter(c => c.card.arcana === 'major').length;
    const reversedCount = cards.filter(c => c.reversed).length;

    let summary = '';

    // Opening based on major arcana presence
    if (majorCount === 3) {
      summary += 'This reading carries significant cosmic weight with three Major Arcana cards. Major life decisions regarding your finances are at hand. ';
    } else if (majorCount === 2) {
      summary += 'With two Major Arcana cards present, important financial shifts are indicated. Pay close attention to the themes that emerge. ';
    } else if (majorCount === 1) {
      summary += 'The presence of a Major Arcana card suggests a pivotal moment in your financial journey. ';
    } else {
      summary += 'This reading speaks to the day-to-day aspects of your financial life, with practical guidance for immediate action. ';
    }

    // Past card analysis
    if (past.reversed) {
      summary += `Your past shows unresolved issues related to ${past.card.name}, which may still be affecting your financial decisions. `;
    } else {
      summary += `The energy of ${past.card.name} from your past provides a foundation for current opportunities. `;
    }

    // Present card analysis
    if (present.reversed) {
      summary += `Currently, ${present.card.name} reversed suggests obstacles or internal blocks that need addressing before moving forward. `;
    } else {
      summary += `${present.card.name} in the present position indicates you're in alignment with opportunities for growth. `;
    }

    // Future card analysis
    if (future.reversed) {
      summary += `Looking ahead, ${future.card.name} reversed advises caution and reflection. Consider adjusting your approach to avoid potential setbacks.`;
    } else {
      summary += `The future holds promise with ${future.card.name}, suggesting your current path can lead to favorable outcomes if you stay the course.`;
    }

    // Overall energy
    if (reversedCount >= 2) {
      summary += ' Overall, this reading calls for introspection and careful planning before taking major financial action.';
    } else if (reversedCount === 0) {
      summary += ' The cards are aligned in your favor: trust your instincts and act with confidence.';
    }

    return summary;
  };

  const summary = drawnCards.length === 3 ? generateDetailedSummary(drawnCards) : '';
  const opening = summary.match(/^.+?[.!?](?=\s|$)/)?.[0] ?? summary;

  // No card or heading of its own: the screen that embeds it (the Trade tab's
  // "Tarot guidance" card) provides both, so the reading never nests a box in a box.
  return (
    <section aria-label="Financial tarot reading" className="flex min-w-0 flex-col gap-6">
      <p className="text-[16px] leading-relaxed text-ink-2">Shuffle the deck and draw three cards for guidance on your money.</p>

      <NightPanel className="md:p-8">
        <DuotoneDefs />
        {drawnCards.length === 0 ? (
          <div className="flex flex-col items-center gap-6 py-1">
            <TarotDeck ref={deck} shuffling={isShuffling} size="sm" />
            <Button
              variant="night"
              size="lg"
              onClick={shuffleAndDraw}
              disabled={isShuffling}
              style={isShuffling ? { opacity: 1, background: 'var(--color-night-3)', color: 'var(--color-night-ink-2)' } : undefined}
            >
              {isShuffling ? 'Shuffling…' : 'Shuffle and draw'}
            </Button>
          </div>
        ) : (
          <div className="flex flex-col items-center gap-6">
            <TarotSpread cards={drawnCards} from={from} size="sm" />
            <Button variant="night" icon="refresh" onClick={resetReading}>
              New reading
            </Button>
          </div>
        )}
      </NightPanel>

      {summary && (
        <div className="flex flex-col gap-5">
          <p className="max-w-[44ch] font-display text-[21px] leading-snug text-ink md:text-[24px]">{opening}</p>
          <div className="grid gap-3 md:grid-cols-3">
            {drawnCards.map((drawn) => (
              <article key={drawn.position} className="flex min-w-0 flex-col gap-2 rounded-[18px] bg-mist/60 p-4">
                <p className="text-[14px] font-semibold text-violet-ink">{getPositionLabel(drawn.position)}</p>
                <h4 className="font-display text-[20px] leading-tight text-ink">{drawn.card.name}</h4>
                {drawn.reversed && (
                  <StateLabel kind="test" className="text-[14px]">
                    Reversed
                  </StateLabel>
                )}
                <p className="text-[16px] leading-relaxed text-ink-2">{drawn.reversed ? drawn.card.reversed : drawn.card.upright}</p>
              </article>
            ))}
          </div>
          <ReadMore label="Read the full summary">
            <p className="max-w-[68ch] pt-1 text-[16px] leading-relaxed text-ink-2">{summary}</p>
          </ReadMore>
        </div>
      )}
    </section>
  );
}
