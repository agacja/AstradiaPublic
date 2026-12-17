import type { BotStrategy } from './bot-signal';

const endpoint = '/api/bot-internal/strategy';
const validModes = new Set<BotStrategy>(['revised', 'archived-daily-v1', 'website-backtest-v1']);

async function readMode(response: Response): Promise<BotStrategy> {
  const data = await response.json();
  if (!response.ok || !data.success || !validModes.has(data.mode)) {
    throw new Error(data.error || 'Could not verify the saved bot strategy');
  }
  return data.mode;
}

export async function loadBotStrategy(token: string): Promise<BotStrategy> {
  return readMode(await fetch(endpoint, {
    headers: { Authorization: `Bearer ${token}` }, cache: 'no-store',
  }));
}

export async function saveBotStrategy(token: string, mode: BotStrategy): Promise<BotStrategy> {
  const saved = await readMode(await fetch(endpoint, {
    method: 'POST', cache: 'no-store',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ mode }),
  }));
  // A new read proves the selection survives beyond this component's state.
  const confirmed = await loadBotStrategy(token);
  if (saved !== mode || confirmed !== mode) {
    throw new Error('The selected strategy was not confirmed. Showing the server’s current strategy.');
  }
  return confirmed;
}
