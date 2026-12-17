/**
 * How strongly a signal leans one way: a whole number from 0 to 100, in steps
 * of five.
 *
 * It is the size of the direction the card already shows, the same for every
 * strategy, so it tells a member nothing the card does not and holds no number
 * of the engine's own. It is a strength. It is not a probability of profit,
 * and it is not the signal's `confidence` field.
 */
export function signalStrength(direction: number): number {
  if (!Number.isFinite(direction)) return 0;
  return Math.min(100, Math.max(0, Math.round(Math.abs(direction) / 5) * 5));
}

/** The words a card prints for it. */
export function signalStrengthText(direction: number): string {
  return `Signal strength ${signalStrength(direction)}`;
}

/** The tooltip that goes with the number wherever it is shown. */
export const SIGNAL_STRENGTH_HINT = 'How strongly the signal leans one way. It is not a probability of profit.';
