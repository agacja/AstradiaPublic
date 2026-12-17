import { useState } from 'react';
import './personal-chart.css';
import { threeSignsReading, threeSignsTitle } from '../utils/natal-reading';
import { ShareButton } from './ShareButton';
import { BirthDataForm } from './BirthDataForm';
import { NatalChartWheel, MoneyHousesCard } from './NatalChartWheel';
import { TransitTracker } from './TransitTracker';
import { WeightedOutlook } from './WeightedOutlook';
import { CryptoComparison } from './CryptoComparison';
import { UpgradeCard } from './UpgradeCard';
import { DailyAudioBriefing } from './DailyAudioBriefing';
import { BirthTotemCard } from './BirthTotemCard';
import { SignGlyph } from './ui/Glyph';
import { getSignFromLongitude, type NatalChart } from '../utils/astrology';
import type { StoredBirthData } from '../utils/birthData';
import { Button, Page, PageHeader, Panel, Section, Segmented, Sheet, cn, formatLongDate } from '../redesign/ui';

interface PersonalChartSectionProps {
  userChart: NatalChart | null;
  userBirthData: StoredBirthData | null;
  onSubmit: (data: StoredBirthData) => Promise<void> | void;
  onReset: () => void;
  allowAssetComparison?: boolean;
  allowAudioBriefings?: boolean;
  allowTransitReadings?: boolean;
  onUpgrade?: () => void;
  /** Opens the Native American page, from the birth totem. */
  onOpenWheel?: () => void;
  guest?: boolean;
}

/** "1994-03-21" → "Mar 21, 1994" (the wheel's centre line). */
function shortBirthDate(iso: string | undefined): string {
  if (!iso) return '';
  const [y, m, d] = iso.split('-').map(Number);
  if (!y || !m || !d) return iso;
  return new Date(y, m - 1, d).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });
}

/**
 * "Natal chart": the member's big three, today's briefing, the wheel beside
 * the live sky, and the week's outlook. Without birth data it is the
 * four-step birth form. App owns the chart state and persistence.
 */
export function PersonalChartSection({ userChart, userBirthData, onSubmit, onReset, allowAssetComparison = true, allowAudioBriefings = false, allowTransitReadings = false, onUpgrade, onOpenWheel, guest = false }: PersonalChartSectionProps) {
  const [view, setView] = useState<'chart' | 'comparison'>('chart');
  const [editing, setEditing] = useState(false);

  const startOver = () => {
    setEditing(false);
    setView('chart');
    onReset();
  };

  if (!userChart) {
    return (
      <Page className="max-w-[800px] gap-6 md:gap-8">
        <PageHeader
          title="Your natal chart"
          lead="Four short questions, then your chart is drawn."
        />
        <Panel data-settle>
          <BirthDataForm onSubmit={onSubmit} />
        </Panel>
      </Page>
    );
  }

  const rising = getSignFromLongitude(userChart.ascendant);
  const placements = [
    { label: 'Sun', point: userChart.sun },
    { label: 'Moon', point: userChart.moon },
    { label: 'Rising', point: rising },
  ];
  const signs = { sun: userChart.sun.sign, moon: userChart.moon.sign, rising: rising.sign };
  const currentPlace = userBirthData?.currentLocation;
  const born = userBirthData ? `Born ${formatLongDate(userBirthData.date)} at ${userBirthData.time} in ${userBirthData.location}.` : '';
  const living = currentPlace && currentPlace !== userBirthData?.location ? `Living in ${currentPlace}.` : '';

  const showChart = view === 'chart' || !allowAssetComparison;
  return (
    <Page className="@container/natal gap-5 md:gap-7">
      <div className={cn('grid items-start gap-5', !guest && allowAudioBriefings && '@min-[40rem]/natal:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]')}>
        <header data-settle className="@container flex min-w-0 flex-col gap-3 @min-[25rem]/natal:gap-4">
          <h1 className="font-display text-[34px] leading-[1.06] text-ink @min-[26rem]:text-[42px]">Your natal chart</h1>
          <dl className="grid grid-cols-3 divide-x divide-line border-y border-line py-3">
            {placements.map(({ label, point }) => (
              <div key={label} className="flex flex-col items-center gap-1">
                <dt className="flex items-center gap-1.5 text-[14px] font-medium text-violet-ink">
                  <SignGlyph sign={point.sign} size={16} title="" />{label}
                </dt>
                <dd className="flex flex-col items-center">
                  <span className="font-display text-[17px] leading-snug text-ink @min-[21rem]:text-[20px] @min-[26rem]:text-[24px]">{point.sign}</span>
                  <span className="text-[14px] tabular-nums text-ink-2">{point.degree}° {String(point.minute).padStart(2, '0')}′</span>
                </dd>
              </div>
            ))}
          </dl>
          {born && <p className="max-w-[60ch] text-[15px] leading-relaxed text-ink-2">{born}{living && <> <span className="inline-block">{living}</span></>}</p>}
          <div className="flex flex-wrap gap-2">
            <Button className="px-3.5" variant="quiet" icon="edit" onClick={() => setEditing(true)}>
              Edit birth details
            </Button>
            <ShareButton className="px-3.5" variant="quiet" label="Share" card={{ over: 'My three signs', title: threeSignsTitle(signs), under: threeSignsReading(signs).at(-1)?.body ?? '' }} name="astradia-three-signs" />
          </div>
        </header>

        {!guest && (
          <div data-settle className="min-w-0 empty:hidden">
            {allowAudioBriefings ? (
              <DailyAudioBriefing profileKey={JSON.stringify(userBirthData)} />
            ) : (
              <UpgradeCard onUpgrade={onUpgrade} title="Your day as a voice briefing">
                A short reading of your day, read aloud. Part of Pro.
              </UpgradeCard>
            )}
          </div>
        )}
      </div>

      <div data-settle className="flex min-w-0 flex-col gap-5">
        <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-1">
          <Segmented
            label="Chart view"
            value={view}
            onChange={(next) => {
              if (next === 'comparison' && !allowAssetComparison) {
                onUpgrade?.();
                return;
              }
              setView(next);
            }}
            options={[
              { value: 'chart', label: 'My chart' },
              { value: 'comparison', label: allowAssetComparison ? 'Compare crypto' : 'Compare crypto · Markets' },
            ]}
            className="natal-view"
          />
          {showChart && (
            <nav aria-label="Jump to chart section" className="natal-links flex flex-wrap gap-x-5 text-[15px] font-medium text-violet-ink">
              <a href="#natal-transits">Transits</a>
              <a href="#natal-houses">Money houses</a>
              {!guest && allowTransitReadings && <a href="#natal-outlook">Outlook</a>}
            </nav>
          )}
        </div>

        {showChart ? (
          <>
            <section aria-label="Chart and transits" className="grid grid-cols-1 items-start gap-5 @min-[52rem]/natal:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]">
              <div className="flex min-w-0 flex-col gap-5">
                <NatalChartWheel
                  chart={userChart}
                  className="personal-wheel"
                  title="At birth"
                  centerLabel="You"
                  centerSub={shortBirthDate(userBirthData?.date) || undefined}
                  highlightMoneyHouses
                  showMoneyHouses={false}
                  showPositions
                  showBigThree={false}
                />
                <div id="natal-houses" tabIndex={-1} className="scroll-mt-24">
                  <MoneyHousesCard chart={userChart} />
                </div>
                {userBirthData && <BirthTotemCard key={`${userBirthData.date} ${userBirthData.time} ${userBirthData.timezoneOffset}`} birthData={userBirthData} onOpenWheel={onOpenWheel} />}
              </div>
              <div id="natal-transits" tabIndex={-1} className="flex min-w-0 scroll-mt-24 flex-col gap-5">
                <TransitTracker
                  natalChart={userChart}
                  title="Your Chart"
                  currentLatitude={userBirthData?.currentLatitude}
                  currentLongitude={userBirthData?.currentLongitude}
                  assetType="personal"
                  allowInterpretations={allowTransitReadings}
                  showMarketConditions={allowTransitReadings}
                  showDailyOutlook={!guest}
                  fetchPersonalScores={!guest}
                  heading="Today’s transits"
                />
                {!allowTransitReadings && (
                  <UpgradeCard onUpgrade={onUpgrade} title="What do these transits mean for you?">
                    Pro explains each aspect in your chart, how it affects your houses and what changes as the planets move apart.
                  </UpgradeCard>
                )}
              </div>
            </section>

            {!guest && allowTransitReadings && (
              <div id="natal-outlook" tabIndex={-1} className="scroll-mt-24">
                <Section title="Behind today’s outlook">
                  <WeightedOutlook
                    natalChart={userChart}
                    title="Your Chart"
                    currentLatitude={userBirthData?.currentLatitude}
                    currentLongitude={userBirthData?.currentLongitude}
                    assetType="personal"
                  />
                </Section>
              </div>
            )}
          </>
        ) : (
          userBirthData && (
            <CryptoComparison
              userChart={userChart}
              userLocation={userBirthData.location}
              userCurrentLocation={userBirthData.currentLocation}
              inline={true}
              embedded
            />
          )
        )}
      </div>

      {!allowAssetComparison && (
        <UpgradeCard onUpgrade={onUpgrade} title="Compare your chart with each asset">
          How your birth chart fits each asset. Part of Markets.
        </UpgradeCard>
      )}

      <Sheet
        open={editing}
        onClose={() => setEditing(false)}
        title="Your birth details"
        size="lg"
        footer={
          <Button variant="text" icon="refresh" onClick={startOver} className="mr-auto">
            Clear and start over
          </Button>
        }
      >
        <BirthDataForm
          initial={userBirthData}
          showSummary={false}
          finishLabel="Save and redraw"
          onSubmit={async (data) => {
            await onSubmit(data);
            setEditing(false);
          }}
        />
      </Sheet>
    </Page>
  );
}
