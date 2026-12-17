// A place another page asks the Astro Map to open on: Your day's place widget
// hands over where the member is, and the map reads it once. Kept for this tab
// only, and taken away as soon as it is read.

const KEY = 'astr-astromap-focus';

export interface MapFocus {
  latitude: number;
  longitude: number;
  /** The town there, when it is known. */
  name: string | null;
}

/** Asks the Astro Map, the next time it opens in this tab, to open on `focus`. */
export function focusMapOn(focus: MapFocus): void {
  try {
    sessionStorage.setItem(KEY, JSON.stringify(focus));
  } catch {
    /* storage blocked: the map opens as usual */
  }
}

/** The place the map was asked to open on, once: reading it takes it away. */
export function takeMapFocus(): MapFocus | null {
  try {
    const raw = sessionStorage.getItem(KEY);
    sessionStorage.removeItem(KEY);
    const value: unknown = raw ? JSON.parse(raw) : null;
    if (typeof value !== 'object' || value === null) return null;
    const { latitude, longitude, name } = value as Record<string, unknown>;
    if (typeof latitude !== 'number' || typeof longitude !== 'number' || Math.abs(latitude) > 90 || Math.abs(longitude) > 180) return null;
    return { latitude, longitude, name: typeof name === 'string' && name ? name : null };
  } catch {
    return null;
  }
}
