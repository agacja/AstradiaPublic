/**
 * Keeps a manual order from being placed twice.
 *
 * The server remembers an order by the key sent with it: the same key again
 * returns the first order's result instead of placing a second one. So the
 * key must stay the same for as long as it is not known whether the first
 * attempt went through, and change only when it is known that it did (the
 * order is done) or that it did not (the server refused it before sending).
 */
export type OrderBody = { coin: string; isBuy: boolean; size: number; leverage: number; reduceOnly: boolean };
export type OrderAttempt = { key: string; intent: string; body: OrderBody };

/**
 * What the member asked for, as they entered it. The size in units is worked
 * out from a moving price, so it is not part of this: the same amount entered
 * again is the same order.
 */
export function orderIntent(coin: string, isBuy: boolean, amount: string | number, leverage: number, reduceOnly: boolean): string {
  return [coin, isBuy ? 'buy' : 'sell', String(amount).trim(), leverage, reduceOnly ? 'reduce' : 'open'].join('|');
}

/**
 * The attempt to send. Repeating an order whose outcome is unknown sends the
 * earlier attempt again, exactly: same key, same body. Anything else is a new
 * attempt with a new key.
 */
export function nextAttempt(unknown: OrderAttempt | null, intent: string, body: OrderBody, newKey: () => string): OrderAttempt {
  if (unknown && unknown.intent === intent) return unknown;
  return { key: newKey(), intent, body };
}

/**
 * Codes with which the server says, whatever the status, that it did nothing:
 * the account was busy and the request was turned away at the door, the
 * order was stopped before sending or refused by the exchange, or the service
 * is holding back every order that opens or adds and this one was not placed.
 * The server's sentence says which, and the page shows it.
 */
const NOTHING_DONE = ['ACCOUNT_BUSY', 'ORDER_NOT_PLACED', 'NEW_POSITIONS_HELD'];

/** The stable code of a server answer, if it carries one. */
export function answerCode(body: unknown): string | undefined {
  const code = typeof body === 'object' && body !== null ? (body as { code?: unknown }).code : undefined;
  return typeof code === 'string' ? code : undefined;
}

/**
 * Whether an answer leaves it unknown if the order was placed. No answer at
 * all, a server failure, a timeout, "too many requests", and "already
 * submitted" (409: the first attempt is still running, or ended without a
 * recorded result) all do. Only a success, a refusal before sending, or an
 * answer whose code says nothing was done settle it.
 */
export function outcomeUnknown(status: number | 'network', code?: string): boolean {
  if (code !== undefined && NOTHING_DONE.includes(code)) return false;
  return status === 'network' || status >= 500 || status === 408 || status === 409 || status === 429;
}

/**
 * Whether an answer was given without the server looking at the order's own
 * record: the account was busy, or the request was turned away for its
 * session or membership. Such an answer says this request did nothing. It
 * says nothing about an earlier send of the same order, which may be the very
 * thing keeping the account busy. So when it answers a repeat of an order
 * whose outcome is unknown, that order stays unknown and keeps its key;
 * forgetting it would let the next press place the order a second time.
 *
 * "New positions are held back" is not such an answer. The server gives it
 * only once it holds the account and has looked the order up under its key:
 * an earlier send that was placed answers with its result, and one that may
 * have been placed answers "already submitted" (409), whatever is held back.
 */
export function answeredUnseen(status: number | 'network', code?: string): boolean {
  return code === 'ACCOUNT_BUSY' || status === 401 || status === 402 || status === 403;
}

/**
 * What an answer that is not a success leaves known about the attempt it
 * answers, and so what the page does with that attempt.
 *
 * - `unknown`: the order may have been placed. The attempt is remembered, and
 *   pressing again sends it again, exactly.
 * - `unseen`: this request did nothing, but it repeated an attempt whose
 *   outcome is unknown and the answer never looked at that one. The attempt
 *   stays remembered, as it was.
 * - `refused`: nothing was placed. The attempt is forgotten, and the same
 *   order entered again is a new one.
 *
 * `repeat` says the attempt sent was one whose outcome was unknown.
 */
export type Refusal = 'unknown' | 'unseen' | 'refused';
export function refusalOf(repeat: boolean, status: number | 'network', code?: string): Refusal {
  if (outcomeUnknown(status, code)) return 'unknown';
  if (repeat && answeredUnseen(status, code)) return 'unseen';
  return 'refused';
}
