import { useEffect, useState } from 'react';
import { ApiError, compareApi, type CompareBirth } from '../../utils/api';
import type { StoredBirthData } from '../../utils/birthData';
import { compareBirth } from '../../utils/people';
import { Button, formatLongDate, Page, PageHeader, Panel } from '../../redesign/ui';
import { BirthDataForm } from '../BirthDataForm';
import { Compared } from './Reading';

const codeFromPath = () => window.location.pathname.toLowerCase().match(/^\/with\/([0-9a-z]+)\/?$/)?.[1] ?? '';

/** Behind a member's link: the visitor's chart with theirs, with no account. */
export function WithPage({ birthData, signedIn, onBirth, onSignIn, onOwn }: {
  birthData: StoredBirthData | null;
  signedIn: boolean;
  onBirth: (data: StoredBirthData) => Promise<void> | void;
  onSignIn: () => void;
  /** To comparing with anyone else, and to a link of one's own. */
  onOwn: () => void;
}) {
  const [code] = useState(codeFromPath);
  const [nick, setNick] = useState<string | null | 'failed'>(null);
  const [gone, setGone] = useState(false);
  const [birth, setBirth] = useState<CompareBirth | null>(null);
  const [other, setOther] = useState(false);

  useEffect(() => {
    let live = true;
    compareApi
      .whose(code)
      .then((answer) => live && setNick(answer.nick))
      .catch((fault: unknown) => {
        if (!live) return;
        if (fault instanceof ApiError && (fault.status === 404 || fault.status === 401)) setGone(true);
        else setNick('failed');
      });
    return () => {
      live = false;
    };
  }, [code]);

  if (gone) {
    return (
      <Page>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h1 className="font-display text-[34px] leading-[1.06] text-ink md:text-[52px]">This link has ended</h1>
          <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2">Whoever sent it made a new one or took it back. You can still compare any two charts here.</p>
          <Button icon="compare" onClick={onOwn}>Compare two charts</Button>
        </Panel>
      </Page>
    );
  }
  const name = nick && nick !== 'failed' ? `@${nick}` : 'your friend';
  if (birth) {
    return (
      <Compared ask={() => compareApi.withMember(code, birth)} title={`You and ${name}`} name={name} onBack={onOwn}>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h2 className="font-display text-[28px] leading-tight text-ink md:text-[38px]">Keep it, and make your own link</h2>
          <p className="max-w-[58ch] text-[17px] leading-relaxed text-ink-2">
            {signedIn
              ? `Add ${name} in Friends to compare again any day, or make a link of your own and send it to someone.`
              : `A free account keeps your chart, lets you become friends with ${name}, and gives you a link of your own to send.`}
          </p>
          <Button icon={signedIn ? 'compare' : 'user'} onClick={signedIn ? onOwn : onSignIn}>
            {signedIn ? 'Make my link' : 'Create a free account or sign in'}
          </Button>
        </Panel>
      </Compared>
    );
  }
  return (
    <Page>
      <PageHeader title={`Compare your chart with ${name}`} lead="Enter when and where you were born, and see how your two charts meet. No account needed, and neither of you sees the other’s birth details." />
      <Panel data-settle>
        {birthData && !other ? (
          <div className="flex flex-col items-start gap-5">
            <p className="font-display text-[28px] leading-tight text-ink md:text-[34px]">
              {formatLongDate(birthData.date)}, {birthData.time}
              <span className="mt-1 block font-sans text-[17px] text-ink-2">{birthData.location}</span>
            </p>
            <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
              <Button icon="compare" onClick={() => setBirth(compareBirth(birthData))}>Compare my chart</Button>
              <Button variant="text" onClick={() => setOther(true)}>Use another birth</Button>
            </div>
          </div>
        ) : (
          <BirthDataForm
            birthOnly
            finishLabel="Compare"
            onSubmit={async (data, known) => {
              // A visitor's first chart is kept in their browser, as anywhere on the site.
              if (!birthData && !signedIn) await onBirth(data);
              setBirth(compareBirth(data, known.time));
            }}
          />
        )}
      </Panel>
    </Page>
  );
}
