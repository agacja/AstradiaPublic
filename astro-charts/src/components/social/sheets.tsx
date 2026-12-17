import { useEffect, useState, type FormEvent, type ReactNode } from 'react';
import type { SocialProfile } from '../../utils/api';
import { Button, ChoiceCards, Field, IconButton, Sheet, Stepper, TextArea, TextInput, type StepDef } from '../../redesign/ui';
import { INTEREST_QUESTIONS } from './format';

/* ─── Shared bits ────────────────────────────────────────────────────────── */

const NICK_HINT = '3 to 24 letters, numbers, dots, dashes or underscores.';

/** A text field with a quiet @ in front, for nicks. */
function NickInput({ id, value, onChange, invalid }: { id: string; value: string; onChange: (value: string) => void; invalid?: boolean }) {
  return (
    <div className="relative">
      <span aria-hidden="true" className="pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-[16px] text-ink-muted">
        @
      </span>
      <TextInput
        id={id}
        data-autofocus
        value={value}
        onChange={(event) => onChange(event.target.value)}
        autoComplete="off"
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
        maxLength={25}
        aria-invalid={invalid || undefined}
        className="pl-9"
      />
    </div>
  );
}

/* ─── Add a friend ───────────────────────────────────────────────────────── */

export function AddFriendSheet({
  open,
  onClose,
  value,
  onChange,
  onSend,
}: {
  open: boolean;
  onClose: () => void;
  value: string;
  onChange: (value: string) => void;
  /** Sends the request; answers the sentence to show when it was refused. */
  onSend: () => Promise<string | null>;
}) {
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    const refused = await onSend();
    setBusy(false);
    setError(refused);
  };
  const close = () => {
    setError(null);
    onClose();
  };
  return (
    <Sheet
      open={open}
      onClose={close}
      title="Add a friend"
      description="Add someone by their nick. Only nicks are ever shown, and comparing charts needs a yes from both of you."
      footer={
        <Button type="submit" form="add-friend" disabled={busy || value.trim().replace(/^@/, '').length < 3}>
          {busy ? 'Sending' : 'Send request'}
        </Button>
      }
    >
      <form id="add-friend" onSubmit={submit} noValidate>
        <Field label="Their nick" htmlFor="add-friend-nick" error={error ?? undefined} hint={NICK_HINT}>
          <NickInput
            id="add-friend-nick"
            value={value}
            invalid={!!error}
            onChange={(next) => {
              onChange(next);
              setError(null);
            }}
          />
        </Field>
      </form>
    </Sheet>
  );
}

/* ─── Your nick ──────────────────────────────────────────────────────────── */

function NickForm({ current, onSave }: { current: string; onSave: (nick: string) => Promise<string | null> }) {
  const [value, setValue] = useState(current);
  const [error, setError] = useState<string | null>(null);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setError(await onSave(value.trim().replace(/^@/, '')));
  };
  return (
    <form id="nick-form" onSubmit={submit} noValidate>
      <Field label="Nick" htmlFor="nick-input" error={error ?? undefined} hint={NICK_HINT}>
        <NickInput
          id="nick-input"
          value={value}
          invalid={!!error}
          onChange={(next) => {
            setValue(next);
            setError(null);
          }}
        />
      </Field>
    </form>
  );
}

export function NickSheet({ open, onClose, current, onSave }: { open: boolean; onClose: () => void; current: string; onSave: (nick: string) => Promise<string | null> }) {
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title="Your nick"
      description="Your nick is what friends see. Your email stays private."
      footer={
        <Button type="submit" form="nick-form">
          Save nick
        </Button>
      }
    >
      <NickForm current={current} onSave={onSave} />
    </Sheet>
  );
}

/* ─── About you ──────────────────────────────────────────────────────────── */

type AboutPatch = Pick<SocialProfile, 'headline' | 'aboutMe' | 'whoToMeet'>;

function AboutForm({ profile, onSave }: { profile: SocialProfile; onSave: (patch: AboutPatch) => void }) {
  const [headline, setHeadline] = useState(profile.headline ?? '');
  const [aboutMe, setAboutMe] = useState(profile.aboutMe ?? '');
  const [whoToMeet, setWhoToMeet] = useState(profile.whoToMeet ?? '');
  return (
    <form
      id="about-form"
      className="flex flex-col gap-6"
      onSubmit={(event) => {
        event.preventDefault();
        onSave({ headline, aboutMe, whoToMeet });
      }}
    >
      <Field label="Headline" htmlFor="about-headline" hint="One line under your name.">
        <TextInput id="about-headline" data-autofocus value={headline} maxLength={120} onChange={(event) => setHeadline(event.target.value)} />
      </Field>
      <Field label="About me" htmlFor="about-me">
        <TextArea id="about-me" value={aboutMe} maxLength={2000} rows={4} placeholder="Tell your friends who you are…" onChange={(event) => setAboutMe(event.target.value)} />
      </Field>
      <Field label="Who I’d like to meet" htmlFor="about-meet">
        <TextArea id="about-meet" value={whoToMeet} maxLength={1000} rows={3} placeholder="Kindred spirits, fellow travelers…" onChange={(event) => setWhoToMeet(event.target.value)} />
      </Field>
    </form>
  );
}

export function AboutSheet({ open, onClose, profile, onSave }: { open: boolean; onClose: () => void; profile: SocialProfile; onSave: (patch: AboutPatch) => void }) {
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title="About you"
      footer={
        <Button type="submit" form="about-form">
          Save
        </Button>
      }
    >
      <AboutForm profile={profile} onSave={onSave} />
    </Sheet>
  );
}

/* ─── Interests: one question at a time ──────────────────────────────────── */

type Interests = NonNullable<SocialProfile['interests']>;

function InterestsFlow({ interests, onSave, start }: { interests: Interests; onSave: (next: Interests) => void; start: number }) {
  const [values, setValues] = useState<Interests>(() => ({ ...interests }));
  const [index, setIndex] = useState(start);
  const steps: StepDef[] = INTEREST_QUESTIONS.map(({ key, label, question }) => ({
    id: key,
    title: question,
    content: (
      <Field label={label} htmlFor={`interest-${key}`} hint="Optional. Leave it empty to skip.">
        <TextInput
          id={`interest-${key}`}
          data-autofocus
          value={values[key] ?? ''}
          maxLength={500}
          onChange={(event) => setValues((prev) => ({ ...prev, [key]: event.target.value }))}
        />
      </Field>
    ),
  }));
  return (
    <Stepper
      steps={steps}
      index={index}
      onBack={() => setIndex((i) => Math.max(0, i - 1))}
      onContinue={() => (index < steps.length - 1 ? setIndex(index + 1) : onSave(values))}
      finishLabel="Save interests"
      // TODO(redesign): the Stepper keeps its aside column even without an aside; inside a sheet that squeezes the steps.
      className="lg:grid-cols-1!"
    />
  );
}

export function InterestsSheet({ open, onClose, interests, onSave, start = 0 }: { open: boolean; onClose: () => void; interests: Interests; onSave: (next: Interests) => void; start?: number }) {
  return (
    <Sheet open={open} onClose={onClose} title="What you’re into">
      <InterestsFlow interests={interests} onSave={onSave} start={start} />
    </Sheet>
  );
}

/* ─── Profile frequency ──────────────────────────────────────────────────── */

function FrequencyForm({ value, options, onSave }: { value: string; options: string[]; onSave: (frequency: string) => void }) {
  const [choice, setChoice] = useState(value || 'none');
  return (
    <form
      id="frequency-form"
      onSubmit={(event) => {
        event.preventDefault();
        onSave(choice === 'none' ? '' : choice);
      }}
    >
      <ChoiceCards
        label="Profile frequency"
        columns={3}
        value={choice}
        onChange={setChoice}
        options={[...options.map((f) => ({ value: f, title: f })), { value: 'none', title: 'None' }]}
      />
    </form>
  );
}

export function FrequencySheet({ open, onClose, value, options, onSave }: { open: boolean; onClose: () => void; value: string; options: string[]; onSave: (frequency: string) => void }) {
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title="Your frequency"
      footer={
        <Button type="submit" form="frequency-form">
          Save
        </Button>
      }
    >
      <FrequencyForm value={value} options={options} onSave={onSave} />
    </Sheet>
  );
}

/* ─── Ending a friendship ────────────────────────────────────────────────── */

export function RemoveFriendSheet({ open, onClose, nick, onRemove }: { open: boolean; onClose: () => void; nick: string; onRemove: () => void }) {
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title={`Remove ${nick}?`}
      footer={
        <>
          <Button variant="text" onClick={onClose}>
            Keep {nick}
          </Button>
          <Button variant="danger" icon="trash" onClick={onRemove}>
            Remove
          </Button>
        </>
      }
    >
      <p className="text-[17px] leading-relaxed text-ink-2">{nick} leaves your friends and your Top 8. You can add each other again later.</p>
    </Sheet>
  );
}

/* ─── The notice: what just happened, for a few seconds ──────────────────── */

export function Notice({ text, onDismiss }: { text: string | null; onDismiss: () => void }) {
  useEffect(() => {
    if (!text) return;
    const timer = window.setTimeout(onDismiss, 8000);
    return () => window.clearTimeout(timer);
  }, [text, onDismiss]);
  return (
    <div aria-live="polite" role="status" className="pointer-events-none fixed inset-x-0 top-[calc(76px+env(safe-area-inset-top))] z-[90] flex justify-center px-4 lg:left-[276px]">
      {text && (
        <div className="pointer-events-auto flex max-w-[560px] items-start gap-3 rounded-[18px] border border-line bg-vellum py-2.5 pl-5 pr-2 shadow-pop">
          <p className="py-2 text-[15px] leading-snug text-ink">{text}</p>
          <IconButton icon="close" label="Dismiss" size="sm" onClick={onDismiss} />
        </div>
      )}
    </div>
  );
}

/** A row heading with its edit action, for the blocks of "Your page". */
export function BlockHead({ title, action }: { title: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex min-h-11 items-center justify-between gap-4">
      <h3 className="font-display text-[22px] leading-tight text-ink md:text-[24px]">{title}</h3>
      {action}
    </div>
  );
}
