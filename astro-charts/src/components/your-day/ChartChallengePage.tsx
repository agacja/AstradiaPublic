import { useEffect, useState } from 'react';
import { readChartChallenge, type ChartChallenge } from '../../utils/api';
import { birthDateUTC, type StoredBirthData } from '../../utils/birthData';
import { useLocalDay } from '../../hooks/useLocalDay';
import { Button, Page, PageHeader, Panel } from '../../redesign/ui';
import { BirthDataForm } from '../BirthDataForm';
import { challengeAnswerKey, challengeLink, savedChoice, saveFirstChoice, shareChallenge, type ShareResult } from './challenge';

interface Props {
  /** Omit for the rolling daily challenge. A null date is a malformed share. */
  sharedDate?: string | null;
  birth: StoredBirthData | null;
  member: string | null;
  onBirth: (birth: StoredBirthData) => Promise<void> | void;
  onDay: () => void;
  onChallenge: () => void;
}

const dayLabel = (day: string) => new Date(day + 'T12:00:00Z').toLocaleDateString(undefined, {
  day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC',
});

export function ChartChallengePage({ sharedDate, birth, member, onBirth, onDay, onChallenge }: Props) {
  const today = useLocalDay();
  const date = sharedDate === undefined ? today : sharedDate;
  return (
    <Page>
      <PageHeader
        title="Read Your Chart"
        lead={date ? `${dayLabel(date)} · Tropical sky at 12:00 UTC` : undefined}
        aside={<Button variant="quiet" onClick={onDay}>Back to Your Day</Button>}
      />
      {!date ? (
        <Panel><p role="status">This challenge link is invalid.</p></Panel>
      ) : !birth ? (
        <Panel className="flex flex-col gap-6">
          <h2 className="font-display text-[28px] text-ink">Play with your birth chart</h2>
          <p className="text-ink-2">Enter your birth details to answer this question with your chart.</p>
          <BirthDataForm onSubmit={onBirth} finishLabel="Show my challenge" />
        </Panel>
      ) : (
        <ChallengeRound
          key={JSON.stringify([date, member, birth.date, birth.time, birth.timezoneOffset, birth.latitude, birth.longitude])}
          date={date}
          birth={birth}
          member={member}
        />
      )}
      {date !== today && (
        <Button variant="text" className="self-start" onClick={onChallenge}>Play today’s challenge</Button>
      )}
    </Page>
  );
}

function ChallengeRound({ date, birth, member }: { date: string; birth: StoredBirthData; member: string | null }) {
  const [round, setRound] = useState<{ challenge: ChartChallenge; key: string | null } | null>(null);
  const [failure, setFailure] = useState('');
  const [attempt, setAttempt] = useState(0);
  const [picked, setPicked] = useState<string | null>(null);
  const [shareState, setShareState] = useState<ShareResult>('idle');
  const born = birthDateUTC(birth).toISOString();
  const { latitude, longitude } = birth;

  useEffect(() => {
    const request = new AbortController();
    async function load() {
      try {
        const [response, key] = await Promise.all([
          readChartChallenge(born, latitude, longitude, date, request.signal),
          challengeAnswerKey(member, born, latitude, longitude, date).catch(() => null),
        ]);
        if (request.signal.aborted) return;
        const { challenge } = response;
        if (!response.success || challenge.version !== 1 || challenge.date !== date) throw Error();
        setPicked(savedChoice(key, challenge.choices));
        setRound({ challenge, key });
      } catch {
        if (request.signal.aborted) return;
        setFailure('Your challenge could not be loaded.');
      }
    }
    void load();
    return () => request.abort();
  }, [born, latitude, longitude, member, date, attempt]);

  useEffect(() => {
    if (!round?.key) return;
    const sync = (event: StorageEvent) => {
      if (event.key === round.key) {
        const other = savedChoice(round.key, round.challenge.choices);
        if (other) setPicked(other);
      }
    };
    window.addEventListener('storage', sync);
    return () => window.removeEventListener('storage', sync);
  }, [round]);

  if (!round) return (
    <Panel className="flex flex-col items-start gap-4">
      <p role="status">{failure || 'Reading the sky against your birth chart…'}</p>
      {failure && <Button variant="quiet" onClick={() => { setFailure(''); setAttempt(n => n + 1); }}>Try again</Button>}
    </Panel>
  );

  const { challenge, key } = round;
  const choose = (id: string) => {
    if (picked !== null) return;
    setPicked(saveFirstChoice(key, challenge.choices, id));
  };
  const share = async () => {
    setShareState(await shareChallenge(date, challenge.question));
  };

  const answer = challenge.choices.find(choice => choice.id === challenge.answerId)!;
  const chosen = challenge.choices.find(choice => choice.id === picked);
  const correct = picked !== null && challenge.acceptedIds.includes(picked);
  return (
    <Panel className="grid items-start gap-7 md:grid-cols-[minmax(0,0.8fr)_minmax(0,1.2fr)] md:gap-10">
      <WheelClue challenge={challenge} />
      <div className="flex min-w-0 flex-col items-start gap-5">
        <h2 id="chart-question" className="font-display text-[28px] leading-tight text-ink md:text-[34px]">{challenge.question}</h2>
        <div role="group" aria-labelledby="chart-question" className="flex w-full flex-col gap-2">
          {challenge.choices.map((choice, i) => (
            <button type="button" key={choice.id} disabled={picked !== null} onClick={() => choose(choice.id)}
              className={'flex min-h-12 items-center gap-3 rounded-xl border px-4 py-2.5 text-left text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-violet ' +
                (picked !== null && challenge.acceptedIds.includes(choice.id) ? 'border-violet/50 bg-violet-wash' : 'border-line bg-paper enabled:hover:border-violet/50')}>
              <span className="font-semibold text-violet-ink">{String.fromCharCode(65 + i)}</span>
              <span className="flex-1">{choice.label}</span>
              {chosen && <span className="text-sm tabular-nums text-ink-2">{choice.degrees.toFixed(1)}°</span>}
            </button>
          ))}
        </div>
        <div aria-live="polite" aria-atomic="true">
          {chosen && (
            <>
              <p className="font-semibold text-violet-ink">{correct ? `Correct · ${chosen.label}` : `You chose ${chosen.label}. The closest is ${answer.label}.`}</p>
              <p className="mt-1 leading-relaxed text-ink-2">{challenge.explanation}</p>
            </>
          )}
        </div>
        <Button variant="quiet" icon="share" onClick={() => void share()}>Send this question to a friend</Button>
        {shareState === 'copied' && <p role="status" className="text-sm text-violet-ink">Challenge link copied.</p>}
        {shareState === 'manual' && <label className="w-full text-sm text-ink-2">Copy this challenge link<input className="mt-1 block w-full rounded-lg border border-line bg-paper p-2 text-ink" readOnly value={challengeLink(date)} onFocus={event => event.currentTarget.select()} /></label>}
      </div>
    </Panel>
  );
}

function wheelPoint(longitude: number, radius: number) {
  const radians = longitude * Math.PI / 180;
  return { x: 120 - radius * Math.cos(radians), y: 120 + radius * Math.sin(radians) };
}

function WheelClue({ challenge }: { challenge: ChartChallenge }) {
  const { targetPlanet, targetAngle, targetLongitude, choices } = challenge;
  const spokes = targetAngle === 120 ? [120, -120] : targetAngle === 0 ? [] : [targetAngle];
  const natal = wheelPoint(targetLongitude, 106);
  const placement = (degrees: number) => degrees.toFixed(1) + '°';
  return (
    <figure className="m-0 flex flex-col items-center gap-2 rounded-[20px] bg-violet-wash p-4 text-ink">
      <svg viewBox="0 0 240 240" className="block w-full max-w-[290px]" role="img" aria-label={
        `Your natal ${targetPlanet} is at ${placement(targetLongitude)} zodiac longitude. ` +
        choices.map((choice, i) => `${String.fromCharCode(65 + i)}, ${choice.label}, at ${placement(choice.longitude)}`).join('. ')
      }>
        {Array.from({ length: 12 }, (_, i) => {
          const start = wheelPoint(30 * i, 101);
          const end = wheelPoint(30 * i, 106);
          return <line key={i} x1={start.x} y1={start.y} x2={end.x} y2={end.y} className="stroke-violet/45" />;
        })}
        {[106, 88, 65, 42].map(radius => <circle key={radius} cx="120" cy="120" r={radius} fill="none" className="stroke-violet/25" />)}
        {spokes.map(offset => {
          const end = wheelPoint(targetLongitude + offset, 106);
          return <line key={offset} x1="120" y1="120" x2={end.x} y2={end.y} strokeDasharray="3 4" className="stroke-violet" strokeWidth="2" />;
        })}
        <line x1="120" y1="120" x2={natal.x} y2={natal.y} className="stroke-ink/60" />
        <circle cx={natal.x} cy={natal.y} r="5" className="fill-ink" />
        {choices.map((choice, i) => {
          const p = wheelPoint(choice.longitude, 88 - i * 23);
          return <g key={choice.id}>
            <circle cx={p.x} cy={p.y} r="10.5" className="fill-violet-deep" />
            <text x={p.x} y={p.y} textAnchor="middle" dy=".35em" className="fill-white text-[13px] font-semibold">{String.fromCharCode(65 + i)}</text>
          </g>;
        })}
      </svg>
      <figcaption className="max-w-[35ch] text-center text-sm text-ink-2">
        {targetAngle === 0 ? `Find the letter closest in angle to the line for your natal ${targetPlanet}.` :
          `The dot marks your natal ${targetPlanet}. Compare each letter’s angle to the dotted ${spokes.length > 1 ? 'lines' : 'line'} at ${targetAngle}° from it.`}
      </figcaption>
    </figure>
  );
}
