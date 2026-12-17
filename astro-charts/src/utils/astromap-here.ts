// Your astro map where you are now: the top of the map's own place reading,
// for the position of the member's phone or computer. Your day's place widget
// shows it on the website, and the app runs this same module for its widget,
// so both say what the map says when that place is clicked. Pure, like the
// modules it reads: the sky and the server's answer are handed in, and the
// position never leaves the device.
import type { Sky } from './astrocartography';
import {
  findCrossings,
  placeInfluences,
  placeThemes,
  placeTop,
  replyThemes,
  type NearLine,
  type PlaceTheme,
  type ZoneBand,
} from './astromap-zones';

export interface PlaceNow {
  /** What the place is good for, best first: four at most, as on the map. */
  good: PlaceTheme[];
  /** What to watch for there, most first: three at most, as on the map. */
  caution: PlaceTheme[];
  /** False when the member's own readings of their lines are not in the answer: then no area of life can be named. */
  themesReady: boolean;
  /** The lines whose zone reaches the place, nearest first. */
  reaching: (NearLine & { band: ZoneBand })[];
  /** The nearest line, felt here or not. */
  nearest: NearLine | null;
}

/**
 * The place at `latitude`, `longitude` read on the map of the sky `sky`, with
 * the member's readings from `reply` (the server's answer for their map, as it
 * came). The areas of life are named only where a line reaches, as the map's
 * place reading names them.
 */
export function readPlaceNow(sky: Sky, reply: unknown, latitude: number, longitude: number): PlaceNow {
  const themes = replyThemes(reply);
  const influences = placeInfluences(sky, themes.ready ? findCrossings(sky) : [], latitude, longitude);
  const named = themes.ready && influences.reaching.length > 0;
  const { good, caution } = named ? placeTop(placeThemes(influences, themes.lineThemes, themes.pairThemes)) : { good: [], caution: [] };
  return { good, caution, themesReady: themes.ready, reaching: influences.reaching, nearest: influences.lines[0] ?? null };
}
