import { reconnectDelay } from './reconnect-delay';

/**
 * Keeps trying to read something the page cannot be shown correctly without.
 *
 * A read that fails is tried again after a wait that grows with each failure
 * in a row (three seconds, doubling, never more than thirty), so a server that
 * is busy or down is asked a couple of times a minute and not hammered. A
 * read that works ends the waiting, and the count starts again.
 */
export interface RetryingRead {
  /** Read now, replacing a retry that was waiting. Resolves to whether it worked. */
  run: () => Promise<boolean>;
  /** End it: nothing that was waiting runs, and a read in flight schedules nothing. */
  stop: () => void;
}

export function retryingRead(
  read: () => Promise<boolean>,
  delay: (failedAttempts: number) => number = reconnectDelay,
): RetryingRead {
  let failed = 0;
  let stopped = false;
  let waiting: ReturnType<typeof setTimeout> | undefined;
  const cancelWaiting = () => {
    clearTimeout(waiting);
    waiting = undefined;
  };
  const run = async (): Promise<boolean> => {
    cancelWaiting();
    let ok = false;
    try { ok = await read(); } catch { ok = false; }
    if (stopped) return ok;
    // Another read may have finished while this one was in flight; whichever
    // answers last decides, and only one retry is ever waiting.
    cancelWaiting();
    if (ok) failed = 0;
    else waiting = setTimeout(() => { void run(); }, delay(failed++));
    return ok;
  };
  return { run, stop: () => { stopped = true; cancelWaiting(); } };
}
