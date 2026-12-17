/**
 * Whether a failed session check means the server refused the session.
 *
 * Only "not signed in" (401) and "not allowed" (403) do. No answer at all, a
 * server failure, a timeout or "too many requests" say nothing about the
 * session: the member is as signed in as they were before the check.
 */
export function sessionRejected(error: unknown): boolean {
  const status = (error as { status?: unknown } | null | undefined)?.status;
  return status === 401 || status === 403;
}

/**
 * Whether the server turned a sign-in down for good.
 *
 * A sign-in is a request the server can refuse for reasons other than "not
 * signed in": the wallet belongs to another account (409), the request is
 * malformed (400). Asking again gets the same answer, so these are refusals
 * too. "Timed out" (408) and "too many requests" (429) are not: like a server
 * failure or no answer at all, they say nothing about the member.
 */
export function signInRefused(error: unknown): boolean {
  const status = (error as { status?: unknown } | null | undefined)?.status;
  return typeof status === 'number' && status >= 400 && status < 500 && status !== 408 && status !== 429;
}

/**
 * Checks the session with the server and applies the answer.
 *
 * - The server confirms it: `valid` gets the member.
 * - The server refuses it (401 or 403, or an answer that names no member):
 *   `invalid` ends the session. `refused` says which failures are refusals;
 *   a sign-in passes `signInRefused`.
 * - The check could not be completed: nothing is touched, and the error is
 *   thrown so the caller knows the membership was not refreshed and can try
 *   again. A network blip must never sign a member out.
 */
export async function refreshSession<U>(
  verify: () => Promise<{ success: boolean; user?: U | null }>,
  on: { valid: (user: U) => void; invalid: () => void },
  refused: (error: unknown) => boolean = sessionRejected,
): Promise<void> {
  let answer: { success: boolean; user?: U | null };
  try {
    answer = await verify();
  } catch (error) {
    if (!refused(error)) throw error;
    on.invalid();
    return;
  }
  if (answer.success && answer.user) on.valid(answer.user);
  else on.invalid();
}
