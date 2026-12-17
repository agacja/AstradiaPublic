/**
 * What may be said about the member's open positions.
 *
 * "No positions" is a statement about real money, so it is made only when a
 * read of the positions said so. Before the first answer the positions are
 * being loaded. When reads have failed and none ever answered, they could not
 * be loaded. Once a read has answered, a later failure keeps what it said.
 */
export type PositionsView = 'loading' | 'unread' | 'none' | 'some';

export function positionsView(read: { loaded: boolean; failed: boolean }, count: number): PositionsView {
  if (!read.loaded) return read.failed ? 'unread' : 'loading';
  return count > 0 ? 'some' : 'none';
}

export interface PositionsAnswer<P, S> {
  positions: P[];
  manualCoins: string[];
  accountSummary: S | null;
  /** One of the two order books could not be read: positions there are missing. */
  partial: boolean;
}

/** Shown with a partial answer, whatever it lists: it is not the whole picture. */
export const POSITIONS_PARTIAL = 'Some markets could not be read just now, so positions there are not shown.';

/** Shown with a realized track record that says it is partial (`truncated`):
 *  the fill history was read only in part, so the newest fills are missing
 *  from every figure, and nothing may be said about what did not close. */
export const TRACK_PARTIAL = 'Partial: only part of your fill history could be read just now, so the newest trades are not counted.';

/**
 * What an answer from /api/bot-internal/live-positions says, or null when it
 * says nothing that may be shown: a refusal, a server failure, or a body that
 * is not a list of positions.
 *
 * The server reads two order books. When one of them could not be read it
 * marks the answer `partial`. What it did find is real and replaces what was
 * shown before, so a position closed a moment ago does not linger. It is not
 * the whole picture, though: the screen says so beside it, and an empty
 * partial answer is never worded as "no positions".
 */
export function positionsAnswer<P = unknown, S = unknown>(httpOk: boolean, body: unknown): PositionsAnswer<P, S> | null {
  if (!httpOk || typeof body !== 'object' || body === null) return null;
  const answer = body as { success?: unknown; positions?: unknown; manualCoins?: unknown; accountSummary?: unknown; partial?: unknown };
  if (answer.success !== true || !Array.isArray(answer.positions)) return null;
  return {
    partial: answer.partial === true,
    positions: answer.positions as P[],
    manualCoins: Array.isArray(answer.manualCoins) ? answer.manualCoins.filter((coin): coin is string => typeof coin === 'string') : [],
    accountSummary: typeof answer.accountSummary === 'object' && answer.accountSummary !== null ? answer.accountSummary as S : null,
  };
}
