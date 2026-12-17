// Planet lines as GeoJSON for the astro maps, and where to label them.
// Pure: no map library and no DOM, so it runs (and is tested) in Node.
import type { Feature, FeatureCollection, MultiLineString, Position } from 'geojson';
import type { AstroLine } from './astrocartography';

export type LineType = AstroLine['lineType'];

/** What every drawn line carries; a click on the map reads it back. */
export interface LineProperties {
  planet: string;
  lineType: LineType;
  color: string;
  /** IC and DSC are drawn dashed, MC and ASC solid. */
  dashed: boolean;
}

export type LineCollection = FeatureCollection<MultiLineString, LineProperties>;

export interface LineLabel {
  key: string;
  text: string;
  color: string;
  /** [longitude, latitude] */
  lngLat: [number, number];
}

type GeoPoint = AstroLine['points'][number];

/** Web Mercator's usable band: meridian lines run across all of it. */
export const MERIDIAN_LATITUDE = 85;
/** Neighbours further apart than this are across the antimeridian (or a gap), never one segment. */
const MAX_LONGITUDE_STEP = 90;
/** Curves shorter than this get no label of their own. */
const MIN_POINTS_FOR_LABEL = 11;
/** The planets in chart order: each has its own label latitude. */
const PLANET_ORDER: readonly string[] = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'];
const LABEL_LATITUDES: readonly number[] = [8, 14, 20, 26, 32, 38, 44, 50, 56, 62];

/**
 * Where a line's label sits: MC and ASC labels in the north, IC and DSC labels
 * in the south, each planet at a latitude of its own and the horizon lines 3°
 * off the meridians, so labels of lines that run close together do not cover
 * one another (on the equator they all did).
 */
export function labelLatitude(planet: string, lineType: LineType): number {
  const level = (LABEL_LATITUDES[Math.max(0, PLANET_ORDER.indexOf(planet)) % LABEL_LATITUDES.length] ?? 8) + (isMeridian(lineType) ? 0 : 3);
  return lineType === 'MC' || lineType === 'ASC' ? level : -level;
}

export const isMeridian = (lineType: LineType): boolean => lineType === 'MC' || lineType === 'IC';
export const isDashed = (lineType: LineType): boolean => lineType === 'IC' || lineType === 'DSC';

/** Splits a path wherever two neighbouring points are more than 90° of longitude apart. */
export function splitAtAntimeridian(points: readonly GeoPoint[]): Position[][] {
  const segments: Position[][] = [];
  let current: Position[] = [];
  let previous: GeoPoint | undefined;
  for (const point of points) {
    if (previous && Math.abs(point.longitude - previous.longitude) > MAX_LONGITUDE_STEP) {
      segments.push(current);
      current = [];
    }
    current.push([point.longitude, point.latitude]);
    previous = point;
  }
  segments.push(current);
  return segments.filter(segment => segment.length >= 2);
}

/** MC and IC lines are meridians, drawn pole to pole; ASC and DSC follow their points. */
function linePaths(line: AstroLine): Position[][] {
  if (!isMeridian(line.lineType)) return splitAtAntimeridian(line.points);
  const longitude = line.points[0]?.longitude;
  return longitude === undefined ? [] : [[[longitude, -MERIDIAN_LATITUDE], [longitude, MERIDIAN_LATITUDE]]];
}

export function toLineCollection(lines: readonly AstroLine[], colorOf: (line: AstroLine) => string): LineCollection {
  const features: Feature<MultiLineString, LineProperties>[] = [];
  for (const line of lines) {
    const coordinates = linePaths(line);
    if (coordinates.length === 0) continue;
    features.push({
      type: 'Feature',
      geometry: { type: 'MultiLineString', coordinates },
      properties: { planet: line.planet, lineType: line.lineType, color: colorOf(line), dashed: isDashed(line.lineType) },
    });
  }
  return { type: 'FeatureCollection', features };
}

/** Meridians are labelled at their label latitude, curves at their point nearest it. */
export function toLineLabels(lines: readonly AstroLine[], colorOf: (line: AstroLine) => string): LineLabel[] {
  const labels: LineLabel[] = [];
  for (const line of lines) {
    let at: GeoPoint | undefined;
    const latitude = labelLatitude(line.planet, line.lineType);
    if (isMeridian(line.lineType)) {
      const longitude = line.points[0]?.longitude;
      if (longitude !== undefined) at = { latitude, longitude };
    } else if (line.points.length >= MIN_POINTS_FOR_LABEL) {
      // A horizon curve runs from far north to far south: its point nearest the label latitude.
      at = line.points.reduce((best, point) => (Math.abs(point.latitude - latitude) < Math.abs(best.latitude - latitude) ? point : best));
    }
    if (!at) continue;
    labels.push({
      key: `${line.planet}-${line.lineType}`,
      text: `${line.planetSymbol} ${line.lineType}`,
      color: colorOf(line),
      lngLat: [at.longitude, at.latitude],
    });
  }
  return labels;
}

export const isLineType = (value: unknown): value is LineType =>
  value === 'MC' || value === 'IC' || value === 'ASC' || value === 'DSC';

/** The line a clicked map feature stands for, or null for anything that is not one of ours. */
export function lineOfFeature(properties: unknown): { planet: string; lineType: LineType } | null {
  if (typeof properties !== 'object' || properties === null) return null;
  const { planet, lineType } = properties as Record<string, unknown>;
  return typeof planet === 'string' && isLineType(lineType) ? { planet, lineType } : null;
}
