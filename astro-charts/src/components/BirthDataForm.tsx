import { useState } from 'react';
import type { StoredBirthData } from '../utils/birthData';
import {
  EARLIEST_BIRTH_DATE,
  checkBirthForm,
  localDateString,
  toBirthData,
  type BirthFormErrors,
  type BirthFormField,
  type BirthFormValues,
} from '../utils/birth-form';
import { formatUtcOffset, timeZoneAt, utcOffsetHours } from '../utils/birth-timezone';
import { Button, ChoiceCards, DateWheels, Field, Icon, PlaceSearch, Stepper, Switch, TextInput, TimeWheels, formatLongDate, type StepDef } from '../redesign/ui';

interface BirthDataFormProps {
  onSubmit: (data: StoredBirthData, known: { time: boolean }) => Promise<void> | void;
  /** Saved birth data to edit. Without it the form starts empty. */
  initial?: StoredBirthData | null;
  /** The last step's button ("Create my chart", "Save changes"). */
  finishLabel?: string;
  /** The live summary beside the steps on wide screens (off inside a sheet). */
  showSummary?: boolean;
  /** Only the birth: the day, the time and the place, and not where they live now. */
  birthOnly?: boolean;
  /** Whose birth it is, when it is not the visitor's own ("Ana"). */
  whose?: string;
}

const EMPTY: BirthFormValues = {
  date: '',
  time: '12:00',
  place: '',
  latitude: null,
  longitude: null,
  livesAtBirthplace: true,
  currentPlace: '',
  currentLatitude: null,
  currentLongitude: null,
};

/** The wheels need a starting day; thirty years ago, mid-year, is close for most people. */
const startingDate = () => `${new Date().getFullYear() - 30}-06-15`;

function fromStored(saved?: StoredBirthData | null): BirthFormValues {
  if (!saved) return { ...EMPTY, date: startingDate() };
  const livesThere = !saved.currentLocation || saved.currentLocation === saved.location;
  return {
    date: saved.date,
    time: saved.time,
    place: saved.location,
    latitude: saved.latitude,
    longitude: saved.longitude,
    livesAtBirthplace: livesThere,
    currentPlace: livesThere ? '' : saved.currentLocation,
    currentLatitude: livesThere ? null : saved.currentLatitude,
    currentLongitude: livesThere ? null : saved.currentLongitude,
  };
}

// "52.2297°N, 21.0122°E"
function formatCoords(lat: number, lon: number): string {
  return `${Math.abs(lat).toFixed(4)}°${lat < 0 ? 'S' : 'N'}, ${Math.abs(lon).toFixed(4)}°${lon < 0 ? 'W' : 'E'}`;
}

const parseCoord = (text: string): number | null => (text.trim() === '' || Number.isNaN(Number(text)) ? null : Number(text));

/** Latitude and longitude typed by hand, for a town the search cannot find. */
function CoordinateInputs({ idPrefix, latitude, longitude, onChange }: { idPrefix: string; latitude: number | null; longitude: number | null; onChange: (latitude: number | null, longitude: number | null) => void }) {
  return (
    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
      <Field label="Latitude" htmlFor={`${idPrefix}-lat`} hint="From −90 (south) to 90 (north)">
        <TextInput id={`${idPrefix}-lat`} type="number" inputMode="decimal" step="0.0001" min="-90" max="90" placeholder="51.1534" value={latitude ?? ''} onChange={(e) => onChange(parseCoord(e.target.value), longitude)} />
      </Field>
      <Field label="Longitude" htmlFor={`${idPrefix}-lng`} hint="From −180 (west) to 180 (east)">
        <TextInput id={`${idPrefix}-lng`} type="number" inputMode="decimal" step="0.0001" min="-180" max="180" placeholder="15.0106" value={longitude ?? ''} onChange={(e) => onChange(latitude, parseCoord(e.target.value))} />
      </Field>
    </div>
  );
}

function Found({ children }: { children: React.ReactNode }) {
  return (
    <p className="flex items-center gap-2 text-[15px] font-medium text-violet-ink">
      <Icon name="check" size={18} />
      {children}
    </p>
  );
}

const STEP_FIELD: BirthFormField[] = ['date', 'time', 'place', 'currentPlace'];

/**
 * Birth data in four short steps, in the order a chart needs them: the day,
 * the time, the birthplace and where you live now. Each step checks only its
 * own answer; Back keeps everything entered.
 */
export function BirthDataForm({ onSubmit, initial, finishLabel = 'Create my chart', showSummary = true, birthOnly = false, whose }: BirthDataFormProps) {
  const [values, setValues] = useState<BirthFormValues>(() => fromStored(initial));
  const [errors, setErrors] = useState<BirthFormErrors>({});
  const [step, setStep] = useState(0);
  const [timeUnknown, setTimeUnknown] = useState(false);
  const [birthByHand, setBirthByHand] = useState(false);
  const [currentByHand, setCurrentByHand] = useState(false);
  const [saving, setSaving] = useState(false);

  const today = localDateString(new Date());

  const change = (patch: Partial<BirthFormValues>, field: BirthFormField) => {
    setValues((previous) => ({ ...previous, ...patch }));
    setErrors((previous) => (previous[field] ? { ...previous, [field]: undefined } : previous));
  };

  // What the chosen birthplace settles without being asked: its time zone and,
  // once the day and time are in, how far its clock stood from UTC then.
  const birthZone = values.latitude !== null && values.longitude !== null ? timeZoneAt(values.latitude, values.longitude) : null;
  const birthOffset = birthZone && values.date && values.time ? utcOffsetHours(birthZone, values.date, values.time) : null;
  const birthClock = birthZone && (birthOffset === null ? birthZone : `${birthZone}, ${formatUtcOffset(birthOffset)}`);

  const onContinue = async () => {
    const found = checkBirthForm(values, today);
    const field = STEP_FIELD[step];
    if (step < steps.length - 1) {
      if (found[field]) {
        setErrors({ [field]: found[field] });
        return;
      }
      setErrors({});
      setStep(step + 1);
      return;
    }
    // Last step: everything must hold. Go back to the first step with a problem.
    const firstBad = STEP_FIELD.findIndex((f) => found[f]);
    if (firstBad !== -1) {
      setErrors(found);
      setStep(firstBad);
      return;
    }
    setSaving(true);
    try {
      await onSubmit(toBirthData(values), { time: !timeUnknown });
    } finally {
      setSaving(false);
    }
  };

  const all: StepDef[] = [
    {
      id: 'date',
      title: whose ? `When was ${whose} born?` : 'When were you born?',
      error: errors.date,
      content: (
        <div className="flex flex-col gap-4">
          <p className="font-display text-[30px] leading-tight text-ink md:text-[36px]" aria-live="polite">{formatLongDate(values.date)}</p>
          <div className="max-w-[460px]" data-autofocus tabIndex={-1}>
            <DateWheels value={values.date} maxDate={today} minYear={Number(EARLIEST_BIRTH_DATE.slice(0, 4))} onChange={(date) => change({ date }, 'date')} />
          </div>
        </div>
      ),
    },
    {
      id: 'time',
      title: whose ? `What time was ${whose} born?` : 'What time were you born?',
      description: 'Without a time, a noon chart is drawn and house readings are approximate.',
      error: errors.time,
      content: (
        <div className="flex flex-col gap-5">
          <p className="font-display text-[30px] tabular-nums leading-tight text-ink md:text-[36px]" aria-live="polite">{timeUnknown ? 'Time not known' : values.time}</p>
          <div className="max-w-[320px]" data-autofocus tabIndex={-1}>
            <TimeWheels value={values.time} disabled={timeUnknown} onChange={(time) => change({ time }, 'time')} />
          </div>
          <Switch
            className="max-w-[460px]"
            checked={timeUnknown}
            onChange={(unknown) => {
              setTimeUnknown(unknown);
              if (unknown) change({ time: '12:00' }, 'time');
            }}
            label={whose ? 'I don’t know the time' : 'I don’t know my birth time'}
          />
        </div>
      ),
    },
    {
      id: 'place',
      title: whose ? `Where was ${whose} born?` : 'Where were you born?',
      error: errors.place,
      content: (
        <div className="flex max-w-[560px] flex-col gap-4">
          <Field label="Birthplace" htmlFor="bf-place">
            <PlaceSearch
              id="bf-place"
              value={values.place}
              invalid={!!errors.place}
              placeholder="Kraków, Lagos, Osaka…"
              // A new name is a new place: the old one's position goes, unless it was typed in by hand.
              onType={(text) => change(birthByHand ? { place: text } : { place: text, latitude: null, longitude: null }, 'place')}
              onPick={(place) => change({ place: place.name, latitude: place.latitude, longitude: place.longitude }, 'place')}
            />
          </Field>
          {birthClock && !errors.place && <Found>{birthClock}</Found>}
          <Button variant="text" size="sm" onClick={() => setBirthByHand(!birthByHand)} className="self-start">
            {birthByHand ? 'Hide the coordinates' : 'Town not in the list? Enter its coordinates'}
          </Button>
          {birthByHand && (
            <CoordinateInputs idPrefix="bf-birth" latitude={values.latitude} longitude={values.longitude} onChange={(latitude, longitude) => change({ latitude, longitude }, 'place')} />
          )}
        </div>
      ),
    },
    {
      id: 'now',
      title: 'Where do you live now?',
      error: errors.currentPlace,
      content: (
        <div className="flex max-w-[560px] flex-col gap-5">
          <ChoiceCards
            label="Where do you live now?"
            value={values.livesAtBirthplace ? 'same' : 'elsewhere'}
            onChange={(choice) => change({ livesAtBirthplace: choice === 'same' }, 'currentPlace')}
            options={[
              { value: 'same', title: 'Where I was born', description: values.place || 'Your birthplace' },
              { value: 'elsewhere', title: 'Somewhere else', description: 'Choose your city' },
            ]}
          />
          {!values.livesAtBirthplace && (
            <div className="flex flex-col gap-4">
              <Field label="Current city" htmlFor="bf-current">
                <PlaceSearch
                  id="bf-current"
                  value={values.currentPlace}
                  invalid={!!errors.currentPlace}
                  placeholder="Lisbon, Toronto, Seoul…"
                  autoFocus
                  onType={(text) => change(currentByHand ? { currentPlace: text } : { currentPlace: text, currentLatitude: null, currentLongitude: null }, 'currentPlace')}
                  onPick={(place) => change({ currentPlace: place.name, currentLatitude: place.latitude, currentLongitude: place.longitude }, 'currentPlace')}
                />
              </Field>
              {values.currentLatitude !== null && values.currentLongitude !== null && !errors.currentPlace && <Found>{formatCoords(values.currentLatitude, values.currentLongitude)}</Found>}
              <Button variant="text" size="sm" onClick={() => setCurrentByHand(!currentByHand)} className="self-start">
                {currentByHand ? 'Hide the coordinates' : 'City not in the list? Enter its coordinates'}
              </Button>
              {currentByHand && (
                <CoordinateInputs
                  idPrefix="bf-cur"
                  latitude={values.currentLatitude}
                  longitude={values.currentLongitude}
                  onChange={(currentLatitude, currentLongitude) => change({ currentLatitude, currentLongitude }, 'currentPlace')}
                />
              )}
            </div>
          )}
        </div>
      ),
    },
  ];

  const steps = birthOnly ? all.filter((one) => one.id !== 'now') : all;

  const summary = [
    { label: 'Born', value: formatLongDate(values.date) || 'Not chosen yet', done: step > 0 },
    { label: 'At', value: timeUnknown ? 'Time not known (noon)' : values.time, done: step > 1 },
    { label: 'In', value: values.place && values.latitude !== null ? values.place : 'Not chosen yet', done: values.latitude !== null },
    !birthOnly && { label: 'Living in', value: values.livesAtBirthplace ? values.place || 'Your birthplace' : values.currentPlace || 'Not chosen yet', done: step > 2 && (values.livesAtBirthplace || values.currentLatitude !== null) },
  ].filter((row) => row !== false);

  return (
    <Stepper
      steps={steps}
      index={step}
      onBack={() => { setErrors({}); setStep((s) => Math.max(0, s - 1)); }}
      onContinue={onContinue}
      finishLabel={finishLabel}
      busy={saving}
      busyLabel="Drawing your chart…"
      aside={
        showSummary && <div className="hidden flex-col gap-4 rounded-[24px] bg-violet-wash p-6 lg:flex">
          <p className="font-display text-[22px] leading-tight text-ink">{whose ? `${whose}’s chart will be drawn for` : 'Your chart will be drawn for'}</p>
          <dl className="flex flex-col gap-3">
            {summary.map((row) => (
              <div key={row.label} className="flex flex-col gap-0.5">
                <dt className="text-[13px] font-semibold text-ink-muted">{row.label}</dt>
                <dd className={row.done ? 'text-[16px] font-semibold text-ink' : 'text-[16px] text-ink-2'}>{row.value}</dd>
              </div>
            ))}
          </dl>
          {birthClock && <p className="text-[14px] text-ink-muted">Clock at birth: {birthClock}</p>}
        </div>
      }
    />
  );
}
