import { useState } from 'react';
import type { DayAdvice, DayLine } from '../../utils/api';
import { shareCard } from '../../utils/share-card';
import { Button, Icon, Mark, Sheet, cn } from '../../redesign/ui';
import { longDay } from '../social/format';
import { adviceWhen } from './line';

/**
 * The day's three things to do and three to leave, each with its hours, what
 * it rests on and, for a thing to leave, what to do instead.
 */
export function AdviceSheet({ line, open, onClose, onReflect, canJournal }: { line: DayLine; open: boolean; onClose: () => void; onReflect: (line: DayLine) => void; canJournal: boolean }) {
  const [saved, setSaved] = useState(false);
  const share = async () =>
    setSaved(
      (await shareCard(
        { over: longDay(line.date, false), title: 'My day, by the sky', under: '', dos: (line.dos ?? []).map((a) => a.text), donts: (line.donts ?? []).map((a) => a.text) },
        `astradia-${line.date}-today`,
      )) === 'saved',
    );
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title="Today, for you"
      description={longDay(line.date, false)}
      footer={
        <div className="flex flex-col gap-2">
          {!canJournal && <p className="text-[14px] text-ink-muted">The private journal is included with Astradia Pro.</p>}
          <div className="flex flex-wrap gap-2">
            <Button icon="edit" onClick={() => onReflect(line)} className="grow">
              Reflect in my journal
            </Button>
            <Button variant="quiet" icon="share" onClick={() => void share()} className="grow">
              {saved ? 'Saved to your downloads' : 'Share as a picture'}
            </Button>
          </div>
        </div>
      }
    >
      <div className="flex flex-col gap-7">
        <p className="text-[16px] leading-relaxed text-ink-2">Each one comes from a contact between today’s sky and your birth chart. Open a reason to read it.</p>
        <Part title="Do" items={line.dos ?? []} kind="flow" />
        <Part title="Don’t" items={line.donts ?? []} kind="test" />
        <p className="text-[14px] leading-relaxed text-ink-muted">The same chart on the same day always reads the same.</p>
      </div>
    </Sheet>
  );
}

function Part({ title, items, kind }: { title: string; items: DayAdvice[]; kind: 'flow' | 'test' }) {
  const ink = kind === 'flow' ? 'text-gold-ink' : 'text-rose-ink';
  return (
    <section className="flex flex-col gap-3">
      <h3 className={cn('text-[13px] font-bold uppercase tracking-[0.1em]', ink)}>{title}</h3>
      {items.map((item) => (
        <article key={item.text} className="flex flex-col gap-3 rounded-[22px] border border-line bg-vellum p-4">
          <div className="flex flex-col gap-1">
            <p className="font-display text-[26px] leading-tight text-ink">{item.text}</p>
            <p className={cn('text-[15px] font-semibold', ink)}>{adviceWhen(item)}</p>
          </div>
          {item.instead && (
            <div className="flex flex-col gap-1 rounded-[14px] bg-gold-soft p-3">
              <p className="text-[12px] font-bold uppercase tracking-[0.08em] text-gold-ink">Instead</p>
              <p className="text-[16px] font-medium leading-snug text-ink">{item.instead}</p>
            </div>
          )}
          <details className="group">
            <summary className="flex min-h-11 cursor-pointer list-none items-center gap-2.5 text-[15px] font-semibold text-ink [&::-webkit-details-marker]:hidden">
              <Mark kind={kind} />
              <span className="min-w-0 flex-1">{item.why}</span>
              <Icon name="chevronDown" size={16} className="shrink-0 text-ink-muted transition-transform group-open:rotate-180" />
            </summary>
            <p className="mt-1 text-[15px] leading-relaxed text-ink-2">{item.reading}</p>
          </details>
        </article>
      ))}
    </section>
  );
}
