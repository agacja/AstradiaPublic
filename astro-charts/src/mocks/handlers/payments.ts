import type { MockRoute } from '../fetch';

// TODO(redesign): checkout and crypto payments. The real routes hand off to
// Stripe and NOWPayments; the mock sends both "checkouts" to a page of this
// app so the flow can be clicked end to end without leaving it.
//
// Crypto: the first "I have paid" check answers "not confirmed yet", the
// second answers "finished", so both states can be seen. Restoring access
// works with any numeric ID except 0 (which shows the "not confirmed" error).

let statusChecks = 0;

export const paymentsRoutes: MockRoute[] = [
  {
    method: 'POST',
    path: '/stripe/create-checkout',
    delay: 900,
    handler: () => ({ success: true, sessionId: 'cs_mock_1', checkoutUrl: `${window.location.origin}/upgrade?plan=pro&checkout=mock-card` }),
  },
  {
    method: 'GET',
    path: '/stripe/subscription-status',
    handler: () => ({ status: 'active', expiresAt: new Date(Date.now() + 27 * 86_400_000).toISOString() }),
  },
  {
    method: 'POST',
    path: '/nowpayments/create-payment',
    delay: 900,
    handler: () => {
      statusChecks = 0;
      return { success: true, paymentId: '5077214863', checkoutUrl: `${window.location.origin}/upgrade?checkout=mock-crypto` };
    },
  },
  {
    method: 'GET',
    path: /^\/nowpayments\/payment-status\/\d+$/,
    delay: 800,
    handler: () => {
      statusChecks += 1;
      return statusChecks < 2
        ? { success: true, status: 'waiting', payment: { id: '5077214863', status: 'waiting', payCurrency: 'usdttrc20', payAmount: 19.99, actuallyPaid: 0 } }
        : { success: true, status: 'finished', payment: { id: '5077214863', status: 'finished', payCurrency: 'usdttrc20', payAmount: 19.99, actuallyPaid: 19.99 } };
    },
  },
  {
    method: 'POST',
    path: '/nowpayments/reconcile',
    delay: 900,
    handler: (req) => {
      const id = String((req.body as { paymentId?: string } | null)?.paymentId ?? '');
      return id === '0'
        ? { success: true, status: 'waiting', subscriptionActive: false, expiresAt: null }
        : { success: true, status: 'completed', subscriptionActive: true, expiresAt: new Date(Date.now() + 30 * 86_400_000).toISOString() };
    },
  },
];
