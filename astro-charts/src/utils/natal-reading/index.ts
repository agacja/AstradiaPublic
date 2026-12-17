// The member's own birth chart in plain words: each planet in its sign and its
// house, being born with it retrograde, and what it means together with the
// other planets. The website's chart wheel and the iPhone app read the same
// texts from here.

import { ASPECT_KIND, ASPECT_PAIRS, RETROGRADE_AT_BIRTH } from './aspects';
import { HOUSE_NAME, PLANET_IN_HOUSE } from './houses';
import { GENERATION_NOTE, PLANET_IN_SIGN, RISING_SIGN } from './signs';

export { ASPECT_KIND, ASPECT_PAIRS, GENERATION_NOTE, HOUSE_NAME, PLANET_IN_HOUSE, PLANET_IN_SIGN, RETROGRADE_AT_BIRTH, RISING_SIGN };

/** The ten bodies of a birth chart, in the order pairs are keyed by. */
export const NATAL_BODIES = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'] as const;

/** A conjunction fuses two planets, a trine or sextile lets them flow, a square or opposition tests them. */
export type AspectNature = 'fused' | 'flowing' | 'testing';

const NATURE: Record<string, AspectNature> = {
  Conjunction: 'fused',
  Sextile: 'flowing',
  Trine: 'flowing',
  Square: 'testing',
  Opposition: 'testing',
};

/** How an astrologer joins two planets in a sentence: "Mercury trine Jupiter", "Sun opposite Moon". */
const LINK: Record<string, string> = {
  Conjunction: 'conjunct',
  Sextile: 'sextile',
  Trine: 'trine',
  Square: 'square',
  Opposition: 'opposite',
};

export function aspectNature(type: string): AspectNature | null {
  return NATURE[type] ?? null;
}

/** "Mercury trine Jupiter". */
export function aspectName(planet: string, other: string, type: string): string {
  return `${planet} ${LINK[type] ?? type.toLowerCase()} ${other}`;
}

/** 1 → "1st", 2 → "2nd", 12 → "12th". */
export function ordinal(n: number): string {
  const teen = n % 100 >= 11 && n % 100 <= 13;
  const suffix = teen ? 'th' : n % 10 === 1 ? 'st' : n % 10 === 2 ? 'nd' : n % 10 === 3 ? 'rd' : 'th';
  return `${n}${suffix}`;
}

/** "In your 11th house · Friends": the heading over a planet's house reading. */
export function houseHeading(house: number): string {
  const name = HOUSE_NAME[house];
  return name ? `In your ${ordinal(house)} house · ${name}` : `In your ${ordinal(house)} house`;
}

function pairKey(a: string, b: string): string | null {
  const i = NATAL_BODIES.indexOf(a as (typeof NATAL_BODIES)[number]);
  const j = NATAL_BODIES.indexOf(b as (typeof NATAL_BODIES)[number]);
  if (i < 0 || j < 0 || i === j) return null;
  return i < j ? `${a}-${b}` : `${b}-${a}`;
}

export interface NatalAspectReading {
  /** The other planet of the pair. */
  other: string;
  type: string;
  /** "Trine Jupiter": how this planet meets the other one. */
  head: string;
  nature: AspectNature;
  /** What the two planets mean together. */
  meaning: string;
  /** How this kind of aspect works. */
  kind: string;
  orb: number;
}

/** What `planet` and `other` mean together, joined by an aspect of `type`. */
export function natalAspectReading(planet: string, other: string, type: string, orb = 0): NatalAspectReading | null {
  const nature = aspectNature(type);
  const key = pairKey(planet, other);
  const meaning = nature && key ? ASPECT_PAIRS[key]?.[nature] : undefined;
  if (!nature || !meaning) return null;
  const link = LINK[type] ?? type.toLowerCase();
  return {
    other,
    type,
    head: `${link.charAt(0).toUpperCase()}${link.slice(1)} ${other}`,
    nature,
    meaning,
    kind: ASPECT_KIND[type] ?? '',
    orb,
  };
}

export interface NatalPlacementReading {
  planet: string;
  sign: string;
  house: number;
  /** The planet in its sign; the slow planets add that a generation shares it. */
  inSign: string;
  /** The planet in its house. */
  inHouse: string;
  /** Being born with the planet retrograde, when it was. */
  retrograde: string | null;
  /** Its aspects to the other planets, tightest first. */
  aspects: NatalAspectReading[];
}

export interface NatalPlacementInput {
  planet: string;
  sign: string;
  house: number;
  retrograde: boolean;
  /** The planet's aspects at birth, each naming the other planet. */
  aspects: Array<{ other: string; type: string; orb: number }>;
}

/** The full reading of one planet in the member's chart, or null for a body with no texts. */
export function natalPlacementReading(input: NatalPlacementInput): NatalPlacementReading | null {
  const sign = PLANET_IN_SIGN[input.planet]?.[input.sign];
  const house = PLANET_IN_HOUSE[input.planet]?.[input.house];
  if (!sign || !house) return null;
  const note = GENERATION_NOTE[input.planet];
  return {
    planet: input.planet,
    sign: input.sign,
    house: input.house,
    inSign: note ? `${sign} ${note}` : sign,
    inHouse: house,
    retrograde: input.retrograde ? RETROGRADE_AT_BIRTH[input.planet] ?? null : null,
    aspects: [...input.aspects]
      .sort((a, b) => a.orb - b.orb)
      .map((a) => natalAspectReading(input.planet, a.other, a.type, a.orb))
      .filter((a): a is NatalAspectReading => a !== null),
  };
}

export interface ThreeSigns {
  sun: string;
  moon: string;
  rising: string;
}

/** "Scorpio Sun, Virgo Moon, Sagittarius rising": how people name themselves. */
export function threeSignsTitle(signs: ThreeSigns): string {
  return `${signs.sun} Sun, ${signs.moon} Moon, ${signs.rising} rising`;
}

/** What each of the three says about the member, in a sentence or two. */
export function threeSignsReading(signs: ThreeSigns): Array<{ head: string; body: string }> {
  const opening = (text: string | undefined) => text?.match(/^.*?[.?](?=\s|$)/)?.[0] ?? text;
  return [
    { head: `${signs.sun} Sun`, body: opening(PLANET_IN_SIGN.Sun?.[signs.sun]) },
    { head: `${signs.moon} Moon`, body: opening(PLANET_IN_SIGN.Moon?.[signs.moon]) },
    { head: `${signs.rising} rising`, body: RISING_SIGN[signs.rising] },
  ].filter((part): part is { head: string; body: string } => Boolean(part.body));
}
