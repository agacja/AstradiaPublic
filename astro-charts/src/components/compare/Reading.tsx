import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { ApiError, type CompareReading, type CompareTone } from '../../utils/api';
import { Button, Card, Mark, NightPanel, Page, PageHeader, Panel, Section, StateLabel, Label, type MarkKind } from '../../redesign/ui';
import { ShareButton } from '../ShareButton';
import { ContactList, SynastryWeave } from '../social/SynastryWeave';
import type { SynastryContact } from '../social/format';

const KIND: Record<CompareTone, MarkKind> = { flows: 'flow', tests: 'test', mixed: 'live', quiet: 'rest' };
const WORD: Record<CompareTone, string> = { flows: 'Flows', tests: 'Tests', mixed: 'Both', quiet: 'Quiet' };
const signed = (score: number) => (score > 0 ? `+${score}` : score < 0 ? `−${-score}` : '0');

const SCORE: Record<CompareTone, number> = { flows: 1, tests: -1, mixed: 0, quiet: 0 };
const asContact = (c: CompareReading['contacts'][number]): SynastryContact => ({
  aPlanet: c.mine,
  bPlanet: c.theirs,
  aspect: c.aspect,
  orb: c.orb,
  score: SCORE[c.tone],
  meaning: c.meaning,
});

/** Two charts, read together: what it comes to, six parts of it, every contact, and the sky over both. */
function Reading({ reading, name, onBack, backLabel }: { reading: CompareReading; name: string; onBack?: () => void; backLabel?: string }) {
  const contacts = useMemo(() => reading.contacts.map(asContact), [reading]);
  const [selected, setSelected] = useState(0);
  const kind: MarkKind = reading.score >= 25 ? 'flow' : reading.score >= -10 ? 'rest' : 'test';
  const head = (text: string) => <span className="truncate text-[15px] font-semibold text-ink">{text}</span>;
  return (
    <>
      <NightPanel data-settle>
        <div className="flex flex-col gap-5">
          <div className="flex flex-wrap items-baseline gap-x-5 gap-y-2">
            <h2 className="font-display text-[38px] leading-none text-night-ink md:text-[56px]">{reading.label}</h2>
            <StateLabel kind={kind} tone="night" className="text-[22px] tabular-nums">{signed(reading.score)}</StateLabel>
          </div>
          <p className="max-w-[62ch] text-[17px] leading-relaxed text-night-ink-2 md:text-[18px]">{reading.summary}</p>
          <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
            <ShareButton
              variant="night"
              // The other one agreed to nothing: the picture does not name them.
              card={{ over: 'Two charts, compared', title: `${reading.label}, ${signed(reading.score)}`, under: reading.summary }}
              name="astradia-compare"
            />
            {onBack && (
              <Button variant="textNight" onClick={onBack}>
                {backLabel ?? 'Compare with someone else'}
              </Button>
            )}
          </div>
        </div>
      </NightPanel>

      <Section title="Six parts of it" description="Each read by itself, from the contacts that speak of it.">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {reading.parts.map((part) => (
            <Card key={part.name} className="flex flex-col gap-3">
              <div className="flex items-baseline justify-between gap-3">
                <h3 className="font-display text-[24px] leading-tight text-ink">{part.name}</h3>
                <StateLabel kind={KIND[part.tone]} className="text-[14px]">{WORD[part.tone]}</StateLabel>
              </div>
              <p className="text-[16px] leading-relaxed text-ink-2">{part.text}</p>
            </Card>
          ))}
        </div>
      </Section>

      {contacts.length > 0 && (
        <Section title="Every contact" description="Gold threads flow, dotted rose ones test. Choose one to read it.">
          <Panel>
            <div className="grid gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,400px)] lg:gap-12">
              <SynastryWeave contacts={contacts} selected={selected} onSelect={setSelected} left={head('You')} right={head(name)} />
              <div className="flex min-w-0 flex-col gap-2">
                <Label>Between your birth charts</Label>
                <ContactList contacts={contacts} selected={selected} onSelect={setSelected} theirName={name} />
              </div>
            </div>
          </Panel>
        </Section>
      )}

      {reading.together.length > 0 && (
        <Section title="The sky over both of you">
          <Card className="flex flex-col gap-4">
            {reading.together.map((text) => (
              <p key={text} className="flex gap-3 text-[17px] leading-relaxed text-ink-2">
                <Mark kind="live" className="mt-2.5" />
                <span className="min-w-0">{text}</span>
              </p>
            ))}
          </Card>
        </Section>
      )}
    </>
  );
}

const faultText = (error: unknown) =>
  error instanceof ApiError && error.status === 429
    ? 'Too many comparisons at once. Try again in a minute.'
    : 'The comparison did not load. Try again in a moment.';

/** Asks for a reading and shows it, the wait for it, or what went wrong. Mounted anew for each. */
export function Compared({ ask, title, lead, name, onBack, backLabel, children }: {
  ask: () => Promise<CompareReading>;
  title: string;
  lead?: string;
  name: string;
  onBack: () => void;
  backLabel?: string;
  /** What comes after the reading. */
  children?: ReactNode;
}) {
  const [asked] = useState(() => ask);
  const [tries, setTries] = useState(0);
  const [answer, setAnswer] = useState<{ reading: CompareReading } | { fault: string } | null>(null);
  useEffect(() => {
    let live = true;
    asked()
      .then((reading) => live && setAnswer({ reading }))
      .catch((error: unknown) => live && setAnswer({ fault: faultText(error) }));
    return () => {
      live = false;
    };
  }, [asked, tries]);

  if (!answer) return <ReadingWait />;
  if ('reading' in answer) {
    return (
      <Page>
        <PageHeader title={title} lead={lead} />
        <Reading reading={answer.reading} name={name} onBack={onBack} backLabel={backLabel} />
        {children}
      </Page>
    );
  }
  return (
    <Page>
      <Panel data-settle className="flex flex-col items-start gap-5">
        <h1 className="font-display text-[34px] leading-[1.06] text-ink md:text-[52px]">{title}</h1>
        <p className="text-[17px] leading-relaxed text-ink-2">{answer.fault}</p>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
          <Button
            icon="refresh"
            onClick={() => {
              setAnswer(null);
              setTries((n) => n + 1);
            }}
          >
            Try again
          </Button>
          <Button variant="text" onClick={onBack}>Back</Button>
        </div>
      </Panel>
    </Page>
  );
}

/** The space a reading takes while it is worked out. */
function ReadingWait() {
  return (
    <Page>
      <div role="status" className="flex flex-col gap-4">
        <span className="sr-only">Comparing the two charts</span>
        <div className="h-[280px] animate-pulse rounded-[32px] bg-haze" />
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {Array.from({ length: 6 }, (_, i) => (
            <div key={i} className="h-[150px] animate-pulse rounded-[24px] bg-haze" />
          ))}
        </div>
      </div>
    </Page>
  );
}
