import { useState, useEffect, useRef, type ReactNode } from 'react';
import { affiliateApi, storedPromoCode, stripeApi, cryptoApi } from '../../utils/api';
import { useAuth } from '../../contexts/AuthContext';
import { markPaymentStarted, paymentLanded } from '../../utils/payment-access-watch';
import { discounted, PLAN_NAME, PRO_TERMS, planPrice, type Plan } from '../../utils/plans';
import { AssetLogo, Button, cn, Icon, Sheet } from '../../redesign/ui';

interface PaymentModalProps {
  plan: Plan;
  onClose: () => void;
  onSuccess: () => void;
}

type PaymentMethod = 'card' | 'crypto';

/** One way to pay: a large choice with its own small visual. */
function Method({ title, detail, visual, busy, disabled, onClick }: { title: string; detail: string; visual: ReactNode; busy: boolean; disabled: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      aria-busy={busy}
      className={cn(
        'flex min-h-[132px] flex-col items-start justify-between gap-5 rounded-[20px] border border-line bg-vellum p-5 text-left transition-colors duration-200',
        'hover:border-line-strong hover:bg-violet-wash disabled:cursor-not-allowed',
        busy && 'border-violet bg-violet-wash',
      )}
    >
      <span className="flex h-6 items-center gap-2 text-ink">{visual}</span>
      <span className="flex flex-col gap-1">
        <span className="text-[18px] font-semibold text-ink">{title}</span>
        <span className="text-[15px] text-ink-2">{busy ? 'Opening the checkout' : detail}</span>
      </span>
    </button>
  );
}

export function PaymentModal({ plan, onClose, onSuccess }: PaymentModalProps) {
  const { user, isSubscribed, setSubscribed, refreshAuth, subscriptionInfo } = useAuth();
  const [selectedMethod, setSelectedMethod] = useState<PaymentMethod | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [cryptoPaymentId, setCryptoPaymentId] = useState<string | null>(null);
  const [cryptoCheckoutUrl, setCryptoCheckoutUrl] = useState<string | null>(null);
  const [checkingPayment, setCheckingPayment] = useState(false);

  // When this membership ended at the moment a crypto payment was started by
  // a member who was already paid up; null for a member who was not.
  const paidUntilAtStart = useRef<number | null>(null);
  const paidUntil = subscriptionInfo.expiresAt?.getTime() ?? null;

  // A member pays for another month in crypto, as a card subscription would
  // charge beside what they have. One who pays for Pro by card keeps that
  // subscription, and changes what it is for.
  const changing = plan === 'markets' && subscriptionInfo.plan === 'pro';
  const byCard = changing && subscriptionInfo.provider === 'stripe';
  const [promo] = useState(storedPromoCode);
  const [percent, setPercent] = useState<number | null>(null);
  useEffect(() => {
    if (!promo || byCard) return;
    let active = true;
    const timer = window.setTimeout(() => { if (active) setPercent(0); }, 8000);
    affiliateApi.validateCode(promo).then(result => {
      if (active) setPercent(result.valid ? result.discountPercent ?? 0 : 0);
    }).catch(() => { if (active) setPercent(0); }).finally(() => window.clearTimeout(timer));
    return () => { active = false; window.clearTimeout(timer); };
  }, [promo, byCard]);
  const note = changing
    ? 'Markets starts now, for one month. Your remaining Pro time is added after it.'
    : plan === 'pro' && subscriptionInfo.plan === 'markets'
      ? 'Pro starts when your Markets time ends.'
      : null;

  // App-level synchronization keeps running even after this modal is closed.
  // A member paying for another month is subscribed all along, so the payment
  // has arrived only once the membership ends later than it did.
  useEffect(() => {
    if (cryptoPaymentId && paymentLanded(isSubscribed, paidUntil, paidUntilAtStart.current)) onSuccess();
  }, [cryptoPaymentId, isSubscribed, paidUntil, onSuccess]);

  const handleCardPayment = async () => {
    setLoading(true);
    setError('');

    try {
      const response = await stripeApi.createCheckout(plan);
      if (response.success && response.checkoutUrl) {
        if (user) markPaymentStarted(user.id);
        window.location.href = response.checkoutUrl;
      } else {
        setError(response.error || 'Failed to create checkout session');
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Payment failed');
    } finally {
      setLoading(false);
    }
  };

  const handleCryptoPayment = async () => {
    setLoading(true);
    setError('');

    try {
      const renewingFrom = isSubscribed ? paidUntil : null;
      const response = await cryptoApi.createPayment(plan);
      if (response.success && response.checkoutUrl) {
        paidUntilAtStart.current = renewingFrom;
        if (user) markPaymentStarted(user.id, renewingFrom);
        setCryptoPaymentId(response.paymentId || null);
        setCryptoCheckoutUrl(response.checkoutUrl);
        // Open NOWPayments checkout in new tab
        window.open(response.checkoutUrl, '_blank');
      } else {
        setError(response.error || 'Failed to create payment');
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to create payment');
    } finally {
      setLoading(false);
    }
  };

  const handleUpgrade = async () => {
    setLoading(true);
    setError('');
    try {
      await stripeApi.upgrade();
      onSuccess();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'The plan could not be changed. Try again in a moment.');
    } finally {
      setLoading(false);
    }
  };

  const handleManualCheck = async () => {
    if (!cryptoPaymentId) return;

    setCheckingPayment(true);
    setError('');
    try {
      const result = await cryptoApi.getPaymentStatus(cryptoPaymentId);
      // The server answers "finished" once the month has been granted,
      // "failed" for a payment that failed or ran out, and "waiting" before.
      if (result.status === 'finished') {
        setSubscribed(true, undefined, plan);
        // The payment is confirmed. A membership refresh that cannot reach
        // the server changes nothing about that, and must not be reported as
        // a failed payment.
        await refreshAuth().catch(() => {});
        onSuccess();
      } else if (result.status === 'failed') {
        setError('This payment failed or ran out of time. Start a new one.');
      } else {
        setError('Payment not confirmed yet. A crypto payment takes a few minutes to settle after it is sent; the full amount must arrive.');
      }
    } catch {
      setError('Failed to verify payment');
    } finally {
      setCheckingPayment(false);
    }
  };

  const handleMethodSelect = (method: PaymentMethod) => {
    setSelectedMethod(method);
    setError('');
    setCryptoPaymentId(null);
    setCryptoCheckoutUrl(null);

    if (method === 'card') {
      handleCardPayment();
    } else {
      handleCryptoPayment();
    }
  };

  const chooseAgain = () => {
    setCryptoCheckoutUrl(null);
    setCryptoPaymentId(null);
    setSelectedMethod(null);
    setError('');
  };

  return (
    <Sheet open onClose={onClose} title={`Astradia ${PLAN_NAME[plan]}`} description={`${planPrice(plan)} a month`}>
      <div className="flex flex-col gap-5">
        {error && (
          <p role="alert" className="flex items-start gap-3 rounded-[16px] bg-rose-soft px-4 py-3 text-[15px] leading-normal text-rose-ink">
            <Icon name="alert" size={18} className="mt-0.5 shrink-0" />
            <span>{error}</span>
          </p>
        )}

        {byCard ? (
          <div className="flex flex-col items-start gap-5">
            <p className="text-[17px] leading-relaxed text-ink-2">
              Stripe charges the difference for the days left on your current plan. Markets then renews at {planPrice('markets')} a month.
            </p>
            <Button icon="check" onClick={handleUpgrade} disabled={loading} aria-busy={loading}>
              {loading ? 'Changing your plan' : 'Change to Markets'}
            </Button>
          </div>
        ) : !cryptoCheckoutUrl ? (
          <div className="flex flex-col gap-4">
            {promo && (
              <p className="text-[16px] font-medium text-violet-ink" role="status">
                {percent === null ? 'Checking your promo code…' : percent > 0
                  ? <>First month with {promo} for ${discounted(plan, percent)}. Then {planPrice(plan)} a month.</>
                  : 'Check the final price at checkout. No discount confirmed.'}
              </p>
            )}
            {plan === 'pro' && <p className="text-[16px] text-ink-2">{PRO_TERMS}</p>}
            {!isSubscribed && <p className="text-[16px] text-ink-2">Card payments renew monthly. Crypto buys one month at a time.</p>}
            {note && <p className="text-[17px] leading-relaxed text-ink-2">{note}</p>}
            <div className={cn('grid grid-cols-1 gap-3', !isSubscribed && 'sm:grid-cols-2')}>
              {!isSubscribed && (
                <Method
                  title="Card"
                  detail="Visa, Mastercard, Amex"
                  visual={<Icon name="card" size={24} />}
                  busy={loading && selectedMethod === 'card'}
                  disabled={loading || (!!promo && percent === null)}
                  onClick={() => handleMethodSelect('card')}
                />
              )}
              <Method
                title="Crypto"
                detail="BTC, ETH, USDT and 200+ coins"
                visual={
                  <>
                    <AssetLogo symbol="BTC" size={22} />
                    <AssetLogo symbol="ETH" size={22} />
                    <AssetLogo symbol="USDT" size={22} />
                  </>
                }
                busy={loading && selectedMethod === 'crypto'}
                disabled={loading || (!!promo && percent === null)}
                onClick={() => handleMethodSelect('crypto')}
              />
            </div>
          </div>
        ) : (
          <div className="flex flex-col gap-5">
            <div className="flex flex-col gap-1.5">
              <p className="text-[18px] font-semibold text-ink">Your crypto checkout opened in a new tab.</p>
              <p className="text-[16px] leading-relaxed text-ink-2">Send the payment there, then come back and confirm it here.</p>
            </div>
            <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
              <Button icon="check" onClick={handleManualCheck} disabled={checkingPayment}>
                {checkingPayment ? 'Checking the payment' : 'I have paid'}
              </Button>
              <a
                href={cryptoCheckoutUrl}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex min-h-11 items-center gap-2 rounded-[10px] text-[16px] font-semibold text-violet-ink transition-colors hover:text-violet-deep"
              >
                Open the payment page
                <Icon name="arrowUpRight" size={18} />
              </a>
            </div>
            <Button variant="text" icon="arrowLeft" onClick={chooseAgain} className="self-start">
              Choose another method
            </Button>
          </div>
        )}
      </div>
    </Sheet>
  );
}
