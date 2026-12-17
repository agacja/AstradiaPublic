// A day's scores in stars and words: the same on the website and in the app,
// whose content engine is made from this file.
//
// The server sends two things, and a card has to keep them apart. The net is
// how far the day leans, from -100 to 100. The three scores are how everything
// that counts today splits between the sides, and they add up to 100: a day
// with one light aspect, and that one favorable, is 100, 0 and 0.

export type DayTone = 'bullish' | 'bearish' | 'neutral' | 'volatile';

export interface DayScores {
  /** How much of what counts today is on this side, in per cent. */
  bullish: number;
  bearish: number;
  volatility: number;
  /** How far the day leans, from -100 to 100. */
  net: number;
  /** The engine's own word for the day. */
  outlook: DayTone;
}

const STRONG = 60;
const MODERATE = 30;
const LIGHT = 10;

/** One to five. The side is the engine's own word, so the stars cannot say another. */
export function dayStars({ net, outlook }: Pick<DayScores, 'net' | 'outlook'>): number {
  const strong = Math.abs(net) >= STRONG;
  if (outlook === 'bullish') return strong ? 5 : 4;
  if (outlook === 'bearish') return strong ? 1 : 2;
  return 3;
}

/** "+35", "−20", "0". */
export function dayNet(net: number): string {
  const whole = Math.round(net);
  return whole === 0 ? '0' : `${whole > 0 ? '+' : '−'}${Math.abs(whole)}`;
}

/** The three sides of the day, each with its part of the whole. */
export function daySides(scores: DayScores): Array<{ label: string; value: string; percent: number; tone: Exclude<DayTone, 'neutral'> }> {
  const part = (score: number) => Math.max(0, Math.min(100, Math.round(Math.abs(score))));
  return ([['Bullish', scores.bullish, 'bullish'], ['Bearish', scores.bearish, 'bearish'], ['Volatile', scores.volatility, 'volatile']] as const)
    .map(([label, score, tone]) => ({ label, value: `${part(score)}%`, percent: part(score), tone }));
}

/** What the sides and the net say together, in plain words. */
export function dayExplained(scores: DayScores): string {
  const sides = daySides(scores);
  if (sides.every((side) => side.percent === 0)) return 'Nothing that counts touches this chart today.';
  const size = Math.abs(scores.net);
  const day = scores.outlook === 'volatile' ? 'an unsettled day'
    : size >= STRONG ? 'a strong day'
    : size >= MODERATE ? 'a moderate day'
    : size >= LIGHT ? 'a light day'
    : 'a quiet day';
  const word = { bullish: 'favorable', bearish: 'testing', volatile: 'unsettled' };
  const only = sides.find((side) => side.percent >= 95);
  return only
    ? `Everything that counts today is ${word[only.tone]}. Together it comes to ${dayNet(scores.net)} of 100, ${day}.`
    : `The bars show how today’s aspects split. Together they come to ${dayNet(scores.net)} of 100, ${day}.`;
}

/** The day in a headline and a sentence, with what the planets in the money houses add. */
export function dayForecast(scores: Pick<DayScores, 'net' | 'outlook'>, moneyPlanets: readonly string[]): { title: string; body: string } {
  const strong = Math.abs(scores.net) >= STRONG;
  const there = (planet: string, text: string) => (moneyPlanets.includes(planet) ? [text] : []);
  switch (scores.outlook) {
    case 'bullish':
      return {
        title: strong ? 'Strongly favorable' : 'Favorable',
        body: [
          'Today’s aspects bring supportive financial energy.',
          ...there('Jupiter', 'Jupiter in a money house widens what is possible.'),
          ...there('Venus', 'Venus there attracts value and harmony.'),
        ].join(' '),
      };
    case 'bearish':
      return {
        title: strong ? 'Strong caution advised' : 'Caution advised',
        body: [
          'Today’s aspects bring testing financial energy.',
          ...there('Saturn', 'Saturn in a money house asks for discipline and patience.'),
          ...there('Mars', 'Mars there pushes quick decisions, so take your time.'),
        ].join(' '),
      };
    case 'volatile':
      return { title: 'Mixed signals', body: 'Strong aspects pull both ways today. Expect swings, and wait for clarity.' };
    case 'neutral':
      return { title: 'Balanced', body: 'Little pulls either way today. A good day for research and planning.' };
  }
}
