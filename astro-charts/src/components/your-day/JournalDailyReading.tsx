import { useEffect, useState } from 'react';
import { Button, Label } from '../../redesign/ui';
import { dayLineApi, type DayLine } from '../../utils/api';
import { birthInstant, type StoredBirthData } from '../../utils/birthData';
import { localNoon } from '../../utils/wellbeing';

export function JournalDailyReading({ date, line, birth }: { date: string; line?: DayLine; birth: StoredBirthData | null }) {
  // Usually the reader has just opened the sheet, so its original words are
  // immediately available. A reload or sign-in only carries the date.
  const [restored, setRestored] = useState<{ birth: StoredBirthData; date: string; value: DayLine | 'failed' } | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (line || !birth) return;
    let active = true;
    dayLineApi.lines(birthInstant(birth), birth.latitude, birth.longitude, date, -localNoon(date).getTimezoneOffset())
      .then(({ days }) => { if (active) setRestored({ birth, date, value: days.find((day) => day.date === date) ?? 'failed' }); })
      .catch(() => { if (active) setRestored({ birth, date, value: 'failed' }); });
    return () => { active = false; };
  }, [line, birth, date, attempt]);

  const reading = line ?? (restored?.birth === birth && restored?.date === date ? restored.value : null);
  return (
    <section aria-label="Your daily reading" className="flex flex-col items-start gap-2 rounded-[20px] bg-violet-wash p-5">
      <Label>Your daily reading</Label>
      {reading && reading !== 'failed' ? (
        <>
          <p className="font-display text-[22px] leading-snug text-ink">{reading.line}</p>
          <p className="text-[15px] font-semibold text-ink">{reading.why}</p>
          <p className="max-w-[60ch] text-[16px] leading-relaxed text-ink-2">{reading.reading}</p>
        </>
      ) : reading === 'failed' ? (
        <>
          <p role="status">Your daily reading couldn't be loaded.</p>
          <Button variant="text" size="sm" onClick={() => { setRestored(null); setAttempt((previous) => previous + 1); }}>Retry reading</Button>
        </>
      ) : (
        <p role="status">{birth ? 'Loading your daily reading…' : 'Add your birth details to see your daily reading here.'}</p>
      )}
    </section>
  );
}
