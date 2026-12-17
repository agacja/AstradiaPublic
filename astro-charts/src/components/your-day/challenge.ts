export const dailyChallengePath = '/today/challenge';

/** A v1 link pins the public question. Its recipient supplies their own chart. */
export const challengePath = (date: string) => `/challenge/v1/${date}`;
export const challengeLink = (date: string) => `https://astradia.xyz${challengePath(date)}`;

export function challengeDate(path: string): string | null {
  const match = /^\/challenge\/v1\/(\d{4}-\d{2}-\d{2})\/?$/.exec(path);
  if (!match || match[1] < '1800-01-01' || match[1] > '2100-12-31') return null;
  const parsed = new Date(`${match[1]}T12:00:00Z`);
  return Number.isFinite(parsed.getTime()) && parsed.toISOString().slice(0, 10) === match[1] ? match[1] : null;
}

/** Birth inputs stay out of both the link and the progress keys in local storage. */
export async function challengeAnswerKey(member: string | null, birth: string, latitude: number, longitude: number, date: string) {
  if (!globalThis.crypto?.subtle) return null;
  const input = new TextEncoder().encode(JSON.stringify([member, birth, latitude, longitude]));
  const digest = await crypto.subtle.digest('SHA-256', input);
  const scope = Array.from(new Uint8Array(digest), byte => byte.toString(16).padStart(2, '0')).join('');
  return `astr-read-your-chart:v1:${scope}:${date}`;
}

export function savedChoice(key: string | null, choices: { id: string }[]): string | null {
  try {
    const saved = key && localStorage.getItem(key);
    return choices.find(choice => choice.id === saved)?.id ?? null;
  } catch {
    return null;
  }
}

export function saveFirstChoice(key: string | null, choices: { id: string }[], id: string): string {
  const first = savedChoice(key, choices) ?? id;
  try {
    if (key) localStorage.setItem(key, first);
  } catch { /* The answer still works for this visit. */ }
  return first;
}

export type ShareResult = 'idle' | 'copied' | 'manual';

type SharePlatform = { share?: Navigator['share']; clipboard?: Pick<Clipboard, 'writeText'> };

export async function shareChallenge(date: string, question: string, platform: SharePlatform = navigator): Promise<ShareResult> {
  const url = challengeLink(date);
  if (typeof platform.share === 'function') {
    try {
      await platform.share({ title: 'Read Your Chart', text: question, url });
      return 'idle';
    } catch (error) {
      if (error instanceof Error && error.name === 'AbortError') return 'idle';
    }
  }
  try {
    if (!platform.clipboard) return 'manual';
    await platform.clipboard.writeText(url);
    return 'copied';
  } catch {
    return 'manual';
  }
}
