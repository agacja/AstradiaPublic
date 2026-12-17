import { useEffect } from 'react';
import { useAuth } from '../contexts/AuthContext';
import { stripeApi } from '../utils/api';
import { clearPendingPayment, renewalPending, watchPaymentAccess } from '../utils/payment-access-watch';

/** Watches for a payment the member started to arrive on their membership.
 *
 * A member without access is looked up while a payment is pending and each
 * time they come back to the page. A paid-up member is looked up only while a
 * payment for another month is being waited for: they are active the whole
 * time, and the watch ends when the month has been added. Otherwise a paid-up
 * member is never looked up, and their account is not reloaded under them. */
export function usePaymentAccessSync() {
  const { user, isSubscribed, refreshAuth } = useAuth();
  const userId = user?.id;
  useEffect(() => {
    if (!userId) return;
    // Access is there, and no further month is on its way: nothing to wait for.
    if (isSubscribed && !renewalPending(userId)) clearPendingPayment(userId);
    return watchPaymentAccess(userId, stripeApi.getSubscriptionStatus, refreshAuth, isSubscribed);
  }, [userId, isSubscribed, refreshAuth]);
}
