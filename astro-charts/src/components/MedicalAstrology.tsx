import { useEffect, useId, useState } from 'react';
import { medicalApi, type MedicalPart, type MedicalReading, type MedicalTone, type MedicalZone } from '../utils/api';
import { birthInstant, type StoredBirthData } from '../utils/birthData';
import { PlanetGlyph, SignGlyph, signPath } from './ui/Glyph';
import { Button, Card, cn, Collapse, Disclosure, Icon, Mark, Meter, NightPanel, Page, Panel, Section, Skeleton, SkeletonText } from '../redesign/ui';

const SIGNS = ['Aries', 'Taurus', 'Gemini', 'Cancer', 'Leo', 'Virgo', 'Libra', 'Scorpio', 'Sagittarius', 'Capricorn', 'Aquarius', 'Pisces'] as const;

// ── The figure ─────────────────────────────────────────────────────────────
// The Zodiac Man, drawn for Astradia on a 260 by 560 grid: one or two closed
// shapes per sign (absolute M, L, C and Z commands), head (Aries) to feet
// (Pisces), and where each sign's glyph sits on the body: on the centre line,
// or on both sides for the paired parts, so the figure stays symmetric. The
// app draws the same paths.

const W = 260;
/** Mirrors an absolute path across the figure's centre line. */
const mirror = (d: string) => {
  let i = 0;
  return d.replace(/-?\d+(?:\.\d+)?/g, (n) => (i++ % 2 === 0 ? String(Math.round((W - Number(n)) * 10) / 10) : n));
};
const both = (d: string) => [d, mirror(d)];
const ARM = 'M95 96 C88 96 81 100 78 110 C75 124 76 138 75 150 C74 168 72 182 71 196 C69 214 66 230 64 246 C62 262 61 274 60 284 C57 290 54 298 53 308 C52 318 54 326 59 327 C64 328 67 323 68 316 C69 308 68 296 69 288 C72 274 75 260 78 246 C81 230 84 214 86 198 C88 182 90 166 92 154 C94 144 96 138 100 134 Z';

const FIGURE: Record<(typeof SIGNS)[number], { paths: string[]; markers: [number, number][] }> = {
  Aries: { paths: ['M130 16 C143.8 16 155 28.5 155 44 C155 59.5 143.8 72 130 72 C116.2 72 105 59.5 105 44 C105 28.5 116.2 16 130 16 Z'], markers: [[130, 42]] },
  Taurus: { paths: ['M118 66 L142 66 C141 76 143 84 148 90 L112 90 C117 84 119 76 118 66 Z'], markers: [[130, 79]] },
  Gemini: { paths: both(ARM), markers: [[81, 176], [179, 176]] },
  Cancer: { paths: ['M95 96 L112 90 L148 90 L165 96 L160 134 L159 150 L101 150 L100 134 Z'], markers: [[130, 120]] },
  Leo: { paths: ['M101 150 L159 150 L157 182 L103 182 Z'], markers: [[130, 166]] },
  Virgo: { paths: ['M103 182 L157 182 L153 214 L107 214 Z'], markers: [[130, 198]] },
  Libra: { paths: ['M107 214 L153 214 L155 238 L105 238 Z'], markers: [[130, 226]] },
  Scorpio: { paths: ['M105 238 L155 238 L161 254 L164 266 C152.7 269.3 141.3 272.7 130 276 C118.7 272.7 107.3 269.3 96 266 L99 254 Z'], markers: [[130, 254]] },
  Sagittarius: { paths: both('M96 266 C107.3 269.3 118.7 272.7 130 276 C128 300 126 340 123 380 L104 380 C99 345 95 300 96 266 Z'), markers: [[112, 322], [148, 322]] },
  Capricorn: { paths: both('M104 380 L123 380 C124 390 123 401 122 410 L106 410 C104 401 103 390 104 380 Z'), markers: [[113, 395], [147, 395]] },
  Aquarius: { paths: both('M106 410 L122 410 C124 436 123 470 120 506 L110 506 C107 480 101 444 106 410 Z'), markers: [[113, 452], [147, 452]] },
  Pisces: { paths: both('M110 506 L120 506 C122 515 124 524 122 532 C117 537 103 537 99 532 C98 525 104 517 110 506 Z'), markers: [[111, 521], [149, 521]] },
};

/** The tones on the night panel: gold supports, rose tests, violet marks emphasis. */
const TONE: Record<MedicalTone, { fill: string; on: string; line: string; dot: string }> = {
  sensitive: { fill: 'rgba(255,154,170,0.24)', on: 'rgba(255,154,170,0.5)', line: '#ff9aaa', dot: 'border-[2.5px] border-rose-bright' },
  supported: { fill: 'rgba(242,193,78,0.26)', on: 'rgba(242,193,78,0.52)', line: '#f2c14e', dot: 'bg-gold-bright' },
  emphasised: { fill: 'rgba(169,156,255,0.22)', on: 'rgba(169,156,255,0.46)', line: '#a99cff', dot: 'bg-[#a99cff]' },
  quiet: { fill: 'rgba(243,239,252,0.05)', on: 'rgba(243,239,252,0.16)', line: '#4a4080', dot: 'border-[1.5px] border-night-muted' },
};

/** The figure's tone as a mark: a ring for what is tested, a dot for the rest, in the figure's colours. */
function ToneDot({ tone }: { tone: MedicalTone }) {
  return <span aria-hidden="true" className={cn('inline-block size-[11px] shrink-0 rounded-full', TONE[tone].dot)} />;
}
const LEGEND: [MedicalTone, string][] = [
  ['sensitive', 'Sensitive'],
  ['supported', 'Supported'],
  ['emphasised', 'Emphasised'],
  ['quiet', 'Quiet'],
];

interface MedicalAstrologyPageProps {
  birthData: StoredBirthData | null;
  onCreateChart?: () => void;
}

/**
 * Medical astrology, a page of its own beside Chinese astrology: the body
 * map with each part read for this chart, the temperament, the energy, the
 * planets in the body, the sixth house and the contacts that press on or
 * protect the Sun, the Moon and the Ascendant. The server reads it all from
 * the natal chart.
 */
export function MedicalAstrologyPage({ birthData, onCreateChart }: MedicalAstrologyPageProps) {
  const [read, setRead] = useState<MedicalReading | null | 'failed'>(null);
  const [attempt, setAttempt] = useState(0);
  const [picked, setPicked] = useState<string | null>(null);
  const mapId = useId();

  useEffect(() => {
    if (!birthData) return;
    let live = true;
    const { date, time, timezoneOffset, latitude, longitude } = birthData;
    medicalApi
      .reading(birthInstant({ date, time, timezoneOffset }), latitude, longitude)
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
          <h2 className="max-w-[24ch] font-display text-[30px] leading-tight text-ink md:text-[40px]">Your medical reading starts with your birth chart</h2>
          <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2">
            Add your birth date, time and place once. Your body map, your temperament and your daily health are drawn from it.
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
          <h2 className="font-display text-[30px] leading-tight text-ink md:text-[40px]">Your medical reading could not be drawn just now</h2>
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
          <Skeleton className="h-[120px] w-[120px] rounded-[18px]" />
          <div className="flex min-w-0 flex-1 basis-[420px] flex-col gap-4">
            <Skeleton className="h-12 w-3/4" />
            <SkeletonText lines={2} />
          </div>
        </div>
        <Skeleton className="h-[560px] w-full rounded-[32px]" />
      </Page>
    );
  }

  const zone = read.zones.find((z) => z.sign === (picked ?? read.focus)) ?? read.zones[0];
  const t = read.temperament;

  return (
    <Page>
      <header data-settle className="flex flex-wrap items-end gap-x-10 gap-y-4 md:items-center">
        <figure className="m-0 flex shrink-0 flex-col items-center gap-3">
          <SignGlyph sign={read.ascendant.sign} size={150} strokeWidth={1.1} title="" className="size-[100px] text-violet md:size-[150px]" />
          <figcaption className="whitespace-nowrap text-[14px] text-ink-muted">Your Ascendant, {read.ascendant.sign}</figcaption>
        </figure>
        <div className="flex min-w-0 flex-1 basis-[420px] flex-col gap-4">
          <h1 className="font-display text-[34px] leading-[1.06] text-ink [text-wrap:balance] md:text-[64px] md:leading-[1.03]">{read.title}</h1>
          <p className="max-w-[52ch] text-[18px] leading-normal text-ink-2 [text-wrap:pretty] md:text-[21px]">{read.lead}</p>
        </div>
      </header>


      <section data-settle aria-labelledby={`${mapId}-h`}>
        <NightPanel>
          <div className="flex flex-col gap-2 pb-6 md:pb-8">
            <h2 id={`${mapId}-h`} className="font-display text-[30px] leading-[1.08] text-night-ink md:text-[42px]">
              Your body map
            </h2>
            <p className="max-w-[60ch] text-[16px] leading-relaxed text-night-ink-2 md:text-[17px]">
              The zodiac laid over the body, head to feet, as physicians read it for two thousand years. Choose a part of the body to read it.
            </p>
          </div>
          <div className="grid grid-cols-1 gap-8 lg:grid-cols-[280px_minmax(0,1fr)] lg:gap-14">
            <div className="flex flex-col items-center gap-5">
              <BodyMap zones={read.zones} selected={zone.sign} onSelect={setPicked} />
              <ul className="m-0 flex list-none flex-wrap justify-center gap-x-4 gap-y-2 p-0 text-[14px] text-night-ink-2">
                {LEGEND.map(([tone, label]) => (
                  <li key={tone} className="flex items-center gap-2">
                    <ToneDot tone={tone} />
                    {label}
                  </li>
                ))}
              </ul>
              <div className="grid w-full max-w-[280px] grid-cols-6 gap-1.5" role="group" aria-label="Parts of the body by sign">
                {read.zones.map((z) => (
                  <button
                    key={z.sign}
                    type="button"
                    aria-pressed={z.sign === zone.sign}
                    aria-label={`${z.sign}, ${z.area}: ${z.toneLabel}`}
                    onClick={() => setPicked(z.sign)}
                    className={cn(
                      'flex h-10 flex-col items-center justify-center gap-0.5 rounded-[10px] text-night-ink transition-colors hover:bg-night-3 focus-visible:outline focus-visible:outline-2 focus-visible:outline-gold-bright',
                      z.sign === zone.sign ? 'bg-night-3' : 'bg-transparent',
                    )}
                  >
                    <SignGlyph sign={z.sign} size={16} title="" />
                    <span aria-hidden="true" className="block size-[5px] rounded-full" style={{ background: TONE[z.tone].line }} />
                  </button>
                ))}
              </div>
            </div>
            <ZoneDetail zone={zone} />
          </div>
        </NightPanel>
      </section>

      <AtAGlance summary={read.summary} />

      <BodyNow now={read.now} />

      <Section title="Your temperament" description="The four temperaments of the old physicians, counted from your chart: what your body runs on, what wears it down and what restores it.">
        <div className="rd-noscrollbar -mx-4 flex snap-x snap-mandatory scroll-px-4 items-stretch gap-3 overflow-x-auto px-4 pb-3.5 pt-0.5 md:mx-0 md:grid md:grid-cols-3 md:gap-5 md:overflow-visible md:p-0">
          <Card className="flex w-[300px] shrink-0 snap-start flex-col gap-3.5 md:w-auto">
            <p className="text-[15px] font-semibold text-violet-ink">Temperament</p>
            <div className="flex flex-col gap-1.5">
              <h3 className="font-display text-[30px] leading-[1.04] text-ink md:text-[36px]">{t.name}</h3>
              <p className="text-[15px] text-ink-muted">{capitalize(t.qualities)}</p>
            </div>
            <div className="flex flex-col gap-2.5 pt-1">
              {t.tally.map((q) => {
                const leads = t.qualities.includes(q.name.toLowerCase());
                return (
                  <div key={q.name} className="grid grid-cols-[96px_minmax(0,1fr)_20px] items-center gap-3 text-[15px] text-ink">
                    <span className={cn(leads && 'font-semibold')}>{q.name}</span>
                    <Meter value={q.count} max={Math.max(t.testimonies, 1)} tone={leads ? 'gold' : 'violet'} />
                    <span className="text-right tabular-nums text-ink-muted">{q.count}</span>
                  </div>
                );
              })}
            </div>
            <p className="text-[14px] leading-[1.5] text-ink-muted">
              Simple count:{' '}
              {[...t.scores]
                .filter((s) => s.count > 0)
                .sort((a, b) => b.count - a.count)
                .map((s) => `${s.name} ${s.count}`)
                .join(', ')}
            </p>
            <p className="text-[17px] leading-[1.58] text-ink-soft">{t.text}</p>
          </Card>
          <Card className="flex w-[300px] shrink-0 snap-start flex-col gap-3.5 md:w-auto">
            <p className="flex items-center gap-2 text-[15px] font-semibold text-rose-ink">
              <Mark kind="test" />
              Under strain
            </p>
            <h3 className="font-display text-[30px] leading-[1.04] text-ink md:text-[36px]">What wears you down</h3>
            <p className="text-[17px] leading-[1.58] text-ink-soft">{t.strain}</p>
          </Card>
          <Card className="flex w-[300px] shrink-0 snap-start flex-col gap-3.5 md:w-auto">
            <p className="flex items-center gap-2 text-[15px] font-semibold text-gold-ink">
              <Mark kind="flow" />
              What restores you
            </p>
            <h3 className="font-display text-[30px] leading-[1.04] text-ink md:text-[36px]">What brings you back</h3>
            <p className="text-[17px] leading-[1.58] text-ink-soft">{t.restore}</p>
          </Card>
        </div>
        <Panel className="flex flex-col gap-3 md:px-[52px] md:py-9">
          <h3 className="text-[17px] font-semibold text-ink">How it was counted</h3>
          <ul className="m-0 grid list-none grid-cols-1 gap-x-12 gap-y-2.5 p-0 md:grid-cols-2">
            {t.factors.map((f) => (
              <li key={f.factor} className="flex items-baseline justify-between gap-4 border-b border-line pb-2.5 text-[16px]">
                <span className="text-ink-2">{f.factor}</span>
                <span className="shrink-0 font-semibold text-ink">{capitalize(f.qualities)}</span>
              </li>
            ))}
          </ul>
        </Panel>
      </Section>

      <Section title="Your energy" description="How your vitality rises, runs and refills, from your Sun.">
        <Card className="flex flex-col gap-3.5">
          <p className="text-[15px] font-semibold text-violet-ink">Vitality</p>
          <h3 className="font-display text-[30px] leading-[1.08] text-ink md:text-[38px]">{read.energy.title}</h3>
          <p className="max-w-[66ch] text-[17px] leading-[1.6] text-ink-soft">{read.energy.text}</p>
          {read.energy.reserves && <p className="max-w-[66ch] text-[17px] leading-[1.6] text-ink-2">{read.energy.reserves}</p>}
        </Card>
      </Section>

      <PlanetsDropdown planets={read.planets} />

      {read.chiron && <ChironCard chiron={read.chiron} />}

      <Section title="Your daily health" description="The sixth house: the habits and routines that keep you well.">
        <Card className="flex flex-col gap-5 md:flex-row md:items-start md:gap-12">
          <SignGlyph sign={read.sixth.sign} size={96} strokeWidth={1.3} title="" className="size-[72px] shrink-0 text-violet md:size-[96px]" />
          <div className="flex min-w-0 flex-col gap-3">
            <p className="text-[15px] font-semibold text-violet-ink">Sixth house in {read.sixth.sign}</p>
            <p className="max-w-[62ch] font-display text-[24px] leading-[1.25] text-ink md:text-[28px]">{read.sixth.text}</p>
            {!read.rulers && read.sixth.ruler && <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-2">{read.sixth.ruler}</p>}
            {read.sixth.planets.map((p) => (
              <p key={p.name} className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">
                {p.text}
              </p>
            ))}
          </div>
        </Card>
      </Section>

      {read.rulers && <RulersSection rulers={read.rulers} />}

      <Section title="Pressure and protection" description="What presses on your Sun, your Moon and your Ascendant, and what protects them.">
        <div className="grid grid-cols-1 gap-5 md:grid-cols-2 xl:grid-cols-3">
          {read.contacts.map((c) => (
            <Card key={c.title} className="flex flex-col gap-3">
              <p className={cn('flex items-center gap-2 text-[15px] font-semibold', c.kind === 'pressure' ? 'text-rose-ink' : 'text-gold-ink')}>
                <Mark kind={c.kind === 'pressure' ? 'test' : 'flow'} />
                {c.kind === 'pressure' ? 'Pressure' : 'Protection'}
              </p>
              <h3 className="font-display text-[26px] leading-[1.1] text-ink md:text-[30px]">{c.title}</h3>
              <p className="text-[17px] leading-[1.58] text-ink-soft">{c.text}</p>
            </Card>
          ))}
        </div>
      </Section>

      <Disclosure title="Sources" className="-mt-6 md:-mt-10">
        <ul className="m-0 flex max-w-[78ch] list-disc flex-col gap-2 pb-1 pl-5 pt-1 text-[15px] leading-[1.55] text-ink-2">
          {read.sources.map((s) => (
            <li key={s}>{s}</li>
          ))}
        </ul>
      </Disclosure>
    </Page>
  );
}

/**
 * The reading said straight, under the body map, as a card that opens: closed
 * it already names the weaker and the stronger parts of the body, open it
 * gives the reason for each, what to do for the weaker ones, and what helps
 * most. Rose marks what is tested and gold what is backed, as on the map.
 */
function AtAGlance({ summary }: { summary: MedicalReading['summary'] }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const names = (parts: MedicalPart[]) => (parts.length ? parts.map((part) => part.area).join(' · ') : 'none stands out');
  return (
    <section data-settle aria-label="Your body at a glance">
      <Card className="p-0 md:p-0">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={`${id}-detail`}
          onClick={() => setOpen((o) => !o)}
          className="flex w-full items-start gap-5 rounded-[24px] p-5 text-left md:items-center transition-colors hover:bg-violet-wash/60 focus-visible:outline focus-visible:outline-2 focus-visible:outline-violet md:gap-8 md:p-7"
        >
          <span className="flex min-w-0 flex-1 flex-col gap-3">
            <span className="text-[15px] font-semibold text-violet-ink">Weaker and stronger</span>
            <span className="font-display text-[28px] leading-[1.1] text-ink md:text-[38px]">Your body at a glance</span>
            <span className="flex flex-col gap-1.5 pt-1 text-[16px] leading-snug md:text-[17px]">
              <span className="flex items-start gap-2.5">
                <span aria-hidden="true" className="mt-[6px] size-[10px] shrink-0 rounded-full border-[2.5px] border-rose-ink" />
                <span>
                  <span className="font-semibold text-rose-ink">Weaker: </span>
                  <span className="text-ink-soft">{names(summary.weaker)}</span>
                </span>
              </span>
              <span className="flex items-start gap-2.5">
                <span aria-hidden="true" className="mt-[6px] size-[10px] shrink-0 rounded-full bg-gold-bright" />
                <span>
                  <span className="font-semibold text-gold-ink">Stronger: </span>
                  <span className="text-ink-soft">{names(summary.stronger)}</span>
                </span>
              </span>
            </span>
          </span>
          <span className={cn('flex size-11 shrink-0 items-center justify-center rounded-full bg-violet-soft text-violet-deep transition-transform duration-300', open && 'rotate-180')}>
            <Icon name="chevronDown" />
          </span>
        </button>
        <Collapse open={open} id={`${id}-detail`}>
          <div className="flex flex-col gap-7 px-5 pb-6 md:px-7 md:pb-8">
            <div className="grid gap-8 border-t border-line pt-6 md:grid-cols-2 md:gap-10">
              <div className="flex flex-col gap-5">
                <h3 className="text-[17px] font-semibold text-rose-ink">Weaker parts of your body</h3>
                {summary.weaker.length ? (
                  <ul className="m-0 flex list-none flex-col gap-6 p-0">
                    {summary.weaker.map((part) => (
                      <li key={part.sign} className="flex flex-col gap-2">
                        <PartHead part={part} />
                        <p className="text-[16px] font-medium text-ink-2">{part.why}</p>
                        {part.care && <p className="text-[16px] leading-relaxed text-ink-soft">{part.care}</p>}
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="text-[16px] leading-relaxed text-ink-soft">None stands out. Neither Mars nor Saturn presses on a part of your body.</p>
                )}
              </div>
              <div className="flex flex-col gap-5">
                <h3 className="text-[17px] font-semibold text-gold-ink">Stronger parts of your body</h3>
                {summary.stronger.length ? (
                  <ul className="m-0 flex list-none flex-col gap-6 p-0">
                    {summary.stronger.map((part) => (
                      <li key={part.sign} className="flex flex-col gap-2">
                        <PartHead part={part} />
                        <p className="text-[16px] font-medium text-ink-2">{part.why}</p>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="text-[16px] leading-relaxed text-ink-soft">None stands out. No planet of protection or strength sits in a sign of the body.</p>
                )}
              </div>
            </div>
            <div className="flex flex-col gap-3 border-t border-line pt-6">
              <h3 className="text-[17px] font-semibold text-violet-ink">What medical astrology advises you</h3>
              <ul className="m-0 flex list-none flex-col gap-3 p-0">
                {summary.advice.map((line) => (
                  <li key={line} className="flex gap-3 text-[17px] leading-relaxed text-ink-soft">
                    <span aria-hidden="true" className="mt-[11px] size-[6px] shrink-0 rounded-full bg-violet" />
                    {line}
                  </li>
                ))}
              </ul>
            </div>
          </div>
        </Collapse>
      </Card>
    </section>
  );
}

/** A part of the body in the summary: its sign, its name and what it covers. */
function PartHead({ part }: { part: MedicalPart }) {
  return (
    <div className="flex items-start gap-3">
      <SignGlyph sign={part.sign} size={22} title="" className="mt-1 shrink-0 text-violet" />
      <div className="flex min-w-0 flex-col gap-0.5">
        <p className="font-display text-[24px] leading-tight text-ink md:text-[26px]">{part.area}</p>
        <p className="text-[15px] text-ink-muted">{part.parts}</p>
      </div>
    </div>
  );
}

function capitalize(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** The figure, each sign's part tinted by how this chart touches it. */
function BodyMap({ zones, selected, onSelect }: { zones: MedicalZone[]; selected: string; onSelect: (sign: string) => void }) {
  const bySign = new Map(zones.map((z) => [z.sign, z]));
  return (
    <svg viewBox={`0 0 ${W} 560`} className="h-auto w-full max-w-[250px]" aria-hidden="true">
      {SIGNS.map((sign) => {
        const z = bySign.get(sign);
        if (!z) return null;
        const tone = TONE[z.tone];
        const on = sign === selected;
        return (
          <g key={sign} className="cursor-pointer" onClick={() => onSelect(sign)}>
            {FIGURE[sign].paths.map((d) => (
              <path key={d} d={d} fill={on ? tone.on : tone.fill} stroke={on ? '#f3effc' : tone.line} strokeWidth={on ? 2 : 1.2} strokeLinejoin="round" />
            ))}
          </g>
        );
      })}
      {SIGNS.map((sign) => {
        const z = bySign.get(sign);
        if (!z) return null;
        return (
          <g key={sign} pointerEvents="none">
            {FIGURE[sign].markers.map(([x, y]) => (
              <g key={x}>
                <circle cx={x} cy={y} r={9} fill="#1b1533" stroke={TONE[z.tone].line} strokeWidth={1.5} />
                <path d={signPath(sign)} transform={`translate(${x} ${y}) scale(0.55)`} fill="none" stroke="#f3effc" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" />
              </g>
            ))}
          </g>
        );
      })}
    </svg>
  );
}

/** One part of the body, read for this chart. */
function ZoneDetail({ zone }: { zone: MedicalZone }) {
  return (
    <div className="flex min-w-0 flex-col gap-5" aria-live="polite">
      <div className="flex flex-col gap-2">
        <p className="flex items-center gap-2 text-[15px] font-semibold text-night-ink-2">
          <ToneDot tone={zone.tone} />
          {zone.toneLabel}
        </p>
        <h3 className="flex items-center gap-3 font-display text-[30px] leading-[1.08] text-night-ink md:text-[40px]">
          <SignGlyph sign={zone.sign} size={30} title="" className="shrink-0 text-night-ink-2" />
          {zone.area}
        </h3>
        <p className="text-[15px] text-night-muted">
          {zone.sign}: {zone.parts}
        </p>
      </div>
      <p className="max-w-[62ch] text-[17px] leading-[1.6] text-night-ink-2">{zone.governs}</p>
      <div className="flex flex-col gap-3">
        <p className="text-[15px] font-semibold text-night-ink">In your chart</p>
        <ul className="m-0 flex list-none flex-col gap-3 p-0">
          {zone.chart.map((line) => (
            <li key={line} className="rounded-[18px] bg-night-2 p-[18px] text-[16px] leading-[1.55] text-night-ink-2 md:rounded-[20px] md:px-[22px]">
              {line}
            </li>
          ))}
        </ul>
      </div>
      <div className="flex flex-col gap-2">
        <p className="flex items-center gap-2 text-[15px] font-semibold text-gold-bright">
          <Mark kind="flow" tone="night" />
          What helps
        </p>
        <p className="max-w-[62ch] text-[17px] leading-[1.6] text-night-ink-2">{zone.care}</p>
      </div>
      <p className="max-w-[46ch] font-display text-[20px] italic leading-[1.35] text-night-ink md:text-[22px]">{zone.partner}</p>
    </div>
  );
}

/** The sky this hour against the chart: the Moon's pass through the body, the
 * slow planets on the Sun, the Moon and the Ascendant, and Mars, Jupiter and
 * Saturn in the houses tradition watches for health. */
function BodyNow({ now }: { now: MedicalReading['now'] }) {
  const { moon } = now;
  return (
    <Section
      title="Your body now"
      description="The sky this hour against your chart: the Moon’s pass through the body, and the slow planets touching your Sun, your Moon and your Ascendant."
    >
      <Card className="flex flex-col gap-5 bg-violet-wash md:flex-row md:items-center md:gap-10">
        <span className="flex size-[96px] shrink-0 items-center justify-center rounded-full border border-line-strong bg-vellum text-violet md:size-[120px]">
          <SignGlyph sign={moon.sign} size={56} strokeWidth={1.5} title="" className="size-[48px] md:size-[60px]" />
        </span>
        <div className="flex min-w-0 flex-col gap-2.5">
          <p className="text-[15px] font-semibold text-violet-ink">
            Today · The Moon in {moon.sign}, {moon.until}
          </p>
          <h3 className="font-display text-[30px] leading-[1.06] text-ink md:text-[38px]">{moon.area}</h3>
          <p className="max-w-[64ch] text-[17px] leading-[1.6] text-ink-soft">{moon.text}</p>
        </div>
      </Card>
      <div className="grid grid-cols-1 gap-5 md:grid-cols-2">
        {now.quiet && (
          <Card className="flex flex-col gap-3">
            <p className="flex items-center gap-2 text-[15px] font-semibold text-gold-ink">
              <Mark kind="flow" />
              Steady
            </p>
            <h3 className="font-display text-[26px] leading-[1.1] text-ink md:text-[30px]">A quiet sky for your body</h3>
            <p className="text-[17px] leading-[1.58] text-ink-soft">{now.quiet}</p>
          </Card>
        )}
        {now.transits.map((t) => (
          <Card key={t.title} className="flex flex-col gap-3">
            <div className="flex items-center justify-between gap-3">
              <p className={cn('flex items-center gap-2 text-[15px] font-semibold', t.kind === 'pressure' ? 'text-rose-ink' : 'text-gold-ink')}>
                <Mark kind={t.kind === 'pressure' ? 'test' : 'flow'} />
                {t.kind === 'pressure' ? 'Pressure' : 'Support'}
              </p>
              <span className="rounded-full bg-mist px-3 py-1 text-[13px] font-semibold text-ink-2">{t.phaseLabel}</span>
            </div>
            <h3 className="flex items-center gap-3 font-display text-[26px] leading-[1.1] text-ink md:text-[30px]">
              <PlanetGlyph name={t.planet} size={24} title="" className="shrink-0 text-violet" />
              {t.title}
            </h3>
            <p className="text-[17px] leading-[1.58] text-ink-soft">{t.text}</p>
          </Card>
        ))}
        {now.houses.map((h) => (
          <Card key={h.title} className="flex flex-col gap-3">
            <p className="text-[15px] font-semibold text-violet-ink">Through your houses</p>
            <h3 className="flex items-center gap-3 font-display text-[26px] leading-[1.1] text-ink md:text-[30px]">
              <PlanetGlyph name={h.planet} size={24} title="" className="shrink-0 text-violet" />
              {h.title}
            </h3>
            <p className="text-[17px] leading-[1.58] text-ink-soft">{h.text}</p>
          </Card>
        ))}
      </div>
    </Section>
  );
}

/**
 * The ruler of the Ascendant (the body) and of the sixth house (daily
 * health), each with its place and strength, then how the two meet.
 */
function RulersSection({ rulers }: { rulers: NonNullable<MedicalReading['rulers']> }) {
  return (
    <Section title="Your two rulers" description="The planet that rules your body, the one that rules your daily health, and how the two meet.">
      <div className={cn('grid grid-cols-1 gap-5', rulers.planets.length > 1 && 'md:grid-cols-2')}>
        {rulers.planets.map((p) => (
          <Card key={p.role} className="flex flex-col gap-3">
            <p className="text-[15px] font-semibold text-violet-ink">{p.role}</p>
            <div className="flex items-center gap-3">
              <PlanetGlyph name={p.name} size={30} title="" className="shrink-0 text-violet" />
              <h3 className="font-display text-[30px] leading-[1.06] text-ink md:text-[36px]">{p.name}</h3>
            </div>
            <p className="text-[15px] text-ink-muted">{p.placement}</p>
            {p.condition !== 'neutral' && (
              <p className={cn('flex items-center gap-2 text-[14px] font-semibold', p.condition === 'strong' ? 'text-gold-ink' : 'text-rose-ink')}>
                <Mark kind={p.condition === 'strong' ? 'flow' : 'test'} />
                {p.condition === 'strong' ? 'Strong' : 'Needs care'}
              </p>
            )}
            <p className="text-[17px] leading-[1.58] text-ink-soft">{p.text}</p>
          </Card>
        ))}
      </div>
      <Panel className="flex flex-col gap-3 md:px-[52px] md:py-9">
        <h3 className="font-display text-[26px] leading-[1.1] text-ink md:text-[30px]">{rulers.title}</h3>
        <p className="max-w-[66ch] text-[17px] leading-[1.6] text-ink-soft">{rulers.text}</p>
      </Panel>
    </Section>
  );
}

/** Chiron, the modern wounded healer: its sign's tender spot and its house. */
function ChironCard({ chiron }: { chiron: NonNullable<MedicalReading['chiron']> }) {
  return (
    <Section title="Chiron, the wounded healer" description="A modern addition to medical astrology: where you carry an old tender spot, and how you heal it.">
      <Card className="flex flex-col gap-5 md:flex-row md:items-start md:gap-10">
        <span className="flex size-[96px] shrink-0 items-center justify-center rounded-full border border-line-strong bg-rose-soft text-rose-ink md:size-[120px]">
          <PlanetGlyph name="Chiron" size={56} strokeWidth={1.6} title="" className="size-[46px] md:size-[58px]" />
        </span>
        <div className="flex min-w-0 flex-col gap-3">
          <p className="text-[15px] font-semibold text-violet-ink">Chiron in {chiron.placement}</p>
          <h3 className="font-display text-[30px] leading-[1.06] text-ink md:text-[38px]">{chiron.area}</h3>
          <p className="max-w-[64ch] text-[17px] leading-[1.6] text-ink-soft">{chiron.text}</p>
          <p className="max-w-[64ch] text-[17px] leading-[1.6] text-ink-2">{chiron.houseText}</p>
          <p className="max-w-[64ch] text-[15px] leading-[1.55] text-ink-muted">{chiron.intro}</p>
        </div>
      </Card>
    </Section>
  );
}

/** Each planet's system of the body, folded into one card that opens. */
function PlanetsDropdown({ planets }: { planets: MedicalReading['planets'] }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <section data-settle aria-label="Your body, planet by planet">
      <Card className="p-0 md:p-0">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={`${id}-list`}
          onClick={() => setOpen((o) => !o)}
          className="flex w-full items-start gap-5 rounded-[24px] p-5 text-left md:items-center transition-colors hover:bg-violet-wash/60 focus-visible:outline focus-visible:outline-2 focus-visible:outline-violet md:gap-8 md:p-7"
        >
          <span className="flex min-w-0 flex-1 flex-col gap-3">
            <span className="text-[15px] font-semibold text-violet-ink">Ten planets, ten systems</span>
            <span className="font-display text-[28px] leading-[1.1] text-ink md:text-[38px]">Your body, planet by planet</span>
            <span className="max-w-[60ch] text-[16px] leading-relaxed text-ink-2 md:text-[17px]">
              Each planet rules a system of the body. Its sign says where that system works in you, and its strength how well.
            </span>
            <span className="flex flex-wrap gap-2 pt-1" aria-hidden="true">
              {planets.map((p) => (
                <span key={p.name} className="relative flex size-10 items-center justify-center rounded-full bg-violet-wash text-violet">
                  <PlanetGlyph name={p.name} size={18} title="" />
                  {p.condition !== 'neutral' && (
                    <span
                      className={cn(
                        'absolute -right-0.5 -top-0.5 block size-[11px] rounded-full ring-2 ring-vellum',
                        p.condition === 'strong' ? 'bg-gold-ring' : 'border-[2.5px] border-rose bg-vellum',
                      )}
                    />
                  )}
                </span>
              ))}
            </span>
          </span>
          <span className={cn('flex size-11 shrink-0 items-center justify-center rounded-full bg-violet-soft text-violet-deep transition-transform duration-300', open && 'rotate-180')}>
            <Icon name="chevronDown" />
          </span>
        </button>
        <Collapse open={open} id={`${id}-list`}>
          <div className="flex flex-col px-5 pb-2 md:px-[52px] md:pb-6">
            {planets.map((p) => (
              <div key={p.name} className="flex flex-col gap-2 border-t border-line py-5 md:grid md:grid-cols-[260px_minmax(0,1fr)] md:items-baseline md:gap-x-12">
                <div className="flex items-baseline gap-3">
                  <PlanetGlyph name={p.name} size={22} title="" className="shrink-0 translate-y-[3px] text-violet" />
                  <div className="flex min-w-0 flex-col gap-0.5">
                    <h3 className="font-display text-[24px] leading-[1.15] text-ink md:text-[26px]">{p.name}</h3>
                    <p className="text-[14px] text-ink-muted">
                      {p.rules} · {p.placement}
                    </p>
                    {p.condition !== 'neutral' && (
                      <p className={cn('flex items-center gap-2 pt-1 text-[14px] font-semibold', p.condition === 'strong' ? 'text-gold-ink' : 'text-rose-ink')}>
                        <Mark kind={p.condition === 'strong' ? 'flow' : 'test'} />
                        {p.condition === 'strong' ? 'Strong' : 'Needs care'}
                      </p>
                    )}
                  </div>
                </div>
                <p className="max-w-[62ch] text-[17px] leading-[1.6] text-ink-soft">{p.text}</p>
              </div>
            ))}
          </div>
        </Collapse>
      </Card>
    </section>
  );
}
