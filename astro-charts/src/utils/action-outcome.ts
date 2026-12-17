import { answerCode, outcomeUnknown } from './order-attempt';

/**
 * What is known about an action on the member's account (closing a position,
 * moving funds) once its request has ended.
 *
 * - `done`: the server said it did it.
 * - `refused`: the server said no. Nothing happened.
 * - `unsure`: no answer arrived, or the server failed, timed out or was too
 *   busy. The server may have carried the action out all the same, so this is
 *   never reported as a failure: the member is told it may have gone through
 *   and to check before trying again. Trying again blindly can do it twice.
 */
export type ActionOutcome = 'done' | 'refused' | 'unsure';

export function actionOutcome(status: number | 'network', body: unknown): ActionOutcome {
  if (status === 'network') return 'unsure';
  const answered = typeof body === 'object' && body !== null ? (body as { success?: unknown }).success : undefined;
  const accepted = status >= 200 && status < 300;
  if (accepted && answered === true) return 'done';
  if (outcomeUnknown(status, answerCode(body))) return 'unsure';
  // Accepted, but the answer could not be read: that is not the server saying no.
  if (accepted && typeof answered !== 'boolean') return 'unsure';
  return 'refused';
}

/** The reason the server gave for a refusal, if it gave one. */
export function refusalReason(body: unknown): string | null {
  const reason = typeof body === 'object' && body !== null ? (body as { error?: unknown }).error : null;
  return typeof reason === 'string' && reason ? reason : null;
}

export const CLOSE_UNSURE = (coin: string) =>
  `The close of ${coin} may have gone through. Check your positions before trying again.`;
export const TRANSFER_UNSURE = 'This transfer may have gone through. Check your balances before trying again.';
