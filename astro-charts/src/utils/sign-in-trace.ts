/**
 * Whether this browser may hold a sign-in, or is on its way back from one.
 *
 * The sign-in library (Privy) is only mounted when this says yes or when the
 * visitor presses "Sign in" (see main.tsx). Mounted, it opens a hidden frame
 * on auth.privy.io for every visitor, and that frame reports to a monitoring
 * service ad blockers refuse, so a guest who never meant to sign in saw their
 * browser block something on the first load.
 *
 * The answer errs towards yes. A wrong yes loads the library as before. A
 * wrong no shows a member the guest view until they press "Sign in", which
 * mounts the library and restores their session without asking for anything.
 */

// What a signed-in browser keeps: our own session token, and the library's
// tokens. The last two exist only between leaving for Google and coming back.
const SESSION_KEYS = [
  'auth_token',
  'privy:token',
  'privy:refresh_token',
  'privy:id_token',
  'privy:pat',
  'privy:state_code',
  'privy:code_verifier',
];

// The same tokens when the library is set to keep them in cookies.
const SESSION_COOKIE = /(?:^|;\s*)privy-(?:token|refresh-token|id-token|session)=/;

export interface SignInTraceSource {
  /** `localStorage.getItem`, or anything that reads the same keys. */
  stored: (key: string) => string | null;
  /** `document.cookie`. */
  cookies: string;
  /** `location.search`: a return from Google carries `privy_oauth_*` there. */
  search: string;
}

export function signInMayExist({ stored, cookies, search }: SignInTraceSource): boolean {
  if (search.includes('privy_oauth_')) return true;
  if (SESSION_COOKIE.test(cookies)) return true;
  try {
    return SESSION_KEYS.some((key) => stored(key) !== null);
  } catch {
    // Storage that cannot be read holds no session the library could restore either.
    return false;
  }
}
