/**
 * A wallet balance as it may be shown.
 *
 * A balance that has not been read is not zero. Shown as a zero amount it
 * tells a member there is nothing in the wallet; so until the figure has been
 * read it is shown as a dash.
 */
export function balanceText(known: boolean, amount: number): string {
  return known && Number.isFinite(amount) ? `$${amount.toFixed(2)}` : '—';
}

/**
 * The same check as `balanceText`, with thousands grouped ("$12,480.20").
 * The redesigned trading screens draw every balance through this.
 */
export function balanceUsd(known: boolean, amount: number): string {
  return known && Number.isFinite(amount)
    ? `$${amount.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`
    : '—';
}

export interface WalletBalancesAnswer {
  perpBalance: number;
  spotBalance: number;
}

/**
 * The two balances an answer carries (from the balances read, or from a
 * transfer, which answers with the balances after it), or null when it does
 * not carry them: a refusal, a server failure, or a body without the figures.
 * A missing figure is never read as zero.
 */
export function balancesAnswer(httpOk: boolean, body: unknown): WalletBalancesAnswer | null {
  if (!httpOk || typeof body !== 'object' || body === null) return null;
  const { perpBalance, spotBalance } = body as { perpBalance?: unknown; spotBalance?: unknown };
  if (typeof perpBalance !== 'number' || typeof spotBalance !== 'number') return null;
  if (!Number.isFinite(perpBalance) || !Number.isFinite(spotBalance)) return null;
  return { perpBalance, spotBalance };
}
