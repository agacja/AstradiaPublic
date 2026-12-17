// Aspect lines: where a planet makes a sextile, square or trine to a place's
// own Ascendant or Midheaven. The main lines are a planet ON an angle (its
// conjunction or opposition to it); these fill in the places between them.
// Some astrocartography software draws them; no standard orb is published, so
// they are read here within 3° and weighed below the main lines. A place's
// angles are zodiacal: the degree rising and culminating there at the birth
// moment, against the planet's zodiac degree. A square or trine to the
// Ascendant falls on the whole horizon (Descendant too: self and partners), one
// to the Midheaven on the whole meridian (IC too: career and home). Pure, so it
// runs (and is tested) in Node.
import type { Sky } from './astrocartography';

const DEG = Math.PI / 180;
/** The obliquity of the ecliptic the lines are drawn with (J2000). */
export const OBLIQUITY = 23.4393;
/** How far from exact an aspect to an angle still counts, in degrees. */
export const ASPECT_ORB = 3;
/** The drawn horizon curves stop here, as the main lines do. */
const CURVE_LATITUDE = 75;

export type AngleName = 'ASC' | 'MC';
export type AspectKind = 'Sextile' | 'Square' | 'Trine';
export const ANGLE_ASPECTS: readonly { kind: AspectKind; angle: number; symbol: string }[] = [
  { kind: 'Sextile', angle: 60, symbol: '⚹' },
  { kind: 'Square', angle: 90, symbol: '□' },
  { kind: 'Trine', angle: 120, symbol: '△' },
];
export const aspectSymbol = (kind: AspectKind): string => ANGLE_ASPECTS.find(aspect => aspect.kind === kind)?.symbol ?? '';

const norm360 = (degrees: number): number => ((degrees % 360) + 360) % 360;
const wrap180 = (degrees: number): number => ((((degrees + 180) % 360) + 360) % 360) - 180;

/** The zodiac degree on a place's Midheaven and Ascendant at the birth moment. */
export function localAngles(sky: Sky, latitude: number, longitude: number): { mc: number; asc: number } {
  const ramc = (sky.gmst + longitude) * DEG;
  const eps = OBLIQUITY * DEG;
  const mc = norm360(Math.atan2(Math.sin(ramc), Math.cos(ramc) * Math.cos(eps)) / DEG);
  const asc = norm360(Math.atan2(Math.cos(ramc), -(Math.sin(eps) * Math.tan(latitude * DEG) + Math.cos(eps) * Math.sin(ramc))) / DEG);
  return { mc, asc };
}

export interface AngleAspect {
  planet: string;
  angle: AngleName;
  kind: AspectKind;
  /** Degrees from exact. */
  orb: number;
}

/** The aspects the planets make to one degree (a place's MC or Ascendant) within the orb. */
export function aspectsTo(planets: readonly { name: string; lon: number }[], degree: number, angle: AngleName, orb = ASPECT_ORB): AngleAspect[] {
  const found: AngleAspect[] = [];
  for (const planet of planets) {
    const apart = Math.abs(wrap180(planet.lon - degree));
    for (const aspect of ANGLE_ASPECTS) {
      const off = Math.abs(apart - aspect.angle);
      if (off <= orb) found.push({ planet: planet.name, angle, kind: aspect.kind, orb: off });
    }
  }
  return found;
}

/** The planets' sextiles, squares and trines to this place's angles within 3°, the closest first. */
export function angleAspects(sky: Sky, latitude: number, longitude: number, orb = ASPECT_ORB): AngleAspect[] {
  const { mc, asc } = localAngles(sky, latitude, longitude);
  return [...aspectsTo(sky.planets, mc, 'MC', orb), ...aspectsTo(sky.planets, asc, 'ASC', orb)].sort((a, b) => a.orb - b.orb);
}

/** How strongly an aspect to an angle counts: below a main line (1 on it), fading to nothing at 3°. */
export function angleAspectStrength(kind: AspectKind, orb: number): number {
  const base = kind === 'Square' ? 0.45 : kind === 'Trine' ? 0.4 : 0.3;
  return base * Math.max(0, 1 - orb / ASPECT_ORB);
}

export interface AspectLine {
  /** Unique: "Mars-Square-ASC-1". */
  id: string;
  planet: string;
  angle: AngleName;
  kind: AspectKind;
  points: { latitude: number; longitude: number }[];
}

/**
 * Where on the map each planet's aspects to the angles are exact: those to
 * the Midheaven are meridians (the MC depends only on the longitude), those to
 * the Ascendant curves. Each aspect falls twice, ahead of and behind the
 * planet in the zodiac.
 */
export function aspectLines(sky: Sky, planets: ReadonlySet<string> | null = null): AspectLine[] {
  const eps = OBLIQUITY * DEG;
  const lines: AspectLine[] = [];
  for (const planet of sky.planets) {
    if (planets && !planets.has(planet.name)) continue;
    for (const aspect of ANGLE_ASPECTS) {
      for (const side of [1, -1]) {
        const target = norm360(planet.lon + side * aspect.angle) * DEG;
        // The Midheaven reaches the target degree on one meridian.
        const ramc = Math.atan2(Math.sin(target) * Math.cos(eps), Math.cos(target)) / DEG;
        const longitude = wrap180(ramc - sky.gmst);
        lines.push({
          id: `${planet.name}-${aspect.kind}-MC-${side}`,
          planet: planet.name,
          angle: 'MC',
          kind: aspect.kind,
          points: [{ latitude: -85, longitude }, { latitude: 85, longitude }],
        });
        // The Ascendant reaches it along a curve: for each longitude, the one latitude where it rises.
        const sinT = Math.sin(target);
        if (Math.abs(sinT) < 1e-6) continue;
        const points: { latitude: number; longitude: number }[] = [];
        for (let lon = -180; lon <= 180; lon += 2) {
          const r = (sky.gmst + lon) * DEG;
          if (Math.cos(r) * sinT <= 0) continue;
          const latitude = Math.atan(-(Math.cos(r) * Math.cos(target) / sinT + Math.cos(eps) * Math.sin(r)) / Math.sin(eps)) / DEG;
          if (Math.abs(latitude) <= CURVE_LATITUDE) points.push({ latitude, longitude: lon });
        }
        if (points.length > 1) {
          lines.push({ id: `${planet.name}-${aspect.kind}-ASC-${side}`, planet: planet.name, angle: 'ASC', kind: aspect.kind, points });
        }
      }
    }
  }
  return lines;
}
