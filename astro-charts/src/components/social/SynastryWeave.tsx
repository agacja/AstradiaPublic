import { useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { cn, Collapse, Icon, Mark, refresh, type MarkKind } from '../../redesign/ui';
import { PlanetGlyph, SignGlyph } from '../ui/Glyph';
import { contactKind, undash, type SynastryContact } from './format';
import { AspectMark } from './icons';

const CANON = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'];
const ROW = 40;
const INK: Record<MarkKind, string> = {
  flow: 'text-gold-ring',
  up: 'text-gold-ring',
  test: 'text-rose',
  down: 'text-rose',
  rest: 'text-[#a79fcb]',
  neutral: 'text-[#a79fcb]',
  live: 'text-violet',
};

/**
 * Two charts side by side: your planets on the left, theirs on the right, and
 * a thread for every contact between them. Gold threads are solid and flow;
 * rose threads are dotted and test. The tighter the orb, the thicker the
 * thread. Pointing at a thread selects it, like choosing it in the list.
 */
export function SynastryWeave({
  contacts,
  selected,
  onSelect,
  mySigns,
  left,
  right,
}: {
  contacts: SynastryContact[];
  selected: number;
  onSelect: (index: number) => void;
  /** Your planets' signs, from your own chart, when it is known here. */
  mySigns?: Record<string, string>;
  left: ReactNode;
  right: ReactNode;
}) {
  const rows = useMemo(() => {
    const extra = contacts.flatMap((c) => [c.aPlanet, c.bPlanet]).filter((p, i, all) => !CANON.includes(p) && all.indexOf(p) === i);
    return [...CANON, ...extra];
  }, [contacts]);
  const middle = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  // Pointing previews a thread; choosing it (a click, a tap, the list) keeps it.
  const [hover, setHover] = useState<number | null>(null);

  useLayoutEffect(() => {
    const el = middle.current;
    if (!el) return;
    const measure = () => setWidth(el.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // The threads settle in once, when the comparison arrives. They start
  // visible (refresh only lifts them from 35%), so a stalled tween hides nothing.
  const drawn = useRef(false);
  useLayoutEffect(() => {
    if (drawn.current || !width || !middle.current) return;
    const threads = middle.current.querySelectorAll('[data-thread]');
    if (!threads.length) return;
    drawn.current = true;
    refresh(threads);
  }, [width, contacts.length]);

  const y = (planet: string) => rows.indexOf(planet) * ROW + ROW / 2;
  const height = rows.length * ROW;
  const shown = hover ?? selected;
  const active = contacts[shown];
  const usedA = new Set(contacts.map((c) => c.aPlanet));
  const usedB = new Set(contacts.map((c) => c.bPlanet));

  const rowTone = (planet: string, side: 'a' | 'b') => {
    const on = active && (side === 'a' ? active.aPlanet === planet : active.bPlanet === planet);
    if (on) return 'font-semibold text-ink';
    return (side === 'a' ? usedA : usedB).has(planet) ? 'text-ink-soft' : 'text-ink-muted';
  };

  return (
    <figure
      className="m-0 flex min-w-0 flex-col gap-3"
      aria-label={`${contacts.length} contacts between your chart and theirs. Solid gold threads flow, dotted rose threads test.`}
    >
      <div className="grid grid-cols-[minmax(0,1fr)_minmax(64px,1.1fr)_minmax(0,1fr)] items-end">
        <div className="flex min-w-0 justify-end pr-1.5">{left}</div>
        <span />
        <div className="flex min-w-0 justify-start pl-1.5">{right}</div>
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)_minmax(64px,1.1fr)_minmax(0,1fr)]" aria-hidden="true">
        <ul className="m-0 flex min-w-0 list-none flex-col p-0">
          {rows.map((planet) => (
            <li key={planet} className={cn('flex min-w-0 items-center justify-end gap-1.5 pr-1.5 text-[15px] transition-colors duration-200', rowTone(planet, 'a'))} style={{ height: ROW }}>
              <span className="truncate">{planet}</span>
              {mySigns?.[planet] && <SignGlyph sign={mySigns[planet]} size={12} className="hidden text-ink-muted sm:block" title={`${planet} in ${mySigns[planet]}`} />}
              <PlanetGlyph name={planet} size={17} />
            </li>
          ))}
        </ul>
        <div ref={middle} className="relative min-w-0" style={{ height }}>
          {width > 0 && (
            <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`} className="absolute inset-0 overflow-visible" onPointerLeave={() => setHover(null)}>
              {contacts.map((c, i) => {
                const ya = y(c.aPlanet);
                const yb = y(c.bPlanet);
                const kind = contactKind(c.score);
                const on = i === shown;
                const stroke = 1.5 + ((5 - Math.min(Math.max(c.orb ?? 2.5, 0), 5)) / 5) * 2 + (on ? 0.8 : 0);
                const d = `M5 ${ya} C ${width * 0.5} ${ya}, ${width * 0.5} ${yb}, ${width - 5} ${yb}`;
                return (
                  <g
                    key={i}
                    data-thread=""
                    className={cn(INK[kind], 'cursor-pointer transition-opacity duration-200')}
                    style={{ opacity: on ? 1 : 0.3 }}
                    onPointerEnter={(event) => event.pointerType === 'mouse' && setHover(i)}
                    onClick={() => {
                      setHover(null);
                      onSelect(i);
                    }}
                  >
                    <path d={d} fill="none" stroke="transparent" strokeWidth={16} />
                    <path
                      d={d}
                      fill="none"
                      stroke="currentColor"
                      strokeLinecap="round"
                      strokeDasharray={kind === 'test' ? `0.1 ${(stroke * 2.6).toFixed(1)}` : undefined}
                      style={{ strokeWidth: stroke, transition: 'stroke-width 200ms ease' }}
                    />
                    <circle cx={5} cy={ya} r={4} fill="currentColor" stroke="var(--color-vellum)" strokeWidth={2} />
                    <circle cx={width - 5} cy={yb} r={4} fill="currentColor" stroke="var(--color-vellum)" strokeWidth={2} />
                  </g>
                );
              })}
            </svg>
          )}
        </div>
        <ul className="m-0 flex min-w-0 list-none flex-col p-0">
          {rows.map((planet) => (
            <li key={planet} className={cn('flex min-w-0 items-center gap-1.5 pl-1.5 text-[15px] transition-colors duration-200', rowTone(planet, 'b'))} style={{ height: ROW }}>
              <PlanetGlyph name={planet} size={17} />
              <span className="truncate">{planet}</span>
            </li>
          ))}
        </ul>
      </div>
    </figure>
  );
}

/** One contact in a line: its mark, its three glyphs and its words. */
function ContactLine({ contact, theirName, strong }: { contact: SynastryContact; theirName: string; strong?: boolean }) {
  const kind = contactKind(contact.score);
  return (
    <>
      <Mark kind={kind} />
      <span aria-hidden="true" className={cn('hidden shrink-0 items-center gap-1 sm:flex', INK[kind])}>
        <PlanetGlyph name={contact.aPlanet} size={16} />
        <AspectMark aspect={contact.aspect} size={12} />
        <PlanetGlyph name={contact.bPlanet} size={16} />
      </span>
      <span className={cn('min-w-0 flex-1 text-[16px] leading-snug text-ink', strong && 'font-semibold')}>
        Your {contact.aPlanet} {contact.aspect} {theirName}’s {contact.bPlanet}
      </span>
      {contact.orb !== undefined && (
        <span className="shrink-0 text-[14px] tabular-nums text-ink-muted" title="Orb: how close to exact">
          {contact.orb}°
        </span>
      )}
    </>
  );
}

/**
 * The weave's twin: a dropdown of every contact, showing the chosen one, and
 * that contact's reading under it. Choosing a thread on the weave chooses it
 * here; choosing it here lights its thread.
 */
export function ContactList({ contacts, selected, onSelect, theirName }: { contacts: SynastryContact[]; selected: number; onSelect: (index: number) => void; theirName: string }) {
  // The list stays open only for the contact it was opened on, so a thread
  // chosen on the weave closes it and the dropdown shows that contact.
  const [openFor, setOpenFor] = useState<number | null>(null);
  const open = openFor === selected;
  const listId = useId();
  const reading = useRef<HTMLDivElement>(null);
  const readFor = useRef(selected);
  useLayoutEffect(() => {
    if (readFor.current === selected) return;
    readFor.current = selected;
    if (reading.current) refresh(reading.current);
  }, [selected]);

  const current = contacts[selected] ?? contacts[0];
  if (!current) return null;
  const kind = contactKind(current.score);
  return (
    <div className="flex flex-col gap-4">
      <div>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={listId}
          onClick={() => setOpenFor(open ? null : selected)}
          className="flex min-h-14 w-full items-center gap-3 rounded-[16px] border border-line bg-vellum px-4 py-3 text-left transition-colors duration-200 hover:border-violet/40"
        >
          <ContactLine contact={current} theirName={theirName} strong />
          <Icon name={open ? 'chevronUp' : 'chevronDown'} size={18} className="shrink-0 text-ink-muted" />
        </button>
        <Collapse open={open} id={listId}>
          <ul className="m-0 mt-2 flex max-h-[360px] list-none flex-col gap-0.5 overflow-y-auto rounded-[16px] border border-line bg-vellum p-1.5">
            {contacts.map((c, i) => (
              <li key={i}>
                <button
                  type="button"
                  aria-current={i === selected || undefined}
                  onClick={() => {
                    onSelect(i);
                    setOpenFor(null);
                  }}
                  className={cn('flex min-h-11 w-full items-center gap-3 rounded-[12px] px-3 py-2 text-left transition-colors duration-200', i === selected ? 'bg-violet-wash' : 'hover:bg-violet-wash/60')}
                >
                  <ContactLine contact={c} theirName={theirName} />
                </button>
              </li>
            ))}
          </ul>
        </Collapse>
      </div>
      <div ref={reading} className="flex flex-col gap-4 rounded-[20px] bg-violet-wash px-5 py-5 md:px-6">
        <span aria-hidden="true" className={cn('flex items-center gap-3', INK[kind])}>
          <PlanetGlyph name={current.aPlanet} size={34} strokeWidth={1.6} />
          <AspectMark aspect={current.aspect} size={22} />
          <PlanetGlyph name={current.bPlanet} size={34} strokeWidth={1.6} />
        </span>
        <p className="max-w-[60ch] text-[17px] leading-relaxed text-ink-soft">{undash(current.meaning)}</p>
      </div>
    </div>
  );
}
