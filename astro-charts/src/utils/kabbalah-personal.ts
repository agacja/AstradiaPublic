// ═══════════════════════════════════════════════════════════════════════════
// PERSONAL KABBALAH ANALYSIS — full-life reading of the user's birth chart
// through the mazalot tradition. Same doctrinal base as the market engine
// (server/lib/kabbalah.ts), extended beyond money to every life area:
//
//   • Day of birth — R. Yehoshua ben Levi's day-of-Creation characters
//     (Talmud, Shabbat 156a)
//   • Planetary HOUR of birth — R. Chanina's "mazal of the hour" doctrine
//     (same sugya; he holds the hour, not the day, determines), computed from
//     true sunrise/sunset at the birth place (NOAA solar approximation)
//   • Hebrew birth date, month mazal, Sefer Yetzirah letter and faculty
//     (GRA 5:7–10), tribe banner (Arizal ordering)
//   • The seven channels: each classical planet as a sefirah channel — sign,
//     house, natal aspects, read by Ibn Ezra's valence doctrine
//   • Tree of Life pillar balance and Four-Worlds element distribution
//   • Today's transits to the natal chart (personal weather, all life areas)
//   • "Ein mazal l'Yisrael" — the sugya's own conclusion: merit and
//     tzedakah override the decree. The chart is a map of the vessel, not a
//     sentence.
//
// Tropical zodiac throughout (the Hebrew months are season-anchored).
// ═══════════════════════════════════════════════════════════════════════════

import type { NatalChart, PlanetPosition } from './astrology';
import { getSignFromLongitude } from './astrology';

const norm = (d: number) => ((d % 360) + 360) % 360;

// ── The seven channels (identical doctrine to the market engine) ────────────
export interface PersonalChannel {
  hebrew: string;
  sefirah: string;
  pillar: 'mercy' | 'severity' | 'middle';
  letter: string;
  rules: string;
  life: string;      // what this sefirah governs in a person
}

export const P_CHANNELS: Record<string, PersonalChannel> = {
  Saturn:  { hebrew: 'Shabbatai', sefirah: 'Binah',   pillar: 'severity', letter: 'Resh',  rules: 'Peace / War',
    life: 'structure, time, patience and the long lesson — where life teaches through limits' },
  Jupiter: { hebrew: 'Tzedek',    sefirah: 'Chesed',  pillar: 'mercy',    letter: 'Tav',   rules: 'Grace / Ugliness',
    life: 'generosity, faith, growth and abundance — where life opens for you' },
  Mars:    { hebrew: "Ma'adim",   sefirah: 'Gevurah', pillar: 'severity', letter: 'Gimel', rules: 'Wealth / Poverty',
    life: 'courage, boundaries and raw drive — force that must be given a channel' },
  Sun:     { hebrew: 'Chamah',    sefirah: 'Tiferet', pillar: 'middle',   letter: 'Dalet', rules: 'Seed / Desolation',
    life: 'identity, truth and the balanced heart — who you are when seen' },
  Venus:   { hebrew: 'Nogah',     sefirah: 'Netzach', pillar: 'mercy',    letter: 'Kaf',   rules: 'Life / Death',
    life: 'desire, love, art and persistence — what you are drawn to and will not give up' },
  Mercury: { hebrew: 'Kochav',    sefirah: 'Hod',     pillar: 'severity', letter: 'Pe',    rules: 'Dominance / Subjugation',
    life: 'intellect, speech and analysis — how you think, learn and trade words' },
  Moon:    { hebrew: 'Levanah',   sefirah: 'Yesod',   pillar: 'middle',   letter: 'Bet',   rules: 'Wisdom / Folly',
    life: 'emotion, instinct and connection — the foundation everything else flows through' },
};

export const SIGN_FLAVOR: Record<string, string> = {
  Aries: 'direct, first-moving, impatient of delay',
  Taurus: 'steady, sensual, slow to release what it holds',
  Gemini: 'double, quick, living through words',
  Cancer: 'protective, tidal, memory-keeping',
  Leo: 'radiant, central, needing to be seen',
  Virgo: 'exacting, refining, never quite finished',
  Libra: 'weighing, pairing, allergic to imbalance',
  Scorpio: 'deep, undisclosed, all-or-nothing',
  Sagittarius: 'far-aiming, faithful, restless for meaning',
  Capricorn: 'climbing, enduring, building for decades',
  Aquarius: 'pouring outward, communal, ahead of its time',
  Pisces: 'dissolving, compassionate, porous to everything',
};

export const HOUSE_DOMAIN: Record<number, string> = {
  1: 'your body, presence and the face you lead with',
  2: 'what you own, earn and value',
  3: 'siblings, speech, learning and the near world',
  4: 'home, roots and where you come from',
  5: 'children, creativity and joy',
  6: 'work, health and daily service',
  7: 'marriage, partnership and the open other',
  8: 'shared resources, transformation and mortality',
  9: 'wisdom, long journeys and faith',
  10: 'your calling and your name in the world',
  11: 'community, allies and hopes',
  12: 'the hidden, solitude and return',
};

// ── Classical dignities (domicile / exaltation / detriment / fall) ──────────
const DIGNITY: Record<string, { dom: string[]; exalt: string; det: string[]; fall: string }> = {
  Sun:     { dom: ['Leo'], exalt: 'Aries', det: ['Aquarius'], fall: 'Libra' },
  Moon:    { dom: ['Cancer'], exalt: 'Taurus', det: ['Capricorn'], fall: 'Scorpio' },
  Mercury: { dom: ['Gemini', 'Virgo'], exalt: 'Virgo', det: ['Sagittarius', 'Pisces'], fall: 'Pisces' },
  Venus:   { dom: ['Taurus', 'Libra'], exalt: 'Pisces', det: ['Aries', 'Scorpio'], fall: 'Virgo' },
  Mars:    { dom: ['Aries', 'Scorpio'], exalt: 'Capricorn', det: ['Libra', 'Taurus'], fall: 'Cancer' },
  Jupiter: { dom: ['Sagittarius', 'Pisces'], exalt: 'Cancer', det: ['Gemini', 'Virgo'], fall: 'Capricorn' },
  Saturn:  { dom: ['Capricorn', 'Aquarius'], exalt: 'Libra', det: ['Cancer', 'Leo'], fall: 'Aries' },
};

export function dignityOf(planet: string, sign: string): { kind: 'domicile' | 'exalted' | 'detriment' | 'fall' | null; line: string } {
  const d = DIGNITY[planet];
  if (!d) return { kind: null, line: '' };
  if (d.dom.includes(sign)) return { kind: 'domicile',
    line: `And it stands in its own house — ${planet} rules ${sign} — so this channel speaks with full authority: what it promises, it can deliver without borrowing strength from anywhere else.` };
  if (d.exalt === sign) return { kind: 'exalted',
    line: `And it is exalted in ${sign} — the sign that brings out this channel's highest expression. Whatever else the chart does, this channel operates above its usual ceiling.` };
  if (d.det.includes(sign)) return { kind: 'detriment',
    line: `It is in detriment in ${sign} — working in a foreign country: it functions, but everything costs more effort, and the reward of that effort is a depth of competence the natives never develop.` };
  if (d.fall === sign) return { kind: 'fall',
    line: `It is in its fall in ${sign} — the channel's raw confidence runs low, so it compensates by craft. Slow to trust itself, but what it eventually builds is earthquake-proof.` };
  return { kind: null, line: '' };
}

const HOUSE_TYPE: Record<number, string> = {
  1: 'an angular house: this channel acts in the open, visible from across the room',
  4: 'an angular house: this channel acts in the open, at the root of your life',
  7: 'an angular house: this channel acts in the open, through and with other people',
  10: 'an angular house: this channel acts in the open, on the public stage',
  2: 'a succedent house: its work is to hold and grow what the angles start',
  5: 'a succedent house: its work is to hold and grow what the angles start',
  8: 'a succedent house: its work is to hold and grow what the angles start',
  11: 'a succedent house: its work is to hold and grow what the angles start',
  3: 'a cadent house: it works behind the scenes, in preparation and process',
  6: 'a cadent house: it works behind the scenes, in preparation and process',
  9: 'a cadent house: it works behind the scenes, in preparation and process',
  12: 'a cadent house: it works behind the scenes, in preparation and process',
};

// ── What each configuring planet DOES to each channel — pair meanings used in
//    both the natal reading and today's weather ──────────────────────────────
const PAIR_LINES: Record<string, Record<string, string>> = {
  Saturn: {
    Sun: 'structure meets identity — authority earned slowly: imposter feelings early, unshakable legitimacy late',
    Moon: 'discipline laid on the emotional foundation — feelings arrive on a delay, reliability becomes your signature, and warmth is a conscious practice rather than a reflex',
    Mercury: 'the weighed word — a mind that double-checks, speaks late, and gets quoted',
    Venus: 'love and money under audit — attachments form slowly and hold; a taste for the durable over the pretty',
    Mars: 'the braked engine — force under governance: late-igniting, immense staying power',
    Jupiter: 'faith negotiated with structure — optimism that must show receipts; growth by consolidation',
    Saturn: 'the lesson repeats until the form is right — Saturn returning to its own work',
  },
  Mars: {
    Sun: 'heat on the identity — courage is native; temper is the tax',
    Moon: 'heat on the feelings — fast reactions, protective anger; the pause between impulse and act is the whole practice',
    Mercury: 'the blade in the mind — cutting analysis and a sharp tongue: surgical when aimed, wounding when idle',
    Venus: 'desire with teeth — passion runs hot, and jealousy is its shadow',
    Mars: 'double fire in the drive — force feeding force',
    Jupiter: 'force behind faith — crusading energy: magnificent when aimed, reckless when not',
    Saturn: 'force against structure — the disciplined-athlete pattern: friction that forges',
  },
  Jupiter: {
    Sun: 'blessing on the identity — doors open on arrival; entitlement is the only trap',
    Moon: 'blessing on the feelings — buoyant instincts, luck that arrives through mood and timing',
    Mercury: 'the expanded mind — teaching, publishing, big-picture speech',
    Venus: 'Jupiter and Venus — the two planets the old books call lucky — working together: charm, art and social grace; the one risk is overdoing it',
    Mars: 'faith fuels force — courage with a cause',
    Jupiter: 'expansion compounding on itself — generosity that returns multiplied',
    Saturn: 'growth reconciled with limits — the builder\'s blessing: expansion that lasts',
  },
  Venus: {
    Sun: 'grace on the identity — likability as a structural fact, not an act',
    Moon: 'grace on the feelings — emotional sweetness, aesthetic instinct, being easy to love',
    Mercury: 'the charmed word — persuasion, poetry, diplomacy',
    Venus: 'desire doubled — art and love at the center of the life',
    Mars: 'your affections and your drive pull together — passion that cooperates instead of burning; you compete without cruelty',
    Jupiter: 'the two lucky planets working together — social blessing, luck arriving through people',
    Saturn: 'grace given to the strict channel — beauty found in restraint, loyalty valued over flash',
  },
};

// ── Shabbat 156a: day-of-week characters (R. Yehoshua ben Levi) ─────────────
const DAY_TRAITS: Array<{ day: string; hebrew: string; trait: string }> = [
  { day: 'Sunday', hebrew: 'Yom Rishon', trait: 'A person of extremes — "either entirely good or entirely bad," for light and darkness were both created on the first day. Your life refuses the middle; the work is choosing which pole owns you.' },
  { day: 'Monday', hebrew: 'Yom Sheni', trait: 'Quick-tempered — on the second day the waters were divided, and division runs in you. Strong reactions, fast boundaries; the gift is decisiveness, the work is what you do in the first ten seconds.' },
  { day: 'Tuesday', hebrew: 'Yom Shlishi', trait: 'Wealthy and passionate — the third day multiplied vegetation, and multiplication runs in you: appetite, increase, fertility in everything you touch. The blessing and the excess come from the same root.' },
  { day: 'Wednesday', hebrew: "Yom Revi'i", trait: 'Wise and luminous — the luminaries were hung on the fourth day. A mind made for light: learning, clarity, radiance others navigate by.' },
  { day: 'Thursday', hebrew: 'Yom Chamishi', trait: 'A practicer of kindness — the fifth day made the fish and birds, which are sustained entirely by grace. You live by giving what sustains others.' },
  { day: 'Friday', hebrew: 'Yom Shishi', trait: 'A seeker — the day everything was prepared for Shabbat. You are built to pursue: mitzvot, meaning, the thing just out of reach. The chase itself is your character.' },
  { day: 'Shabbat', hebrew: 'Shabbat', trait: 'Born on the day of rest — the Talmud calls this great sanctity: the day itself is bound to you. Stillness is not laziness in your chart; it is your native ground.' },
];

// ── Shabbat 156a: hour rulers (R. Chanina — "the mazal of the hour") ────────
const HOUR_TRAITS: Record<string, string> = {
  Sun: 'Born in the hour of Chamah: radiant and self-sufficient — you eat from your own, and nothing hidden about you stays hidden. The gemara adds you would fail at theft: honesty is structural, not moral effort. Openness is your armor.',
  Venus: 'Born in the hour of Nogah: wealth and desire run in the same channel — "rich and passionate." What you want, you attract; the discipline is wanting well.',
  Mercury: 'Born in the hour of Kochav: "enlightened and wise, because it is the Sun\'s scribe." A recording, analyzing, transmitting mind — made for learning, writing and reckoning.',
  Moon: 'Born in the hour of Levanah: a life in cycles — "he builds and demolishes, demolishes and builds." Sustained by what flows rather than what is stored; a keeper of secrets. Nothing you lose is final, and nothing you build is finished.',
  Saturn: 'Born in the hour of Shabbatai: "his plans come to naught" — and the sugya preserves the reverse reading: plans made AGAINST him come to naught. Both are true of you: what fails was never yours to keep, and what is aimed at you rarely lands. Slow roads only, but protected ones.',
  Jupiter: 'Born in the hour of Tzedek: a tzadkan — righteous and giving. Rashi reads it as generous in charity: your abundance is real but it circulates; blessing arrives on the way out of your hands.',
  Mars: 'Born in the hour of Ma\'adim: "a shedder of blood" — and Rav Ashi immediately names its destinies: a bloodletter, a butcher, a mohel — or a thief. Raw force is in the chart; the entire question of your life is the vessel it is given. Channeled, it heals; unchanneled, it cuts.',
};

// Chaldean hour sequence; the day's first sunrise hour belongs to the day ruler.
// Day rulers follow the planetary-hours tradition (commonly cited via Rashi
// on Eruvin 56a):
// Saturn rules Shabbat — hence the name Shabbatai. Note the GRA recension of
// Sefer Yetzirah itself assigns the double letters' days differently (4:14
// gives Tav/Jupiter to Shabbat); we keep the Talmudic scheme.
const CHALDEAN = ['Saturn', 'Jupiter', 'Mars', 'Sun', 'Venus', 'Mercury', 'Moon'];
const DAY_RULERS = ['Sun', 'Moon', 'Mars', 'Mercury', 'Jupiter', 'Venus', 'Saturn'];

// ── NOAA-style sunrise/sunset approximation (good to a few minutes) ─────────
function sunTimesUTC(date: Date, lat: number, lon: number): { sunrise: number; sunset: number } | null {
  const rad = Math.PI / 180;
  const dayOfYear = Math.floor((Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate()) -
    Date.UTC(date.getUTCFullYear(), 0, 0)) / 86400000);
  const calc = (rising: boolean): number | null => {
    const lngHour = lon / 15;
    const t = dayOfYear + ((rising ? 6 : 18) - lngHour) / 24;
    const M = 0.9856 * t - 3.289;
    let L = M + 1.916 * Math.sin(M * rad) + 0.020 * Math.sin(2 * M * rad) + 282.634;
    L = ((L % 360) + 360) % 360;
    let RA = Math.atan(0.91764 * Math.tan(L * rad)) / rad;
    RA = ((RA % 360) + 360) % 360;
    RA += (Math.floor(L / 90) * 90 - Math.floor(RA / 90) * 90);
    RA /= 15;
    const sinDec = 0.39782 * Math.sin(L * rad);
    const cosDec = Math.cos(Math.asin(sinDec));
    const cosH = (Math.cos(90.833 * rad) - sinDec * Math.sin(lat * rad)) / (cosDec * Math.cos(lat * rad));
    if (cosH > 1 || cosH < -1) return null; // polar day/night
    let H = rising ? 360 - Math.acos(cosH) / rad : Math.acos(cosH) / rad;
    H /= 15;
    const T = H + RA - 0.06571 * t - 6.622;
    let UT = T - lngHour;
    UT = ((UT % 24) + 24) % 24;
    return UT;
  };
  const sr = calc(true), ss = calc(false);
  if (sr === null || ss === null) return null;
  return { sunrise: sr, sunset: ss };
}

/** Planetary hour + halachic day-of-week at birth. */
export function birthHourAnalysis(birthUTC: Date, lat: number, lon: number): {
  weekday: number;           // halachic weekday index 0=Sunday..6=Shabbat
  dayTrait: { day: string; hebrew: string; trait: string };
  hourRuler: string | null;
  hourTrait: string | null;
  approx: string;
} {
  const sun = sunTimesUTC(birthUTC, lat, lon);
  const utcH = birthUTC.getUTCHours() + birthUTC.getUTCMinutes() / 60;
  let weekday = birthUTC.getUTCDay();
  let hourRuler: string | null = null;
  let approx = '';

  if (sun) {
    const { sunrise, sunset } = sun;
    // Halachic day flips at nightfall (approximated as sunset)
    if (utcH >= sunset) weekday = (weekday + 1) % 7;

    // Planetary hours: 12 unequal day hours sunrise→sunset, 12 night hours after
    const dayLen = ((sunset - sunrise) + 24) % 24;
    const nightLen = 24 - dayLen;
    // hour-day starts at sunrise of the civil day; before sunrise → previous day's night
    let hourDayIdx = birthUTC.getUTCDay();
    let hourIdx: number;
    if (utcH >= sunrise && utcH < sunset) {
      hourIdx = Math.floor(((utcH - sunrise) / dayLen) * 12);
    } else {
      let sinceSunset = utcH - sunset;
      if (sinceSunset < 0) { sinceSunset += 24; hourDayIdx = (hourDayIdx + 6) % 7; } // before sunrise → prev day
      hourIdx = 12 + Math.floor((sinceSunset / nightLen) * 12);
    }
    const dayRuler = DAY_RULERS[hourDayIdx];
    const start = CHALDEAN.indexOf(dayRuler);
    hourRuler = CHALDEAN[(start + hourIdx) % 7];
    approx = 'Planetary hour computed from true sunrise/sunset at the birth place (NOAA approximation, ±few minutes).';
  } else {
    approx = 'Polar latitude — planetary hours undefined at this location; day reading only.';
  }

  return {
    weekday,
    dayTrait: DAY_TRAITS[weekday],
    hourRuler,
    hourTrait: hourRuler ? HOUR_TRAITS[hourRuler] : null,
    approx,
  };
}

// ── Hebrew birth date: month mazal, letter, faculty, tribe ──────────────────
const MONTH_TABLE: Record<string, { mazal: string; sign: string; letter: string; faculty: string; tribe: string }> = {
  Nisan:    { mazal: 'Taleh',    sign: 'Aries',       letter: 'Heh',    faculty: 'speech',   tribe: 'Judah' },
  Iyar:     { mazal: 'Shor',     sign: 'Taurus',      letter: 'Vav',    faculty: 'thought',  tribe: 'Issachar' },
  Sivan:    { mazal: 'Teomim',   sign: 'Gemini',      letter: 'Zayin',  faculty: 'motion',   tribe: 'Zevulun' },
  Tamuz:    { mazal: 'Sartan',   sign: 'Cancer',      letter: 'Chet',   faculty: 'sight',    tribe: 'Reuben' },
  Av:       { mazal: 'Aryeh',    sign: 'Leo',         letter: 'Tet',    faculty: 'hearing',  tribe: 'Simeon' },
  Elul:     { mazal: 'Betulah',  sign: 'Virgo',       letter: 'Yud',    faculty: 'action',   tribe: 'Gad' },
  Tishri:   { mazal: 'Moznayim', sign: 'Libra',       letter: 'Lamed',  faculty: 'coition',  tribe: 'Ephraim' },
  Heshvan:  { mazal: 'Akrav',    sign: 'Scorpio',     letter: 'Nun',    faculty: 'smell',    tribe: 'Manasseh' },
  Kislev:   { mazal: 'Keshet',   sign: 'Sagittarius', letter: 'Samekh', faculty: 'sleep',    tribe: 'Benjamin' },
  Tevet:    { mazal: 'Gedi',     sign: 'Capricorn',   letter: 'Ayin',   faculty: 'anger',    tribe: 'Dan' },
  Shevat:   { mazal: 'Dli',      sign: 'Aquarius',    letter: 'Tzadi',  faculty: 'taste',    tribe: 'Asher' },
  Adar:     { mazal: 'Dagim',    sign: 'Pisces',      letter: 'Kuf',    faculty: 'laughter', tribe: 'Naphtali' },
  'Adar I': { mazal: 'Dagim',    sign: 'Pisces',      letter: 'Kuf',    faculty: 'laughter', tribe: 'Naphtali' },
  'Adar II':{ mazal: 'Dagim',    sign: 'Pisces',      letter: 'Kuf',    faculty: 'laughter', tribe: 'Naphtali' },
};

export function hebrewBirth(birthUTC: Date): {
  formatted: string; month: string;
  table: { mazal: string; sign: string; letter: string; faculty: string; tribe: string } | null;
} {
  const parts = new Intl.DateTimeFormat('en-u-ca-hebrew', { year: 'numeric', month: 'long', day: 'numeric' })
    .formatToParts(birthUTC);
  const get = (t: string) => parts.find(p => p.type === t)?.value ?? '';
  const month = get('month');
  return {
    formatted: `${get('day')} ${month} ${get('year')}`,
    month,
    table: MONTH_TABLE[month] ?? null,
  };
}

// ── Per-channel natal reading ───────────────────────────────────────────────
export interface ChannelReading {
  planet: string;
  hebrew: string;
  sefirah: string;
  pillar: string;
  title: string;
  body: string;
  condition: 'flowing' | 'tested' | 'quiet';
  /** Natal aspects to the other classical planets. Valence by the pair, as the
   *  tree draws it: a malefic in the pair tests, else a benefic flows, else the
   *  lights and Mercury talk. */
  contacts?: Array<{ planet: string; type: string; kind: 'flow' | 'test' | 'talk'; line?: string }>;
}

const CLASSICAL = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn'];

export function readChannels(chart: NatalChart): ChannelReading[] {
  const byName: Record<string, PlanetPosition> = {
    Sun: chart.sun, Moon: chart.moon, Mercury: chart.mercury, Venus: chart.venus,
    Mars: chart.mars, Jupiter: chart.jupiter, Saturn: chart.saturn,
  };

  return CLASSICAL.map(name => {
    const p = byName[name];
    const ch = P_CHANNELS[name];
    const flavor = SIGN_FLAVOR[p.sign] ?? '';
    const domain = HOUSE_DOMAIN[p.house] ?? 'this life area';

    // natal aspects this planet makes to other classical planets
    const meets = chart.aspects.filter(a =>
      (a.planet1 === name || a.planet2 === name) &&
      CLASSICAL.includes(a.planet1) && CLASSICAL.includes(a.planet2)
    );
    const benefics = meets.filter(a => {
      const other = a.planet1 === name ? a.planet2 : a.planet1;
      return other === 'Jupiter' || other === 'Venus';
    });
    const malefics = meets.filter(a => {
      const other = a.planet1 === name ? a.planet2 : a.planet1;
      return other === 'Saturn' || other === 'Mars';
    });

    // Ibn Ezra (Reshit Hokhmah 5): a benefic's contact is fortune by
    // conjunction, sextile, square or trine; a malefic's is misfortune by any. Pair meanings say what the contact
    // actually DOES; the aspect type says how loudly.
    const softly = (t: string) => ['Trine', 'Sextile'].includes(t) ? ' (by ' + t.toLowerCase() + ' — the gentlest form of this)' : t === 'Conjunction' ? ' (by conjunction — at full volume)' : ' (by ' + t.toLowerCase() + ' — loudly)';
    let aspectLine = '';
    let condition: ChannelReading['condition'] = 'quiet';
    if (benefics.length && malefics.length) {
      condition = 'tested';
      const m = malefics[0]; const mo = m.planet1 === name ? m.planet2 : m.planet1;
      const b = benefics[0]; const bo = b.planet1 === name ? b.planet2 : b.planet1;
      const canceled = (mo === 'Saturn' && bo === 'Jupiter') || (mo === 'Mars' && bo === 'Venus');
      const mLine = PAIR_LINES[mo]?.[name] ?? 'the channel is put under discipline';
      const bLine = PAIR_LINES[bo]?.[name] ?? 'support reaches it';
      aspectLine = ` This is a contested channel — two forces claim it. ${P_CHANNELS[mo].hebrew} ${m.type.toLowerCase() === 'conjunction' ? 'sits on' : m.type.toLowerCase() + 's'} it${softly(m.type)}: ${mLine}. But ${P_CHANNELS[bo].hebrew} answers${softly(b.type)}: ${bLine}. ${canceled
        ? `These two are the classical cancellation pair — ${bo === 'Jupiter' ? '"Jupiter is capable of canceling out the influence of Saturn"' : '"only Venus can cancel Mars"'} (Mishpetei ha-Mazzalot 41) — so the test is real, but it does not get the last word.`
        : 'The support softens the test without dissolving it — this particular benefic cannot fully cancel this particular malefic, so both voices stay in the room.'}`;
    } else if (malefics.length) {
      condition = 'tested';
      const m = malefics[0]; const mo = m.planet1 === name ? m.planet2 : m.planet1;
      const mLine = PAIR_LINES[mo]?.[name] ?? 'discipline is applied here';
      aspectLine = ` This is a working channel — natal ${P_CHANNELS[mo].hebrew} configures with it${softly(m.type)}: ${mLine}. In the tikkun reading this is not a punishment but an assignment: the friction is the curriculum, and mastery here becomes one of your most valuable properties precisely because it was not free.`;
    } else if (benefics.length) {
      condition = 'flowing';
      const b = benefics[0]; const bo = b.planet1 === name ? b.planet2 : b.planet1;
      const bLine = PAIR_LINES[bo]?.[name] ?? 'shefa reaches it freely';
      aspectLine = ` This is one of your open channels — natal ${P_CHANNELS[bo].hebrew} configures with it${softly(b.type)}: ${bLine}. Shefa arrives here as a given, not an achievement — and the tradition's rule for gifts is that they are meant to circulate: what flows in unearned is meant to flow out on purpose (the Gemara's tzadkan gives).`;
    } else {
      aspectLine = ' No classical planet configures with it — a resting channel. That is not weakness: it means this part of you answers to nothing else in the chart, running purely on its sign and house. It is your most predictable, most private equipment.';
    }

    const dig = dignityOf(name, p.sign);
    const contacts = meets.map(a => {
      const other = a.planet1 === name ? a.planet2 : a.planet1;
      const pair = [name, other];
      const kind: 'flow' | 'test' | 'talk' = pair.some(x => x === 'Saturn' || x === 'Mars') ? 'test' : pair.some(x => x === 'Jupiter' || x === 'Venus') ? 'flow' : 'talk';
      return { planet: other, type: a.type, kind, line: PAIR_LINES[other]?.[name] ?? PAIR_LINES[name]?.[other] };
    });

    return {
      contacts,
      planet: name,
      hebrew: ch.hebrew,
      sefirah: ch.sefirah,
      pillar: ch.pillar,
      condition,
      title: `${ch.hebrew} (${name}) — ${ch.sefirah}, in ${p.sign}, ${ordinal(p.house)} house`,
      body: `Your ${ch.sefirah} channel carries ${ch.life}. In ${p.sign} it works ${flavor} — and it is planted in the ${ordinal(p.house)} house, ${HOUSE_TYPE[p.house] ?? ''}, so the arena is ${domain}.${dig.line ? ' ' + dig.line : ''}${aspectLine}`,
    };
  });
}

const ordinal = (n: number) => `${n}${n === 1 ? 'st' : n === 2 ? 'nd' : n === 3 ? 'rd' : 'th'}`;

// ── Chart signatures: whole-chart patterns no single channel shows ──────────
export interface ChartSignature { title: string; body: string }

export function chartSignatures(chart: NatalChart): ChartSignature[] {
  const pts = [chart.sun, chart.moon, chart.mercury, chart.venus, chart.mars, chart.jupiter, chart.saturn];
  const out: ChartSignature[] = [];

  // Both luminaries in one house
  if (chart.sun.house === chart.moon.house) {
    const h = chart.sun.house;
    out.push({
      title: `Both lights stand in your ${ordinal(h)} house`,
      body: `Sun and Moon — identity and instinct, Tiferet and Yesod — occupy the same arena: ${HOUSE_DOMAIN[h]}. Who you are and what you feel point at the same target, which gives this life an unusual concentration: ${h === 10 ? 'the public work IS the inner work — your calling is not something you do, it is where you live' : h === 4 ? 'everything routes through home and origin' : h === 7 ? 'everything routes through the other person' : 'this house is not one department of your life; it is the capital city'}. The cost of concentration is that when this area struggles, everything feels it.`,
    });
  }

  // Stellium by house (3+)
  const byHouse: Record<number, string[]> = {};
  for (const p of pts) (byHouse[p.house] ??= []).push(p.name);
  for (const [h, names] of Object.entries(byHouse)) {
    if (names.length >= 3) {
      out.push({
        title: `A gathering in your ${ordinal(Number(h))} house`,
        body: `${names.join(', ')} all stand in one arena — ${HOUSE_DOMAIN[Number(h)]}. In the channel picture, ${names.length} of your seven tzinorot empty into the same room: expect this life area to be loud, crowded, over-supplied with energy — and to need deliberate management the way a busy port does.`,
      });
    }
  }

  // Angular / cadent majority
  const angular = pts.filter(p => [1, 4, 7, 10].includes(p.house)).length;
  const cadent = pts.filter(p => [3, 6, 9, 12].includes(p.house)).length;
  if (angular >= 4) out.push({
    title: 'An angular chart — built for the open',
    body: `${angular} of your seven planets stand in angular houses. The classical reading: your equipment deploys in public, at full visibility — you are at your strongest in the arena, and privacy is where you refuel rather than operate.`,
  });
  if (cadent >= 4) out.push({
    title: 'A cadent chart — built for the workshop',
    body: `${cadent} of your seven planets stand in cadent houses. The classical reading: your strength works in preparation, process and the room behind the stage. The world sees your results, rarely your engine — which is by design.`,
  });

  // Dignity highlights
  const strong: string[] = [], exiled: string[] = [];
  for (const p of pts) {
    const d = dignityOf(p.name, p.sign);
    if (d.kind === 'domicile' || d.kind === 'exalted') strong.push(`${P_CHANNELS[p.name].hebrew} (${p.name}) ${d.kind === 'domicile' ? 'in its own sign' : 'exalted'} in ${p.sign}`);
    if (d.kind === 'detriment' || d.kind === 'fall') exiled.push(`${P_CHANNELS[p.name].hebrew} (${p.name}) in ${d.kind} in ${p.sign}`);
  }
  if (strong.length) out.push({
    title: 'Standing in strength',
    body: `${strong.join('; ')} — ${strong.length > 1 ? 'these channels' : 'this channel'} operate${strong.length > 1 ? '' : 's'} with native authority. Lean on ${strong.length > 1 ? 'them' : 'it'}: when the chart is under pressure anywhere else, this is the equipment that holds.`,
  });
  if (exiled.length) out.push({
    title: 'Working in exile',
    body: `${exiled.join('; ')} — ${exiled.length > 1 ? 'these channels' : 'this channel'} work${exiled.length > 1 ? '' : 's'} far from home. Expect slower starts and higher costs there, and also the deepest earned skill of the chart: exile is where the tradition says the sparks are gathered.`,
  });

  return out;
}

// ── Tree balance and Four Worlds ────────────────────────────────────────────
export interface PillarPlanet { planet: string; hebrew: string; weight: number }

export function treeBalance(chart: NatalChart): {
  mercy: number; severity: number; middle: number; reading: string;
  byPillar: Record<'mercy' | 'severity' | 'middle', PillarPlanet[]>;
} {
  let mercy = 0, severity = 0, middle = 0;
  const byPillar: Record<'mercy' | 'severity' | 'middle', PillarPlanet[]> = { mercy: [], severity: [], middle: [] };
  for (const name of CLASSICAL) {
    const links = chart.aspects.filter(a => a.planet1 === name || a.planet2 === name).length;
    const wt = 1 + links * 0.5;
    const pillar = P_CHANNELS[name].pillar;
    byPillar[pillar].push({ planet: name, hebrew: P_CHANNELS[name].hebrew, weight: Math.round(wt * 10) / 10 });
    if (pillar === 'mercy') mercy += wt;
    else if (pillar === 'severity') severity += wt;
    else middle += wt;
  }
  for (const k of Object.keys(byPillar) as Array<keyof typeof byPillar>) byPillar[k].sort((a, b) => b.weight - a.weight);
  const total = mercy + severity + middle;
  const m = mercy / total, s = severity / total;
  let reading: string;
  if (m - s > 0.12) {
    reading = 'In plain words: the busiest planets in your chart are the giving ones — Jupiter (faith, growth) and Venus (love, desire) — so generosity, optimism and openness are your default settings. The tradition\'s caution: giving with no container overflows — "light with no vessel." Your growth move is the opposite skill: structure. Limits, budgets and boundaries are not the enemy of your generosity; they are what let it actually land somewhere.';
  } else if (s - m > 0.12) {
    reading = 'In plain words: the busiest planets in your chart are the ones that build structure — Saturn (limits, patience), Mars (drive, boundaries) and Mercury (analysis) — so discipline, standards and clear lines are your default settings. The tradition\'s caution: structure with nothing flowing through it tightens into constriction. Your growth move is the opposite skill: give before it feels earned, and let good things arrive without auditing them first.';
  } else {
    reading = 'In plain words: your chart splits its energy almost evenly between its giving side (Jupiter, Venus) and its structure side (Saturn, Mars, Mercury), with your identity and instincts (Sun, Moon) holding the beam in the middle. Balance is not handed to you — you are the one holding it. The practical work is honesty about which side is quietly winning in any given season, and leaning the other way on purpose.';
  }
  return {
    mercy: Math.round(mercy * 10) / 10, severity: Math.round(severity * 10) / 10, middle: Math.round(middle * 10) / 10,
    reading, byPillar,
  };
}

const ELEMENT_OF: Record<string, string> = {
  Aries: 'Fire', Leo: 'Fire', Sagittarius: 'Fire',
  Taurus: 'Earth', Virgo: 'Earth', Capricorn: 'Earth',
  Gemini: 'Air', Libra: 'Air', Aquarius: 'Air',
  Cancer: 'Water', Scorpio: 'Water', Pisces: 'Water',
};

const WORLD_OF: Record<string, { world: string; meaning: string }> = {
  Fire:  { world: 'Atzilut — Emanation', meaning: 'vision, will and the spark before form. You live closest to the idea of a thing; execution is the discipline to learn.' },
  Water: { world: 'Beriah — Creation', meaning: 'feeling-intellect, the world of the Throne. You know through the heart first; the mind arrives second to explain it.' },
  Air:   { world: 'Yetzirah — Formation', meaning: 'relation, speech and pattern — the world of the angels. You live in the connections between things; solitude is where you recharge the web.' },
  Earth: { world: 'Assiyah — Action', meaning: 'making, matter and completion. You are built for the finished thing; ideas frustrate you until they exist.' },
};

// Blended readings for an exact tie between two worlds — a tie is not noise,
// it is a station between worlds.
const WORLD_PAIR: Record<string, string> = {
  'Fire+Water': 'Atzilut and Beriah in equal measure — vision and feeling, fire over water: the mystic\'s tension. You run hot and deep at once; the lifelong work is keeping each from extinguishing the other.',
  'Fire+Air': 'Atzilut and Yetzirah in equal measure — flame fed by wind: vision that spreads through speech and connection. Ideas move the moment you have them; embodiment is the part you must build.',
  'Fire+Earth': 'Atzilut and Assiyah in equal measure — the forge: you both see the thing and build the thing, the rarest pairing. The middle worlds (feeling, relation) are where you must borrow.',
  'Water+Air': 'Beriah and Yetzirah in equal measure — the two middle worlds: you know through the heart AND live in the web of connection between people. Heart-knowledge that must be spoken to become real. The caution: water\'s porousness plus air\'s web leaves little solid ground — completion and embodiment (Assiyah) are what you must consciously build.',
  'Earth+Water': 'Beriah and Assiyah in equal measure — the river and its bed: feeling given form. You make real things out of real emotion; abstraction for its own sake bores you.',
  'Air+Earth': 'Yetzirah and Assiyah in equal measure — the architect: pattern drawn down into matter. You think in structures and then stand them up; the spark (Fire) and the depths (Water) arrive through other people.',
};
const WORLD_MISSING: Record<string, string> = {
  Fire: 'And your chart carries no Fire at all: the spark of Atzilut is borrowed, not native — you execute best on a vision someone else lit.',
  Earth: 'And your chart carries no Earth at all: Assiyah — finishing, embodiment, the ground floor — is the foreign land. Completion never happens by itself for you; it must be built deliberately, or borrowed from earthy people.',
  Air: 'And your chart carries no Air at all: the connective web of Yetzirah is thin — you know and feel directly, but explaining and networking drain you.',
  Water: 'And your chart carries no Water at all: Beriah\'s heart-knowledge speaks quietly in you — you reason and act before you feel; depth arrives late, but real.',
};

export function fourWorlds(chart: NatalChart): { counts: Record<string, number>; dominants: string[]; reading: string } {
  const counts: Record<string, number> = { Fire: 0, Earth: 0, Air: 0, Water: 0 };
  const pts = [chart.sun, chart.moon, chart.mercury, chart.venus, chart.mars, chart.jupiter, chart.saturn];
  for (const p of pts) {
    const el = ELEMENT_OF[p.sign];
    if (el) counts[el] += p.name === 'Sun' || p.name === 'Moon' ? 2 : 1; // luminaries weigh double
  }
  const max = Math.max(...Object.values(counts));
  const dominants = Object.keys(counts).filter(k => counts[k] === max);

  let reading: string;
  if (dominants.length === 1) {
    const w = WORLD_OF[dominants[0]];
    reading = `Your chart's weight sits in ${dominants[0]} — as the Four Worlds are commonly mapped, ${w.world}: ${w.meaning}`;
  } else if (dominants.length === 2) {
    const [e1, e2] = dominants;
    const pair = WORLD_PAIR[`${e1}+${e2}`] ?? WORLD_PAIR[`${e2}+${e1}`] ??
      `You stand between ${WORLD_OF[e1].world.split(' — ')[0]} and ${WORLD_OF[e2].world.split(' — ')[0]}, drawing on both.`;
    reading = `Your chart's weight is split exactly between ${e1} and ${e2} — a station between two worlds. ${pair}`;
  } else {
    reading = `Your chart spreads its weight evenly across ${dominants.join(', ')} — no single world claims you; you move between them as needed, which is its own kind of freedom and its own kind of homelessness.`;
  }

  // Absent element: a classical reading in its own right
  const missing = Object.keys(counts).filter(k => counts[k] === 0);
  for (const m of missing) reading += ` ${WORLD_MISSING[m]}`;

  return { counts, dominants, reading };
}

// ── Whole-tree summary — the entire reading in plain words ──────────────────
const PLAIN_ROLE: Record<string, string> = {
  Saturn: 'discipline and the long lessons',
  Jupiter: 'growth, faith and luck',
  Mars: 'drive and courage',
  Sun: 'your identity',
  Venus: 'love, desire and money',
  Mercury: 'your mind and speech',
  Moon: 'your feelings and instincts',
};

const DAY_ESSENCE = ['a person of extremes, all-or-nothing', 'quick to divide and decide', 'a multiplier — appetite and increase', 'wired for light and learning', 'sustained by giving', 'a seeker, most alive just before the finish', 'native to stillness'];

const HOUR_ESSENCE: Record<string, string> = {
  Sun: 'self-sufficient and transparent — you cannot hide, and that becomes trust',
  Venus: 'a magnet — the work is aiming what you want',
  Mercury: 'a scribe mind — recording, ordering, transmitting',
  Moon: 'cyclical — building, dissolving, rebuilding; nothing is final',
  Saturn: 'slow roads only, but protected ones',
  Jupiter: 'giving that circulates back as luck',
  Mars: 'raw force that needs a licensed craft',
};

const WORLD_PLAIN: Record<string, string> = {
  Fire: 'closest to the spark of things — vision comes first, execution is the discipline',
  Water: 'heart-first — you know through feeling before the mind explains it',
  Air: 'in the web between people — pattern, speech and connection',
  Earth: 'in the finished thing — ideas frustrate you until they physically exist',
};

// Aspect verbs with the valence built in — no astrology vocabulary needed.
const ASPECT_VERB: Record<string, string> = {
  Conjunction: 'sits right on top of it',
  Square: 'pushes against it (a hard angle)',
  Opposition: 'pulls at it from the opposite side of the chart',
  Trine: 'backs it smoothly',
  Sextile: 'gives it a friendly push',
};

// One-breath gloss for each house number, so "7th house" means something.
const HOUSE_TAG: Record<number, string> = {
  1: 'how you come across', 2: 'the money zone', 3: 'talk and learning',
  4: 'the home zone', 5: 'play and creation', 6: 'work and health',
  7: 'the partnership zone', 8: 'shared money and the deep end',
  9: 'belief and travel', 10: 'career and reputation',
  11: 'friends and causes', 12: 'the private zone',
};

// What each planet actually DOES in each house — concrete claims about a
// life, written to complete "Your <planet> is in <sign> in your Nth house: …"
const PLANET_HOUSE: Record<string, Record<number, string>> = {
  Sun: {
    1: 'who you are is right on the surface — people get the real you in the first minute, and being overlooked genuinely stings',
    2: 'your self-respect is tied to what you earn and own — providing for yourself well is how you respect yourself',
    3: 'you become yourself through talking and learning — you need conversation the way others need quiet',
    4: 'your identity is rooted at home — family and origins define you more than any job ever will',
    5: 'you are most yourself when making or enjoying something — creation, play, romance; joy is not a luxury for you',
    6: 'you find yourself in useful work — being needed and competent is your engine',
    7: 'you define yourself through the other person — partnership is where your story actually happens',
    8: 'you are drawn to the deep end — crises, other people\'s resources, transformation; a shallow life bores you',
    9: 'you are built around belief and the far horizon — study, travel, meaning; you need something to aim at',
    10: 'your identity is welded to your work and reputation — a win at work feels like a win as a person, and a hit to your name hits your self',
    11: 'you know who you are through your people — friendships and causes carry your identity',
    12: 'the real you lives in private — the world gets a fraction, and solitude is where you become yourself again',
  },
  Moon: {
    1: 'your feelings show on your face immediately — you cannot hide a mood, and people read you easily',
    2: 'you feel safe when money is safe — financial security IS emotional security for you; that is not greed, it is wiring',
    3: 'you process feelings by talking them out — unsaid things sit badly in you',
    4: 'home is your emotional anchor — when home is wrong, nothing else feels right',
    5: 'your moods need an outlet — making things, play, romance; without joy you go flat',
    6: 'your feelings live in your body and routine — stress goes straight to health and sleep',
    7: 'your moods depend on the other person — a good partnership steadies you, a bad one destabilizes everything',
    8: 'you feel everything at full depth — no light moods; attachments are intense and endings hit hard',
    9: 'you need meaning to feel okay — restlessness is your signal that life got too small',
    10: 'your moods rise and fall with your reputation — praise at work lands like love, and public criticism actually wounds',
    11: 'you feel through your people — friendship is emotional infrastructure, not a bonus',
    12: 'your feelings run underground — you often do not know what you feel until later, alone',
  },
  Mercury: {
    1: 'you think out loud and fast — you speak as you think, and everyone knows your opinions',
    2: 'your mind runs on practical value — you think best about money, resources, what things are worth',
    3: 'a quick, hungry mind — reading, talking, collecting; boredom is your real enemy',
    4: 'your mind circles home, family and the past — strong memory, private thoughts',
    5: 'your mind wants an audience or a project — you think best while making or performing',
    6: 'a mind for detail and systems — you see the flaw in any plan before anyone else',
    7: 'you think best in dialogue — you need a sparring partner to know your own mind',
    8: 'a detective\'s mind — you dig for what is hidden and never take the official story at face value',
    9: 'a big-picture mind — principles before details; you explain and teach naturally',
    10: 'you think in strategy — your words are part of your public name, and you know it',
    11: 'your mind works in networks — ideas come from the group and go back to it improved',
    12: 'you think far more than you say — you would rather write it than say it in the meeting, and your best thinking happens alone',
  },
  Venus: {
    1: 'charm sits on the surface — people like you quickly, and style genuinely matters to you',
    2: 'you love the tangible — comfort, quality, beautiful things; money comes and goes through pleasure',
    3: 'you fall for minds — conversation is your romance',
    4: 'love has to feel like home — you want rooted, private, cozy affection',
    5: 'romance is your theater — you love the falling-in-love part: play, gifts, drama',
    6: 'you show love by being useful — care looks like acts of service, not speeches',
    7: 'built for the pair — you want committed partnership and you are better inside one',
    8: 'in love you want all of a person or nothing — intensity, loyalty and jealousy grow from one root',
    9: 'you love what expands you — the foreign, the far, the philosophical; love that shrinks your world dies',
    10: 'your relationships and taste are part of your public image — who and what you love shapes how you are seen',
    11: 'love starts as friendship for you — you have to like them before you can love them',
    12: 'you love in private — quiet devotion, hidden affections; you give more than anyone ever sees',
  },
  Mars: {
    1: 'your drive is visible — direct, fast off the line, first through the door',
    2: 'you fight for what is yours — money and possessions are worth the battle to you',
    3: 'you fight with words — sharp tongue, fast comebacks; argument is your sport',
    4: 'your fire lives at home — you defend family fiercely, and home is where the temper shows',
    5: 'competitive in play, romance and creation — you need to win even at what you enjoy',
    6: 'your energy pours into work — you outwork people, and idleness makes you irritable',
    7: 'you spar with your partner — you are drawn to strong people and then clash with them',
    8: 'you fight best in the deep end — crises bring out a strength that surprises people',
    9: 'you crusade — your energy goes to beliefs and causes, and you argue doctrine, not details',
    10: 'ambition is the engine — you climb, and you will fight for your name',
    11: 'you fight for the group — friends, causes, the future',
    12: 'your anger goes underground — it surfaces sideways or late; naming it early is the whole practice',
  },
  Jupiter: {
    1: 'luck rides on your presence — people give you the benefit of the doubt before you earn it',
    2: 'money grows for you — earning comes easier than keeping',
    3: 'growth through learning and talking — your world widens with every conversation',
    4: 'blessing on the home — family and roots expand you, and generosity begins there',
    5: 'luck in creation, children and play — what you make tends to flourish',
    6: 'growth through service — the work you give away comes back multiplied',
    7: 'luck arrives through partners — the right alliance lifts your whole life at once',
    8: 'you gain through what is shared — other people\'s resources, joint ventures, inheritances',
    9: 'your luckiest ground — belief, study and travel pay you back; the far bet lands',
    10: 'career luck — doors open upward, and reputation grows almost on its own',
    11: 'friends are your fortune — opportunities arrive through the network, not the résumé',
    12: 'a guardian-angel pattern — help arrives quietly exactly when needed, and what you give in secret returns',
  },
  Saturn: {
    1: 'you carry yourself seriously — a reserved first impression, and an authority that grows with age',
    2: 'money feels scarce even when it is not — you save, plan, and slowly build security that is actually real',
    3: 'you speak carefully — you doubted your own mind young, studied it solid, and now people quote you',
    4: 'a weight from home — early responsibility or early distance; you spend adulthood building the family you needed',
    5: 'joy feels unproductive to you — play must be scheduled or it will not happen; what you create comes late and lasts',
    6: 'work reads as duty — you over-carry, and your body is the one that finally teaches you limits',
    7: 'you commit late and seriously — partnership is a structure you build, not a fall you take',
    8: 'depending on anyone scares you — control around shared money and intimacy; trust gets built brick by brick',
    9: 'you test every belief before keeping it — faith through doubt; a late, earned philosophy',
    10: 'the long climb — authority comes late and then stays; your name is built to last',
    11: 'few friends, old friends — groups tire you, loyalty is your currency',
    12: 'your fears work in private — solitude is your discipline, and you carry more than anyone knows',
  },
};

// Sefer Yetzirah faculties, glossed for a modern reader.
const FACULTY_PLAIN: Record<string, string> = {
  speech: 'the spoken word — what you say tends to come true, for better and worse',
  thought: 'the inner monologue — what you let yourself dwell on becomes your life',
  motion: 'movement — you process by moving, and stagnation reads as suffocation',
  sight: 'the eyes — what you choose to look at, you become',
  hearing: 'the ear — what you agree to listen to enters you',
  action: 'the hands — for you, repair is always a deed, never just a feeling',
  coition: 'union — real intimacy; shallow connection starves you, chosen closeness completes you',
  smell: 'instinct — you read atmospheres before facts, and the nose is rarely wrong',
  sleep: 'sleep and dreams — the dark hours do real work for you; shortchange them and nothing else functions',
  anger: 'heat — anger that can freeze into grievance or be forged into standards',
  taste: 'discernment — you know quality on contact, and your best judgment rises slowly like sap',
  laughter: 'laughter — the joke that lifts the veil rather than keeping life at a distance',
};

export interface SummarySection { head: string | null; body: string }

/** The whole tree read as one plain-language story — concrete claims, no
 *  jargon. Each channel gets a real sentence: what the placement does in
 *  life, how the sign colors it, and what supports or presses on it. */
export function treeSummary(args: {
  chart: NatalChart;
  channels: ChannelReading[];
  tree: { mercy: number; severity: number; middle: number };
  worlds: { dominants: string[] };
  hour: { weekday: number; dayTrait: { day: string }; hourRuler: string | null };
  heb: { month: string; table: { faculty: string } | null };
}): SummarySection[] {
  const { chart, channels, tree, worlds, hour, heb } = args;
  const out: SummarySection[] = [];
  const total = tree.mercy + tree.severity + tree.middle;
  const pc = (v: number) => Math.round((v / total) * 100);
  const byName: Record<string, PlanetPosition> = {
    Sun: chart.sun, Moon: chart.moon, Mercury: chart.mercury, Venus: chart.venus,
    Mars: chart.mars, Jupiter: chart.jupiter, Saturn: chart.saturn,
  };
  const contactsOf = (name: string) => chart.aspects.filter(a =>
    (a.planet1 === name || a.planet2 === name) &&
    CLASSICAL.includes(a.planet1) && CLASSICAL.includes(a.planet2));
  const otherOf = (a: { planet1: string; planet2: string }, name: string) =>
    a.planet1 === name ? a.planet2 : a.planet1;

  // One concrete block per planet: what the placement does + what touches it.
  // Each planet-pair aspect is rendered at most ONCE per reading (rendering it
  // from both ends produces contradictory verdicts), and connector phrasings
  // rotate so the template never repeats itself verbatim.
  let blockIdx = 0;
  const usedPairs = new Set<string>();
  const pairKey = (a: string, b: string) => [a, b].sort().join('+');
  const disp = (pl: string) => (pl === 'Sun' || pl === 'Moon') ? `the ${pl}` : pl;
  const channelBlock = (c: ChannelReading, kind: 'flowing' | 'tested' | 'quiet'): string => {
    const p = byName[c.planet];
    const base = `Your ${c.planet} (${PLAIN_ROLE[c.planet]}) is in ${p.sign} in your ${ordinal(p.house)} house — ${HOUSE_TAG[p.house]}: ${PLANET_HOUSE[c.planet]?.[p.house] ?? ''}.`;
    if (kind === 'quiet') return base;
    const wanted = kind === 'flowing' ? ['Jupiter', 'Venus'] : ['Saturn', 'Mars'];
    const contact = contactsOf(c.planet).find(a =>
      wanted.includes(otherOf(a, c.planet)) && !usedPairs.has(pairKey(a.planet1, a.planet2)));
    if (!contact) return base;
    usedPairs.add(pairKey(contact.planet1, contact.planet2));
    const actor = otherOf(contact, c.planet);
    const pair = PAIR_LINES[actor]?.[c.planet];
    const verb = ASPECT_VERB[contact.type] ?? 'touches it';
    if (!pair) return `${base} Your ${actor} ${verb}.`;
    const contactLine = [
      `Your ${actor} ${verb}. Day to day, that looks like: ${pair}.`,
      `On top of that, your ${actor} ${verb}: ${pair}.`,
      `Your ${actor} ${verb}, which shows up as: ${pair}.`,
      `There is also your ${actor}, which ${verb}: ${pair}.`,
      `Your ${actor} ${verb}. Lived out, that means: ${pair}.`,
      `And your ${actor} ${verb} — ${pair}.`,
    ][blockIdx++ % 6];
    return `${base} ${contactLine}`;
  };

  // Each planet gets its own short paragraph under one section label.
  const pushGroup = (head: string, blocks: string[], closer: string) => {
    blocks.forEach((b, i) => out.push({ head: i === 0 ? head : null, body: b }));
    if (closer) out.push({ head: null, body: closer });
  };

  // 1 — the headline. All three buckets are always accounted for, and the
  // framing follows the actual gap (never "most" below 50%).
  const m = tree.mercy / total, s = tree.severity / total;
  const sums = `${pc(tree.severity)}% sits with structure (Saturn, Mars, Mercury — discipline, drive, analysis), ${pc(tree.mercy)}% with giving (Jupiter, Venus — growth, love, wanting), and ${pc(tree.middle)}% with your Sun and Moon in the middle`;
  const lean = m - s > 0.12
    ? `The largest share of your chart's energy goes to its giving side: ${sums}. In practice you default to generosity and openness; limits are the skill you have to practice.`
    : s - m > 0.12
      ? `The largest share of your chart's energy goes to structure: ${sums}. In practice you default to control, standards and clear lines; softness is a choice for you, not a reflex.`
      : `Structure and giving pull on you in nearly equal measure: ${sums}. Neither side runs you — which means in any season you get to choose which one leads, and that choice is the actual work.`;
  const domWorlds = `Your chart's elements lean to ${worlds.dominants.join(' and ')} — ${worlds.dominants.map(d => WORLD_PLAIN[d]).join('; and just as much, ')}.`;
  const asc = getSignFromLongitude(chart.ascendant);
  out.push({ head: null, body: `${lean} ${domWorlds} And people meet you as ${asc.sign} rising — ${SIGN_FLAVOR[asc.sign] ?? ''} — before you say a word.` });

  const flowing = channels.filter(c => c.condition === 'flowing');
  const tested = channels.filter(c => c.condition === 'tested');
  const quiet = channels.filter(c => c.condition === 'quiet');

  // 2 — what comes easiest
  if (flowing.length) {
    pushGroup('What comes easiest', flowing.map(c => channelBlock(c, 'flowing')),
      flowing.length > 1 ? 'These are the parts of life that pay you back first — build on them deliberately.' : '');
  } else {
    out.push({
      head: 'What comes easiest',
      body: 'Honestly: nothing, for free. No planet in your chart gets unearned support — which is rarer than it sounds, and it reads one way: everything you have, you built. The upside is that none of it depends on luck to keep standing.',
    });
  }

  // 3 — where life presses
  if (tested.length) {
    pushGroup('Where life presses', tested.map(c => channelBlock(c, 'tested')),
      'None of this is damage — these are the places the chart makes you practice, and the places you practice end up the strongest.');
  }

  // 4 — what never wavers
  if (quiet.length) {
    pushGroup('What never wavers', quiet.map(c => channelBlock(c, 'quiet')),
      `Nothing else in the chart tugs at ${quiet.length > 1 ? 'these — they work' : 'this — it works'} the same on your worst day as your best: the part of you that can always be counted on.`);
  }

  // 5 — Sun and Moon relationship (their placements are already described above)
  const sunMoonAspect = chart.aspects.find(a =>
    (a.planet1 === 'Sun' && a.planet2 === 'Moon') || (a.planet1 === 'Moon' && a.planet2 === 'Sun'));
  const lightsLine = chart.sun.house === chart.moon.house
    ? `Both sit in your ${ordinal(chart.sun.house)} house — who you are and what you feel aim at the same target. When that part of life goes well you feel whole; when it struggles, everything feels it. Concentration is your gift and your exposure.`
    : sunMoonAspect
      ? ['Trine', 'Sextile'].includes(sunMoonAspect.type)
        ? 'They support each other — what you decide and what you feel mostly agree, which people around you read as self-consistency.'
        : sunMoonAspect.type === 'Conjunction'
          ? 'They are fused — you feel what you are and are what you feel, at full volume. Powerful, but there is little gap left for perspective on yourself.'
          : 'They pull in different directions — what you decide and what you feel regularly disagree, and growing up in this chart means learning to chair that argument instead of letting either side win every time.'
      : 'They run independently — neither drags the other, so your decisions do not automatically color your moods, and a bad day in one does not sink the other. That is its own kind of stability; the one cost is that motivation has to be assembled on purpose, since head and heart will not sync by themselves.';
  out.push({ head: 'Your head and your heart', body: `Your identity (Sun in ${chart.sun.sign}) and your feelings (Moon in ${chart.moon.sign}) are the center of the whole chart. ${lightsLine}` });

  // 6 — birth stamps
  const stamps: string[] = [];
  stamps.push(`You were born on ${hour.dayTrait.day} — ${DAY_ESSENCE[hour.weekday]}.`);
  if (hour.hourRuler) stamps.push(`Your birth hour belongs to ${disp(hour.hourRuler)} — ${HOUR_ESSENCE[hour.hourRuler]}.`);
  if (heb.table) stamps.push(`And your Hebrew month (${heb.month}) works through ${FACULTY_PLAIN[heb.table.faculty] ?? heb.table.faculty}. Jewish tradition treats this as the trait your life keeps asking you to develop.`);
  out.push({ head: 'When you arrived', body: stamps.join(' ') });

  // 7 — the override
  out.push({
    head: 'The last word',
    body: 'The tradition itself says this map inclines, it does not compel (ein mazal l\'Yisrael). Everything above describes the equipment you were handed — where it is strong, where it is thin. What you build with it is not written anywhere on this page.',
  });

  return out;
}

// ── Today's weather (transits to the natal chart, all life areas) ───────────
export type WeatherArea = 'love' | 'money' | 'health';

export interface WeatherItem {
  title: string;
  body: string;
  impact: 'flowing' | 'testing';
  areas: WeatherArea[];
  /** The natal planet it touches, the transiting planet ('' for a crosscurrent) and the orb. */
  target?: string;
  actor?: string;
  orb?: number;
}

// Life-area tags for a transit, from the NATAL point it touches — the same
// significator doctrine the calendar uses (money: Venus/Jupiter/Saturn or
// houses 2/8/11; love: Venus/Moon or houses 5/7; health: Mars or houses 1/6/12).
// Exported so the Western/Vedic transit reads can be filtered the same way.
export function areasOf(natalPlanet: string, natalHouse: number): WeatherArea[] {
  const areas: WeatherArea[] = [];
  if (natalPlanet === 'Venus' || natalPlanet === 'Moon' || natalHouse === 5 || natalHouse === 7) areas.push('love');
  if (natalPlanet === 'Venus' || natalPlanet === 'Jupiter' || natalPlanet === 'Saturn' ||
      natalHouse === 2 || natalHouse === 8 || natalHouse === 11) areas.push('money');
  if (natalPlanet === 'Mars' || natalHouse === 1 || natalHouse === 6 || natalHouse === 12) areas.push('health');
  return areas;
}

export function personalWeather(chart: NatalChart, transits: PlanetPosition[]): WeatherItem[] {
  const natal: Record<string, PlanetPosition> = {
    Sun: chart.sun, Moon: chart.moon, Mercury: chart.mercury, Venus: chart.venus,
    Mars: chart.mars, Jupiter: chart.jupiter, Saturn: chart.saturn,
  };
  const ASP = [
    { angle: 0, name: 'conjunct', orb: 5 },
    { angle: 180, name: 'opposes', orb: 5 },
    { angle: 90, name: 'squares', orb: 5 },
    { angle: 120, name: 'trines', orb: 5 },
    { angle: 60, name: 'sextiles', orb: 3.5 },
  ];
  const weight: Record<string, number> = { Saturn: 5, Jupiter: 5, Mars: 4, Venus: 3, Sun: 2, Mercury: 2, Moon: 1 };
  // How long a transiting planet's contact lasts — sets expectations honestly.
  const TEMPO: Record<string, string> = {
    Moon: 'This is an hours-long influence — today\'s mood, not a season.',
    Mercury: 'A days-long window.',
    Venus: 'A days-long window.',
    Sun: 'About a week around exactness.',
    Mars: 'A one-to-two-week visit.',
    Jupiter: 'A weeks-long season — and if Jupiter retrogrades over this degree, it returns for a second and third pass.',
    Saturn: 'A months-long chapter, usually visiting three times across a year via retrograde — pressure, review, verdict.',
  };
  const strengthWord = (orb: number) => orb <= 0.5 ? 'exact — at full strength' : orb <= 1.5 ? 'nearly exact' : orb <= 3 ? 'strong' : 'approaching or separating';
  const out: Array<WeatherItem & { rank: number; target: string; actor: string }> = [];

  for (const t of transits) {
    const tName = t.name;
    if (!tName || !P_CHANNELS[tName]) continue;
    for (const nName of CLASSICAL) {
      const n = natal[nName];
      let diff = Math.abs(norm(t.longitude) - norm(n.longitude));
      if (diff > 180) diff = 360 - diff;
      for (const a of ASP) {
        const orb = Math.abs(diff - a.angle);
        if (orb > a.orb) continue;
        const benefic = tName === 'Jupiter' || tName === 'Venus';
        const malefic = tName === 'Saturn' || tName === 'Mars';
        const tch = P_CHANNELS[tName];
        const nch = P_CHANNELS[nName];
        const pair = PAIR_LINES[tName]?.[nName];
        const arena = `${nch.life}`;
        const body = benefic
          ? `${tch.sefirah} is flowing to your ${nch.sefirah} channel (${arena})${pair ? ` — right now that means: ${pair}` : ''}. Currently ${strengthWord(orb)}. ${TEMPO[tName] ?? ''} Ibn Ezra counts a benefic's contact as fortune by conjunction, sextile, square and trine alike — use the window rather than admire it.`
          : malefic
            ? `${tch.sefirah} is bearing on your ${nch.sefirah} channel (${arena})${pair ? ` — the shape of it: ${pair}` : ''}. Currently ${strengthWord(orb)}. ${TEMPO[tName] ?? ''} ${tName === 'Saturn' ? 'What is solid here survives the audit; what is padding is removed.' : 'Give the force a task before it picks its own.'} Even a malefic's trine still presses — only milder (a reading after Reshit Hokhmah 5 and 8).`
            : `${tch.sefirah} passes over your ${nch.sefirah} channel — a light, fast touch on ${nch.life.split(' — ')[0]}. ${TEMPO[tName] ?? ''}`;
        out.push({
          rank: (weight[tName] ?? 1) * (1 - orb / (a.orb + 1)),
          impact: benefic ? 'flowing' : malefic ? 'testing' : 'flowing',
          actor: tName,
          target: nName,
          orb: Math.round(orb * 10) / 10,
          title: `${tch.hebrew} (${tName}) ${a.name} your natal ${nName} (orb ${orb.toFixed(1)}°)`,
          body,
          areas: areasOf(nName, n.house),
        });
        break; // one aspect per pair
      }
    }
  }

  const top = out.sort((a, b) => b.rank - a.rank).slice(0, 6);

  // Crosscurrents: the same natal point simultaneously blessed and audited.
  // This is the single most useful synthesis a transit report can make.
  const byTarget: Record<string, { flowing: string[]; testing: string[] }> = {};
  for (const it of top) {
    const rec = byTarget[it.target] ??= { flowing: [], testing: [] };
    rec[it.impact === 'flowing' ? 'flowing' : 'testing'].push(it.actor);
  }
  const synth: Array<WeatherItem & { rank: number; target: string; actor: string }> = [];
  for (const [target, rec] of Object.entries(byTarget)) {
    if (!rec.flowing.length || !rec.testing.length) continue;
    const nch = P_CHANNELS[target];
    const cancels = (rec.testing.includes('Saturn') && rec.flowing.includes('Jupiter')) ||
                    (rec.testing.includes('Mars') && rec.flowing.includes('Venus'));
    synth.push({
      rank: 99, actor: '', target,
      impact: cancels ? 'flowing' : 'testing',
      areas: areasOf(target, natal[target].house),
      title: `Crosscurrent over your natal ${target}`,
      body: `Your ${nch.sefirah} channel (${nch.life.split(' — ')[0]}) is being worked from both sides at once: ${rec.flowing.map(a2 => P_CHANNELS[a2].hebrew).join(' and ')} flowing to it while ${rec.testing.map(a2 => P_CHANNELS[a2].hebrew).join(' and ')} bear${rec.testing.length > 1 ? '' : 's'} down. Expect mixed signals in this area — relief and pressure inside the same week. ${cancels
        ? `And the classical cancellation pair is active (${rec.testing.includes('Saturn') ? 'Jupiter against Saturn' : 'Venus against Mars'}, Mishpetei ha-Mazzalot 41): the pressure is real, but it is outranked — this resolves toward the blessing.`
        : 'Neither side fully cancels the other here, so hold both truths: take the support, respect the audit.'}`,
    });
  }

  return [...synth, ...top].slice(0, 7).map(({ rank: _r, ...rest }) => rest);
}

// ═══════════════════════════════════════════════════════════════════════════
// DEEP DIVES — click-through popups for the identity/tree/worlds segments.
// ═══════════════════════════════════════════════════════════════════════════

export interface DeepDetail {
  title: string;
  subtitle: string;
  sections: Array<{ head: string; body: string }>;
}

const DAY_DOCTRINE =
  'In Shabbat 156a, R. Yehoshua ben Levi teaches that character follows the day of the week you were born, because each weekday still carries the nature of what was created on it in the first week of Genesis. It is not a planetary doctrine at all — it is a Creation doctrine: the world\'s first Sunday is inside every Sunday. A notebook of his rulings ("the pinkas of R. Yehoshua b. Levi") is quoted directly by the Gemara.';

const DAY_DEEP: string[] = [
  'Light AND darkness were created on day one — not light alone. So the Sunday-born get both poles at full strength and almost nothing in between: the Gemara\'s own illustration is Rav Ashi and Dimi bar Kakuzta, born on the same Sunday — one became head of the academy, the other head of thieves ("I am a king and he is a chief of bandits"): identical equipment, opposite poles. Practically: moderation will always feel like a costume on you. Do not aim for lukewarm — aim the intensity. Your good days build cathedrals; the discipline is noticing early which pole is driving on a given morning.',
  'On the second day the upper and lower waters were divided — the first separation, the first "no" in the universe. The Monday-born carry that split: quick to divide, quick to anger, quick to draw a line. The gift inside it is real decisiveness — you can cut what others hem over for months. The practice is the ten-second pause: your first reaction is a boundary reflex, not a verdict. Let the second reaction speak too, then choose.',
  'Day three doubled twice: vegetation multiplying after its kind, and the Midrash adds (Bereishit Rabbah 5:9) it is also the day the earth was reproved. The Tuesday-born multiply whatever they touch — money, projects, relationships, complications. Increase is your native verb; so is excess, and both grow from the same root. Prune deliberately: what you do not cut, you will water, whether you meant to or not.',
  'The luminaries were hung on day four — the Wednesday-born are wired for light itself: learning, pattern, clarity, the pleasure of understanding. The Gemara says "wise and radiant." The shadow the tradition notes is the luminaries\' own story: the moon was diminished for speaking against the sun — brilliance that competes instead of illuminating shrinks itself. Share the light; do not duel with it.',
  'Day five made the fish and the birds — creatures that neither sow nor reap, sustained entirely by the sea and sky they move through. The Thursday-born practice kindness structurally: your life works when it feeds others, and mysteriously stops working when it only feeds you. Generosity is not your virtue, it is your metabolism. Budget for it the way others budget rent.',
  'Everything on day six was made in preparation for something else — the animals, then the human, hours before Shabbat. The Friday-born are seekers and preparers: built for the pursuit, the courtship, the almost-there. You feel most alive just before completion. Two consequences: you finish best when the finish line is someone else\'s rest (deliver FOR someone), and you must guard against abandoning things at 95% — the last 5% is your tikkun.',
  'The Shabbat-born carry the day\'s own sanctity — the Gemara says one born on Shabbat will also leave the world on Shabbat, "because the great day of Shabbat was desecrated on his behalf": your birth required others to act on the day of rest, and the tradition reads that as a mark of weight, not guilt. Practically: stillness is your working state, not your break. Decisions made in your quiet are sound; decisions made in noise and urgency are borrowed from someone else\'s chart. Build a life with a floor of rest under it, and everything above holds.',
];

export function dayDeep(weekday: number): DeepDetail {
  const t = DAY_TRAITS[weekday];
  return {
    title: `Born on ${t.day} — ${t.hebrew}`,
    subtitle: 'R. Yehoshua ben Levi, Talmud Shabbat 156a',
    sections: [
      { head: 'The doctrine', body: DAY_DOCTRINE },
      { head: `The ${t.day}-born, in full`, body: DAY_DEEP[weekday] },
      { head: 'Day versus hour', body: 'The same Talmudic page records the disagreement: R. Chanina answers that it is not the mazal of the DAY but the mazal of the HOUR that shapes a person — the planet ruling the hour of birth. The tradition kept both doctrines side by side, which is why this reading gives you both. Where they tension, the hour is usually read as the finer grain: the day is the landscape, the hour is the road you walk through it.' },
      { head: 'And the override', body: 'The sugya ends with "ein mazal l\'Yisrael" — the decree inclines, it does not compel. Every proof-story the Gemara brings shows the fate standing until an act of merit moves it: the bread given to a beggar, the charity done on a wedding night. The day describes your equipment. What you build with it is not on this page.' },
    ],
  };
}

const HOUR_DOCTRINE =
  'The planetary hours divide daylight (sunrise to sunset) into twelve equal parts, and the night into twelve more — so a summer "hour" is long and a winter one short. Each hour belongs to one of the seven classical planets in the fixed Chaldean order (Saturn, Jupiter, Mars, Sun, Venus, Mercury, Moon), cycling endlessly. The planet of a day\'s FIRST daylight hour rules the whole day — which is why Saturday belongs to Saturn, and why Saturn\'s Hebrew name is Shabbatai: the planet is named after the day, not the other way round. The Gemara itself uses this system (Eruvin 56a on the equinoxes; Shabbat 129b forbids bloodletting in Mars\'s even hours), and R. Chanina holds it is THIS — the mazal of your birth hour — that shapes character.';

const HOUR_DEEP: Record<string, string> = {
  Sun: 'The Sun-hour-born, in the Gemara\'s words, will "eat from his own and drink from his own, and his secrets are exposed; if he steals, he will not succeed." Read as equipment: radical self-sufficiency plus structural transparency. You cannot successfully hide, scheme, or freeload — the universe audits you instantly, which people around you slowly learn to trust. Careers with clean sight-lines (your work visibly yours) prosper; anything requiring a poker face costs you double. Your abundance comes from your own hands, and that is a feature: dependency arrangements always sour for you.',
  Venus: 'The Venus-hour-born is "rich and promiscuous" — the Gemara\'s blunt words, and it explains why: because he was born in the hour desire itself was ignited. Wealth and appetite share one channel in you: the same faculty that attracts money attracts everything else, indiscriminately, and it does not come with a built-in filter. So the work is not learning to want less — you cannot — but learning to want WELL: aim the magnet before it grabs. Money, beauty and affection arrive comparatively easily; keeping them depends entirely on what you pointed the wanting at.',
  Mercury: 'The Mercury-hour-born is "enlightened and wise, because Mercury is the Sun\'s scribe" — the recording angel of the sky. You are built to receive, order and transmit: learning fast, writing clean, reckoning exactly. The scribe\'s shadow is secondhandness — a life spent annotating other people\'s originals. The tradition\'s hint is in the title itself: the scribe sits next to the king. Put your pen in service of something that matters and the position is powerful; annotate trivia and the same gift wastes itself perfectly.',
  Moon: 'The Moon-hour-born "suffers evil, builds and demolishes, demolishes and builds; eats not from his own and drinks not from his own; and his secrets are hidden; if he steals, he succeeds." The whole reading is cycles: nothing in your life is linear, everything waxes and wanes, and identity itself renews monthly. "Eats not from his own" — your sustenance flows through others: partnerships, patrons, tides of circumstance — which is unnerving until you notice the flow has never actually stopped. You keep secrets the way the Sun-born cannot. Build for cycles: rest at the dark of your own moon instead of calling it failure.',
  Saturn: 'The Saturn-hour-born is one "whose plans come to naught" — and the Gemara immediately records the other reading: "plans made AGAINST him come to naught." Live with both. Your direct assaults on life tend to crumble — the quick scheme, the shortcut, the forced outcome. And yet what is aimed at you also crumbles; there is a strange protective slowness wrapped around your life. Everything real you build will be built the long way, and it will not fall. Shabbatai is the auditor: he cancels everything unsigned — including, eventually, your enemies\' plans.',
  Jupiter: 'The Jupiter-hour-born is a tzadkan — "righteous in charity," Rashi says. Born in the hour of Tzedek (righteousness itself), your abundance is real but constitutionally circulatory: it arrives in motion and leaves in motion, and attempts to dam it stagnate the whole stream. The practical reading: generosity is not your decoration, it is your revenue model — opportunities, allies and rescues arrive along the channels your giving dug. Hoarding reads to your chart like a clogged artery.',
  Mars: 'The Mars-hour-born is "a shedder of blood" — and Rav Ashi immediately answers: a bloodletter, a butcher, a mohel — or a thief. Same equipment, four destinies. This is the tradition\'s most explicit teaching on channeled force: the raw material is non-negotiable (heat, edge, the willingness to cut), but the profession of the force is entirely open. Give it a licensed craft — surgery of any kind: literal, financial, editorial — and it heals. Leave it idle and it starts cutting whatever is nearest, usually you.',
};

export function hourDeep(ruler: string, approx: string): DeepDetail {
  const ch = P_CHANNELS[ruler];
  return {
    title: `The hour of ${ch.hebrew} (${ruler})`,
    subtitle: 'R. Chanina — "the mazal of the hour," Shabbat 156a',
    sections: [
      { head: 'What a planetary hour is', body: HOUR_DOCTRINE },
      { head: 'Your hour, in full', body: HOUR_DEEP[ruler] ?? '' },
      { head: 'The channel it opens', body: `${ch.hebrew} carries ${ch.sefirah} — ${ch.life}. Being born in its hour means this channel was the sky's active voice at your first breath: whatever else the chart says, ${ch.sefirah} is your default frequency, the setting you return to when nothing forces another.` },
      { head: 'Precision note', body: `${approx} Planetary hours are unequal — daylight twelfths — so a birth near sunrise or sunset can sit within minutes of the previous or next hour. If your recorded birth time is rounded, read the neighboring hour too and notice which one you recognize.` },
    ],
  };
}

const SIMPLES_DOCTRINE =
  'Sefer Yetzirah assigns the twelve "simple" Hebrew letters to the twelve months, the twelve zodiac signs, and twelve human faculties — one letter binding each triple (GRA version 5:7–10). The month of your birth therefore carries three things at once: a mazal (the sign the month is anchored to — the Hebrew months are lunisolar but locked to the seasons, so this is the tropical zodiac), a letter (the sound through which, in this tradition, that slice of the world was formed), and a faculty — a specific human capacity. The faculty is read as the axis of tikkun for the month-born: the capacity in you that is at once gift, appetite and assignment.';

const FACULTY_MEANING: Record<string, string> = {
  speech: 'Speech formed Nisan\'s children: your power and your test is the word — what you say tends to happen, which is exactly as dangerous as it sounds.',
  thought: 'Thought (hirhur) is Iyar\'s faculty: the inner monologue is your workshop, and its hygiene — what you allow yourself to dwell on — is your actual spiritual practice.',
  motion: 'Motion is Sivan\'s faculty: you process by moving — walking, traveling, changing position. Stagnation is not rest for you; it is sensory deprivation.',
  sight: 'Sight is Tammuz\'s faculty — and Tammuz is the month the spies looked wrongly at the Land. Your tikkun is the aimed eye: what you choose to look at, you become.',
  hearing: 'Hearing is Av\'s faculty — the month both Temples burned, because of what people said and heard about each other. Your tikkun is the disciplined ear: what you agree to listen to enters you.',
  action: 'Action (ma\'aseh) is Elul\'s faculty — the month of return. Your tikkun runs through the hands: for you, repair is never a feeling, it is a deed done differently the next time.',
  coition: 'Tashmish — union, intimacy — is Tishri\'s faculty: the capacity to genuinely join with another. Your tikkun is the quality of your bonds: superficial connection starves you, real union — chosen, weighed, balanced like the month\'s scales — completes you.',
  smell: 'Scent is Cheshvan\'s faculty — the one sense the Sages say the soul enjoys and sin never corrupted. You read atmospheres before facts: trust the nose, it is your least deceivable instrument.',
  sleep: 'Sleep is Kislev\'s faculty — the long-night month of dreams and Chanukah lights. Your tikkun works in the dark: dreams, rest and the unconscious do real labor for you; deprive them and nothing else functions.',
  anger: 'Anger (rogez) is Tevet\'s faculty — the deep-winter month. The month-born are not condemned to rage; they are assigned it: heat that can freeze into grievance or be forged into standards. Your tikkun is anger with a purpose and an expiry date.',
  taste: 'Taste (le\'itah) is Shevat\'s faculty — the month of the trees\' new year, when sap moves unseen. Discernment by savor: you know quality on contact. The tikkun is patience — sap rises slowly, and so does your best judgment.',
  laughter: 'Laughter is Adar\'s faculty — the month joy is commanded to increase. Your tikkun is the redemptive joke: laughter that lifts the veil (Purim\'s whole method) rather than the laughter that keeps everything at a distance.',
};

const MONTH_CHARACTER: Record<string, string> = {
  Nisan: 'Nisan is liberation month — Pesach, the exodus, the year\'s first month by Torah count. Its children are initiators: freedom is the theme your life keeps returning to.',
  Iyar: 'Iyar is the counting month — every one of its days falls inside the Omer count, and the manna and the healing well both belong to it. Its children heal and refine by increments; nothing real in your life arrives all at once.',
  Sivan: 'Sivan is revelation month — Torah given at Sinai. Its children live for the moment understanding lands; teaching, learning and transmitting are the native currents.',
  Tamuz: 'Tammuz is the breach month — the walls of Jerusalem were broken in it. Its children live close to the crack in things: sensitivity that can spot every flaw, and the assignment to guard the eyes.',
  Av: 'Av is the month of destruction AND consolation — both Temples fell in it, and tradition says the redeemer is born in it. Its children carry big losses and bigger rebuilds; the low point of your story is never the end of it.',
  Elul: 'Elul is the month of return — "the King is in the field": the month when the distance between heaven and a person is shortest. Its children carry a built-in homing instinct: however far things drift, something in you always knows the way back.',
  Tishri: 'Tishri is the weighing month — Rosh Hashanah\'s judgment, Yom Kippur\'s cleansing, Sukkot\'s joy, all inside the scales of Moznayim. Its children are born jurists of their own lives: everything gets weighed, and your peace depends on the verdict being fair — especially to yourself.',
  Heshvan: 'Cheshvan is the only month with no holiday — the tradition calls it "bitter" and also says it is reserved: the month waiting for its festival. Its children do the unglamorous middle work of the world, and their reward arrives late and large.',
  Kislev: 'Kislev is the miracle month — Chanukah, lights against the longest nights. Its children trust the improbable, and the improbable notices: hope is not naivety in your chart, it is method.',
  Tevet: 'Tevet is deep winter — the siege of Jerusalem began in it. Its children are built for scarcity: endurance, thrift, the strength that shows when everything external is stripped. Comfort is nice; it is not what you are for.',
  Shevat: 'Shevat holds the new year of the trees — sap rising invisibly before any leaf shows. Its children grow in secret: long unseen preparations, then sudden visible bloom. Do not measure your progress by what shows.',
  Adar: 'Adar is doubled joy — "when Adar enters, joy increases," the month of Purim where the story flips inside out. Its children are lucky in reversals: what looks like the bad draw keeps turning out to be the plot device.',
};

export function monthDeep(heb: { formatted: string; month: string; table: { mazal: string; sign: string; letter: string; faculty: string; tribe: string } | null }): DeepDetail {
  const t = heb.table;
  const monthKey = heb.month === 'Adar I' || heb.month === 'Adar II' ? 'Adar' : heb.month;
  return {
    title: `${heb.formatted} — mazal ${t?.mazal ?? ''} (${t?.sign ?? ''})`,
    subtitle: 'Sefer Yetzirah 5:7–10 (GRA) — month, letter, faculty, banner',
    sections: [
      { head: 'The system', body: SIMPLES_DOCTRINE },
      { head: `${monthKey}, your month`, body: MONTH_CHARACTER[monthKey] ?? '' },
      { head: `The letter ${t?.letter ?? ''}`, body: t ? `Your month was formed, in Sefer Yetzirah's language, through the letter ${t.letter} — the sound is the month's signature. The letters are not decorations in this tradition; they are the instruments of formation ("He made them like a garden, carved them like a wall"). Being born under ${t.letter} places your life inside that letter's act of formation: the month's mazal (${t.mazal}, ${t.sign}) is the shape it draws in the sky.` : '' },
      { head: `The faculty: ${t?.faculty ?? ''}`, body: t ? (FACULTY_MEANING[t.faculty] ?? '') + ' In the tikkun reading, the month\'s faculty is where your refinement does its real work: master this one capacity and the rest of the chart cooperates; neglect it and every other channel pays a tax.' : '' },
      { head: `The banner of ${t?.tribe ?? ''}`, body: t ? `The twelve tribes camped under twelve banners, and the tradition (in the Arizal's ordering) marches them through the twelve months — your month travels under ${t.tribe}. The tribal banner is read as a communal dimension of the month: the kind of camp you naturally belong to, the flag your efforts instinctively gather under.` : '' },
    ],
  };
}

const PILLAR_DOCTRINE =
  'The Tree of Life stands on three pillars. The right pillar is mercy (Chokhmah, Chesed, Netzach) — expansion, giving, flow: in the planetary mapping, Tzedek/Jupiter and Nogah/Venus. The left pillar is severity (Binah, Gevurah, Hod) — limitation, judgment, form: Shabbatai/Saturn, Ma\'adim/Mars and Kochav/Mercury. The middle pillar is balance (Keter, Tiferet, Yesod, Malkhut) — Chamah/Sun and Levanah/Moon. Kabbalah\'s central mechanical insight is that neither side is good or evil: chesed without gevurah floods (light with no vessel shatters it — the tradition\'s own image for the breaking of the vessels), and gevurah without chesed strangles. Every working system — a soul, a family, a market — is a negotiation between the two, held by the middle.';

export function treeDeep(tree: { mercy: number; severity: number; middle: number; reading: string; byPillar?: Record<'mercy' | 'severity' | 'middle', PillarPlanet[]> }): DeepDetail {
  const total = tree.mercy + tree.severity + tree.middle;
  const pct = (v: number) => Math.round((v / total) * 100);
  const weightsLine = tree.byPillar
    ? ` Your actual numbers — structure: ${tree.byPillar.severity.map(p => `${p.planet} ${p.weight}`).join(', ')}; middle: ${tree.byPillar.middle.map(p => `${p.planet} ${p.weight}`).join(', ')}; giving: ${tree.byPillar.mercy.map(p => `${p.planet} ${p.weight}`).join(', ')}.`
    : '';
  return {
    title: 'The balance of your tree',
    subtitle: `Severity ${pct(tree.severity)}% · Middle ${pct(tree.middle)}% · Mercy ${pct(tree.mercy)}%`,
    sections: [
      { head: 'The three pillars', body: PILLAR_DOCTRINE },
      { head: 'How your numbers are made', body: `Simple arithmetic: each of your seven classical planets scores 1 point, plus half a point for every aspect it makes in your natal chart — a planet woven into many aspects carries more of your chart's traffic than an unaspected one. The points are summed by pillar.${weightsLine} This measures where your chart's ENERGY lives, not where its virtue lives: a heavy severity pillar does not mean harshness, it means the load-bearing walls of your personality are made of structure, discernment and boundaries.` },
      { head: 'Your configuration', body: tree.reading },
      { head: 'Working with it', body: 'The tradition\'s advice is always the same shape: feed the light side of your heavy pillar and borrow the light of the other. Heavy severity: your discipline is the gift — the practice is scheduled, deliberate chesed (give before it is deserved; the Gemara\'s tzedakah stories are the manual). Heavy mercy: your generosity is the gift — the practice is chosen limits (the vessel is what lets the light land). Middle-heavy: you are the beam of your own scale — your practice is honesty about which pan is quietly winning this year.' },
    ],
  };
}

const WORLDS_DOCTRINE =
  'Kabbalah describes four descending worlds — Atzilut (Emanation: pure divine intention), Beriah (Creation: the world of the Throne, where mind and heart first separate from the source), Yetzirah (Formation: the world of the angels, pattern and relation), and Assiyah (Action: the made, physical world). Everything that exists passes through all four on its way to being real: an idea (Atzilut) is felt and conceived (Beriah), designed and related (Yetzirah), and finally built (Assiyah). The common practice maps the four elements onto the four worlds — Fire to Atzilut, Water to Beriah, Air to Yetzirah, Earth to Assiyah — so an element count over your seven classical planets (luminaries doubled, as the two lights of the chart) shows WHERE IN THE CHAIN OF MAKING your chart naturally lives.';

export function worldsDeep(worlds: { counts: Record<string, number>; dominants: string[]; reading: string }): DeepDetail {
  return {
    title: 'Your world of the four',
    subtitle: worlds.dominants.length > 1 ? `Between ${worlds.dominants.join(' and ')}` : `${worlds.dominants[0]} dominant`,
    sections: [
      { head: 'The four worlds', body: WORLDS_DOCTRINE },
      { head: 'Your distribution', body: `Fire ${worlds.counts.Fire} · Earth ${worlds.counts.Earth} · Air ${worlds.counts.Air} · Water ${worlds.counts.Water}. ${worlds.reading}` },
      { head: 'How to use this', body: 'Your dominant world is where work feels frictionless — start everything there, it is your on-ramp. Your empty or weakest world is where projects go to stall: do not moralize it, STAFF it. The tradition\'s model is the four who entered the orchard (pardes) — the four worlds are meant to be traversed, not lived in singly. A chart heavy in the middle worlds (Beriah/Yetzirah) conceives and connects beautifully and must deliberately contract partnerships, deadlines and physical rituals to reach Assiyah — the finished, standing thing. That contract is not a weakness; it is your chart\'s known missing tool, named in advance.' },
    ],
  };
}
