import type { Position } from '../../utils/tarot';

/** The three cards' places, and what each is about. */
export const POSITIONS: Readonly<Record<Position, { word: string; line: string }>> = {
  past: { word: 'Past', line: 'What brought you here' },
  present: { word: 'Present', line: 'Where you stand now' },
  future: { word: 'Future', line: 'Where this is heading' },
};
