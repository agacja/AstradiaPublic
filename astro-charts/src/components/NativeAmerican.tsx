import { useEffect, useId, useState } from 'react';
import { wheelApi, type WheelFigure, type WheelReading, type WheelRows, type WheelStone } from '../utils/api';
import type { StoredBirthData } from '../utils/birthData';
import { AstroExplainModal } from './ui/AstroExplainModal';
import { Button, Card, cn, Label, NightPanel, Page, Panel, Section, Skeleton, SkeletonText } from '../redesign/ui';

interface NativeAmericanPageProps {
  birthData: StoredBirthData | null;
  onCreateChart?: () => void;
}

/** Sun Bear and Wabun Wind’s Earth Astrology, read from the local birth date. */
export function NativeAmericanPage({ birthData, onCreateChart }: NativeAmericanPageProps) {
  const [read, setRead] = useState<WheelReading | null | 'failed'>(null);
  const [attempt, setAttempt] = useState(0);
  const [open, setOpen] = useState<WheelStone | null>(null);
  const wheelId = useId();

  const birthDate = birthData?.date;
  useEffect(() => {
    if (!birthDate) return;
    let live = true;
    wheelApi
      .reading(birthDate)
      .then((answer) => live && setRead(answer))
      .catch(() => live && setRead('failed'));
    return () => {
      live = false;
    };
  }, [birthDate, attempt]);

  if (!birthData) {
    return (
      <Page>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h2 className="max-w-[24ch] font-display text-[30px] leading-tight text-ink md:text-[40px]">Your place on the Medicine Wheel</h2>
          <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2">
            Add your birthday to find its place in Sun Bear and Wabun Wind’s Earth Astrology.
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
          <h2 className="font-display text-[30px] leading-tight text-ink md:text-[40px]">Your Medicine Wheel could not be drawn just now</h2>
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
        <div className="flex flex-wrap items-center gap-x-10 gap-y-4">
          <Skeleton className="size-[150px] rounded-[24px] md:size-[230px]" />
          <div className="flex min-w-0 flex-1 basis-[420px] flex-col gap-4">
            <Skeleton className="h-12 w-3/4" />
            <SkeletonText lines={2} />
          </div>
        </div>
        <div className="grid grid-cols-1 gap-5 md:grid-cols-3">
          {[0, 1, 2].map((i) => (
            <Card key={i} className="flex flex-col gap-4">
              <Skeleton className="h-5 w-16" />
              <Skeleton className="size-28 self-center" />
              <SkeletonText lines={3} />
            </Card>
          ))}
        </div>
      </Page>
    );
  }

  const { animal } = read;
  const drawn = (name?: string): WheelFigure | undefined => (name ? read.figures[name] : undefined);
  const birthFigure = drawn(animal.figure);

  return (
    <Page>
      <header data-settle className="flex flex-wrap items-end gap-x-10 gap-y-4 md:items-center">
        <figure className="m-0 flex shrink-0 flex-col items-center gap-3">
          {birthFigure && (
            <NightPanel className="rounded-[24px] p-3 md:rounded-[28px] md:p-4">
              <AnimalFigure figure={birthFigure} tone="night" title={animal.name} className="w-[150px] md:w-[230px]" />
            </NightPanel>
          )}
          <figcaption className="whitespace-nowrap text-[14px] text-ink-muted">
            {animal.moon}, {animal.span}
          </figcaption>
        </figure>
        <div className="flex min-w-0 flex-1 basis-[420px] flex-col gap-4">
          <p className="text-[15px] text-ink-muted">Sun Bear and Wabun Wind’s Earth Astrology</p>
          <h1 className="font-display text-[34px] leading-[1.06] text-ink [text-wrap:balance] md:text-[64px] md:leading-[1.03]">The {animal.name}.</h1>
          <p className="max-w-[52ch] text-[18px] leading-normal text-ink-2 [text-wrap:pretty] md:text-[21px]">
            {read.lead} Its elemental clan is {animal.clan}, and its direction is {animal.direction.toLowerCase()}.
          </p>
        </div>
      </header>

      <section data-settle aria-labelledby={`${wheelId}-h`}>
        <NightPanel>
          <div className="grid grid-cols-1 items-center gap-8 lg:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)] lg:gap-12">
            <WheelDrawing stones={read.wheel.stones} onOpen={setOpen} />
            <div className="flex min-w-0 flex-col gap-6">
              <h2 id={`${wheelId}-h`} className="font-display text-[30px] leading-[1.08] text-night-ink md:text-[42px]">
                The Medicine Wheel
              </h2>
              <p className="max-w-[52ch] text-[17px] leading-[1.6] text-night-ink-2">
                Thirty-six stones in a circle: the twelve moons of the year, the four spirit keepers, three stones on each path to the centre and seven round the Creator. Yours are lit. Touch any stone to read it.
              </p>
              <WheelLegend read={read} />
            </div>
          </div>
        </NightPanel>
      </section>

      <Section title={read.identity.title} description={read.identity.description}>
        <Panel className="flex flex-col gap-8 md:gap-10 md:px-[52px] md:py-12">
          {read.identity.rows.map((row) => (
            <div key={row.label} className="flex flex-col gap-2 md:grid md:grid-cols-[260px_minmax(0,1fr)] md:items-start md:gap-x-12">
              <div className="flex flex-col gap-1">
                <Label tone="muted">{row.label}</Label>
                <h3 className="font-display text-[25px] leading-[1.15] text-ink md:text-[30px]">{row.title}</h3>
              </div>
              <div className="flex flex-col gap-2 md:pt-6">
                <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">{row.text}</p>
                {row.note && <p className="max-w-[62ch] text-[15px] leading-[1.55] text-ink-muted">{row.note}</p>}
              </div>
            </div>
          ))}
        </Panel>
      </Section>

      <RowCards rows={read.path} />
      <RowCards rows={read.relations} figures={read.figures} />

      <p className="-mt-6 max-w-[78ch] text-[15px] leading-[1.55] text-ink-muted md:-mt-10">
        {read.footnote}{' '}
        <a className="underline" href={read.source}>Read the account for this moon</a>
        {' · '}
        <a className="underline" href="https://www.simonandschuster.com/books/Dancing-with-the-Wheel/Sun-Bear/9780671767327">Read the workbook</a>
      </p>

      {open && <AstroExplainModal title={open.detail.title} subtitle={open.detail.subtitle} sections={open.detail.sections} onClose={() => setOpen(null)} />}
    </Page>
  );
}

/** The published path or relationships for a birth period. */
function RowCards({ rows, figures }: { rows: WheelRows; figures?: Record<string, WheelFigure> }) {
  return (
    <Section title={rows.title} description={rows.description}>
      <div className={cn('grid grid-cols-1 gap-5', rows.rows.length === 2 ? 'md:grid-cols-2' : 'md:grid-cols-3')}>
        {rows.rows.map((row) => {
          const figure = row.figure ? figures?.[row.figure] : undefined;
          return (
            <Card key={`${row.label}-${row.title}`} className="flex flex-col gap-3.5">
              <p className="text-[15px] font-semibold text-violet-ink">{row.label}</p>
              {figure && <AnimalFigure figure={figure} tone="light" className="w-[96px]" />}
              <h3 className="font-display text-[26px] leading-[1.1] text-ink [text-wrap:balance] md:text-[30px]">{row.title}</h3>
              <p className="text-[17px] leading-[1.58] text-ink-soft">{row.text}</p>
              {row.note && <p className="text-[15px] leading-[1.55] text-ink-muted">{row.note}</p>}
            </Card>
          );
        })}
      </div>
    </Section>
  );
}

/** An animal drawn as a constellation in a box of 100: faint lines through stars, the bright ones in gold. */
export function AnimalFigure({ figure, tone, title, className }: { figure: WheelFigure; tone: 'night' | 'light'; title?: string; className?: string }) {
  const night = tone === 'night';
  const line = night ? '#a99fd0' : '#5646d1';
  const star = night ? '#f2c14e' : '#c08a12';
  const dot = night ? '#d3cbec' : '#4c3fc0';
  return (
    <svg viewBox="-6 -6 112 112" className={cn('block h-auto', className)} role={title ? 'img' : undefined} aria-label={title} aria-hidden={title ? undefined : true}>
      {figure.lines.map((points, i) => (
        <polyline key={`l${i}`} points={points.map(([x, y]) => `${x},${y}`).join(' ')} fill="none" stroke={line} strokeOpacity={night ? 0.55 : 0.4} strokeWidth={0.9} strokeLinejoin="round" strokeLinecap="round" />
      ))}
      {(figure.circles ?? []).map(([cx, cy, r], i) => (
        <circle key={`c${i}`} cx={cx} cy={cy} r={r} fill="none" stroke={line} strokeOpacity={night ? 0.55 : 0.4} strokeWidth={0.9} />
      ))}
      {figure.lines.flat().map(([x, y], i) => (
        <circle key={`d${i}`} cx={x} cy={y} r={0.9} fill={dot} fillOpacity={0.8} />
      ))}
      {figure.stars.map(([x, y, size], i) => (
        <g key={`s${i}`}>
          <circle cx={x} cy={y} r={size * 1.3} fill={star} fillOpacity={night ? 0.18 : 0.14} />
          <circle cx={x} cy={y} r={size * 0.55} fill={star} />
        </g>
      ))}
    </svg>
  );
}

/** The member's own stones, named, with the marks the wheel uses for them. */
function WheelLegend({ read }: { read: WheelReading }) {
  const marked = (mark: WheelStone['mark']) => read.wheel.stones.filter((stone) => stone.mark === mark).map((stone) => stone.name);
  const path = marked('path');
  const items: { swatch: string; text: string }[] = [
    { swatch: 'bg-gold-bright', text: `Your birth moon: the ${marked('birth')[0] ?? read.animal.moon}` },
    { swatch: 'border-2 border-gold-bright', text: `Your clan: the ${marked('clan')[0] ?? read.animal.clan}` },
    { swatch: 'border-2 border-[#b3a9ea]', text: `Your spirit keeper: ${marked('keeper')[0] ?? ''}, in the ${read.animal.direction.toLowerCase()}` },
    { swatch: 'bg-[#b3a9ea]', text: `Your path: ${path.length > 1 ? `${path.slice(0, -1).join(', ')} and ${path[path.length - 1]}` : (path[0] ?? '')}` },
  ];
  return (
    <ul className="m-0 flex list-none flex-col gap-3 p-0 text-[16px] text-night-ink-2">
      {items.map((item) => (
        <li key={item.text} className="flex items-center gap-3">
          <span aria-hidden="true" className={cn('size-3.5 shrink-0 rounded-full', item.swatch)} />
          {item.text}
        </li>
      ))}
    </ul>
  );
}

const WIDTH = 680;
const HEIGHT = 540;
/** The ring's radius: room is left at the sides for the names, which run outwards. */
const RING = 215;

/**
 * The Medicine Wheel on the night sky: north at the top, the member's own
 * stones lit, every stone a button that opens its reading. Names are drawn
 * from a small tablet up; on a phone the legend names the member's stones.
 */
function WheelDrawing({ stones, onOpen }: { stones: WheelStone[]; onOpen: (stone: WheelStone) => void }) {
  const cx = WIDTH / 2;
  const cy = HEIGHT / 2;
  const X = (v: number) => cx + (v - 0.5) * 2 * RING;
  const Y = (v: number) => cy + (v - 0.5) * 2 * RING;
  const radius = (kind: WheelStone['kind']) => (kind === 'keeper' ? 17 : kind === 'moon' ? 14 : kind === 'creator' ? 15 : kind === 'path' ? 9 : 10);
  const keepers = stones.filter((stone) => stone.kind === 'keeper');
  return (
    <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} className="mx-auto block h-auto w-full max-w-[640px] select-none" role="group" aria-label="The Medicine Wheel. Each stone opens its reading.">
      <circle cx={cx} cy={cy} r={RING} fill="none" stroke="#3f3573" strokeWidth={1.5} />
      <circle cx={cx} cy={cy} r={RING * 0.34} fill="none" stroke="#3f3573" strokeWidth={1.1} strokeDasharray="3 6" />
      {keepers.map((keeper) => (
        <line key={keeper.name} x1={cx} y1={cy} x2={X(keeper.x)} y2={Y(keeper.y)} stroke="#3f3573" strokeWidth={1.2} />
      ))}
      {stones.map((stone) => {
        const x = X(stone.x);
        const y = Y(stone.y);
        const r = radius(stone.kind);
        const dx = x - cx;
        const dy = y - cy;
        const out = Math.hypot(dx, dy) || 1;
        const [ux, uy] = [dx / out, dy / out];
        const name = stone.kind === 'moon' ? stone.detail.subtitle.split(' · ')[0] : stone.kind === 'keeper' ? stone.name : null;
        const anchor = ux > 0.35 ? 'start' : ux < -0.35 ? 'end' : 'middle';
        const gap = r + 9 + (anchor === 'middle' ? 8 : 0);
        const fill = stone.mark === 'birth' ? '#f2c14e' : stone.mark === 'path' ? '#b3a9ea' : '#1b1533';
        const ring = stone.mark === 'clan' ? '#f2c14e' : stone.mark === 'keeper' ? '#b3a9ea' : stone.mark ? fill : '#5d5296';
        const heavy = stone.mark === 'clan' || stone.mark === 'keeper';
        return (
          <g
            key={`${stone.kind}-${stone.name}`}
            role="button"
            tabIndex={0}
            aria-label={`${stone.detail.title}, ${stone.detail.subtitle}`}
            className="group cursor-pointer outline-none"
            onClick={() => onOpen(stone)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault();
                onOpen(stone);
              }
            }}
          >
            <circle cx={x} cy={y} r={r + 12} fill="transparent" />
            {stone.mark === 'birth' && <circle cx={x} cy={y} r={r + 7} fill="none" stroke="#f2c14e" strokeOpacity={0.35} strokeWidth={2} />}
            <circle cx={x} cy={y} r={r} fill={fill} stroke={ring} strokeWidth={heavy ? 3 : 1.5} className="transition-[stroke] group-hover:stroke-night-ink group-focus-visible:stroke-gold-bright" />
            {name && (
              <text
                x={x + ux * gap}
                y={y + uy * gap}
                textAnchor={anchor}
                dominantBaseline="central"
                fontSize={stone.kind === 'keeper' ? 16 : 15}
                fontWeight={stone.mark ? 700 : 500}
                fill={stone.mark ? '#f3effc' : '#a99fd0'}
                className="max-sm:hidden"
              >
                {name}
              </text>
            )}
          </g>
        );
      })}
    </svg>
  );
}
