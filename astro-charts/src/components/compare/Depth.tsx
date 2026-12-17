import { useEffect, useState, type ReactNode } from 'react';
import { useAuth } from '../../contexts/AuthContext';
import { ApiError, type CompareTone, type DepthReading } from '../../utils/api';
import { opens } from '../../utils/plans';
import { Button, Card, cn, Label, Mark, Panel, ReadMore, Section, Segmented, Skeleton, SkeletonText, StateLabel, type MarkKind } from '../../redesign/ui';
import { PlanetGlyph, SignGlyph } from '../ui/Glyph';
import { UpgradeCard } from '../UpgradeCard';

type View = 'parts' | 'houses' | 'bond' | 'ahead';

const KIND: Record<CompareTone, MarkKind> = { flows: 'flow', tests: 'test', mixed: 'live', quiet: 'rest' };
const WORD: Record<CompareTone, string> = { flows: 'Flows', tests: 'Tests', mixed: 'Both', quiet: 'Quiet' };
const ORDINAL = ['first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth', 'ninth', 'tenth', 'eleventh', 'twelfth'];
const HOUSE = (house: number) => `${ORDINAL[house - 1] ?? house} house`;

const noon = (date: string) => new Date(`${date}T12:00:00Z`);
const dayOf = (date: string) => noon(date).toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', timeZone: 'UTC' });
const monthOf = (month: string) => noon(`${month}-01`).toLocaleDateString('en-GB', { month: 'long', year: 'numeric', timeZone: 'UTC' });

const Text = ({ children, className }: { children: ReactNode; className?: string }) => <p className={cn('text-[17px] leading-relaxed text-ink-2', className)}>{children}</p>;

/** The six parts, each with its opening shown and the rest of it folded under it. */
function Parts({ reading, name }: { reading: DepthReading; name: string }) {
  return (
    <div className="flex flex-col gap-5">
      <Panel className="flex flex-col gap-4">
        {reading.opening.map((text) => (
          <p key={text} className="max-w-[68ch] text-[18px] leading-relaxed text-ink md:text-[20px]">{text}</p>
        ))}
      </Panel>
      {reading.parts.map((part, i) => (
        <Card key={part.name} className="flex flex-col gap-4">
          <div className="flex flex-wrap items-baseline justify-between gap-x-5 gap-y-1">
            <h3 className="font-display text-[28px] leading-tight text-ink md:text-[34px]">{part.name}</h3>
            <StateLabel kind={KIND[part.tone]} className="text-[15px]">{WORD[part.tone]}</StateLabel>
          </div>
          <Text className="max-w-[72ch]">{part.lead}</Text>
          <ReadMore label="Read more" lessLabel="Show less" defaultOpen={i === 0}>
            <div className="flex flex-col gap-7 pt-2">
              {(part.you || part.they) && (
                <div className="flex flex-col gap-4">
                  <div className="grid gap-5 md:grid-cols-2 md:gap-10">
                    {[{ who: 'You', sign: part.you }, { who: name, sign: part.they }].map(({ who, sign }) => sign && (
                      <div key={who} className="flex flex-col gap-1.5">
                        <p className="flex items-center gap-2 text-[15px] font-semibold text-violet-ink">
                          <PlanetGlyph name={sign.planet} size={16} title="" />
                          <span className="min-w-0 truncate">{who}</span>
                          <span className="font-normal text-ink-muted">{sign.planet} in {sign.sign}</span>
                        </p>
                        <Text>{sign.text}</Text>
                      </div>
                    ))}
                  </div>
                  {part.between && <Text className="max-w-[72ch]">{part.between}</Text>}
                </div>
              )}
              {part.contacts.map((contact) => (
                <div key={`${contact.mine}-${contact.theirs}`} className="flex max-w-[72ch] flex-col gap-2 border-t border-line pt-5">
                  <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                    <h4 className="text-[17px] font-semibold text-ink">Your {contact.mine} {contact.aspect} their {contact.theirs}</h4>
                    <StateLabel kind={KIND[contact.tone]} className="text-[14px]">{WORD[contact.tone]}</StateLabel>
                  </div>
                  <Text>{contact.text}</Text>
                  {contact.way && <Text>{contact.way}</Text>}
                </div>
              ))}
              <div className="flex max-w-[72ch] flex-col gap-1.5 rounded-[18px] bg-violet-wash px-5 py-4">
                <Label>What helps</Label>
                <p className="text-[17px] leading-relaxed text-ink">{part.helps}</p>
              </div>
            </div>
          </ReadMore>
        </Card>
      ))}
    </div>
  );
}

/** Whose planets fall where in the other's life. */
function Houses({ reading, name }: { reading: DepthReading; name: string }) {
  if (reading.houses.length === 0) {
    return (
      <Panel>
        <Text>Houses need an hour of birth, and neither is known here.</Text>
      </Panel>
    );
  }
  return (
    <div className="grid items-start gap-5 lg:grid-cols-2">
      {reading.houses.map(({ whose, placed }) => (
        <Card key={whose} className="flex flex-col gap-6">
          <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">{whose === 'they' ? `${name} in your houses` : `You in ${name}’s houses`}</h3>
          <ul className="m-0 flex list-none flex-col gap-5 p-0">
            {placed.map((at) => (
              <li key={at.planet} className="flex gap-4">
                <PlanetGlyph name={at.planet} size={22} title="" className="mt-0.5 text-violet-ink" />
                <div className="flex min-w-0 flex-col gap-1">
                  <p className="text-[16px] font-semibold text-ink">
                    {at.planet} <span className="font-normal text-ink-muted">in the {HOUSE(at.house)}, {at.area}</span>
                  </p>
                  <Text>{at.text}</Text>
                </div>
              </li>
            ))}
          </ul>
        </Card>
      ))}
      {reading.houses.length === 1 && (
        <Card>
          <Text>The other half needs an hour of birth that is not known.</Text>
        </Card>
      )}
    </div>
  );
}

/** The composite chart: the one of the midpoints. */
function Bond({ reading }: { reading: DepthReading }) {
  return (
    <div className="grid items-start gap-5 lg:grid-cols-[minmax(0,1.35fr)_minmax(0,1fr)]">
      <Card className="flex flex-col gap-6">
        <ul className="m-0 flex list-none flex-col gap-6 p-0">
          {reading.bond.planets.map((at) => (
            <li key={at.planet} className="flex gap-4">
              {at.planet === 'Ascendant' ? <SignGlyph sign={at.sign} size={22} title="" className="mt-0.5 text-violet-ink" /> : <PlanetGlyph name={at.planet} size={22} title="" className="mt-0.5 text-violet-ink" />}
              <div className="flex min-w-0 flex-col gap-1">
                <p className="text-[16px] font-semibold text-ink">
                  Composite {at.planet} <span className="font-normal text-ink-muted">in {at.sign}{at.house ? `, ${HOUSE(at.house)}` : ''}</span>
                </p>
                <Text>{at.text}</Text>
              </div>
            </li>
          ))}
        </ul>
      </Card>
      {reading.bond.aspects.length > 0 && (
        <Card className="flex flex-col gap-5">
          <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">Composite aspects</h3>
          <ul className="m-0 flex list-none flex-col gap-5 p-0">
            {reading.bond.aspects.map(({ planets: [a, b], aspect, tone, text }) => (
              <li key={`${a}-${b}`} className="flex flex-col gap-1">
                <p className="flex items-center gap-2.5 text-[15px] font-semibold text-ink">
                  <Mark kind={KIND[tone]} />
                  {a} {aspect} {b}
                </p>
                <Text>{text}</Text>
              </li>
            ))}
          </ul>
        </Card>
      )}
    </div>
  );
}

/** The days of the next six months that touch the composite chart. */
function Ahead({ reading }: { reading: DepthReading }) {
  return (
    <div className="grid items-start gap-5 lg:grid-cols-2">
      {reading.ahead.map(({ month, days }) => (
        <Card key={month} className="flex flex-col gap-5">
          <h3 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">{monthOf(month)}</h3>
          <ul className="m-0 flex list-none flex-col gap-5 p-0">
            {days.map((day) => (
              <li key={`${day.date}-${day.title}`} className="grid grid-cols-[84px_minmax(0,1fr)] gap-3">
                <p className="flex items-start gap-2.5 text-[15px] font-semibold tabular-nums text-ink">
                  <Mark kind={KIND[day.tone]} className="mt-1.5" />
                  {dayOf(day.date)}
                </p>
                <div className="flex min-w-0 flex-col gap-0.5">
                  <Text>{day.text}</Text>
                  <p className="text-[14px] text-ink-muted">{day.title}</p>
                </div>
              </li>
            ))}
          </ul>
        </Card>
      ))}
    </div>
  );
}

const faultText = (error: unknown) =>
  error instanceof ApiError && error.status === 429 ? 'Too many readings at once. Try again in a minute.' : 'The reading did not load. Try again in a moment.';

function Opened({ ask, name }: { ask: () => Promise<DepthReading>; name: string }) {
  const [asked] = useState(() => ask);
  const [tries, setTries] = useState(0);
  const [answer, setAnswer] = useState<{ reading: DepthReading } | { fault: string } | null>(null);
  const [view, setView] = useState<View>('parts');
  useEffect(() => {
    let live = true;
    asked()
      .then((reading) => live && setAnswer({ reading }))
      .catch((error: unknown) => live && setAnswer({ fault: faultText(error) }));
    return () => {
      live = false;
    };
  }, [asked, tries]);

  if (!answer) {
    return (
      <Panel role="status" className="flex flex-col gap-5">
        <span className="sr-only">Loading the full reading</span>
        <Skeleton className="h-9 w-[45%]" />
        <SkeletonText lines={5} />
      </Panel>
    );
  }
  if ('fault' in answer) {
    return (
      <Panel className="flex flex-col items-start gap-5">
        <Text>{answer.fault}</Text>
        <Button
          icon="refresh"
          onClick={() => {
            setAnswer(null);
            setTries((n) => n + 1);
          }}
        >
          Try again
        </Button>
      </Panel>
    );
  }
  const { reading } = answer;
  return (
    <div className="flex flex-col gap-6">
      <Segmented
        label="What to read"
        value={view}
        onChange={setView}
        options={[
          { value: 'parts', label: 'Reading' },
          { value: 'houses', label: 'Houses' },
          { value: 'bond', label: 'Composite' },
          { value: 'ahead', label: 'Ahead' },
        ]}
        className="self-start max-sm:[&_button]:px-3"
      />
      {view === 'parts' ? <Parts reading={reading} name={name} /> : view === 'houses' ? <Houses reading={reading} name={name} /> : view === 'bond' ? <Bond reading={reading} /> : <Ahead reading={reading} />}
    </div>
  );
}

/** A comparison in depth, under the short one: for members with Pro, and for anyone else what it is. */
export function DepthSection({ ask, name, onUpgrade }: { ask: () => Promise<DepthReading>; name: string; onUpgrade: () => void }) {
  const { plan } = useAuth().subscriptionInfo;
  if (!opens(plan, 'pro')) {
    return (
      <UpgradeCard onUpgrade={onUpgrade} title="Full synastry reading">
        Each part explained in full, the houses, the composite chart and the next six months. Part of Pro.
      </UpgradeCard>
    );
  }
  return (
    <Section title="Full synastry reading" description="Houses, composite chart and the next six months.">
      <Opened ask={ask} name={name} />
    </Section>
  );
}
