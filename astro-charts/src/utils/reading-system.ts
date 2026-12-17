// ═══════════════════════════════════════════════════════════════════════════
// READING SYSTEM — the one per-user choice of tradition, shared by every
// surface: Western (tropical), Vedic (sidereal / Lahiri) or Kabbalistic
// (the mazalot channels).
//
// It is DERIVED, never cached: the two flags the rest of the app already
// computes with — the zodiac mode and the calendar engine — are the single
// source of truth, and the system is read back out of them on every call.
// That is deliberate. An earlier version kept its own copy and any toggle
// elsewhere in the app (the market wheel, the calendar tab) silently drifted
// out of step with it, leaving the dashboard naming one tradition while
// running another.
//
// Kabbalah is tropical by doctrine — the Hebrew months are season-anchored —
// so choosing it here pins the tropical zodiac. A user who then picks the
// sidereal wheel elsewhere keeps that choice; `zodiacNote()` reports the
// mismatch instead of pretending it away.
// ═══════════════════════════════════════════════════════════════════════════
import { getZodiacMode, setZodiacMode } from './astrology';
import type { ZodiacMode } from './astrology';

export type ReadingSystem = 'western' | 'vedic' | 'kabbalah';

const CAL_KEY = 'astro_cal_system';

/** The zodiac each system asks for when it is chosen. */
export const ZODIAC_OF: Record<ReadingSystem, ZodiacMode> = {
  western: 'western',
  vedic: 'vedic',
  kabbalah: 'western',
};

/** Which day-scoring engine backs each system. The personal calendar ships
 *  western + kabbalah scoring only, so Vedic reads the tropical day engine —
 *  a smaller compromise than it sounds, since transit-to-natal ASPECT ANGLES
 *  are identical under any ayanamsa (it shifts every body equally). What
 *  Vedic moves is sign and house placement, and that shows everywhere else.
 *  Anything produced by this engine is labelled with THIS value, not with
 *  the chosen system, so a tropical number is never captioned "Vedic". */
export const CALENDAR_OF: Record<ReadingSystem, 'western' | 'kabbalah'> = {
  western: 'western',
  vedic: 'western',
  kabbalah: 'kabbalah',
};

export const SYSTEM_META: Record<ReadingSystem, { label: string; short: string; blurb: string }> = {
  western: {
    label: 'Western',
    short: 'tropical zodiac',
    blurb: 'Tropical zodiac, anchored to the seasons. Asset signals and your daily score both come from the Western transit engine.',
  },
  vedic: {
    label: 'Vedic',
    short: 'sidereal · Lahiri',
    blurb: 'Sidereal zodiac (Lahiri ayanamsa) across the whole app — signs and houses shift back by roughly 24°, and asset signals use the jyotish scoring. Your day, transits and status still come from the tropical day engine (there is no sidereal day scoring), so those stay labelled Western.',
  },
  kabbalah: {
    label: 'Kabbalistic',
    short: 'mazalot channels',
    blurb: 'The seven planetary channels of the mazalot tradition, read by Ibn Ezra valence against the Hebrew calendar. Tropical by doctrine — the Hebrew months are season-anchored.',
  },
};

function calEngine(): 'western' | 'kabbalah' {
  try {
    return localStorage.getItem(CAL_KEY) === 'kabbalah' ? 'kabbalah' : 'western';
  } catch {
    return 'western';
  }
}

/** Derived live from the flags the app actually computes with, so a toggle
 *  anywhere is reflected here immediately and after reload. */
export function getReadingSystem(): ReadingSystem {
  if (calEngine() === 'kabbalah') return 'kabbalah';
  return getZodiacMode() === 'vedic' ? 'vedic' : 'western';
}

/** Set the system by writing the two flags it derives from, so the chart
 *  wheels and the calendar tab move with it.
 *  Returns true when the ZODIAC changed — the app remounts its charts on
 *  that, and the caller announces it. */
export function setReadingSystem(system: ReadingSystem): boolean {
  try { localStorage.setItem(CAL_KEY, CALENDAR_OF[system]); } catch { /* private mode */ }
  const next = ZODIAC_OF[system];
  const zodiacChanged = getZodiacMode() !== next;
  if (zodiacChanged) setZodiacMode(next);
  return zodiacChanged;
}

/** Non-empty when the active zodiac is not the one this system asks for —
 *  reachable by choosing Kabbalistic here and the sidereal wheel elsewhere.
 *  Surfaced in the UI rather than silently overridden: it is the user's
 *  choice, and the charts really are sidereal. */
export function zodiacNote(system: ReadingSystem): string {
  const active = getZodiacMode();
  if (active === ZODIAC_OF[system]) return '';
  return active === 'vedic'
    ? 'your charts are on the sidereal wheel — the mazalot reading itself stays tropical, by doctrine'
    : 'your charts are on the tropical wheel';
}

/** Fired when the dashboard changes the zodiac, so App can remount charts. */
export const ZODIAC_EVENT = 'astro:zodiac-change';
