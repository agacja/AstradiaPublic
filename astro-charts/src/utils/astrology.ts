// Astrology calculation utilities
// Using astronomy-engine library for accurate planetary calculations
import { Body, MakeTime, SunPosition, GeoMoon, GeoVector, Ecliptic } from 'astronomy-engine';
import { houses as housesAt, porphyryCusps } from './houses';

export interface PlanetPosition {
  name: string;
  symbol: string;
  longitude: number;
  sign: string;
  signSymbol: string;
  degree: number;
  minute: number;
  house: number;
  retrograde: boolean;
}

export interface HouseData {
  number: number;
  sign: string;
  signSymbol: string;
  degree: number;
  cusp: number; // Store the actual cusp longitude
  planets: PlanetPosition[];
}

export interface NatalChart {
  sun: PlanetPosition;
  moon: PlanetPosition;
  mercury: PlanetPosition;
  venus: PlanetPosition;
  mars: PlanetPosition;
  jupiter: PlanetPosition;
  saturn: PlanetPosition;
  uranus: PlanetPosition;
  neptune: PlanetPosition;
  pluto: PlanetPosition;
  ascendant: number;
  midheaven: number;
  houses: HouseData[];
  houseCusps: number[]; // Store raw house cusps for transit calculations
  aspects: Aspect[];
  birthLatitude: number;
  birthLongitude: number;
}

export interface Aspect {
  planet1: string;
  planet2: string;
  type: string;
  angle: number;
  orb: number;
  symbol: string;
}

export interface TransitData {
  planet: string;
  symbol: string;
  currentSign: string;
  currentDegree: number;
  houseTransit: number;
  aspectsToNatal: Aspect[];
}

// Zodiac signs
export const SIGNS = [
  { name: 'Aries', symbol: '♈︎', element: 'Fire' },
  { name: 'Taurus', symbol: '♉︎', element: 'Earth' },
  { name: 'Gemini', symbol: '♊︎', element: 'Air' },
  { name: 'Cancer', symbol: '♋︎', element: 'Water' },
  { name: 'Leo', symbol: '♌︎', element: 'Fire' },
  { name: 'Virgo', symbol: '♍︎', element: 'Earth' },
  { name: 'Libra', symbol: '♎︎', element: 'Air' },
  { name: 'Scorpio', symbol: '♏︎', element: 'Water' },
  { name: 'Sagittarius', symbol: '♐︎', element: 'Fire' },
  { name: 'Capricorn', symbol: '♑︎', element: 'Earth' },
  { name: 'Aquarius', symbol: '♒︎', element: 'Air' },
  { name: 'Pisces', symbol: '♓︎', element: 'Water' },
];

// Improved planetary orbital elements (J2000.0 epoch)
// Each planet has: L0 (mean longitude at J2000), L1 (daily motion), and perturbation params
interface PlanetOrbitalElements {
  name: string;
  symbol: string;
  L0: number;      // Mean longitude at J2000.0 (degrees)
  L1: number;      // Mean daily motion (degrees/day)
  e0: number;      // Eccentricity at J2000
  w0: number;      // Longitude of perihelion at J2000
  retroPeriod: number; // Synodic period for retrograde calculation (days, 0 for Sun/Moon)
  retroDuration: number; // Average retrograde duration (days)
}

const PLANET_ELEMENTS: PlanetOrbitalElements[] = [
  { name: 'Sun', symbol: '☉', L0: 280.4664567, L1: 0.9856473354, e0: 0.01671, w0: 102.9373, retroPeriod: 0, retroDuration: 0 },
  { name: 'Moon', symbol: '☽', L0: 218.3164591, L1: 13.17639647, e0: 0.0549, w0: 318.15, retroPeriod: 0, retroDuration: 0 },
  { name: 'Mercury', symbol: '☿', L0: 252.250906, L1: 4.09233445, e0: 0.205635, w0: 77.456, retroPeriod: 116, retroDuration: 24 },
  { name: 'Venus', symbol: '♀︎', L0: 181.979801, L1: 1.60213049, e0: 0.006773, w0: 131.563, retroPeriod: 584, retroDuration: 42 },
  { name: 'Mars', symbol: '♂︎', L0: 355.433, L1: 0.52402068, e0: 0.093405, w0: 336.04, retroPeriod: 780, retroDuration: 72 },
  { name: 'Jupiter', symbol: '♃', L0: 34.351519, L1: 0.08308529, e0: 0.048498, w0: 14.331, retroPeriod: 399, retroDuration: 121 },
  { name: 'Saturn', symbol: '♄', L0: 50.077444, L1: 0.03344414, e0: 0.055723, w0: 93.057, retroPeriod: 378, retroDuration: 138 },
  { name: 'Uranus', symbol: '♅', L0: 314.055, L1: 0.01172834, e0: 0.047318, w0: 173.005, retroPeriod: 370, retroDuration: 151 },
  { name: 'Neptune', symbol: '♆', L0: 304.349, L1: 0.00598103, e0: 0.008590, w0: 48.124, retroPeriod: 367, retroDuration: 158 },
  { name: 'Pluto', symbol: '♇', L0: 238.956, L1: 0.00396012, e0: 0.248808, w0: 224.075, retroPeriod: 367, retroDuration: 160 },
];

// Aspect definitions
export const ASPECTS = [
  { name: 'Conjunction', symbol: '☌', angle: 0, orb: 8 },
  { name: 'Sextile', symbol: '⚹', angle: 60, orb: 7 },
  { name: 'Square', symbol: '□', angle: 90, orb: 8 },
  { name: 'Trine', symbol: '△', angle: 120, orb: 8 },
  { name: 'Opposition', symbol: '☍', angle: 180, orb: 8 },
];

// Money-related houses
export const MONEY_HOUSES = {
  2: { name: 'Second House', meaning: 'Personal finances, possessions, values, self-worth' },
  8: { name: 'Eighth House', meaning: 'Shared resources, investments, transformation, other people\'s money' },
  11: { name: 'Eleventh House', meaning: 'Gains, profits, hopes, wishes, community resources' },
};

// Julian Day calculation
export function getJulianDay(date: Date): number {
  const year = date.getUTCFullYear();
  const month = date.getUTCMonth() + 1;
  const day = date.getUTCDate();
  const hour = date.getUTCHours() + date.getUTCMinutes() / 60 + date.getUTCSeconds() / 3600;

  let y = year;
  let m = month;

  if (m <= 2) {
    y -= 1;
    m += 12;
  }

  const a = Math.floor(y / 100);
  const b = 2 - a + Math.floor(a / 4);

  return Math.floor(365.25 * (y + 4716)) + Math.floor(30.6001 * (m + 1)) + day + hour / 24 + b - 1524.5;
}

// Calculate Sidereal Time (GMST and LST)
export function getSiderealTime(jd: number, longitude: number): number {
  const T = (jd - 2451545.0) / 36525; // Julian centuries from J2000.0

  // Greenwich Mean Sidereal Time (in degrees)
  let gmst = 280.46061837 +
             360.98564736629 * (jd - 2451545.0) +
             0.000387933 * T * T -
             T * T * T / 38710000;

  gmst = normalizeAngle(gmst);

  // Local Sidereal Time
  let lst = gmst + longitude;
  return normalizeAngle(lst);
}

// Normalize angle to 0-360 range
function normalizeAngle(angle: number): number {
  angle = angle % 360;
  if (angle < 0) angle += 360;
  return angle;
}

// Map planet index to astronomy-engine Body
const PLANET_BODIES: Body[] = [
  Body.Sun,
  Body.Moon,
  Body.Mercury,
  Body.Venus,
  Body.Mars,
  Body.Jupiter,
  Body.Saturn,
  Body.Uranus,
  Body.Neptune,
  Body.Pluto,
];

// Convert Julian Day to JavaScript Date
function julianDayToDate(jd: number): Date {
  const unixTime = (jd - 2440587.5) * 86400000;
  return new Date(unixTime);
}

// Calculate ecliptic longitude using astronomy-engine
// IMPORTANT: Astrology uses GEOCENTRIC positions (as seen from Earth)
export function calculatePlanetPosition(planetIndex: number, jd: number): number {
  const body = PLANET_BODIES[planetIndex];
  const date = julianDayToDate(jd);
  const astroTime = MakeTime(date);

  // Special case for Sun - use SunPosition (geocentric)
  if (body === Body.Sun) {
    const sunPos = SunPosition(astroTime);
    return normalizeAngle(sunPos.elon);
  }

  // Special case for Moon - use GeoMoon (geocentric)
  if (body === Body.Moon) {
    const geoMoon = GeoMoon(astroTime);
    const moonEcliptic = Ecliptic(geoMoon);
    return normalizeAngle(moonEcliptic.elon);
  }

  // For all other bodies, use GeoVector (geocentric) + Ecliptic conversion
  // This gives the position as seen from Earth, which is what astrology uses
  const geoVec = GeoVector(body, astroTime, true);
  const ecliptic = Ecliptic(geoVec);
  return normalizeAngle(ecliptic.elon);
}

// Check if planet is retrograde using astronomy-engine
// Uses geocentric positions since retrograde is an apparent motion from Earth's perspective
export function isRetrograde(planetIndex: number, jd: number): boolean {
  // Sun and Moon never retrograde
  if (planetIndex === 0 || planetIndex === 1) return false;

  const body = PLANET_BODIES[planetIndex];
  const date = julianDayToDate(jd);
  const astroTime = MakeTime(date);

  // Get current geocentric position
  const geoVec = GeoVector(body, astroTime, true);
  const currentLong = Ecliptic(geoVec).elon;

  // Get position 1 day later
  const nextTime = astroTime.AddDays(1);
  const nextGeoVec = GeoVector(body, nextTime, true);
  const nextLong = Ecliptic(nextGeoVec).elon;

  // Calculate daily motion (accounting for wrap-around at 0/360)
  let motion = nextLong - currentLong;
  if (motion > 180) motion -= 360;
  if (motion < -180) motion += 360;

  // Retrograde if motion is negative (moving backwards through zodiac)
  return motion < 0;
}

// Calculate Ascendant using proper formula
// ASC = atan2(cos(RAMC), -(sin(RAMC)*cos(e) + tan(lat)*sin(e)))
export function calculateAscendant(lst: number, latitude: number): number {
  const latRad = latitude * Math.PI / 180;
  const lstRad = lst * Math.PI / 180;

  // Obliquity of the ecliptic (J2000)
  const obliquity = 23.4393 * Math.PI / 180;

  // Calculate Ascendant using correct formula
  // The numerator is cos(LST), denominator is negative of the standard expression
  const num = Math.cos(lstRad);
  const denom = -(Math.sin(lstRad) * Math.cos(obliquity) + Math.tan(latRad) * Math.sin(obliquity));

  let asc = Math.atan2(num, denom) * 180 / Math.PI;
  asc = normalizeAngle(asc);

  return asc;
}

// Calculate Midheaven (MC)
export function calculateMidheaven(lst: number): number {
  const obliquity = 23.4393 * Math.PI / 180;
  const lstRad = lst * Math.PI / 180;

  let mc = Math.atan2(Math.sin(lstRad), Math.cos(lstRad) * Math.cos(obliquity)) * 180 / Math.PI;
  mc = normalizeAngle(mc);

  return mc;
}

// Porphyry house cusps (each quadrant between the angles divided in three),
// numbered 1-12 at indices 0-11. Charts are drawn with Placidus (`houses.ts`);
// this is what they fall back to inside the polar circles.
export function calculateHouses(ascendant: number, mc: number, _latitude: number): number[] {
  return porphyryCusps(ascendant, mc);
}

// ═══════════════════════════════════════════════════════════════════════════
// ZODIAC MODE — Western (tropical) vs Vedic (sidereal, Lahiri ayanamsa).
// Display-layer only: when 'vedic', every longitude this module hands to the
// UI is shifted by the Lahiri ayanamsa and houses become whole-sign (the
// Vedic standard). The trading bot's server path never reads this flag.
// ═══════════════════════════════════════════════════════════════════════════
export type ZodiacMode = 'western' | 'vedic';

const ZODIAC_STORAGE_KEY = 'astro_zodiac_mode';

let _zodiacMode: ZodiacMode = (() => {
  try {
    const stored = localStorage.getItem(ZODIAC_STORAGE_KEY);
    return stored === 'vedic' ? 'vedic' : 'western';
  } catch { return 'western'; }
})();

export function getZodiacMode(): ZodiacMode { return _zodiacMode; }

export function setZodiacMode(mode: ZodiacMode): void {
  _zodiacMode = mode;
  try { localStorage.setItem(ZODIAC_STORAGE_KEY, mode); } catch { /* SSR/private mode */ }
}

const AYANAMSA_JD = (jd: number) => 23.85667 + (50.2877 / 3600) * ((jd - 2451545.0) / 365.25);

/** Tropical → display longitude. Identity in Western mode; sidereal in Vedic. */
function displayLon(longitude: number, jd: number): number {
  if (_zodiacMode !== 'vedic') return longitude;
  return normalizeAngle(longitude - AYANAMSA_JD(jd));
}

// Get sign from longitude
export function getSignFromLongitude(longitude: number): { sign: string; symbol: string; degree: number; minute: number } {
  const normalizedLong = normalizeAngle(longitude);
  const signIndex = Math.floor(normalizedLong / 30) % 12;
  const degreeInSign = normalizedLong % 30;
  const degree = Math.floor(degreeInSign);
  const minute = Math.floor((degreeInSign - degree) * 60);

  return {
    sign: SIGNS[signIndex].name,
    symbol: SIGNS[signIndex].symbol,
    degree,
    minute,
  };
}

// Get house for a given longitude using house cusps
// A planet is in house N if it's between cusp N and cusp N+1
export function getHouseForLongitude(longitude: number, houseCusps: number[]): number {
  const normalizedLong = normalizeAngle(longitude);

  // Check each house - a planet is in house i if it's between cusp[i] and cusp[i+1]
  for (let i = 0; i < 12; i++) {
    const nextHouse = (i + 1) % 12;
    const cusp1 = houseCusps[i];
    const cusp2 = houseCusps[nextHouse];

    // Check if longitude is between cusp1 and cusp2
    // Handle the wrap-around case (when cusp2 < cusp1, meaning we cross 0°)
    if (cusp2 < cusp1) {
      // The house spans across 0° (e.g., cusp1 = 350°, cusp2 = 20°)
      if (normalizedLong >= cusp1 || normalizedLong < cusp2) {
        return i + 1; // Houses are 1-indexed
      }
    } else {
      // Normal case
      if (normalizedLong >= cusp1 && normalizedLong < cusp2) {
        return i + 1;
      }
    }
  }

  // Fallback - should not reach here if cusps are valid
  return 1;
}

// Calculate aspects between positions
export function calculateAspects(positions: PlanetPosition[]): Aspect[] {
  const aspects: Aspect[] = [];

  for (let i = 0; i < positions.length; i++) {
    for (let j = i + 1; j < positions.length; j++) {
      let diff = Math.abs(positions[i].longitude - positions[j].longitude);
      if (diff > 180) diff = 360 - diff;

      for (const aspect of ASPECTS) {
        const orb = Math.abs(diff - aspect.angle);
        if (orb <= aspect.orb) {
          aspects.push({
            planet1: positions[i].name,
            planet2: positions[j].name,
            type: aspect.name,
            angle: aspect.angle,
            orb: orb,
            symbol: aspect.symbol,
          });
        }
      }
    }
  }

  return aspects;
}

// Main natal chart calculation
export function calculateNatalChart(
  birthDate: Date,
  latitude: number,
  longitude: number
): NatalChart {
  const jd = getJulianDay(birthDate);

  // Placidus cusps, as the server's Swiss Ephemeris draws them (Porphyry
  // inside the polar circles, where Placidus has none).
  const placed = housesAt(jd, latitude, longitude);
  let ascendant = placed.ascendant;
  let mc = placed.midheaven;
  let houseCusps = placed.cusps;

  // Vedic display mode: shift everything sidereal (Lahiri) and switch the
  // house system to whole-sign — the Vedic standard. Aspect math is unchanged
  // (angular differences are invariant under the uniform rotation).
  if (getZodiacMode() === 'vedic') {
    ascendant = displayLon(ascendant, jd);
    mc = displayLon(mc, jd);
    const lagnaStart = Math.floor(ascendant / 30) * 30;
    houseCusps = Array.from({ length: 12 }, (_, i) => normalizeAngle(lagnaStart + i * 30));
  }

  const planetPositions: PlanetPosition[] = PLANET_ELEMENTS.map((planet, index) => {
    const long = displayLon(calculatePlanetPosition(index, jd), jd);
    const signData = getSignFromLongitude(long);
    const house = getHouseForLongitude(long, houseCusps);

    return {
      name: planet.name,
      symbol: planet.symbol,
      longitude: long,
      sign: signData.sign,
      signSymbol: signData.symbol,
      degree: signData.degree,
      minute: signData.minute,
      house,
      retrograde: isRetrograde(index, jd),
    };
  });

  const houses: HouseData[] = houseCusps.map((cusp, index) => {
    const signData = getSignFromLongitude(cusp);
    return {
      number: index + 1,
      sign: signData.sign,
      signSymbol: signData.symbol,
      degree: signData.degree,
      cusp: cusp,
      planets: planetPositions.filter(p => p.house === index + 1),
    };
  });

  const aspects = calculateAspects(planetPositions);

  return {
    sun: planetPositions[0],
    moon: planetPositions[1],
    mercury: planetPositions[2],
    venus: planetPositions[3],
    mars: planetPositions[4],
    jupiter: planetPositions[5],
    saturn: planetPositions[6],
    uranus: planetPositions[7],
    neptune: planetPositions[8],
    pluto: planetPositions[9],
    ascendant: getZodiacMode() === 'vedic' ? ascendant : houseCusps[0],
    midheaven: getZodiacMode() === 'vedic' ? mc : houseCusps[9],
    houses,
    houseCusps,
    aspects,
    birthLatitude: latitude,
    birthLongitude: longitude,
  };
}

// Get planetary positions for a specific date (without house assignments)
// If no date provided, uses current time
export function getPlanetaryPositionsForDate(date?: Date): PlanetPosition[] {
  const targetDate = date || new Date();
  const jd = getJulianDay(targetDate);

  return PLANET_ELEMENTS.map((planet, index) => {
    const long = displayLon(calculatePlanetPosition(index, jd), jd);
    const signData = getSignFromLongitude(long);

    return {
      name: planet.name,
      symbol: planet.symbol,
      longitude: long,
      sign: signData.sign,
      signSymbol: signData.symbol,
      degree: signData.degree,
      minute: signData.minute,
      house: 0, // Will be calculated relative to specific chart
      retrograde: isRetrograde(index, jd),
    };
  });
}

// Get current planetary positions (without house assignments)
export function getCurrentPlanetaryPositions(): PlanetPosition[] {
  return getPlanetaryPositionsForDate();
}

// Calculate transits through a natal chart's houses for a specific date
// If no date provided, uses current time
// Uses NATAL chart's house cusps - same as Astro-Seek
export function getTransitsToNatalChartForDate(
  natalChart: NatalChart,
  targetDate?: Date,
  _currentLatitude?: number,
  _currentLongitude?: number
): TransitData[] {
  const positions = getPlanetaryPositionsForDate(targetDate);
  const natalPositions = [
    natalChart.sun, natalChart.moon, natalChart.mercury, natalChart.venus,
    natalChart.mars, natalChart.jupiter, natalChart.saturn,
    natalChart.uranus, natalChart.neptune, natalChart.pluto
  ];

  // IMPORTANT: Astro-Seek uses the NATAL chart's house cusps to determine
  // which house a transiting planet is in. The transit planets are overlaid
  // on the natal chart's fixed house system, NOT a new house system for the current moment.
  const transitHouseCusps = natalChart.houseCusps;

  return positions.map(transit => {
    // Use NATAL chart's house cusps to determine which house the transit is in
    const houseTransit = getHouseForLongitude(transit.longitude, transitHouseCusps);

    // Calculate aspects to natal positions
    const aspectsToNatal: Aspect[] = [];
    for (const natal of natalPositions) {
      let diff = Math.abs(transit.longitude - natal.longitude);
      if (diff > 180) diff = 360 - diff;

      for (const aspect of ASPECTS) {
        const orb = Math.abs(diff - aspect.angle);
        if (orb <= aspect.orb) {
          aspectsToNatal.push({
            planet1: `Transit ${transit.name}`,
            planet2: `Natal ${natal.name}`,
            type: aspect.name,
            angle: aspect.angle,
            orb,
            symbol: aspect.symbol,
          });
        }
      }
    }

    return {
      planet: transit.name,
      symbol: transit.symbol,
      currentSign: transit.sign,
      currentDegree: transit.degree,
      houseTransit,
      aspectsToNatal,
    };
  });
}

// Calculate transits through a natal chart's houses (current time)
// Uses CURRENT LOCATION houses (calculated for now at current location) - same as Astro-Seek
export function getTransitsToNatalChart(
  natalChart: NatalChart,
  _currentLatitude?: number,
  _currentLongitude?: number
): TransitData[] {
  return getTransitsToNatalChartForDate(natalChart, undefined, _currentLatitude, _currentLongitude);
}

// Legacy function name for compatibility
export function getCurrentTransits(): PlanetPosition[] {
  return getCurrentPlanetaryPositions();
}

// Legacy function for compatibility - now accepts current location
// NOTE: targetHouses parameter is informational - we return ALL transits
export function getTransitsToHouses(
  natalChart: NatalChart,
  _targetHouses: number[],
  currentLatitude?: number,
  currentLongitude?: number
): TransitData[] {
  return getTransitsToNatalChart(natalChart, currentLatitude, currentLongitude);
}

// Get transits for a future date - returns ALL transits (same as getTransitsToHouses)
// NOTE: targetHouses parameter is informational - we return ALL transits
export function getTransitsToHousesForDate(
  natalChart: NatalChart,
  _targetHouses: number[],
  targetDate: Date
): TransitData[] {
  return getTransitsToNatalChartForDate(natalChart, targetDate);
}

// ═══════════════════════════════════════════════════════════════════════════════════════════
// ADVANCED FINANCIAL ASTROLOGY - RETROGRADES, ECLIPSES, LUNAR NODES & MORE
//
// The indicators below that turn the sky into a market judgment (the Neptune
// and Pluto checks, the void-of-course Moon, declinations, the Bradley
// siderograph and both Fibonacci reports) are WITHHELD FROM THE PUBLIC SOURCE.
// Their types are here, and each function answers with an empty, neutral
// result, so the pages that show them still build.
// ═══════════════════════════════════════════════════════════════════════════════════════════

const WITHHELD_NOTE = 'This indicator is not included in the public source.';

// ===== RETROGRADE DETECTION =====
// Mercury Retrograde: ~3 times/year, ~24 days each - affects contracts, communications, tech
// Venus Retrograde: ~every 18 months, ~42 days - affects value, sentiment, luxury goods
// Mars Retrograde: ~every 26 months, ~72 days - affects action, momentum, false starts

export interface RetrogradeStatus {
  planet: string;
  isRetrograde: boolean;
  stationDate?: Date;      // When it stations (turns retrograde or direct)
  shadowEntry?: Date;      // When shadow period begins
  shadowExit?: Date;       // When shadow period ends
  financialImpact: string;
  tradingAdvice: string;
}

// Get current retrograde status for key financial planets
export function getRetrogradeStatus(date: Date = new Date()): RetrogradeStatus[] {
  const jd = getJulianDay(date);
  const statuses: RetrogradeStatus[] = [];

  // Check Mercury (index 2)
  const mercuryRetro = isRetrograde(2, jd);
  statuses.push({
    planet: 'Mercury',
    isRetrograde: mercuryRetro,
    financialImpact: mercuryRetro
      ? 'MERCURY RETROGRADE: Contracts may have errors, tech glitches on exchanges likely, miscommunication in trades'
      : 'Mercury Direct: Clear communication, good for signing contracts',
    tradingAdvice: mercuryRetro
      ? 'Reduce position sizes by 30%. Avoid signing major contracts. Double-check all orders. Expect false breakouts.'
      : 'Normal trading conditions for communications and tech.'
  });

  // Check Venus (index 3)
  const venusRetro = isRetrograde(3, jd);
  statuses.push({
    planet: 'Venus',
    isRetrograde: venusRetro,
    financialImpact: venusRetro
      ? 'VENUS RETROGRADE: Value reassessment period, sentiment shifts, luxury/consumer assets volatile'
      : 'Venus Direct: Value flows naturally, positive sentiment',
    tradingAdvice: venusRetro
      ? 'Reassess your holdings. Not ideal for new investments. Good for reviewing past trades. May see old support levels revisited.'
      : 'Normal conditions for value-based investments.'
  });

  // Check Mars (index 4)
  const marsRetro = isRetrograde(4, jd);
  statuses.push({
    planet: 'Mars',
    isRetrograde: marsRetro,
    financialImpact: marsRetro
      ? 'MARS RETROGRADE: Action stalls, false starts, momentum reverses, energy sector volatility'
      : 'Mars Direct: Forward momentum, clear action',
    tradingAdvice: marsRetro
      ? 'Existing positions may stall. Avoid aggressive new entries. Rallies may fizzle. Good for planning, not executing.'
      : 'Normal conditions for taking action.'
  });

  // The list used to stop at Mars — Jupiter through Pluto showed ℞ badges on
  // the position cards but never appeared here, so their retrogrades were
  // silently unexplained. Full coverage:
  const jupiterRetro = isRetrograde(5, jd);
  statuses.push({
    planet: 'Jupiter',
    isRetrograde: jupiterRetro,
    financialImpact: jupiterRetro
      ? 'JUPITER RETROGRADE: Growth turns inward — expansion slows, optimism gets audited'
      : 'Jupiter Direct: Expansion and luck flow outward',
    tradingAdvice: jupiterRetro
      ? 'Growth trades cool off. Review strategy rather than adding risk; luck favors patience.'
      : 'Normal growth conditions.'
  });

  const saturnRetro = isRetrograde(6, jd);
  statuses.push({
    planet: 'Saturn',
    isRetrograde: saturnRetro,
    financialImpact: saturnRetro
      ? 'SATURN RETROGRADE: Structures under review — past shortcuts and old risks resurface'
      : 'Saturn Direct: Discipline builds forward',
    tradingAdvice: saturnRetro
      ? 'Tighten risk management. Unfinished business returns for settlement.'
      : 'Normal conditions.'
  });

  const uranusRetro = isRetrograde(7, jd);
  statuses.push({
    planet: 'Uranus',
    isRetrograde: uranusRetro,
    financialImpact: uranusRetro
      ? 'URANUS RETROGRADE: Disruption turns inward — volatility builds beneath a quiet tape, then releases suddenly'
      : 'Uranus Direct: Innovation and disruption express openly',
    tradingAdvice: uranusRetro
      ? 'Quiet markets can snap without warning. Unwind impulsive positions; keep stops honest.'
      : 'Normal conditions for innovation-driven moves.'
  });

  const neptuneRetro = isRetrograde(8, jd);
  statuses.push({
    planet: 'Neptune',
    isRetrograde: neptuneRetro,
    financialImpact: neptuneRetro
      ? 'NEPTUNE RETROGRADE: Illusions dissolve — hype deflates and narratives get fact-checked by price'
      : 'Neptune Direct: Narratives and sentiment flow strongly',
    tradingAdvice: neptuneRetro
      ? 'Distrust stories, trust levels. Audit holdings for wishful thinking — bubbles leak rather than pop.'
      : 'Normal conditions; watch narrative-driven momentum.'
  });

  const plutoRetro = isRetrograde(9, jd);
  statuses.push({
    planet: 'Pluto',
    isRetrograde: plutoRetro,
    financialImpact: plutoRetro
      ? 'PLUTO RETROGRADE: Power consolidates in the dark — accumulation happens quietly, transformations grind on'
      : 'Pluto Direct: Deep structural shifts move in the open',
    tradingAdvice: plutoRetro
      ? 'Long-cycle positioning beats day noise. Watch silent accumulation; avoid fighting entrenched trends.'
      : 'Normal conditions for long-cycle plays.'
  });

  return statuses;
}

// ===== ECLIPSE DETECTION =====
// Eclipses are major market turning points - research shows LUNA/FTX collapses aligned with eclipses
// Solar Eclipse: New Moon conjunct lunar nodes (within ~18°)
// Lunar Eclipse: Full Moon conjunct lunar nodes (within ~12°)

export interface EclipseData {
  type: 'SOLAR' | 'LUNAR' | 'NONE';
  proximity: number;           // Days until/since nearest eclipse
  nearestEclipse?: {
    date: Date;
    type: 'SOLAR' | 'LUNAR';
    sign: string;
  };
  financialImpact: string;
  tradingAdvice: string;
  isEclipseSeason: boolean;    // Within 2 weeks of an eclipse
}

// Major eclipses 2024-2026 (pre-computed for efficiency)
// Source: NASA Eclipse data
const MAJOR_ECLIPSES = [
  // 2024
  { date: new Date('2024-03-25T07:00:00Z'), type: 'LUNAR' as const, sign: 'Libra' },
  { date: new Date('2024-04-08T18:00:00Z'), type: 'SOLAR' as const, sign: 'Aries' },
  { date: new Date('2024-09-18T02:00:00Z'), type: 'LUNAR' as const, sign: 'Pisces' },
  { date: new Date('2024-10-02T18:00:00Z'), type: 'SOLAR' as const, sign: 'Libra' },
  // 2025
  { date: new Date('2025-03-14T06:00:00Z'), type: 'LUNAR' as const, sign: 'Virgo' },
  { date: new Date('2025-03-29T10:00:00Z'), type: 'SOLAR' as const, sign: 'Aries' },
  { date: new Date('2025-04-12T22:00:00Z'), type: 'LUNAR' as const, sign: 'Libra' },  // KEY: Potential reversal
  { date: new Date('2025-09-07T18:00:00Z'), type: 'LUNAR' as const, sign: 'Pisces' }, // KEY: Market manipulation risk
  { date: new Date('2025-09-21T19:00:00Z'), type: 'SOLAR' as const, sign: 'Virgo' },
  // 2026
  { date: new Date('2026-02-17T12:00:00Z'), type: 'SOLAR' as const, sign: 'Aquarius' }, // KEY: Fire Horse year start
  { date: new Date('2026-03-03T11:00:00Z'), type: 'LUNAR' as const, sign: 'Virgo' },
  { date: new Date('2026-08-12T17:00:00Z'), type: 'SOLAR' as const, sign: 'Leo' },
  { date: new Date('2026-08-28T04:00:00Z'), type: 'LUNAR' as const, sign: 'Pisces' },
];

export function getEclipseProximity(date: Date = new Date()): EclipseData {
  const now = date.getTime();
  let nearestEclipse = MAJOR_ECLIPSES[0];
  let minDiff = Math.abs(now - nearestEclipse.date.getTime());

  for (const eclipse of MAJOR_ECLIPSES) {
    const diff = Math.abs(now - eclipse.date.getTime());
    if (diff < minDiff) {
      minDiff = diff;
      nearestEclipse = eclipse;
    }
  }

  const daysDiff = minDiff / (1000 * 60 * 60 * 24);
  const isEclipseSeason = daysDiff <= 14;
  const isBefore = now < nearestEclipse.date.getTime();
  const proximity = isBefore ? daysDiff : -daysDiff;

  let financialImpact: string;
  let tradingAdvice: string;

  if (daysDiff <= 3) {
    financialImpact = `🌑 ECLIPSE ZONE (${nearestEclipse.type} in ${nearestEclipse.sign}): MAJOR turning point. Historical crashes (LUNA, FTX) occurred during eclipses.`;
    tradingAdvice = 'EXTREME CAUTION. Reduce exposure significantly. Do not open new positions. Watch for sudden reversals and black swan events.';
  } else if (daysDiff <= 7) {
    financialImpact = `🌒 Eclipse approaching/passing (${nearestEclipse.type} in ${nearestEclipse.sign}): High volatility window, trend changes likely.`;
    tradingAdvice = 'Tighten stops. Expect increased volatility. Good time to close positions, not open them.';
  } else if (daysDiff <= 14) {
    financialImpact = `🌓 Eclipse season (${nearestEclipse.type} in ${nearestEclipse.sign}): Elevated uncertainty, hidden factors at play.`;
    tradingAdvice = 'Be cautious with leverage. Markets may behave unpredictably. Watch for FUD and manipulation.';
  } else {
    financialImpact = `✅ Outside eclipse season. Next eclipse: ${nearestEclipse.type} in ${nearestEclipse.sign} on ${nearestEclipse.date.toLocaleDateString()}.`;
    tradingAdvice = 'Normal conditions regarding eclipse energy.';
  }

  return {
    type: daysDiff <= 3 ? nearestEclipse.type : 'NONE',
    proximity,
    nearestEclipse: {
      date: nearestEclipse.date,
      type: nearestEclipse.type,
      sign: nearestEclipse.sign
    },
    financialImpact,
    tradingAdvice,
    isEclipseSeason
  };
}

// ===== LUNAR NODES (NORTH NODE / RAHU & SOUTH NODE / KETU) =====
// The lunar nodes are karmic points marking major life/market turning points
// North Node (☊): Direction of growth, what we're moving toward
// South Node (☋): What we're releasing, past patterns

export interface LunarNodePosition {
  northNode: {
    longitude: number;
    sign: string;
    signSymbol: string;
    degree: number;
  };
  southNode: {
    longitude: number;
    sign: string;
    signSymbol: string;
    degree: number;
  };
  financialMeaning: string;
}

// Calculate lunar node position (Mean Node calculation)
export function getLunarNodes(date: Date = new Date()): LunarNodePosition {
  const jd = getJulianDay(date);
  const T = (jd - 2451545.0) / 36525; // Julian centuries from J2000.0

  // Mean North Node longitude (retrograde motion, ~19.3° per year backwards)
  let northNodeLong = 125.0445479 - 1934.1362891 * T + 0.0020754 * T * T;
  northNodeLong = displayLon(normalizeAngle(northNodeLong), jd);

  // South Node is always opposite (180°)
  const southNodeLong = normalizeAngle(northNodeLong + 180);

  const northSign = getSignFromLongitude(northNodeLong);
  const southSign = getSignFromLongitude(southNodeLong);

  // Financial meaning based on North Node sign
  const nodeMeanings: Record<string, string> = {
    'Aries': 'North Node in Aries: Market pioneering new territory, aggressive growth favored, old safe havens (Libra) less reliable.',
    'Taurus': 'North Node in Taurus: Building lasting value favored, quick speculation (Scorpio) less reliable. Hold solid assets.',
    'Gemini': 'North Node in Gemini: Information and adaptability key, philosophical approaches (Sagittarius) may mislead.',
    'Cancer': 'North Node in Cancer: Security and protection valued, corporate structures (Capricorn) under stress.',
    'Leo': 'North Node in Leo: Risk and speculation favored, collective approaches (Aquarius) less effective.',
    'Virgo': 'North Node in Virgo: Details and analysis matter, blind faith (Pisces) dangerous. Research before investing.',
    'Libra': 'North Node in Libra: Partnerships and balance favored, solo aggressive moves (Aries) less effective.',
    'Scorpio': 'North Node in Scorpio: Transformation and deep research rewarded, surface stability (Taurus) deceptive.',
    'Sagittarius': 'North Node in Sagittarius: Big picture thinking rewarded, getting lost in details (Gemini) a trap.',
    'Capricorn': 'North Node in Capricorn: Structure and discipline rewarded, emotional decisions (Cancer) punished.',
    'Aquarius': 'North Node in Aquarius: Innovation and decentralization favored (bullish crypto!), traditional speculation (Leo) risky.',
    'Pisces': 'North Node in Pisces: Intuition and flow important, over-analysis (Virgo) may cause missed opportunities.',
  };

  return {
    northNode: {
      longitude: northNodeLong,
      sign: northSign.sign,
      signSymbol: northSign.symbol,
      degree: northSign.degree
    },
    southNode: {
      longitude: southNodeLong,
      sign: southSign.sign,
      signSymbol: southSign.symbol,
      degree: southSign.degree
    },
    financialMeaning: nodeMeanings[northSign.sign] || 'Lunar node energy active in markets.'
  };
}

// ===== NEPTUNE BUBBLE INDICATOR =====
// Neptune rules illusions, bubbles, deception, and confusion
// When Neptune makes hard aspects to key chart points = bubble risk or deceptive sentiment

export interface NeptuneBubbleIndicator {
  isBubbleRisk: boolean;
  bubbleStrength: 'HIGH' | 'MODERATE' | 'LOW' | 'NONE';
  aspects: Array<{
    aspect: string;
    orb: number;
    meaning: string;
  }>;
  warning: string;
}

// Withheld: which contacts count, and how strongly.
export function checkNeptuneBubble(_chartAspects: Aspect[]): NeptuneBubbleIndicator {
  return { isBubbleRisk: false, bubbleStrength: 'NONE', aspects: [], warning: WITHHELD_NOTE };
}

// ===== PLUTO TRANSFORMATION INDICATOR =====
// Pluto rules power, transformation, debt, and systemic change
// Pluto in Aquarius (2024-2043) = decentralization era, crypto empowerment

export interface PlutoTransformationIndicator {
  plutoSign: string;
  isTransformationActive: boolean;
  aspects: Array<{
    aspect: string;
    orb: number;
    meaning: string;
  }>;
  eraTheme: string;
}

// Withheld: which contacts count, and what each is read as.
export function checkPlutoTransformation(_chartAspects: Aspect[], plutoLongitude: number): PlutoTransformationIndicator {
  return {
    plutoSign: getSignFromLongitude(plutoLongitude).sign,
    isTransformationActive: false,
    aspects: [],
    eraTheme: WITHHELD_NOTE,
  };
}

// ===== MOON PHASE INDICATOR =====
// Moon phases have documented effects on market sentiment and volatility
// New Moon = new beginnings, good for starting positions
// Full Moon = culminations, emotional peaks, often marks reversals
// Research shows ~3% higher volatility around full moons

export interface MoonPhaseData {
  phase: 'NEW_MOON' | 'WAXING_CRESCENT' | 'FIRST_QUARTER' | 'WAXING_GIBBOUS' | 'FULL_MOON' | 'WANING_GIBBOUS' | 'LAST_QUARTER' | 'WANING_CRESCENT';
  phaseName: string;
  illumination: number;       // 0-100%
  daysUntilNewMoon: number;
  daysUntilFullMoon: number;
  lunarAge: number;           // Days into lunar cycle (0-29.5)
  tradingAdvice: string;
  volatilityFactor: number;   // withheld from the public source: always 1 here
  emoji: string;
  moonSign: string;           // Zodiac sign the Moon is in
}

export function getMoonPhase(date: Date = new Date()): MoonPhaseData {
  const jd = getJulianDay(date);

  // Get Sun and Moon positions (returns longitude directly)
  const sunLong = calculatePlanetPosition(0, jd); // Sun
  const moonLong = calculatePlanetPosition(1, jd); // Moon

  // Calculate lunar phase angle (Moon's elongation from Sun)
  let phaseAngle = moonLong - sunLong;
  if (phaseAngle < 0) phaseAngle += 360;

  // Lunar cycle is ~29.53 days
  const LUNAR_CYCLE = 29.53;
  const lunarAge = (phaseAngle / 360) * LUNAR_CYCLE;

  // Calculate illumination (simplified - peaks at Full Moon)
  const illumination = Math.round((1 - Math.cos(phaseAngle * Math.PI / 180)) / 2 * 100);

  // Determine phase
  let phase: MoonPhaseData['phase'];
  let phaseName: string;
  let emoji: string;
  let tradingAdvice: string;
  // WITHHELD FROM THE PUBLIC SOURCE: the factor a phase carries in the model.
  // 1 stands in for every phase.
  const volatilityFactor = 1;

  if (phaseAngle < 11.25) {
    phase = 'NEW_MOON';
    phaseName = 'New Moon';
    emoji = '🌑';
    tradingAdvice = '🌑 NEW MOON: Fresh starts. Good time to initiate new positions. Markets often form bottoms near new moons. Set intentions for the lunar cycle.';
  } else if (phaseAngle < 78.75) {
    phase = 'WAXING_CRESCENT';
    phaseName = 'Waxing Crescent';
    emoji = '🌒';
    tradingAdvice = '🌒 WAXING CRESCENT: Building momentum. Good for adding to positions. Energy is growing.';
  } else if (phaseAngle < 101.25) {
    phase = 'FIRST_QUARTER';
    phaseName = 'First Quarter';
    emoji = '🌓';
    tradingAdvice = '🌓 FIRST QUARTER: Decision point. Tensions may arise. Good for reassessing strategy. Minor market turns possible.';
  } else if (phaseAngle < 168.75) {
    phase = 'WAXING_GIBBOUS';
    phaseName = 'Waxing Gibbous';
    emoji = '🌔';
    tradingAdvice = '🌔 WAXING GIBBOUS: Refining positions. Momentum continues. Prepare for full moon volatility.';
  } else if (phaseAngle < 191.25) {
    phase = 'FULL_MOON';
    phaseName = 'Full Moon';
    emoji = '🌕';
    tradingAdvice = '🌕 FULL MOON: Emotional peaks, higher volatility. Often marks tops/bottoms. Avoid impulsive decisions. Good for taking profits. Research shows ~3% higher volatility.';
  } else if (phaseAngle < 258.75) {
    phase = 'WANING_GIBBOUS';
    phaseName = 'Waning Gibbous';
    emoji = '🌖';
    tradingAdvice = '🌖 WANING GIBBOUS: Distribution phase. Good for reviewing positions. Harvest gains.';
  } else if (phaseAngle < 281.25) {
    phase = 'LAST_QUARTER';
    phaseName = 'Last Quarter';
    emoji = '🌗';
    tradingAdvice = '🌗 LAST QUARTER: Release point. Good for closing positions. Let go of what isn\'t working.';
  } else {
    phase = 'WANING_CRESCENT';
    phaseName = 'Waning Crescent';
    emoji = '🌘';
    tradingAdvice = '🌘 WANING CRESCENT: Rest period. Avoid major new positions. Prepare for new lunar cycle. Good for research and planning.';
  }

  // Calculate days until next new/full moon
  const daysUntilNewMoon = phaseAngle > 0 ? LUNAR_CYCLE - lunarAge : 0;
  const daysUntilFullMoon = phaseAngle < 180 ? (180 / 360) * LUNAR_CYCLE - lunarAge : LUNAR_CYCLE - lunarAge + (180 / 360) * LUNAR_CYCLE;

  // Get Moon's zodiac sign
  const moonSignData = getSignFromLongitude(moonLong);

  return {
    phase,
    phaseName,
    illumination,
    daysUntilNewMoon: Math.round(daysUntilNewMoon * 10) / 10,
    daysUntilFullMoon: Math.round((daysUntilFullMoon % LUNAR_CYCLE) * 10) / 10,
    lunarAge: Math.round(lunarAge * 10) / 10,
    tradingAdvice,
    volatilityFactor,
    emoji,
    moonSign: moonSignData.sign,
  };
}

// ===== VOID OF COURSE MOON =====
// VOC Moon = Moon makes no major aspects before changing signs
// Traditional rule: "Nothing comes of matters begun during VOC"
// Trades initiated during VOC often fail to materialize as expected

export interface VoidOfCourseMoon {
  isVOC: boolean;
  currentMoonSign: string;
  moonSignSymbol: string;
  nextSign: string;
  nextSignSymbol: string;
  vocStartTime?: Date;           // When VOC period started
  vocEndTime?: Date;             // When Moon enters next sign
  durationMinutes?: number;      // Length of VOC period
  tradingAdvice: string;
  confidencePenalty: number;     // Percentage to reduce confidence
}

// Withheld: when the Moon counts as void of course, and what that costs a
// reading. The Moon's sign and the next one are plain astronomy.
export function getVoidOfCourseMoon(date: Date = new Date()): VoidOfCourseMoon {
  const moonSign = getSignFromLongitude(calculatePlanetPosition(1, getJulianDay(date)));
  const nextSign = SIGNS[(SIGNS.findIndex(s => s.name === moonSign.sign) + 1) % 12];
  return {
    isVOC: false,
    currentMoonSign: moonSign.sign,
    moonSignSymbol: moonSign.symbol,
    nextSign: nextSign.name,
    nextSignSymbol: nextSign.symbol,
    tradingAdvice: WITHHELD_NOTE,
    confidencePenalty: 0,
  };
}

// ===== PLANETARY INGRESS TRACKER =====
// Ingress = when a planet changes zodiac signs
// Major market energy shifts occur at ingresses, especially:
// - Sun entering Cardinal signs (Aries/Cancer/Libra/Capricorn) = quarterly market resets
// - Jupiter/Saturn sign changes = major sector rotations
// - Outer planet sign changes = generational shifts

export interface IngressData {
  planet: string;
  planetSymbol: string;
  currentSign: string;
  currentSignSymbol: string;
  nextSign: string;
  nextSignSymbol: string;
  daysUntilIngress: number;
  ingressDate: Date;
  isCardinal: boolean;          // Is the next sign cardinal (Aries/Cancer/Libra/Cap)?
  significance: 'CRITICAL' | 'HIGH' | 'MODERATE' | 'LOW';
  financialImpact: string;
}

export interface IngressReport {
  upcomingIngresses: IngressData[];
  activeTransitionPeriod: boolean;    // Within 3 days of major ingress
  transitionWarning?: string;
}

// Pre-computed major ingresses 2024-2027 (outer planets are most significant)
const MAJOR_INGRESSES = [
  { planet: 'Jupiter', date: new Date('2024-05-25T00:00:00Z'), fromSign: 'Taurus', toSign: 'Gemini', significance: 'HIGH' as const },
  { planet: 'Uranus', date: new Date('2025-07-07T00:00:00Z'), fromSign: 'Taurus', toSign: 'Gemini', significance: 'CRITICAL' as const },
  { planet: 'Saturn', date: new Date('2025-05-24T00:00:00Z'), fromSign: 'Pisces', toSign: 'Aries', significance: 'HIGH' as const },
  { planet: 'Jupiter', date: new Date('2025-06-09T00:00:00Z'), fromSign: 'Gemini', toSign: 'Cancer', significance: 'HIGH' as const },
  { planet: 'Neptune', date: new Date('2025-03-30T00:00:00Z'), fromSign: 'Pisces', toSign: 'Aries', significance: 'CRITICAL' as const },
  { planet: 'Jupiter', date: new Date('2026-06-30T00:00:00Z'), fromSign: 'Cancer', toSign: 'Leo', significance: 'MODERATE' as const },
  { planet: 'Saturn', date: new Date('2026-09-01T00:00:00Z'), fromSign: 'Aries', toSign: 'Taurus', significance: 'HIGH' as const },
  { planet: 'Uranus', date: new Date('2026-04-26T00:00:00Z'), fromSign: 'Gemini', toSign: 'Taurus', significance: 'HIGH' as const }, // Retrogrades back
];

const PLANET_SYMBOLS: Record<string, string> = {
  'Sun': '☉', 'Moon': '☽', 'Mercury': '☿', 'Venus': '♀︎', 'Mars': '♂︎',
  'Jupiter': '♃', 'Saturn': '♄', 'Uranus': '♅', 'Neptune': '♆', 'Pluto': '♇'
};

export function getUpcomingIngresses(date: Date = new Date()): IngressReport {
  const now = date.getTime();
  const upcomingIngresses: IngressData[] = [];
  let activeTransitionPeriod = false;
  let transitionWarning: string | undefined;

  // Check pre-computed major ingresses
  for (const ingress of MAJOR_INGRESSES) {
    const daysDiff = (ingress.date.getTime() - now) / (1000 * 60 * 60 * 24);

    // Include ingresses within next 90 days or past 7 days (recent)
    if (daysDiff > -7 && daysDiff < 90) {
      const toSignInfo = SIGNS.find(s => s.name === ingress.toSign);
      const fromSignInfo = SIGNS.find(s => s.name === ingress.fromSign);
      const isCardinal = ['Aries', 'Cancer', 'Libra', 'Capricorn'].includes(ingress.toSign);

      let financialImpact: string;

      if (ingress.planet === 'Uranus') {
        financialImpact = `URANUS INGRESS into ${ingress.toSign}: TECH REVOLUTION. Major disruption in ${ingress.toSign} themes. Crypto/tech volatility extreme. Expect paradigm shifts.`;
      } else if (ingress.planet === 'Neptune') {
        financialImpact = `NEPTUNE INGRESS into ${ingress.toSign}: Dream/illusion shift. Oil/pharma/crypto sentiment changes. New bubbles may form. Old illusions dissolve.`;
      } else if (ingress.planet === 'Saturn') {
        financialImpact = `SATURN INGRESS into ${ingress.toSign}: Structural reset. New regulations. ${ingress.toSign} sectors face discipline. Long-term trends establish.`;
      } else if (ingress.planet === 'Jupiter') {
        financialImpact = `JUPITER INGRESS into ${ingress.toSign}: Growth sector shift. ${ingress.toSign}-ruled assets expand. New opportunities emerge.`;
      } else {
        financialImpact = `${ingress.planet} enters ${ingress.toSign}: Energy shift in ${ingress.toSign} themes.`;
      }

      // Check if we're in transition period (within 3 days)
      if (Math.abs(daysDiff) <= 3 && (ingress.significance === 'CRITICAL' || ingress.significance === 'HIGH')) {
        activeTransitionPeriod = true;
        transitionWarning = `TRANSITION PERIOD: ${ingress.planet} ${daysDiff > 0 ? 'entering' : 'just entered'} ${ingress.toSign}. Market energy shifting. Expect volatility.`;
      }

      upcomingIngresses.push({
        planet: ingress.planet,
        planetSymbol: PLANET_SYMBOLS[ingress.planet] || '?',
        currentSign: ingress.fromSign,
        currentSignSymbol: fromSignInfo?.symbol || '?',
        nextSign: ingress.toSign,
        nextSignSymbol: toSignInfo?.symbol || '?',
        daysUntilIngress: Math.round(daysDiff),
        ingressDate: ingress.date,
        isCardinal,
        significance: ingress.significance,
        financialImpact
      });
    }
  }

  // Sort by days until ingress
  upcomingIngresses.sort((a, b) => a.daysUntilIngress - b.daysUntilIngress);

  return {
    upcomingIngresses,
    activeTransitionPeriod,
    transitionWarning
  };
}

// ===== DECLINATION & OUT OF BOUNDS PLANETS =====
// Declination = planet's position north/south of celestial equator
// Out of Bounds (OOB) = planet exceeds 23°27' (Sun's maximum declination)
// OOB planets = EXTREME, UNPREDICTABLE behavior
// OOB Moon = emotional extremes, erratic sentiment
// OOB Mars = extreme volatility, flash crashes, aggressive moves

export interface DeclinationData {
  planet: string;
  planetSymbol: string;
  declination: number;          // Degrees north (+) or south (-)
  isOutOfBounds: boolean;
  oobDirection?: 'NORTH' | 'SOUTH';
  financialImpact: string;
}

export interface DeclinationReport {
  planets: DeclinationData[];
  hasOOBPlanets: boolean;
  oobWarning?: string;
  volatilityMultiplier: number;  // 1.0 = normal, higher = more volatile
}

// Withheld: which planets count as out of bounds, and what each adds.
export function getPlanetaryDeclinations(_date: Date = new Date()): DeclinationReport {
  return { planets: [], hasOOBPlanets: false, volatilityMultiplier: 1 };
}

// BRADLEY SIDEROGRAPH - Market Turning Point Indicator
// Created by Donald Bradley (1948) - calculates sum of all planetary aspects

export interface BradleyPoint {
  date: Date;
  value: number;
  isTurningPoint: boolean;
  turningPointType?: 'PEAK' | 'TROUGH';
}

export interface BradleySiderograph {
  points: BradleyPoint[];
  currentValue: number;
  trend: 'RISING' | 'FALLING' | 'FLAT';
  nextTurningPoint?: {
    date: Date;
    type: 'PEAK' | 'TROUGH';
    daysAway: number;
  };
  nearestPeak?: { date: Date; daysAway: number };
  nearestTrough?: { date: Date; daysAway: number };
  tradingAdvice: string;
}

// Withheld: the weights, the daily value and how a turning point is found.
export function getBradleySiderograph(
  _startDate: Date = new Date(),
  _daysBack: number = 30,
  _daysForward: number = 60
): BradleySiderograph {
  return { points: [], currentValue: 0, trend: 'FLAT', tradingAdvice: WITHHELD_NOTE };
}

// FIBONACCI PLANETARY RATIOS
// Connects planetary orbital periods to Fibonacci ratios

export interface FibPlanetaryCycle {
  planet: string;
  planetSymbol: string;
  fibRatio: number;
  ratioName: string;
  cycleDescription: string;
  currentCycleDay: number;
  cycleLength: number;
  nextFibDate: Date;
  daysToNextFib: number;
  isNearFibPoint: boolean;
  tradingSignificance: string;
  bullishOutcome: string;
  bearishOutcome: string;
  currentPhaseDescription: string;
}

export interface FibonacciPlanetaryReport {
  cycles: FibPlanetaryCycle[];
  activeFibSignals: string[];
  fibConfluence: boolean;        // Multiple planets at Fib points
  volatilityAlert: boolean;
  overallSignificance: 'HIGH' | 'MODERATE' | 'LOW';
  tradingAdvice: string;
}

// Withheld: the cycles, their Fibonacci points and what each is read as.
export function getFibonacciPlanetaryReport(_date: Date = new Date()): FibonacciPlanetaryReport {
  return {
    cycles: [],
    activeFibSignals: [],
    fibConfluence: false,
    volatilityAlert: false,
    overallSignificance: 'LOW',
    tradingAdvice: WITHHELD_NOTE,
  };
}

// ===== PERSONALIZED FIBONACCI PLANETARY ANALYSIS =====
// This analyzes Fibonacci relationships between current transits and the crypto's natal chart
// Shows when transiting planets are at key Fibonacci angles from natal positions

export interface PersonalizedFibAspect {
  transitPlanet: string;
  transitSymbol: string;
  natalPlanet: string;
  natalSymbol: string;
  fibRatio: number;
  fibName: string;
  exactAngle: number;
  currentAngle: number;
  orb: number;
  isActive: boolean;
  direction: 'APPROACHING' | 'SEPARATING' | 'EXACT';
  significance: string;
}

export interface PersonalizedFibonacciReport {
  cryptoName: string;
  cryptoSymbol: string;
  activeAspects: PersonalizedFibAspect[];
  upcomingAspects: PersonalizedFibAspect[];
  fibConfluence: boolean;
  confluenceCount: number;
  overallSignal: 'STRONG_BULLISH' | 'BULLISH' | 'NEUTRAL' | 'BEARISH' | 'STRONG_BEARISH';
  tradingAdvice: string;
  keyDates: Array<{ date: Date; description: string; importance: 'HIGH' | 'MEDIUM' }>;
}

// Withheld: the angles, the orbs, and how the contacts found are weighed
// into a signal.
export function getPersonalizedFibonacciReport(
  _natal: NatalChart,
  cryptoName: string,
  _date: Date = new Date()
): PersonalizedFibonacciReport {
  return {
    cryptoName,
    cryptoSymbol: ({ Bitcoin: '₿', Ethereum: 'Ξ', Solana: '◎', Dogecoin: 'Ð', Zcash: 'ⓩ', Hyperliquid: '✦', Gold: '☉', Silver: '☽', 'Crude Oil': '♆', Oil: '♆' } as Record<string, string>)[cryptoName] ?? 'Ξ',
    activeAspects: [],
    upcomingAspects: [],
    fibConfluence: false,
    confluenceCount: 0,
    overallSignal: 'NEUTRAL',
    tradingAdvice: WITHHELD_NOTE,
    keyDates: [],
  };
}

// ===== MAJOR CONJUNCTION TRACKER =====
// Jupiter-Saturn (every ~20 years): Major economic cycle shifts
// Saturn-Neptune (every ~36 years): Reality vs. illusion crises
// Jupiter-Uranus (every ~14 years): Innovation breakthroughs

export interface MajorConjunction {
  planets: string;
  date: Date;
  sign: string;
  significance: string;
  marketImpact: string;
}

// Pre-computed major conjunctions 2020-2030
const MAJOR_CONJUNCTIONS: MajorConjunction[] = [
  {
    planets: 'Jupiter-Saturn',
    date: new Date('2020-12-21T18:00:00Z'),
    sign: 'Aquarius',
    significance: 'Great Conjunction - 20-year economic cycle reset. Last was 2000 (dot-com), before that 1980 (Reagan era).',
    marketImpact: 'HISTORIC: Started the crypto bull run. Shift from earth signs (material) to air signs (digital/decentralized) for next 200 years.'
  },
  {
    planets: 'Jupiter-Neptune',
    date: new Date('2022-04-12T14:00:00Z'),
    sign: 'Pisces',
    significance: 'Dream/delusion conjunction - maximum Neptune influence.',
    marketImpact: 'Preceded the LUNA/UST collapse by 1 month. Peak bubble territory.'
  },
  {
    planets: 'Jupiter-Uranus',
    date: new Date('2024-04-21T02:00:00Z'),
    sign: 'Taurus',
    significance: 'Innovation meets value - breakthrough in how we store/transfer value.',
    marketImpact: 'Bullish for crypto innovation. ETF approvals, institutional adoption accelerated around this time.'
  },
  {
    planets: 'Saturn-Neptune',
    date: new Date('2026-02-20T13:00:00Z'),
    sign: 'Aries',
    significance: 'MAJOR: Reality vs. illusion crisis. Last was 1989 (Berlin Wall fell).',
    marketImpact: 'CRITICAL DATE: Historically marks major structural collapses/revelations. High upheaval risk. Coming with eclipse season.'
  },
  {
    planets: 'Jupiter-Saturn',
    date: new Date('2040-10-31T12:00:00Z'),
    sign: 'Libra',
    significance: 'Next Great Conjunction - 20-year cycle continues.',
    marketImpact: 'Next major economic reset point.'
  }
];

export function getMajorConjunctions(date: Date = new Date()): {
  recent: MajorConjunction[];
  upcoming: MajorConjunction[];
  nearestSignificant?: MajorConjunction;
} {
  const now = date.getTime();
  const recent: MajorConjunction[] = [];
  const upcoming: MajorConjunction[] = [];

  for (const conj of MAJOR_CONJUNCTIONS) {
    const conjTime = conj.date.getTime();
    const daysDiff = (now - conjTime) / (1000 * 60 * 60 * 24);

    if (daysDiff > 0 && daysDiff < 365) {
      recent.push(conj);
    } else if (daysDiff <= 0 && daysDiff > -730) { // Within 2 years
      upcoming.push(conj);
    }
  }

  // Find the nearest significant conjunction
  let nearest: MajorConjunction | undefined;
  let minDiff = Infinity;
  for (const conj of MAJOR_CONJUNCTIONS) {
    const diff = Math.abs(now - conj.date.getTime());
    if (diff < minDiff) {
      minDiff = diff;
      nearest = conj;
    }
  }

  return {
    recent,
    upcoming,
    nearestSignificant: nearest
  };
}

// ===== COMBINED FINANCIAL ASTROLOGY ANALYSIS =====
// Brings together all indicators for comprehensive analysis

// ===== WEIGHTED IMPORTANCE RANKINGS FOR NEW INDICATORS =====
// Based on historical financial astrology research
export interface IndicatorWeight {
  indicator: string;
  weight: number; // 1-10 scale
  impact: 'BULLISH' | 'BEARISH' | 'VOLATILE' | 'NEUTRAL';
  importance: 'CRITICAL' | 'HIGH' | 'MODERATE' | 'LOW';
  description: string;
}

export interface WeightedIndicators {
  indicators: IndicatorWeight[];
  totalBullishWeight: number;
  totalBearishWeight: number;
  totalVolatileWeight: number;
  netScore: number;
  dominantSignal: 'BULLISH' | 'BEARISH' | 'VOLATILE' | 'NEUTRAL';
}

export interface ComprehensiveFinancialAnalysis {
  retrogradeStatus: RetrogradeStatus[];
  eclipseData: EclipseData;
  lunarNodes: LunarNodePosition;
  majorConjunctions: ReturnType<typeof getMajorConjunctions>;
  weightedIndicators: WeightedIndicators;
  overallCaution: 'EXTREME' | 'HIGH' | 'MODERATE' | 'LOW';
  summary: string;
  // New indicators
  moonPhase: MoonPhaseData;
  voidOfCourseMoon: VoidOfCourseMoon;
  upcomingIngresses: IngressReport;
  declinations: DeclinationReport;
  // Advanced indicators
  bradleySiderograph: BradleySiderograph;
  fibonacciPlanetary: FibonacciPlanetaryReport;
}

// Raw astronomical data for API input (no proprietary weights)
export interface RawFinancialAstrologyData {
  retrogradeStatus: RetrogradeStatus[];
  eclipseData: EclipseData;
  lunarNodes: LunarNodePosition;
  majorConjunctions: ReturnType<typeof getMajorConjunctions>;
  moonPhase: MoonPhaseData;
  voidOfCourseMoon: VoidOfCourseMoon;
  upcomingIngresses: IngressReport;
  declinations: DeclinationReport;
  bradleySiderograph: BradleySiderograph;
  fibonacciPlanetary: FibonacciPlanetaryReport;
}

// Get raw astronomical data (for sending to backend API)
export function getRawFinancialAstrologyData(date: Date = new Date()): RawFinancialAstrologyData {
  return {
    retrogradeStatus: getRetrogradeStatus(date),
    eclipseData: getEclipseProximity(date),
    lunarNodes: getLunarNodes(date),
    majorConjunctions: getMajorConjunctions(date),
    moonPhase: getMoonPhase(date),
    voidOfCourseMoon: getVoidOfCourseMoon(date),
    upcomingIngresses: getUpcomingIngresses(date),
    declinations: getPlanetaryDeclinations(date),
    bradleySiderograph: getBradleySiderograph(date),
    fibonacciPlanetary: getFibonacciPlanetaryReport(date),
  };
}

// This function now only gathers raw data - weighted scoring is done by the backend API
// Components should call analysisApi.calculateWeightedAnalysis() for weighted indicators
export function getComprehensiveFinancialAnalysis(date: Date = new Date()): ComprehensiveFinancialAnalysis {
  const rawData = getRawFinancialAstrologyData(date);

  // Return raw data with placeholder weighted indicators
  // The actual weighted scoring will be calculated by the backend API
  // Components must call analysisApi.calculateWeightedAnalysis() to get the real scores
  return {
    ...rawData,
    // Placeholder - real values come from API
    weightedIndicators: {
      indicators: [],
      totalBullishWeight: 0,
      totalBearishWeight: 0,
      totalVolatileWeight: 0,
      netScore: 0,
      dominantSignal: 'NEUTRAL',
    },
    overallCaution: 'LOW',
    summary: 'Loading weighted analysis from server...',
  };
}

// ===== TRUMP BIRTH DATA =====
// Donald Trump birth data (verified from birth certificate)
// Born: June 14, 1946, 10:54 AM EDT (Eastern Daylight Time = UTC-4)
// Location: Jamaica Hospital, Queens, New York
export const TRUMP_CHART = {
  name: 'Donald Trump',
  title: '47th President of the United States',
  // 10:54 AM EDT = 14:54 UTC
  birthDate: new Date('1946-06-14T14:54:00Z'),
  latitude: 40.6892,
  longitude: -73.8059,
  location: 'Queens, New York, USA',
  // Current location: White House for transit calculations
  currentLatitude: 38.8977,
  currentLongitude: -77.0365,
  currentLocation: 'The White House, Washington D.C.',
};

// ===== ASSET BIRTH DATA =====
//
// The day and the place of each birth. The hour is WITHHELD FROM THE PUBLIC
// SOURCE: noon UTC stands in for it, so the houses and angles drawn from these
// charts in this source are not the product's.

export const CRYPTO_CHARTS = {
  BTC: {
    name: 'Bitcoin',
    symbol: 'BTC',
    birthDate: new Date('2009-01-03T12:00:00Z'),
    latitude: 51.5074,
    longitude: -0.1278,
    location: 'London, UK',
    currentLatitude: 51.5074,
    currentLongitude: -0.1278,
    currentLocation: 'London, UK',
  },
  ETH: {
    name: 'Ethereum',
    symbol: 'ETH',
    birthDate: new Date('2015-07-30T12:00:00Z'),
    latitude: 47.1724,
    longitude: 8.5175,
    location: 'Zug, Switzerland',
    currentLatitude: 47.1724,
    currentLongitude: 8.5175,
    currentLocation: 'Zug, Switzerland (Ethereum Foundation HQ)',
  },
  ZEC: {
    name: 'Zcash',
    symbol: 'ZEC',
    birthDate: new Date('2016-10-28T12:00:00Z'),
    latitude: 39.7392,
    longitude: -104.9903,
    location: 'Denver, Colorado, USA',
    currentLatitude: 39.7392,
    currentLongitude: -104.9903,
    currentLocation: 'Denver, Colorado, USA (Electric Coin Co.)',
  },
  HYPE: {
    name: 'Hyperliquid',
    symbol: 'HYPE',
    birthDate: new Date('2024-11-29T12:00:00Z'),
    latitude: 1.3521,
    longitude: 103.8198,
    location: 'Singapore',
    currentLatitude: 1.3521,
    currentLongitude: 103.8198,
    currentLocation: 'Singapore (Hyperliquid Labs)',
  },
};

export const COMMODITY_CHARTS = {
  GOLD: {
    name: 'Gold',
    symbol: 'GOLD',
    birthDate: new Date('1974-12-31T12:00:00Z'),
    latitude: 40.7128,
    longitude: -74.0060,
    location: 'New York, NY (COMEX)',
    currentLatitude: 40.7128,
    currentLongitude: -74.0060,
    currentLocation: 'New York, NY (CME Group/COMEX)',
  },
  SILVER: {
    name: 'Silver',
    symbol: 'SILVER',
    birthDate: new Date('1933-07-05T12:00:00Z'),
    latitude: 40.7128,
    longitude: -74.0060,
    location: 'New York, NY (COMEX)',
    currentLatitude: 40.7128,
    currentLongitude: -74.0060,
    currentLocation: 'New York, NY (CME Group/COMEX)',
  },
  OIL: {
    name: 'Crude Oil (WTI)',
    symbol: 'OIL',
    birthDate: new Date('1983-03-30T12:00:00Z'),
    latitude: 40.7128,
    longitude: -74.0060,
    location: 'New York, NY (NYMEX)',
    currentLatitude: 40.7128,
    currentLongitude: -74.0060,
    currentLocation: 'New York, NY (CME Group/NYMEX)',
  },
};
