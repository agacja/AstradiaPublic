import { useEffect, useState } from 'react';
import { loadJournalReading } from '../utils/wellbeing-api';
import type { JournalReading, ReadingCard } from '../utils/wellbeing-api';
import type { SavedEntry } from '../utils/wellbeing';
import { Button, Disclosure, Icon, Label, ReadMore, Skeleton, SkeletonText } from '../redesign/ui';

/** A group of reading notes: a small title over a grid of quiet wells. */
function Notes({ title, cards }: { title?: string; cards: ReadingCard[] }) {
  if (!cards.length) return null;
  return (
    <div className="flex flex-col gap-3">
      {title && <h4 className="text-[16px] font-semibold text-ink">{title}</h4>}
      <div className="grid gap-3 md:grid-cols-2">
        {cards.map((card, i) => (
          <article key={i} className="flex min-w-0 flex-col gap-1.5 rounded-[18px] bg-mist/60 p-4 md:p-5">
            <h5 className="text-[16px] font-semibold text-ink">{card.title}</h5>
            <p className="text-[16px] leading-relaxed text-ink-2">{card.text}</p>
            {card.source && (
              <a
                href={card.source}
                target="_blank"
                rel="noreferrer"
                className="mt-1 inline-flex min-h-9 items-center gap-1.5 self-start text-[14.5px] font-semibold text-violet-ink hover:text-violet-deep"
              >
                Read the NHLBI guidance
                <Icon name="arrowUpRight" size={16} />
              </a>
            )}
          </article>
        ))}
      </div>
    </div>
  );
}

function ReadingSkeleton() {
  return (
    <div role="status" className="flex flex-col gap-5">
      <span className="sr-only">Preparing your journal reading</span>
      <Skeleton className="h-9 w-[62%] max-w-[480px]" />
      <SkeletonText lines={3} className="max-w-[640px]" />
      <div className="mt-2 flex flex-col gap-3 rounded-[20px] bg-mist/60 p-5">
        <Skeleton className="h-3.5 w-28" />
        <Skeleton className="h-6 w-[70%]" />
        <Skeleton className="h-10 w-48" />
      </div>
    </div>
  );
}

// Presentation only: all interpretation and selection happens on the Rust API.
export function WellbeingReading({ token, saved, dirty, onPrompt }: { token: string; saved: SavedEntry; dirty: boolean; onPrompt: (prompt: string) => void }) {
  const [reading, setReading] = useState<JournalReading | null>(null);
  const [error, setError] = useState('');
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    let active = true;
    const timeout = window.setTimeout(() => controller.abort(), 25_000);
    setReading(null);
    setError('');
    loadJournalReading(token, saved.entry.date, controller.signal)
      .then((result) => {
        if (!active) return;
        if (result.revision !== saved.revision) {
          setError('This entry changed on another device. Reload the journal to see its latest entry and reading.');
          return;
        }
        setReading(result);
      })
      .catch((e) => {
        if (active) setError(controller.signal.aborted ? 'Your reading took too long to load. Please retry.' : e instanceof Error ? e.message : 'Your reading could not be loaded.');
      })
      .finally(() => clearTimeout(timeout));
    return () => {
      active = false;
      clearTimeout(timeout);
      controller.abort();
    };
  }, [token, saved.entry.date, saved.revision, attempt]);

  const astrology = reading?.astrology;
  return (
    <section aria-label="Your journal reading" className="flex min-w-0 flex-col gap-6 rounded-[26px] border border-line bg-vellum p-5 md:rounded-[32px] md:p-10">
      {(reading || error) && (
        <h3 className="max-w-[24ch] font-display text-[28px] leading-[1.12] text-ink [text-wrap:balance] md:text-[36px]">{reading?.title || 'Your wellbeing reading'}</h3>
      )}

      {dirty && (
        <p className="flex items-start gap-2.5 rounded-[14px] bg-gold-soft px-4 py-3 text-[15px] leading-snug text-gold-ink">
          <Icon name="info" size={18} className="mt-px" />
          This reading reflects your last save. Save changes to update it.
        </p>
      )}

      {error ? (
        <div role="alert" className="flex flex-col items-start gap-3">
          <p className="max-w-[60ch] text-[16px] leading-relaxed text-ink-2">{error}</p>
          <Button variant="quiet" icon="refresh" onClick={() => setAttempt((n) => n + 1)}>
            Retry reading
          </Button>
        </div>
      ) : !reading ? (
        <ReadingSkeleton />
      ) : (
        <>
          <p className="max-w-[62ch] text-[17px] leading-relaxed text-ink-soft md:text-[18px]">{reading.summary}</p>

          <div className="flex flex-col items-start gap-3 rounded-[22px] bg-violet-wash p-5 md:p-6">
            <Label>A question for you</Label>
            <p className="max-w-[46ch] font-display text-[22px] italic leading-snug text-ink md:text-[24px]">{reading.prompt}</p>
            <Button variant="quiet" icon="edit" onClick={() => onPrompt(reading.prompt)} className="mt-1">
              Use this writing prompt
            </Button>
          </div>

          <ReadMore label="Read the full reading">
            <div className="flex flex-col gap-8 pb-2 pt-3">
              <Notes title="What your entries show" cards={reading.observations} />
              {reading.sleepObservations?.length > 0 && <Notes title="Your sleep diary" cards={reading.sleepObservations} />}
              <Notes title="A little care to try" cards={reading.suggestions} />
              {astrology && (
                <div className="flex flex-col gap-3">
                  <h4 className="text-[16px] font-semibold text-ink">Your chart, read symbolically</h4>
                  <p className="max-w-[62ch] text-[16px] leading-relaxed text-ink-2">{astrology.explanation}</p>
                  {astrology.at && (
                    <p className="text-[14px] text-ink-muted">
                      Transits for {new Date(astrology.at).toLocaleString(undefined, { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })} ·{' '}
                      {astrology.zodiac === 'vedic' ? 'Sidereal, Lahiri' : 'Western, tropical'}
                    </p>
                  )}
                  <Notes cards={astrology.reflections} />
                  {astrology.status === 'unavailable' && (
                    <Button variant="quiet" icon="refresh" onClick={() => setAttempt((n) => n + 1)} className="self-start">
                      Retry chart context
                    </Button>
                  )}
                </div>
              )}
            </div>
          </ReadMore>

          <Disclosure title="About this reading">
            <div className="flex max-w-[64ch] flex-col gap-2 pb-1 text-[15px] leading-relaxed text-ink-2">
              <p>{reading.method}</p>
              <p className="text-ink-muted">
                Based on {reading.entryCount} saved {reading.entryCount === 1 ? 'entry' : 'entries'} from {reading.periodStart} to {reading.periodEnd}.
              </p>
            </div>
          </Disclosure>
        </>
      )}
    </section>
  );
}
