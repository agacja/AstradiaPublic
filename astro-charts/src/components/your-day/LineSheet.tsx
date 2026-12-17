import { useState } from 'react';
import type { DayLine } from '../../utils/api';
import { shareCard } from '../../utils/share-card';
import { Button, Mark, Sheet } from '../../redesign/ui';
import { PlanetGlyph } from '../ui/Glyph';
import { longDay } from '../social/format';
import { clock, hoursText, standKind, whenText } from './line';

/** What the day's sentence rests on: its planet and point, the hours, and the day's other contacts. */
export function LineSheet({ line, open, onClose, onReflect, canJournal }: { line: DayLine; open: boolean; onClose: () => void; onReflect: (line: DayLine) => void; canJournal: boolean }) {
  const [saved, setSaved] = useState(false);
  const share = async () => setSaved((await shareCard({ over: longDay(line.date, false), title: line.line, under: line.why }, `astradia-${line.date}`)) === 'saved');
  const others = (line.moments ?? []).filter((moment) => moment.at !== line.at);
  const spans = [
    { label: 'Your best hours', hours: line.best, kind: 'flow' as const },
    { label: 'Go slowly', hours: line.slow, kind: 'test' as const },
  ].filter((span) => span.hours);
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title="Your line"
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
        <div className="flex flex-col gap-4">
          <p className="font-display text-[32px] leading-[1.1] text-ink [text-wrap:balance]">{line.line}</p>
          <p className="flex items-center gap-2.5 text-[16px] font-semibold text-ink">
            <PlanetGlyph name={line.planet} size={22} title="" className="text-violet-ink" />
            {line.why}
          </p>
          <p className="text-[16px] leading-relaxed text-ink-2">{line.reading}</p>
          <p className="text-[15px] text-ink-muted">
            {line.aspect ? `${line.aspect.charAt(0).toUpperCase()}${line.aspect.slice(1)}. ` : ''}
            {whenText(line)}.
          </p>
        </div>
        {spans.length > 0 && (
          <dl className="m-0 grid grid-cols-1 gap-3 sm:grid-cols-2">
            {spans.map(({ label, hours, kind }) => (
              <div key={label} className="flex flex-col gap-1 rounded-[18px] border border-line bg-vellum p-4">
                <dt className="flex items-center gap-2 text-[15px] font-semibold text-ink">
                  <Mark kind={kind} />
                  {label}
                </dt>
                <dd className="m-0 font-display text-[22px] leading-tight tabular-nums text-ink">{hoursText(hours!)}</dd>
                <dd className="m-0 text-[14px] text-ink-muted">{hours!.theme}</dd>
              </div>
            ))}
          </dl>
        )}
        {others.length > 0 && (
          <div className="flex flex-col gap-3">
            <h3 className="font-display text-[22px] leading-tight text-ink">Also today</h3>
            <ul className="m-0 flex list-none flex-col gap-2.5 p-0">
              {others.map((moment) => (
                <li key={moment.at + moment.why} className="flex items-baseline gap-3 text-[16px] text-ink-2">
                  <span className="w-[4.6rem] shrink-0 text-[15px] tabular-nums text-ink-muted">{clock(moment.at)}</span>
                  <Mark kind={standKind(moment.stand)} />
                  <span className="min-w-0">{moment.why}</span>
                </li>
              ))}
            </ul>
          </div>
        )}
        <p className="text-[14px] leading-relaxed text-ink-muted">
          The line belongs to the strongest exact contact between today’s sky and your birth chart. The same chart on the same day always reads the same.
        </p>
      </div>
    </Sheet>
  );
}
