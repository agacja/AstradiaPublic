/**
 * The most that can be moved out of a balance, as the text for the amount box.
 *
 * Always rounded DOWN to whole cents. Rounding to the nearest cent can round
 * up: a balance of 10.999 became "11.00", more than is there, and the
 * transfer was refused. The amount this returns is never above the balance.
 */
export function maxTransferAmount(available: number): string {
  if (!Number.isFinite(available) || available <= 0) return '0.00';
  let cents = Math.floor(available * 100);
  // Multiplying can land a hair under a whole cent (0.29 * 100 is 28.999…),
  // which would drop a cent that is there. Take it when it is within the balance.
  if ((cents + 1) / 100 <= available) cents += 1;
  // And never the other way: the amount must not exceed the balance.
  while (cents > 0 && cents / 100 > available) cents -= 1;
  return (cents / 100).toFixed(2);
}

/**
 * What can be moved from Perps to Spot.
 *
 * The Perps balance the app shows is the account's value: it includes margin
 * held by open positions and unrealized profit, neither of which can be moved.
 * The exchange's own "withdrawable" figure is what is free. When it is known
 * it is used (never more than the balance shown); otherwise the balance is.
 */
export function perpsTransferable(perpBalance: number, withdrawable: number | null | undefined): number {
  if (typeof withdrawable !== 'number' || !Number.isFinite(withdrawable)) return perpBalance;
  return Math.max(0, Math.min(withdrawable, perpBalance));
}
