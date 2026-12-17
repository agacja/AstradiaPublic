import { useEffect, useRef, useState } from 'react';
import { ArrowRight, ArrowUp, ArrowUpRight, Menu, X } from 'lucide-react';
import { MusicPlayer } from '../MusicPlayer';
import { useAuth } from '../../contexts/AuthContext';
import { affiliateApi } from '../../utils/api';
import { discounted, PLAN_HAS, PLAN_NAME, planPrice, PRO_HEADLINE, PRO_TERMS } from '../../utils/plans';
import { FogEffect } from './FogEffect';
import { DOORS, type Door } from './doors';
import { AppPreview, ToolDeck } from './LandingShowcase';
import './landing-v2.css';

interface LandingPageProps {
  door: Door;
  onExploreFree: () => void;
}

const FOOT_GROUPS = [
  { title: 'Birth charts', links: [
    ['/birth-chart-calculator', 'Birth chart'], ['/rising-sign-calculator', 'Rising sign'],
    ['/moon-sign-calculator', 'Moon sign'], ['/daily-horoscope-by-birth-chart', 'Daily transits'],
    ['/synastry-calculator', 'Synastry'],
  ] },
  { title: 'Traditions', links: [
    ['/kabbalah-birth-chart', 'Kabbalah'], ['/bazi-calculator', 'BaZi'],
    ['/chinese-zodiac-calculator', 'Chinese zodiac'], ['/medical-astrology-chart', 'Medical astrology'],
  ] },
  { title: 'Readings', links: [
    ['/tarot-spreads-online', 'Tarot spreads'], ['/tarot-birth-card-calculator', 'Birth cards'],
    ['/astrocartography-map', 'Astro map'],
  ] },
  { title: 'Markets', links: [
    ['/market', 'Market overview'], ['/birth-charts', 'Asset birth charts'],
    ['/signals', 'Signals'], ['/backtest', 'Backtests'],
  ] },
];

const plans = ['free', 'pro', 'markets'] as const;
type Membership = typeof plans[number];

const tierName = (plan: Membership) => plan === 'free' ? 'Free' : PLAN_NAME[plan];
const planIntro = {
  free: 'Start with today’s reading.',
  pro: 'One plan for all your personal readings.',
  markets: 'Add signals and desktop trading.',
};

const highlights: Record<Membership, string[]> = {
  free: ['Birth chart and daily reading', 'Four tarot spreads and birth cards', 'Compare charts and see your map', 'Market overview and backtests'],
  pro: ['Everything in Free, plus all 12 tarot spreads', 'In-depth transits, calendar and voice briefings', 'Full synastry and astro map readings anywhere', 'Medical astrology, Oracle and journals'],
  markets: ['Everything in Pro', 'Western and Kabbalah market signals', 'Asset charts and personal comparisons', 'Magician bot and manual trading on desktop'],
};

const sections = [
  ['why', 'How it works'], ['tools', 'Features'], ['pricing', 'Plans'], ['iphone', 'iPhone'],
] as const;

function WelcomeHeader({ door, signIn }: { door: Door; signIn: () => void }) {
  const { other } = DOORS[door];
  const [menuOpen, setMenuOpen] = useState(false);
  const menuButton = useRef<HTMLButtonElement>(null);
  const header = useRef<HTMLElement>(null);
  const [current, setCurrent] = useState('');
  const [pinned, setPinned] = useState(false);

  useEffect(() => {
    // The sign-in check finishes after the browser first looks for a fragment.
    const hash = window.location.hash.slice(1);
    if (sections.some(([id]) => id === hash)) {
      document.getElementById(hash)?.scrollIntoView({ behavior: 'instant' });
    }
    const targets = sections.map(([id]) => document.getElementById(id));
    const update = () => {
      const line = Math.max(100, window.innerHeight * .3);
      let active = '';
      for (const section of targets) {
        if (!section) continue;
        const rect = section.getBoundingClientRect();
        if (rect.top <= line && rect.bottom >= line) active = section.id;
      }
      setCurrent(active);
      setPinned(window.scrollY > 24);
    };
    update();
    window.addEventListener('scroll', update, { passive: true });
    window.addEventListener('resize', update);
    return () => {
      window.removeEventListener('scroll', update);
      window.removeEventListener('resize', update);
    };
  }, []);

  useEffect(() => {
    if (!menuOpen) return;
    const dismiss = (event: Event) => {
      if (!header.current?.contains(event.target as Node)) setMenuOpen(false);
    };
    document.addEventListener('pointerdown', dismiss);
    document.addEventListener('focusin', dismiss);
    return () => {
      document.removeEventListener('pointerdown', dismiss);
      document.removeEventListener('focusin', dismiss);
    };
  }, [menuOpen]);

  return (
    <header ref={header} className="lv-mast" data-pinned={pinned} onKeyDown={e => {
      if (e.key === 'Escape' && menuOpen) {
        setMenuOpen(false);
        menuButton.current?.focus();
      }
    }}>
      <div className="lv-wrap lv-header">
        <a className="lv-brand" href="/" aria-label="Astradia home">
          <img src="/sirius-logo.jpeg" alt="" width="38" height="38" />
          Astradia
        </a>
        <div className="lv-controls">
          <div className="lv-audio"><MusicPlayer variant="shell" /></div>
          <button type="button" className="lv-sign" onClick={() => { setMenuOpen(false); signIn(); }}>Sign in</button>
          <button ref={menuButton} type="button" className="lv-menu"
            aria-expanded={menuOpen} aria-label={menuOpen ? 'Close menu' : 'Open menu'} aria-controls="lv-nav"
            onClick={() => setMenuOpen(!menuOpen)}>
            {menuOpen ? <X /> : <Menu />}
          </button>
        </div>
        <nav id="lv-nav" className="lv-nav" aria-label="Main" data-open={menuOpen} onClick={() => setMenuOpen(false)}>
          {sections.map(([id, label]) => (
            <a key={id} href={'#' + id} aria-current={current === id ? 'location' : undefined}>{label}</a>
          ))}
          <a href={other.path}>{other.label}<ArrowUpRight size={16} aria-hidden /></a>
        </nav>
      </div>
    </header>
  );
}

export function LandingPage({ door, onExploreFree }: LandingPageProps) {
  const content = DOORS[door];
  const { openAuthModal } = useAuth();
  const startMembership = (tier?: Exclude<Membership, 'free'>) => {
    const path = tier ? '/upgrade?tier=' + tier + '&from=' + door : door === 'markets' ? '/market' : '/personal';
    window.history.pushState({}, '', path);
    window.scrollTo({ top: 0, behavior: 'instant' });
    window.dispatchEvent(new PopStateEvent('popstate'));
    openAuthModal();
  };

  const [expanded, setExpanded] = useState<Membership>('free');
  const features = useRef<HTMLDialogElement>(null);

  // Promo code (existing affiliate API behavior)
  const [promoCode, setPromoCode] = useState('');
  const [promoResult, setPromoResult] = useState<{
    valid: boolean; code?: string; discountPercent?: number;
    originalPrice?: number; finalPrice?: number; error?: string;
  } | null>(null);
  const [promoLoading, setPromoLoading] = useState(false);

  const handleApplyPromo = async () => {
    if (promoLoading || !promoCode.trim()) return;
    setPromoLoading(true);
    try {
      const result = await affiliateApi.validateCode(promoCode.trim());
      setPromoResult(result);
      if (result.valid && result.code) localStorage.setItem('astradia_promo_code', result.code);
    } catch {
      setPromoResult({ valid: false, error: 'Couldn’t check that code. Please try again.' });
    } finally {
      setPromoLoading(false);
    }
  };

  const clearPromo = () => {
    setPromoCode('');
    setPromoResult(null);
    localStorage.removeItem('astradia_promo_code');
  };

  const applied = promoResult?.valid === true;
  const percent = applied ? promoResult?.discountPercent ?? 0 : 0;

  const planCost = (tier: Membership) => tier === 'free' ? '$0' : '$' + discounted(tier, percent);
  const showDetails = (plan: Membership) => {
    setExpanded(plan);
    features.current?.showModal();
    features.current?.scrollTo(0, 0);
  };
  const enter = (plan: Membership) => plan === 'free' ? onExploreFree() : startMembership(plan);
  return (
    <div className="landing-v2 rd-app" id="welcome">
      <WelcomeHeader door={door} signIn={() => startMembership()} />
      <div className="lv-sky">
        <div className="lv-art" aria-hidden="true">
          <img className="lv-storm" src="/landing/storm.webp" fetchPriority="high" alt="" width="1672" height="941" />
          <img className="lv-wolf" src="/landing/constellation-wolf.webp" fetchPriority="high" alt="" width="1536" height="1024" />
          <FogEffect type="light" opacity={0.8} lightning />
        </div>
        <section className="lv-wrap lv-intro" aria-labelledby="lv-title">
          <h1 id="lv-title">{content.headline[0]} <em>{content.headline[1]}</em></h1>
          <p className="lv-lead">{content.lead}</p>
          {door === 'life' && (
            <div className="lv-offer">
              <button type="button" aria-haspopup="dialog" onClick={() => showDetails('pro')}>
                Pro · {planPrice('pro')}/month <ArrowUpRight size={16} aria-hidden />
              </button>
              <span>No per-reading fees.</span>
            </div>
          )}
          <div className="lv-cta-row">
            <button className="lv-btn lv-silver" onClick={onExploreFree}>{content.cta} <ArrowRight size={19} aria-hidden /></button>
            {door === 'life'
              ? <a className="lv-btn lv-outline" href="/markets">Explore Markets <ArrowUpRight size={18} aria-hidden /></a>
              : <a className="lv-btn lv-outline" href="/backtest">View backtests <ArrowRight size={18} aria-hidden /></a>}
          </div>
          <p className="lv-start-note">{content.note}</p>
        </section>
      </div>

      <main>
        <section className="lv-wrap lv-preview" aria-label="How it works">
          <AppPreview door={door} />
          <div className="lv-atlas" id="why">
            <div className="lv-orbit" aria-hidden="true">
              <img className="lv-moon" src="/landing/lunar-atlas.webp" alt="" width="1254" height="1254" loading="lazy" />
            </div>
            <div className="lv-reading">
              <h2 className="lv-heading">{content.exampleTitle}</h2>
              <ol className="lv-explanation">
                {content.example.map((step, i) => <li key={step.title}>
                  <span aria-hidden="true">0{i + 1}</span>
                  <h3>{step.title}</h3>
                  <p>{step.body}</p>
                </li>)}
              </ol>
              <div className="lv-reading-links">
                {door === 'life' ? (
                  <>
                    <a className="lv-link" href="/today">See my transits <ArrowRight size={17} aria-hidden /></a>
                    <a className="lv-link" href="/tarot">Draw a tarot card <ArrowRight size={17} aria-hidden /></a>
                  </>
                ) : (
                  <a className="lv-link" href="/backtest">Compare past results <ArrowRight size={17} aria-hidden /></a>
                )}
              </div>
            </div>
          </div>
        </section>

        <ToolDeck door={door} />

        {door === 'life' && (
          <section className="lv-wrap lv-markets" aria-labelledby="lv-market-title">
            <div className="lv-market-copy">
              <h2 className="lv-heading" id="lv-market-title">Market signals <em>&amp; the Magician bot</em></h2>
              <p>Pick an asset and see its Western and Kabbalah signals side by side. Check how each strategy performed against buying and holding.</p>
              <p>Follow signals on the web or in the iPhone beta. On desktop, place orders yourself or let the Magician bot trade the assets you select.</p>
              <div className="lv-reading-links">
                <a className="lv-link" href="/markets">Explore Markets <ArrowRight size={17} aria-hidden /></a>
                <a className="lv-link" href="/backtest">View backtests <ArrowRight size={17} aria-hidden /></a>
              </div>
              <small>Automated trading can lose money.</small>
            </div>
            <AppPreview door="markets" />
          </section>
        )}

        <section id="pricing" className="lv-plans" aria-labelledby="lv-pricing">
          <div className="lv-wrap">
            <h2 className="lv-heading" id="lv-pricing">{door === 'life' ? PRO_HEADLINE : 'Markets includes Pro'}</h2>
            <p className="lv-terms">{PRO_TERMS}</p>
            <div className="lv-compare">
              {plans.map(plan => {
                const free = plan === 'free';
                const name = tierName(plan);
                const primary = door === 'life' ? plan === 'pro' : plan === 'markets';
                return (
                  <article key={plan} className="lv-plan" data-primary={primary}>
                    <h3>Astradia {name}</h3>
                    <p className="lv-purpose">{planIntro[plan]}</p>
                    <p className="lv-price">
                      {!free && percent > 0 && <s>{planPrice(plan)}</s>}
                      {planCost(plan)}
                      <span>{free ? 'No card needed' : percent > 0 ? 'first month, then ' + planPrice(plan) + '/month' : 'per month'}</span>
                    </p>
                    <ul>{highlights[plan].map(feature => <li key={feature}>{feature}</li>)}</ul>
                    <button className="lv-features" type="button" aria-haspopup="dialog"
                      onClick={() => showDetails(plan)}>
                      All {name} features <ArrowUpRight size={16} aria-hidden />
                    </button>
                    <button type="button" className="lv-btn" onClick={() => enter(plan)}>{free ? 'Start free' : 'Choose ' + name}</button>
                  </article>
                );
              })}
            </div>
            <dialog ref={features} className="lv-all" aria-labelledby="lv-all-title"
              onClick={e => { if (e.target === e.currentTarget) features.current?.close(); }}>
              <div className="lv-dialog-head">
                <div className="lv-dialog-title">
                  <h3 id="lv-all-title">Compare plans</h3>
                  <button className="lv-close" type="button" onClick={() => features.current?.close()} aria-label="Close features"><X size={20} aria-hidden /></button>
                </div>
                <div className="lv-tier-select" role="group" aria-label="Plan details">
                  {plans.map(tier => (
                    <button type="button" key={tier} aria-pressed={tier === expanded}
                      onClick={() => { setExpanded(tier); features.current?.scrollTo(0, 0); }}>
                      {tierName(tier)}
                      <span>{planCost(tier)}{tier !== 'free' && ' / mo'}</span>
                    </button>
                  ))}
                </div>
              </div>
              <div className="lv-benefits" aria-live="polite">
                {expanded === 'free' && <p>Included with Astradia Free</p>}
                {expanded !== 'free' && <p>{expanded === 'pro' ? 'Everything in Free, plus' : 'Everything in Pro, plus'}</p>}
                {expanded !== 'free' && <p>{PRO_TERMS}{percent > 0 && ' Your first month is discounted, then ' + planPrice(expanded) + '/month.'}</p>}
                <ul>{PLAN_HAS[expanded].map(feature => <li key={feature}>{feature}</li>)}</ul>
                <button className="lv-btn lv-silver" type="button"
                  onClick={() => { features.current?.close(); enter(expanded); }}>
                  {expanded === 'free' ? 'Start free' : 'Continue with ' + tierName(expanded)} <ArrowRight size={17} aria-hidden />
                </button>
              </div>
            </dialog>
            <div className="lv-purchase">
              <p>Pay by card or crypto. Cancel anytime.</p>
              {applied ? (
                <div role="status">
                  <strong>{promoResult.code}</strong> applied{percent > 0 && ' · ' + percent + '% off your first month'}
                  <button type="button" className="lv-remove" onClick={clearPromo}>Remove code</button>
                </div>
              ) : (
                <form onSubmit={e => { e.preventDefault(); void handleApplyPromo(); }}>
                  <div>
                    <input aria-label="Promo code" type="text" placeholder="Promo code" value={promoCode} disabled={promoLoading}
                      onChange={e => { setPromoCode(e.target.value); setPromoResult(null); }} />
                    <button type="submit" disabled={promoLoading || !promoCode.trim()}>{promoLoading ? 'Checking…' : 'Apply'}</button>
                  </div>
                  {promoResult && <p role="alert">{promoResult.error || 'Check the code and try again.'}</p>}
                </form>
              )}
            </div>
          </div>
        </section>
        <section id="iphone" className="lv-beta" aria-label="Astradia previews">
          <div className="lv-wrap">
            <div className="lv-beta-text">
              {content.horizon.map(item => (
                <div key={item.title}>
                  <small>{item.title === 'iPhone App' ? 'TestFlight beta' : 'Coming soon'}</small>
                  <h2>{item.title === 'iPhone App' ? 'Astradia on iPhone' : item.title}</h2>
                  <p>{item.body}</p>
                  {item.title === 'iPhone App' && <a className="lv-link" href="/tarot">Try tarot on the web <ArrowRight size={17} aria-hidden /></a>}
                </div>
              ))}
            </div>
            <img src="/landing/journey-preview.webp" alt="Arcana Journey preview on iPhone, with the Magician and chapter maps" width="800" height="1740" loading="lazy" />
          </div>
        </section>
      </main>

      <footer className="lv-footer">
        <div className="lv-wrap">
          <div className="lv-directory">
            <a className="lv-brand" href="/"><img src="/sirius-logo.jpeg" width="38" height="38" alt="" />Astradia</a>
            <nav aria-label="Astradia tools">
              {FOOT_GROUPS.map(group => <div key={group.title}>
                <h3>{group.title}</h3>
                {group.links.map(([path, name]) => <a href={path} key={path}>{name}</a>)}
              </div>)}
            </nav>
          </div>
          <div className="lv-credit">
            <p>For entertainment and education only. This is not financial advice.</p>
            <p>Powered by Milady</p>
            <a href="#welcome">Back to top <ArrowUp size={16} aria-hidden /></a>
          </div>
          {/* Local development only — stripped from production builds */}
          {import.meta.env.DEV && (
            <button
              style={{ marginTop: 18, background: 'none', border: '1px dashed #a5b0f8', borderRadius: 8, padding: '6px 14px', color: '#cdd6ff', fontSize: 13, fontFamily: 'inherit' }}
              onClick={async () => {
                try {
                  const creds = { email: 'dev@test.local', password: 'devtest1234' };
                  let r = await fetch('/api/auth/login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(creds) });
                  let d = await r.json();
                  if (!d.token) {
                    r = await fetch('/api/auth/register', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(creds) });
                    d = await r.json();
                  }
                  if (d.token) { localStorage.setItem('auth_token', d.token); location.reload(); }
                  else alert('Dev login failed: ' + (d.error || 'unknown'));
                } catch (e) {
                  alert('Dev login failed — is the local API server running? ' + e);
                }
              }}
            >
              ⚡ Dev login (localhost)
            </button>
          )}
        </div>
      </footer>
    </div>
  );
}
