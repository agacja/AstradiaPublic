import { useState } from 'react';
import { compareApi } from '../../utils/api';
import type { StoredBirthData } from '../../utils/birthData';
import { compareBirth, loadPeople, personFrom, removePerson, savePerson, type SavedPerson } from '../../utils/people';
import { Button, Card, Field, formatLongDate, Icon, IconButton, Page, PageHeader, Panel, Section, TextInput } from '../../redesign/ui';
import { BirthDataForm } from '../BirthDataForm';
import { CompareLinkPanel } from './LinkPanel';
import { DepthSection } from './Depth';
import { Compared } from './Reading';

/** Someone to compare with: their name, then their birth. */
function AddPerson({ onAdd, onCancel }: { onAdd: (person: SavedPerson) => void; onCancel?: () => void }) {
  const [name, setName] = useState('');
  const [named, setNamed] = useState(false);
  const ready = name.trim().length > 0;
  if (!named) {
    return (
      <form
        className="flex max-w-[460px] flex-col gap-5"
        onSubmit={(event) => {
          event.preventDefault();
          if (ready) setNamed(true);
        }}
      >
        <Field label="Who do you compare with?" htmlFor="cp-name" hint="Only you see this name. What you enter stays in this browser.">
          <TextInput id="cp-name" value={name} maxLength={40} autoFocus placeholder="Ana" onChange={(event) => setName(event.target.value)} />
        </Field>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
          <Button type="submit" disabled={!ready}>Continue</Button>
          {onCancel && <Button variant="text" onClick={onCancel}>Cancel</Button>}
        </div>
      </form>
    );
  }
  return (
    <BirthDataForm
      birthOnly
      whose={name.trim()}
      finishLabel="Compare"
      onSubmit={(data, known) => onAdd(personFrom(name, data, known.time, crypto.randomUUID()))}
    />
  );
}

/** Two birth charts compared, for anyone: the visitor's own and someone's they enter. */
export function ComparePage({ birthData, member, onBirth, onUpgrade }: { birthData: StoredBirthData | null; member: string | null; onBirth: (data: StoredBirthData) => Promise<void> | void; onUpgrade: () => void }) {
  const [people, setPeople] = useState<SavedPerson[]>(loadPeople);
  const [person, setPerson] = useState<SavedPerson | null>(null);
  const [adding, setAdding] = useState(false);

  const choose = (one: SavedPerson) => {
    setPerson(one);
    setAdding(false);
    window.scrollTo({ top: 0 });
  };
  const leave = () => {
    setPerson(null);
    window.scrollTo({ top: 0 });
  };

  if (!birthData) {
    return (
      <Page>
        <PageHeader title="Compare two charts" lead="What flows between two people, what tests them, and what the sky does to both now. First your own birth, then theirs. No account needed." />
        <Panel data-settle>
          <BirthDataForm onSubmit={onBirth} finishLabel="Continue" />
        </Panel>
      </Page>
    );
  }
  if (person) {
    return (
      <Compared
        key={person.id}
        ask={() => compareApi.two(compareBirth(birthData), compareBirth(person, person.timeKnown))}
        title={`You and ${person.name}`}
        lead={person.timeKnown ? undefined : `Without ${person.name}’s hour of birth their Moon is left out.`}
        name={person.name}
        onBack={leave}
      >
        <DepthSection
          ask={() => compareApi.depth(compareBirth(birthData), compareBirth(person, person.timeKnown))}
          name={person.name}
          onUpgrade={onUpgrade}
        />
      </Compared>
    );
  }
  return (
    <Page>
      <PageHeader title="Compare two charts" lead="Your chart with anyone’s: a friend, a partner, a parent. They need no account, and nothing is sent to them." />
      {people.length > 0 && !adding && (
        <Section title="Your people" description="Kept in this browser and nowhere else.">
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {people.map((one) => (
              <Card key={one.id} className="relative flex flex-col gap-1.5 transition-colors hover:border-line-strong">
                <button type="button" onClick={() => choose(one)} aria-label={`Compare with ${one.name}`} className="absolute inset-0 rounded-[24px]" />
                <h3 className="pr-10 font-display text-[26px] leading-tight text-ink">{one.name}</h3>
                <p className="text-[15px] text-ink-muted">
                  {formatLongDate(one.date)}
                  {one.timeKnown ? `, ${one.time}` : ''}
                </p>
                <p className="truncate text-[15px] text-ink-muted">{one.place}</p>
                <IconButton icon="close" size="sm" label={`Remove ${one.name}`} onClick={() => setPeople(removePerson(people, one.id))} className="absolute right-3 top-3" />
              </Card>
            ))}
            <button
              type="button"
              onClick={() => setAdding(true)}
              className="flex min-h-[132px] flex-col items-center justify-center gap-2 rounded-[24px] border-2 border-dashed border-violet/35 p-4 text-center text-violet-ink transition-colors hover:border-violet hover:bg-violet-wash"
            >
              <Icon name="plus" size={26} />
              <span className="text-[15px] font-semibold">Add someone</span>
            </button>
          </div>
        </Section>
      )}
      {(people.length === 0 || adding) && (
        <Panel data-settle>
          <AddPerson
            onAdd={(one) => {
              setPeople(savePerson(people, one));
              choose(one);
            }}
            onCancel={people.length > 0 ? () => setAdding(false) : undefined}
          />
        </Panel>
      )}
      {member && <CompareLinkPanel key={member} />}
    </Page>
  );
}
