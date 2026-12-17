import { outcomeUnknown } from './order-attempt';

/**
 * Saves a member's choice to let the bot trade a coin, or not.
 *
 * The choice is saved by two requests: the first records it, the second
 * writes the list of coins the bot trades and answers with that list. It is
 * saved only when both are answered with success. When the first went
 * through and the second did not, part of the change is on the server and
 * part may not be: that is not a success, and what the server now holds has
 * to be read again before the switch can show anything.
 */
export type CoinSwitchResult =
  | { saved: true; enabledCoins: string[] | null }
  | { saved: false; step: 'choice' | 'list'; status: number | 'network' };

export type CoinSwitchFailure = Extract<CoinSwitchResult, { saved: false }>;

export async function saveCoinSwitch(token: string, userId: string, coin: string, enabled: boolean): Promise<CoinSwitchResult> {
  const post = async (url: string, body: unknown): Promise<{ ok: boolean; status: number | 'network'; data: unknown }> => {
    try {
      const response = await fetch(url, {
        method: 'POST',
        headers: { 'Authorization': `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      });
      return { ok: response.ok, status: response.status, data: response.ok ? await response.json().catch(() => null) : null };
    } catch {
      return { ok: false, status: 'network', data: null };
    }
  };

  // First, save the member's on/off choice for this coin. These are the only
  // fields the server reads: whose coin, which coin, and the member's choice.
  const choice = await post('/api/bot-internal/signal/update', { userId, coin, enabled });
  if (!choice.ok) return { saved: false, step: 'choice', status: choice.status };

  // Also toggle the coin in bot_enabled_coins (database persistence)
  const list = await post('/api/trading-config/toggle-coin', { coin, enabled });
  if (!list.ok) return { saved: false, step: 'list', status: list.status };

  const coins = (list.data as { enabledCoins?: unknown } | null)?.enabledCoins;
  return { saved: true, enabledCoins: Array.isArray(coins) ? coins.filter((c): c is string => typeof c === 'string') : null };
}

/**
 * Whether the server turned the choice down before saving any of it. Only
 * then is the switch known to be where it was. A failure of the second
 * request, or a first request that got no answer, a server failure, a timeout
 * or "too many requests", leaves it unknown what the server holds.
 */
export function coinSwitchRefused(failure: CoinSwitchFailure): boolean {
  return failure.step === 'choice' && !outcomeUnknown(failure.status);
}

/** What the member is told when the choice was not saved, or is not known to be. */
export function coinSwitchFailureText(coin: string, failure: CoinSwitchFailure): string {
  const answer = failure.status === 'network' ? 'no answer' : `HTTP ${failure.status}`;
  return coinSwitchRefused(failure)
    ? `Toggle failed for ${coin} — the server did not save it (${answer}). Try again in a moment.`
    : `The change to ${coin} may not have been saved (${answer}). Check the switch before trying again.`;
}

/**
 * Whether a change that was not confirmed turned out to be saved: after it,
 * the server lists the coin where the member put it. The first of the two
 * requests records the choice on its own; the second writes the same choice
 * again and answers with the list, and is turned away while the account is in
 * the middle of a trade. A switch always changes the state, so a list that
 * shows the new state means the change is there.
 */
export function coinSwitchLanded(coin: string, enabled: boolean, coinsNow: ReadonlySet<string> | null): boolean {
  return coinsNow !== null && coinsNow.has(coin) === enabled;
}
