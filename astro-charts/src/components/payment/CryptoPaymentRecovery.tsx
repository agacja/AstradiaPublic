import { useId, useState } from 'react';
import type { FormEvent } from 'react';
import { cryptoApi } from '../../utils/api';
import { Button, Disclosure, Field, TextInput } from '../../redesign/ui';

export function CryptoPaymentRecovery({ onRestored }: { onRestored: () => Promise<void> }) {
  const [paymentId, setPaymentId] = useState('');
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState('');
  const inputId = useId();

  const restore = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (checking) return;
    setChecking(true);
    setError('');
    try {
      const result = await cryptoApi.reconcilePayment(paymentId.trim());
      if (result.status !== 'completed') {
        setError('NOWPayments has not confirmed this payment yet.');
      } else if (!result.subscriptionActive) {
        setError('This payment was already credited and its subscription has expired.');
      } else {
        await onRestored();
      }
    } catch {
      setError('Could not verify this payment for your account. Check the Payment ID and try again.');
    } finally {
      setChecking(false);
    }
  };

  return (
    <Disclosure title="Already paid with crypto?">
      <form onSubmit={restore} className="flex max-w-[560px] flex-col gap-4 pb-2 pt-1">
        <p className="text-[16px] leading-relaxed text-ink-2">Enter the Payment ID from your NOWPayments receipt. Nothing is charged again.</p>
        <Field label="NOWPayments Payment ID" htmlFor={inputId} error={error || undefined}>
          <TextInput
            id={inputId}
            value={paymentId}
            onChange={(event) => setPaymentId(event.target.value)}
            inputMode="numeric"
            pattern="[0-9]{1,20}"
            maxLength={20}
            required
            disabled={checking}
            autoComplete="off"
            className="max-w-[320px] tabular-nums"
          />
        </Field>
        <Button type="submit" variant="quiet" disabled={checking} className="self-start">
          {checking ? 'Checking the payment' : 'Restore access'}
        </Button>
      </form>
    </Disclosure>
  );
}
