import { useEffect, useState, type ReactNode } from 'react';
import { oracleApi, type BothTraditions, type CareerReading, type LoveReading, type OracleReading, type OracleSign, type RatedCareer, type WealthReading } from '../utils/api';
import { birthInstant, type StoredBirthData } from '../utils/birthData';
import { Button, Card, NightPanel, Page, PageHeader, Panel, Section, Segmented, Skeleton, SkeletonText, cn } from '../redesign/ui';

interface OraclePageProps {
  birthData: StoredBirthData | null;
  onCreateChart?: () => void;
}

type Part = 'wealth' | 'career' | 'love';
const PARTS: { value: Part; label: string }[] = [
  { value: 'wealth', label: 'Wealth' },
  { value: 'career', label: 'Career' },
  { value: 'love', label: 'Love' },
];
const PART_KEY = 'astradia.oracle';

function savedPart(): Part {
  try {
    const saved = localStorage.getItem(PART_KEY);
    return saved === 'career' || saved === 'love' ? saved : 'wealth';
  } catch {
    return 'wealth';
  }
}

/** "Bill Gates", "Bill Gates and Elon Musk", "Bill Gates, Warren Buffett and Elon Musk". */
function andList(items: string[]): string {
  return items.length < 2 ? (items[0] ?? '') : `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;
}

/** The two traditions in the order the page shows them. */
function traditions<T>(both: BothTraditions<T>): { name: string; reading: T }[] {
  return [
    { name: 'Western', reading: both.western },
    ...(both.vedic ? [{ name: 'Vedic', reading: both.vedic }] : []),
  ];
}

/**
 * The Oracle: wealth, career and love, each read by Western and by Vedic
 * astrology on the server from one chart. The page shows what was found and
 * how strong it is, never how it was weighed.
 */
export function OraclePage({ birthData, onCreateChart }: OraclePageProps) {
  const [read, setRead] = useState<OracleReading | null | 'failed'>(null);
  const [attempt, setAttempt] = useState(0);
  const [part, setPart] = useState<Part>(savedPart);

  useEffect(() => {
    if (!birthData) return;
    let live = true;
    const { date, time, timezoneOffset, latitude, longitude } = birthData;
    oracleApi
      .reading(birthInstant({ date, time, timezoneOffset }), latitude, longitude)
      .then((answer) => live && setRead(answer))
      .catch(() => live && setRead('failed'));
    return () => {
      live = false;
    };
  }, [birthData, attempt]);

  const choose = (next: Part) => {
    setPart(next);
    try {
      localStorage.setItem(PART_KEY, next);
    } catch {
      // The choice is only remembered where storage works.
    }
  };

  const header = (
    <PageHeader title="Oracle" lead="Your wealth, your work and your love life, read by Western and by Vedic astrology.">
      <Segmented label="Oracle readings" options={PARTS} value={part} onChange={choose} />
    </PageHeader>
  );

  if (!birthData) {
    return (
      <Page>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h2 className="max-w-[24ch] font-display text-[30px] leading-tight text-ink md:text-[40px]">Your Oracle starts with your birth chart</h2>
          <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2">Add your birth date, time and place once. Your chart is then read for wealth, for the work you are made for and for love.</p>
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
        {header}
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h2 className="font-display text-[30px] leading-tight text-ink md:text-[40px]">Your Oracle could not be read just now</h2>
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
        {header}
        <div className="grid grid-cols-2 gap-5 md:max-w-[620px]">
          <Skeleton className="aspect-square rounded-[24px]" />
          <Skeleton className="aspect-square rounded-[24px]" />
        </div>
        <div className="grid grid-cols-1 gap-5 md:grid-cols-2">
          {[0, 1, 2, 3].map((i) => (
            <Card key={i} className="flex flex-col gap-4">
              <Skeleton className="h-5 w-32" />
              <Skeleton className="h-8 w-2/3" />
              <SkeletonText lines={3} />
            </Card>
          ))}
        </div>
      </Page>
    );
  }

  return (
    <Page>
      {header}
      {part === 'wealth' ? <WealthPart both={read.wealth} /> : part === 'career' ? <CareerPart both={read.career} /> : <LovePart both={read.love} />}
      <p className="text-[14px] text-ink-muted">{read.caveat}</p>
    </Page>
  );
}

// ── Wealth ───────────────────────────────────────────────────────────────────

function WealthPart({ both }: { both: BothTraditions<WealthReading> }) {
  const all = traditions(both);
  return (
    <>
      <Dials>
        {all.map(({ name, reading }) => (
          <Dial key={name} name={name} score={reading.score} caption={reading.label} />
        ))}
      </Dials>
      {all.map(({ name, reading }) => (
        <Section key={name} title={name === 'Western' ? 'Western aspects' : 'Vedic yogas'} description={reading.lead}>
          {reading.signs.length > 0 && (
            <div className="grid grid-cols-1 gap-5 md:grid-cols-2">
              {reading.signs.map((s) => (
                <SignCard key={s.id} sign={s} tone={s.tag === 'Yoga against wealth' ? 'rose' : s.tag?.startsWith('Billionaire') || s.tag?.startsWith('Great') ? 'gold' : 'violet'} />
              ))}
            </div>
          )}
        </Section>
      ))}
    </>
  );
}

// ── Career ───────────────────────────────────────────────────────────────────

function CareerPart({ both }: { both: BothTraditions<CareerReading> }) {
  const all = traditions(both);
  return (
    <>
      <div data-settle className="grid grid-cols-1 gap-5 sm:grid-cols-2">
        {all.map(({ name, reading }) => (
          <NightPanel key={name} className="flex flex-col gap-2 rounded-[24px] p-5 md:p-6">
            <p className="text-[14px] font-semibold text-night-ink-2">{name} astrology</p>
            <p className="font-display text-[28px] leading-[1.1] text-night-ink md:text-[34px]">{reading.paths[0]?.title ?? 'No clear path'}</p>
            {reading.paths[0] && <p className="text-[14.5px] text-gold-ring">{reading.paths[0].fit}</p>}
          </NightPanel>
        ))}
      </div>
      {all.map(({ name, reading }) => (
        <Section key={name} title={`By ${name} astrology`} description={reading.lead}>
          {reading.style && <p className="max-w-[60ch] text-[16px] leading-relaxed text-ink-soft">{reading.style}</p>}
          {reading.close && reading.close.length > 0 && (
            <p className="max-w-[60ch] text-[15px] leading-relaxed text-ink-2">
              <span className="font-semibold text-ink">Also close: </span>
              {andList(reading.close.map((title, k) => (k ? title.toLowerCase() : title)))}.
            </p>
          )}
          {reading.careers && reading.careers.length > 0 && <CareerList careers={reading.careers} />}
          <h3 className="pt-2 text-[17px] font-semibold text-ink">Your three fields</h3>
          <div className="grid grid-cols-1 gap-5 lg:grid-cols-3">
            {reading.paths.map((path, i) => (
              <Card key={path.id} className="flex flex-col gap-3.5">
                <div className="flex items-baseline justify-between gap-3">
                  <p className="text-[15px] font-semibold text-violet-ink">{['First', 'Second', 'Third'][i]} path</p>
                  <p className="text-[14px] text-ink-muted">{path.fit}</p>
                </div>
                <h3 className="font-display text-[26px] leading-[1.1] text-ink [text-wrap:balance] md:text-[30px]">{path.title}</h3>
                <p className="text-[16px] leading-[1.58] text-ink-soft">{path.text}</p>
                <p className="text-[15px] leading-snug text-ink-2">
                  <span className="font-semibold text-ink">For example: </span>
                  {andList(path.roles.map((role, k) => (k ? role.toLowerCase() : role)))}
                </p>
                <ul className="m-0 flex list-none flex-col gap-2 border-t border-line p-0 pt-3.5">
                  {path.reasons.map((reason) => (
                    <li key={reason} className="text-[14.5px] leading-snug text-ink-2">
                      {reason}
                    </li>
                  ))}
                </ul>
              </Card>
            ))}
          </div>
        </Section>
      ))}
    </>
  );
}

/** Careers rated from the chart, each with its dots and the placement behind it. */
function CareerList({ careers }: { careers: RatedCareer[] }) {
  return (
    <Card className="flex flex-col gap-0 p-0">
      <h3 className="px-5 pb-1 pt-5 text-[17px] font-semibold text-ink md:px-7 md:pt-6">Careers rated for you</h3>
      <ul className="m-0 list-none p-0">
        {careers.map((career) => (
          <li key={career.title} className="flex flex-col gap-1 border-t border-line px-5 py-3.5 first:border-t-0 md:px-7">
            <div className="flex items-center justify-between gap-3">
              <span className="text-[16.5px] font-semibold text-ink">{career.title}</span>
              <Dots rating={career.rating} label={career.fit} />
            </div>
            <p className="text-[14px] leading-snug text-ink-muted">
              <span className="text-ink-2">{career.field}</span> · {career.why}
            </p>
          </li>
        ))}
      </ul>
    </Card>
  );
}

/** A rating from one to five, as dots. */
function Dots({ rating, label }: { rating: number; label: string }) {
  return (
    <span className="flex shrink-0 items-center gap-1" role="img" aria-label={`${label}, ${rating} of 5`}>
      {[1, 2, 3, 4, 5].map((n) => (
        <span key={n} className={cn('block size-2.5 rounded-full', n <= rating ? 'bg-gold' : 'border border-line-strong bg-transparent')} />
      ))}
    </span>
  );
}

// ── Love ─────────────────────────────────────────────────────────────────────

function LovePart({ both }: { both: BothTraditions<LoveReading> }) {
  const all = traditions(both);
  return (
    <>
      <Dials>
        {all.map(({ name, reading }) => {
          const wolf = reading.verdict.id === 'sigma' || reading.verdict.id === 'lone';
          return <Dial key={name} name={name} score={reading.score} caption={reading.verdict.title} tone={wolf ? 'rose' : 'gold'} />;
        })}
      </Dials>
      {all.map(({ name, reading }) => {
        const wolf = reading.verdict.id === 'sigma' || reading.verdict.id === 'lone';
        return (
          <Section key={name} title={`${name}: ${reading.verdict.title}`} description={reading.verdict.text}>
            {reading.helps.length > 0 && <SignGroup title="What helps" signs={reading.helps} tone="gold" />}
            {reading.hinders.length > 0 && <SignGroup title="What gets in the way" signs={reading.hinders} tone="rose" />}
            {(reading.alone.content.length > 0 || reading.alone.lonely.length > 0) && (
              <div className="flex flex-col gap-4">
                <h3 className="text-[17px] font-semibold text-ink">{wolf ? 'Content alone, or lonely' : 'On your own'}</h3>
                <div className="grid grid-cols-1 gap-5 md:grid-cols-2">
                  <AloneCard title="Content alone" signs={reading.alone.content} empty="No sign of contentment alone in your chart." />
                  <AloneCard title="Lonely" signs={reading.alone.lonely} empty="No sign of loneliness in your chart." />
                </div>
              </div>
            )}
          </Section>
        );
      })}
    </>
  );
}

function SignGroup({ title, signs, tone }: { title: string; signs: OracleSign[]; tone: 'gold' | 'rose' }) {
  return (
    <div className="flex flex-col gap-4">
      <h3 className="text-[17px] font-semibold text-ink">{title}</h3>
      <div className="grid grid-cols-1 gap-5 md:grid-cols-2">
        {signs.map((s) => (
          <SignCard key={s.id} sign={s} tone={tone} />
        ))}
      </div>
    </div>
  );
}

function AloneCard({ title, signs, empty }: { title: string; signs: OracleSign[]; empty: string }) {
  return (
    <Card className="flex flex-col gap-4">
      <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">{title}</h3>
      {signs.length ? (
        <ul className="m-0 flex list-none flex-col gap-4 p-0">
          {signs.map((s) => (
            <li key={s.id} className="flex flex-col gap-1">
              <p className="text-[16px] font-semibold text-ink">
                {s.title} <span className="font-normal text-ink-muted">· {s.power}</span>
              </p>
              <p className="text-[14.5px] leading-snug text-ink-2">{s.detail}</p>
              <p className="text-[15px] leading-[1.55] text-ink-muted">{s.text}</p>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-[16px] leading-relaxed text-ink-muted">{empty}</p>
      )}
    </Card>
  );
}

// ── Shared ───────────────────────────────────────────────────────────────────

function SignCard({ sign: s, tone }: { sign: OracleSign; tone: 'gold' | 'violet' | 'rose' }) {
  return (
    <Card className="flex flex-col gap-3">
      <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
        <p className={cn('text-[15px] font-semibold', tone === 'rose' ? 'text-rose-ink' : tone === 'gold' ? 'text-gold-ink' : 'text-violet-ink')}>{s.tag ?? s.power}</p>
        {s.tag && <p className="text-[14px] text-ink-muted">{s.power}</p>}
      </div>
      <h3 className="font-display text-[24px] leading-[1.12] text-ink [text-wrap:balance] md:text-[28px]">{s.title}</h3>
      <p className="text-[16px] font-semibold leading-snug text-ink">{s.detail}</p>
      <p className="text-[16px] leading-[1.58] text-ink-soft">{s.text}</p>
      {s.famous && s.famous.length > 0 && (
        <p className="text-[14.5px] leading-snug text-ink-muted">
          <span className="font-semibold text-ink-2">Also born with it: </span>
          {andList(s.famous.slice(0, 5))}
        </p>
      )}
    </Card>
  );
}

function Dials({ children }: { children: ReactNode }) {
  return (
    <div data-settle className="grid grid-cols-2 gap-4 md:max-w-[620px] md:gap-6">
      {children}
    </div>
  );
}

function Dial({ name, score, caption, tone = 'gold' }: { name: string; score: number; caption: string; tone?: 'gold' | 'rose' }) {
  return (
    <figure className="m-0 flex flex-col items-center gap-2.5">
      <NightPanel className="w-full rounded-[24px] p-3 md:rounded-[28px] md:p-5">
        <ScoreDial score={score} label={`${name} score`} tone={tone} />
      </NightPanel>
      <figcaption className="flex flex-col items-center gap-0.5 text-center">
        <span className="text-[14px] font-semibold text-ink">{name}</span>
        <span className="text-[14px] leading-snug text-ink-muted">{caption}</span>
      </figcaption>
    </figure>
  );
}

/** The score on a ring. */
function ScoreDial({ score, label, tone }: { score: number; label: string; tone: 'gold' | 'rose' }) {
  const r = 84;
  const length = 2 * Math.PI * r;
  return (
    <svg viewBox="0 0 200 200" className="mx-auto block w-full max-w-[230px]" role="img" aria-label={`${label} ${score} of 100`}>
      <circle cx={100} cy={100} r={r} fill="none" stroke="#31285a" strokeWidth={12} />
      <circle
        cx={100}
        cy={100}
        r={r}
        fill="none"
        stroke={tone === 'gold' ? '#f2c14e' : '#ff9aaa'}
        strokeWidth={12}
        strokeLinecap="round"
        strokeDasharray={`${(length * score) / 100} ${length}`}
        transform="rotate(-90 100 100)"
      />
      <text x={100} y={100} textAnchor="middle" dominantBaseline="central" className="font-display" fontSize={68} fill="#f3effc">
        {score}
      </text>
      <text x={100} y={146} textAnchor="middle" fontSize={14} fill="#a99fd0">
        of 100
      </text>
    </svg>
  );
}
