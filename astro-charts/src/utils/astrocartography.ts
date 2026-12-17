// Astrocartography calculation utilities
// Calculates MC, IC, ASC, DSC lines for all planets based on natal chart
import { Body, MakeTime, SunPosition, GeoMoon, GeoVector, Ecliptic } from 'astronomy-engine';
import { getJulianDay } from './astrology';

const DEG = Math.PI / 180;
const RAD = 180 / Math.PI;
const OBLIQUITY = 23.4393 * DEG; // Obliquity of ecliptic (J2000)
const HORIZON_STEP = 1; // degrees along an ASC/DSC curve between two of its points (about 111 km)
const HORIZON_LATITUDE = 75; // ASC/DSC curves are drawn between these latitudes, north and south

export interface AstroLine {
  planet: string;
  planetSymbol: string;
  lineType: 'MC' | 'IC' | 'ASC' | 'DSC';
  color: string;
  points: { latitude: number; longitude: number }[];
}

/** Where a planet stood on the sky: right ascension, declination and zodiac (ecliptic) longitude, in degrees. */
export interface SkyPlanet {
  name: string;
  ra: number;
  dec: number;
  lon: number;
}

/** The sky the lines are drawn from: the planets and Greenwich sidereal time (degrees). */
export interface Sky {
  gmst: number;
  planets: SkyPlanet[];
}

export interface AstroCartographyData {
  lines: AstroLine[];
  birthLocation: { latitude: number; longitude: number };
  sky: Sky;
}

interface PlanetEquatorial {
  name: string;
  symbol: string;
  color: string;
  ra: number;       // Right Ascension in degrees
  dec: number;      // Declination in degrees
  eclLon: number;   // Ecliptic longitude
}

const PLANET_INFO = [
  { name: 'Sun', symbol: '☉', color: '#FFD700', body: Body.Sun },
  { name: 'Moon', symbol: '☽', color: '#C0C0C0', body: Body.Moon },
  { name: 'Mercury', symbol: '☿', color: '#8FBC8F', body: Body.Mercury },
  { name: 'Venus', symbol: '♀︎', color: '#FF69B4', body: Body.Venus },
  { name: 'Mars', symbol: '♂︎', color: '#FF4500', body: Body.Mars },
  { name: 'Jupiter', symbol: '♃', color: '#9370DB', body: Body.Jupiter },
  { name: 'Saturn', symbol: '♄', color: '#DAA520', body: Body.Saturn },
  { name: 'Uranus', symbol: '♅', color: '#00CED1', body: Body.Uranus },
  { name: 'Neptune', symbol: '♆', color: '#4169E1', body: Body.Neptune },
  { name: 'Pluto', symbol: '♇', color: '#8B4513', body: Body.Pluto },
];

function normalizeAngle(a: number): number {
  a = a % 360;
  if (a < 0) a += 360;
  return a;
}

function normalizeLon(a: number): number {
  // Normalize to -180 to 180
  a = a % 360;
  if (a > 180) a -= 360;
  if (a < -180) a += 360;
  return a;
}

// Add the next point of a curve. Where the curve crosses the antimeridian
// (longitude ±180), it first gets a point on each side of it, on the straight
// piece between its two neighbours, so a map can cut the curve there without
// leaving a gap.
function addCurvePoint(points: AstroLine['points'], latitude: number, longitude: number): void {
  const previous = points[points.length - 1];
  if (previous && Math.abs(longitude - previous.longitude) > 180) {
    const edge = previous.longitude < 0 ? -180 : 180;
    const before = Math.abs(edge - previous.longitude);
    const after = Math.abs(-edge - longitude);
    const share = before + after > 0 ? before / (before + after) : 0;
    const crossingLat = previous.latitude + (latitude - previous.latitude) * share;
    points.push({ latitude: crossingLat, longitude: edge }, { latitude: crossingLat, longitude: -edge });
  }
  points.push({ latitude, longitude });
}

// Get equatorial coordinates (RA, Dec) from ecliptic longitude
// For planets with non-zero ecliptic latitude, this is an approximation
function eclipticToEquatorial(eclLon: number, eclLat: number = 0): { ra: number; dec: number } {
  const lambda = eclLon * DEG;
  const beta = eclLat * DEG;

  const sinDec = Math.sin(beta) * Math.cos(OBLIQUITY) +
                 Math.cos(beta) * Math.sin(OBLIQUITY) * Math.sin(lambda);
  const dec = Math.asin(Math.max(-1, Math.min(1, sinDec)));

  const y = Math.sin(lambda) * Math.cos(OBLIQUITY) - Math.tan(beta) * Math.sin(OBLIQUITY);
  const x = Math.cos(lambda);
  let ra = Math.atan2(y, x) * RAD;
  ra = normalizeAngle(ra);

  return { ra, dec: dec * RAD };
}

// Get planet positions at birth time with equatorial coords
function getPlanetPositions(birthDate: Date): PlanetEquatorial[] {
  const astroTime = MakeTime(birthDate);
  const planets: PlanetEquatorial[] = [];

  for (const info of PLANET_INFO) {
    let eclLon: number;
    let eclLat: number = 0;

    if (info.body === Body.Sun) {
      const sunPos = SunPosition(astroTime);
      eclLon = sunPos.elon;
      eclLat = sunPos.elat;
    } else if (info.body === Body.Moon) {
      const geoMoon = GeoMoon(astroTime);
      const moonEcl = Ecliptic(geoMoon);
      eclLon = moonEcl.elon;
      eclLat = moonEcl.elat;
    } else {
      const geoVec = GeoVector(info.body, astroTime, true);
      const ecl = Ecliptic(geoVec);
      eclLon = ecl.elon;
      eclLat = ecl.elat;
    }

    const eq = eclipticToEquatorial(eclLon, eclLat);
    planets.push({
      name: info.name,
      symbol: info.symbol,
      color: info.color,
      ra: eq.ra,
      dec: eq.dec,
      eclLon,
    });
  }

  return planets;
}

// Get GMST in degrees at a given Julian Day
function getGMST(jd: number): number {
  const T = (jd - 2451545.0) / 36525;
  let gmst = 280.46061837 +
             360.98564736629 * (jd - 2451545.0) +
             0.000387933 * T * T -
             T * T * T / 38710000;
  return normalizeAngle(gmst);
}

// Calculate all astrocartography lines
export function calculateAstrocartography(
  birthDate: Date,
  birthLat: number,
  birthLon: number
): AstroCartographyData {
  const jd = getJulianDay(birthDate);
  const gmst = getGMST(jd);
  const planets = getPlanetPositions(birthDate);
  const lines: AstroLine[] = [];

  for (const planet of planets) {
    // ── MC Line (vertical) ──
    // Planet culminates where LST = RA
    // LST = GMST + geoLon => geoLon = RA - GMST
    const mcLon = normalizeLon(planet.ra - gmst);
    const mcPoints: { latitude: number; longitude: number }[] = [];
    for (let lat = -80; lat <= 80; lat += 5) {
      mcPoints.push({ latitude: lat, longitude: mcLon });
    }
    lines.push({
      planet: planet.name,
      planetSymbol: planet.symbol,
      lineType: 'MC',
      color: planet.color,
      points: mcPoints,
    });

    // ── IC Line (vertical, 180° from MC) ──
    const icLon = normalizeLon(mcLon + 180);
    const icPoints: { latitude: number; longitude: number }[] = [];
    for (let lat = -80; lat <= 80; lat += 5) {
      icPoints.push({ latitude: lat, longitude: icLon });
    }
    lines.push({
      planet: planet.name,
      planetSymbol: planet.symbol,
      lineType: 'IC',
      color: planet.color,
      points: icPoints,
    });

    // ── ASC and DSC Lines (curves) ──
    // The planet is on the horizon along one great circle: every place a
    // quarter turn from the place it stands over (latitude = its declination,
    // on its MC line). Walk that circle in equal steps, by the bearing from
    // that place: from due south of it, through due east and west, to due
    // north. Each bearing gives one latitude, and the hour angle H at which
    // the planet sets there (cos H = -tan(lat) * tan(Dec)); it rises at -H.
    // Stepping longitude instead loses the lines of a planet near the
    // celestial equator, whose circle runs almost along the two meridians 90°
    // either side of its MC line; stepping latitude leaves a gap where the
    // two curves turn and meet, at latitude 90° minus the declination.
    const ascPoints: { latitude: number; longitude: number }[] = [];
    const dscPoints: { latitude: number; longitude: number }[] = [];
    const decRad = planet.dec * DEG;

    for (let bearing = 180; bearing >= 0; bearing -= HORIZON_STEP) {
      const bearingRad = bearing * DEG;
      const geoLat = Math.asin(Math.cos(bearingRad) * Math.cos(decRad)) * RAD;

      // Skip extreme latitudes
      if (Math.abs(geoLat) > HORIZON_LATITUDE) continue;

      const H = Math.atan2(Math.sin(bearingRad), -Math.cos(bearingRad) * Math.sin(decRad)) * RAD;
      // Rising (eastern horizon) = ASC, west of the MC line
      addCurvePoint(ascPoints, geoLat, normalizeLon(mcLon - H));
      // Setting (western horizon) = DSC, east of the MC line
      addCurvePoint(dscPoints, geoLat, normalizeLon(mcLon + H));
    }

    // The points run from south to north, the order they are drawn in.
    lines.push({
      planet: planet.name,
      planetSymbol: planet.symbol,
      lineType: 'ASC',
      color: planet.color,
      points: ascPoints,
    });

    lines.push({
      planet: planet.name,
      planetSymbol: planet.symbol,
      lineType: 'DSC',
      color: planet.color,
      points: dscPoints,
    });
  }

  return {
    lines,
    birthLocation: { latitude: birthLat, longitude: birthLon },
    sky: { gmst, planets: planets.map(({ name, ra, dec, eclLon }) => ({ name, ra, dec, lon: eclLon })) },
  };
}

// Get line type label
export function getLineLabel(lineType: string): string {
  switch (lineType) {
    case 'MC': return 'Midheaven';
    case 'IC': return 'Imum Coeli';
    case 'ASC': return 'Ascendant';
    case 'DSC': return 'Descendant';
    default: return lineType;
  }
}

// Full detailed interpretations for astrocartography lines
export function getFullInterpretation(planet: string, lineType: string): {
  title: string;
  keywords: string;
  interpretation: string;
  bestFor: string;
  caution: string;
} {
  const data: Record<string, Record<string, {
    keywords: string;
    interpretation: string;
    bestFor: string;
    caution: string;
  }>> = {
    MC: {
      Sun: {
        keywords: 'Fame, leadership, career peak, authority',
        interpretation: 'Living near your Sun MC line places you in the spotlight. This is one of the most powerful lines for career success and public recognition. You naturally attract attention and are seen as a leader or authority figure. People here perceive you as confident and capable. Ideal for those seeking fame, political power, or executive positions. Your sense of purpose aligns with your public role — what you do for a living feels like your true calling.',
        bestFor: 'Career advancement, leadership roles, politics, entertainment, entrepreneurship, building a public reputation',
        caution: 'Can attract jealousy or scrutiny. The pressure to perform publicly can be exhausting. Ego conflicts with authority figures possible.',
      },
      Moon: {
        keywords: 'Public nurturing, emotional career, popularity',
        interpretation: 'The Moon on the MC makes you emotionally visible to others. Your feelings, intuition, and caring nature become your public brand. You may find yourself in roles that involve caretaking, counseling, food, real estate, or working with the public. People see you as approachable and emotionally intelligent. Women or maternal figures may play key roles in your career here. Your reputation fluctuates with your moods — authenticity is your greatest asset.',
        bestFor: 'Hospitality, healthcare, counseling, real estate, public-facing roles, working with women or children',
        caution: 'Emotional vulnerability in public. Mood swings can affect your reputation. Difficulty separating personal and professional life.',
      },
      Mercury: {
        keywords: 'Communication, intellect, networking, media',
        interpretation: 'Mercury on the MC makes you known for your mind and your words. This is an excellent line for writers, teachers, journalists, marketers, and anyone in communications. You think clearly about career strategy and can articulate your goals. Networking comes naturally — you connect with the right people. Your reputation is built on intelligence and adaptability. Multiple career paths or side projects thrive here.',
        bestFor: 'Writing, teaching, journalism, marketing, social media, tech startups, consulting, public speaking',
        caution: 'May scatter energy across too many projects. Can be perceived as superficial or restless. Overthinking career decisions.',
      },
      Venus: {
        keywords: 'Art, beauty, diplomacy, charm, luxury',
        interpretation: 'Venus on the MC graces your public image with beauty, charm, and artistic sensibility. You are perceived as attractive, graceful, and socially adept. Careers in art, fashion, beauty, music, luxury goods, or diplomacy flourish here. Relationships with influential people come easily. Your work environment tends to be pleasant and aesthetically refined. Financial success through creative ventures or partnerships.',
        bestFor: 'Fashion, art, music, interior design, diplomacy, luxury brands, event planning, relationship counseling',
        caution: 'May prioritize appearance over substance. Can attract people who value your looks over your skills. Laziness or overindulgence possible.',
      },
      Mars: {
        keywords: 'Ambition, competition, courage, leadership',
        interpretation: 'Mars on the MC ignites your ambition and competitive drive. You are seen as bold, assertive, and action-oriented. This line favors careers in athletics, military, surgery, engineering, or any field requiring courage and decisiveness. You take initiative and are not afraid to fight for what you want professionally. Leadership roles involving physical or strategic challenges suit you well. You make things happen.',
        bestFor: 'Military, athletics, surgery, engineering, law enforcement, entrepreneurship, competitive industries',
        caution: 'Conflicts with bosses or authority. Aggressive reputation. Burnout from overworking. Impulsive career moves.',
      },
      Jupiter: {
        keywords: 'Expansion, wisdom, luck, abundance, teaching',
        interpretation: 'Jupiter on the MC is one of the most fortunate lines for career success. Opportunities seem to fall into your lap. You are seen as wise, generous, and inspiring. Careers in education, law, publishing, religion, philosophy, or international business thrive here. Travel for work is likely. Your reputation grows beyond your local community — think big. Financial abundance through career is strongly favored. You inspire others through your optimism.',
        bestFor: 'Higher education, law, publishing, international business, travel industry, philanthropy, religious leadership',
        caution: 'Overconfidence or overextension. Taking on too much. Legal issues if ethics are compromised. Weight gain from abundance.',
      },
      Saturn: {
        keywords: 'Discipline, authority, structure, legacy',
        interpretation: 'Saturn on the MC demands hard work but rewards with lasting achievement. You are seen as serious, competent, and reliable. Career success comes slowly but is built on solid foundations. This is the line of the CEO, the architect, the master craftsman. You earn respect through perseverance and discipline. Authority figures test you, but ultimately you become the authority yourself. Your legacy here is built to last.',
        bestFor: 'Corporate leadership, architecture, government, engineering, traditional professions, long-term career building',
        caution: 'Heavy responsibilities. Delayed success — patience required. Stern or cold public image. Work-life imbalance.',
      },
      Uranus: {
        keywords: 'Innovation, disruption, technology, freedom',
        interpretation: 'Uranus on the MC makes your career path anything but conventional. You are seen as innovative, eccentric, or ahead of your time. Sudden changes in career direction are likely — you may reinvent yourself multiple times. Technology, science, astrology, humanitarian work, or anything cutting-edge thrives here. You challenge the status quo and attract attention for being different. Your reputation may be polarizing but never boring.',
        bestFor: 'Technology, startups, science, astrology, activism, freelancing, aviation, broadcasting, social reform',
        caution: 'Unstable career path. Sudden disruptions or firings. Being too rebellious for traditional workplaces. Erratic reputation.',
      },
      Neptune: {
        keywords: 'Creativity, spirituality, vision, illusion',
        interpretation: 'Neptune on the MC dissolves the boundaries between your inner vision and your public life. You are seen as creative, spiritual, or mysterious. Careers in film, music, photography, healing, spiritual work, or anything involving imagination flourish here. You may become an icon or symbol for something larger than yourself. Your public image has an ethereal, almost mythical quality. Compassion and service to others elevate your reputation.',
        bestFor: 'Film, music, photography, healing arts, spiritual counseling, charity work, dance, poetry, marine activities',
        caution: 'Confusion about career direction. Deception or scandal. Others projecting fantasies onto you. Difficulty with practical matters.',
      },
      Pluto: {
        keywords: 'Power, transformation, influence, intensity',
        interpretation: 'Pluto on the MC gives you extraordinary power and influence in your career. You are seen as intense, transformative, and deeply compelling. This line favors careers involving research, psychology, finance, crisis management, or anything requiring deep investigation. You have the ability to completely transform organizations or industries. Power dynamics are central to your professional life — you either wield great power or confront it directly.',
        bestFor: 'Psychology, research, finance, crisis management, detective work, politics, surgery, transformative leadership',
        caution: 'Power struggles with authority. Obsessive career focus. Making enemies in high places. Reputation for being controlling.',
      },
    },
    IC: {
      Sun: {
        keywords: 'Inner identity, family pride, ancestral roots',
        interpretation: 'The Sun on the IC illuminates your private world. Your sense of self is deeply connected to your home, family, and roots. You find your core identity through understanding your ancestry and creating a nurturing home environment. This is where you discover who you truly are beneath the public persona. Real estate investments or family businesses may flourish. Your father or father figures play a significant role in your inner development.',
        bestFor: 'Finding inner peace, connecting with family heritage, home-based business, real estate, retirement location',
        caution: 'Over-identification with family. Difficulty separating from parents. Ego tied to home rather than career.',
      },
      Moon: {
        keywords: 'Emotional home, deep belonging, ancestral healing',
        interpretation: 'The Moon on the IC is perhaps the most emotionally powerful placement. You feel an instant, profound sense of belonging here — as if you have come home on a soul level. Your emotional needs are deeply met. Family connections run deep, and you may uncover ancestral memories or patterns. This is the ideal location for raising children, creating emotional security, and healing old family wounds. Your intuition is at its strongest.',
        bestFor: 'Raising a family, emotional healing, ancestral work, creating a sanctuary, cooking, gardening, retirement',
        caution: 'Can trigger deep emotional patterns. Difficulty leaving or feeling trapped. Over-attachment to the past.',
      },
      Mercury: {
        keywords: 'Intellectual roots, family stories, home study',
        interpretation: 'Mercury on the IC stimulates your mind through your private life. Your home becomes a place of learning, reading, and intellectual discussion. Family communication patterns become more apparent — you may finally understand childhood dynamics. This line favors home offices, writing retreats, and studying family history. Siblings or neighbors play important roles in your private life. You think deeply about your roots and origins.',
        bestFor: 'Working from home, writing, studying, genealogy research, sibling relationships, home schooling',
        caution: 'Mental restlessness at home. Overthinking family issues. Difficulty finding emotional (vs intellectual) peace.',
      },
      Venus: {
        keywords: 'Beautiful home, domestic harmony, comfort',
        interpretation: 'Venus on the IC creates a beautiful, harmonious home life. Your living space becomes a place of luxury, comfort, and aesthetic pleasure. Relationships with family members are warm and loving. You invest in making your home gorgeous — art, music, and beauty fill your private world. Romantic relationships feel more intimate and comfortable here. This is the line for finding domestic bliss and enjoying the simple pleasures of life.',
        bestFor: 'Interior decorating, finding love at home, family harmony, luxury living, art collecting, hosting gatherings',
        caution: 'Excessive spending on home. Complacency or laziness. Avoiding the outside world for domestic comfort.',
      },
      Mars: {
        keywords: 'Active home, property battles, family drive',
        interpretation: 'Mars on the IC brings energy and sometimes conflict to your home life. You are driven to build, renovate, or fight for your property. Family dynamics can be heated — passionate arguments or active competition among family members. On the positive side, you have tremendous energy for home improvement projects and are fiercely protective of your family. This line can indicate a home near military bases or athletic facilities.',
        bestFor: 'Home renovation, property development, physical home activities, protecting family, starting over',
        caution: 'Family arguments. Accidents at home. Conflict with parents. Aggressive energy that disrupts domestic peace.',
      },
      Jupiter: {
        keywords: 'Expansive home, philosophical roots, abundance',
        interpretation: 'Jupiter on the IC blesses your home life with abundance and good fortune. Your living space tends to be large, comfortable, and filled with cultural richness. You may live in a foreign country or in a home with international influences. Family life is generous and optimistic. This is an excellent line for real estate investment — property values tend to grow. Your philosophical or spiritual roots deepen here, and you find meaning through your private life.',
        bestFor: 'Real estate investment, large family home, cultural enrichment, spiritual retreat, living abroad',
        caution: 'Overextending on property. Too many guests or obligations. Family expectations that feel overwhelming.',
      },
      Saturn: {
        keywords: 'Structured home, family duty, ancestral karma',
        interpretation: 'Saturn on the IC brings structure, responsibility, and sometimes heaviness to your home life. You may feel the weight of family obligations or ancestral patterns. The home environment is disciplined and orderly. This line often indicates dealing with elderly family members or inheriting family responsibilities. While initially challenging, Saturn here builds an unshakeable foundation — your home becomes your fortress. Real estate investments made with patience pay off long-term.',
        bestFor: 'Building lasting foundations, dealing with family karma, elder care, traditional home values, long-term property',
        caution: 'Depression or isolation at home. Heavy family burdens. Cold or austere living environment. Difficulty expressing emotions.',
      },
      Uranus: {
        keywords: 'Unusual home, freedom, sudden changes',
        interpretation: 'Uranus on the IC makes your home life unpredictable and unconventional. You may live in unusual dwellings, move frequently, or have a non-traditional family structure. Your need for freedom and independence is expressed through your living situation. Technology fills your home — smart home systems, unusual gadgets. You may have sudden awakenings about your family history or experience unexpected changes in your living situation. Exciting but unsettled.',
        bestFor: 'Alternative living, technology at home, breaking family patterns, communal living, frequent relocation',
        caution: 'Instability at home. Sudden moves or disruptions. Difficulty putting down roots. Alienation from family traditions.',
      },
      Neptune: {
        keywords: 'Spiritual sanctuary, creative home, ancestral dreams',
        interpretation: 'Neptune on the IC creates a dreamy, spiritual quality to your home life. Your living space becomes a sanctuary for meditation, art, and spiritual practice. You may feel connected to ancestral spirits or experience vivid dreams in this location. The boundary between your inner world and your home dissolves. Living near water is especially powerful here. This line favors artistic retreats, ashrams, or homes filled with music and imagination.',
        bestFor: 'Spiritual retreat, meditation space, artistic studio, living near water, healing ancestral trauma through dreams',
        caution: 'Confusion about property matters. Flooding or water damage. Idealized family memories that obscure reality. Escapism at home.',
      },
      Pluto: {
        keywords: 'Deep transformation, hidden family secrets, rebirth',
        interpretation: 'Pluto on the IC penetrates to the deepest layer of your psyche. Living here confronts you with hidden family secrets, buried emotions, and the need for profound inner transformation. This is not a comfortable line, but it is one of the most powerful for personal growth. You may uncover suppressed family history or experience a complete rebirth of your inner self. Your home becomes a crucible for transformation. Power dynamics within the family come to the surface.',
        bestFor: 'Deep psychological work, therapy, uncovering family secrets, personal transformation, research, crisis counseling',
        caution: 'Intense emotional experiences. Power struggles with family. Feeling controlled or controlling at home. Obsession with the past.',
      },
    },
    ASC: {
      Sun: {
        keywords: 'Vitality, identity, self-expression, confidence',
        interpretation: 'The Sun on your Ascendant line is where you shine brightest as an individual. Your personality radiates warmth, confidence, and vitality. People are drawn to you and see you as a natural leader. Physical health tends to improve in these locations. You feel most like "yourself" here — your authentic identity emerges without effort. This is the line where you discover your true purpose and express it with full confidence. First impressions are powerful and positive.',
        bestFor: 'Self-discovery, building confidence, health improvement, dating, personal branding, creative self-expression',
        caution: 'Can amplify ego or self-centeredness. Sunburn and heat-related issues literally. Others may find you overwhelming.',
      },
      Moon: {
        keywords: 'Emotional depth, intuition, sensitivity, nurturing',
        interpretation: 'The Moon on your Ascendant heightens your emotional sensitivity and intuition. You become more empathic, nurturing, and emotionally available. Others see you as caring and approachable. Your moods are more visible — your face reveals what you feel. Women play significant roles in your life here. Your body becomes more sensitive to foods, environments, and emotional atmospheres. This is a powerful line for developing psychic abilities and emotional intelligence.',
        bestFor: 'Emotional healing, developing intuition, relationship deepening, fertility, connecting with women, counseling',
        caution: 'Emotional overwhelm. Moodiness visible to all. Weight fluctuations. Difficulty maintaining boundaries. Clingy behavior.',
      },
      Mercury: {
        keywords: 'Mental agility, communication, curiosity, wit',
        interpretation: 'Mercury on your Ascendant makes you appear quick-witted, youthful, and intellectually engaging. Your communication skills sharpen — you express yourself with clarity and charm. Learning new languages, skills, or subjects comes easier here. You attract intellectual connections and stimulating conversations. Writing, blogging, podcasting, or any form of self-expression through words thrives. You become more adaptable and versatile in how you present yourself.',
        bestFor: 'Learning languages, writing, starting a blog or podcast, networking, short courses, sibling bonding, commuting',
        caution: 'Nervous energy or anxiety. Talking too much. Superficial connections. Difficulty sitting still or focusing deeply.',
      },
      Venus: {
        keywords: 'Beauty, love, attraction, grace, pleasure',
        interpretation: 'Venus on your Ascendant is the most powerful line for love and beauty. You become more physically attractive, charming, and socially magnetic here. Romantic opportunities multiply. Your sense of style improves and people compliment your appearance. Art, music, and beauty become central to your daily life. This is the ideal line for falling in love, getting married, or reinventing your personal style. Life feels more pleasurable and harmonious.',
        bestFor: 'Finding love, improving appearance, fashion, art, socializing, wedding, honeymoon, spa treatments, self-care',
        caution: 'Vanity or superficiality. Overindulgence in pleasure. Attracting partners for looks rather than depth. Laziness.',
      },
      Mars: {
        keywords: 'Energy, courage, assertiveness, physical power',
        interpretation: 'Mars on your Ascendant supercharges your physical energy and assertiveness. You become bolder, more direct, and physically stronger. Others see you as dynamic, competitive, and fearless. Athletic performance peaks. You take decisive action and do not back down from challenges. Sexual energy and magnetism intensify. This is the line for pushing past fears, starting new ventures, and asserting your will. You feel alive and unstoppable.',
        bestFor: 'Athletic training, martial arts, starting a business, overcoming fears, physical challenges, military service',
        caution: 'Aggression or anger issues. Accidents and injuries. Intimidating others. Impulsive decisions. Physical exhaustion.',
      },
      Jupiter: {
        keywords: 'Growth, optimism, luck, expansion, wisdom',
        interpretation: 'Jupiter on your Ascendant is one of the luckiest lines in astrocartography. Everything seems to expand — your opportunities, your social circle, your outlook on life. You feel optimistic, generous, and open to new experiences. Travel and cultural exchange enrich your identity. People see you as wise, funny, and larger-than-life. Weight gain is possible but so is tremendous personal growth. This line opens doors you did not even know existed.',
        bestFor: 'Travel, higher education, spiritual growth, teaching, legal matters, publishing, expanding your worldview',
        caution: 'Overindulgence and weight gain. Over-promising. Excessive optimism that ignores risks. Restlessness.',
      },
      Saturn: {
        keywords: 'Discipline, maturity, structure, endurance',
        interpretation: 'Saturn on your Ascendant demands that you grow up. You are perceived as serious, responsible, and mature — sometimes older than your years. Life here tests your endurance and patience. Initial experiences may feel restrictive or lonely, but over time you build incredible inner strength. This line teaches you discipline and self-reliance. Your physical body may feel heavier or more burdened, but your character becomes unshakeable. Respect is earned through perseverance.',
        bestFor: 'Character building, career discipline, long-term goals, therapy, bone/dental health, aging gracefully',
        caution: 'Depression or heaviness. Loneliness. Physical stiffness or health issues. Being perceived as cold or unapproachable.',
      },
      Uranus: {
        keywords: 'Individuality, rebellion, genius, awakening',
        interpretation: 'Uranus on your Ascendant electrifies your personality. You become more eccentric, independent, and brilliantly original. Others see you as unpredictable, exciting, and ahead of your time. You may drastically change your appearance, lifestyle, or beliefs. This is the line of personal revolution — old identities shatter and something radically new emerges. Technology, astrology, and alternative lifestyles feel natural here. You refuse to conform and attract others who value authenticity.',
        bestFor: 'Personal reinvention, technology, astrology studies, alternative lifestyle, activism, breaking free from the past',
        caution: 'Erratic behavior. Alienating others with radical views. Nervous system stress. Difficulty with commitment or routine.',
      },
      Neptune: {
        keywords: 'Spirituality, creativity, sensitivity, transcendence',
        interpretation: 'Neptune on your Ascendant dissolves your ego boundaries and opens you to the spiritual dimension. You become more intuitive, compassionate, and creatively inspired. Others see you as mysterious, ethereal, or otherworldly. Artistic expression reaches new heights — music, dance, film, and visual arts flow through you. However, your sense of self can become confused. Living near water amplifies this energy. You may attract spiritual teachers or become one yourself.',
        bestFor: 'Spiritual development, artistic creation, meditation, yoga, living near water, film/music/dance, compassionate service',
        caution: 'Identity confusion. Susceptibility to deception. Substance abuse risk. Difficulty with practical reality. Victim mentality.',
      },
      Pluto: {
        keywords: 'Transformation, power, magnetism, rebirth',
        interpretation: 'Pluto on your Ascendant is the most intense personal transformation line. You undergo profound identity changes — the person you were before no longer exists. Others feel your power and intensity immediately. You develop a magnetic, almost hypnotic presence. Deep psychological patterns surface and demand to be confronted. This is not a comfortable line, but it is extraordinarily powerful for anyone willing to face their shadows and be reborn. You emerge unrecognizable — and unstoppable.',
        bestFor: 'Deep therapy, personal transformation, power development, occult studies, overcoming trauma, crisis survival',
        caution: 'Obsessive self-focus. Power struggles with others. Paranoia. Attracting intense or dangerous situations. Control issues.',
      },
    },
    DSC: {
      Sun: {
        keywords: 'Partnerships, allies, relationship identity',
        interpretation: 'The Sun on your Descendant illuminates your relationships. You attract powerful, confident partners and allies. Others reflect back to you the qualities you need to develop. Business partnerships thrive — you find people who complement your strengths. Marriage or committed relationships become central to your life purpose here. You discover yourself through others and learn that true strength comes from collaboration, not solo effort.',
        bestFor: 'Finding a life partner, business partnerships, legal matters, diplomacy, consulting, collaborative projects',
        caution: 'Losing yourself in relationships. Depending on others for identity. Attracting domineering partners.',
      },
      Moon: {
        keywords: 'Emotional bonds, nurturing partners, soul connections',
        interpretation: 'The Moon on your Descendant deepens your emotional connections with others. You attract nurturing, emotionally available partners. Relationships feel instinctive and comforting — as if you have known these people before. Women partners or feminine-energy connections are particularly strong. Your need for emotional security is met through relationships rather than solitude. Family-like bonds form with friends and colleagues. Emotional intelligence in partnerships grows.',
        bestFor: 'Emotional partnerships, finding a nurturing partner, family building, counseling relationships, women connections',
        caution: 'Codependency. Attracting emotionally needy partners. Mood-driven relationship decisions. Mother-figure projections.',
      },
      Mercury: {
        keywords: 'Intellectual partners, communication, business deals',
        interpretation: 'Mercury on your Descendant attracts smart, communicative partners and associates. Your relationships are built on intellectual connection and shared ideas. Business negotiations and contracts favor you here. You find partners who stimulate your mind and keep you mentally engaged. Collaborative writing, teaching, or media projects thrive. You learn through dialogue and partnership rather than solitary study. Youthful or Mercury-type partners are drawn to you.',
        bestFor: 'Business negotiations, finding an intellectual partner, writing collaborations, networking, mediation, trade',
        caution: 'Superficial connections. Partners who are unreliable or scattered. Over-analyzing relationships. Gossip in partnerships.',
      },
      Venus: {
        keywords: 'Romantic love, beauty in partnership, harmony',
        interpretation: 'Venus on your Descendant is the ultimate romance line. This is where you find your greatest love. Partnerships are harmonious, beautiful, and deeply satisfying. You attract kind, attractive, and artistically inclined partners. Marriage here is blessed with grace and mutual appreciation. Business partnerships involving beauty, art, or luxury flourish. You learn about love in its highest form — giving and receiving with an open heart.',
        bestFor: 'Finding true love, marriage, artistic partnerships, beauty collaborations, luxury ventures, diplomatic relationships',
        caution: 'Idealizing partners. Avoiding conflict to keep the peace. Partners who prioritize appearance. Financial over-giving.',
      },
      Mars: {
        keywords: 'Passionate partners, competitive relationships, drive',
        interpretation: 'Mars on your Descendant brings passionate, dynamic energy to your relationships. You attract strong, assertive, sometimes combative partners. Relationships are never boring — there is fire and intensity. Sexual chemistry is powerful. Business partnerships involve competition or physical industries. You learn about your own strength through challenging relationships. Conflict can be productive if channeled correctly — it burns away what is no longer needed.',
        bestFor: 'Passionate romance, athletic partnerships, competitive business, sexual chemistry, partnerships in action',
        caution: 'Arguments and conflict in relationships. Attracting aggressive partners. Legal disputes. Domestic tension.',
      },
      Jupiter: {
        keywords: 'Beneficial partnerships, wise allies, expansion through others',
        interpretation: 'Jupiter on your Descendant attracts generous, wise, and influential partners. Your relationships expand your world — through travel, education, philosophy, or wealth. Marriage or business partnerships bring abundance. You find mentors, teachers, and benefactors through your connections. Legal matters tend to resolve in your favor. Your partner may be from a different culture or country. Relationships here feel lucky — as if a higher power is guiding your connections.',
        bestFor: 'Finding a generous partner, international partnerships, legal success, mentorship, cultural exchange, wealth through others',
        caution: 'Partners who over-promise. Excessive expectations in relationships. Legal overreach. Partner who spends lavishly.',
      },
      Saturn: {
        keywords: 'Committed bonds, serious partners, karmic relationships',
        interpretation: 'Saturn on your Descendant attracts mature, serious, and committed partners. Relationships here are built to last — they are tested by time and emerge stronger. You may feel drawn to older partners or those in positions of authority. Business partnerships are structured and reliable. Marriage involves duty and responsibility alongside love. These are karmic relationships — there are lessons to learn and debts to repay. Patience and loyalty are rewarded.',
        bestFor: 'Long-term commitment, business structure, marriage contracts, working with older partners, karmic relationship resolution',
        caution: 'Feeling restricted by partners. Attracting cold or controlling partners. Delayed marriage. Heavy relationship responsibilities.',
      },
      Uranus: {
        keywords: 'Unconventional partners, freedom, electric connections',
        interpretation: 'Uranus on your Descendant brings exciting, unpredictable, and unconventional relationships. You attract partners who are eccentric, brilliant, or radically different from you. Traditional relationship structures feel stifling — you need freedom and space within partnerships. Sudden, electric connections that change your life are common here. Online relationships or long-distance partnerships may form. You learn about independence through togetherness.',
        bestFor: 'Finding an unconventional partner, open relationships, technology partnerships, activist allies, long-distance love',
        caution: 'Unstable relationships. Partners who disappear suddenly. Commitment phobia. Shocking revelations from partners.',
      },
      Neptune: {
        keywords: 'Soulmate connections, spiritual love, idealistic bonds',
        interpretation: 'Neptune on your Descendant creates the most spiritually profound relationship experiences. You feel as if you are meeting soulmates — connections that transcend ordinary reality. Partners appear as saviors, muses, or spiritual guides. The love you experience here is unconditional and transcendent. Artistic collaborations reach inspired heights. However, the line between reality and fantasy in relationships is thin. You must see partners clearly, not just their divine potential.',
        bestFor: 'Soulmate connections, artistic collaborations, spiritual partnerships, compassionate bonds, music/film partnerships',
        caution: 'Deception in relationships. Savior/victim dynamics. Addicted or unavailable partners. Projecting fantasies onto others.',
      },
      Pluto: {
        keywords: 'Intense partnerships, transformation through others, power dynamics',
        interpretation: 'Pluto on your Descendant attracts the most transformative and intense relationship experiences. Partners change you on a fundamental level — for better or worse. Power dynamics are central to all relationships here. You may encounter controlling partners or discover your own need for control. Sexual bonds are extraordinarily deep. Business partnerships involve high stakes and total commitment. These relationships strip away everything false and leave only truth.',
        bestFor: 'Transformative partnerships, deep sexual bonds, power negotiations, therapy partnerships, crisis collaboration',
        caution: 'Obsessive relationships. Partners who manipulate or control. Jealousy and possessiveness. Traumatic breakups.',
      },
    },
  };

  const entry = data[lineType]?.[planet];
  if (!entry) {
    return {
      title: `${planet} ${lineType}`,
      keywords: '',
      interpretation: '',
      bestFor: '',
      caution: '',
    };
  }

  return {
    title: `${planet} ${getLineLabel(lineType)}`,
    ...entry,
  };
}

// Risk assessment for health and finances
export type RiskLevel = 'high' | 'moderate' | 'low' | 'none';

export interface LineRisk {
  health: { level: RiskLevel; warning: string };
  finance: { level: RiskLevel; warning: string };
}

export function getLineRisks(planet: string, lineType: string): LineRisk {
  const risks: Record<string, Record<string, LineRisk>> = {
    MC: {
      Saturn: {
        health: { level: 'moderate', warning: 'Chronic stress, burnout from overwork, skeletal/joint issues from relentless career pressure' },
        finance: { level: 'moderate', warning: 'Career delays and slow financial growth. Success comes but requires extreme patience — early years can be financially tight' },
      },
      Mars: {
        health: { level: 'moderate', warning: 'Burnout, high blood pressure, stress-related inflammation from aggressive career push' },
        finance: { level: 'moderate', warning: 'Impulsive business decisions, conflicts with authority that threaten income. Lawsuits or fines from aggressive tactics' },
      },
      Neptune: {
        health: { level: 'low', warning: 'Career confusion can cause anxiety and psychosomatic illness' },
        finance: { level: 'high', warning: 'Deception, scandal, financial fraud risk. Career built on illusions can collapse. Avoid business partnerships without thorough vetting' },
      },
      Pluto: {
        health: { level: 'moderate', warning: 'Obsessive work habits, power-related stress, potential for psychosomatic illness from suppressed rage' },
        finance: { level: 'moderate', warning: 'Power struggles can destroy careers. Making enemies in high places. Financial ruin if ethics are compromised — all or nothing energy' },
      },
      Uranus: {
        health: { level: 'low', warning: 'Nervous system strain from constant disruption and instability' },
        finance: { level: 'moderate', warning: 'Sudden job loss, unstable income, erratic career path. Innovation can bring fortune or sudden ruin' },
      },
      Sun: { health: { level: 'none', warning: '' }, finance: { level: 'none', warning: '' } },
      Moon: { health: { level: 'low', warning: 'Emotional exhaustion from public visibility' }, finance: { level: 'low', warning: 'Income fluctuates with public mood and emotional reputation' } },
      Mercury: { health: { level: 'none', warning: '' }, finance: { level: 'low', warning: 'Scattered energy across too many projects can dilute income' } },
      Venus: { health: { level: 'none', warning: '' }, finance: { level: 'low', warning: 'Overspending on aesthetics and luxury in career settings' } },
      Jupiter: { health: { level: 'low', warning: 'Weight gain and overindulgence from abundance' }, finance: { level: 'low', warning: 'Overextension — taking on too much debt from overconfidence' } },
    },
    IC: {
      Saturn: {
        health: { level: 'high', warning: 'Depression, isolation, cold living environment. Heavy ancestral karma can manifest as chronic illness, bone/joint problems, or seasonal affective disorder' },
        finance: { level: 'moderate', warning: 'Property problems, costly family obligations, inheritance disputes. Financial drain from elder care or family debts' },
      },
      Mars: {
        health: { level: 'high', warning: 'Accidents at home, domestic violence risk, fires. Physical injuries from home renovation. Family stress causes inflammation and high blood pressure' },
        finance: { level: 'moderate', warning: 'Property damage, costly home repairs. Family financial conflicts, fighting over inheritance or property' },
      },
      Pluto: {
        health: { level: 'high', warning: 'Deep psychological trauma surfacing, PTSD from family secrets, potential for obsessive-compulsive patterns. Living here forces confrontation with buried pain' },
        finance: { level: 'moderate', warning: 'Hidden family debts or financial secrets. Power struggles over family money. Potential for financial manipulation by family members' },
      },
      Neptune: {
        health: { level: 'moderate', warning: 'Water damage to home, mold exposure. Substance abuse risk as escape from reality. Confusion and brain fog from unresolved ancestral patterns' },
        finance: { level: 'moderate', warning: 'Property fraud, unclear property boundaries or titles. Idealized real estate purchases that disappoint. Money lost to deceptive family members' },
      },
      Uranus: {
        health: { level: 'moderate', warning: 'Nervous system disruption from unstable home life. Insomnia and anxiety from sudden domestic changes' },
        finance: { level: 'moderate', warning: 'Sudden property loss, unexpected expenses. Home value volatility. Frequent moving costs' },
      },
      Sun: { health: { level: 'none', warning: '' }, finance: { level: 'none', warning: '' } },
      Moon: { health: { level: 'low', warning: 'Emotional patterns from childhood can surface and overwhelm' }, finance: { level: 'none', warning: '' } },
      Mercury: { health: { level: 'low', warning: 'Mental restlessness and overthinking at home' }, finance: { level: 'none', warning: '' } },
      Venus: { health: { level: 'none', warning: '' }, finance: { level: 'low', warning: 'Overspending on home decoration and comfort' } },
      Jupiter: { health: { level: 'low', warning: 'Weight gain from domestic comfort and abundance' }, finance: { level: 'low', warning: 'Overextending on property purchases' } },
    },
    ASC: {
      Saturn: {
        health: { level: 'high', warning: 'Depression, chronic fatigue, bone/joint/teeth problems, premature aging. Physical body feels heavy and burdened. Skin conditions, arthritis, and calcium deficiency common' },
        finance: { level: 'moderate', warning: 'Perceived as unapproachable — difficulty attracting clients or opportunities. Slow start financially, though discipline eventually pays off' },
      },
      Mars: {
        health: { level: 'high', warning: 'Accidents, injuries, surgeries, cuts, burns. Head and face injuries especially. High blood pressure, fevers, inflammation. Prone to reckless physical risks' },
        finance: { level: 'moderate', warning: 'Impulsive financial decisions, anger-driven spending. Legal costs from confrontations. Starting ventures too aggressively' },
      },
      Neptune: {
        health: { level: 'high', warning: 'Substance abuse and addiction risk — this is the #1 most dangerous line for drugs/alcohol. Immune system weakness, allergies, mysterious illnesses. Identity dissolution, mental health fragility' },
        finance: { level: 'moderate', warning: 'Financial confusion, being deceived. Difficulty with practical money management. Falling for scams or Ponzi schemes' },
      },
      Pluto: {
        health: { level: 'high', warning: 'Intense psychological pressure, obsessive patterns, potential for crisis situations. Attracts dangerous people or situations. Reproductive health issues. Extreme physical transformations' },
        finance: { level: 'moderate', warning: 'Power struggles that drain resources. Obsessive spending or hoarding. Financial manipulation from others' },
      },
      Uranus: {
        health: { level: 'moderate', warning: 'Nervous system overload, anxiety, insomnia, electrical sensitivity. Accident-prone from erratic behavior. Heart palpitations' },
        finance: { level: 'moderate', warning: 'Sudden financial changes — windfalls followed by losses. Erratic spending patterns. Instability' },
      },
      Moon: {
        health: { level: 'moderate', warning: 'Emotional overwhelm, water retention, weight fluctuations, hormonal imbalances. Stomach and digestive issues from emotional eating' },
        finance: { level: 'low', warning: 'Emotional spending, mood-driven financial decisions' },
      },
      Sun: { health: { level: 'low', warning: 'Heat sensitivity, sunburn, ego-related stress' }, finance: { level: 'none', warning: '' } },
      Mercury: { health: { level: 'low', warning: 'Nervous energy, anxiety, insomnia from mental overactivity' }, finance: { level: 'none', warning: '' } },
      Venus: { health: { level: 'low', warning: 'Overindulgence, weight gain from excess pleasure-seeking' }, finance: { level: 'low', warning: 'Overspending on luxury and appearance' } },
      Jupiter: { health: { level: 'low', warning: 'Weight gain and liver issues from overindulgence' }, finance: { level: 'low', warning: 'Over-optimistic investments, spending beyond means' } },
    },
    DSC: {
      Saturn: {
        health: { level: 'moderate', warning: 'Depression from restrictive relationships. Chronic stress from heavy partnership responsibilities. Loneliness even within relationships' },
        finance: { level: 'moderate', warning: 'Partners who drain finances. Heavy contractual obligations. Expensive divorces or business dissolutions' },
      },
      Mars: {
        health: { level: 'moderate', warning: 'Domestic violence risk from aggressive partners. Stress-related illness from relationship conflict. Physical altercations' },
        finance: { level: 'moderate', warning: 'Legal battles with partners, costly divorces. Partners who make reckless financial decisions. Competitive business losses' },
      },
      Neptune: {
        health: { level: 'moderate', warning: 'Partners with addiction issues. Psychosomatic illness from relationship deception. Mental health strain from savior/victim dynamics' },
        finance: { level: 'high', warning: 'Partners who deceive financially — this is the #1 line for being scammed by romantic or business partners. Unclear contracts, financial gaslighting' },
      },
      Pluto: {
        health: { level: 'moderate', warning: 'Psychological abuse from controlling partners. Trauma bonds. Obsessive relationships that destroy mental health' },
        finance: { level: 'high', warning: 'Partners who manipulate or steal finances. Hostile business takeovers. Financial ruin through toxic partnerships. Blackmail risk' },
      },
      Uranus: {
        health: { level: 'low', warning: 'Nervous system stress from unstable relationships' },
        finance: { level: 'moderate', warning: 'Sudden partner abandonment with financial consequences. Unreliable business partners' },
      },
      Sun: { health: { level: 'none', warning: '' }, finance: { level: 'low', warning: 'Over-investing in partnerships at personal expense' } },
      Moon: { health: { level: 'low', warning: 'Codependency and emotional exhaustion in relationships' }, finance: { level: 'low', warning: 'Emotional spending on partners' } },
      Mercury: { health: { level: 'none', warning: '' }, finance: { level: 'low', warning: 'Partners who gossip or breach confidentiality in business' } },
      Venus: { health: { level: 'none', warning: '' }, finance: { level: 'low', warning: 'Financial over-giving to partners, expensive gifts and lifestyle' } },
      Jupiter: { health: { level: 'none', warning: '' }, finance: { level: 'low', warning: 'Partners who overspend or overcommit your resources' } },
    },
  };

  const entry = risks[lineType]?.[planet];
  if (!entry) {
    return {
      health: { level: 'none', warning: '' },
      finance: { level: 'none', warning: '' },
    };
  }
  return entry;
}

// ── Mundane / geopolitical layer (used by the Live Sky Map) ─────────────────
// Live transit lines belong to the sky, not a person: over the regions they
// cross, the planet's collective themes color headlines, markets, and events
// for as long as the line holds.
const MUNDANE_THEMES: Record<string, string> = {
  Sun: 'heads of state, national identity, centralized power, gold',
  Moon: 'the public mood, populations, housing and food, migration',
  Mercury: 'media cycles, trade routes, negotiations, transport and data',
  Venus: 'finance and banking, currencies, diplomacy, luxury markets',
  Mars: 'conflict, military action, strikes, accidents, energy shocks',
  Jupiter: 'expansion, credit growth, courts and law, speculative optimism',
  Saturn: 'governments under audit, austerity, borders, institutional reckonings',
  Uranus: 'upheaval, uprisings, technology shocks, sudden reversals',
  Neptune: 'oil and gas, epidemics, floods, propaganda, dissolving borders',
  Pluto: 'debt and leverage, hidden power, purges, deep structural transformation',
};

const MUNDANE_ANGLES: Record<string, string> = {
  MC: 'culminates over these longitudes right now — it writes the headlines: governments, markets, and public institutions in this band carry the theme most visibly',
  IC: 'runs beneath these longitudes right now — land, infrastructure, housing, and domestic politics in this band absorb the theme structurally rather than loudly',
  ASC: 'is rising along this curve right now — new events in this band open under its signature and take on its character from the start',
  DSC: 'is setting along this curve right now — alliances, rivalries, and foreign relations of places in this band are colored by the theme; deals and disputes surface',
};

export function getMundaneInterpretation(planet: string, lineType: string): string {
  const theme = MUNDANE_THEMES[planet] ?? 'this planet\'s collective themes';
  const angle = MUNDANE_ANGLES[lineType] ?? 'touches these longitudes right now';
  return `${planet} ${angle}. Collective themes in play: ${theme}. The influence travels westward with the sky and refreshes as the Earth turns.`;
}
