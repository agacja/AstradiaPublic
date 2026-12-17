import { useEffect, useMemo, useState } from 'react';
import { chineseApi, dayLineApi, type ChineseDay, type DayLine } from '../../utils/api';
import { birthInstant, type StoredBirthData } from '../../utils/birthData';
import { dailyChallengePath } from './challenge';
import { useLocalDay } from '../../hooks/useLocalDay';
import { lunarDay } from '../../utils/wellbeing';
import type { TabType } from '../../redesign/shell/nav';
import { Button, Icon, Page, PageHeader, Panel } from '../../redesign/ui';
import { BirthDataForm } from '../BirthDataForm';
import { DAY_GRID, SPAN, DayHeading } from './DayLayout';
import { TAB_PATH, WIDGETS, retryReading, type DayData, type Load, type WidgetId } from './catalogue';
import { WidgetFace } from './faces';
import { AdviceSheet } from './AdviceSheet';
import { LineSheet } from './LineSheet';

/** Where a day begins for someone without a chart: the four questions, on the page itself. */
export function DayStart({ onSubmit }: { onSubmit: (data: StoredBirthData) => Promise<void> | void }) {
  return (
    <Page className="max-w-[800px] gap-6 pb-0 md:gap-8">
      <PageHeader title="Your first reading" lead="Enter your birth details to see how today’s sky connects to your chart. You can skip the exact time." />
      <Panel data-settle>
        <BirthDataForm onSubmit={onSubmit} finishLabel="Show me my day" />
      </Panel>
    </Page>
  );
}

/** The widgets that need no account: what they read is open to anyone. */
const OPEN_WIDGETS: WidgetId[] = ['line', 'dos', 'challenge', 'moon', 'body', 'chinese'];

/**
 * Your day without an account: the sentence of the day and the readings that
 * are open to everyone, with the way to keep them.
 */
export function GuestDay({ birthData, onNavigate, onSignIn, onReflect, onChallenge }: { onChallenge: () => void; birthData: StoredBirthData; onNavigate: (tab: TabType) => void; onSignIn: () => void; onReflect: (line: DayLine) => void }) {
  const today = useLocalDay();
  const [line, setLine] = useState<Load<DayLine>>(null);
  const [chinese, setChinese] = useState<Load<ChineseDay>>(null);
  const [attempt, setAttempt] = useState(0);
  const [reading, setReading] = useState(false);
  const [advising, setAdvising] = useState(false);
  const lunar = useMemo(() => lunarDay(today), [today]);

  useEffect(() => {
    let live = true;
    const { date, time, timezoneOffset, latitude, longitude } = birthData;
    const born = birthInstant({ date, time, timezoneOffset });
    // One reading at a time, as on a member's page.
    (async () => {
      try {
        const answer = await dayLineApi.lines(born, latitude, longitude, today, -new Date().getTimezoneOffset());
        if (live) setLine(answer.days[0] ?? 'failed');
      } catch {
        if (live) setLine('failed');
      }
      if (!live) return;
      try {
        const answer = await chineseApi.reading(born, latitude, longitude, timezoneOffset, today);
        if (live) setChinese(answer.today);
      } catch {
        if (live) setChinese('failed');
      }
    })();
    return () => {
      live = false;
    };
  }, [birthData, today, attempt]);

  const retry = () => {
    setLine(null);
    setChinese(null);
    setAttempt(n => n + 1);
  };

  const data: DayData = { today, birth: birthData, line, days: null, day: null, kabbalah: null, body: null, chinese, lunar, subscribed: false, settled: false, retry };

  return (
    <Page className="gap-5 pb-0 md:gap-7">
      <DayHeading today={today} />
      <div className="@container">
        <div role="list" aria-label="Your day" className={DAY_GRID}>
          {OPEN_WIDGETS.map((id) => {
            const widget = WIDGETS[id];
            const faceId = `your-day-${id}`;
            return (
              <div key={id} role="listitem" className={`group relative min-w-0 rounded-[24px] ${SPAN[widget.size]}`}>
                <a
                  // The calendar the Moon opens for a member needs an account.
                  href={id === 'challenge' ? dailyChallengePath : TAB_PATH[id === 'moon' ? 'personal' : widget.tab]}
                  aria-label={widget.name}
                  aria-describedby={faceId}
                  onClick={(event) => {
                    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
                    event.preventDefault();
                    if (retryReading(id, line)) return retry();
                    if (id === 'line') setReading(line !== null && line !== 'failed');
                    else if (id === 'challenge') onChallenge();
                    else if (id === 'dos') setAdvising(line !== null && line !== 'failed' && Boolean(line.dos));
                    else onNavigate(id === 'moon' ? 'personal' : widget.tab);
                  }}
                  className="absolute inset-0 z-0 rounded-[24px] focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-violet"
                />
                <div className="pointer-events-none relative z-[1] h-full">
                  <WidgetFace id={id} data={data} faceId={faceId} />
                </div>
              </div>
            );
          })}
          <div role="listitem" className="col-span-2">
            <button
              type="button"
              onClick={() => onNavigate('personal')}
              className="flex h-full w-full items-center justify-between gap-3 rounded-[22px] border border-line bg-violet-wash p-5 text-left text-violet-ink transition-colors hover:border-violet"
            >
              <Icon name="natal" size={32} />
              <span className="flex-1 font-display text-[24px] leading-tight text-ink">See my birth chart</span>
              <Icon name="arrowUpRight" size={20} />
            </button>
          </div>
        </div>
      </div>
      <Panel data-settle className="flex flex-wrap items-center justify-between gap-5 md:p-7">
        <div className="flex flex-col gap-1">
          <h2 className="font-display text-[27px] leading-tight text-ink md:text-[32px]">Save your chart</h2>
          <p className="text-[16px] leading-relaxed text-ink-2">Use a free account to open your chart on another device and add friends.</p>
        </div>
        <Button icon="user" onClick={onSignIn}>Sign in or join free</Button>
      </Panel>
      {line && line !== 'failed' && <LineSheet canJournal={false} onReflect={onReflect} line={line} open={reading} onClose={() => setReading(false)} />}
      {line && line !== 'failed' && line.dos && <AdviceSheet canJournal={false} onReflect={onReflect} line={line} open={advising} onClose={() => setAdvising(false)} />}
    </Page>
  );
}
