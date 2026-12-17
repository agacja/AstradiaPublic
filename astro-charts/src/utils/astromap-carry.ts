// What a member carries everywhere: the birth chart's patterns for partners,
// love and feelings, read in the houses they fall into at one place. Lines and
// zones say what a place adds; this says what was there before the move, and
// which of those planets a line in reach turns up. Relationships are read, as
// tradition reads them, from the 7th house (its sign, its ruler and the planets
// in it), from Venus and Mars, and feelings from the Moon, each with the close
// aspects it was born with. Pure, so it runs (and is tested) in Node.
import type { LineType } from './astromap-geo';
import { ZONE_KM, formatKm, houseArea } from './astromap-zones';

export interface NatalAspect {
  planet1: string;
  planet2: string;
  type: string;
  /** Degrees from exact. */
  orb: number;
}

export interface CarryInput {
  /** Each planet's house at this place (the birth chart cast for it). */
  houses: Readonly<Record<string, number>>;
  /** The sign on each house cusp at this place, 1st to 12th. */
  cuspSigns: readonly string[];
  /** The birth chart's aspects. */
  aspects: readonly NatalAspect[];
  /** Lines whose zone reaches this place, nearest first. */
  turnedUp: readonly { planet: string; lineType: LineType; km: number }[];
  /** The planets in chart order, for the keys of two planets together. */
  order: readonly string[];
  /** What two planets mean together, from the member's reading, keyed "Venus-Jupiter". */
  pairText: (pair: string) => string | undefined;
}

export interface CarrySection {
  title: string;
  lines: string[];
}

/** Each sign's ruler; Scorpio, Aquarius and Pisces also have their modern one. */
export const RULERS: Readonly<Record<string, readonly string[]>> = {
  Aries: ['Mars'],
  Taurus: ['Venus'],
  Gemini: ['Mercury'],
  Cancer: ['Moon'],
  Leo: ['Sun'],
  Virgo: ['Mercury'],
  Libra: ['Venus'],
  Scorpio: ['Mars', 'Pluto'],
  Sagittarius: ['Jupiter'],
  Capricorn: ['Saturn'],
  Aquarius: ['Saturn', 'Uranus'],
  Pisces: ['Jupiter', 'Neptune'],
};

const LIGHTS = new Set(['Sun', 'Moon']);
/** The planets whose contacts weigh on a chart: a conjunction with one is tense too. */
const HEAVY = new Set(['Mars', 'Saturn', 'Uranus', 'Neptune', 'Pluto']);
const VERBS: Readonly<Record<string, string>> = {
  Conjunction: 'is conjunct',
  Square: 'squares',
  Opposition: 'opposes',
  Trine: 'trines',
  Sextile: 'is sextile to',
};
const MEANINGS: Readonly<Record<string, string>> = {
  Conjunction: 'the two act as one',
  Square: 'powerful but tense, it asks for conscious handling',
  Opposition: 'you feel pulled between the two, and balance is the work',
  Trine: 'the two support each other, so the mix comes easily',
  Sextile: 'a helpful link that rewards a little effort',
};

const your = (planet: string): string => `your ${planet}`;
const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);
const ordinal = (n: number): string => {
  const teen = n % 100 >= 11 && n % 100 <= 13;
  return `${n}${teen ? 'th' : (['th', 'st', 'nd', 'rd'][n % 10] ?? 'th')}`;
};

export interface CloseAspect extends NatalAspect {
  other: string;
  tense: boolean;
}

/**
 * The aspects that mark a planet: tense ones (squares, oppositions, and a
 * conjunction with Mars, Saturn, Uranus, Neptune or Pluto) within 6°, or 8°
 * with the Sun or Moon, which tradition gives wider orbs; easy ones within
 * 4°. Tense first, the closest first.
 */
export function closeAspects(planet: string, aspects: readonly NatalAspect[]): CloseAspect[] {
  return aspects
    .filter(aspect => aspect.planet1 === planet || aspect.planet2 === planet)
    .map(aspect => {
      const other = aspect.planet1 === planet ? aspect.planet2 : aspect.planet1;
      const tense = aspect.type === 'Square' || aspect.type === 'Opposition'
        || (aspect.type === 'Conjunction' && (HEAVY.has(planet) || HEAVY.has(other)));
      return { ...aspect, other, tense };
    })
    .filter(aspect => (aspect.tense ? aspect.orb <= (LIGHTS.has(planet) || LIGHTS.has(aspect.other) ? 8 : 6) : aspect.orb <= 4))
    .sort((a, b) => Number(b.tense) - Number(a.tense) || a.orb - b.orb);
}

function aspectLine(planet: string, aspect: CloseAspect, input: CarryInput): string {
  const [first, second] = input.order.indexOf(planet) < input.order.indexOf(aspect.other) ? [planet, aspect.other] : [aspect.other, planet];
  const text = input.pairText(`${first}-${second}`);
  const verb = VERBS[aspect.type] ?? 'aspects';
  const meaning = MEANINGS[aspect.type];
  return `${capital(your(planet))} ${verb} ${your(aspect.other)} (${aspect.orb.toFixed(1)}° from exact)${meaning ? `: ${meaning}.` : '.'}${text ? ` ${text}` : ''}`;
}

/** A planet's house here, whether a line turns it up, and its close aspects. */
function planetLines(planet: string, input: CarryInput, limit: number): string[] {
  const house = input.houses[planet];
  const line = input.turnedUp.find(near => near.planet === planet);
  const where = house ? `${capital(your(planet))} is in your ${ordinal(house)} house here (${houseArea(house)}).` : `${capital(your(planet))}:`;
  // At the edge of its zone (past 350 miles) a line only turns its planet up faintly.
  const loud = line
    ? line.km <= ZONE_KM.zone
      ? ` A line in reach turns it up here: your ${planet} ${line.lineType} line, ${formatKm(line.km)} away.`
      : ` Its ${line.lineType} line, ${formatKm(line.km)} away, turns it up only faintly here.`
    : '';
  return [`${where}${loud}`, ...closeAspects(planet, input.aspects).slice(0, limit).map(aspect => aspectLine(planet, aspect, input))];
}

/** The birth chart's patterns for partners, love and feelings, as they stand at this place. */
export function carryEverywhere(input: CarryInput): CarrySection[] {
  const sections: CarrySection[] = [];
  const told = new Set<string>();

  const seventh = input.cuspSigns[6];
  if (seventh) {
    const rulers = RULERS[seventh] ?? [];
    const lines = [`Your 7th house, partners, is in ${seventh} here${rulers.length > 0 ? `, ruled by ${rulers.map(your).join(' and ')}` : ''}.`];
    for (const ruler of rulers) {
      told.add(ruler);
      lines.push(...planetLines(ruler, input, 2));
    }
    for (const planet of input.order.filter(p => input.houses[p] === 7 && !told.has(p))) {
      told.add(planet);
      lines.push(...planetLines(planet, input, 2));
    }
    sections.push({ title: 'Partners (your 7th house)', lines });
  }

  const love = ['Venus', 'Mars'].filter(planet => !told.has(planet));
  if (love.length > 0) {
    for (const planet of love) told.add(planet);
    sections.push({ title: 'Love and desire (Venus and Mars)', lines: love.flatMap(planet => planetLines(planet, input, 2)) });
  }

  if (!told.has('Moon')) sections.push({ title: 'Feelings (your Moon)', lines: planetLines('Moon', input, 3) });
  return sections;
}

export interface TensePattern {
  /** The planets bound together, in chart order. */
  planets: string[];
  /** The tense aspects that bind them, the closest first. */
  aspects: NatalAspect[];
  /** Whether it falls in the 7th house here (partners) or the 5th (romance). */
  partners: boolean;
  romance: boolean;
  text: string;
}

const listed = (items: readonly string[]): string =>
  items.length <= 1 ? (items[0] ?? '') : `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;

/**
 * The birth chart's tense patterns: planets bound together by squares,
 * oppositions or heavy conjunctions (as in closeAspects), and the houses they
 * fall into at this place. The same pattern goes everywhere; the houses say
 * which part of life it works through here, and a line in reach that turns
 * one of its planets up makes it louder here (on the Descendant, in
 * relationships above all); where none does, it is quieter.
 */
export function tensePatterns(
  aspects: readonly NatalAspect[],
  houses: Readonly<Record<string, number>>,
  order: readonly string[],
  turnedUp: CarryInput['turnedUp'] = [],
): TensePattern[] {
  const tense = aspects.filter(aspect => closeAspects(aspect.planet1, [aspect]).some(close => close.tense));
  // Planets joined by a tense aspect belong to one pattern.
  const group = new Map<string, string>();
  const root = (planet: string): string => {
    const parent = group.get(planet) ?? planet;
    if (parent === planet) return planet;
    const top = root(parent);
    group.set(planet, top);
    return top;
  };
  for (const { planet1, planet2 } of tense) group.set(root(planet1), root(planet2));
  const members = new Map<string, string[]>();
  for (const planet of order) {
    if (!tense.some(aspect => aspect.planet1 === planet || aspect.planet2 === planet)) continue;
    const top = root(planet);
    members.set(top, [...(members.get(top) ?? []), planet]);
  }

  const patterns: TensePattern[] = [];
  for (const planets of members.values()) {
    if (planets.length < 2) continue;
    const bonds = tense.filter(aspect => planets.includes(aspect.planet1)).sort((a, b) => a.orb - b.orb);
    const byHouse = new Map<number, string[]>();
    for (const planet of planets) {
      const house = houses[planet];
      if (house) byHouse.set(house, [...(byHouse.get(house) ?? []), planet]);
    }
    const where = [...byHouse.entries()]
      .sort(([a], [b]) => a - b)
      .map(([house, inside]) => `your ${ordinal(house)} house (${houseArea(house)}) for ${listed(inside.map(your))}`);
    const partners = byHouse.has(7);
    const romance = byHouse.has(5);
    const lives = [partners ? 'your relationships' : '', romance ? 'romance' : ''].filter(Boolean);
    const ties = bonds.map(aspect => `${aspect.planet1} ${VERBS[aspect.type] ?? 'aspects'} ${aspect.planet2} (${aspect.orb.toFixed(1)}°)`);
    // Lines in reach that turn one of the pattern's planets up (past 350 miles only faintly).
    const loud = turnedUp.filter(line => planets.includes(line.planet) && line.km <= ZONE_KM.zone);
    const faint = turnedUp.filter(line => planets.includes(line.planet) && line.km > ZONE_KM.zone);
    const lineNames = (lines: CarryInput['turnedUp']) => listed(lines.map(line => `${line.planet} ${line.lineType} line (${formatKm(line.km)})`));
    const partnerAngle = loud.some(line => line.lineType === 'DSC') ? ', on the Descendant, the partner angle, so it reaches your relationships most of all' : '';
    const volume = loud.length > 0
      ? ` Here your ${lineNames(loud)} turns it up${partnerAngle}: this pattern is louder here than elsewhere.`
      : faint.length > 0
        ? ` Your ${lineNames(faint)} turns it up only faintly here.`
        : ' No line in reach turns any of it up here, so it stays quieter here.';
    const text = `${capital(listed(planets.map(your)))} are tied together by tense aspects at birth: ${listed(ties)}. Here the pattern falls in ${listed(where)}${lives.length > 0 ? `, so here it plays out in ${listed(lives)}` : ''}.${volume}`;
    patterns.push({ planets, aspects: bonds, partners, romance, text });
  }
  return patterns.sort((a, b) => b.planets.length - a.planets.length || (a.aspects[0]?.orb ?? 0) - (b.aspects[0]?.orb ?? 0)).slice(0, 3);
}
