// ═══════════════════════════════════════════════════════════════════════════
// ASTRO-EXPLAIN — plain-language interpretation library for transit aspects
// and financial-house transits. Written for someone who has never opened an
// astrology book, with the technical facts kept alongside for detail.
//
// Pair-aware: an interpretation always uses BOTH ends of the aspect (the
// transiting planet AND the natal point). The old per-(planet,type) fallback
// produced identical text for different aspects — the tell the user caught.
// ═══════════════════════════════════════════════════════════════════════════

export const PLANET_ENERGY: Record<string, { brings: string; money: string }> = {
  Sun: { brings: 'vitality, visibility and confidence', money: 'draws attention and conviction to whatever it touches — decisions feel personal' },
  Moon: { brings: 'moods, instincts and the public mood', money: 'moves sentiment fast; crowds feel before they think' },
  Mercury: { brings: 'information, deals and decisions', money: 'rules orders, contracts, news and the speed of trades' },
  Venus: { brings: 'attraction, pleasure and money flow', money: 'governs value itself — what people want and will pay for' },
  Mars: { brings: 'drive, urgency and friction', money: 'accelerates action and risk-taking; fuels rallies and fights alike' },
  Jupiter: { brings: 'expansion, optimism and luck', money: 'inflates whatever it touches — opportunity and overconfidence both' },
  Saturn: { brings: 'pressure, limits and discipline', money: 'contracts and tests positions; rewards patience, punishes shortcuts' },
  Uranus: { brings: 'surprise, disruption and freedom', money: 'delivers the unexpected — breakouts, breakdowns, sudden reversals' },
  Neptune: { brings: 'imagination, fog and idealism', money: 'blurs the line between vision and illusion — narratives over numbers' },
  Pluto: { brings: 'intensity, power and deep change', money: 'works in the dark — accumulation, liquidation, and regime change' },
};

export const NATAL_POINT_MEANS: Record<string, string> = {
  Sun: 'the core identity of the chart — its basic character and vitality',
  Moon: 'the chart’s emotional wiring — how it (and its crowd) feels and reacts',
  Mercury: 'the chart’s voice and mind — communication, data, and dealmaking',
  Venus: 'the chart’s magnet for value — what it attracts and what it’s worth to others',
  Mars: 'the chart’s engine — how it acts, fights and takes risk',
  Jupiter: 'the chart’s growth principle — where luck and expansion live',
  Saturn: 'the chart’s backbone — structure, limits and long-term staying power',
  Uranus: 'the chart’s wild streak — where it breaks rules and surprises',
  Neptune: 'the chart’s dream — its story, myth and blind spots',
  Pluto: 'the chart’s deep power — transformation, leverage and survival instinct',
};

export const ASPECT_HOW: Record<string, { label: string; how: string; feel: 'easy' | 'hard' | 'blend' }> = {
  Conjunction: { label: 'conjunction (0°)', how: 'the two energies stand in the same spot and fuse into one amplified force — powerful, and it takes the character of the planets involved', feel: 'blend' },
  Sextile: { label: 'sextile (60°)', how: 'the energies cooperate when invited — an open door that rewards action but won’t force itself', feel: 'easy' },
  Square: { label: 'square (90°)', how: 'the energies collide at cross-purposes — friction, tension, and the pressure to act, often clumsily', feel: 'hard' },
  Trine: { label: 'trine (120°)', how: 'the energies flow into each other effortlessly — things click without being pushed', feel: 'easy' },
  Opposition: { label: 'opposition (180°)', how: 'the energies face off from opposite ends — a tug-of-war that demands balance between two agendas', feel: 'hard' },
};

// Mean daily motion in degrees. Used to turn an orb into a real time window —
// a natal point never moves, so the transiting planet's own speed IS the
// closing speed of the aspect.
export const PLANET_SPEED: Record<string, number> = {
  Moon: 13.2, Mercury: 1.2, Venus: 1.2, Sun: 0.986, Mars: 0.52,
  Jupiter: 0.083, Saturn: 0.034, Uranus: 0.012, Neptune: 0.006, Pluto: 0.004,
};

/** How long a planet's aspects last, in words a non-astrologer can use. */
export const PLANET_TEMPO: Record<string, string> = {
  Moon: 'The Moon is the fastest body in the chart — its aspects last a few hours and repeat every month. Treat this as intraday mood, not a trend.',
  Mercury: 'Mercury aspects last two to three days and recur several times a year. Short news-and-decisions windows.',
  Venus: 'Venus aspects last two to four days. Short windows around value, appetite and what people are willing to pay.',
  Sun: 'Sun aspects last about three to five days and come back at the same time each year. A brief, personal spotlight.',
  Mars: 'Mars aspects last roughly a week, twice a year. Short bursts of urgency and friction.',
  Jupiter: 'Jupiter aspects last several weeks and, if Jupiter turns retrograde, come back for a second and third pass over the same months. Expansion themes that build.',
  Saturn: 'Saturn aspects last one to three months and usually hit three times across a year because of retrograde motion — pressure, then a review, then the final verdict.',
  Uranus: 'Uranus aspects run for months and repeat over one to two years. The shocks arrive in bursts inside a long window.',
  Neptune: 'Neptune aspects run for a year or more with multiple passes. Slow-moving fog — a whole chapter, not an event.',
  Pluto: 'Pluto aspects run for one to three years with several passes. This is a structural, once-in-a-lifetime rewrite of that part of the chart.',
};

/**
 * Turn an orb into a plain-language timing window. Direction (applying vs
 * separating) is not claimed — the engine ships an unsigned orb — so this
 * gives the honest ± window around exact.
 */
export function transitWindow(planet: string, orb: number): { days: number; text: string } {
  const speed = PLANET_SPEED[planet] ?? 1;
  const days = orb / speed;
  const fmt = (d: number) =>
    d < 0.5 ? 'a few hours' :
    d < 1.5 ? 'about a day' :
    d < 45 ? `about ${Math.round(d)} days` :
    d < 400 ? `about ${Math.round(d / 30)} months` :
    `about ${(d / 365).toFixed(1)} years`;
  return {
    days,
    text: `At ${orb.toFixed(1)}° from exact and moving at ${planet}'s pace, this aspect sits ${fmt(days)} away from its peak — either just before or just after it, depending on which way ${planet} is travelling.`,
  };
}

export function orbStrength(orb: number): { label: string; pct: number } {
  if (orb <= 1) return { label: 'Exact — at full strength', pct: 100 };
  if (orb <= 2.5) return { label: 'Very strong', pct: 82 };
  if (orb <= 4) return { label: 'Strong', pct: 62 };
  if (orb <= 6) return { label: 'Moderate', pct: 42 };
  return { label: 'Mild — fading in/out', pct: 25 };
}

/** Short, pair-aware one-liner for the aspect cards. */
export function shortAspectMeaning(transitPlanet: string, type: string, natalPoint: string): string {
  const t = PLANET_ENERGY[transitPlanet];
  const n = NATAL_POINT_MEANS[natalPoint];
  const a = ASPECT_HOW[type];
  if (!t || !n || !a) return `${transitPlanet} ${type.toLowerCase()} natal ${natalPoint}.`;
  const verb = a.feel === 'easy' ? 'supports' : a.feel === 'hard' ? 'pressures' : 'merges with';
  return `${transitPlanet}’s ${t.brings} ${verb} ${n.split(' — ')[0]}.`;
}

export interface DetailSection { head: string; body: string }
export interface AspectDetail {
  title: string;
  subtitle: string;
  strength: { label: string; pct: number };
  sections: DetailSection[];
}

/** Full plain-language interpretation of one specific transit aspect. */
export function aspectDetail(
  transitPlanet: string,
  type: string,
  natalPoint: string,
  orb: number,
  subject: string,          // 'you' for the personal chart, else the asset name
  isPersonal: boolean
): AspectDetail {
  const t = PLANET_ENERGY[transitPlanet];
  const n = NATAL_POINT_MEANS[natalPoint];
  const a = ASPECT_HOW[type];
  const s = orbStrength(orb);
  const whose = isPersonal ? 'your' : `${subject}’s`;
  const feelWord = a?.feel === 'easy' ? 'a supportive' : a?.feel === 'hard' ? 'a challenging' : 'an intense';

  const sections: DetailSection[] = [
    {
      head: 'What is happening',
      body: `${transitPlanet} — the planet of ${t?.brings ?? '…'} — is moving through the sky right now and has formed a ${a?.label ?? type} with ${whose} natal ${natalPoint}. A natal planet is where that planet stood at ${isPersonal ? 'your birth' : `${subject}’s creation`}; it never moves, and it represents ${n ?? 'a core part of the chart'}. ${a?.how ? 'In this aspect, ' + a.how + '.' : ''}`,
    },
    {
      head: isPersonal ? 'What it means for you' : `What it means for ${subject}`,
      body: a?.feel === 'easy'
        ? `This is ${feelWord} influence: ${transitPlanet}’s energy (${t?.money ?? ''}) works WITH ${whose} ${natalPoint.toLowerCase()} side instead of against it. Windows like this favor initiative — what is started tends to run smoother than usual.`
        : a?.feel === 'hard'
          ? `This is ${feelWord} influence: ${transitPlanet} (${t?.money ?? ''}) pushes against ${whose} ${natalPoint.toLowerCase()} side. Expect friction in that area — decisions feel forced, timing feels off. The pressure is temporary; it passes as the orb widens.`
          : `This is ${feelWord} influence: ${transitPlanet} (${t?.money ?? ''}) fuses directly with ${whose} ${natalPoint.toLowerCase()} side. Everything in that area is amplified — the good and the bad. Direction depends on what ${isPersonal ? 'you do' : 'the market does'} with the extra voltage.`,
    },
    {
      head: 'How strong is it right now',
      body: `The "orb" is how far the aspect is from mathematically exact — this one is ${orb.toFixed(1)}° away, which makes it ${s.label.toLowerCase()}. The closer to 0°, the louder the effect; past ~6° it fades out.`,
    },
    {
      head: 'What happens next',
      body: `${transitWindow(transitPlanet, orb).text} ${PLANET_TEMPO[transitPlanet] ?? ''} ${
        a?.feel === 'hard'
          ? `As it closes on exact the friction peaks; once ${transitPlanet} moves past, the pressure drains away and whatever was strained returns to normal.`
          : a?.feel === 'easy'
            ? `The support is strongest at exact and fades afterwards, so this is the window to use rather than wait out.`
            : `The fusion is loudest at exact. Whatever gets set in motion during this window tends to keep running after ${transitPlanet} moves on.`
      }`,
    },
    {
      head: 'The astrology (for the curious)',
      body: `Transiting ${transitPlanet} ${type.toLowerCase()} natal ${natalPoint}, orb ${orb.toFixed(1)}°. Computed from live planetary positions against the fixed birth chart.`,
    },
  ];

  return {
    title: `${transitPlanet} ${type} natal ${natalPoint}`,
    subtitle: `${a?.label ?? type} · orb ${orb.toFixed(1)}°`,
    strength: s,
    sections,
  };
}

// ── Financial houses ────────────────────────────────────────────────────────
export const WHAT_IS_A_HOUSE =
  'A birth chart is divided into 12 "houses" — 12 slices of the sky, each ruling one area of life. When a planet travels through a house, it brings its energy to that area for a while. Three houses rule money, which is why they get special attention here.';

export const FINANCIAL_HOUSE_DEEP: Record<number, { name: string; short: string; deep: string; forTrading: string }> = {
  2: {
    name: 'Second House',
    short: 'personal money, possessions, self-worth',
    deep: 'The 2nd house is the chart’s wallet: income, savings, possessions, and the sense of what things (and the chart itself) are worth. Planets passing through here color how money is earned, held and valued.',
    forTrading: 'Transits here affect direct holdings and cash — benefic visitors (Venus, Jupiter) often mark appreciation or easier inflows; harsh ones (Mars, Saturn) mark expenses, tight liquidity or discipline being tested.',
  },
  8: {
    name: 'Eighth House',
    short: 'shared money, debt, leverage, transformation',
    deep: 'The 8th house is other people’s money: loans, debt, taxes, inheritance, joint ventures — and in trading, leverage and liquidations. It is also the house of deep transformation: things end here so something else can begin.',
    forTrading: 'Transits here move the leveraged side of the market — margin, funding, forced selling. Heavy visitors (Saturn, Pluto) can mark deleveraging; electric ones (Uranus) sudden liquidation cascades; benefics ease credit and refinancing.',
  },
  11: {
    name: 'Eleventh House',
    short: 'gains, profits, community, hopes',
    deep: 'The 11th house is the house of gains: profits from ventures, windfalls, and the crowds and networks that bring them. It also rules hopes and long-term wishes — what the chart is reaching for.',
    forTrading: 'Transits here touch realized profits and the community around an asset. Benefics often coincide with profit-taking windows and growing adoption; malefics with disappointing exits or a cooling crowd.',
  },
};

export interface HouseDetail {
  title: string;
  subtitle: string;
  sections: DetailSection[];
}

export function planetInHouseDetail(
  planet: string,
  houseNum: number,
  currentSign: string,
  subject: string,
  isPersonal: boolean
): HouseDetail {
  const h = FINANCIAL_HOUSE_DEEP[houseNum];
  const p = PLANET_ENERGY[planet];
  const whose = isPersonal ? 'your' : `${subject}’s`;
  return {
    title: `${planet} in ${whose} ${h?.name ?? houseNum + 'th house'}`,
    subtitle: `currently in ${currentSign}`,
    sections: [
      { head: 'What is a house?', body: WHAT_IS_A_HOUSE },
      { head: `${whose[0].toUpperCase() + whose.slice(1)} ${h?.name ?? 'house'}`, body: h?.deep ?? '' },
      {
        head: `What ${planet} does here`,
        body: `${planet} brings ${p?.brings ?? '…'}. In money terms it ${p?.money ?? '…'}. Passing through the ${h?.name?.toLowerCase() ?? 'house'}, that energy lands squarely on ${h?.short ?? 'this life area'} — for as long as the transit lasts (fast planets: days; slow planets: months to years).`,
      },
      { head: 'For trading', body: h?.forTrading ?? '' },
    ],
  };
}

export function houseOverviewDetail(houseNum: number, subject: string, isPersonal: boolean): HouseDetail {
  const h = FINANCIAL_HOUSE_DEEP[houseNum];
  const whose = isPersonal ? 'your' : `${subject}’s`;
  return {
    title: `${h?.name ?? houseNum + 'th house'} — ${h?.short ?? ''}`,
    subtitle: isPersonal ? 'in your birth chart' : `in ${subject}’s chart`,
    sections: [
      { head: 'What is a house?', body: WHAT_IS_A_HOUSE },
      { head: 'This house', body: h?.deep ?? '' },
      { head: 'For trading', body: h?.forTrading ?? '' },
      { head: 'Reading it', body: `Watch which planets pass through ${whose} ${h?.name?.toLowerCase() ?? 'house'} and how gentle or harsh they are — that is the weather over this money area right now. An empty house just means quiet: nothing activating it at the moment.` },
    ],
  };
}

// ── Natal financial-house reading ───────────────────────────────────────────
// The sign on a house cusp describes the STYLE of that money area; planets
// sitting inside describe the FORCES acting on it. Together they make a
// specific reading instead of the generic house blurb.

export const SIGN_MONEY: Record<string, { style: string; strength: string; risk: string }> = {
  Aries: {
    style: 'fast, first-mover and impatient — money is made by moving before everyone else',
    strength: 'decisiveness; no hesitation at the entry',
    risk: 'jumping in early and getting bored before the position pays',
  },
  Taurus: {
    style: 'slow, physical and accumulative — money is made by holding real things and refusing to sell',
    strength: 'staying power; the ability to sit through drawdowns',
    risk: 'holding past the top out of pure stubbornness',
  },
  Gemini: {
    style: 'diversified and information-driven — money is made from many small streams and knowing things first',
    strength: 'adaptability and deal flow',
    risk: 'spreading too thin and trading the headline instead of the position',
  },
  Cancer: {
    style: 'protective and cyclical — money is a security blanket, saved in waves and guarded closely',
    strength: 'instinct for when to hoard and when to spend',
    risk: 'emotional decisions; selling out of fear at the exact wrong moment',
  },
  Leo: {
    style: 'bold and visible — money is made in big, public bets and spent where it can be seen',
    strength: 'conviction size; the willingness to bet properly when right',
    risk: 'ego-sizing — refusing to cut because being wrong publicly stings',
  },
  Virgo: {
    style: 'analytical and incremental — money is made by optimising, measuring and cutting waste',
    strength: 'risk management and record-keeping',
    risk: 'over-analysing into paralysis and missing the trade entirely',
  },
  Libra: {
    style: 'partnership-based and balanced — money comes through other people, deals and fair splits',
    strength: 'negotiation and knowing what things are actually worth',
    risk: 'indecision, and letting a partner set the terms',
  },
  Scorpio: {
    style: 'leveraged and strategic — money is made in the dark, through other people\'s capital and asymmetric bets',
    strength: 'nerve under extreme pressure; comfort with leverage and crisis',
    risk: 'obsession and over-leverage; one blow-up erases years',
  },
  Sagittarius: {
    style: 'expansive and optimistic — money is made by betting on growth, foreign markets and big ideas',
    strength: 'seeing the large trend before the detail people do',
    risk: 'overextension; the position is always slightly too big',
  },
  Capricorn: {
    style: 'structured and long-horizon — money is built slowly through discipline, reputation and compounding',
    strength: 'patience and an unusually strong tolerance for delayed reward',
    risk: 'scarcity thinking; being so cautious that upside is left untouched',
  },
  Aquarius: {
    style: 'unconventional and networked — money comes from new technology, crowds and things nobody else rates yet',
    strength: 'early positioning in things that later become obvious',
    risk: 'sudden reversals, and being right several years too soon',
  },
  Pisces: {
    style: 'fluid and intuitive — money arrives and leaves without a clear ledger, often through vision rather than plan',
    strength: 'reading sentiment and narrative before it prices in',
    risk: 'poor boundaries with money; illusions, scams and vague accounting',
  },
};

const HOUSE_ARENA: Record<number, string> = {
  2: 'earning, saving and what you personally own',
  8: 'debt, leverage, taxes and money that belongs to other people',
  11: 'profits, payouts and what you gain through networks and crowds',
};

export const NATAL_PLANET_IN_MONEY_HOUSE: Record<string, Record<number, string>> = {
  Sun: {
    2: 'Identity and income are tied together — you measure yourself partly by what you earn, and money tends to arrive through being visibly, personally yourself.',
    8: 'Your sense of self is forged through financial crises and recoveries. Leverage, other people\'s money and high-stakes situations are where you find out who you are.',
    11: 'You shine through groups. Profits arrive via networks, audiences and the people who gather around what you do.',
  },
  Moon: {
    2: 'Your income moves in cycles and your mood tracks your balance. Security is emotional before it is numerical — you need a cushion more than most people do.',
    8: 'You feel other people\'s financial pressure in your body. Debt and shared money carry real emotional weight, and you sense liquidity shifts before you can explain them.',
    11: 'Your gains come in waves and are tied to the crowd\'s mood. You profit when you are emotionally in sync with the group.',
  },
  Mercury: {
    2: 'You earn through your mind and your mouth — writing, dealing, trading, teaching. Multiple income streams suit you better than one salary.',
    8: 'You are good at the fine print: taxes, debt structures, terms. Research is your edge in leveraged situations.',
    11: 'Profits come through communication and connection — the network you talk to is the network that pays you.',
  },
  Venus: {
    2: 'One of the strongest money placements. Value attaches to you easily; you know what things are worth and people are willing to pay you. Comfort spending is the leak.',
    8: 'Money flows in through partners, joint accounts and other people\'s resources. Credit tends to be available to you — which is both the gift and the trap.',
    11: 'Gains arrive pleasantly and socially. Friends, audiences and alliances turn into money.',
  },
  Mars: {
    2: 'You earn aggressively and spend the same way. Income comes from effort and competition, and it arrives in bursts rather than a steady drip.',
    8: 'A natural with leverage — and the placement most likely to over-use it. Big risk appetite around borrowed money; the discipline has to be imposed from outside.',
    11: 'You fight for your profits and win them through drive. Conflict inside groups is a recurring cost of the gains.',
  },
  Jupiter: {
    2: 'The classic abundance placement — money finds its way to you, and usually more of it than expected. The flip side is that it goes out just as easily.',
    8: 'Luck with other people\'s money: credit, inheritance, investors, favourable terms. Also the placement most prone to over-leverage, because it keeps working until it doesn\'t.',
    11: 'Outsized gains through networks and big-picture bets. Your upside comes from the crowd being right with you.',
  },
  Saturn: {
    2: 'Money is earned the hard way and early life often feels tight — but this is a builder\'s placement. What you accumulate after your thirties tends to stay accumulated.',
    8: 'Serious about debt and leverage, often to the point of fear. You are conservative with borrowed money, which costs upside and saves you from ruin.',
    11: 'Profits are slow and earned through reputation. Fewer, more durable allies rather than a large crowd.',
  },
  Uranus: {
    2: 'Income is irregular by design — freelance, equity, crypto, something unconventional. Steady salaries never quite fit, and the swings are structural, not a phase.',
    8: 'Sudden shifts in leveraged positions: unexpected credit, unexpected margin calls, windfalls out of nowhere. Volatility around other people\'s money is the norm here.',
    11: 'Gains arrive through technology and unconventional crowds, and they arrive suddenly rather than gradually.',
  },
  Neptune: {
    2: 'Money is vague — hard to track, hard to hold. Real gifts around intuition and value, real vulnerability to being deceived. Boring accounting is the fix.',
    8: 'Blurred boundaries around shared money and debt. Powerful instinct for market sentiment, matched by a blind spot for the terms you actually signed.',
    11: 'Profits come through vision, art and idealistic groups — but expectations of what the crowd will deliver run high.',
  },
  Pluto: {
    2: 'Your relationship with money is intense and gets rebuilt from scratch at least once. Extremes of having and not having; enormous capacity to regenerate wealth.',
    8: 'The most powerful placement in this house. Deep instinct for leverage, crisis and power dynamics around money — and a lifetime of transformation through them.',
    11: 'Profits arrive through power inside a group. Alliances are intense, and they end completely rather than fading.',
  },
};

export interface FinancialHouseReading {
  headline: string;
  /** Core reading shown inline on the card. */
  sections: DetailSection[];
  /** Extra context revealed only in the click-through modal. */
  deepSections: DetailSection[];
}

/** A specific, non-generic reading of one financial house in a natal chart. */
export function financialHouseReading(
  houseNum: number,
  sign: string,
  planets: { name: string; symbol: string }[],
  isPersonal: boolean,
  subject: string
): FinancialHouseReading {
  const h = FINANCIAL_HOUSE_DEEP[houseNum];
  const s = SIGN_MONEY[sign];
  const arena = HOUSE_ARENA[houseNum] ?? 'this money area';
  const whose = isPersonal ? 'your' : `${subject}'s`;
  const you = isPersonal ? 'you' : subject;

  const sections: DetailSection[] = [
    {
      head: `${sign} rules this house — the style`,
      body: s
        ? `With ${sign} on the cusp, ${whose} approach to ${arena} is ${s.style}. The built-in advantage is ${s.strength}. The built-in leak is ${s.risk}.`
        : `${sign} sets the tone for ${arena}.`,
    },
  ];

  if (planets.length === 0) {
    sections.push({
      head: 'No natal planets here',
      body: `An empty house is not a bad house — it means this area runs on default settings rather than being a lifelong theme. ${
        isPersonal ? 'Your' : `${subject}'s`
      } activity here is driven by transits passing through rather than by anything permanently installed. Read the ${sign} style above as the baseline, and watch the live transits for the weather.`,
    });
  } else {
    for (const p of planets) {
      const line = NATAL_PLANET_IN_MONEY_HOUSE[p.name]?.[houseNum];
      if (line) sections.push({ head: `${p.symbol} ${p.name} sits here`, body: line });
    }
    sections.push({
      head: 'Putting it together',
      body: `${planets.map(p => p.name).join(' and ')} ${
        planets.length > 1 ? 'both operate' : 'operates'
      } through a ${sign} filter here, so ${
        s ? s.style.split(' — ')[0] : sign.toLowerCase()
      } is the mode ${you} default${isPersonal ? '' : 's'} to around ${arena}. This is a permanent feature of the chart — transits turn the volume up and down on it, but they never change the wiring.`,
    });
  }

  // Kept out of `sections` so the inline card stays scannable — the modal adds
  // these on click, which is what makes clicking worth doing.
  const deepSections: DetailSection[] = [
    { head: 'First — what is a house?', body: WHAT_IS_A_HOUSE },
    { head: 'What this house governs', body: h?.deep ?? '' },
    { head: 'For trading', body: h?.forTrading ?? '' },
    {
      head: 'How to actually use this',
      body: `The sign and the planets above are fixed — they are the permanent wiring of ${
        isPersonal ? 'your' : `${subject}'s`
      } ${arena}. What changes is which planets are transiting through this house right now. Read this page for the wiring, then read the live transits for the weather: a hard transit through a house that is already tightly wired (Saturn, Capricorn) lands very differently from the same transit through a loose one (Jupiter, Sagittarius).`,
    },
  ];

  return {
    headline: s
      ? `${sign} on the ${h?.name?.toLowerCase() ?? 'house'} cusp — ${s.style.split(' — ')[0]}.`
      : h?.short ?? '',
    sections,
    deepSections,
  };
}

// ── Retrogrades ─────────────────────────────────────────────────────────────
export const WHAT_IS_RETROGRADE =
  'No planet actually moves backwards. Retrograde is an optical effect: Earth and the other planet are on different orbits at different speeds, and when one overtakes the other the outer body appears to slide backwards against the stars for a while — the same way a slower car seems to roll backwards when you pass it. Astrologically the planet keeps its meaning but turns it inward: under review, delayed, or replayed rather than pushed forward. The days around the turn (the "station"), when the planet appears to stop, are when markets react most — not the middle of the retrograde.';

export const RETRO_MARKET: Record<string, { rx: string; direct: string; cadence: string }> = {
  Mercury: {
    cadence: 'Three or four times a year, about three weeks each.',
    rx: 'Mercury rules orders, contracts, data and the wires between them, so this is the admin failure window: bad fills, exchange outages, mispriced quotes, deals renegotiated after they were agreed. It is not a bearish signal and never has been. What it reliably does is thin volume, widen chop and make breakouts fail more often than usual — range behaviour rather than trend behaviour.',
    direct: 'Normal operation. Information flows, deals close, and price responds to news the usual way. The week after the direct station is when the backlog clears — postponed announcements land and whatever range built during the retrograde tends to resolve.',
  },
  Venus: {
    cadence: 'About every 18 months, roughly six weeks.',
    rx: 'The retrograde with the most convincing historical price signature. Venus rules value itself — what something is worth to other people. Retrograde, the market re-prices: what was bid up on desire gets marked back to fundamentals. Tops in overextended, sentiment-driven assets cluster in this window, and old positions come back for a second look.',
    direct: 'Value moves forward again. Appetite returns, and what got marked down during the retrograde usually finds its buyers.',
  },
  Mars: {
    cadence: 'About every two years, for two to two and a half months.',
    rx: 'Mars is the engine — aggression, urgency, the willingness to take the other side of a trade. Retrograde, that drive turns inward and gets frustrated. Rallies lose their push, breakouts stall out, and sellers become more effective than buyers. This is the retrograde associated with grinding, energy-less drawdowns rather than violent crashes.',
    direct: 'Force points forward again. A move that was stalling usually resolves in the direction it was already leaning within a couple of weeks of the station.',
  },
  Jupiter: {
    cadence: 'About four months every year.',
    rx: 'Common enough to be closer to background than event — treat it as a brake, not a stop. Growth narratives get questioned and the easy-money bid weakens without actually reversing. Expansion slows rather than turning into contraction.',
    direct: 'Expansion resumes. Risk appetite and the growth trade breathe more easily.',
  },
  Saturn: {
    cadence: 'About four and a half months every year.',
    rx: 'The review phase of whatever structure Saturn is building — debt, regulation, discipline. Enforcement softens and deadlines slip during the retrograde, which reads as relief. The pressure comes back harder at the direct station. Watch the station, not the retrograde.',
    direct: 'The verdict. Consequences deferred during the retrograde land here — this is where regulatory and credit pressure actually bites.',
  },
  Uranus: {
    cadence: 'About five months every year.',
    rx: 'Direct Uranus delivers the outward shock: the breakout, the surprise announcement. Retrograde, the instability builds internally instead — pressure accumulates without yet showing in price. The discharge tends to come near the direct station.',
    direct: 'Shocks become external and visible. Gaps, breakouts and sudden reversals are more likely than usual.',
  },
  Neptune: {
    cadence: 'About five months every year.',
    rx: 'The fog thinning. Direct Neptune inflates narrative and lets stories run ahead of numbers; retrograde, the illusion gets seen through. Overvalued stories deflate, frauds surface, and the gap between the pitch and the balance sheet becomes visible.',
    direct: 'Narrative regains power over numbers. Good for story-driven assets, dangerous for anyone skipping due diligence.',
  },
  Pluto: {
    cadence: 'Nearly half of every year.',
    rx: 'The slowest and least tradeable on its own — the transformation runs either way. Retrograde tends to mark power being accumulated and consolidated out of sight.',
    direct: 'The restructuring becomes public. Liquidations, takeovers and regime change surface in price.',
  },
};

export function retrogradeDetail(planet: string, isRetrograde: boolean): HouseDetail {
  const r = RETRO_MARKET[planet];
  return {
    title: `${planet} — ${isRetrograde ? 'Retrograde' : 'Direct'}`,
    subtitle: r?.cadence ?? '',
    sections: [
      { head: 'What retrograde actually is', body: WHAT_IS_RETROGRADE },
      {
        head: isRetrograde ? `${planet} retrograde in markets` : `${planet} direct in markets`,
        body: (isRetrograde ? r?.rx : r?.direct) ?? '',
      },
      {
        head: isRetrograde ? 'What direct motion looks like' : 'What happens when it turns retrograde',
        body: (isRetrograde ? r?.direct : r?.rx) ?? '',
      },
      {
        head: 'Reading it honestly',
        body: 'A retrograde on its own is weather, not a trade. It shifts the character of price action — trend versus chop, follow-through versus failure — but it does not set direction by itself. Direction comes from the transits hitting the specific asset\'s natal chart. Use this as context for how a signal is likely to behave, not as the signal.',
      },
    ],
  };
}

// ── Bradley Siderograph ─────────────────────────────────────────────────────
export function bradleyDetail(value: number, trend: string, nextTurn?: { type: string; daysAway: number }): HouseDetail {
  const t = trend.toUpperCase();
  const rising = t.includes('RIS');
  return {
    title: 'Bradley Siderograph',
    subtitle: `Value ${value.toFixed(1)} · ${trend}${nextTurn ? ` · next ${nextTurn.type.toLowerCase()} in ${nextTurn.daysAway} day${nextTurn.daysAway === 1 ? '' : 's'}` : ''}`,
    sections: [
      {
        head: 'What it is',
        body: 'A model built by Donald Bradley in 1948 for his book Stock Market Prediction. It assigns a numeric weight to every major planetary aspect forming on a given day, adds a long-term and a middle-term component, and plots the sum as a continuous curve across the year. It is one of the oldest quantified financial-astrology tools still in use.',
      },
      {
        head: 'The one rule people get wrong',
        body: 'The siderograph forecasts the TIMING of turning points, not their direction and not their size. Bradley said so himself. A peak in the curve marks a date when the market is likely to change direction — it does not mean price will be high. Reading the curve as if it were a price forecast is the single most common misuse.',
      },
      {
        head: 'What it is saying right now',
        body: `The curve reads ${value.toFixed(1)} and is ${rising ? 'rising' : t.includes('FALL') ? 'falling' : 'flat'}. ${
          rising
            ? 'Rising means the aspect load is building toward a turning date — tension accumulating, not a direction to trade.'
            : t.includes('FALL')
              ? 'Falling means the aspect load is unwinding after a turn — pressure releasing, and trends that survived the turn tend to run more cleanly.'
              : 'A flat stretch means no turning date is near; existing trends usually continue undisturbed.'
        }${
          nextTurn
            ? ` The next turning point is ${nextTurn.daysAway} day${nextTurn.daysAway === 1 ? '' : 's'} out — expect a change of character around that date, in whichever direction price is already stretched.`
            : ''
        }`,
      },
      {
        head: 'How to use it',
        body: 'Treat it as a calendar, not a compass. Mark the turning dates, then let price and the asset-specific transits tell you which way. A turning date that arrives with an asset already extended is where it earns its keep; a turning date in a quiet range usually passes unnoticed.',
      },
    ],
  };
}
