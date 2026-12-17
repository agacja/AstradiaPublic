import { Body, Illumination, MoonPhase, SearchMoonPhase } from 'astronomy-engine';
import { calculateNatalChart, getTransitsToNatalChartForDate, getZodiacMode } from './astrology';
import type { Aspect, NatalChart } from './astrology';
import type { StoredBirthData } from './birthData';

export const PHASES = ['New Moon', 'Waxing Crescent', 'First Quarter', 'Waxing Gibbous', 'Full Moon', 'Waning Gibbous', 'Last Quarter', 'Waning Crescent'];
export const LUNAR_THEMES = [
  { title: 'Begin with one intention', prompt: 'What is one small thing I want to make room for?', action: 'Write an intention that feels manageable.' },
  { title: 'Take a small step', prompt: 'What would make my intention easier to begin?', action: 'Choose one simple action for this week.' },
  { title: 'Check your direction', prompt: 'What is working, and what needs a different approach?', action: 'Adjust a plan to fit your real circumstances.' },
  { title: 'Make space to refine', prompt: 'Where would doing a little less be enough?', action: 'Simplify one expectation.' },
  { title: 'Notice what is here', prompt: 'What have I learned about myself recently?', action: 'Acknowledge an effort, however small.' },
  { title: 'Gather what helped', prompt: 'Which moments felt supportive, and why?', action: 'Make a note of something worth repeating.' },
  { title: 'Let a task go', prompt: 'What can I change, postpone or ask for help with?', action: 'Review one commitment with kindness.' },
  { title: 'Leave room for rest', prompt: 'What does a quieter moment look like for me?', action: 'Choose a brief pause that feels comfortable.' },
];
export function dateKey(date = new Date()): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
}
export function localNoon(key: string): Date { return new Date(`${key}T12:00:00`); }
/**
 * Target day of a daily reading opened in the journal: today or yesterday.
 * The server reads a day line only close to its own date, so an older link
 * opens the journal as usual instead of a reading that cannot load.
 */
export function journalReflectionDate(search: string, today: string): string | null {
  const date = new URLSearchParams(search).get('reflect');
  if (!date || !/^\d{4}-\d{2}-\d{2}$/.test(date) || date > today) return null;
  if (dateKey(localNoon(date)) !== date) return null;
  const daysBack = Math.round((localNoon(today).getTime() - localNoon(date).getTime()) / 86_400_000);
  return daysBack <= 1 ? date : null;
}
export function lunarDay(key: string) {
  const instant = localNoon(key);
  const angle = MoonPhase(instant);
  const index = Math.floor((angle + 22.5) / 45) % 8;
  return { date: key, angle, index, phase: PHASES[index], illumination: Math.round(Illumination(Body.Moon, instant).phase_fraction * 100), ...LUNAR_THEMES[index] };
}
export function lunarMonth(month: string) {
  const [year, m] = month.split('-').map(Number);
  const start = new Date(year, m - 1, 1);
  const end = new Date(year, m, 1);
  const days = Array.from({ length: new Date(year, m, 0).getDate() }, (_, i) => lunarDay(dateKey(new Date(year, m - 1, i + 1))));
  const events: { phase: string; date: string; instant: Date; angle: number }[] = [];
  for (const angle of [0, 90, 180, 270]) {
    let cursor = start;
    for (let i = 0; i < 2; i++) {
      const event = SearchMoonPhase(angle, cursor, 32);
      if (!event || event.date >= end) break;
      events.push({ phase: PHASES[angle / 45], date: dateKey(event.date), instant: event.date, angle });
      cursor = new Date(event.date.getTime() + 60_000);
    }
  }
  return { days, events: events.sort((a, b) => a.instant.getTime() - b.instant.getTime()), offset: (start.getDay() + 6) % 7 };
}
export function personalChart(data: StoredBirthData | null): NatalChart | null {
  if (!data) return null;
  const [y, m, d] = data.date.split('-').map(Number);
  const [hour, minute] = (data.time || '12:00').split(':').map(Number);
  const offset = Math.abs(data.timezoneOffset) > 24 ? data.timezoneOffset / 60 : data.timezoneOffset;
  const instant = new Date(Date.UTC(y, m - 1, d, hour, minute) - offset * 3_600_000);
  if (!Number.isFinite(instant.getTime())) return null;
  return calculateNatalChart(instant, data.latitude, data.longitude);
}
export interface Reflection { id: string; title: string; text: string; prompt: string; action: string; basis: string }
const THEMES: Record<string, Omit<Reflection, 'id' | 'basis'>> = {
  'Saturn:Sun': { title: 'A sustainable pace', text: 'Sun–Saturn symbolism brings identity and responsibility into focus. Use it to reflect on the expectations you carry.', prompt: 'Which expectation could I make more realistic?', action: 'Break one commitment into smaller steps.' },
  'Moon:Saturn': { title: 'Room for support', text: 'Moon–Saturn symbolism explores emotional needs alongside obligations. Consider where support could make your day easier.', prompt: 'What would I ask for if I did not have to manage everything alone?', action: 'Write down one specific way someone could help.' },
  'Mars:Saturn': { title: 'Effort with breathing room', text: 'Mars–Saturn symbolism pairs initiative with limits. It offers a prompt to explore how you pace an effort.', prompt: 'Where am I pushing when I could change my approach?', action: 'Choose a smaller next step and a stopping point.' },
  'Mars:Moon': { title: 'A pause before responding', text: 'Moon–Mars symbolism connects feelings and action. This is an invitation to notice your response, without assuming what you feel.', prompt: 'What happened just before I felt rushed or irritated?', action: 'Give yourself a moment before responding to a nonurgent request.' },
  'Mercury:Uranus': { title: 'Attention, on your terms', text: 'Mercury–Uranus symbolism explores ideas, novelty and interruptions. Reflect on the conditions in which you prefer to focus.', prompt: 'Which interruptions made it harder to focus today?', action: 'Try a brief period with unnecessary notifications muted.' },
  'Jupiter:Venus': { title: 'Enjoy what supports you', text: 'Venus–Jupiter symbolism invites reflection on enjoyment and generosity. Notice what feels satisfying within your own limits.', prompt: 'Which simple pleasure felt nourishing to me?', action: 'Make time for something enjoyable that fits your day.' },
  'Moon:Venus': { title: 'Comfort and connection', text: 'Moon–Venus symbolism explores care, comfort and connection. Notice which simple experiences you appreciate.', prompt: 'What made me feel cared for today?', action: 'Make space for a familiar comfort or a supportive conversation.' },
  'Mercury:Saturn': { title: 'Give your thoughts a place', text: 'Mercury–Saturn symbolism brings structure and communication together. Consider which thoughts need action and which can wait.', prompt: 'What can I write down so I do not have to keep holding it in mind?', action: 'Make a short list and choose one priority.' },
  'Mars:Sun': { title: 'Choose where effort goes', text: 'Sun–Mars symbolism connects personal direction and initiative. Reflect on how you would like to use your time.', prompt: 'What deserves my attention today, and what can wait?', action: 'Pick one manageable task and leave room for a break.' },
  'Moon:Sun': { title: 'Needs and intentions', text: 'Sun–Moon symbolism connects personal direction with emotional needs. Consider how both can have a place in your routine.', prompt: 'Does my plan leave space for what I need today?', action: 'Adapt one plan to your actual circumstances.' },
};
const ASPECT_FRAMING: Record<string, string> = {
  conjunction: 'A conjunction is read as a blending of themes.',
  square: 'A square is read as a tension to explore.',
  opposition: 'An opposition is read as a balance between themes.',
  trine: 'A trine is read as a supportive connection.',
  sextile: 'A sextile is read as an opportunity to practise.',
};
export function aspectReflection(aspect: Aspect, prefix: string): Reflection | null {
  const a = aspect.planet1.replace(/^(Transit|Natal) /, '');
  const b = aspect.planet2.replace(/^(Transit|Natal) /, '');
  const theme = THEMES[[a, b].sort().join(':')];
  const type = aspect.type.toLowerCase();
  if (!theme || !ASPECT_FRAMING[type]) return null;
  return { ...theme, id: `${prefix}-${a}-${aspect.type}-${b}`, text: `${theme.text} ${ASPECT_FRAMING[type]}`, basis: `${aspect.planet1} ${aspect.type} ${aspect.planet2} · ${aspect.orb.toFixed(1)}° orb` };
}
export function transitReflections(chart: NatalChart | null, date: string): Reflection[] {
  if (!chart) return [];
  return getTransitsToNatalChartForDate(chart, localNoon(date)).flatMap(t => t.aspectsToNatal)
    .filter(a => a.orb <= 3).sort((a, b) => a.orb - b.orb)
    .map(a => aspectReflection(a, 'transit')).filter((r): r is Reflection => r !== null).slice(0, 3);
}
const SIGN_PROMPTS: Record<string, [string, string]> = {
  Aries: ['Starting gently', 'What would a manageable first step look like?'],
  Taurus: ['Familiar comforts', 'Which familiar routine helps me feel settled?'],
  Gemini: ['A little curiosity', 'What am I curious about, and when do I need a break from information?'],
  Cancer: ['A sense of home', 'Which people or places help me feel supported?'],
  Leo: ['Making room for joy', 'What do I enjoy doing without needing to be good at it?'],
  Virgo: ['Enough for today', 'Which small routine helps, and which has become an obligation?'],
  Libra: ['Space for my needs', 'Where could I name my own preference more clearly?'],
  Scorpio: ['Trust and privacy', 'What am I ready to share, and what would I like to keep private?'],
  Sagittarius: ['Room to explore', 'What brings perspective when my day feels narrow?'],
  Capricorn: ['Sustainable commitments', 'Which responsibility could I share or simplify?'],
  Aquarius: ['Doing things my way', 'Which routine fits me, even if it looks different for someone else?'],
  Pisces: ['A quieter moment', 'What helps me distinguish my needs from the demands around me?'],
};
export function natalReflections(chart: NatalChart | null, houses: boolean): Reflection[] {
  if (!chart) return [];
  const placements = [chart.sun, chart.moon].map(p => {
    const [title, prompt] = SIGN_PROMPTS[p.sign] || ['A personal reflection', 'What would support me today?'];
    return { id: `natal-${p.name}`, title, prompt, text: `${p.name} in ${p.sign} offers a symbolic lens for ${p.name === 'Moon' ? 'comfort and emotional needs' : 'identity and personal direction'}. Use what resonates with your experience.`, action: 'Notice an example in your own life before drawing a conclusion.', basis: `Natal ${p.name} in ${p.sign} · ${p.degree}°${String(p.minute).padStart(2, '0')}′` };
  });
  const aspects = [...chart.aspects].sort((a, b) => a.orb - b.orb).map(a => aspectReflection(a, 'natal')).filter((r): r is Reflection => r !== null).slice(0, 3);
  const sixth = chart.houses.find(h => h.number === 6);
  const house: Reflection[] = houses && sixth ? [{ id: 'sixth-house', title: 'The routines that hold your day', basis: `Sixth house in ${sixth.sign}${sixth.planets.length ? ` · ${sixth.planets.map(p => p.name).join(', ')}` : ''}`, text: 'The sixth house is traditionally associated with daily work and habits. Explore how the shape of your day supports your needs.', prompt: SIGN_PROMPTS[sixth.sign]?.[1] || 'Which everyday routine helps me most?', action: 'Choose one routine you would like to make easier.' }] : [];
  return [...placements, ...house, ...aspects];
}
export const HABITS = [{ id: 'movement', label: 'Movement' }, { id: 'outdoors', label: 'Time outdoors' }, { id: 'rest', label: 'Rest break' }, { id: 'connection', label: 'Connection' }, { id: 'routine', label: 'Bedtime routine' }];
export interface SleepDrink { at: string | null; count: number }
export interface SleepActivity { at: string | null; minutes: number }
export interface SleepDiary {
  bedtime: string | null; outOfBed: string | null; hoursInBed: number | null;
  fallAsleepMinutes: number | null; awakenings: number | null; awakeMinutes: number | null;
  medicines: string | null; morningAlertness: number | null; daytimeAlertness: number | null;
  caffeine: SleepDrink[] | null; alcohol: SleepDrink[] | null;
  naps: SleepActivity[] | null; exercise: SleepActivity[] | null;
}
export function emptySleepDiary(): SleepDiary {
  return { bedtime: null, outOfBed: null, hoursInBed: null, fallAsleepMinutes: null,
    awakenings: null, awakeMinutes: null, medicines: null, morningAlertness: null,
    daytimeAlertness: null, caffeine: null, alcohol: null, naps: null, exercise: null };
}
export interface JournalEntry {
  date: string; timeZone: string; mood: number | null; energy: number | null; stress: number | null;
  sleepHours: number | null; sleepQuality: number | null; habits: string[]; notes: string; prompt: string;
  sleepDiary?: SleepDiary | null;
  sky: { phase: string; illumination: number; zodiac: string; aspects: string[] };
}
export interface SavedEntry { entry: JournalEntry; revision: string; updatedAt: string }
export function emptyEntry(date: string, reflections: Reflection[]): JournalEntry {
  const lunar = lunarDay(date);
  return { date, timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone, mood: null, energy: null, stress: null, sleepHours: null, sleepQuality: null, habits: [], notes: '', prompt: '', sky: { phase: lunar.phase, illumination: lunar.illumination, zodiac: getZodiacMode(), aspects: reflections.map(r => r.basis) } };
}
export function journalSummary(entries: SavedEntry[]) {
  const mean = (key: 'sleepHours' | 'energy' | 'mood') => {
    const values = entries.map(r => r.entry[key]).filter((x): x is number => x !== null);
    return { value: values.length ? (values.reduce((a, b) => a + b, 0) / values.length).toFixed(1) : null, count: values.length };
  };
  return { sleep: mean('sleepHours'), mood: mean('mood'), energy: mean('energy'), count: entries.length };
}
export const WELLNESS = [
  { category: 'Sleep', title: 'Make bedtime familiar', text: 'A consistent sleep and wake schedule can support sleep habits. Pick a realistic time and leave room for a quiet wind-down.', action: 'Write down a bedtime routine you would like to try.', source: 'NHLBI · Healthy sleep habits', url: 'https://www.nhlbi.nih.gov/health/sleep-deprivation/healthy-sleep-habits' },
  { category: 'Reflection', title: 'Notice without fixing', text: 'If it feels comfortable, spend a minute noticing your surroundings or breathing naturally. You can keep your eyes open or stop at any time.', action: 'Choose a short pause that feels comfortable to you.', source: 'NCCIH · Meditation and mindfulness', url: 'https://www.nccih.nih.gov/health/meditation-and-mindfulness-effectiveness-and-safety' },
  { category: 'Sleep', title: 'Learn from your own notes', text: 'Record how long you slept and how rested you felt. Over time, your notes can help you describe your experience to a healthcare professional.', action: 'Add last night’s sleep to your journal.', source: 'NHLBI · Sleep diary', url: 'https://www.nhlbi.nih.gov/resources/sleep-diary' },
  { category: 'Connection', title: 'Ask for something specific', text: 'A reflection exercise: think of one person you feel comfortable contacting. Consider what kind of support you would appreciate.', action: 'Try writing: “It would help me if…”', source: 'Astradia · Reflection exercise', url: null },
];
