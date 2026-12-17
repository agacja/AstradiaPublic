// Subscription warning banner: shown in the app shell when a membership ends
// within three days.
import { useAuth } from '../contexts/AuthContext';
import { PLAN_NAME } from '../utils/plans';
import { Button, Icon } from '../redesign/ui';

interface SubscriptionBannerProps {
  onRenewClick?: () => void;
}

export function SubscriptionBanner({ onRenewClick }: SubscriptionBannerProps) {
  const { subscriptionInfo, openAuthModal } = useAuth();

  // Only for what ends in three days or less, and not for what renews itself.
  const { isExpiringSoon, plan, provider } = subscriptionInfo;
  if (!isExpiringSoon || !plan || provider === 'stripe' || provider === 'apple') {
    return null;
  }

  const handleRenewClick = () => {
    if (onRenewClick) {
      onRenewClick();
    } else {
      openAuthModal();
    }
  };

  const formatExpirationDate = (date: Date | null) => {
    if (!date) return '';
    return date.toLocaleDateString('en-GB', { day: 'numeric', month: 'long' });
  };

  const getDaysText = () => {
    if (subscriptionInfo.daysRemaining === null) return 'soon';
    if (subscriptionInfo.daysRemaining === 0) return 'today';
    if (subscriptionInfo.daysRemaining === 1) return 'tomorrow';
    return `in ${subscriptionInfo.daysRemaining} days`;
  };

  const date = formatExpirationDate(subscriptionInfo.endsAt);

  return (
    <div role="status" className="mx-auto mb-8 flex w-full max-w-[1120px] flex-wrap items-center justify-between gap-x-6 gap-y-3 rounded-[20px] border border-line-strong bg-violet-wash px-5 py-4 md:mb-12">
      <p className="flex min-w-0 items-start gap-3 text-[16px] leading-snug text-ink">
        <Icon name="clock" size={20} className="mt-px shrink-0 text-violet-ink" />
        <span>
          Your {PLAN_NAME[plan]} membership ends {getDaysText()}
          {date && <span className="text-ink-2"> ({date})</span>}.
        </span>
      </p>
      <Button size="sm" onClick={handleRenewClick}>
        Renew
      </Button>
    </div>
  );
}
