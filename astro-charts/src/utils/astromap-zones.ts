// Zones, overlaps and crossings of the astro map's planet lines, and the
// reading of one place from them: the paid part of the Astro Map. Pure: no map
// library and no DOM, so it runs (and is tested) in Node.
//
// How far a line reaches, from the astrocartography literature:
// - Astrodienst: the influence reaches at least 240 km (150 miles) east or
//   west of a line, and is strongest on the line itself.
// - Jim Lewis, who created Astro*Carto*Graphy, first used 300–400 miles and
//   later up to 700 miles (1,130 km); his colleague Ken Irving took about 300
//   miles as standard. A line within about 350 miles (560 km) has a
//   predominant effect, one 700 miles away a weak one. The pull fades with
//   distance; it does not switch off at an edge.
// - Where two lines cross, both planets are angular together; practitioners
//   read about 200–350 km around the crossing.
// - A crossing's latitude (its paran) carries the pair around the world,
//   within about 1° of latitude (up to 2°), more weakly than the crossing.
// The distance to a line is exact, not read off the drawing: to a horizon
// line (ASC, DSC) it is the planet's height above or below the horizon there,
// to a meridian line (MC, IC) the angle to that meridian's great circle.
import type { Sky, SkyPlanet } from './astrocartography';
import type { LineType } from './astromap-geo';
import { ANGLE_ASPECTS, ASPECT_ORB, OBLIQUITY, angleAspectStrength, angleAspects, aspectSymbol, type AngleAspect, type AngleName, type AspectKind } from './astromap-aspects';

const DEG = Math.PI / 180;
/** Kilometres in one degree of a great circle (mean Earth radius 6,371 km). */
export const KM_PER_DEGREE = 111.195;
const MILES_PER_KM = 0.621371;
/** The three bands of a line's zone, in the miles the literature gives: 150, 350 and 700. */
export const ZONE_KM = { line: 150 / MILES_PER_KM, zone: 350 / MILES_PER_KM, edge: 700 / MILES_PER_KM } as const;
/** How far around a crossing point the pair is read. */
export const CROSSING_KM = 350;
/** A paran is in orb within 1° of its latitude and faint out to 2°. */
export const PARAN_DEGREES = { orb: 1, edge: 2 } as const;
/** The drawn horizon lines stop at this latitude, so crossings beyond it are not on the map. */
const HORIZON_LATITUDE = 75;

export type ZoneBand = 'line' | 'zone' | 'edge';
export type ThemeId =
  | 'travel' | 'home' | 'love' | 'career' | 'networking' | 'friendship' | 'adventure'
  | 'accidents' | 'money_loss' | 'trauma' | 'losing_ties' | 'drama' | 'health';
export type ThemeKind = 'good' | 'caution';
export type ThemeLevel = 'strong' | 'moderate' | 'mild';

export interface ThemeInfo {
  id: ThemeId;
  kind: ThemeKind;
  label: string;
}

/** The areas of life a line can help (good) or harm (caution), in the order they are shown. */
export const THEMES: readonly ThemeInfo[] = [
  { id: 'travel', kind: 'good', label: 'Travel' },
  { id: 'home', kind: 'good', label: 'Living & moving there' },
  { id: 'love', kind: 'good', label: 'Finding love' },
  { id: 'career', kind: 'good', label: 'Career' },
  { id: 'networking', kind: 'good', label: 'Networking' },
  { id: 'friendship', kind: 'good', label: 'Friendship' },
  { id: 'adventure', kind: 'good', label: 'Adventure' },
  { id: 'accidents', kind: 'caution', label: 'Accidents' },
  { id: 'money_loss', kind: 'caution', label: 'Losing money' },
  { id: 'trauma', kind: 'caution', label: 'Trauma & crises' },
  { id: 'losing_ties', kind: 'caution', label: 'Losing connections' },
  { id: 'drama', kind: 'caution', label: 'Relationship drama' },
  { id: 'health', kind: 'caution', label: 'Health strain' },
];
const THEME_BY_ID = new Map(THEMES.map(theme => [theme.id, theme]));
export const themeLabel = (id: ThemeId): string => THEME_BY_ID.get(id)?.label ?? id;

/** One theme of a line or a crossing, as the server reads it from the member's chart. */
export interface PersonalTheme {
  id: ThemeId;
  kind: ThemeKind;
  /** 0–100 */
  score: number;
  level: ThemeLevel;
  /** The chart's reasons, strongest first (lines only). */
  why: string[];
}

/** What the meeting of two planets means, from the member's chart. */
export interface PairReading {
  text: string;
  /** The natal aspect between the two, if any. */
  aspect: string | null;
  note: string;
  themes: PersonalTheme[];
}

const isLevel = (value: unknown): value is ThemeLevel => value === 'strong' || value === 'moderate' || value === 'mild';
const isStrings = (value: unknown): value is string[] => Array.isArray(value) && value.every(item => typeof item === 'string');

/** The themes in a server reply; anything malformed is left out. */
export function parseThemes(value: unknown): PersonalTheme[] {
  if (!Array.isArray(value)) return [];
  const themes: PersonalTheme[] = [];
  for (const item of value) {
    if (typeof item !== 'object' || item === null) continue;
    const { id, score, level, why } = item as Record<string, unknown>;
    const info = typeof id === 'string' ? THEME_BY_ID.get(id as ThemeId) : undefined;
    if (!info || typeof score !== 'number' || !Number.isFinite(score) || !isLevel(level)) continue;
    themes.push({ id: info.id, kind: info.kind, score, level, why: isStrings(why) ? why : [] });
  }
  return themes;
}

/** The crossing texts in a server reply, keyed "Sun-Moon"; anything malformed is left out. */
export function parsePairs(value: unknown): Record<string, PairReading> {
  const pairs: Record<string, PairReading> = {};
  if (typeof value !== 'object' || value === null) return pairs;
  for (const [key, entry] of Object.entries(value)) {
    if (typeof entry !== 'object' || entry === null) continue;
    const { text, aspect, note, themes } = entry as Record<string, unknown>;
    if (typeof text !== 'string' || typeof note !== 'string') continue;
    pairs[key] = { text, aspect: typeof aspect === 'string' ? aspect : null, note, themes: parseThemes(themes) };
  }
  return pairs;
}

export const levelOf = (score: number): ThemeLevel | null =>
  score >= 60 ? 'strong' : score >= 45 ? 'moderate' : score >= 30 ? 'mild' : null;

/** Between two anchors, the straight line between their values. */
function interpolate(anchors: readonly (readonly [number, number])[], x: number): number {
  const first = anchors[0];
  const last = anchors[anchors.length - 1];
  if (!first || !last || x > last[0]) return 0;
  if (x <= first[0]) return first[1];
  for (let i = 1; i < anchors.length; i++) {
    const [x1, y1] = anchors[i - 1] as readonly [number, number];
    const [x2, y2] = anchors[i] as readonly [number, number];
    if (x <= x2) return y1 + ((y2 - y1) * (x - x1)) / (x2 - x1);
  }
  return 0;
}

const ZONE_ANCHORS = [[0, 1], [ZONE_KM.line, 0.8], [ZONE_KM.zone, 0.5], [ZONE_KM.edge, 0.1]] as const;
const CROSSING_ANCHORS = [[0, 1], [200, 0.6], [CROSSING_KM, 0.25]] as const;
const PARAN_ANCHORS = [[0, 0.5], [PARAN_DEGREES.orb, 0.3], [PARAN_DEGREES.edge, 0]] as const;

/** How strongly a line is felt at a distance: 1 on it, 0.8 at 150 mi, 0.5 at 350 mi, 0.1 at 700 mi, then 0. */
export const zoneStrength = (km: number): number => interpolate(ZONE_ANCHORS, km);
/** How strongly a crossing is felt at a distance from its point: 1, 0.6 at 200 km, 0.25 at 350 km, then 0. */
export const crossingStrength = (km: number): number => interpolate(CROSSING_ANCHORS, km);
/** How strongly a paran is felt at a distance from its latitude: 0.5, 0.3 at 1°, 0 at 2°. */
export const paranStrength = (degrees: number): number => interpolate(PARAN_ANCHORS, degrees);

export function bandOf(km: number): ZoneBand | null {
  if (km <= ZONE_KM.line) return 'line';
  if (km <= ZONE_KM.zone) return 'zone';
  if (km <= ZONE_KM.edge) return 'edge';
  return null;
}

const wrap180 = (degrees: number): number => ((((degrees + 180) % 360) + 360) % 360) - 180;
/** The longitude of a planet's MC line. */
const mcLongitude = (planet: SkyPlanet, gmst: number): number => wrap180(planet.ra - gmst);

export interface LineRef {
  planet: string;
  lineType: LineType;
}

export type LineSide = 'west' | 'east';

/**
 * West of a line the planet has not yet reached the angle there: it is in the
 * angular house (1st below the Ascendant, 10th before the Midheaven, 7th above
 * the Descendant, 4th before the IC), the side Jim Lewis held stronger ("west
 * was best"). East of it the planet has just passed the angle (12th, 9th, 6th,
 * 3rd), where Gauquelin's birth statistics found planets most marked.
 */
export const HOUSE_SIDES: Readonly<Record<LineType, Readonly<Record<LineSide, number>>>> = {
  ASC: { west: 1, east: 12 },
  MC: { west: 10, east: 9 },
  DSC: { west: 7, east: 6 },
  IC: { west: 4, east: 3 },
};

export interface NearLine extends LineRef {
  km: number;
  /** Null when the line is too far to be felt. */
  band: ZoneBand | null;
  strength: number;
  /** How far the planet is from the angle here, in degrees (1° is about 111 km). */
  degrees: number;
  side: LineSide;
  /** The house of the relocated chart the planet falls in here, next to the angle. */
  house: number;
}

/**
 * How far each of the planet lines is from a place, nearest first. For each
 * planet the nearer of its MC and IC lines and the nearer of its ASC and DSC
 * lines; the other one of each pair is on the far side of the world.
 */
export function linesNear(sky: Sky, latitude: number, longitude: number): NearLine[] {
  const phi = latitude * DEG;
  const near: NearLine[] = [];
  for (const planet of sky.planets) {
    // The planet's hour angle here: 0 on its MC line, ±180 on its IC line.
    const hour = wrap180(longitude - mcLongitude(planet, sky.gmst)) * DEG;
    const meridian = Math.asin(Math.min(1, Math.cos(phi) * Math.abs(Math.sin(hour)))) / DEG;
    const delta = planet.dec * DEG;
    const altitude = Math.asin(Math.max(-1, Math.min(1,
      Math.sin(phi) * Math.sin(delta) + Math.cos(phi) * Math.cos(delta) * Math.cos(hour)))) / DEG;
    // West of an MC line the planet has yet to culminate (hour angle below 0);
    // west of an IC line it has yet to reach the lower meridian.
    const meridianType: LineType = Math.cos(hour) >= 0 ? 'MC' : 'IC';
    const meridianWest = meridianType === 'MC' ? Math.sin(hour) < 0 : Math.sin(hour) > 0;
    // East of the meridian the planet is rising: the near horizon line is its ASC.
    // West of the ASC line it has not risen yet; west of the DSC line it has not set yet.
    const horizonType: LineType = Math.sin(hour) < 0 ? 'ASC' : 'DSC';
    const horizonWest = horizonType === 'ASC' ? altitude < 0 : altitude > 0;
    const lines: [LineType, number, boolean][] = [
      [meridianType, meridian, meridianWest],
      [horizonType, Math.abs(altitude), horizonWest],
    ];
    for (const [lineType, degrees, west] of lines) {
      const km = degrees * KM_PER_DEGREE;
      const side: LineSide = west ? 'west' : 'east';
      near.push({
        planet: planet.name, lineType, km, band: bandOf(km), strength: zoneStrength(km),
        degrees, side, house: HOUSE_SIDES[lineType][side],
      });
    }
  }
  return near.sort((a, b) => a.km - b.km);
}

export interface Crossing {
  /** Unique: "Venus-DSC/Jupiter-MC". */
  id: string;
  /** The pair's text key, in chart order: "Venus-Jupiter". */
  pair: string;
  a: LineRef;
  b: LineRef;
  latitude: number;
  longitude: number;
}

type Vector = readonly [number, number, number];
const unit = (latitude: number, longitude: number): Vector => [
  Math.cos(latitude * DEG) * Math.cos(longitude * DEG),
  Math.cos(latitude * DEG) * Math.sin(longitude * DEG),
  Math.sin(latitude * DEG),
];

function crossing(planets: readonly SkyPlanet[], i: number, iType: LineType, j: number, jType: LineType, latitude: number, longitude: number): Crossing {
  const [first, second] = i < j ? [[i, iType], [j, jType]] as const : [[j, jType], [i, iType]] as const;
  const a = { planet: planets[first[0]]?.name ?? '', lineType: first[1] };
  const b = { planet: planets[second[0]]?.name ?? '', lineType: second[1] };
  return { id: `${a.planet}-${a.lineType}/${b.planet}-${b.lineType}`, pair: `${a.planet}-${b.planet}`, a, b, latitude, longitude };
}

/**
 * Every point where two different planets' lines cross on the map. A meridian
 * line meets another planet's horizon line once (the latitude where one
 * culminates as the other rises or sets); two horizon lines meet twice, on
 * opposite sides of the world. Meridians never cross each other.
 */
export function findCrossings(sky: Sky): Crossing[] {
  const { planets, gmst } = sky;
  const found: Crossing[] = [];
  planets.forEach((a, i) => {
    planets.forEach((b, j) => {
      if (i === j) return;
      const tanDec = Math.tan(b.dec * DEG);
      if (Math.abs(tanDec) < 1e-4) return;
      for (const [lineType, offset] of [['MC', 0], ['IC', 180]] as const) {
        // Where a culminates (or anti-culminates), the sidereal time is its right ascension (+180°).
        const hour = (a.ra + offset - b.ra) * DEG;
        const latitude = Math.atan(-Math.cos(hour) / tanDec) / DEG;
        if (Math.abs(latitude) > HORIZON_LATITUDE) continue;
        const longitude = wrap180(mcLongitude(a, gmst) + offset);
        found.push(crossing(planets, i, lineType, j, Math.sin(hour) < 0 ? 'ASC' : 'DSC', latitude, longitude));
      }
    });
  });
  // Both on the horizon: the two great circles 90° from where each planet is overhead.
  planets.forEach((a, i) => {
    planets.forEach((b, j) => {
      if (j <= i) return;
      const sa = unit(a.dec, mcLongitude(a, gmst));
      const sb = unit(b.dec, mcLongitude(b, gmst));
      const axis: Vector = [sa[1] * sb[2] - sa[2] * sb[1], sa[2] * sb[0] - sa[0] * sb[2], sa[0] * sb[1] - sa[1] * sb[0]];
      const length = Math.hypot(...axis);
      if (length < 1e-6) return;
      for (const sign of [1, -1]) {
        const [x, y, z] = axis.map(component => (sign * component) / length) as [number, number, number];
        const latitude = Math.asin(z) / DEG;
        if (Math.abs(latitude) > HORIZON_LATITUDE) continue;
        const longitude = Math.atan2(y, x) / DEG;
        const side = (planet: SkyPlanet): LineType => (Math.sin(wrap180(longitude - mcLongitude(planet, gmst)) * DEG) < 0 ? 'ASC' : 'DSC');
        found.push(crossing(planets, i, side(a), j, side(b), latitude, longitude));
      }
    });
  });
  return found;
}

/** Great-circle distance in kilometres. */
export function distanceKm(lat1: number, lon1: number, lat2: number, lon2: number): number {
  const dLat = (lat2 - lat1) * DEG;
  const dLon = (lon2 - lon1) * DEG;
  const h = Math.sin(dLat / 2) ** 2 + Math.cos(lat1 * DEG) * Math.cos(lat2 * DEG) * Math.sin(dLon / 2) ** 2;
  return (2 * Math.asin(Math.min(1, Math.sqrt(h)))) / DEG * KM_PER_DEGREE;
}

export interface NearCrossing {
  crossing: Crossing;
  km: number;
  strength: number;
}

export interface NearParan {
  crossing: Crossing;
  /** Degrees of latitude from the crossing's latitude. */
  degrees: number;
  strength: number;
}

/** Crossings within 350 km of a place, nearest first. */
export function crossingsNear(crossings: readonly Crossing[], latitude: number, longitude: number): NearCrossing[] {
  return crossings
    .map(crossing => ({ crossing, km: distanceKm(latitude, longitude, crossing.latitude, crossing.longitude) }))
    .filter(({ km }) => km <= CROSSING_KM)
    .map(({ crossing, km }) => ({ crossing, km, strength: crossingStrength(km) }))
    .sort((a, b) => a.km - b.km);
}

/** The parans of crossings elsewhere on the world whose latitude is within 2° of the place, closest first. */
export function paransNear(crossings: readonly Crossing[], latitude: number, skip: ReadonlySet<string> = new Set()): NearParan[] {
  return crossings
    .filter(crossing => !skip.has(crossing.id))
    .map(crossing => ({ crossing, degrees: Math.abs(latitude - crossing.latitude) }))
    .filter(({ degrees }) => degrees < PARAN_DEGREES.edge)
    .map(({ crossing, degrees }) => ({ crossing, degrees, strength: paranStrength(degrees) }))
    .sort((a, b) => a.degrees - b.degrees);
}

export interface PlaceTheme {
  id: ThemeId;
  kind: ThemeKind;
  score: number;
  level: ThemeLevel;
  /** What brings it here, strongest first: "Venus DSC", "Venus × Jupiter crossing". */
  from: string[];
}

export interface PlaceSources {
  lines: readonly NearLine[];
  crossings: readonly NearCrossing[];
  parans: readonly NearParan[];
  /** The planets' aspects to this place's own angles (aspect lines). */
  aspects?: readonly AngleAspect[];
}

/**
 * What a planet's aspect to a place's angle brings, from the member's line
 * themes for that whole axis (Ascendant and Descendant, or Midheaven and IC): a
 * square its hard side, a trine or sextile its easy side.
 */
export function axisThemes(lineThemes: (line: LineRef) => readonly PersonalTheme[], planet: string, angle: AngleName, kind: AspectKind): PersonalTheme[] {
  const best = new Map<ThemeId, PersonalTheme>();
  for (const lineType of angle === 'ASC' ? (['ASC', 'DSC'] as const) : (['MC', 'IC'] as const)) {
    for (const theme of lineThemes({ planet, lineType })) {
      if ((kind === 'Square') !== (theme.kind === 'caution')) continue;
      const held = best.get(theme.id);
      if (!held || theme.score > held.score) best.set(theme.id, theme);
    }
  }
  return [...best.values()].sort((a, b) => b.score - a.score);
}

export const lineName = ({ planet, lineType }: LineRef): string => `${planet} ${lineType}`;
export const pairName = (crossing: Crossing): string => `${crossing.a.planet} × ${crossing.b.planet}`;

/**
 * The areas of life a place is good or hard for: every line whose zone reaches
 * it, every crossing near it and every paran on its latitude, each by its own
 * strength. Influences that agree add up without passing 100 (each one closes
 * part of the gap that is left), so two moderate lines read stronger than one.
 */
export function placeThemes(
  sources: PlaceSources,
  lineThemes: (line: LineRef) => readonly PersonalTheme[],
  pairThemes: (pair: string) => readonly PersonalTheme[],
): PlaceTheme[] {
  const shares = new Map<ThemeId, { name: string; share: number }[]>();
  const add = (themes: readonly PersonalTheme[], strength: number, name: string) => {
    for (const theme of themes) {
      const share = strength * Math.min(1, Math.max(0, theme.score / 100));
      if (share <= 0) continue;
      const list = shares.get(theme.id) ?? [];
      list.push({ name, share });
      shares.set(theme.id, list);
    }
  };
  for (const line of sources.lines) if (line.band) add(lineThemes(line), line.strength, lineName(line));
  for (const near of sources.crossings) add(pairThemes(near.crossing.pair), near.strength, `${pairName(near.crossing)} crossing`);
  for (const near of sources.parans) add(pairThemes(near.crossing.pair), near.strength, `${pairName(near.crossing)} latitude`);
  for (const aspect of sources.aspects ?? []) {
    add(axisThemes(lineThemes, aspect.planet, aspect.angle, aspect.kind), angleAspectStrength(aspect.kind, aspect.orb), `${aspect.planet} ${aspectSymbol(aspect.kind)} ${aspect.angle}`);
  }

  const themes: PlaceTheme[] = [];
  for (const info of THEMES) {
    const list = shares.get(info.id);
    if (!list) continue;
    const left = list.reduce((rest, { share }) => rest * (1 - share), 1);
    const score = Math.round(100 * (1 - left));
    const level = levelOf(score);
    if (!level) continue;
    const from = [...new Set(list.sort((a, b) => b.share - a.share).map(({ name }) => name))].slice(0, 3);
    themes.push({ id: info.id, kind: info.kind, score, level, from });
  }
  return themes.sort((a, b) => b.score - a.score);
}

/** How many of the parans on a place's latitude its reading weighs: the closest four. */
export const PLACE_PARANS = 4;

/** Everything on the map that reaches one place, as its reading weighs it. */
export interface PlaceInfluences {
  /** Each planet's nearer meridian and horizon line, nearest first, whether it reaches the place or not. */
  lines: NearLine[];
  /** The lines whose zone reaches the place, nearest first. */
  reaching: (NearLine & { band: ZoneBand })[];
  crossings: NearCrossing[];
  parans: NearParan[];
  /** The planets' aspects to the place's own angles. */
  aspects: AngleAspect[];
}

/**
 * What reaches a place: its lines, the crossings near it, the closest parans
 * on its latitude (a crossing already near it is not counted again) and the
 * planets' aspects to its angles. The map's place reading, the app's and Your
 * day's place widget all start from this.
 */
export function placeInfluences(sky: Sky, crossings: readonly Crossing[], latitude: number, longitude: number): PlaceInfluences {
  const lines = linesNear(sky, latitude, longitude);
  const near = crossingsNear(crossings, latitude, longitude);
  return {
    lines,
    reaching: lines.filter((line): line is NearLine & { band: ZoneBand } => line.band !== null),
    crossings: near,
    parans: paransNear(crossings, latitude, new Set(near.map(({ crossing }) => crossing.id))).slice(0, PLACE_PARANS),
    aspects: angleAspects(sky, latitude, longitude),
  };
}

/** The top of a place reading: the four areas of life it is best for and the three most to watch for, strongest first. */
export function placeTop(themes: readonly PlaceTheme[]): { good: PlaceTheme[]; caution: PlaceTheme[] } {
  return {
    good: themes.filter(theme => theme.kind === 'good').slice(0, 4),
    caution: themes.filter(theme => theme.kind === 'caution').slice(0, 3),
  };
}

/** The member's own readings in the server's answer for their map: each line's areas of life and each crossing pair's. */
export interface ReplyThemes {
  /** Whether any line came with its areas of life: none for a member without Pro, or an answer that failed. */
  ready: boolean;
  lineThemes: (line: LineRef) => readonly PersonalTheme[];
  pairThemes: (pair: string) => readonly PersonalTheme[];
}

/** The areas of life in an answer of /astrology/astrocartography-interpretations; anything malformed is left out. */
export function replyThemes(reply: unknown): ReplyThemes {
  const byLine = new Map<string, PersonalTheme[]>();
  let pairs: Record<string, PairReading> = {};
  if (typeof reply === 'object' && reply !== null) {
    const { success, interpretations, crossings } = reply as Record<string, unknown>;
    if (success === true && typeof interpretations === 'object' && interpretations !== null) {
      for (const [lineType, planets] of Object.entries(interpretations)) {
        if (typeof planets !== 'object' || planets === null) continue;
        for (const [planet, reading] of Object.entries(planets)) {
          const themes = typeof reading === 'object' && reading !== null ? parseThemes((reading as Record<string, unknown>).themes) : [];
          if (themes.length > 0) byLine.set(`${planet} ${lineType}`, themes);
        }
      }
      pairs = parsePairs(crossings);
    }
  }
  return {
    ready: byLine.size > 0,
    lineThemes: line => byLine.get(`${line.planet} ${line.lineType}`) ?? [],
    pairThemes: pair => pairs[pair]?.themes ?? [],
  };
}

/** "380 km (240 mi)": to the nearest 10 km, which is finer than the lines are known. */
export function formatKm(km: number): string {
  if (km < 10) return 'under 10 km (6 mi)';
  const rounded = Math.round(km / 10) * 10;
  return `${rounded.toLocaleString('en-US')} km (${Math.round((rounded * MILES_PER_KM) / 5) * 5} mi)`;
}

const BAND_PHRASES: Readonly<Record<ZoneBand, string>> = {
  line: 'on the line itself, where it is strongest',
  zone: 'inside its zone, where it is clearly felt',
  edge: 'at the edge of its zone, where it is faint',
};
const BAND_SHORT: Readonly<Record<ZoneBand, string>> = {
  line: 'on the line itself',
  zone: 'inside its zone',
  edge: 'at the edge of its zone',
};
const SECOND_PHRASES: Readonly<Record<ZoneBand, string>> = {
  line: 'is just as present',
  zone: 'is clearly felt too',
  edge: 'adds a fainter note',
};

/**
 * Whether the lines around a place still reach it, and how they share it:
 * each line is felt by its own distance, the nearest one sets the tone, and
 * two lines on either side of a place blend rather than cancel.
 */
export function describeZones(lines: readonly NearLine[]): string {
  const reaching = lines.filter((line): line is NearLine & { band: ZoneBand } => line.band !== null);
  const [first, second, ...rest] = reaching;
  if (!first) {
    const nearest = lines[0];
    return nearest
      ? `None of your lines reaches this place: the nearest, your ${lineName(nearest)} line, is ${formatKm(nearest.km)} away, past the ${formatKm(ZONE_KM.edge)} that Jim Lewis gave a line at most. No planet is singled out here, so your birth chart works here as it does anywhere.`
      : 'None of your lines reaches this place.';
  }
  if (!second) {
    return `Only your ${lineName(first)} line reaches here, ${formatKm(first.km)} away: ${BAND_PHRASES[first.band]}.`;
  }
  const sentences = [
    `${reaching.length} of your lines reach here, and their zones overlap.`,
    `Your ${lineName(first)} line is the nearest, ${formatKm(first.km)} away and ${BAND_SHORT[first.band]}, so it sets the tone; your ${lineName(second)} line, ${formatKm(second.km)} away, ${SECOND_PHRASES[second.band]}.`,
  ];
  const [third] = rest;
  if (third && rest.length === 1) {
    sentences.push(`Your ${lineName(third)} line, ${formatKm(third.km)} away, adds a fainter note.`);
  } else if (rest.length > 1) {
    const names = rest.map(line => `${lineName(line)} line at ${(Math.round(line.km / 10) * 10).toLocaleString('en-US')} km`);
    sentences.push(`Further out, your ${names.slice(0, -1).join(', ')} and ${names[names.length - 1]} add fainter notes.`);
  }
  sentences.push('Being between lines does not cancel them: each is felt by its own distance, and the nearer one is the stronger.');
  return sentences.join(' ');
}

export interface Overlap {
  a: NearLine;
  b: NearLine;
  /** The pair's text key, in chart order: "Venus-Jupiter". */
  pair: string;
}

/**
 * The pairs of lines whose zones overlap at a place, the strongest blend first:
 * two different planets, both in reach. A city usually sits in several zones,
 * and their combination says more than any one planet.
 */
export function overlaps(lines: readonly NearLine[], order: readonly string[], limit = 2): Overlap[] {
  const reaching = lines.filter(line => line.band !== null);
  const found: (Overlap & { weight: number })[] = [];
  reaching.forEach((first, i) => {
    for (const second of reaching.slice(i + 1)) {
      if (first.planet === second.planet) continue;
      const [a, b] = order.indexOf(first.planet) < order.indexOf(second.planet) ? [first, second] : [second, first];
      found.push({ a, b, pair: `${a.planet}-${b.planet}`, weight: first.strength * second.strength });
    }
  });
  // The same two planets can meet on more than one pair of lines: the strongest pair speaks for them.
  const seen = new Set<string>();
  const strongest: Overlap[] = [];
  for (const { a, b, pair } of found.sort((x, y) => y.weight - x.weight)) {
    if (seen.has(pair)) continue;
    seen.add(pair);
    strongest.push({ a, b, pair });
    if (strongest.length === limit) break;
  }
  return strongest;
}

/** The areas of the twelve houses, as the server words them for the line themes. */
export const HOUSE_AREAS: readonly string[] = [
  'self and body',
  'money and possessions',
  'communication, short trips and neighbours',
  'home and family',
  'romance, fun and creativity',
  'daily work and health',
  'partners and contracts',
  'shared money, debts and crises',
  'long journeys, study and beliefs',
  'career and reputation',
  'friends, groups and hopes',
  'solitude, retreat and hidden matters',
];
export const houseArea = (house: number): string => HOUSE_AREAS[house - 1] ?? '';

/** A planet's house at birth and at a place; ascendant and midheaven signs there. */
export interface ChartAt {
  ascendantSign: string;
  midheavenSign: string;
  houses: Readonly<Record<string, number>>;
}

export interface HouseMove {
  planet: string;
  from: number;
  to: number;
}

/**
 * The relocated chart read against the birth chart: the same planets, in the
 * houses they fall in at the new place. Lines say which planets stand out
 * there; the houses say which areas of life they act on.
 */
export function houseMoves(natal: ChartAt, here: ChartAt, order: readonly string[]): HouseMove[] {
  const moves: HouseMove[] = [];
  for (const planet of order) {
    const from = natal.houses[planet];
    const to = here.houses[planet];
    if (from !== undefined && to !== undefined && from !== to) moves.push({ planet, from, to });
  }
  return moves;
}

/** Latitude at the middle of a row of a Web Mercator image of the whole world. */
export function rowLatitude(y: number, height: number): number {
  return Math.atan(Math.sinh(Math.PI * (1 - (2 * (y + 0.5)) / height))) / DEG;
}
/** Longitude at the middle of a column of an image of the whole world. */
export const columnLongitude = (x: number, width: number): number => -180 + ((x + 0.5) * 360) / width;
/** Web Mercator's top and bottom edge. */
export const MERCATOR_LATITUDE = 85.051129;

export interface Disc {
  latitude: number;
  longitude: number;
  /** 0–1 at the point itself. */
  weight: number;
}

/** A crossing's latitude (its paran): felt all around the world, within 2° of it. */
export interface Band {
  latitude: number;
  /** 0–1: the pair's weight for what is drawn. */
  weight: number;
}

/**
 * How strongly lines (and crossings) reach every point of the world, as a Web
 * Mercator image of the whole world, rows north to south, values 0–1. Each
 * line counts with its weight (0 leaves it out) times its zone strength there,
 * each crossing with its weight within 350 km of its point, each paran along
 * its whole latitude, and influences that meet add up without passing 1, as in
 * a place reading.
 */
export function zoneRaster(
  sky: Sky,
  weight: (planet: string, lineType: LineType) => number,
  width: number,
  height: number,
  discs: readonly Disc[] = [],
  bands: readonly Band[] = [],
  angleWeight: ((planet: string, angle: AngleName, kind: AspectKind) => number) | null = null,
): Float32Array {
  const left = new Float32Array(width * height).fill(1);
  const planets = sky.planets.map(planet => ({
    name: planet.name,
    sinDec: Math.sin(planet.dec * DEG),
    cosDec: Math.cos(planet.dec * DEG),
    weights: { MC: weight(planet.name, 'MC'), IC: weight(planet.name, 'IC'), ASC: weight(planet.name, 'ASC'), DSC: weight(planet.name, 'DSC') },
    // The planet's hour angle in each column, as sine and cosine.
    sin: Float64Array.from({ length: width }, (_, x) => Math.sin(wrap180(columnLongitude(x, width) - mcLongitude(planet, sky.gmst)) * DEG)),
    cos: Float64Array.from({ length: width }, (_, x) => Math.cos(wrap180(columnLongitude(x, width) - mcLongitude(planet, sky.gmst)) * DEG)),
  })).filter(planet => planet.weights.MC > 0 || planet.weights.IC > 0 || planet.weights.ASC > 0 || planet.weights.DSC > 0);

  // Aspect lines: each column's Midheaven degree, and the planets that aspect an angle at all.
  const eps = OBLIQUITY * DEG;
  const sidereal = Float64Array.from({ length: width }, (_, x) => (sky.gmst + columnLongitude(x, width)) * DEG);
  const mcDegree = Float64Array.from(sidereal, ramc => Math.atan2(Math.sin(ramc), Math.cos(ramc) * Math.cos(eps)) / DEG);
  const aspecting = angleWeight
    ? sky.planets.map(planet => ({
      lon: planet.lon,
      weights: ANGLE_ASPECTS.map(aspect => ({ ...aspect, mc: angleWeight(planet.name, 'MC', aspect.kind), asc: angleWeight(planet.name, 'ASC', aspect.kind) })),
    })).filter(planet => planet.weights.some(w => w.mc > 0 || w.asc > 0))
    : [];
  const angleRest = (lon: number, degree: number, angle: 'mc' | 'asc', weights: (typeof aspecting)[number]['weights']): number => {
    const apart = Math.abs(wrap180(lon - degree));
    let rest = 1;
    for (const aspect of weights) {
      const off = Math.abs(apart - aspect.angle);
      if (off <= ASPECT_ORB && aspect[angle] > 0) rest *= 1 - aspect[angle] * angleAspectStrength(aspect.kind, off);
    }
    return rest;
  };

  for (let y = 0; y < height; y++) {
    const latitude = rowLatitude(y, height);
    const phi = latitude * DEG;
    const sinPhi = Math.sin(phi);
    const cosPhi = Math.cos(phi);
    const tanPhi = Math.tan(phi);
    // Parans reach every longitude of their latitude alike.
    const rowRest = bands.reduce((rest, band) => rest * (1 - band.weight * paranStrength(Math.abs(latitude - band.latitude))), 1);
    for (let x = 0; x < width; x++) {
      let rest = rowRest;
      for (const planet of planets) {
        const sinH = planet.sin[x] ?? 0;
        const cosH = planet.cos[x] ?? 0;
        const meridianWeight = cosH >= 0 ? planet.weights.MC : planet.weights.IC;
        if (meridianWeight > 0) {
          const km = (Math.asin(Math.min(1, cosPhi * Math.abs(sinH))) / DEG) * KM_PER_DEGREE;
          if (km <= ZONE_KM.edge) rest *= 1 - meridianWeight * zoneStrength(km);
        }
        const horizonWeight = sinH < 0 ? planet.weights.ASC : planet.weights.DSC;
        if (horizonWeight > 0) {
          const altitude = Math.asin(Math.max(-1, Math.min(1, sinPhi * planet.sinDec + cosPhi * planet.cosDec * cosH)));
          const km = (Math.abs(altitude) / DEG) * KM_PER_DEGREE;
          if (km <= ZONE_KM.edge) rest *= 1 - horizonWeight * zoneStrength(km);
        }
      }
      if (aspecting.length > 0) {
        const ramc = sidereal[x] ?? 0;
        const ascDegree = Math.atan2(Math.cos(ramc), -(Math.sin(eps) * tanPhi + Math.cos(eps) * Math.sin(ramc))) / DEG;
        const mc = mcDegree[x] ?? 0;
        for (const planet of aspecting) rest *= angleRest(planet.lon, mc, 'mc', planet.weights) * angleRest(planet.lon, ascDegree, 'asc', planet.weights);
      }
      left[y * width + x] = rest;
    }
  }

  // Crossings: only the rows and columns within 350 km of each point.
  const reach = CROSSING_KM / KM_PER_DEGREE;
  for (const disc of discs) {
    if (disc.weight <= 0) continue;
    for (let y = 0; y < height; y++) {
      const latitude = rowLatitude(y, height);
      if (Math.abs(latitude - disc.latitude) > reach) continue;
      const span = Math.min(180, reach / Math.max(0.05, Math.cos(latitude * DEG)));
      for (let x = 0; x < width; x++) {
        const longitude = columnLongitude(x, width);
        if (Math.abs(wrap180(longitude - disc.longitude)) > span) continue;
        const share = disc.weight * crossingStrength(distanceKm(latitude, longitude, disc.latitude, disc.longitude));
        if (share > 0) left[y * width + x] = (left[y * width + x] ?? 1) * (1 - share);
      }
    }
  }
  return left.map(rest => 1 - rest);
}
