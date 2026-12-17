// House cusps for the charts the browser draws: Placidus, the system the
// server's Swiss Ephemeris uses, so a wheel shows the houses the readings are
// made from. Pure arithmetic from the moment and the place, within about an
// arcminute of Swiss Ephemeris (scripts/houses.test.ts compares the two).
//
// Placidus has no cusps inside the polar circles. Beyond 66 degrees the browser
// divides each quadrant between the angles in three (Porphyry), as it always
// has; the angles themselves still agree with Swiss Ephemeris.

const RAD = Math.PI / 180;

const norm = (angle: number) => ((angle % 360) + 360) % 360;

/** Beyond this latitude the browser draws Porphyry houses, as it always has. */
export const PLACIDUS_MAX_LATITUDE = 66;

/**
 * The true obliquity of the ecliptic at `jd`, and the local apparent sidereal
 * time at east `longitude`, both in degrees. Nutation is taken from its four
 * largest terms (Meeus, Astronomical Algorithms, ch. 22): at high latitudes the
 * ascendant moves several arcminutes for each arcminute of sidereal time.
 */
function skyAt(jd: number, longitude: number): { eps: number; lst: number } {
  const t = (jd - 2451545.0) / 36525;
  const node = (125.04452 - 1934.136261 * t) * RAD;
  const sun = (280.4665 + 36000.7698 * t) * RAD;
  const moon = (218.3165 + 481267.8813 * t) * RAD;
  const dPsi =
    (-17.2 * Math.sin(node) - 1.32 * Math.sin(2 * sun) - 0.23 * Math.sin(2 * moon) + 0.21 * Math.sin(2 * node)) /
    3600;
  const dEps =
    (9.2 * Math.cos(node) + 0.57 * Math.cos(2 * sun) + 0.1 * Math.cos(2 * moon) - 0.09 * Math.cos(2 * node)) / 3600;
  const eps = 23.439291111 - (46.815 * t + 0.00059 * t * t - 0.001813 * t * t * t) / 3600 + dEps;
  const gmst =
    280.46061837 + 360.98564736629 * (jd - 2451545.0) + 0.000387933 * t * t - (t * t * t) / 38710000;
  return { eps, lst: norm(gmst + dPsi * Math.cos(eps * RAD) + longitude) };
}

/** The point of the ecliptic with right ascension `ra`. */
function eclipticAt(ra: number, eps: number): number {
  return norm(Math.atan2(Math.sin(ra * RAD), Math.cos(ra * RAD) * Math.cos(eps * RAD)) / RAD);
}

/** Half the arc a point of the ecliptic at `lon` spends above the horizon, in degrees. */
function diurnalSemiArc(lon: number, latitude: number, eps: number): number | null {
  const declination = Math.asin(Math.sin(eps * RAD) * Math.sin(lon * RAD));
  const x = Math.tan(latitude * RAD) * Math.tan(declination);
  if (Math.abs(x) >= 1) return null;
  return 90 + Math.asin(x) / RAD;
}

/**
 * A Placidus cusp east of the meridian: the point of the ecliptic whose right
 * ascension is `ramc + offset + fraction` of its own diurnal semi-arc. Found by
 * iteration, since the semi-arc depends on the point.
 */
function placidusCusp(ramc: number, latitude: number, eps: number, offset: number, fraction: number): number | null {
  let lon = eclipticAt(ramc + offset + fraction * 90, eps);
  for (let i = 0; i < 100; i++) {
    const arc = diurnalSemiArc(lon, latitude, eps);
    if (arc === null) return null;
    const next = eclipticAt(ramc + offset + fraction * arc, eps);
    const moved = Math.abs(((next - lon + 540) % 360) - 180);
    lon = next;
    if (moved < 1e-9) break;
  }
  return lon;
}

/** Each quadrant between the angles divided in three. */
export function porphyryCusps(ascendant: number, midheaven: number): number[] {
  const arc = (from: number, to: number) => norm(to - from);
  const ic = norm(midheaven + 180);
  const descendant = norm(ascendant + 180);
  const cusps = new Array<number>(12);
  cusps[0] = ascendant;
  cusps[3] = ic;
  cusps[6] = descendant;
  cusps[9] = midheaven;
  const quadrants: [number, number, number][] = [
    [0, ascendant, ic],
    [3, ic, descendant],
    [6, descendant, midheaven],
    [9, midheaven, ascendant],
  ];
  for (const [start, from, to] of quadrants) {
    const third = arc(from, to) / 3;
    cusps[start + 1] = norm(from + third);
    cusps[start + 2] = norm(from + 2 * third);
  }
  return cusps;
}

export interface Houses {
  ascendant: number;
  midheaven: number;
  /** Cusps of houses 1 to 12, in that order. */
  cusps: number[];
}

/** The houses at `jd` (UT) for a place at `latitude` north and `longitude` east. */
export function houses(jd: number, latitude: number, longitude: number): Houses {
  const { eps, lst: ramc } = skyAt(jd, longitude);
  const e = eps * RAD;
  const r = ramc * RAD;
  const midheaven = norm(Math.atan2(Math.sin(r), Math.cos(r) * Math.cos(e)) / RAD);
  let ascendant = norm(
    Math.atan2(Math.cos(r), -(Math.sin(r) * Math.cos(e) + Math.tan(latitude * RAD) * Math.sin(e))) / RAD,
  );
  // Inside the polar circles the formula can give the setting point. The
  // ascendant follows the midheaven by less than half the zodiac, as in
  // Swiss Ephemeris, or the houses would overlap.
  if (norm(ascendant - midheaven) > 180) ascendant = norm(ascendant + 180);
  if (Math.abs(latitude) <= PLACIDUS_MAX_LATITUDE) {
    const h11 = placidusCusp(ramc, latitude, eps, 0, 1 / 3);
    const h12 = placidusCusp(ramc, latitude, eps, 0, 2 / 3);
    const h2 = placidusCusp(ramc, latitude, eps, 60, 2 / 3);
    const h3 = placidusCusp(ramc, latitude, eps, 120, 1 / 3);
    if (h11 !== null && h12 !== null && h2 !== null && h3 !== null) {
      const opposite = (lon: number) => norm(lon + 180);
      return {
        ascendant,
        midheaven,
        cusps: [
          ascendant, h2, h3, opposite(midheaven),
          opposite(h11), opposite(h12), opposite(ascendant), opposite(h2),
          opposite(h3), midheaven, h11, h12,
        ],
      };
    }
  }
  return { ascendant, midheaven, cusps: porphyryCusps(ascendant, midheaven) };
}
