import { useState, useEffect, useCallback, useRef } from 'react';
import { CryptoChartSection } from './components/CryptoChartSection';
import { CryptoComparison } from './components/CryptoComparison';
import { TrumpChartSection } from './components/TrumpChartSection';
import { MarketOverview } from './components/MarketOverview';
import { SignalsPage } from './components/signals/SignalsPage';
import { ChartChallengePage } from './components/your-day/ChartChallengePage';
import { challengeDate, dailyChallengePath } from './components/your-day/challenge';
import { DayStart, GuestDay } from './components/your-day/GuestDay';
import { pageTitle } from './utils/page-title';
import { BacktestPerformance } from './components/BacktestPerformance';
import { CommodityChartSection } from './components/CommodityChartSection';
import { CustomCryptoSection } from './components/CustomCryptoSection';
import { LandingPage } from './components/landing/LandingPage';
import { GuestGate, MembershipActive, PaywallPage } from './components/payment/PaywallPage';
import { SubscriptionBanner } from './components/SubscriptionBanner';
import { AstroClanker } from './components/AstroClanker';
import { AstroCartography } from './components/AstroCartography';
import { WellbeingSection } from './components/WellbeingSection';
import { TarotSection } from './components/TarotSection';
import { PersonalCalendar } from './components/PersonalCalendar';
import { KabbalahAstrology } from './components/KabbalahAstrology';
import { ChineseAstrologyPage } from './components/ChineseAstrology';
import { BirthCardsPage } from './components/BirthCards';
import { MedicalAstrologyPage } from './components/MedicalAstrology';
import { NativeAmericanPage } from './components/NativeAmerican';
import { OraclePage } from './components/Oracle';
import { YourDay } from './components/YourDay';
import { SocialDashboard } from './components/SocialDashboard';
import { ManualTrading } from './components/ManualTrading';
import { PrivyManualTrading } from './components/PrivyManualTrading';
import { MusicPlayer } from './components/MusicPlayer';
import { PersonalChartSection } from './components/PersonalChartSection';
import { ScreenErrorBoundary } from './components/ScreenErrorBoundary';
import { usePrivyAuth } from './config/privy';
import { useAuth } from './contexts/AuthContext';
import { usePaymentAccessSync } from './hooks/usePaymentAccessSync';
import { calculateNatalChart, getZodiacMode, setZodiacMode } from './utils/astrology';
import type { ZodiacMode } from './utils/astrology';
import { authApi, type DayLine } from './utils/api';
import { planFor } from './utils/feature-access';
import { opens, renewsItself } from './utils/plans';
import { ZODIAC_EVENT } from './utils/reading-system';
import type { NatalChart } from './utils/astrology';
import { ComparePage } from './components/compare/ComparePage';
import { WithPage } from './components/compare/WithPage';
import { FoundPage } from './components/found/FoundPage';
import { isFoundPath } from './components/found/paths';
import { loadSavedChartData, saveChartData, clearSavedChartData, getChartOwner, syncChartOwner, birthInstant } from './utils/birthData';
import type { StoredBirthData } from './utils/birthData';
// REDESIGN: the new app shell (sidebar, top bar, phone tab bar) and its skeleton.
import { AppShell, ShellSkeleton } from './redesign/shell/AppShell';
import { TAB_TO_PATH, type TabType } from './redesign/shell/nav';
import { MOCK_MODE } from './mocks/mode';
import { Button, Card, Page, Panel } from './redesign/ui';
// App.css is imported by index.css INSIDE @layer components — importing it here
// too would re-add it unlayered, where it would beat every Tailwind utility.

// Legacy screens designed for a wide canvas keep it; redesigned screens use the 960px column.
const WIDE_TABS: TabType[] = ['clanker', 'manual-trade', 'dashboard', 'comparison', 'astromap', 'astromap-live', 'custom', 'backtest'];


/** Which door of the landing page a path is, if it is one. */
const landingDoor = (path: string): 'life' | 'markets' | null => (path === '/' || path === '' ? 'life' : path === '/markets' || path === '/markets/' ? 'markets' : null);

// URL routing helpers
const PATH_TO_TAB: Record<string, TabType> = {
  '/wellbeing': 'wellbeing',
  '/tarot': 'tarot',
  '/birth-cards': 'birthcards',
  '/compare': 'compare',
  '/upgrade': 'upgrade',
  '/market': 'market',
  // The markets door of the landing page is the market's own page once signed in.
  '/markets': 'market',
  '/signals': 'signals',
  '/backtest': 'backtest',
  '/comparison': 'comparison',
  '/crypto': 'crypto',
  '/crypto/btc': 'crypto',
  '/crypto/eth': 'crypto',
  '/crypto/zec': 'crypto',
  '/crypto/hype': 'crypto',
  '/commodities': 'commodities',
  '/trump': 'trump',
  '/custom': 'custom',
  '/personal': 'personal',
  '/clanker': 'clanker',
  '/manual-trade': 'manual-trade',
  '/astromap': 'astromap',
  '/astromap-live': 'astromap-live',
  '/calendar': 'mycalendar',
  '/kabbalah': 'kabbalah',
  '/chinese': 'chinese',
  '/medical': 'medical',
  '/native-american': 'native',
  '/oracle': 'oracle',
  // The billionaire score's old address opens the Oracle, which holds it now.
  '/wealth': 'oracle',
  '/dashboard': 'dashboard',
  '/today': 'today',
  '/': 'today',
};

function getTabFromPath(): { tab: TabType; crypto: 'BTC' | 'ETH' | 'ZEC' | 'HYPE' | null } {
  const path = window.location.pathname.toLowerCase();

  if (path === dailyChallengePath || path.startsWith('/challenge/')) return { tab: 'today', crypto: null };

  // Check for specific crypto paths
  if (path === '/crypto/btc') return { tab: 'crypto', crypto: 'BTC' };
  if (path === '/crypto/eth') return { tab: 'crypto', crypto: 'ETH' };
  if (path === '/crypto/zec') return { tab: 'crypto', crypto: 'ZEC' };
  if (path === '/crypto/hype') return { tab: 'crypto', crypto: 'HYPE' };

  // Kabbalah asset detail pages (/kabbalah/btc etc.) stay on the kabbalah tab —
  // the component reads the symbol from the path itself
  if (path === '/kabbalah' || path.startsWith('/kabbalah/')) return { tab: 'kabbalah', crypto: null };
  // A member's link to compare with, and the pages found by searching.
  if (path.startsWith('/with/')) return { tab: 'with', crypto: null };
  if (isFoundPath(path)) return { tab: 'found', crypto: null };
  // So do the pages of one asset's signals (/signals/nvda).
  if (path.startsWith('/signals')) return { tab: 'signals', crypto: null };

  // Check general paths
  const tab = PATH_TO_TAB[path] || 'market';
  return { tab, crypto: null };
}

// REDESIGN: screens still listed here have not moved to the new toolkit yet and
// keep the legacy 960px column around them. Remove a tab once it is redesigned.
const LEGACY_TABS = new Set<TabType>([]);

/** The natal chart for birth data as the form keeps it. */
function chartFor(data: StoredBirthData): NatalChart {
  return calculateNatalChart(birthInstant(data), data.latitude, data.longitude);
}

function App() {
  usePaymentAccessSync();
  const { user, isAuthenticated, isSubscribed, loading, logout, signerAddress, openAuthModal, subscriptionInfo } = useAuth();
  const currentUserId = useRef(user?.id);
  currentUserId.current = user?.id;
  const wellbeingHasDraft = useRef(false);
  const onWellbeingDraftChange = useCallback((dirty: boolean) => { wellbeingHasDraft.current = dirty; }, []);
  const canLeaveWellbeing = useCallback(() => !wellbeingHasDraft.current || window.confirm('Discard your unsaved journal changes?'), []);

  // Use EOA signer address for display (this is the address used for Hyperliquid trading)
  const displayAddress = signerAddress;

  // Initialize state from URL
  const [activeTab, setActiveTab] = useState<TabType>(() => {
    const { tab } = getTabFromPath();
    return tab;
  });
  // Western ⇄ Vedic display mode. The module-level flag drives every chart
  // computation; the state copy re-keys <main> so all memoized charts rebuild.
  const [zodiacMode, setZodiacModeState] = useState<ZodiacMode>(getZodiacMode());
  const handleZodiacModeChange = useCallback((mode: ZodiacMode) => {
    if (!canLeaveWellbeing()) return;
    setZodiacMode(mode);       // module flag first — computations read this
    setZodiacModeState(mode);  // then remount the content tree
  }, [canLeaveWellbeing]);
  // The dashboard's reading-system selector can change the zodiac; adopt it
  // here so the header toggle and every memoized chart rebuild with it.
  useEffect(() => {
    const onZodiac = (e: Event) => {
      const mode = (e as CustomEvent).detail as ZodiacMode;
      if (mode === 'western' || mode === 'vedic') handleZodiacModeChange(mode);
    };
    window.addEventListener(ZODIAC_EVENT, onZodiac);
    return () => window.removeEventListener(ZODIAC_EVENT, onZodiac);
  }, [handleZodiacModeChange]);

  const [journalLine, setJournalLine] = useState<{ member: string; line: DayLine } | null>(null);
  const [selectedCrypto, setSelectedCrypto] = useState<'BTC' | 'ETH' | 'ZEC' | 'HYPE' | null>(() => {
    const { crypto } = getTabFromPath();
    return crypto;
  });

  const [routePath, setRoutePath] = useState(() => window.location.pathname);

  // Navigate to a tab and update URL
  const navigateTo = useCallback((tab: TabType, crypto?: 'BTC' | 'ETH' | 'ZEC' | 'HYPE' | null) => {
    if (tab !== 'wellbeing' && !canLeaveWellbeing()) return;
    setActiveTab(tab);
    setSelectedCrypto(crypto || null);
    // A new screen starts at its top.
    window.scrollTo({ top: 0 });

    // Build the URL path
    let path = TAB_TO_PATH[tab];
    if (tab === 'crypto' && crypto) {
      path = `/crypto/${crypto.toLowerCase()}`;
    }

    // Push to browser history
    window.history.pushState({ tab, crypto: crypto || null }, '', path);
    setRoutePath(path);
  }, [canLeaveWellbeing]);

  const reflectOnLine = (line: DayLine) => {
    // Only the date goes in the URL. After signing in or reloading, the
    // journal can read it from the current member's own birth chart.
    setJournalLine(user ? { member: user.id, line } : null);
    navigateTo('wellbeing');
    window.history.replaceState(window.history.state, '', `/wellbeing?reflect=${encodeURIComponent(line.date)}`);
  };

  // Detail pages keep their own address within the selected tab.
  const navigateToPath = useCallback((path: string) => {
    const tab = path === dailyChallengePath ? 'today' : 'found';
    window.history.pushState({ tab, crypto: null }, '', path);
    setActiveTab(tab);
    setSelectedCrypto(null);
    setRoutePath(path);
    window.scrollTo({ top: 0 });
  }, []);

  // One asset's Kabbalah reading, from its page among the signals.
  const openKabbalah = useCallback((symbol: string) => {
    navigateTo('kabbalah');
    window.history.replaceState({ tab: 'kabbalah', crypto: null }, '', `/kabbalah/${symbol.toLowerCase()}`);
    window.dispatchEvent(new PopStateEvent('popstate'));
  }, [navigateTo]);

  // Signal cards, shared URLs and the sidebar use a single location.
  const openSignals = useCallback((symbol?: string) => {
    const path = symbol ? `/signals/${symbol.toLowerCase()}` : TAB_TO_PATH.signals;
    window.history.pushState({ tab: 'signals', crypto: null }, '', path);
    setRoutePath(path);
    setActiveTab('signals');
    setSelectedCrypto(null);
    window.scrollTo({ top: 0 });
  }, []);

  // Handle browser back/forward buttons
  useEffect(() => {
    const handlePopState = () => {
      if (!canLeaveWellbeing()) {
        window.history.pushState({ tab: 'wellbeing', crypto: null }, '', '/wellbeing');
        return;
      }
      const { tab, crypto } = getTabFromPath();
      setActiveTab(tab);
      setSelectedCrypto(crypto);
      setRoutePath(window.location.pathname);
    };

    window.addEventListener('popstate', handlePopState);
    return () => window.removeEventListener('popstate', handlePopState);
  }, [canLeaveWellbeing]);

  // The browser's tab and a saved bookmark say which page it is.
  const isChallenge = activeTab === 'today' && (routePath === dailyChallengePath || routePath.startsWith('/challenge/'));
  const openChallenge = () => navigateToPath(dailyChallengePath);
  const atDoor = isAuthenticated ? null : landingDoor(window.location.pathname);
  useEffect(() => {
    // A page found by searching brings its own title.
    if (isChallenge) document.title = 'Read Your Chart · Astradia';
    else if (activeTab !== 'found') document.title = pageTitle(activeTab, atDoor);
  }, [activeTab, atDoor, isChallenge]);

  // Set initial URL if on root path
  useEffect(() => {
    if (isAuthenticated && (window.location.pathname === '/' || window.location.pathname === '')) {
      window.history.replaceState({ tab: 'today', crypto: null }, '', '/today');
    }
  }, [isAuthenticated]);

  // Initialize state from localStorage. The chart is drawn again from the
  // saved birth data: one saved by an earlier release keeps that release's
  // calculation otherwise (before Placidus houses, for one).
  const [userChart, setUserChart] = useState<NatalChart | null>(() => {
    const { birthData, chart } = loadSavedChartData();
    if (!birthData) return chart;
    try {
      return chartFor(birthData);
    } catch {
      return chart;
    }
  });
  const [userBirthData, setUserBirthData] = useState<StoredBirthData | null>(() => {
    const { birthData } = loadSavedChartData();
    return birthData;
  });
  // Track if user intentionally reset their chart (prevents DB reload)
  const [intentionalReset, setIntentionalReset] = useState(false);
  const [chartOwner, setChartOwner] = useState(getChartOwner);
  useEffect(() => {
    if (loading) return;
    const owner = isAuthenticated ? user?.id ?? null : 'guest';
    if (syncChartOwner(owner)) {
      setUserChart(null);
      setUserBirthData(null);
      setIntentionalReset(false);
    }
    setChartOwner(owner);
  }, [loading, isAuthenticated, user?.id]);

  // Load birth data from database if localStorage is empty (fallback for cleared cache)
  useEffect(() => {
    let cancelled = false;
    const loadFromDatabase = async () => {
      // Don't reload from DB if user just clicked "Calculate New Chart"
      if (intentionalReset) return;
      // Only load from DB if user is authenticated and no local data exists
      if (!isAuthenticated || !user?.id || chartOwner !== user.id || userBirthData) return;

      try {
        const response = await authApi.getBirthData();
        if (cancelled) return;
        if (response.success && response.birthData && response.birthData.birthDate) {
          const dbData = response.birthData;

          // Convert DB format to local format
          const storedData: StoredBirthData = {
            date: dbData.birthDate!,
            time: dbData.birthTime || '12:00',
            location: dbData.birthLocation || 'Unknown',
            latitude: dbData.birthLatitude || 0,
            longitude: dbData.birthLongitude || 0,
            timezoneOffset: dbData.birthTimezoneOffset || 0,
            currentLocation: dbData.currentLocation || dbData.birthLocation || 'Unknown',
            currentLatitude: dbData.currentLatitude || dbData.birthLatitude || 0,
            currentLongitude: dbData.currentLongitude || dbData.birthLongitude || 0,
          };

          const chart = chartFor(storedData);

          // Save to localStorage for quick access
          saveChartData(storedData, chart);

          // Update state
          setUserChart(chart);
          setUserBirthData(storedData);
          console.log('[App] Loaded birth data from database (localStorage was empty)');
        }
      } catch (error) {
        console.error('[App] Failed to load birth data from database:', error);
      }
    };

    loadFromDatabase();
    return () => { cancelled = true; };
  }, [isAuthenticated, user?.id, chartOwner, userBirthData, intentionalReset]);

  const handleBirthDataSubmit = async (data: StoredBirthData) => {
    const submittingUserId = user?.id;
    const chart = chartFor(data);

    // Save to localStorage (for quick access)
    saveChartData(data, chart);

    // Guest readings stay in this browser; account readings also sync to the DB.
    if (isAuthenticated) try {
      await authApi.saveBirthData({
        birthDate: data.date,
        birthTime: data.time,
        birthLocation: data.location,
        birthLatitude: data.latitude,
        birthLongitude: data.longitude,
        birthTimezoneOffset: data.timezoneOffset,
        currentLocation: data.currentLocation,
        currentLatitude: data.currentLatitude,
        currentLongitude: data.currentLongitude,
      });
      console.log('[App] Birth data saved to database for personalized bot signals');
    } catch (error) {
      console.error('[App] Failed to save birth data to database:', error);
      // Don't block the user - localStorage still works for frontend
    }

    // A save finishing after sign-out must not restore another account's chart.
    if (currentUserId.current !== submittingUserId) return;

    // Clear the intentional reset flag since user is submitting new data
    setIntentionalReset(false);
    setUserChart(chart);
    setUserBirthData(data);
  };

  const resetChart = () => {
    // Mark as intentional reset to prevent DB reload
    setIntentionalReset(true);

    // Clear from localStorage
    clearSavedChartData();

    setUserChart(null);
    setUserBirthData(null);
  };

  // REDESIGN: no more "Loading Astradia..." screen. While the sign-in is
  // checked the app shows its own shell with skeletons; the landing route
  // shows its plain background, so landing visitors never see the app frame.
  if (loading || chartOwner !== (isAuthenticated ? user?.id : 'guest')) {
    if (landingDoor(window.location.pathname)) return <div style={{ minHeight: '100vh', background: '#f1f5fb' }} />;
    return <ShellSkeleton />;
  }

  // The home page introduces the app, by the door the visitor came in. Free
  // reading URLs open without signup.
  const door = landingDoor(window.location.pathname);
  if (!isAuthenticated && door) {
    return (
      <LandingPage key={door} door={door} onExploreFree={() => navigateTo(door === 'markets' ? 'market' : 'today')} />
    );
  }

  const isWide = WIDE_TABS.includes(activeTab);
  const kabbalahAssetPath = activeTab === 'kabbalah' && /^\/kabbalah\/(?!personal\/?$)[^/]+/.test(window.location.pathname);
  const plan = subscriptionInfo.plan;
  const hasMarkets = plan === 'markets';
  const needs = kabbalahAssetPath ? 'markets' : planFor(activeTab);
  const locked = needs !== null && !opens(plan, needs);
  const upgrade = () => navigateTo('upgrade');
  const legacy = LEGACY_TABS.has(activeTab);

  return (
    <AppShell
      active={activeTab}
      onNavigate={(tab) => navigateTo(tab)}
      account={{
        isAuthenticated,
        plan,
        email: user?.email,
        wallet: displayAddress,
        daysRemaining: subscriptionInfo.daysRemaining,
        renews: renewsItself(subscriptionInfo),
        onSignIn: openAuthModal,
        onLogout: logout,
        onUpgrade: upgrade,
      }}
      sound={<MusicPlayer variant="shell" />}
      banner={<SubscriptionBanner onRenewClick={upgrade} />}
    >
      {/* Keyed by zodiac mode so every chart recomputes on toggle. */}
      <div
        key={`${user?.id}:${zodiacMode}:${plan ?? 'free'}`}
        data-tab={activeTab}
        className={legacy ? `astr-column${isWide && !locked ? ' astr-column--wide' : ''}` : undefined}
      >
        {/* A fault in one screen stays in that screen: the shell keeps working,
            and another screen starts fresh. */}
        <ScreenErrorBoundary screen={activeTab}>
            {isChallenge ? (
              <ChartChallengePage sharedDate={routePath === dailyChallengePath ? undefined : challengeDate(routePath)}
                birth={userBirthData} member={user?.id ?? null} onBirth={handleBirthDataSubmit}
                onDay={() => navigateTo('today')} onChallenge={openChallenge} />
            ) : !isAuthenticated && activeTab === 'today' ? (
              userBirthData ? (
                <GuestDay onChallenge={openChallenge} onReflect={reflectOnLine} key={JSON.stringify(userBirthData)} birthData={userBirthData} onNavigate={(tab) => navigateTo(tab)} onSignIn={openAuthModal} />
              ) : (
                <DayStart onSubmit={handleBirthDataSubmit} />
              )
            ) : !isAuthenticated && (activeTab === 'dashboard' || locked) ? (
              <GuestGate tab={activeTab} needs={locked ? needs : null} onSignIn={openAuthModal} onContinue={() => navigateTo('personal')} />
            ) : activeTab === 'upgrade' && hasMarkets && !subscriptionInfo.isExpiringSoon ? (
              <MembershipActive onContinue={() => navigateTo('today')} />
            ) : locked || activeTab === 'upgrade' ? (
              // TODO(redesign): the mock signs everyone in as Pro; preview this with ?plan=free, ?plan=pro or ?plan=expired.
              <PaywallPage
                lockedTab={locked && activeTab !== 'upgrade' ? activeTab : undefined}
                lockedLabel={kabbalahAssetPath ? 'Kabbalah market readings' : undefined}
                needs={needs ?? 'pro'}
                onBack={() => navigateTo('today')}
              />
            ) : activeTab === 'today' ? (
              <YourDay onChallenge={openChallenge} onReflect={reflectOnLine} key={JSON.stringify(userBirthData)} birthData={userBirthData} subscribed={isSubscribed} member={user?.id ?? null} onNavigate={(tab) => navigateTo(tab)} onUpgrade={upgrade} onBirth={handleBirthDataSubmit} />
            ) : activeTab === 'market' ? (
              <MarketOverview
                generalOnly={!hasMarkets}
                onUpgrade={upgrade}
                onSelectCrypto={(crypto) => {
                  navigateTo('crypto', crypto);
                }}
                zodiacMode={zodiacMode}
                onZodiacModeChange={handleZodiacModeChange}
              />
            ) : activeTab === 'compare' ? (
              <ComparePage birthData={userBirthData} member={user?.id ?? null} onBirth={handleBirthDataSubmit} onUpgrade={upgrade} />
            ) : activeTab === 'with' ? (
              <WithPage birthData={userBirthData} signedIn={isAuthenticated} onBirth={handleBirthDataSubmit} onSignIn={openAuthModal} onOwn={() => navigateTo('compare')} />
            ) : activeTab === 'found' ? (
              <FoundPage key={routePath} birthData={userBirthData} onBirth={handleBirthDataSubmit} onNavigate={(tab) => navigateTo(tab)} onAsset={openSignals} onPath={navigateToPath} />
            ) : activeTab === 'signals' ? (
              <SignalsPage path={routePath} onAsset={openSignals} onKabbalah={openKabbalah} />
            ) : activeTab === 'backtest' ? (
              <BacktestPerformance />
            ) : activeTab === 'comparison' ? (
              userBirthData && userChart ? (
                <CryptoComparison
                  userChart={userChart}
                  userLocation={userBirthData.location}
                  userCurrentLocation={userBirthData.currentLocation}
                  inline={true}
                />
              ) : (
                <Page>
                  <Panel data-settle className="flex flex-col items-start gap-5">
                    <h1 className="font-display text-[34px] leading-[1.06] text-ink md:text-[52px]">Your chart against the markets</h1>
                    <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2 md:text-[19px]">
                      Add your birth details once, then compare your natal chart with each crypto market.
                    </p>
                    <Button icon="natal" onClick={() => navigateTo('personal')}>
                      Add your birth details
                    </Button>
                  </Panel>
                </Page>
              )
            ) : activeTab === 'clanker' ? (
              <AstroClanker />
            ) : activeTab === 'manual-trade' ? (
              // Legacy ManualTrading uses Alchemy's useSigner() (throws under the
              // Privy provider). Privy-mode users get the server-signed panel —
              // same wallet & HL account as the bot, orders routed through
              // /api/trading-config/manual-order.
              // TODO(redesign): the mock build has no Alchemy signer, so it shows
              // the server-signed panel too.
              usePrivyAuth || MOCK_MODE ? (
                <PrivyManualTrading />
              ) : (
                <ManualTrading />
              )
            ) : activeTab === 'commodities' ? (
              <CommodityChartSection />
            ) : activeTab === 'custom' ? (
              <CustomCryptoSection />
            ) : activeTab === 'astromap' ? (
              <AstroCartography key="natal" subscribed={isSubscribed} onUpgrade={upgrade} />
            ) : activeTab === 'astromap-live' ? (
              <AstroCartography key="live" mode="live" />
            ) : activeTab === 'tarot' ? (
              <TarotSection subscribed={isSubscribed} onUpgrade={upgrade} />
            ) : activeTab === 'birthcards' ? (
              <BirthCardsPage key={JSON.stringify(userBirthData)} birthData={userBirthData} onCreateChart={() => navigateTo('personal')} />
            ) : activeTab === 'wellbeing' ? (
              <WellbeingSection dailyLine={journalLine?.member === user?.id ? journalLine?.line : undefined} birthData={userBirthData} onUnsavedChange={onWellbeingDraftChange} onOpenChart={() => navigateTo('personal')} />
            ) : activeTab === 'mycalendar' ? (
              <PersonalCalendar />
            ) : activeTab === 'kabbalah' ? (
              <KabbalahAstrology key={JSON.stringify(userBirthData)} personalOnly={!hasMarkets} onUpgrade={upgrade} onCreateChart={() => navigateTo('personal')} />
            ) : activeTab === 'chinese' ? (
              <ChineseAstrologyPage key={JSON.stringify(userBirthData)} birthData={userBirthData} onCreateChart={() => navigateTo('personal')} />
            ) : activeTab === 'medical' ? (
              <MedicalAstrologyPage key={JSON.stringify(userBirthData)} birthData={userBirthData} onCreateChart={() => navigateTo('personal')} />
            ) : activeTab === 'native' ? (
              <NativeAmericanPage key={JSON.stringify(userBirthData)} birthData={userBirthData} onCreateChart={() => navigateTo('personal')} />
            ) : activeTab === 'oracle' ? (
              <OraclePage key={JSON.stringify(userBirthData)} birthData={userBirthData} onCreateChart={() => navigateTo('personal')} />
            ) : activeTab === 'dashboard' ? (
              <SocialDashboard onCompare={() => navigateTo('compare')} onUpgrade={upgrade} />
            ) : activeTab === 'trump' ? (
              <TrumpChartSection />
            ) : activeTab === 'crypto' ? (
              <>
                <CryptoChartSection initialCrypto={selectedCrypto || undefined} />

                {/* Comparison CTA */}
                <div className="mx-auto mt-14 w-full max-w-[1120px] md:mt-20">
                  <Card className="flex flex-col items-start gap-4 md:flex-row md:items-center md:justify-between md:gap-10">
                    <div className="flex max-w-[60ch] flex-col gap-1.5">
                      <h2 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">Your chart against these markets</h2>
                      <p className="text-[16px] leading-relaxed text-ink-2">Trading recommendations, live transits and synastry scores between your natal chart and each asset.</p>
                    </div>
                    <Button variant="quiet" icon="comparison" onClick={() => navigateTo(userChart ? 'comparison' : 'personal')} className="shrink-0">
                      {userChart ? 'See your comparison' : 'Add your birth details'}
                    </Button>
                  </Card>
                </div>
              </>
            ) : (
              <PersonalChartSection
                guest={!isAuthenticated}
                allowAssetComparison={hasMarkets}
                allowAudioBriefings={isSubscribed}
                allowTransitReadings={isSubscribed}
                onUpgrade={upgrade}
                userChart={userChart}
                userBirthData={userBirthData}
                onSubmit={handleBirthDataSubmit}
                onReset={resetChart}
                onOpenWheel={() => navigateTo('native')}
              />
            )}
        </ScreenErrorBoundary>
      </div>
    </AppShell>
  );
}

export default App;
