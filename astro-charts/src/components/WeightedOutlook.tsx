import { useEffect, useState, useCallback } from 'react';
import {
  getPersonalizedFibonacciReport,
  CRYPTO_CHARTS,
  COMMODITY_CHARTS, getZodiacMode } from '../utils/astrology';
import type { NatalChart, PersonalizedFibonacciReport } from '../utils/astrology';
import { analysisApi } from '../utils/api';
import type { AssetType } from '../utils/api';
import { dayExplained, dayNet, daySides, type DayScores } from '../utils/day-outlook';
import { useAssetBotSignal } from '../hooks/useAssetBotSignal';
import { SignalSource } from './SignalSource';
import { signalTone } from '../utils/bot-signal';
import { Mark, Meter, Skeleton, cn, type MarkKind } from '../redesign/ui';

interface FinancialAnalysis {
  bullishScore: number;
  bearishScore: number;
  volatilityScore: number;
  netScore: number;
  outlook: 'bullish' | 'bearish' | 'neutral' | 'volatile';
}

interface WeightedOutlookProps {
  natalChart: NatalChart;
  title: string;
  currentLatitude?: number;
  currentLongitude?: number;
  assetType?: AssetType | 'stock' | 'index';
  // Pass the symbol for assets outside the local chart catalogue.
  assetSymbol?: string;
  assetBirthDate?: string;
  assetLatitude?: number;
  assetLongitude?: number;
  /** Italic note at the bottom of the card. Defaults to the Fibonacci trading advice for this chart. */
  note?: string;
  /** Show the compact Fibonacci signal row under the score bars (default true). */
  showFibonacci?: boolean;
  /** Render without the surrounding .astr-card chrome (the parent supplies the card). */
  bare?: boolean;
  className?: string;
}

/** The engine's advice strings carry Unicode planet glyphs; the design draws glyphs as SVG only. */
function stripGlyphs(s: string): string {
  return s.replace(/[\u2600-\u26FF]|\uFE0E|\uFE0F/g, '').replace(/\s{2,}/g, ' ').trim();
}

export function WeightedOutlook({
  natalChart,
  title,
  assetType = 'personal',
  assetSymbol,
  assetBirthDate,
  assetLatitude,
  assetLongitude,
  note,
  showFibonacci = true,
  bare = false,
  className,
}: WeightedOutlookProps) {
  const [fibReport, setFibReport] = useState<PersonalizedFibonacciReport | null>(null);
  const [previewAnalysis, setFinancialAnalysis] = useState<FinancialAnalysis | null>(null);
  const [isLoadingScores, setIsLoadingScores] = useState(false);
  const [lastUpdate, setLastUpdate] = useState<Date>(new Date());

  // Only the symbol goes to the server. Custom charts can also be named
  // by title when their birth data is supplied without a ticker.
  const custom = assetBirthDate && assetLatitude !== undefined && assetLongitude !== undefined;
  const symbol = assetType === 'personal' ? undefined : assetSymbol || (custom ? title :
    Object.entries({ ...CRYPTO_CHARTS, ...COMMODITY_CHARTS })
      .find(([key, data]) => key === title.toUpperCase() || data.name === title)?.[0]);
  const bot = useAssetBotSignal(symbol, assetType !== 'personal');
  const selected = bot.signal;
  const financialAnalysis: FinancialAnalysis | null = bot.authenticated
    ? selected?.bullish !== undefined && selected.bearish !== undefined ? {
      bullishScore: selected.bullish, bearishScore: selected.bearish,
      volatilityScore: selected.volatility ?? 0, netScore: selected.direction,
      outlook: signalTone(selected),
    } : null
    : previewAnalysis;

  // Fetch scores from batch endpoint
  const fetchScores = useCallback(async () => {
    if (bot.authenticated) return;
    setIsLoadingScores(true);
    try {
      const assetData = symbol ? { symbol } : null;
      if (!assetData && assetType !== 'personal') {
        console.warn(`[WeightedOutlook] Could not resolve birth data for "${title}"`);
        setIsLoadingScores(false);
        return;
      }

      // Get user birth data for personalized scoring
      let userBirthDate: string | undefined;
      let userLat: number | undefined;
      let userLng: number | undefined;
      try {
        const stored = localStorage.getItem('astrocharts_birth_data');
        if (stored) {
          const parsed = JSON.parse(stored);
          if (parsed.date && parsed.latitude !== undefined) {
            userBirthDate = parsed.time
              ? new Date(`${parsed.date}T${parsed.time}:00`).toISOString()
              : new Date(parsed.date).toISOString();
            userLat = parsed.latitude;
            userLng = parsed.longitude;
          }
        }
      } catch { /* no birth data */ }

      if (!assetData) {
        // Personal chart — use user as both user and asset
        if (!userBirthDate || userLat === undefined || userLng === undefined) {
          setIsLoadingScores(false);
          return;
        }
        // The server reads the account's saved birth data for this.
        const result = await analysisApi.calculateNatalTransitScoreBatch({
          assets: [{ symbol: 'PERSONAL' }],
          zodiac: getZodiacMode(),
        });
        if (result.success && result.results['PERSONAL']?.success) {
          const r = result.results['PERSONAL'];
          setFinancialAnalysis({
            bullishScore: r.bullishScore || 0,
            bearishScore: r.bearishScore || 0,
            volatilityScore: r.volatilityScore || 0,
            netScore: r.transitScore || 0,
            outlook: (r.outlook || 'neutral') as FinancialAnalysis['outlook'],
          });
        }
      } else {
        const result = await analysisApi.calculateNatalTransitScoreBatch({
          assets: [{ symbol: assetData.symbol }],
          zodiac: getZodiacMode(),
        });
        if (result.success && result.results[assetData.symbol]?.success) {
          const r = result.results[assetData.symbol];
          setFinancialAnalysis({
            bullishScore: r.bullishScore || 0,
            bearishScore: r.bearishScore || 0,
            volatilityScore: r.volatilityScore || 0,
            netScore: r.transitScore || 0,
            outlook: (r.outlook || 'neutral') as FinancialAnalysis['outlook'],
          });
        }
      }
    } catch (error) {
      console.error('Error fetching weighted scores:', error);
      setFinancialAnalysis({
        bullishScore: 0,
        bearishScore: 0,
        volatilityScore: 0,
        netScore: 0,
        outlook: 'neutral',
      });
    } finally {
      setIsLoadingScores(false);
    }
  }, [assetType, symbol, title, bot.authenticated]);

  useEffect(() => {
    const updateData = async () => {
      setLastUpdate(new Date());

      // Get Fibonacci analysis for display
      const fibAnalysis = getPersonalizedFibonacciReport(natalChart, title, new Date());
      setFibReport(fibAnalysis);

      // Fetch scores from batch endpoint
      await fetchScores();
    };

    updateData();

    // Update every minute
    const interval = setInterval(updateData, 60000);
    return () => clearInterval(interval);
  }, [natalChart, title, fetchScores]);

  const scores: DayScores | null = financialAnalysis && {
    bullish: financialAnalysis.bullishScore, bearish: financialAnalysis.bearishScore,
    volatility: financialAnalysis.volatilityScore, net: financialAnalysis.netScore, outlook: financialAnalysis.outlook,
  };
  // Without a bot's signal the server's scores are parts of a whole, and say so.
  const bars = !bot.authenticated && scores ? daySides(scores).map((side) => ({
    label: side.label, val: side.value, score: side.percent,
    tone: side.tone === 'bullish' ? 'gold' as const : side.tone === 'bearish' ? 'rose' as const : 'violet' as const,
    ink: side.tone === 'bullish' ? 'text-gold-ink' : side.tone === 'bearish' ? 'text-rose-ink' : 'text-violet-ink',
  })) : financialAnalysis ? [
    { label: 'Bullish', val: `+${Math.round(Math.abs(financialAnalysis.bullishScore))}`, score: financialAnalysis.bullishScore, tone: 'gold' as const, ink: 'text-gold-ink' },
    { label: 'Bearish', val: `−${Math.round(Math.abs(financialAnalysis.bearishScore))}`, score: financialAnalysis.bearishScore, tone: 'rose' as const, ink: 'text-rose-ink' },
    { label: 'Volatility', val: `${Math.round(Math.abs(financialAnalysis.volatilityScore))}`, score: financialAnalysis.volatilityScore, tone: 'violet' as const, ink: 'text-violet-ink' },
  ] : [];
  const barScale = bot.authenticated && financialAnalysis
    ? Math.max(1, Math.abs(financialAnalysis.bullishScore) + Math.abs(financialAnalysis.bearishScore) + Math.abs(financialAnalysis.volatilityScore)) : 100;
  const barPct = (score: number) => Math.max(0, Math.min(100, Math.round(Math.abs(score) / barScale * 100)));

  const fibTone = fibReport
    ? fibReport.overallSignal.includes('BULLISH') ? 'bullish' : fibReport.overallSignal.includes('BEARISH') ? 'bearish' : 'neutral'
    : 'neutral';
  const confluenceLabel = fibReport
    ? fibReport.confluenceCount >= 3 ? 'High' : fibReport.confluenceCount === 2 ? 'Medium' : 'Low'
    : '';
  const noteText = note ?? (fibReport ? stripGlyphs(fibReport.tradingAdvice) : '');
  const OUTLOOK_KIND: Record<FinancialAnalysis['outlook'], MarkKind> = { bullish: 'up', bearish: 'down', volatile: 'live', neutral: 'neutral' };
  const FIB_KIND: Record<string, MarkKind> = { bullish: 'up', bearish: 'down', neutral: 'neutral' };
  const loading = bot.authenticated ? bot.loading && !selected : isLoadingScores && !financialAnalysis;
  const outlookWord = financialAnalysis ? (bot.authenticated ? selected?.action ?? '' : financialAnalysis.outlook.charAt(0).toUpperCase() + financialAnalysis.outlook.slice(1)) : '';

  return (
    <section className={cn('flex min-w-0 flex-col gap-5', !bare && 'rounded-[24px] border border-line bg-vellum p-5 md:p-7', className)}>
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h3 className="font-display text-[24px] leading-tight text-ink md:text-[26px]">
          {bot.authenticated ? (selected?.source === 'outlook' ? 'Signal outlook' : 'Your bot’s outlook') : assetType === 'personal' ? 'Your financial outlook today' : 'Weighted outlook'}
        </h3>
        {!bot.authenticated && (
          <p className="text-[13px] tabular-nums text-ink-muted" title="Natal transit engine">
            Updated {lastUpdate.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
          </p>
        )}
      </div>

      {loading ? (
        <div role="status" aria-label="Calculating the weighted scores" className="flex flex-col gap-4">
          <Skeleton className="h-8 w-40" />
          {[0, 1, 2].map(i => (
            <div key={i} className="flex flex-col gap-2" aria-hidden="true">
              <Skeleton className="h-3 w-24" />
              <Skeleton className="h-2.5 w-full rounded-full" />
            </div>
          ))}
        </div>
      ) : financialAnalysis ? (
        <>
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
            <span className="inline-flex items-center gap-2.5">
              <Mark kind={OUTLOOK_KIND[financialAnalysis.outlook]} className="size-3" />
              <span className="font-display text-[30px] leading-tight text-ink">{outlookWord}</span>
            </span>
            <span className="text-[15px] font-semibold tabular-nums text-ink-2">Net {dayNet(financialAnalysis.netScore)}{bot.authenticated ? '' : ' of 100'}</span>
          </div>

          <div className="flex flex-col gap-3.5">
            {bars.map((b) => (
              <div key={b.label} className="flex flex-col gap-1.5">
                <div className="flex items-baseline justify-between gap-3 text-[15px]">
                  <span className="text-ink-2">{b.label}</span>
                  <span className={cn('font-semibold tabular-nums', b.ink)}>{b.val}</span>
                </div>
                <Meter value={barPct(b.score)} tone={b.tone} label={`${b.label} score`} />
              </div>
            ))}
          </div>

          {!bot.authenticated && scores && <p className="text-[15px] leading-relaxed text-ink-2">{dayExplained(scores)}</p>}

          {!bot.authenticated && showFibonacci && fibReport && (
            <p className="flex flex-wrap items-center gap-x-2 gap-y-1 rounded-[14px] bg-violet-wash px-3 py-2.5 text-[15px] text-ink-2">
              <Mark kind={FIB_KIND[fibTone]} />
              <span className="font-semibold text-ink">Fibonacci: {fibReport.overallSignal.replace('_', ' ').toLowerCase()}</span>
              <span className="tabular-nums">· {confluenceLabel.toLowerCase()} confluence · {fibReport.activeAspects.length} active</span>
            </p>
          )}
        </>
      ) : (
        <p className="text-[16px] text-ink-2">{bot.authenticated ? selected?.action ?? bot.error ?? 'Your bot’s scores are not available right now.' : 'The weighted outlook could not be calculated. It will try again in a minute.'}</p>
      )}

      {bot.authenticated ? <SignalSource signal={selected} /> : noteText && <p className="text-[15px] leading-relaxed text-ink-2">{noteText}</p>}
    </section>
  );
}
