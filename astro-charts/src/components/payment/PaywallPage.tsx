import { useState } from 'react';
import { useAuth } from '../../contexts/AuthContext';
import { PaymentModal } from './PaymentModal';
import { planReview } from './plan-review';
import { CryptoPaymentRecovery } from './CryptoPaymentRecovery';
import { itemOf, type TabType } from '../../redesign/shell/nav';
import { offerOf, PLAN_HAS, PLAN_NAME, planPrice, PRO_HEADLINE, PRO_TERMS, renewsItself, type Plan } from '../../utils/plans';
import { AssetLogo, Button, cn, Icon, NightPanel, Page, PageHeader, Panel } from '../../redesign/ui';

/** What a paid screen is, for a member who tried to open it without its plan. */
const LOCKED_LEAD: Partial<Record<TabType, string>> = {
  mycalendar: 'Every day of the month read from your own chart: good days, hard days, and why.',
  wellbeing: 'A private journal, a sleep diary, daily reflections and the lunar calendar.',
  'astromap-live': 'The general energy of each place in the world right now and what it means, from astrocartography lines that move with the real sky.',
  medical: 'Explore how traditional astrology links the Moon, the sixth house and the body. For reflection only.',
  oracle: 'See what your chart says about love, work and wealth. Come back with another question whenever you like.',
  signals: 'An astrological reading of crypto, stocks, indices and commodities. It scores their potential performance on the markets, for educational purposes.',
  crypto: 'The birth chart of each coin, its houses and its transits today.',
  commodities: 'The birth charts of gold, silver and oil, with their transits today.',
  comparison: 'Your birth chart compared with each asset.',
  custom: 'Add your own asset and read its chart.',
  trump: 'Trump’s chart against today’s sky, and what it means for the markets.',
  clanker: 'A bot that trades the signals on your own account.',
  'manual-trade': 'Trade yourself, with the signals beside you.',
};

const longDate = (d: Date | null) => (d ? d.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' }) : '');

/** One of the two plans: its price, what it opens, and what the member can do about it. */
function PlanPanel({ plan, onChoose }: { plan: Plan; onChoose: (plan: Plan) => void }) {
  const { subscriptionInfo } = useAuth();
  const { action, note } = offerOf(plan, subscriptionInfo, longDate);
  const night = plan === 'markets';
  const renewing = subscriptionInfo.plan === plan && renewsItself(subscriptionInfo);
  const Surface = night ? NightPanel : Panel;
  return (
    <Surface className="flex flex-col">
      <div className="flex h-full flex-col gap-7">
        <div className="flex flex-col gap-2">
          <h2 className={cn('text-[17px] font-semibold', night ? 'text-night-ink-2' : 'text-violet-ink')}>Astradia {PLAN_NAME[plan]}</h2>
          {renewing ? (
            <p className="font-display text-[36px] leading-tight">Current plan</p>
          ) : (
            <p className="flex flex-wrap items-baseline gap-x-3">
              <span className={cn('font-display text-[56px] leading-none lining-nums md:text-[68px]', night ? 'text-night-ink' : 'text-ink')}>{planPrice(plan)}</span>
              <span className={cn('text-[17px]', night ? 'text-night-ink-2' : 'text-ink-2')}>a month</span>
            </p>
          )}
        </div>
        <div className="flex flex-col gap-4">
          <p className={cn('text-[17px]', night ? 'text-night-ink-2' : 'text-ink-2')}>{night ? 'Everything in Pro, plus' : 'Everything in Free, plus'}</p>
          <ul className="m-0 flex list-none flex-col gap-2.5 p-0">
            {PLAN_HAS[plan].map((line) => (
              <li key={line} className={cn('flex items-start gap-3 text-[17px] leading-snug', night ? 'text-night-ink' : 'text-ink')}>
                <Icon name="check" size={18} className={cn('mt-0.5 shrink-0', night ? 'text-gold-bright' : 'text-violet-ink')} />
                {line}
              </li>
            ))}
          </ul>
        </div>
        <div className="mt-auto flex flex-col items-start gap-3">
          {note && <p className={cn('text-[16px] leading-relaxed', night ? 'text-night-ink-2' : 'text-ink-2')}>{note}</p>}
          {action && (
            <Button variant={night ? 'night' : undefined} size="lg" onClick={() => onChoose(plan)}>
              {action}
            </Button>
          )}
        </div>
      </div>
    </Surface>
  );
}

interface PaywallPageProps {
  /** The paid screen the member tried to open, if any. */
  lockedTab?: TabType;
  /** A name for the locked part when it is narrower than the screen ("Kabbalah market readings"). */
  lockedLabel?: string;
  /** The plan that screen is part of. */
  needs: Plan;
  onBack?: () => void;
}

/**
 * The membership page: the two plans side by side, each with its price, what
 * it opens and the one action, and the crypto receipt recovery under them.
 */
export function PaywallPage({ lockedTab, lockedLabel, needs, onBack }: PaywallPageProps) {
  const { refreshAuth, subscriptionInfo } = useAuth();
  const [choosing, setChoosing] = useState<Plan | null>(null);
  const { plan, isExpired, isExpiringSoon, endsAt } = subscriptionInfo;
  const locked = lockedTab ? itemOf(lockedTab) : undefined;
  const review = lockedTab ? null : planReview(window.location);
  const order: Plan[] = review?.tier === 'markets' ? ['markets', 'pro'] : ['pro', 'markets'];
  const paid = endsAt ? `, paid through ${longDate(endsAt)}` : '';

  const handlePaymentSuccess = async () => {
    setChoosing(null);
    // A refresh that cannot reach the server leaves the member signed in.
    await refreshAuth().catch(() => {});
  };

  const title = locked
    ? `${lockedLabel ?? locked.label} ${lockedLabel ? 'are' : 'is'} part of Astradia ${PLAN_NAME[needs]}`
    : plan && isExpiringSoon
      ? 'Add a month to your membership'
      : plan
        ? `Your ${PLAN_NAME[plan]} membership is active`
        : isExpired
          ? 'Your membership has ended'
          : review ? `Review Astradia ${PLAN_NAME[review.tier]}` : PRO_HEADLINE;
  const lead = locked
    ? (lockedLabel ? 'The same assets, read through the seven planets of Kabbalah.' : lockedTab && LOCKED_LEAD[lockedTab]) ?? ''
    : plan && isExpiringSoon
      ? `${PLAN_NAME[plan]} is active${paid}. A month you pay now is added to it.`
      : plan
        ? `Pro is active${paid}. Markets adds the readings of the assets and the trading tools.`
        : isExpired
          ? 'Choose a plan to continue.'
          : review
            ? 'Review what’s included before choosing how to pay. ' + PRO_TERMS
            : 'Personal astrology, tarot, relationship readings and astro maps in one subscription. ' + PRO_TERMS;

  return (
    <Page>
      <PageHeader title={title} lead={lead}>
        {plan && !locked && onBack && (
          <Button variant="text" icon="arrowLeft" onClick={onBack}>
            Back to the app
          </Button>
        )}
      </PageHeader>

      <div data-settle className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        {order.map(tier => <PlanPanel key={tier} plan={tier} onChoose={setChoosing} />)}
      </div>

      <div data-settle className="-mt-6 flex flex-wrap items-center gap-x-8 gap-y-3 text-[15px] text-ink-2 md:-mt-10">
        <p className="flex items-center gap-3">
          <Icon name="card" size={20} className="text-ink" />
          Card, through Stripe
        </p>
        <p className="flex flex-wrap items-center gap-3">
          <span className="flex items-center gap-1.5 text-ink">
            <AssetLogo symbol="BTC" size={18} />
            <AssetLogo symbol="ETH" size={18} />
            <AssetLogo symbol="USDT" size={18} />
          </span>
          Crypto, through NOWPayments
        </p>
      </div>

      <div data-settle className="-mt-6 md:-mt-10">
        <CryptoPaymentRecovery onRestored={handlePaymentSuccess} />
      </div>

      {choosing && <PaymentModal plan={choosing} onClose={() => setChoosing(null)} onSuccess={handlePaymentSuccess} />}
    </Page>
  );
}

/** The membership page for a member who has everything. */
export function MembershipActive({ onContinue }: { onContinue: () => void }) {
  const { subscriptionInfo } = useAuth();
  const { endsAt, expiresAt } = subscriptionInfo;
  const then = endsAt && expiresAt && endsAt < expiresAt ? ` After that you have Pro, through ${longDate(expiresAt)}.` : '';
  return (
    <Page>
      <PageHeader title="Your Markets membership is active" lead={`You have everything.${endsAt ? ` Paid through ${longDate(endsAt)}.` : ''}${then}`}>
        <Button onClick={onContinue}>Continue to the app</Button>
      </PageHeader>
    </Page>
  );
}

/** A paid or personal screen opened without an account. `needs` is the plan it is part of, if it is part of one. */
export function GuestGate({ tab, needs, onSignIn, onContinue }: { tab: TabType; needs: Plan | null; onSignIn: () => void; onContinue: () => void }) {
  const review = tab === 'upgrade' ? planReview(window.location) : null;
  const tier = review?.tier ?? needs;
  const title = review
    ? `Continue with Astradia ${PLAN_NAME[review.tier]}`
    : tab === 'upgrade' ? PRO_HEADLINE
    : tab === 'dashboard' ? 'Friends and synastry' : `${itemOf(tab)?.label ?? 'This page'} is part of Astradia ${PLAN_NAME[needs ?? 'pro']}`;
  const text = review
    ? 'Sign in or create a free account to review your plan. You can still change it before checkout.'
    : tab === 'upgrade'
      ? 'Personal astrology, tarot, relationship readings and astro maps in one subscription.'
    : needs
      ? `${LOCKED_LEAD[tab] ?? ''} Create a free account first, then choose a plan.`.trim()
      : 'Create a free account to save your chart and add friends.';
  return (
    <Page>
      <Panel data-settle className="flex flex-col items-start gap-5">
        <h1 className="font-display text-[34px] leading-[1.06] text-ink md:text-[52px]">{title}</h1>
        <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2 md:text-[19px]">{text}</p>
        {tier && (
          <div className="flex max-w-[56ch] flex-col gap-1 text-[16px] text-ink">
            <strong>Astradia {PLAN_NAME[tier]} · {planPrice(tier)} a month</strong>
            <p>{PRO_TERMS}</p>
            {!review && <a className="inline-flex min-h-11 items-center font-semibold text-violet-ink" href="/#pricing">Compare plans</a>}
          </div>
        )}
        <div className="flex flex-col items-start gap-2">
          <Button size="lg" icon="user" onClick={onSignIn}>
            {review ? 'Sign in or join free' : 'Create a free account or sign in'}
          </Button>
          {review ? (
            <a className="inline-flex min-h-11 items-center gap-2 font-semibold text-violet-ink hover:text-violet-deep" href={review.backToPlans}>
              <Icon name="arrowLeft" size={18} /> Back to plans
            </a>
          ) : (
            <Button variant="text" onClick={onContinue}>
              Continue without an account
            </Button>
          )}
        </div>
      </Panel>
    </Page>
  );
}
