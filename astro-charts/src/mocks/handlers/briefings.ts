import type { MockRoute } from '../fetch';

// TODO(redesign): the daily audio briefing. The real one is written server-side
// and narrated by ElevenLabs; the mock answers with a fixed transcript and a
// short synthesised chime so the "Listen" flow can be tried end to end.

const today = () => new Date().toISOString().slice(0, 10);
let generated = false;

const briefing = () => ({
  id: `mock-briefing-${today()}`,
  date: today(),
  estimatedSeconds: 104,
  status: generated ? 'ready' : 'available',
  canGenerate: true,
  transcript:
    'Good morning, Maya. The Moon moves through your ninth house today, so the day leans toward learning, long conversations and plans that reach a little further than usual. ' +
    'Venus is in a gentle trine to your natal Sun: people are easier to reach, and a kind word goes further than a clever one. ' +
    'The one friction point is Mars squaring your Mercury in the afternoon. You may want to answer quickly; give it an hour first. ' +
    'Money matters are steady. Nothing in your money houses asks for a decision today, so it is a good day to review rather than to act. ' +
    'Tonight the Moon reaches the top of your chart. Finish one thing before you start another. That is your briefing for today.',
});

/** A 2.5 second, softly faded 528 Hz tone as a WAV file. */
function chime(): Blob {
  const rate = 22050;
  const seconds = 2.5;
  const n = Math.floor(rate * seconds);
  const buffer = new ArrayBuffer(44 + n * 2);
  const view = new DataView(buffer);
  const text = (offset: number, value: string) => [...value].forEach((ch, i) => view.setUint8(offset + i, ch.charCodeAt(0)));
  text(0, 'RIFF');
  view.setUint32(4, 36 + n * 2, true);
  text(8, 'WAVE');
  text(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  text(36, 'data');
  view.setUint32(40, n * 2, true);
  for (let i = 0; i < n; i++) {
    const t = i / rate;
    const envelope = Math.min(1, t / 0.3) * Math.min(1, (seconds - t) / 0.9);
    const sample = 0.18 * envelope * (Math.sin(2 * Math.PI * 528 * t) + 0.35 * Math.sin(2 * Math.PI * 264 * t));
    view.setInt16(44 + i * 2, Math.max(-1, Math.min(1, sample)) * 32767, true);
  }
  return new Blob([buffer], { type: 'audio/wav' });
}

export const briefingsRoutes: MockRoute[] = [
  { method: 'GET', path: '/briefings/daily', handler: () => ({ success: true, briefing: briefing() }) },
  {
    method: 'POST',
    path: '/briefings/daily',
    delay: 1400,
    handler: () => {
      generated = true;
      return { success: true, briefing: briefing() };
    },
  },
  {
    method: 'GET',
    path: '/briefings/daily/audio',
    handler: () => new Response(chime(), { status: 200, headers: { 'Content-Type': 'audio/wav' } }),
  },
];
