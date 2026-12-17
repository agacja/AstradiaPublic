import type { MockRoute } from '../fetch';
import { MOCK_BIRTH } from './auth';
import { calculateNatalChart, type NatalChart, type PlanetPosition } from '../../utils/astrology';
import { getFullInterpretation, getLineRisks } from '../../utils/astrocartography';
import { birthInstant } from '../../utils/birthData';
import { THEMES, type ThemeId } from '../../utils/astromap-zones';
import { ORACLE } from '../fixtures/oracle';

// Mock answers for the astrology endpoints. Shapes follow src/utils and src/hooks.
//
// TODO(redesign): the astro map reply below is worked out in the browser from
// the mock member's birth data (MOCK_BIRTH) with the app's own client-side
// astronomy. The weights and the wording are the mock's own, written for the
// redesign; the real texts live on the server. Delete this file's routes when
// porting.
//
// The mock month of the personal calendar is WITHHELD FROM THE PUBLIC SOURCE:
// it followed the server's scoring too closely. The made-up month of the
// social group answers that route instead (see ./social).

const PLANETS = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune', 'Pluto'] as const;
type Planet = (typeof PLANETS)[number];
type LineType = 'MC' | 'IC' | 'ASC' | 'DSC';
const LINE_TYPES: readonly LineType[] = ['MC', 'IC', 'ASC', 'DSC'];

const CHART_KEY: Record<Planet, keyof Pick<NatalChart, 'sun' | 'moon' | 'mercury' | 'venus' | 'mars' | 'jupiter' | 'saturn' | 'uranus' | 'neptune' | 'pluto'>> = {
  Sun: 'sun', Moon: 'moon', Mercury: 'mercury', Venus: 'venus', Mars: 'mars',
  Jupiter: 'jupiter', Saturn: 'saturn', Uranus: 'uranus', Neptune: 'neptune', Pluto: 'pluto',
};

const ordinal = (n: number): string => {
  const teen = n % 100 >= 11 && n % 100 <= 13;
  return `${n}${teen ? 'th' : (['th', 'st', 'nd', 'rd'][n % 10] ?? 'th')}`;
};
const named = (planet: string): string => (planet === 'Sun' || planet === 'Moon' ? `the ${planet}` : planet);
const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

/** The mock member's birth chart, cast once (the ephemeris is ready by the first request). */
let natalCache: NatalChart | null = null;
function natal(): NatalChart {
  natalCache ??= calculateNatalChart(
    birthInstant({ date: MOCK_BIRTH.birthDate, time: MOCK_BIRTH.birthTime, timezoneOffset: MOCK_BIRTH.birthTimezoneOffset }),
    MOCK_BIRTH.birthLatitude,
    MOCK_BIRTH.birthLongitude,
  );
  return natalCache;
}

/* ─── Astro map: each line by area of life, and what two planets mean together ─── */

const STANDS_FOR: Record<Planet, string> = {
  Sun: 'confidence, vitality and being seen',
  Moon: 'feelings, home and belonging',
  Mercury: 'ideas, talk, trade and short trips',
  Venus: 'love, pleasure, beauty and easy money',
  Mars: 'drive, courage, heat and conflict',
  Jupiter: 'luck, growth, teachers and generosity',
  Saturn: 'effort, duty, limits and slow reward',
  Uranus: 'freedom, shocks and sudden change',
  Neptune: 'dreams, art, fog and confusion',
  Pluto: 'power, intensity and deep change',
};

/** How much each planet speaks to each area of life (the mock's own weights). */
const WEIGHTS: Record<Planet, Partial<Record<ThemeId, number>>> = {
  Sun: { career: 3, adventure: 1.6, networking: 1.5, travel: 1, home: 1, drama: 1, health: 0.6 },
  Moon: { home: 3, love: 1.6, friendship: 1.6, travel: 1, losing_ties: 1.2, drama: 1, health: 1 },
  Mercury: { networking: 3, travel: 2.6, career: 1.6, friendship: 1.2, money_loss: 0.6, accidents: 0.5 },
  Venus: { love: 3, friendship: 2.2, networking: 1.6, home: 1.6, travel: 1, money_loss: 0.8, drama: 0.6 },
  Mars: { adventure: 2.6, career: 1.6, accidents: 3, drama: 2.2, health: 1.6, trauma: 1.2 },
  Jupiter: { travel: 3, career: 2.6, networking: 2.2, adventure: 2.2, friendship: 1.6, home: 1.2, money_loss: 0.8, health: 0.6 },
  Saturn: { career: 1.6, home: 0.8, losing_ties: 2.6, health: 2.2, money_loss: 1.6, trauma: 1.6 },
  Uranus: { adventure: 2.6, networking: 1.6, accidents: 2.6, losing_ties: 2.2, drama: 1.6 },
  Neptune: { travel: 1.6, love: 1.2, money_loss: 2.6, health: 1.6, trauma: 1.2, losing_ties: 1.2 },
  Pluto: { career: 1.3, trauma: 3, drama: 2.6, money_loss: 1.6, losing_ties: 1.6 },
};
const KIND_GOOD = new Set(['Sun', 'Moon', 'Mercury', 'Venus', 'Jupiter']);

const ANGLES: Record<LineType, { meaning: string; boost: Partial<Record<ThemeId, number>> }> = {
  MC: { meaning: 'the Midheaven, the angle of career and reputation', boost: { career: 1.8, networking: 1.3 } },
  IC: { meaning: 'the IC, the angle of home and roots', boost: { home: 1.8, losing_ties: 1.3, trauma: 1.2 } },
  ASC: { meaning: 'the Ascendant, the angle of self and body', boost: { adventure: 1.5, health: 1.5, accidents: 1.4 } },
  DSC: { meaning: 'the Descendant, the angle of partners', boost: { love: 1.8, drama: 1.8, friendship: 1.3, losing_ties: 1.2 } },
};

const HOUSES: Record<number, { area: string; good: ThemeId[]; caution: ThemeId[] }> = {
  1: { area: 'self and body', good: ['adventure'], caution: ['accidents', 'health'] },
  2: { area: 'money and possessions', good: ['career'], caution: ['money_loss'] },
  3: { area: 'talk, short trips and neighbours', good: ['networking', 'travel'], caution: ['accidents'] },
  4: { area: 'home and family', good: ['home'], caution: ['losing_ties'] },
  5: { area: 'romance, fun and creativity', good: ['love', 'adventure'], caution: ['drama'] },
  6: { area: 'daily work and health', good: ['career'], caution: ['health'] },
  7: { area: 'partners and contracts', good: ['love', 'networking'], caution: ['drama', 'losing_ties'] },
  8: { area: 'shared money, debts and crises', good: [], caution: ['money_loss', 'trauma'] },
  9: { area: 'long journeys, study and beliefs', good: ['travel', 'adventure'], caution: [] },
  10: { area: 'career and reputation', good: ['career', 'networking'], caution: [] },
  11: { area: 'friends, groups and hopes', good: ['friendship', 'networking'], caution: ['losing_ties'] },
  12: { area: 'solitude, retreat and hidden matters', good: [], caution: ['health', 'trauma'] },
};

const ASPECT_VERB: Record<string, string> = { Conjunction: 'is conjunct', Sextile: 'is sextile', Square: 'squares', Trine: 'trines', Opposition: 'opposes' };
const kindOf = (id: ThemeId) => THEMES.find((theme) => theme.id === id)?.kind ?? 'good';
const levelOf = (score: number) => (score >= 60 ? 'strong' : score >= 45 ? 'moderate' : score >= 30 ? 'mild' : null);

/** One line's areas of life for the mock member, strongest first, each with the chart's reasons. */
function lineThemes(chart: NatalChart, planet: Planet, lineType: LineType) {
  const position: PlanetPosition = chart[CHART_KEY[planet]];
  const house = HOUSES[position.house];
  const kind = KIND_GOOD.has(planet);
  const themes: { id: ThemeId; kind: 'good' | 'caution'; score: number; level: string; why: string[] }[] = [];
  for (const { id } of THEMES) {
    const good = kindOf(id) === 'good';
    const reasons: { weight: number; text: string }[] = [];
    let sum = WEIGHTS[planet][id] ?? 0;
    if (sum >= 2) reasons.push({ weight: sum * 0.3, text: `${capital(named(planet))} stands for ${STANDS_FOR[planet]}` });
    if (house) {
      const add = good ? (house.good.includes(id) ? (kind ? 1 : 0.3) : 0) : house.caution.includes(id) && !kind ? 1 : 0;
      if (add > 0) {
        sum += add;
        reasons.push({ weight: add, text: `Your ${planet} sits in your ${ordinal(position.house)} house (${house.area})` });
      }
    }
    for (const aspect of chart.aspects) {
      const other = aspect.planet1 === planet ? aspect.planet2 : aspect.planet2 === planet ? aspect.planet1 : null;
      if (!other || !(other in WEIGHTS) || aspect.orb > 6) continue;
      const lends = aspect.type === 'Conjunction' || ((aspect.type === 'Trine' || aspect.type === 'Sextile') ? good : !good);
      const add = lends ? (0.05 + 0.55 * (1 - aspect.orb / 8)) * (WEIGHTS[other as Planet][id] ?? 0) : 0;
      if (add <= 0) continue;
      sum += add;
      if (add >= 0.4) reasons.push({ weight: add, text: `Your ${planet} ${ASPECT_VERB[aspect.type] ?? 'aspects'} your ${other} in your birth chart, ${aspect.orb.toFixed(1)}° from exact` });
    }
    if (sum <= 0) continue;
    const boost = ANGLES[lineType].boost[id] ?? 1;
    if (boost >= 1.3) reasons.push({ weight: (boost - 1) * 3, text: `On this line ${named(planet)} is on ${ANGLES[lineType].meaning}` });
    const score = Math.round(100 * (1 - Math.exp(-(boost * sum) / 5.6)));
    const level = levelOf(score);
    if (!level) continue;
    themes.push({ id, kind: kindOf(id), score, level, why: reasons.sort((a, b) => b.weight - a.weight).slice(0, 3).map((reason) => reason.text) });
  }
  return themes.sort((a, b) => b.score - a.score);
}

/** What two planets mean where their lines cross (the mock's own words). */
const PAIR_TEXT: Record<string, string> = {
  'Sun-Moon': 'Will and feeling line up. A place to feel whole, where what you want and what you need point the same way.',
  'Sun-Mercury': 'Your mind is on show. Good for writing, speaking, selling an idea and being heard.',
  'Sun-Venus': 'Charm in the spotlight. People warm to you easily, and art, style and romance come forward.',
  'Sun-Mars': 'Drive and nerve. A place to start things and to compete; tempers run hotter too.',
  'Sun-Jupiter': 'Confidence that grows. Recognition, generous people and room to expand.',
  'Sun-Saturn': 'Standing that is earned. Responsibility comes early and rewards come slowly.',
  'Sun-Uranus': 'The unexpected self. Freedom, reinvention and sudden turns, exciting and unsettling in turn.',
  'Sun-Neptune': 'A softer, dreamier you. Inspiring for art and spirit, foggy for plans and boundaries.',
  'Sun-Pluto': 'Power and pressure. Ambition runs deep, and so do struggles over control.',
  'Moon-Mercury': 'Thinking with your feelings. Easy talk with family and neighbours, and a busy, restless mind.',
  'Moon-Venus': 'Comfort and affection. A soft place to land, good for love, home and simple pleasures.',
  'Moon-Mars': 'Quick feelings. Passion and protectiveness rise, and so do arguments at home.',
  'Moon-Jupiter': 'Feeling at home in the world. Warm welcomes, family luck and emotional generosity.',
  'Moon-Saturn': 'Feelings held in check. Duty to family and a lonelier mood; steady, but heavy at times.',
  'Moon-Uranus': 'Restless feelings. Sudden moves and changes of heart; freedom matters more than comfort.',
  'Moon-Neptune': 'Tender and porous. Intuition and dreams grow strong, and so does the risk of losing your footing.',
  'Moon-Pluto': 'Deep emotional currents. Bonds intensify and old family patterns come up to be cleared.',
  'Mercury-Venus': 'Graceful words. Good for diplomacy, design, teaching and pleasant company.',
  'Mercury-Mars': 'A sharp tongue. Quick decisions and debate; good for deadlines, hard on patience.',
  'Mercury-Jupiter': 'Big ideas. Study, publishing, travel and deals of every kind open up.',
  'Mercury-Saturn': 'Serious thinking. Careful work, contracts and study pay off, though worry can creep in.',
  'Mercury-Uranus': 'Flashes of insight. Inventive, fast and unconventional; plans change at short notice.',
  'Mercury-Neptune': 'Imagination over facts. Lovely for poetry and music, risky for contracts and directions.',
  'Mercury-Pluto': 'Probing words. Research, persuasion and secrets; conversations go deep and can turn intense.',
  'Venus-Mars': 'Attraction runs high. Romance and desire, creative fire, and the odd lovers\' quarrel.',
  'Venus-Jupiter': 'Both benefics in one place: affection, pleasure and easy money. One of the kindest meetings; go easy on excess.',
  'Venus-Saturn': 'Love that lasts, or love that waits. Commitment and loyalty, with some loneliness on the way.',
  'Venus-Uranus': 'Sudden attractions. Exciting, unusual romances and tastes; steadiness is not the point.',
  'Venus-Neptune': 'Romantic and artistic. Soulful love and beauty, with a risk of rose-tinted glasses.',
  'Venus-Pluto': 'Magnetic and intense. Passionate bonds, and money matters that change you.',
  'Mars-Jupiter': 'Bold action that pays. Sport, ventures and courage meet opportunity; avoid overreaching.',
  'Mars-Saturn': 'Push meets wall. Stamina and discipline grow here, along with frustration and strain; one of the toughest meetings.',
  'Mars-Uranus': 'Electric and sudden. Breakthroughs and daring moves, and accidents and flare-ups that come fast.',
  'Mars-Neptune': 'Energy that drifts. Inspired action for ideals and art, low stamina and confusion for the rest.',
  'Mars-Pluto': 'Raw force. Huge willpower and drive, and power struggles that can turn ruthless.',
  'Jupiter-Saturn': 'Growth with structure. Long-term building, careers and institutions; slow and solid.',
  'Jupiter-Uranus': 'Lucky breaks. Sudden openings, freedom and adventure; keep a little in reserve.',
  'Jupiter-Neptune': 'Faith and vision. Rich in art and spirit; with money, check what is real.',
  'Jupiter-Pluto': 'Ambition on a large scale. Influence, wealth and power can grow, with high stakes.',
  'Saturn-Uranus': 'Old against new. Pressure to reform your life, between safety and freedom.',
  'Saturn-Neptune': 'Dreams meet limits. Disciplined art or spiritual work, or disillusion when plans dissolve.',
  'Saturn-Pluto': 'Heavy pressure. Endurance, deep rebuilding and lessons about power and loss.',
  'Uranus-Neptune': 'Change and vision together. Collective ideals and unusual spiritual paths.',
  'Uranus-Pluto': 'Upheaval. Radical change and breakdowns that clear the way for something new.',
  'Neptune-Pluto': 'Slow, deep tides. Shifts in belief that you feel more than see.',
};

function pairNote(a: string, b: string, aspect: string | null): string {
  switch (aspect) {
    case 'Conjunction': return `At birth your ${a} and your ${b} are conjunct, so they already act as one in you. Here you meet them twice over.`;
    case 'Trine': return `At birth your ${a} trines your ${b}. They help each other, so this mix comes easily.`;
    case 'Sextile': return `At birth your ${a} is sextile your ${b}: a helpful link that rewards a little effort.`;
    case 'Square': return `At birth your ${a} squares your ${b}. The mix is strong and tense, and asks for care.`;
    case 'Opposition': return `At birth your ${a} opposes your ${b}. You feel pulled between the two; balance is the work.`;
    default: return `Your ${a} and your ${b} make no major aspect at birth, so this mix may feel new to you.`;
  }
}

function crossings(chart: NatalChart) {
  const out: Record<string, { text: string; aspect: string | null; note: string; themes: { id: ThemeId; kind: string; score: number; level: string }[] }> = {};
  PLANETS.forEach((a, i) => {
    for (const b of PLANETS.slice(i + 1)) {
      const key = `${a}-${b}`;
      const found = chart.aspects.filter((x) => (x.planet1 === a && x.planet2 === b) || (x.planet1 === b && x.planet2 === a)).sort((x, y) => x.orb - y.orb)[0];
      const aspect = found?.type ?? null;
      const [eased, harder] = aspect === 'Trine' || aspect === 'Sextile' ? [1.15, 0.85] : aspect === 'Square' || aspect === 'Opposition' ? [0.9, 1.2] : aspect === 'Conjunction' ? [1.1, 1.1] : [1, 1];
      const combined = THEMES.map(({ id }) => ({ id, weight: (WEIGHTS[a][id] ?? 0) + (WEIGHTS[b][id] ?? 0) }))
        .filter(({ weight }) => weight >= 2.4)
        .sort((x, y) => y.weight - x.weight)
        .slice(0, 3);
      const themes = combined.flatMap(({ id }, rank) => {
        const score = Math.min(100, Math.round([65, 55, 50][rank]! * (kindOf(id) === 'good' ? eased : harder)));
        const level = levelOf(score);
        return level ? [{ id, kind: kindOf(id), score, level }] : [];
      });
      out[key] = { text: PAIR_TEXT[key] ?? `${capital(STANDS_FOR[a])} meet ${STANDS_FOR[b]}.`, aspect, note: pairNote(a, b, aspect), themes };
    }
  });
  return out;
}

function cartographyReply() {
  const chart = natal();
  const interpretations: Record<string, Record<string, unknown>> = {};
  for (const lineType of LINE_TYPES) {
    interpretations[lineType] = {};
    for (const planet of PLANETS) {
      const base = getFullInterpretation(planet, lineType);
      const risks = getLineRisks(planet, lineType);
      const position = chart[CHART_KEY[planet]];
      const personal = ` For you: your ${planet} is in ${position.sign}, in your ${ordinal(position.house)} house (${HOUSES[position.house]?.area ?? 'your chart'}).`;
      interpretations[lineType][planet] = {
        ...base,
        interpretation: `${base.interpretation}${personal}`,
        healthRisk: risks.health,
        financeRisk: risks.finance,
        themes: lineThemes(chart, planet, lineType),
      };
    }
  }
  return {
    success: true,
    interpretations,
    crossings: crossings(chart),
    chartSummary: {
      sun: { sign: chart.sun.sign, house: chart.sun.house },
      moon: { sign: chart.moon.sign, house: chart.moon.house },
      ascendantSign: chart.houses[0]?.sign,
      midheavenSign: chart.houses[9]?.sign,
    },
  };
}

export const astrologyRoutes: MockRoute[] = [
  // TODO(redesign): mock. The member's astro map lines by area of life and the crossing texts (AstroCartography, Pro).
  { method: 'GET', path: '/astrology/astrocartography-interpretations', handler: () => cartographyReply() },
  // TODO(redesign): mock. The Oracle's three readings, a server snapshot whatever the birth (Oracle, Pro).
  { method: 'POST', path: '/astrology/oracle', handler: () => ORACLE },
];
