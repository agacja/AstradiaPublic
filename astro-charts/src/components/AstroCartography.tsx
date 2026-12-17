// ═══════════════════════════════════════════════════════════════════════════
// ASTROCARTOGRAPHY — planetary power lines on a world map, from the user's
// natal chart (or, in live mode, from the sky right now). Web port of
// astradia-mobile app/(tabs)/astromap.tsx.
// The map is MapLibre GL, downloaded only when a map opens (../utils/maplibre),
// on OpenFreeMap's Liberty style recoloured to Astradia's palette: lavender
// paper for the member's own map, the night sky for the live one. Lines are
// drawn by what they mean for the member: gold supports, rose tests, violet
// (muted on the live map) is the rest. The planet lines are one GeoJSON source
// that the GPU draws under the place names, so they move with the map without
// lag. Paid members (natal map) also get their lines read by area of life from
// their chart, a reading of any place they click (zones, overlaps, crossings,
// parans) and the crossings drawn as dots: ./AstroMapReadings.
// Readings open in a side panel on wide screens and in a sheet on phones.
// ═══════════════════════════════════════════════════════════════════════════
import { useState, useEffect, useRef, useCallback, useId, useMemo, useSyncExternalStore, type ReactNode } from 'react';
import type { FeatureCollection, LineString, MultiLineString, Point, Polygon } from 'geojson';
import type { ExpressionSpecification, GeoJSONSource, ImageSource, LayerSpecification, Map as MapLibreMap, MapGeoJSONFeature, PointLike, StyleSpecification } from 'maplibre-gl';
import {
  calculateAstrocartography,
  getFullInterpretation,
  getLineLabel,
  getLineRisks,
  type AstroLine,
  type AstroCartographyData,
  type LineRisk,
  getMundaneInterpretation,
} from '../utils/astrocartography';
import { calculateNatalChart, type NatalChart } from '../utils/astrology';
import { carryEverywhere, tensePatterns } from '../utils/astromap-carry';
import { lineOfFeature, splitAtAntimeridian, toLineCollection, toLineLabels, type LineCollection, type LineType } from '../utils/astromap-geo';
import { aspectLines, type AspectLine } from '../utils/astromap-aspects';
import {
  MERCATOR_LATITUDE,
  THEMES,
  ZONE_KM,
  axisThemes,
  describeZones,
  distanceKm,
  findCrossings,
  formatKm,
  houseMoves,
  lineName,
  overlaps,
  pairName,
  parsePairs,
  parseThemes,
  placeInfluences,
  placeThemes,
  themeLabel,
  zoneRaster,
  type ChartAt,
  type Crossing,
  type LineRef,
  type PairReading,
  type PersonalTheme,
  type ThemeId,
} from '../utils/astromap-zones';
import {
  CrossingPanel,
  Glyphs,
  LeadText,
  LineReading,
  PlacePanel,
  ProTeaser,
  ReadingHeader,
  ThemeLines,
  ThemePicker,
  crossingMeta,
  crossingTitle,
  formatLatitude,
  placeTitle,
  plainText,
  splitLead,
  themeMeta,
  themeTitle,
  toneClass,
  type PlaceReadingView,
  type ThemeLine,
  type Tone,
} from './AstroMapReadings';
import { STORAGE_KEY_BIRTH_DATA, birthDateUTC } from '../utils/birthData';
import { takeMapFocus } from '../utils/map-focus';
import { getAuthToken } from '../utils/api';
import { planetPath } from './ui/Glyph';
import {
  Button,
  Collapse,
  Disclosure,
  Icon,
  IconButton,
  Label,
  Mark,
  Page,
  PageHeader,
  Panel,
  ReadMore,
  Segmented,
  Sheet,
  StateLabel,
  Switch,
  cn,
  formatLongDate,
  gsap,
  reducedMotion,
  refresh,
  useGSAP,
} from '../redesign/ui';

type MapLibre = typeof import('../utils/maplibre');
/** The member's own map is drawn on lavender paper, the live sky at night. */
type SkyKind = 'day' | 'night';

const PLANET_LIST = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'];
const LINE_TYPES: readonly LineType[] = ['MC', 'IC', 'ASC', 'DSC'];
/** Lines without a health or money caution: the benefics' lines read as supportive, the rest as neutral. */
const SUPPORTIVE_PLANETS = new Set(['Sun', 'Venus', 'Jupiter']);

/** Line colours by tone. Gold supports, rose tests; the rest is the member's violet, or muted on the live sky. */
const LINE_COLOR: Readonly<Record<SkyKind, Readonly<Record<Tone, string>>>> = {
  day: { flow: '#b8800d', test: '#c8455a', rest: '#5646d1' },
  night: { flow: '#f2c14e', test: '#ff9aaa', rest: '#a99fd0' },
};
const LABEL_INK: Readonly<Record<SkyKind, Readonly<Record<Tone, string>>>> = {
  day: { flow: '#8a5a00', test: '#a8344a', rest: '#4c3fc0' },
  night: { flow: '#f2c14e', test: '#ff9aaa', rest: '#d3cbec' },
};
const LABEL_EDGE: Readonly<Record<SkyKind, Readonly<Record<Tone, string>>>> = {
  day: { flow: 'rgb(184 128 13 / 0.45)', test: 'rgb(200 69 90 / 0.4)', rest: 'rgb(86 70 209 / 0.35)' },
  night: { flow: 'rgb(242 193 78 / 0.5)', test: 'rgb(255 154 170 / 0.45)', rest: 'rgb(169 159 208 / 0.45)' },
};
const GOLD = '#c08a12';
const ROSE = '#c8455a';
const VIOLET = '#5646d1';
const INK = '#1f1a3d';
const VELLUM = '#fdfcff';
const MUTED_LINE = '#8f88b3';

/** OpenFreeMap's most detailed style: towns, villages, roads, parks. No key, no sign-up. */
const BASE_STYLE_URL = 'https://tiles.openfreemap.org/styles/liberty';

/** The base map, recoloured: every layer keeps its data and zoom rules, only its colours change. */
const BASEMAP = {
  day: {
    land: '#f6f4fc', water: '#dcd6f1', waterLine: '#cdc5ec', cover: '#ece8f8', urban: '#ebe6f6', ice: '#fbfaff', sand: '#f1edf8',
    building: '#e4def3', road: '#fdfcff', roadMajor: '#f3eefe', casing: '#d9d1ef', rail: '#cbc3e6', border: '#9e95c9', borderMinor: '#c6bee4',
    label: '#4a4468', labelMinor: '#6a6490', country: '#5f5887', waterLabel: '#6f67a2', halo: '#fbfaff',
    relief: 0.34, reliefMin: 0.36, reliefMax: 1, dots: 0.5,
  },
  night: {
    land: '#2a2250', water: '#171130', waterLine: '#221a44', cover: '#2f2757', urban: '#30285a', ice: '#3a3266', sand: '#2f2757',
    building: '#352c62', road: '#3b3270', roadMajor: '#463c80', casing: '#241c47', rail: '#3f3573', border: '#6f64a8', borderMinor: '#4a407e',
    label: '#d3cbec', labelMinor: '#a99fd0', country: '#b9b0de', waterLabel: '#8076b8', halo: '#1b1533',
    relief: 0.24, reliefMin: 0, reliefMax: 0.42, dots: 0,
  },
} as const;

type Paint = Record<string, unknown>;

/** Liberty, in Astradia's colours. */
function tintStyle(style: StyleSpecification, sky: SkyKind): StyleSpecification {
  const c = BASEMAP[sky];
  const layers = style.layers.map((layer): LayerSpecification => {
    const id = layer.id;
    const paint: Paint = { ...((layer as { paint?: Paint }).paint ?? {}) };
    const layout = (layer as { layout?: Paint }).layout ?? {};
    switch (layer.type) {
      case 'background':
        paint['background-color'] = c.land;
        break;
      case 'raster':
        // The shaded relief: a grey engraving under the colours, fading as you zoom in.
        paint['raster-saturation'] = -1;
        paint['raster-opacity'] = ['interpolate', ['linear'], ['zoom'], 0, c.relief, 6, c.relief * 0.2];
        paint['raster-brightness-min'] = c.reliefMin;
        paint['raster-brightness-max'] = c.reliefMax;
        break;
      case 'fill':
        if (id === 'water') paint['fill-color'] = c.water;
        else if (id === 'building') {
          paint['fill-color'] = c.building;
          paint['fill-outline-color'] = c.building;
        } else if ('fill-pattern' in paint) paint['fill-opacity'] = 0.12;
        else {
          paint['fill-color'] = id === 'landcover_ice' ? c.ice : id === 'landcover_sand' ? c.sand : id === 'landuse_residential' ? c.urban : c.cover;
          if ('fill-outline-color' in paint) paint['fill-outline-color'] = c.cover;
        }
        break;
      case 'fill-extrusion':
        paint['fill-extrusion-color'] = c.building;
        paint['fill-extrusion-opacity'] = 0.6;
        break;
      case 'line':
        paint['line-color'] = id.startsWith('waterway') ? c.waterLine
          : id === 'boundary_2' ? c.border
          : id.startsWith('boundary') ? c.borderMinor
          : id === 'park_outline' ? c.cover
          : id.includes('casing') ? c.casing
          : id.includes('rail') ? c.rail
          : /motorway|trunk|primary/.test(id) ? c.roadMajor
          : c.road;
        break;
      case 'symbol':
        if (!('text-field' in layout)) break;
        paint['text-color'] = id.startsWith('water') ? c.waterLabel
          : id.startsWith('label_country') ? c.country
          : /^label_(city|town|state)/.test(id) ? c.label
          : c.labelMinor;
        paint['text-halo-color'] = c.halo;
        paint['text-halo-width'] = 1.2;
        paint['text-halo-blur'] = 0.5;
        if (id.startsWith('label_')) paint['icon-opacity'] = c.dots;
        break;
      default:
        break;
    }
    return { ...layer, paint } as LayerSpecification;
  });
  return { ...style, layers };
}

/** The lines still show, on a plain background, when the base map cannot be fetched. */
const fallbackStyle = (sky: SkyKind): StyleSpecification => ({
  version: 8,
  sources: {},
  layers: [{ id: 'background', type: 'background', paint: { 'background-color': BASEMAP[sky].water } }],
});
const LINES_SOURCE = 'acg-lines';
const LINES_HIT_LAYER = 'acg-lines-hit';
const EMPTY_LINES: LineCollection = { type: 'FeatureCollection', features: [] };
/** Paid: the dots where two lines cross, and the latitude (paran) of the one selected. */
const CROSSINGS_SOURCE = 'acg-crossings';
const CROSSINGS_LAYER = 'acg-crossings-dots';
const SELECTED_CROSSING_LAYER = 'acg-crossing-selected';
const PARAN_SOURCE = 'acg-paran';
type CrossingPoints = FeatureCollection<Point, { id: string }>;
type ParanShapes = FeatureCollection<Polygon | LineString>;
const EMPTY_CROSSINGS: CrossingPoints = { type: 'FeatureCollection', features: [] };
const EMPTY_PARAN: ParanShapes = { type: 'FeatureCollection', features: [] };
/** Paid: the shading of a line's zone or of an area of life, and every crossing's latitude around the world. */
const ZONES_SOURCE = 'acg-zones';
const ZONES_LAYER = 'acg-zones-fill';
const PARANS_SOURCE = 'acg-parans';
const PARANS_LAYER = 'acg-parans-lines';
const PARANS_HOVER_LAYER = 'acg-parans-hover';
/** The zone image: the whole Web Mercator world in 360 × 360 pixels (about 110 km each at the equator). */
const ZONE_IMAGE_SIZE = 360;
const WORLD_CORNERS: [[number, number], [number, number], [number, number], [number, number]] = [
  [-180, MERCATOR_LATITUDE], [180, MERCATOR_LATITUDE], [180, -MERCATOR_LATITUDE], [-180, -MERCATOR_LATITUDE],
];
type ParanLines = FeatureCollection<LineString, { id: string; label: string; color: string }>;
/** Paid: aspect lines, where a planet makes a sextile, square or trine to a place's own angle. */
const ASPECTS_SOURCE = 'acg-aspect-lines';
const ASPECTS_HOVER_LAYER = 'acg-aspect-lines-hover';
type AspectLineShapes = FeatureCollection<MultiLineString, { id: string; label: string; color: string }>;
const NO_CROSSINGS: readonly Crossing[] = [];
/** Opacity for a value 0–1, between anchors [value, opacity] in rising order. */
type Ramp = readonly (readonly [number, number])[];
/** A line's zone: faint at its edge (700 miles), deeper in its zone, darkest on the line. */
const LINE_ZONE_RAMP: Ramp = [[0, 0], [0.0001, 0.1], [0.5, 0.26], [0.8, 0.4], [1, 0.46]];
/** An area of life: nothing below mild, then mild, moderate and strong ever darker. */
const THEME_RAMP: Ramp = [[0, 0], [0.25, 0], [0.3, 0.14], [0.45, 0.28], [0.6, 0.42], [1, 0.52]];

function opacityAt(ramp: Ramp, value: number): number {
  for (let i = 1; i < ramp.length; i++) {
    const [x1, y1] = ramp[i - 1] ?? [0, 0];
    const [x2, y2] = ramp[i] ?? [1, 0];
    if (value <= x2) return x2 === x1 ? y2 : y1 + ((y2 - y1) * (value - x1)) / (x2 - x1);
  }
  return ramp[ramp.length - 1]?.[1] ?? 0;
}
/** Street level; villages are named from about zoom 10. */
const MAX_ZOOM = 17;
const MIN_ZOOM = 1;

/** Wide screens read beside the map; phones read in a sheet. */
const WIDE_QUERY = '(min-width: 1024px)';
function subscribeWide(onChange: () => void): () => void {
  const query = window.matchMedia(WIDE_QUERY);
  query.addEventListener('change', onChange);
  return () => query.removeEventListener('change', onChange);
}
const readWide = (): boolean => window.matchMedia(WIDE_QUERY).matches;
function useWide(): boolean {
  return useSyncExternalStore(subscribeWide, readWide, () => true);
}

/** A point on the map, with the name of the nearest place label if there is one. */
interface Spot {
  latitude: number;
  longitude: number;
  name: string | null;
}

interface StoredBirthData {
  date: string;            // YYYY-MM-DD
  time?: string;           // HH:MM
  location?: string;
  latitude: number;
  longitude: number;
  timezoneOffset?: number;
}

function isStoredBirthData(value: unknown): value is StoredBirthData {
  if (typeof value !== 'object' || value === null) return false;
  const birth = value as Record<string, unknown>;
  return typeof birth.date === 'string' && Number.isFinite(birth.latitude) && Number.isFinite(birth.longitude);
}

/** The chart the rest of the app saved in this browser, if any. */
function readBirthData(): StoredBirthData | null {
  try {
    const saved = localStorage.getItem(STORAGE_KEY_BIRTH_DATA);
    const parsed: unknown = saved ? JSON.parse(saved) : null;
    return isStoredBirthData(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

type Interp = {
  title?: string; keywords: string; interpretation: string; bestFor: string; caution: string;
  healthRisk?: LineRisk['health']; financeRisk?: LineRisk['finance'];
  /** Paid: the line by area of life, from the member's chart (read with parseThemes). */
  themes?: unknown;
};
type PersonalInterps = Record<string, Record<string, Interp>>;

function isInterpretationsReply(body: unknown): body is { success: true; interpretations: PersonalInterps; crossings?: unknown } {
  if (typeof body !== 'object' || body === null) return false;
  const reply = body as Record<string, unknown>;
  return reply.success === true && typeof reply.interpretations === 'object' && reply.interpretations !== null;
}

/** The base map's style, fetched while the map code downloads; the plain fallback when it cannot be had. */
async function loadBaseStyle(signal: AbortSignal, sky: SkyKind): Promise<StyleSpecification> {
  try {
    const response = await fetch(BASE_STYLE_URL, { signal });
    if (response.ok) return tintStyle((await response.json()) as StyleSpecification, sky);
  } catch { /* offline, blocked or cancelled */ }
  return fallbackStyle(sky);
}

/** The planet lines, under the base map's first label layer so place names stay readable. */
function addLineLayers(map: MapLibreMap, sky: SkyKind): void {
  if (map.getSource(LINES_SOURCE)) return;
  map.addSource(LINES_SOURCE, { type: 'geojson', data: EMPTY_LINES });
  map.addSource(PARAN_SOURCE, { type: 'geojson', data: EMPTY_PARAN });
  map.addSource(CROSSINGS_SOURCE, { type: 'geojson', data: EMPTY_CROSSINGS });
  const beforeId = map.getStyle().layers.find(layer => layer.type === 'symbol')?.id;
  // Lowest of ours: the shading of a zone or an area of life, then every crossing's latitude.
  map.addSource(ZONES_SOURCE, { type: 'image', url: blankImage(), coordinates: WORLD_CORNERS });
  map.addLayer({
    id: ZONES_LAYER,
    type: 'raster',
    source: ZONES_SOURCE,
    layout: { visibility: 'none' },
    paint: { 'raster-resampling': 'linear', 'raster-fade-duration': 0 },
  }, beforeId);
  map.addSource(PARANS_SOURCE, { type: 'geojson', data: paranLines([], () => INK) });
  map.addLayer({
    id: PARANS_LAYER,
    type: 'line',
    source: PARANS_SOURCE,
    paint: { 'line-color': ['get', 'color'], 'line-width': 1.2, 'line-opacity': 0.7, 'line-dasharray': [6, 4] },
  }, beforeId);
  // Wide and invisible, for the name under the pointer only: a click there still reads the place.
  map.addLayer({
    id: PARANS_HOVER_LAYER,
    type: 'line',
    source: PARANS_SOURCE,
    paint: { 'line-color': '#000000', 'line-width': 9, 'line-opacity': 0 },
  }, beforeId);
  map.addSource(ASPECTS_SOURCE, { type: 'geojson', data: aspectLineShapes([]) });
  map.addLayer({
    id: 'acg-aspect-lines',
    type: 'line',
    source: ASPECTS_SOURCE,
    layout: { 'line-cap': 'round' },
    paint: { 'line-color': ['get', 'color'], 'line-width': 1.8, 'line-opacity': 0.85, 'line-dasharray': [0.4, 2.4] },
  }, beforeId);
  map.addLayer({
    id: ASPECTS_HOVER_LAYER,
    type: 'line',
    source: ASPECTS_SOURCE,
    paint: { 'line-color': '#000000', 'line-width': 9, 'line-opacity': 0 },
  }, beforeId);
  // A selected crossing's latitude, around the world: a faint ±1° band and a dashed line.
  map.addLayer({
    id: 'acg-paran-band',
    type: 'fill',
    source: PARAN_SOURCE,
    filter: ['==', ['geometry-type'], 'Polygon'],
    paint: { 'fill-color': VIOLET, 'fill-opacity': 0.09 },
  }, beforeId);
  map.addLayer({
    id: 'acg-paran-line',
    type: 'line',
    source: PARAN_SOURCE,
    filter: ['==', ['geometry-type'], 'LineString'],
    paint: { 'line-color': VIOLET, 'line-width': 1.5, 'line-opacity': 0.85, 'line-dasharray': [3, 2] },
  }, beforeId);
  map.addLayer({
    id: 'acg-lines-solid',
    type: 'line',
    source: LINES_SOURCE,
    filter: ['==', ['get', 'dashed'], false],
    layout: { 'line-cap': 'round', 'line-join': 'round' },
    paint: { 'line-color': ['get', 'color'], 'line-width': ['interpolate', ['linear'], ['zoom'], 1, 2, 6, 3.2], 'line-opacity': 0.9 },
  }, beforeId);
  map.addLayer({
    id: 'acg-lines-dashed',
    type: 'line',
    source: LINES_SOURCE,
    filter: ['==', ['get', 'dashed'], true],
    layout: { 'line-join': 'round' },
    paint: { 'line-color': ['get', 'color'], 'line-width': ['interpolate', ['linear'], ['zoom'], 1, 1.7, 6, 2.6], 'line-opacity': 0.9, 'line-dasharray': [3, 2.2] },
  }, beforeId);
  // Wide and invisible: it takes the clicks, so a 2–3 px line is easy to hit.
  map.addLayer({
    id: LINES_HIT_LAYER,
    type: 'line',
    source: LINES_SOURCE,
    paint: { 'line-color': '#000000', 'line-width': 16, 'line-opacity': 0 },
  });
  // On top of everything, so a dot is easy to click where two lines meet.
  map.addLayer({
    id: CROSSINGS_LAYER,
    type: 'circle',
    source: CROSSINGS_SOURCE,
    paint: {
      'circle-radius': ['interpolate', ['linear'], ['zoom'], 1, 3, 6, 5.5],
      'circle-color': sky === 'night' ? '#f3effc' : INK,
      'circle-opacity': 0.9,
      'circle-stroke-color': sky === 'night' ? '#1b1533' : VELLUM,
      'circle-stroke-width': 1.5,
    },
  });
  map.addLayer({
    id: SELECTED_CROSSING_LAYER,
    type: 'circle',
    source: CROSSINGS_SOURCE,
    filter: ['==', ['get', 'id'], ''],
    paint: {
      'circle-radius': ['interpolate', ['linear'], ['zoom'], 1, 6, 6, 8],
      'circle-color': VIOLET,
      'circle-stroke-color': VELLUM,
      'circle-stroke-width': 2.5,
    },
  });
}

/** The latitude band of a crossing's paran, split at Greenwich so no shape spans the whole world. */
function paranShapes(latitude: number): ParanShapes {
  const south = Math.max(-85, latitude - 1);
  const north = Math.min(85, latitude + 1);
  const band = (west: number, east: number): Polygon => ({
    type: 'Polygon',
    coordinates: [[[west, south], [east, south], [east, north], [west, north], [west, south]]],
  });
  return {
    type: 'FeatureCollection',
    features: [
      { type: 'Feature', geometry: band(-180, 0), properties: {} },
      { type: 'Feature', geometry: band(0, 180), properties: {} },
      { type: 'Feature', geometry: { type: 'LineString', coordinates: [[-180, latitude], [0, latitude], [180, latitude]] }, properties: {} },
    ],
  };
}

function crossingPoints(crossings: readonly Crossing[]): CrossingPoints {
  return {
    type: 'FeatureCollection',
    features: crossings.map(crossing => ({
      type: 'Feature',
      geometry: { type: 'Point', coordinates: [crossing.longitude, crossing.latitude] },
      properties: { id: crossing.id },
    })),
  };
}

/** Settlements only (not a country or sea label); a bigger place wins a close call. */
const PLACE_RANKS: Readonly<Record<string, number>> = { city: 0, town: 1, village: 2, suburb: 3, hamlet: 4 };

/** The name of the place label nearest a click, from the base map's own labels: no lookup service. */
function placeNameAt(map: MapLibreMap, point: { x: number; y: number }): string | null {
  const box: [PointLike, PointLike] = [[point.x - 28, point.y - 28], [point.x + 28, point.y + 28]];
  let best: { name: string; cost: number } | null = null;
  for (const feature of map.queryRenderedFeatures(box) as MapGeoJSONFeature[]) {
    if (feature.sourceLayer !== 'place' || feature.geometry.type !== 'Point') continue;
    const properties: Record<string, unknown> = feature.properties ?? {};
    const rank = PLACE_RANKS[String(properties.class)];
    const name = [properties['name:en'], properties.name_en, properties['name:latin'], properties.name]
      .find((value): value is string => typeof value === 'string' && value.length > 0);
    if (rank === undefined || !name) continue;
    const [longitude = 0, latitude = 0] = feature.geometry.coordinates;
    const at = map.project([longitude, latitude]);
    const cost = Math.hypot(at.x - point.x, at.y - point.y) + 6 * rank;
    if (!best || cost < best.cost) best = { name, cost };
  }
  return best?.name ?? null;
}

/** A 1 × 1 transparent picture: what the shading holds while nothing is shaded. */
function blankImage(): string {
  const canvas = document.createElement('canvas');
  canvas.width = 1;
  canvas.height = 1;
  return canvas.toDataURL('image/png');
}

function rgbOf(hex: string): [number, number, number] {
  const value = Number.parseInt(hex.slice(1), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
}

/** Zone values (0–1, Web Mercator rows) painted in one colour, stronger places more opaque. */
function zoneImage(values: Float32Array, size: number, color: string, ramp: Ramp): string {
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const context = canvas.getContext('2d');
  if (!context) return blankImage();
  const image = context.createImageData(size, size);
  const [red, green, blue] = rgbOf(color);
  values.forEach((value, i) => {
    const alpha = opacityAt(ramp, value);
    image.data[i * 4] = red;
    image.data[i * 4 + 1] = green;
    image.data[i * 4 + 2] = blue;
    image.data[i * 4 + 3] = Math.round(alpha * 255);
  });
  context.putImageData(image, 0, 0);
  return canvas.toDataURL('image/png');
}

const ASPECT_WORDS: Readonly<Record<AspectLine['kind'], string>> = { Square: 'square', Trine: 'trine', Sextile: 'sextile' };

/** Aspect lines as dotted lines, rose for a square and gold for a trine or sextile, named for the pointer. */
function aspectLineShapes(lines: readonly AspectLine[]): AspectLineShapes {
  return {
    type: 'FeatureCollection',
    features: lines.map(line => {
      const angle = line.angle === 'ASC' ? 'Ascendant' : 'Midheaven';
      return {
        type: 'Feature',
        geometry: { type: 'MultiLineString', coordinates: line.angle === 'MC' ? [line.points.map(point => [point.longitude, point.latitude])] : splitAtAntimeridian(line.points) },
        properties: {
          id: line.id,
          label: `Aspect line: ${line.planet} ${ASPECT_WORDS[line.kind]} the local ${angle}`,
          color: line.kind === 'Square' ? ROSE : GOLD,
        },
      };
    }),
  };
}

/** Each crossing's latitude as a line around the whole world, named for the pointer. */
function paranLines(crossings: readonly Crossing[], colorOf: (crossing: Crossing) => string): ParanLines {
  return {
    type: 'FeatureCollection',
    features: crossings.map(crossing => ({
      type: 'Feature',
      geometry: { type: 'LineString', coordinates: [[-180, crossing.latitude], [0, crossing.latitude], [180, crossing.latitude]] },
      properties: {
        id: crossing.id,
        label: `${pairName(crossing)} paran, ${formatLatitude(crossing.latitude)} (${lineName(crossing.a)} × ${lineName(crossing.b)})`,
        color: colorOf(crossing),
      },
    })),
  };
}

const CHART_KEYS = {
  Sun: 'sun', Moon: 'moon', Mercury: 'mercury', Venus: 'venus', Mars: 'mars',
  Jupiter: 'jupiter', Saturn: 'saturn', Uranus: 'uranus', Neptune: 'neptune', Pluto: 'pluto',
} as const;

/** A chart's houses: each planet's house and the signs on the Ascendant and Midheaven. */
function chartAt(chart: NatalChart): ChartAt {
  const houses: Record<string, number> = {};
  for (const [planet, key] of Object.entries(CHART_KEYS)) houses[planet] = chart[key].house;
  return { ascendantSign: chart.houses[0]?.sign ?? '', midheavenSign: chart.houses[9]?.sign ?? '', houses };
}

/** The birth chart cast for a place (the birthplace, or another: relocated); null if it cannot be cast. */
function castChart(birth: Date, latitude: number, longitude: number): NatalChart | null {
  try {
    return calculateNatalChart(birth, latitude, longitude);
  } catch {
    return null;
  }
}

/** The pin on the place being read: a drawn map pin, its point on the place. */
function placeElement(): HTMLElement {
  const element = document.createElement('div');
  // Clicks go through the pin to the map, so a place next to it can be pinned too.
  element.className = 'pointer-events-none text-ink';
  element.innerHTML = '<svg width="30" height="30" viewBox="0 0 20 20" aria-hidden="true"><path d="M10 18.4s5.6-5.2 5.6-9.5A5.6 5.6 0 0 0 4.4 8.9c0 4.3 5.6 9.5 5.6 9.5Z" fill="currentColor" stroke="#fdfcff" stroke-width="1.3" stroke-linejoin="round"/><circle cx="10" cy="8.8" r="2.1" fill="#fdfcff"/></svg>';
  return element;
}

/** "♀ DSC" on the map, with the planet drawn as the app's own glyph. */
function labelElement(planet: string, lineType: LineType, tone: Tone, sky: SkyKind, dim: boolean): HTMLElement {
  const element = document.createElement('div');
  element.className = sky === 'night'
    ? 'pointer-events-none flex items-center gap-1 whitespace-nowrap rounded-[8px] border bg-night-2 px-1.5 py-[3px] text-[11.5px] font-semibold leading-none tabular-nums'
    : 'pointer-events-none flex items-center gap-1 whitespace-nowrap rounded-[8px] border bg-vellum px-1.5 py-[3px] text-[11.5px] font-semibold leading-none tabular-nums';
  element.style.color = LABEL_INK[sky][tone];
  element.style.borderColor = LABEL_EDGE[sky][tone];
  element.style.opacity = dim ? '0.35' : '1';
  element.setAttribute('aria-hidden', 'true');
  element.innerHTML = `<svg width="13" height="13" viewBox="-10 -10 20 20" style="flex-shrink:0"><path d="${planetPath(planet)}" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/></svg><span>${lineType}</span>`;
  return element;
}

/** Where the member was born: a violet ring with its centre marked. */
function birthElement(): HTMLElement {
  const element = document.createElement('div');
  element.className = 'grid size-[18px] place-items-center rounded-full border-[2.5px] border-violet bg-vellum';
  element.title = 'Where you were born';
  element.innerHTML = '<span class="block size-[6px] rounded-full bg-violet"></span>';
  return element;
}

/** A map that was replaced or removed is never drawn on. */
function isCurrentMap(map: MapLibreMap | null, current: { readonly current: MapLibreMap | null }): map is MapLibreMap {
  return map !== null && map === current.current;
}

function toggled<T>(set: ReadonlySet<T>, item: T): Set<T> {
  const next = new Set(set);
  if (next.has(item)) next.delete(item);
  else next.add(item);
  return next;
}

const named = (planet: string): string => (planet === 'Sun' || planet === 'Moon' ? `the ${planet}` : planet);
const capitalized = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);
/** "Venus on your Descendant"; on the live map the line is the sky's: "Venus on the Descendant". */
const lineTitle = ({ planet, lineType }: LineRef, live: boolean): string => `${capitalized(named(planet))} on ${live ? 'the' : 'your'} ${getLineLabel(lineType)}`;

/** What each angle is about, for the guide. */
const ANGLE_AREAS: Readonly<Record<LineType, string>> = {
  MC: 'career and reputation',
  IC: 'home and roots',
  ASC: 'self, body and how you come across',
  DSC: 'partners and close ties',
};

/** Navigate inside the app: the shell follows the address (it listens for popstate). */
function openChartScreen(): void {
  window.history.pushState({ tab: 'personal', crypto: null }, '', '/personal');
  window.dispatchEvent(new PopStateEvent('popstate', { state: { tab: 'personal', crypto: null } }));
}

/* ─── Small pieces ───────────────────────────────────────────────────────── */

/** A line drawn in its tone, for the legend: solid, or dashed for the IC and Descendant. */
function LineSample({ color, dashed = false }: { color: string; dashed?: boolean }) {
  return (
    <svg width="26" height="8" viewBox="0 0 26 8" aria-hidden="true" className="shrink-0">
      <path d="M2 4h22" stroke={color} strokeWidth="3" strokeLinecap="round" strokeDasharray={dashed ? '4.5 3.5' : undefined} />
    </svg>
  );
}

/** A button that stays pressed: an angle, a planet. */
function Toggle({ on, onClick, title, children, className }: { on: boolean; onClick: () => void; title?: string; children: ReactNode; className?: string }) {
  return (
    <button
      type="button"
      aria-pressed={on}
      onClick={onClick}
      title={title}
      className={cn(
        'inline-flex min-h-11 items-center gap-2 rounded-[12px] px-3 text-[15px] font-semibold transition-colors duration-200',
        on ? 'bg-violet-soft text-violet-deep hover:bg-[#e1dbfb]' : 'text-ink-muted shadow-[inset_0_0_0_1.5px_var(--color-line-strong)] hover:bg-mist hover:text-ink',
        className,
      )}
    >
      {children}
    </button>
  );
}

/** The four corners of a frame: "show the whole world". Drawn on the toolkit's 20px grid. */
function WorldIcon() {
  return (
    <svg viewBox="0 0 20 20" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3.4 7.2V5a1.6 1.6 0 0 1 1.6-1.6h2.2M12.8 3.4H15A1.6 1.6 0 0 1 16.6 5v2.2M16.6 12.8V15a1.6 1.6 0 0 1-1.6 1.6h-2.2M7.2 16.6H5A1.6 1.6 0 0 1 3.4 15v-2.2" />
      <path d="M6.6 10a3.4 3.4 0 1 0 6.8 0a3.4 3.4 0 1 0-6.8 0" />
    </svg>
  );
}

/** Where the stars sit: a small seeded sequence, so they never move between renders. */
function starPositions(count: number, seed: number) {
  const numbers: number[] = [];
  let state = seed;
  for (let i = 0; i < count * 4; i++) {
    state = (state * 9301 + 49297) % 233280;
    numbers.push(state / 233280);
  }
  return Array.from({ length: count }, (_, i) => ({
    left: (numbers[i * 4] ?? 0) * 100,
    top: (numbers[i * 4 + 1] ?? 0) * 100,
    size: 1.1 + (numbers[i * 4 + 2] ?? 0) * 1.4,
    opacity: 0.12 + (numbers[i * 4 + 3] ?? 0) * 0.3,
    twinkle: i % 4 === 0,
  }));
}

/** Faint, fixed stars behind a night surface, a few of them breathing. */
function StarField({ count = 30, seed = 11 }: { count?: number; seed?: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const stars = useMemo(() => starPositions(count, seed), [count, seed]);
  useGSAP(
    () => {
      if (reducedMotion()) return;
      gsap.utils.toArray<HTMLElement>('[data-twinkle]').forEach((el, i) => {
        gsap.to(el, { opacity: 0.06, duration: 2.8 + (i % 4) * 0.7, repeat: -1, yoyo: true, ease: 'sine.inOut', delay: i * 0.4 });
      });
    },
    { scope: ref },
  );
  return (
    <div ref={ref} aria-hidden="true" className="pointer-events-none absolute inset-0">
      {stars.map((star, i) => (
        <span
          key={i}
          data-twinkle={star.twinkle ? '' : undefined}
          className="absolute rounded-full bg-night-ink"
          style={{ left: `${star.left}%`, top: `${star.top}%`, width: star.size, height: star.size, opacity: star.opacity }}
        />
      ))}
    </div>
  );
}

/** The name of a parans or aspect line under the pointer. Its own state, so hovering never re-renders the map screen. */
function MapTip({ register, bounds }: { register: (show: (tip: { x: number; y: number; text: string } | null) => void) => void; bounds: () => number }) {
  const [tip, setTip] = useState<{ x: number; y: number; text: string } | null>(null);
  useEffect(() => { register(setTip); }, [register]);
  if (!tip) return null;
  const width = bounds();
  const left = Math.min(Math.max(tip.x, 150), Math.max(150, width - 150));
  return (
    <div
      role="tooltip"
      className="pointer-events-none absolute z-[3] max-w-[300px] -translate-x-1/2 -translate-y-[calc(100%+14px)] rounded-[12px] border border-line bg-vellum px-3 py-2 text-[13.5px] font-medium leading-snug text-ink shadow-pop"
      style={{ left, top: tip.y }}
    >
      {tip.text}
    </div>
  );
}

/* ─── The line guide ─────────────────────────────────────────────────────── */

const TONE_WORDS: Readonly<Record<Tone, string>> = { flow: 'Supportive', test: 'Testing', rest: 'Neutral' };

function LineGuide({ open, onClose, tab, onTab, live, pro, personal, getInterp, getRisks, isRisky, toneOf, onOpenLine }: {
  open: boolean;
  onClose: () => void;
  tab: 'all' | 'caution';
  onTab: (tab: 'all' | 'caution') => void;
  live: boolean;
  pro: boolean;
  personal: boolean;
  getInterp: (planet: string, lineType: string) => Interp;
  getRisks: (planet: string, lineType: string) => LineRisk;
  isRisky: (planet: string, lineType: string) => boolean;
  toneOf: (line: LineRef) => Tone;
  onOpenLine: (line: LineRef) => void;
}) {
  return (
    <Sheet open={open} onClose={onClose} title="Line guide" size="lg">
      <div className="flex flex-col gap-10">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <Segmented
            label="Lines in the guide"
            value={tab}
            onChange={onTab}
            options={[
              { value: 'all', label: 'All lines' },
              { value: 'caution', label: <><Mark kind="test" className="size-[9px]" />Testing lines</> },
            ]}
          />
          {personal && <StateLabel kind="live" className="text-[15px]">Personalized to your natal chart</StateLabel>}
        </div>

        {tab === 'all' && !live && (
          <Disclosure title="How far a line reaches, and how lines meet">
            <div className="flex flex-col gap-5 pb-2 pt-1 text-[16px] leading-relaxed text-ink-2">
              <div className="flex flex-col gap-1">
                <h3 className="text-[16px] font-semibold text-ink">How far a line reaches</h3>
                <p>
                  A line is strongest where it runs, and its pull fades with distance instead of stopping at an edge.
                  Astrodienst gives each line at least 240 km (150 mi) east and west of it. Jim Lewis, who created
                  astrocartography, first allowed 300–400 miles and later up to 700 miles (1,130 km), and his colleague
                  Ken Irving worked with about 300 miles: within about 560 km (350 mi) a line predominates, and at
                  1,100 km it is weak. A place between two lines feels both, each by its own distance: they do not
                  cancel, and the nearer one leads.
                </p>
              </div>
              <div className="flex flex-col gap-1">
                <h3 className="text-[16px] font-semibold text-ink">Crossings and parans</h3>
                <p>
                  Where two lines cross, both planets were on an angle at the same moment, and their meanings blend.
                  Practitioners read about 200–350 km around the crossing, and the aspect between the two planets in
                  your birth chart colours it: a trine or sextile blends easily, a square or opposition is strong but
                  tense. The crossing's latitude carries the pairing around the world (its paran), within about 1° of
                  latitude and faintly up to 2°, more softly than at the crossing itself.
                </p>
              </div>
              <div className="flex flex-col gap-1">
                <h3 className="text-[16px] font-semibold text-ink">Aspect lines</h3>
                <p>
                  The main lines are a planet on an angle. Between them, your planets also make sextiles, squares and
                  trines to each place's own Ascendant and Midheaven (dotted lines): a square brings out a planet's
                  harder side there, a trine or sextile its easier side. A square to the Ascendant falls on the whole
                  horizon, partners included. Some astrocartography software draws these; there is no standard orb, so
                  they count here within 3° and less than the main lines.
                </p>
              </div>
              <div className="flex flex-col gap-1">
                <h3 className="text-[16px] font-semibold text-ink">What you carry everywhere</h3>
                <p>
                  A place turns planets up and moves them into other houses, but your birth chart goes with you.
                  Each place reading says how its patterns for partners, love and feelings stand there, and where
                  your tense patterns fall. Near where you were born, your chart barely changes at all.
                </p>
              </div>
              <p className="text-[14px] text-ink-muted">
                {pro
                  ? 'Your map reads all of this for you: click any place, or a dot where two lines cross.'
                  : 'Astradia Pro reads all of this from your chart, for any place you click.'}
                {' '}Symbolic astrology: these are the tradition's rules of thumb, not measured effects.
              </p>
            </div>
          </Disclosure>
        )}

        {LINE_TYPES.map(lineType => {
          const planets = PLANET_LIST.filter(planet => tab === 'all' || isRisky(planet, lineType));
          if (planets.length === 0) return null;
          return (
            <section key={lineType} className="flex flex-col gap-5">
              <h3 className="flex flex-wrap items-baseline gap-x-3 font-display text-[26px] leading-tight text-ink">
                On the {getLineLabel(lineType)}
                <span className="font-sans text-[15px] text-ink-muted">{ANGLE_AREAS[lineType]}</span>
              </h3>
              <ul className="flex flex-col gap-7">
                {planets.map(planet => {
                  const it = getInterp(planet, lineType);
                  const risks = getRisks(planet, lineType);
                  const tone = toneOf({ planet, lineType });
                  const healthRisky = risks.health.level === 'high' || risks.health.level === 'moderate';
                  const financeRisky = risks.finance.level === 'high' || risks.finance.level === 'moderate';
                  return (
                    <li key={`${planet}-${lineType}`} className="flex flex-col gap-2">
                      <button
                        type="button"
                        onClick={() => onOpenLine({ planet, lineType })}
                        className="group -mx-2 flex items-center gap-3 self-start rounded-[12px] px-2 py-1 text-left transition-colors duration-200 hover:bg-mist"
                      >
                        <Glyphs planets={[planet]} size={22} className={toneClass(tone, false, !live)} />
                        <span className="text-[18px] font-semibold text-ink">{lineTitle({ planet, lineType }, live)}</span>
                        <Icon name="chevronRight" size={18} className="text-ink-muted transition-colors group-hover:text-violet-ink" />
                      </button>
                      <p className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[14px]">
                        <StateLabel kind={tone === 'flow' ? 'flow' : tone === 'test' ? 'test' : 'rest'}>{TONE_WORDS[tone]}</StateLabel>
                        {healthRisky && <span className="font-semibold text-rose-ink">Health {risks.health.level === 'high' ? 'risk' : 'caution'}</span>}
                        {financeRisky && <span className="font-semibold text-rose-ink">Money {risks.finance.level === 'high' ? 'risk' : 'caution'}</span>}
                      </p>
                      <p className="text-[15px] font-semibold text-violet-ink">{plainText(it.keywords)}</p>
                      <LeadText text={it.interpretation} />
                    </li>
                  );
                })}
              </ul>
            </section>
          );
        })}
      </div>
    </Sheet>
  );
}

/* ─── The screen ─────────────────────────────────────────────────────────── */

export function AstroCartography({ mode = 'natal', subscribed = false, onUpgrade }: {
  mode?: 'natal' | 'live';
  /** A paying member: the natal map adds the readings by area of life, of places and of crossings. */
  subscribed?: boolean;
  onUpgrade?: () => void;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<MapLibreMap | null>(null);
  const libRef = useRef<MapLibre | null>(null);
  // The map once its style has loaded; effects that draw on it wait for this.
  const [readyMap, setReadyMap] = useState<MapLibreMap | null>(null);
  const [mapFailed, setMapFailed] = useState(false);
  // The first frame with its tiles is drawn: the skeleton steps aside.
  const [mapDrawn, setMapDrawn] = useState(false);
  const [birth] = useState(readBirthData);
  const [now, setNow] = useState(() => new Date());
  const [selected, setSelected] = useState<{ planet: string; lineType: LineType } | null>(null);
  const [enabledPlanets, setEnabledPlanets] = useState<ReadonlySet<string>>(() => new Set(PLANET_LIST));
  const [enabledTypes, setEnabledTypes] = useState<ReadonlySet<LineType>>(() => new Set(LINE_TYPES));
  const [riskFilter, setRiskFilter] = useState<'all' | 'safe' | 'caution'>('all');
  const [showFilters, setShowFilters] = useState(false);
  const [showGuide, setShowGuide] = useState(false);
  const [guideTab, setGuideTab] = useState<'all' | 'caution'>('all');
  const [personalInterps, setPersonalInterps] = useState<PersonalInterps | null>(null);
  const [pairTexts, setPairTexts] = useState<Readonly<Record<string, PairReading>>>({});
  // A place another page asked the map to open on (Your day's place widget): the
  // map opens there and, for a paying member, reads it at once.
  const [focus] = useState(() => (mode === 'natal' ? takeMapFocus() : null));
  const [place, setPlace] = useState<Spot | null>(() => (focus && subscribed ? focus : null));
  const [crossingId, setCrossingId] = useState<string | null>(null);
  const [themeFilter, setThemeFilter] = useState<ThemeId | null>(null);
  const [showCrossings, setShowCrossings] = useState(true);
  const [allParans, setAllParans] = useState(false);
  const [allAspectLines, setAllAspectLines] = useState(false);
  // Phones read in a sheet; closing it keeps the line, place or crossing on the map.
  const [sheetOpen, setSheetOpen] = useState(() => focus !== null && subscribed);
  const wide = useWide();
  const filtersId = useId();
  const live = mode === 'live';
  const sky: SkyKind = live ? 'night' : 'day';
  // The paid readings belong to a chart: a paying member's natal map.
  // TODO(redesign): unlocked by the mock (App passes isSubscribed, which the mock sets).
  const pro = mode === 'natal' && subscribed;
  // The map's click handler is set up once; it reads this to know whether to read a place.
  const proRef = useRef(pro);
  useEffect(() => { proRef.current = pro; }, [pro]);
  // The pointer's name tip lives in its own component (see MapTip).
  const showTip = useRef<(tip: { x: number; y: number; text: string } | null) => void>(() => {});
  const registerTip = useCallback((show: (tip: { x: number; y: number; text: string } | null) => void) => { showTip.current = show; }, []);
  const mapWidth = useCallback(() => containerRef.current?.clientWidth ?? 0, []);

  // Live mode maps the sky of this minute, re-drawn as the Earth turns.
  useEffect(() => {
    if (mode !== 'live') return;
    const timer = setInterval(() => setNow(new Date()), 60_000);
    return () => clearInterval(timer);
  }, [mode]);

  // The lines, computed locally — same math the mobile app ships.
  const data = useMemo<AstroCartographyData | null>(() => {
    try {
      if (mode === 'live') return calculateAstrocartography(now, 0, 0);
      return birth ? calculateAstrocartography(birthDateUTC(birth), birth.latitude, birth.longitude) : null;
    } catch (error) {
      console.error('[AstroMap] calculation failed:', error);
      return null;
    }
  }, [mode, now, birth]);

  // Personalized interpretations from the server (non-blocking; static fallback).
  // Live mode uses the shared line meanings — the lines belong to the sky, not a chart.
  useEffect(() => {
    if (mode === 'live') return;
    const token = getAuthToken();
    if (!token) return;
    const controller = new AbortController();
    fetch('/api/astrology/astrocartography-interpretations', { headers: { Authorization: `Bearer ${token}` }, signal: controller.signal })
      .then(response => (response.ok ? response.json() : null))
      .then((body: unknown) => {
        if (!isInterpretationsReply(body)) return;
        setPersonalInterps(body.interpretations);
        setPairTexts(parsePairs(body.crossings));
      })
      .catch(() => { /* static fallback */ });
    return () => controller.abort();
  }, [mode]);

  const interps = mode === 'live' ? null : personalInterps;

  const getInterp = useCallback((planet: string, lineType: string): Interp => {
    return interps?.[lineType]?.[planet] ?? getFullInterpretation(planet, lineType);
  }, [interps]);

  const getRisks = useCallback((planet: string, lineType: string): LineRisk => {
    const pi = interps?.[lineType]?.[planet];
    if (pi?.healthRisk && pi?.financeRisk) return { health: pi.healthRisk, finance: pi.financeRisk };
    return getLineRisks(planet, lineType);
  }, [interps]);

  const isRisky = useCallback((planet: string, lineType: string) => {
    const r = getRisks(planet, lineType);
    return r.health.level === 'high' || r.health.level === 'moderate'
      || r.finance.level === 'high' || r.finance.level === 'moderate';
  }, [getRisks]);

  // A line's tone: testing where it carries a health or money caution (the "Testing" filter), supportive for the benefics.
  const toneOf = useCallback((line: LineRef): Tone => (
    isRisky(line.planet, line.lineType) ? 'test' : SUPPORTIVE_PLANETS.has(line.planet) ? 'flow' : 'rest'
  ), [isRisky]);
  const colorOf = useCallback((line: AstroLine): string => LINE_COLOR[sky][toneOf(line)], [sky, toneOf]);

  // Paid: each line by area of life, from the member's chart.
  const themesByLine = useMemo(() => {
    const byLine = new Map<string, PersonalTheme[]>();
    if (!pro || !interps) return byLine;
    for (const lineType of LINE_TYPES) {
      for (const planet of PLANET_LIST) byLine.set(`${planet} ${lineType}`, parseThemes(interps[lineType]?.[planet]?.themes));
    }
    return byLine;
  }, [pro, interps]);
  const themesOf = useCallback((line: LineRef): readonly PersonalTheme[] => themesByLine.get(`${line.planet} ${line.lineType}`) ?? [], [themesByLine]);
  const themesReady = useMemo(() => [...themesByLine.values()].some(list => list.length > 0), [themesByLine]);
  const pairThemes = useCallback((pair: string): readonly PersonalTheme[] => pairTexts[pair]?.themes ?? [], [pairTexts]);

  const filteredLines = useMemo(() => {
    if (!data) return [];
    return data.lines.filter((l: AstroLine) => {
      if (riskFilter === 'safe' && isRisky(l.planet, l.lineType)) return false;
      if (riskFilter === 'caution' && !isRisky(l.planet, l.lineType)) return false;
      if (themeFilter && themesReady && !themesOf(l).some(theme => theme.id === themeFilter)) return false;
      return enabledPlanets.has(l.planet) && enabledTypes.has(l.lineType);
    });
  }, [data, enabledPlanets, enabledTypes, riskFilter, isRisky, themeFilter, themesReady, themesOf]);

  // Paid: where two lines cross, the dots for the lines on show, and the one selected.
  const crossings = useMemo(() => (pro && data ? findCrossings(data.sky) : []), [pro, data]);
  // The crossings of the lines on show: their dots, and their latitudes around the world.
  const crossingsOnShow = useMemo(() => {
    const shown = new Set(filteredLines.map(line => `${line.planet} ${line.lineType}`));
    return crossings.filter(c => shown.has(`${c.a.planet} ${c.a.lineType}`) && shown.has(`${c.b.planet} ${c.b.lineType}`));
  }, [crossings, filteredLines]);
  const visibleCrossings = showCrossings ? crossingsOnShow : NO_CROSSINGS;
  // A paran is drawn gold when its pair is mainly good for you, rose when mainly a caution.
  const pairColor = useCallback((crossing: Crossing): string => {
    const main = pairTexts[crossing.pair]?.themes[0];
    return main ? (main.kind === 'good' ? GOLD : ROSE) : MUTED_LINE;
  }, [pairTexts]);
  const selectedCrossing = useMemo(() => crossings.find(crossing => crossing.id === crossingId) ?? null, [crossings, crossingId]);

  // Paid: the birth chart's houses, to read a place's relocated chart against.
  const natalChart = useMemo(
    () => (pro && birth ? castChart(birthDateUTC(birth), birth.latitude, birth.longitude) : null),
    [pro, birth],
  );
  const natalHouses = useMemo(() => (natalChart ? chartAt(natalChart) : null), [natalChart]);

  // Paid: the reading of the place last clicked.
  const placeReading = useMemo<PlaceReadingView | null>(() => {
    if (!pro || !place || !data) return null;
    const { lines, reaching, crossings: near, parans, aspects } = placeInfluences(data.sky, crossings, place.latitude, place.longitude);
    const hereChart = birth ? castChart(birthDateUTC(birth), place.latitude, place.longitude) : null;
    const here = hereChart ? chartAt(hereChart) : null;
    const carry = here && hereChart && natalChart
      ? carryEverywhere({
        houses: here.houses,
        cuspSigns: hereChart.houses.map(house => house.sign),
        aspects: natalChart.aspects,
        turnedUp: reaching.map(({ planet, lineType, km }) => ({ planet, lineType, km })),
        order: PLANET_LIST,
        pairText: pair => pairTexts[pair]?.text,
      })
      : [];
    const tense = here && natalChart
      ? tensePatterns(natalChart.aspects, here.houses, PLANET_LIST, reaching.map(({ planet, lineType, km }) => ({ planet, lineType, km })))
      : [];
    const fromBirthplace = birth ? distanceKm(birth.latitude, birth.longitude, place.latitude, place.longitude) : Infinity;
    return {
      ...place,
      verdict: describeZones(lines),
      lines: reaching.map(line => ({ ...line, themes: themesOf(line) })),
      themes: placeThemes({ lines: reaching, crossings: near, parans, aspects }, themesOf, pairThemes),
      aspects: aspects.slice(0, 5).map(aspect => ({ ...aspect, themes: axisThemes(themesOf, aspect.planet, aspect.angle, aspect.kind).slice(0, 2) })),
      overlaps: overlaps(reaching, PLANET_LIST),
      relocated: here && natalHouses ? { here, natal: natalHouses, moves: houseMoves(natalHouses, here, PLANET_LIST) } : null,
      carry,
      tense,
      fromBirthplace,
      crossings: near,
      parans,
    };
  }, [pro, place, data, crossings, themesOf, pairThemes, birth, natalChart, natalHouses, pairTexts]);

  // Paid: crossings' latitudes drawn around the whole world. Every one with "All parans"; otherwise
  // those of what is picked (the line's crossings, the place's latitude, the area of life), since
  // all of them at once cover the map.
  const visibleParans = useMemo<readonly Crossing[]>(() => {
    if (allParans) return crossingsOnShow;
    if (selected) {
      return crossings.filter(c => [c.a, c.b].some(end => end.planet === selected.planet && end.lineType === selected.lineType));
    }
    if (placeReading) return placeReading.parans.map(({ crossing }) => crossing);
    if (themeFilter && themesReady) return crossingsOnShow.filter(c => pairThemes(c.pair).some(theme => theme.id === themeFilter));
    return NO_CROSSINGS;
  }, [allParans, crossingsOnShow, selected, crossings, placeReading, themeFilter, themesReady, pairThemes]);

  // Paid: the shading on the map: the selected line's zone, or where the chosen area of life is strong for you.
  const overlay = useMemo<{ values: Float32Array; color: string; ramp: Ramp; legend: string } | null>(() => {
    if (!pro || !data) return null;
    if (selected) {
      const values = zoneRaster(
        data.sky,
        (planet, lineType) => (planet === selected.planet && lineType === selected.lineType ? 1 : 0),
        ZONE_IMAGE_SIZE,
        ZONE_IMAGE_SIZE,
      );
      return {
        values,
        color: LINE_COLOR.day[toneOf(selected)],
        ramp: LINE_ZONE_RAMP,
        legend: `Shaded: the zone of your ${selected.planet} ${selected.lineType} line. Darkest within ${formatKm(ZONE_KM.line)} (on the line), then to ${formatKm(ZONE_KM.zone)} (in its zone), faintest to ${formatKm(ZONE_KM.edge)} (its edge). Its energy is still there between the lines, fading with distance.`,
      };
    }
    if (themeFilter && themesReady) {
      const scoreOf = (themes: readonly PersonalTheme[]) => (themes.find(theme => theme.id === themeFilter)?.score ?? 0) / 100;
      const values = zoneRaster(
        data.sky,
        (planet, lineType) => scoreOf(themesOf({ planet, lineType })),
        ZONE_IMAGE_SIZE,
        ZONE_IMAGE_SIZE,
        crossings.map(c => ({ latitude: c.latitude, longitude: c.longitude, weight: scoreOf(pairThemes(c.pair)) })).filter(disc => disc.weight > 0),
        crossings.map(c => ({ latitude: c.latitude, weight: scoreOf(pairThemes(c.pair)) })).filter(band => band.weight > 0),
        (planet, angle, kind) => scoreOf(axisThemes(themesOf, planet, angle, kind)),
      );
      const good = THEMES.find(theme => theme.id === themeFilter)?.kind !== 'caution';
      return {
        values,
        color: good ? GOLD : ROSE,
        ramp: THEME_RAMP,
        legend: `Shaded: where ${themeLabel(themeFilter).toLowerCase()} is ${good ? 'favoured' : 'a risk'} for you: darkest where strong, then moderate, faintest where mild. It adds up every line's zone, the crossings, the crossings' latitudes around the world and your planets' aspects to each place's own angles. Click any place for its full reading.`,
      };
    }
    return null;
  }, [pro, data, selected, themeFilter, themesReady, themesOf, crossings, pairThemes, toneOf]);

  // Paid: the member's lines for the area of life picked in the filters, strongest first.
  const themeLines = useMemo<ThemeLine[]>(() => {
    if (!themeFilter) return [];
    const list: ThemeLine[] = [];
    for (const lineType of LINE_TYPES) {
      for (const planet of PLANET_LIST) {
        const theme = themesOf({ planet, lineType }).find(candidate => candidate.id === themeFilter);
        if (theme) list.push({ planet, lineType, theme });
      }
    }
    return list.sort((a, b) => b.theme.score - a.theme.score);
  }, [themeFilter, themesOf]);

  const lineCollection = useMemo(() => toLineCollection(filteredLines, colorOf), [filteredLines, colorOf]);
  const lineLabels = useMemo(() => toLineLabels(filteredLines, colorOf), [filteredLines, colorOf]);
  const birthPoint = useMemo<[number, number] | null>(
    () => (mode === 'natal' && birth ? [birth.longitude, birth.latitude] : null),
    [mode, birth],
  );
  const showMap = mode === 'live' ? data !== null : birth !== null;

  // Brings a line picked outside the map (the guide, a list) into view if it is not on screen.
  const lineLabelsRef = useRef(lineLabels);
  lineLabelsRef.current = lineLabels;
  const bringIntoView = useCallback((line: LineRef) => {
    const map = mapRef.current;
    const label = lineLabelsRef.current.find(candidate => candidate.key === `${line.planet}-${line.lineType}`);
    if (!map || !label) return;
    if (map.getBounds().contains(label.lngLat)) return;
    map.easeTo({ center: label.lngLat, zoom: Math.max(MIN_ZOOM, Math.min(map.getZoom(), 3)), duration: reducedMotion() ? 0 : 900 });
  }, []);

  // One reading at a time: a line, a crossing or a place.
  const openLine = useCallback((line: LineRef, reveal = false) => {
    setSelected({ planet: line.planet, lineType: line.lineType });
    setPlace(null);
    setCrossingId(null);
    setSheetOpen(true);
    if (reveal) bringIntoView(line);
  }, [bringIntoView]);
  const openCrossing = useCallback((crossing: Crossing) => {
    setCrossingId(crossing.id);
    setSelected(null);
    setPlace(null);
    setSheetOpen(true);
  }, []);

  // The map: created once its container is on screen, removed with it. Its
  // code and the base style download at the same time.
  useEffect(() => {
    const container = containerRef.current;
    if (!showMap || !container) return;
    const controller = new AbortController();
    let map: MapLibreMap | undefined;
    const center: [number, number] = focus ? [focus.longitude, focus.latitude] : mode === 'natal' && birth ? [birth.longitude, birth.latitude] : [0, 20];
    const skyKind: SkyKind = mode === 'live' ? 'night' : 'day';

    Promise.all([import('../utils/maplibre'), loadBaseStyle(controller.signal, skyKind)])
      .then(([lib, style]) => {
        if (controller.signal.aborted) return;
        const created = new lib.Map({
          container,
          style,
          center,
          zoom: focus ? 4 : mode === 'natal' ? 2 : 1,
          minZoom: MIN_ZOOM,
          maxZoom: MAX_ZOOM,
          // A flat, north-up map: the lines' directions mean something.
          dragRotate: false,
          pitchWithRotate: false,
          touchPitch: false,
          // The map's sources are credited under it, in the page's own type.
          attributionControl: false,
        });
        map = created;
        mapRef.current = created;
        libRef.current = lib;
        created.touchZoomRotate.disableRotation();
        created.keyboard.disableRotation();
        created.on('style.load', () => {
          addLineLayers(created, skyKind);
          setReadyMap(created);
        });
        created.once('load', () => setMapDrawn(true));
        // A crossing dot sits on two lines: a click on it reads the crossing, not a line.
        const onCrossing = (point: PointLike) =>
          created.getLayer(CROSSINGS_LAYER) !== undefined && created.queryRenderedFeatures(point, { layers: [CROSSINGS_LAYER] }).length > 0;
        // Free: a click on a line reads the line. Paid: every click pins a place (below),
        // on a line too, since a line's 16 px hit area covers much of the map when zoomed out.
        created.on('click', LINES_HIT_LAYER, event => {
          if (proRef.current || onCrossing(event.point)) return;
          const line = lineOfFeature(event.features?.[0]?.properties);
          if (!line) return;
          setSelected(line);
          setPlace(null);
          setCrossingId(null);
          setSheetOpen(true);
        });
        created.on('click', CROSSINGS_LAYER, event => {
          const id: unknown = event.features?.[0]?.properties?.id;
          if (typeof id !== 'string') return;
          setCrossingId(id);
          setSelected(null);
          setPlace(null);
          setSheetOpen(true);
        });
        // Paid: a click anywhere but on a crossing dot pins that place and reads it; the
        // lines under it come first in the reading, and each opens its own reading.
        created.on('click', event => {
          if (!proRef.current || onCrossing(event.point)) return;
          const { lat, lng } = event.lngLat.wrap();
          setPlace({ latitude: lat, longitude: lng, name: placeNameAt(created, event.point) });
          setSelected(null);
          setCrossingId(null);
          setSheetOpen(true);
        });
        for (const layer of [LINES_HIT_LAYER, CROSSINGS_LAYER]) {
          created.on('mouseenter', layer, () => { created.getCanvas().style.cursor = 'pointer'; });
          created.on('mouseleave', layer, () => { created.getCanvas().style.cursor = ''; });
        }
        // Paid: a crossing's latitude, and an aspect line, name themselves under the pointer.
        for (const layer of [PARANS_HOVER_LAYER, ASPECTS_HOVER_LAYER]) {
          created.on('mousemove', layer, event => {
            const label: unknown = event.features?.[0]?.properties?.label;
            if (typeof label === 'string') showTip.current({ x: event.point.x, y: event.point.y, text: label });
          });
          created.on('mouseleave', layer, () => { showTip.current(null); });
        }
        created.on('movestart', () => { showTip.current(null); });
      })
      .catch((error: unknown) => {
        // No WebGL 2 (the Map constructor throws), or the map code failed to download.
        console.error('[AstroMap] the map could not start:', error);
        if (!controller.signal.aborted) setMapFailed(true);
      });

    return () => {
      controller.abort();
      map?.remove();
      mapRef.current = null;
      libRef.current = null;
    };
  }, [showMap, mode, birth, focus]);

  // Lines: one setData per change; the GPU redraws them without a flicker.
  useEffect(() => {
    if (!isCurrentMap(readyMap, mapRef)) return;
    void readyMap.getSource<GeoJSONSource>(LINES_SOURCE)?.setData(lineCollection);
  }, [readyMap, lineCollection]);

  // The selected line stands out: wider and fully drawn, the others recede.
  useEffect(() => {
    if (!isCurrentMap(readyMap, mapRef)) return;
    const match: ExpressionSpecification | null = selected ? ['all', ['==', ['get', 'planet'], selected.planet], ['==', ['get', 'lineType'], selected.lineType]] : null;
    const pick = (on: number, off: number, rest: number): ExpressionSpecification | number => (match ? ['case', match, on, off] : rest);
    readyMap.setPaintProperty('acg-lines-solid', 'line-width', ['interpolate', ['linear'], ['zoom'], 1, pick(3.6, 1.6, 2), 6, pick(5.2, 2.4, 3.2)] as ExpressionSpecification);
    readyMap.setPaintProperty('acg-lines-dashed', 'line-width', ['interpolate', ['linear'], ['zoom'], 1, pick(3, 1.3, 1.7), 6, pick(4.4, 2, 2.6)] as ExpressionSpecification);
    readyMap.setPaintProperty('acg-lines-solid', 'line-opacity', pick(1, 0.28, 0.9));
    readyMap.setPaintProperty('acg-lines-dashed', 'line-opacity', pick(1, 0.28, 0.9));
  }, [readyMap, selected]);

  // Labels ("♀ DSC") are small HTML markers, the planet drawn with the app's own glyph.
  useEffect(() => {
    const lib = libRef.current;
    if (!isCurrentMap(readyMap, mapRef) || !lib) return;
    const markers = lineLabels.map(label => {
      const cut = label.key.lastIndexOf('-');
      const planet = label.key.slice(0, cut);
      const lineType = label.key.slice(cut + 1) as LineType;
      const dim = selected !== null && (selected.planet !== planet || selected.lineType !== lineType);
      return new lib.Marker({ element: labelElement(planet, lineType, toneOf({ planet, lineType }), sky, dim), subpixelPositioning: true }).setLngLat(label.lngLat).addTo(readyMap);
    });
    return () => { for (const marker of markers) marker.remove(); };
  }, [readyMap, lineLabels, selected, toneOf, sky]);

  useEffect(() => {
    const lib = libRef.current;
    if (!isCurrentMap(readyMap, mapRef) || !lib || !birthPoint) return;
    const marker = new lib.Marker({ element: birthElement(), subpixelPositioning: true }).setLngLat(birthPoint).addTo(readyMap);
    return () => { marker.remove(); };
  }, [readyMap, birthPoint]);

  // Paid: the crossing dots of the lines on show.
  useEffect(() => {
    if (!isCurrentMap(readyMap, mapRef)) return;
    void readyMap.getSource<GeoJSONSource>(CROSSINGS_SOURCE)?.setData(crossingPoints(visibleCrossings));
  }, [readyMap, visibleCrossings]);

  // Paid: aspect lines, for the selected line's planet, or for every planet on show with "Aspect lines".
  const visibleAspectLines = useMemo<readonly AspectLine[]>(() => {
    if (!pro || !data) return [];
    if (allAspectLines) return aspectLines(data.sky, enabledPlanets);
    if (selected) return aspectLines(data.sky, new Set([selected.planet]));
    return [];
  }, [pro, data, allAspectLines, enabledPlanets, selected]);
  useEffect(() => {
    if (!isCurrentMap(readyMap, mapRef)) return;
    void readyMap.getSource<GeoJSONSource>(ASPECTS_SOURCE)?.setData(aspectLineShapes(visibleAspectLines));
  }, [readyMap, visibleAspectLines]);

  // Paid: each crossing's latitude, drawn around the whole world.
  useEffect(() => {
    if (!isCurrentMap(readyMap, mapRef)) return;
    void readyMap.getSource<GeoJSONSource>(PARANS_SOURCE)?.setData(paranLines(visibleParans, pairColor));
  }, [readyMap, visibleParans, pairColor]);

  // Paid: the shading of a zone or of an area of life.
  useEffect(() => {
    if (!isCurrentMap(readyMap, mapRef) || !readyMap.getLayer(ZONES_LAYER)) return;
    const source = readyMap.getSource<ImageSource>(ZONES_SOURCE);
    if (!overlay || !source) {
      readyMap.setLayoutProperty(ZONES_LAYER, 'visibility', 'none');
      return;
    }
    source.updateImage({ url: zoneImage(overlay.values, ZONE_IMAGE_SIZE, overlay.color, overlay.ramp), coordinates: WORLD_CORNERS });
    readyMap.setLayoutProperty(ZONES_LAYER, 'visibility', 'visible');
  }, [readyMap, overlay]);

  // The selected crossing stands out, and its latitude is drawn around the world.
  useEffect(() => {
    if (!isCurrentMap(readyMap, mapRef)) return;
    void readyMap.getSource<GeoJSONSource>(PARAN_SOURCE)?.setData(selectedCrossing ? paranShapes(selectedCrossing.latitude) : EMPTY_PARAN);
    if (readyMap.getLayer(SELECTED_CROSSING_LAYER)) readyMap.setFilter(SELECTED_CROSSING_LAYER, ['==', ['get', 'id'], selectedCrossing?.id ?? '']);
  }, [readyMap, selectedCrossing]);

  // The pin on the place being read.
  useEffect(() => {
    const lib = libRef.current;
    if (!isCurrentMap(readyMap, mapRef) || !lib || !place) return;
    const marker = new lib.Marker({ element: placeElement(), anchor: 'bottom', subpixelPositioning: true }).setLngLat([place.longitude, place.latitude]).addTo(readyMap);
    return () => { marker.remove(); };
  }, [readyMap, place]);

  const togglePlanet = (planet: string) => setEnabledPlanets(prev => toggled(prev, planet));
  const toggleType = (lineType: LineType) => setEnabledTypes(prev => toggled(prev, lineType));
  const closeGuide = useCallback(() => setShowGuide(false), []);
  const closeSheet = useCallback(() => setSheetOpen(false), []);
  const openFromGuide = useCallback((line: LineRef) => {
    setShowGuide(false);
    openLine(line, true);
  }, [openLine]);

  // The side panel scrolls back to the top and gives a quiet cue when its reading changes.
  const panelScroll = useRef<HTMLDivElement>(null);
  const panelBody = useRef<HTMLDivElement>(null);
  const panelKey = selected ? `line:${selected.planet}:${selected.lineType}` : selectedCrossing ? `crossing:${selectedCrossing.id}` : placeReading ? `place:${placeReading.latitude}:${placeReading.longitude}` : themeFilter && themesReady && pro ? `theme:${themeFilter}` : 'overview';
  const firstPanel = useRef(true);
  useEffect(() => {
    if (firstPanel.current) {
      firstPanel.current = false;
      return;
    }
    panelScroll.current?.scrollTo({ top: 0 });
    if (panelBody.current) refresh(panelBody.current);
  }, [panelKey]);

  // ── Live mode: the sky could not be worked out (the calculation threw) ──
  if (mode === 'live' && !data) {
    return (
      <Page wide>
        <PageHeader title="Live sky map" />
        <Panel className="flex max-w-[640px] flex-col items-start gap-4">
          <h2 className="font-display text-[28px] leading-tight text-ink">The sky could not be worked out just now</h2>
          <p className="text-[17px] leading-relaxed text-ink-2">Reload the page to try again.</p>
          <Button icon="refresh" onClick={() => window.location.reload()}>Reload</Button>
        </Panel>
      </Page>
    );
  }

  // ── No birth data yet (natal mode only — the live sky needs no chart) ──
  if (mode === 'natal' && !birth) {
    return (
      <Page wide>
        <PageHeader title="Your astro map" />
        <Panel className="grid items-center gap-8 md:grid-cols-[auto_minmax(0,1fr)] md:gap-12">
          <svg viewBox="0 0 160 160" className="h-auto w-[120px] md:w-[160px]" aria-hidden="true">
            <circle cx="80" cy="80" r="66" fill="#ebe7f7" stroke="#d6cdf1" strokeWidth="1.5" />
            <ellipse cx="80" cy="80" rx="30" ry="66" fill="none" stroke="#d6cdf1" strokeWidth="1.2" />
            <path d="M14 80h132" stroke="#d6cdf1" strokeWidth="1.2" />
            <path d="M58 16v128" stroke={LINE_COLOR.day.flow} strokeWidth="3" strokeLinecap="round" />
            <path d="M104 18c-14 30-14 94 0 124" fill="none" stroke={LINE_COLOR.day.test} strokeWidth="3" strokeLinecap="round" strokeDasharray="6 5" />
            <path d="M30 40c30 14 64 52 98 92" fill="none" stroke={LINE_COLOR.day.rest} strokeWidth="3" strokeLinecap="round" />
          </svg>
          <div className="flex flex-col items-start gap-4">
            <h2 className="font-display text-[28px] leading-tight text-ink md:text-[34px]">Your map starts with your birth chart</h2>
            <p className="max-w-[56ch] text-[17px] leading-relaxed text-ink-2">
              Your astrocartography map shows where on Earth each planet's energy is strongest for you: career lines, love lines,
              home lines. Enter your birth data in Your chart first, then come back here.
            </p>
            <Button iconEnd="arrowUpRight" onClick={openChartScreen}>Go to your chart</Button>
          </div>
        </Panel>
      </Page>
    );
  }

  const sel = selected ? getInterp(selected.planet, selected.lineType) : null;
  const selRisks = selected ? getRisks(selected.planet, selected.lineType) : null;
  const night = live;
  const shownCount = filteredLines.length;
  const totalCount = data?.lines.length ?? 0;
  const themeView = pro && themeFilter !== null && themesReady;

  // The reading on show: a line, a crossing or a place. The panel (wide) or the sheet (phones) frames it.
  type View = { title: string; meta?: string; planets: string[]; tone: Tone; closeLabel: string; onClose: () => void; body: (onNight: boolean) => ReactNode };
  const reading: View | null = selected && sel && selRisks
    ? {
      title: lineTitle(selected, live),
      planets: [selected.planet],
      tone: toneOf(selected),
      closeLabel: 'Close this line',
      onClose: () => setSelected(null),
      body: onNight => (
        <LineReading
          interp={sel}
          risks={selRisks}
          tone={toneOf(selected)}
          live={live}
          mundane={live ? getMundaneInterpretation(selected.planet, selected.lineType) : undefined}
          themes={themesOf(selected)}
          themesReady={themesReady}
          pro={pro}
          night={onNight}
        />
      ),
    }
    : selectedCrossing
      ? {
        title: crossingTitle(selectedCrossing),
        meta: crossingMeta(selectedCrossing),
        planets: [selectedCrossing.a.planet, selectedCrossing.b.planet],
        tone: 'rest',
        closeLabel: 'Close this crossing',
        onClose: () => setCrossingId(null),
        body: () => <CrossingPanel crossing={selectedCrossing} pair={pairTexts[selectedCrossing.pair]} />,
      }
      : placeReading
        ? {
          title: placeTitle(placeReading),
          meta: placeReading.name ? `${formatLatitude(placeReading.latitude)} ${Math.abs(placeReading.longitude).toFixed(1)}°${placeReading.longitude >= 0 ? 'E' : 'W'}` : undefined,
          planets: [],
          tone: 'rest',
          closeLabel: 'Close this place',
          onClose: () => setPlace(null),
          body: () => (
            <PlacePanel
              reading={placeReading}
              pairs={pairTexts}
              toneOf={toneOf}
              themesReady={themesReady}
              onSelectLine={line => openLine(line)}
              onSelectCrossing={openCrossing}
            />
          ),
        }
        : null;

  // How to use the map, said once: the short version first, the full one a tap away.
  const instructionLead = pro
    ? 'Click anywhere on the map to read that place for you.'
    : live
      ? 'Click any line to read what it brings to the world, and to you if you live under it.'
      : 'Click any line on the map to read what living there would mean for you.';
  const instructionRest = pro
    ? 'Click anywhere to pin a place and read it for you: the lines that reach it, how strongly, its crossings, your planets\' aspects to its angles, and what you carry everywhere. Click a line in that reading for the line itself, its zone and its aspect lines (dotted), or a dot where two lines cross. Picking a line, a place or an area of life also draws its crossings\' latitudes (parans) around the whole world.'
    : '';

  // The live map: where each planet culminates this minute (its Midheaven line's longitude).
  const overhead = live && data
    ? data.lines.filter(line => line.lineType === 'MC' && line.points[0] !== undefined).map(line => ({ planet: line.planet, longitude: line.points[0]?.longitude ?? 0 }))
    : [];

  // The legend sits with the map it explains: text with marks.
  const legend = (
    <ul className={cn('flex flex-wrap gap-x-5 gap-y-1.5 text-[14px]', night ? 'text-night-ink-2' : 'text-ink-2')}>
      <li className="inline-flex items-center gap-2"><LineSample color={LINE_COLOR[sky].flow} />Supportive</li>
      <li className="inline-flex items-center gap-2"><LineSample color={LINE_COLOR[sky].test} />Testing</li>
      <li className="inline-flex items-center gap-2"><LineSample color={LINE_COLOR[sky].rest} />{live ? 'Neutral' : 'Your other lines'}</li>
      <li className="inline-flex items-center gap-2"><LineSample color={night ? '#d3cbec' : '#6a6490'} dashed />IC and Descendant</li>
      {!live && (
        <li className="inline-flex items-center gap-2">
          <span aria-hidden="true" className="grid size-[15px] place-items-center rounded-full border-[2.5px] border-violet bg-vellum"><span className="block size-[5px] rounded-full bg-violet" /></span>
          Where you were born
        </li>
      )}
      {pro && showCrossings && (
        <li className="inline-flex items-center gap-2">
          <span aria-hidden="true" className="block size-[10px] rounded-full border-[1.5px] border-vellum bg-ink" />
          Where two lines cross
        </li>
      )}
    </ul>
  );

  const overview = (
    <div className="flex flex-col gap-8">
      <div className="flex flex-col gap-2">
        <h2 className={cn('font-display text-[27px] leading-tight', night ? 'text-night-ink' : 'text-ink')}>{live ? 'The sky right now' : 'Reading your map'}</h2>
        <p className={cn('text-[16px] leading-relaxed', night ? 'text-night-ink-2' : 'text-ink-2')}>{instructionLead}</p>
        {instructionRest && (
          <ReadMore tone={night ? 'night' : 'light'} label="How the map works">
            <p className={cn('text-[16px] leading-relaxed', night ? 'text-night-ink-2' : 'text-ink-2')}>{instructionRest}</p>
          </ReadMore>
        )}
      </div>
      {overhead.length > 0 && (
        <div className="flex flex-col gap-2">
          <h3 className="text-[17px] font-semibold text-night-ink">Overhead right now</h3>
          <ul className="-mx-2 grid grid-cols-2 gap-x-1">
            {overhead.map(({ planet, longitude }) => (
              <li key={planet}>
                <button
                  type="button"
                  onClick={() => openLine({ planet, lineType: 'MC' }, true)}
                  className="flex min-h-11 w-full items-center gap-2.5 rounded-[12px] px-2 text-left transition-colors duration-200 hover:bg-night-2"
                >
                  <Glyphs planets={[planet]} size={18} className={toneClass(toneOf({ planet, lineType: 'MC' }), true, false)} />
                  <span className="min-w-0 flex-1 truncate text-[15px] font-semibold text-night-ink">{planet}</span>
                  <span className="text-[14px] tabular-nums text-night-muted">{Math.abs(longitude).toFixed(0)}°{longitude >= 0 ? 'E' : 'W'}</span>
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
      {pro && (
        <div className="flex flex-col gap-3">
          <h3 className="text-[17px] font-semibold text-ink">Look for an area of life</h3>
          <ThemePicker value={themeFilter} onChange={setThemeFilter} />
        </div>
      )}
      {mode === 'natal' && !subscribed && <ProTeaser onUpgrade={onUpgrade} />}
    </div>
  );

  const header = (
    <PageHeader
      title={live ? 'Live sky map' : 'Your astro map'}
      lead={live
        ? 'Where each planet is rising, setting and overhead right now.'
        : `Where each planet in your chart is strongest on Earth. Born ${formatLongDate(birth?.date ?? '')}${birth?.location ? ` in ${birth.location}` : ''}.`}
      // The live map's one value: the minute of the sky it shows.
      children={live ? (
        <StateLabel kind="live" className="text-[15px] tabular-nums">
          Sky at {now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
        </StateLabel>
      ) : undefined}
      aside={(
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="quiet" size="sm" icon="sliders" chevron aria-expanded={showFilters} aria-controls={filtersId} onClick={() => setShowFilters(value => !value)}>
            Filters
          </Button>
          <Button variant="quiet" size="sm" icon="info" onClick={() => setShowGuide(true)}>
            Line guide
          </Button>
        </div>
      )}
    />
  );

  const filters = (
    <Collapse open={showFilters} id={filtersId}>
      <div className="flex flex-col gap-7 rounded-[24px] border border-line bg-vellum p-5 md:p-7">
        <div className="flex flex-wrap items-start gap-x-12 gap-y-7">
          <div className="flex min-w-0 flex-col gap-2.5">
            <Label tone="muted">Angles</Label>
            <div className="grid grid-cols-2 gap-2 sm:flex sm:flex-wrap">
              {LINE_TYPES.map(lineType => (
                <Toggle key={lineType} on={enabledTypes.has(lineType)} onClick={() => toggleType(lineType)} title={getLineLabel(lineType)}>
                  <LineSample color="currentColor" dashed={lineType === 'IC' || lineType === 'DSC'} />
                  <span className="truncate">{lineType === 'IC' ? 'IC' : getLineLabel(lineType)}</span>
                </Toggle>
              ))}
            </div>
          </div>
          <div className="flex min-w-0 flex-col gap-2.5">
            <Label tone="muted">Show</Label>
            <Segmented
              label="Which lines to show"
              value={riskFilter}
              onChange={setRiskFilter}
              options={[
                { value: 'all', label: 'All lines' },
                { value: 'safe', label: <><Mark kind="flow" className="size-[9px]" />Easier</> },
                { value: 'caution', label: <><Mark kind="test" className="size-[9px]" />Testing</> },
              ]}
            />
          </div>
        </div>
        <div className="flex flex-col gap-2.5">
          <Label tone="muted">Planets</Label>
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
            {PLANET_LIST.map(planet => (
              <Toggle key={planet} on={enabledPlanets.has(planet)} onClick={() => togglePlanet(planet)}>
                <Glyphs planets={[planet]} size={18} />
                {planet}
              </Toggle>
            ))}
          </div>
        </div>
        {pro && (
          <div className="flex flex-col gap-3">
            <Label tone="muted">For you</Label>
            <div className="grid gap-x-10 gap-y-5 md:grid-cols-3">
              <Switch checked={showCrossings} onChange={setShowCrossings} label="Crossings" description="Dots where two of your lines cross" />
              <Switch checked={allParans} onChange={setAllParans} label="All parans" description="Every crossing's latitude around the world, whatever you have picked" />
              <Switch checked={allAspectLines} onChange={setAllAspectLines} label="Aspect lines" description="Where your planets make a sextile, square or trine to a place's own Ascendant or Midheaven" />
            </div>
          </div>
        )}
      </div>
    </Collapse>
  );

  const [overlayLead, overlayRest] = overlay ? splitLead(overlay.legend, 40) : ['', ''];

  const mapIsland = (
    <div
      className={cn('relative min-w-0 overflow-hidden rounded-[26px] border md:rounded-[32px]', night ? 'rd-night border-night-line bg-night' : 'border-line bg-mist')}
    >
      <div className="relative">
        <div
          ref={containerRef}
          role="region"
          aria-label={live ? 'Map of the planet lines right now' : 'Map of your planet lines'}
          className="h-[clamp(380px,62svh,560px)] w-full lg:h-[clamp(480px,calc(100vh-372px),760px)]"
        />
        {!mapDrawn && !mapFailed && (
          <div role="status" className={cn('absolute inset-0 animate-skeleton', night ? 'bg-night-2' : 'bg-haze')}>
            <span className="sr-only">Opening the map</span>
          </div>
        )}
        {mapFailed && (
          <div className={cn('absolute inset-0 flex flex-col items-center justify-center gap-4 px-6 text-center', night ? 'bg-night' : 'bg-mist')}>
            <p className={cn('max-w-[44ch] text-[16px] leading-relaxed', night ? 'text-night-ink-2' : 'text-ink-2')}>
              This browser could not draw the map: it needs WebGL 2, which may be switched off. The line guide still works.
            </p>
            <Button variant={night ? 'night' : 'primary'} icon="info" onClick={() => setShowGuide(true)}>Open the line guide</Button>
          </div>
        )}
        {readyMap && (
          <div className={cn('absolute left-3 top-3 z-[2] flex flex-col gap-0.5 rounded-[14px] border p-1', night ? 'border-night-line bg-night-2' : 'border-line bg-vellum')}>
            <IconButton icon="plus" label="Zoom in" tone={night ? 'night' : 'light'} onClick={() => mapRef.current?.zoomIn()} />
            <IconButton icon="minus" label="Zoom out" tone={night ? 'night' : 'light'} onClick={() => mapRef.current?.zoomOut()} />
            <IconButton icon="map" label="Show the whole world" tone={night ? 'night' : 'light'} onClick={() => mapRef.current?.easeTo({ center: [0, 25], zoom: MIN_ZOOM, duration: reducedMotion() ? 0 : 800 })}>
              <WorldIcon />
            </IconButton>
            {birthPoint && (
              <IconButton icon="pin" label="Back to where you were born" tone={night ? 'night' : 'light'} onClick={() => mapRef.current?.easeTo({ center: birthPoint, zoom: 3, duration: reducedMotion() ? 0 : 900 })} />
            )}
          </div>
        )}
        <MapTip register={registerTip} bounds={mapWidth} />
      </div>
      <div className={cn('flex flex-col gap-2.5 px-4 pb-3 pt-3.5 md:px-5', night ? 'text-night-muted' : 'text-ink-muted')}>
        {legend}
        {overlay && (
          <div className="flex items-start gap-2.5 text-[14px] leading-snug">
            <span aria-hidden="true" className="mt-[3px] inline-block size-3 shrink-0 rounded-[4px]" style={{ background: overlay.color, opacity: 0.55 }} />
            <div className="flex min-w-0 flex-col">
              <p className="text-ink-2">{overlayLead}</p>
              {overlayRest && (
                <ReadMore label="About the shading">
                  <p className="text-ink-2">{overlayRest}</p>
                </ReadMore>
              )}
            </div>
          </div>
        )}
        <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1 text-[13px]">
          {shownCount < totalCount && <p className="tabular-nums">{shownCount} of {totalCount} lines shown</p>}
          <p>
            Map{' '}
            <a href="https://openfreemap.org" target="_blank" rel="noreferrer" className={cn('underline-offset-2 hover:underline', night ? 'text-night-ink-2' : 'text-ink-2')}>OpenFreeMap</a>
            {' · '}
            <a href="https://www.openmaptiles.org/" target="_blank" rel="noreferrer" className={cn('underline-offset-2 hover:underline', night ? 'text-night-ink-2' : 'text-ink-2')}>© OpenMapTiles</a>
            {' · Data '}
            <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer" className={cn('underline-offset-2 hover:underline', night ? 'text-night-ink-2' : 'text-ink-2')}>© OpenStreetMap</a>
          </p>
        </div>
      </div>
    </div>
  );

  // The wide side panel: the reading on show, the lines for an area of life, or how to read the map.
  const panelContent = reading ? (
    <div className="flex flex-col gap-6">
      <ReadingHeader title={reading.title} meta={reading.meta} planets={reading.planets} tone={reading.tone} own={!live} night={night} onClose={reading.onClose} closeLabel={reading.closeLabel} />
      {reading.body(night)}
    </div>
  ) : themeView && themeFilter ? (
    <div className="flex flex-col gap-6">
      <ReadingHeader title={themeTitle(themeFilter)} meta={themeMeta(themeFilter)} onClose={() => setThemeFilter(null)} closeLabel="Clear this area of life" />
      <ThemeLines theme={themeFilter} lines={themeLines} toneOf={toneOf} onSelect={line => openLine(line, true)} />
    </div>
  ) : overview;

  const sidePanel = wide && (
    <aside className="relative min-h-[420px]" aria-label={reading ? reading.title : 'How to read the map'}>
      <div className={cn('absolute inset-0 overflow-hidden rounded-[32px]', night ? 'rd-night bg-night text-night-ink' : 'border border-line bg-vellum')}>
        {night && <StarField />}
        <div ref={panelScroll} className="rd-scroll relative h-full overflow-y-auto p-7">
          <div ref={panelBody}>{panelContent}</div>
        </div>
      </div>
    </aside>
  );

  return (
    <Page wide>
      <div className="flex flex-col gap-7 md:gap-8">
        {header}
        {filters}
        <div data-settle className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(340px,400px)]">
          {mapIsland}
          {sidePanel}
        </div>

        {!wide && (
          <div className="flex flex-col gap-8">
            {reading && !sheetOpen && (
              <div className="flex items-center gap-3 rounded-[20px] border border-line bg-vellum py-2 pl-4 pr-2">
                {reading.planets.length > 0 && <Glyphs planets={reading.planets} size={20} className={toneClass(reading.tone, false, !live)} />}
                <div className="flex min-w-0 flex-1 flex-col">
                  <p className="truncate text-[16px] font-semibold text-ink">{reading.title}</p>
                  {reading.meta && <p className="truncate text-[14px] text-ink-muted">{reading.meta}</p>}
                </div>
                <Button variant="text" onClick={() => setSheetOpen(true)} className="px-2">Read</Button>
                <IconButton icon="close" label={reading.closeLabel} onClick={reading.onClose} />
              </div>
            )}
            {themeView && themeFilter && (
              <section className="flex flex-col gap-4 rounded-[24px] border border-line bg-vellum p-5">
                <div className="flex items-start gap-3">
                  <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <h2 className="font-display text-[26px] leading-tight text-ink">{themeTitle(themeFilter)}</h2>
                    <p className="text-[14px] text-ink-muted">{themeMeta(themeFilter)}</p>
                  </div>
                  <IconButton icon="close" label="Clear this area of life" onClick={() => setThemeFilter(null)} className="-mr-2 -mt-1" />
                </div>
                <ThemeLines theme={themeFilter} lines={themeLines} toneOf={toneOf} onSelect={line => openLine(line, true)} />
              </section>
            )}
            <div className={cn('rounded-[26px] p-5', night ? 'rd-night relative overflow-hidden bg-night text-night-ink' : 'border border-line bg-vellum')}>
              {night && <StarField count={12} seed={5} />}
              <div className="relative">{overview}</div>
            </div>
          </div>
        )}
      </div>

      {!wide && (
        <Sheet
          open={sheetOpen && reading !== null}
          onClose={closeSheet}
          title={reading ? (
            <span className="flex items-start gap-3">
              {reading.planets.length > 0 && <Glyphs planets={reading.planets} size={26} className={cn('mt-1', toneClass(reading.tone, false, !live))} />}
              <span>{reading.title}</span>
            </span>
          ) : ''}
          description={reading?.meta}
          size="lg"
        >
          {reading?.body(false)}
        </Sheet>
      )}

      <LineGuide
        open={showGuide}
        onClose={closeGuide}
        tab={guideTab}
        onTab={setGuideTab}
        live={live}
        pro={pro}
        personal={interps !== null}
        getInterp={getInterp}
        getRisks={getRisks}
        isRisky={isRisky}
        toneOf={toneOf}
        onOpenLine={openFromGuide}
      />
    </Page>
  );
}
