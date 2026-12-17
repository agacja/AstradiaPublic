export type BotSizing = { budget?: number; default?: number; perCoin?: Record<string, number> };
export type SizingChange = { budget: number } | { coin: string; scale: number | null };
const endpoint = '/api/bot-internal/position-sizing';

async function readSizing(response: Response): Promise<BotSizing> {
  const data = await response.json();
  if (!response.ok || !data.success || !data.sizing || typeof data.sizing !== 'object') {
    throw new Error(data.error || 'Could not verify bot position sizing');
  }
  return data.sizing;
}

export async function loadBotSizing(token: string): Promise<BotSizing> {
  return readSizing(await fetch(endpoint, {
    cache: 'no-store', headers: { Authorization: `Bearer ${token}` },
  }));
}

export async function saveBotSizing(token: string, change: SizingChange): Promise<BotSizing> {
  const saved = await readSizing(await fetch(endpoint, {
    method: 'POST', cache: 'no-store',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify(change),
  }));
  const confirmed = await loadBotSizing(token);
  const matches = (s: BotSizing) => 'budget' in change
    ? s.budget === change.budget
    : (s.perCoin?.[change.coin.toUpperCase()] ?? null) === change.scale;
  if (!matches(saved) || !matches(confirmed)) {
    throw new Error('Position sizing was not confirmed. Reload to check the saved setting.');
  }
  return confirmed;
}
