// ═══════════════════════════════════════════════════════════════════════════
// TREE OF LIFE: the member's birth chart drawn onto the ten sefirot, with the
// selected sefirah's reading beside it.
//
// Structure: the common (Kircher) arrangement, three pillars, 22 connecting
// paths, Da'at shown hollow. The planet→sefirah channels are the same doctrine
// as the rest of the Kabbalah tab (P_CHANNELS): Shabbatai/Binah through
// Levanah/Yesod. The three sefirot no classical planet reaches follow the
// medieval sphere-order as it is commonly drawn onto the tree: Keter, Reshit
// ha-Galgalim (the first swirling); Chokhmah, Galgal ha-Mazalot (the sphere of
// the zodiac); Malkhut, the world of the elements, read personally as the
// Ascendant.
//
// The faint lattice is the tradition. The threads are the member: every natal
// aspect the selected planet makes to another classical planet is drawn to
// that planet's sefirah, valenced by Ibn Ezra's rule (a benefic's touch flows,
// a malefic's tests, the lights and Mercury talk). Glyphs are the shared SVGs.
// ═══════════════════════════════════════════════════════════════════════════
import { useEffect, useMemo, useRef, useState } from 'react';
import type { NatalChart, PlanetPosition } from '../utils/astrology';
import { getSignFromLongitude } from '../utils/astrology';
import { HOUSE_DOMAIN, P_CHANNELS, SIGN_FLAVOR, dignityOf } from '../utils/kabbalah-personal';
import type { ChannelReading } from '../utils/kabbalah-personal';
import { PlanetGlyph, SignGlyph } from './ui/Glyph';
import { asSentence, Button, capitalize, cn, gsap, ReadMore, reducedMotion, splitLead, StateLabel, tidy, type MarkKind } from '../redesign/ui';

type Pillar = 'mercy' | 'severity' | 'middle';

interface SefirahDef {
  key: string;
  hebrew: string;
  name: string;
  gloss: string;
  planet: string | null; // classical planet channel, if any
  pillar: Pillar;
  col: -1 | 0 | 1; // viewer-facing: severity on the left, mercy on the right
  row: number;
}

const SEFIROT: SefirahDef[] = [
  { key: 'keter', hebrew: 'כתר', name: 'Keter', gloss: 'Crown', planet: null, pillar: 'middle', col: 0, row: 0 },
  { key: 'chokhmah', hebrew: 'חכמה', name: 'Chokhmah', gloss: 'Wisdom', planet: null, pillar: 'mercy', col: 1, row: 0.5 },
  { key: 'binah', hebrew: 'בינה', name: 'Binah', gloss: 'Understanding', planet: 'Saturn', pillar: 'severity', col: -1, row: 0.5 },
  { key: 'chesed', hebrew: 'חסד', name: 'Chesed', gloss: 'Loving-kindness', planet: 'Jupiter', pillar: 'mercy', col: 1, row: 1.5 },
  { key: 'gevurah', hebrew: 'גבורה', name: 'Gevurah', gloss: 'Strength', planet: 'Mars', pillar: 'severity', col: -1, row: 1.5 },
  { key: 'tiferet', hebrew: 'תפארת', name: 'Tiferet', gloss: 'Beauty', planet: 'Sun', pillar: 'middle', col: 0, row: 2 },
  { key: 'netzach', hebrew: 'נצח', name: 'Netzach', gloss: 'Endurance', planet: 'Venus', pillar: 'mercy', col: 1, row: 2.5 },
  { key: 'hod', hebrew: 'הוד', name: 'Hod', gloss: 'Splendour', planet: 'Mercury', pillar: 'severity', col: -1, row: 2.5 },
  { key: 'yesod', hebrew: 'יסוד', name: 'Yesod', gloss: 'Foundation', planet: 'Moon', pillar: 'middle', col: 0, row: 3 },
  { key: 'malkhut', hebrew: 'מלכות', name: 'Malkhut', gloss: 'Kingdom', planet: null, pillar: 'middle', col: 0, row: 4 },
];

// The 22 paths of the Kircher arrangement, as sefirah-key pairs.
const PATHS: Array<[string, string]> = [
  ['keter', 'chokhmah'], ['keter', 'binah'], ['keter', 'tiferet'],
  ['chokhmah', 'binah'], ['chokhmah', 'tiferet'], ['chokhmah', 'chesed'],
  ['binah', 'tiferet'], ['binah', 'gevurah'],
  ['chesed', 'gevurah'], ['chesed', 'tiferet'], ['chesed', 'netzach'],
  ['gevurah', 'tiferet'], ['gevurah', 'hod'],
  ['tiferet', 'netzach'], ['tiferet', 'hod'], ['tiferet', 'yesod'],
  ['netzach', 'hod'], ['netzach', 'yesod'], ['netzach', 'malkhut'],
  ['hod', 'yesod'], ['hod', 'malkhut'],
  ['yesod', 'malkhut'],
];

/** The lightning flash: the order in which light descends through the sefirot. */
const FLOW = ['keter', 'chokhmah', 'binah', 'chesed', 'gevurah', 'tiferet', 'netzach', 'hod', 'yesod', 'malkhut'];

// Geometry in viewBox units. The figure scales with its container.
const V = 132; // row height
const A = 124; // pillar spacing
const R = 41; // node radius
const PAD = 34;
const X0 = A + R + PAD;
const Y0 = R + PAD;
const W = 2 * X0;
const H = Y0 + 4 * V + R + PAD;
const pos = (s: SefirahDef) => ({ x: X0 + s.col * A, y: Y0 + s.row * V });
const byKey: Record<string, SefirahDef> = Object.fromEntries(SEFIROT.map((s) => [s.key, s]));
const SEFIRAH_OF_PLANET: Record<string, string> = {};
for (const s of SEFIROT) if (s.planet) SEFIRAH_OF_PLANET[s.planet] = s.key;

const CONDITION: Record<ChannelReading['condition'], { kind: MarkKind; label: string }> = {
  flowing: { kind: 'flow', label: 'Supported' },
  tested: { kind: 'test', label: 'Tested' },
  quiet: { kind: 'rest', label: 'Resting' },
};
const CONTACT: Record<'flow' | 'test' | 'talk', { label: string; ink: string; line: string }> = {
  flow: { label: 'Supportive', ink: 'text-gold-ink', line: '#c08a12' },
  test: { label: 'Testing', ink: 'text-rose-ink', line: '#c8455a' },
  talk: { label: 'Dialogue', ink: 'text-violet-ink', line: '#5646d1' },
};
const LETTER_GLYPH: Record<string, string> = { Bet: 'ב', Gimel: 'ג', Dalet: 'ד', Kaf: 'כ', Pe: 'פ', Resh: 'ר', Tav: 'ת' };
const PLANETS = ['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn'];

const ordinal = (n: number) => `${n}${n === 1 ? 'st' : n === 2 ? 'nd' : n === 3 ? 'rd' : 'th'}`;

interface Reading {
  meta: string;
  state: { kind: MarkKind; label: string } | null;
  lead: string;
  points: Array<{ k: string; v: string }>;
  contacts: Array<{ planet: string; sefirah: string; type: string; kind: 'flow' | 'test' | 'talk'; note?: string }>;
  full: Array<{ head: string; body: string }>;
}

/** Everything the old click-through popup said, arranged as takeaway, points and the full text. */
function readingFor(s: SefirahDef, planets: Record<string, PlanetPosition>, channelOf: Record<string, ChannelReading>, ascSign: string): Reading {
  if (s.planet) {
    const ch = P_CHANNELS[s.planet];
    const reading = channelOf[s.planet];
    const p = planets[s.planet];
    const dig = dignityOf(s.planet, p.sign);
    const digLabel = dig.kind === 'domicile' ? 'In its own sign' : dig.kind === 'exalted' ? 'Exalted' : dig.kind === 'detriment' ? 'In detriment' : dig.kind === 'fall' ? 'In its fall' : '';
    const digText = dig.line ? splitLead(capitalize(tidy(dig.line).replace(/^(And )?[Ii]t (is|stands) [^:;]+[:;] /, ''))).lead : '';
    const condition = reading
      ? reading.condition === 'flowing'
        ? 'A flowing channel: shefa reaches it through a benefic contact. Gifts are meant to circulate: what arrives here unearned is meant to leave on purpose.'
        : reading.condition === 'tested'
          ? 'A tested channel: a malefic configures with it. In the tikkun reading this is an assignment, not a verdict: the friction is the curriculum.'
          : 'A resting channel: nothing else in the chart configures with it. It runs purely on its sign and house, your most private, most predictable equipment.'
      : '';
    return {
      meta: `${s.planet} (${ch.hebrew}) · ${p.sign} · ${ordinal(p.house)} house`,
      state: reading ? CONDITION[reading.condition] : null,
      lead: asSentence(ch.life),
      points: [
        { k: `In ${p.sign}`, v: asSentence(SIGN_FLAVOR[p.sign] ?? '') },
        { k: `In the ${ordinal(p.house)} house`, v: asSentence(HOUSE_DOMAIN[p.house] ?? 'this life area') },
        ...(digLabel && digText ? [{ k: digLabel, v: digText }] : []),
        { k: 'Its letter', v: `${ch.letter} (${LETTER_GLYPH[ch.letter] ?? ''}), which holds ${ch.rules.toLowerCase().replace(' / ', ' and ')} in its two hands.` },
      ],
      contacts: (reading?.contacts ?? [])
        .filter((c) => SEFIRAH_OF_PLANET[c.planet])
        .map((c) => ({ ...c, sefirah: SEFIRAH_OF_PLANET[c.planet], note: c.line ? asSentence(c.line) : undefined })),
      full: [
        ...(reading ? [{ head: 'In your chart', body: tidy(reading.body) }] : []),
        {
          head: 'The sefirah',
          body: tidy(`${s.name} carries ${ch.life}. On the tree it stands on the pillar of ${s.pillar}; in the mazalot tradition its channel is ${ch.hebrew} (${s.planet}), and Sefer Yetzirah forms it through the double letter ${ch.letter}, which governs the pair ${ch.rules}. Every double letter holds an opposite in each hand, which is why the same channel can bless or test.`),
        },
        ...(condition ? [{ head: 'Condition', body: condition }] : []),
      ],
    };
  }
  if (s.key === 'keter') {
    return {
      meta: 'No planet · the first swirling',
      state: null,
      lead: 'Will before thought: the crown that sits above the head rather than in it.',
      points: [
        { k: 'Its sphere', v: 'Reshit ha-Galgalim, the first swirling: motion itself, before any planet rides it.' },
        { k: 'In your chart', v: 'No planet reaches Keter. The root of your will is not visible in a chart.' },
      ],
      contacts: [],
      full: [
        { head: 'The sefirah', body: 'Keter is will before thought: the crown that sits above the head rather than in it. In the medieval sphere-order commonly drawn onto the tree, it answers to the first, outermost swirling that moves all the others (reshit ha-galgalim): motion itself, before any planet rides it.' },
        { head: 'In a personal chart', body: 'No planet reaches Keter, and the tradition means that: the root of your will is not visible in a chart. Everything the chart shows, every channel below, is downstream of a decision the chart cannot see. This is the structural place of "ein mazal l\'Yisrael": the crown outranks the wheel.' },
      ],
    };
  }
  if (s.key === 'chokhmah') {
    return {
      meta: 'No planet · the sphere of the zodiac',
      state: null,
      lead: 'The flash before form: seed-wisdom.',
      points: [
        { k: 'Its sphere', v: 'Galgal ha-Mazalot: the zodiac itself, all twelve signs at once.' },
        { k: 'In your chart', v: 'It holds the whole wheel your planets stand on. Your Hebrew birth month is read from here.' },
      ],
      contacts: [],
      full: [
        { head: 'The sefirah', body: 'Chokhmah is the flash before form: seed-wisdom. In the sphere-order it answers to the sphere of the mazalot: the zodiac itself, all twelve signs at once, before any planet has picked one to stand in.' },
        { head: 'In a personal chart', body: 'Chokhmah holds the whole wheel your planets are placed on. It is not one placement but the fact of placement, the twelve-fold frame every channel below inherits. Your Hebrew birth month (its letter, faculty and banner) is read from this sphere.' },
      ],
    };
  }
  return {
    meta: `Your ascendant · ${ascSign}`,
    state: null,
    lead: 'The receiving vessel: where everything above lands and becomes a life.',
    points: [
      { k: 'Your rising sign', v: `${ascSign}: ${tidy(SIGN_FLAVOR[ascSign] ?? '')}. How the tree arrives in a room before you say a word.` },
      { k: 'Its sphere', v: 'The world of the elements, where the light of the tree lands.' },
    ],
    contacts: [],
    full: [
      { head: 'The sefirah', body: 'Malkhut is the receiving vessel: the world of the elements where everything above finally lands and becomes a life. It has, the tradition says, nothing of its own: its whole content is what the tree pours into it.' },
      { head: 'In your chart', body: `The chart's earthly point is the Ascendant, the sign rising over the birthplace at the hour of birth: the body and the hour that received everything above. Yours is ${ascSign} rising: the vessel's shape, how the whole tree above arrives in a room before a single word is said. (Reading the Ascendant as Malkhut follows the modern Halevi/Toledano school of kabbalistic astrology.)` },
    ],
  };
}

/** A curved thread between two sefirot that bows away from the middle pillar. */
function threadPath(a: { x: number; y: number }, b: { x: number; y: number }): string {
  const mx = (a.x + b.x) / 2;
  const my = (a.y + b.y) / 2;
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len = Math.hypot(dx, dy) || 1;
  let nx = -dy / len;
  let ny = dx / len;
  const k = Math.min(48, len * 0.22);
  if (Math.abs(mx + nx * k - X0) < Math.abs(mx - nx * k - X0)) {
    nx = -nx;
    ny = -ny;
  }
  return `M${a.x} ${a.y}Q${(mx + nx * k).toFixed(1)} ${(my + ny * k).toFixed(1)} ${b.x} ${b.y}`;
}

interface TreeOfLifeProps {
  chart: NatalChart;
  channels: ChannelReading[];
  tree: { mercy: number; severity: number; middle: number };
}

/**
 * The tree beside its reading. Tap a sefirah (or a planet below it on phones)
 * to read it; its natal contacts are drawn as threads and listed as links.
 */
export function TreeOfLife({ chart, channels, tree }: TreeOfLifeProps) {
  const [selected, setSelected] = useState('tiferet');
  const figure = useRef<HTMLDivElement>(null);
  const readingRef = useRef<HTMLDivElement>(null);
  const flowTimeline = useRef<gsap.core.Timeline | null>(null);
  const firstSelect = useRef(true);
  const [motion] = useState(() => !reducedMotion());

  const planets: Record<string, PlanetPosition> = useMemo(
    () => ({ Sun: chart.sun, Moon: chart.moon, Mercury: chart.mercury, Venus: chart.venus, Mars: chart.mars, Jupiter: chart.jupiter, Saturn: chart.saturn }),
    [chart],
  );
  const channelOf = useMemo(() => Object.fromEntries(channels.map((c) => [c.planet, c])) as Record<string, ChannelReading>, [channels]);
  const ascSign = getSignFromLongitude(chart.ascendant).sign;

  const total = tree.mercy + tree.severity + tree.middle || 1;
  const pct = (v: number) => Math.round((v / total) * 100);
  const tint = (v: number) => 0.03 + (v / total) * 0.12;

  const lattice = PATHS.map(([a, b]) => {
    const p = pos(byKey[a]);
    const q = pos(byKey[b]);
    return `M${p.x} ${p.y}L${q.x} ${q.y}`;
  }).join('');
  const { flowPath, stops } = useMemo(() => {
    let d = '';
    let acc = 0;
    const out: number[] = [];
    FLOW.forEach((key, i) => {
      const p = pos(byKey[key]);
      if (i === 0) {
        d = `M${p.x} ${p.y}`;
        out.push(0);
        return;
      }
      const q = pos(byKey[FLOW[i - 1]]);
      acc += Math.hypot(p.x - q.x, p.y - q.y);
      d += `L${p.x} ${p.y}`;
      out.push(acc);
    });
    return { flowPath: d, stops: out };
  }, []);

  const sef = byKey[selected];
  const reading = readingFor(sef, planets, channelOf, ascSign);

  const pillarRect = (col: -1 | 0 | 1, from: string, to: string) => {
    const x = X0 + col * A;
    const ya = pos(byKey[from]).y;
    const yb = pos(byKey[to]).y;
    return { x: x - R - 11, y: ya - R - 12, width: 2 * R + 22, height: yb - ya + 2 * R + 24, rx: R + 11 };
  };

  /** The light descends once, Keter to Malkhut, touching each sefirah on the way. */
  const runFlow = () => {
    const root = figure.current;
    if (!root || reducedMotion()) return;
    const path = root.querySelector<SVGPathElement>('[data-flow-path]');
    const trail = root.querySelector<SVGPathElement>('[data-flow-trail]');
    const spark = root.querySelector<SVGCircleElement>('[data-flow-spark]');
    if (!path || !trail || !spark) return;
    flowTimeline.current?.kill();
    const len = path.getTotalLength();
    const nodes = FLOW.map((key) => root.querySelector<HTMLElement>(`[data-node="${key}"]`));
    const state = { p: 0 };
    let next = 0;
    gsap.set(trail, { attr: { opacity: 1 }, strokeDasharray: len, strokeDashoffset: len });
    gsap.set(spark, { attr: { opacity: 1 } });
    const tl = gsap.timeline();
    tl.to(state, {
      p: 1,
      duration: 3,
      ease: 'power1.inOut',
      onUpdate: () => {
        const d = state.p * len;
        const pt = path.getPointAtLength(d);
        spark.setAttribute('cx', pt.x.toFixed(1));
        spark.setAttribute('cy', pt.y.toFixed(1));
        trail.style.strokeDashoffset = String(len - d);
        while (next < stops.length && d >= stops[next] - 0.5) {
          const node = nodes[next];
          if (node) gsap.fromTo(node, { scale: 1 }, { scale: 1.07, duration: 0.2, yoyo: true, repeat: 1, ease: 'sine.out' });
          next++;
        }
      },
    });
    tl.to(spark, { attr: { opacity: 0 }, duration: 0.45 }, '+=0.1');
    tl.to(trail, { attr: { opacity: 0 }, duration: 1.2, ease: 'power1.out' }, '<');
    flowTimeline.current = tl;
  };

  useEffect(() => {
    const timer = window.setTimeout(runFlow, 750);
    return () => {
      window.clearTimeout(timer);
      flowTimeline.current?.kill();
    };
    // runs once, on arrival
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // A new selection: its threads draw in and the reading settles.
  useEffect(() => {
    if (firstSelect.current) {
      firstSelect.current = false;
      return;
    }
    const root = figure.current;
    if (!root || reducedMotion()) return;
    root.querySelectorAll<SVGPathElement>('[data-thread]').forEach((p) => {
      if (p.dataset.dotted === '1') {
        gsap.fromTo(p, { opacity: 0 }, { opacity: 1, duration: 0.6, ease: 'power1.out', clearProps: 'opacity' });
        return;
      }
      const len = p.getTotalLength();
      gsap.fromTo(p, { strokeDasharray: len, strokeDashoffset: len }, { strokeDashoffset: 0, duration: 0.75, ease: 'power2.out', clearProps: 'strokeDasharray,strokeDashoffset' });
    });
    const node = root.querySelector(`[data-node="${selected}"]`);
    if (node) gsap.fromTo(node, { scale: 0.94 }, { scale: 1, duration: 0.4, ease: 'power2.out' });
    const parts = readingRef.current?.querySelectorAll('[data-rd]');
    if (parts?.length) gsap.fromTo(parts, { y: 10 }, { y: 0, duration: 0.45, stagger: 0.05, ease: 'power2.out', clearProps: 'transform' });
  }, [selected]);

  const select = (key: string, fromTree = false) => {
    setSelected(key);
    // On phones the reading sits under the tree: bring it into view.
    if (fromTree && window.matchMedia('(max-width: 1023px)').matches) {
      requestAnimationFrame(() => readingRef.current?.scrollIntoView({ behavior: reducedMotion() ? 'auto' : 'smooth', block: 'start' }));
    }
  };

  const threads = reading.contacts.map((c) => ({
    key: c.planet,
    d: threadPath(pos(sef), pos(byKey[c.sefirah])),
    color: CONTACT[c.kind].line,
    dotted: c.kind === 'talk',
  }));

  return (
    <div className="grid grid-cols-1 gap-10 lg:grid-cols-[400px_minmax(0,1fr)] lg:gap-14">
      <div className="flex min-w-0 flex-col items-center gap-5">
        <div ref={figure} className="@container relative w-full max-w-[400px]" style={{ aspectRatio: `${W} / ${H}` }}>
          <svg viewBox={`0 0 ${W} ${H}`} className="absolute inset-0 size-full overflow-visible" fill="none" aria-hidden="true">
            <rect {...pillarRect(-1, 'binah', 'hod')} fill="#c8455a" fillOpacity={tint(tree.severity)} />
            <rect {...pillarRect(0, 'keter', 'malkhut')} fill="#5646d1" fillOpacity={tint(tree.middle)} />
            <rect {...pillarRect(1, 'chokhmah', 'netzach')} fill="#c08a12" fillOpacity={tint(tree.mercy)} />
            <path d={lattice} stroke="#cbc2ea" strokeWidth={1.5} strokeLinecap="round" />
            <circle cx={X0} cy={Y0 + V} r={19} fill="#f7f5fd" stroke="#b5aade" strokeWidth={1.2} strokeDasharray="2.5 4" />
            {threads.map((t) => (
              <path
                key={`${selected}-${t.key}`}
                data-thread=""
                data-dotted={t.dotted ? '1' : '0'}
                d={t.d}
                stroke={t.color}
                strokeWidth={2.6}
                strokeLinecap="round"
                strokeDasharray={t.dotted ? '0.5 7' : undefined}
              />
            ))}
            <path data-flow-path="" d={flowPath} stroke="none" />
            <path data-flow-trail="" d={flowPath} stroke="#e2a21c" strokeWidth={2.6} strokeLinecap="round" strokeLinejoin="round" opacity={0} />
            <circle data-flow-spark="" cx={X0} cy={Y0} r={5.5} fill="#f0b43a" stroke="#fdfcff" strokeWidth={2} opacity={0} />
          </svg>
          <span
            aria-hidden="true"
            lang="he"
            dir="rtl"
            className="absolute -translate-x-1/2 -translate-y-1/2 font-hebrew text-[length:3.5cqw] leading-none text-ink-muted"
            style={{ left: `${(X0 / W) * 100}%`, top: `${((Y0 + V) / H) * 100}%` }}
          >
            דעת
          </span>
          {SEFIROT.map((s) => {
            const p = pos(s);
            const on = s.key === selected;
            const ch = s.planet ? channelOf[s.planet] : null;
            const cond = ch ? ch.condition : null;
            const planet = s.planet ? planets[s.planet] : null;
            const ring = on
              ? 'border-[3px] border-violet bg-violet-soft shadow-[0_0_0_5px_rgba(86,70,209,0.14)]'
              : cond === 'flowing'
                ? 'border-[2.25px] border-gold-ring bg-vellum group-hover:bg-[#f1edff]'
                : cond === 'tested'
                  ? 'border-[2.25px] border-rose bg-vellum group-hover:bg-[#f1edff]'
                  : 'border-[1.5px] border-[#cfc6ea] bg-[#f8f6fe] group-hover:bg-[#f1edff]';
            const glyphInk = cond === 'flowing' ? 'text-gold-ink' : cond === 'tested' ? 'text-rose-ink' : s.key === 'malkhut' ? 'text-violet-ink' : 'text-ink-muted';
            const label = `${s.name}, ${s.gloss}${planet ? `: ${s.planet} in ${planet.sign}` : s.key === 'malkhut' ? `: ascendant in ${ascSign}` : ': no planet'}${cond ? `, ${CONDITION[cond].label.toLowerCase()}` : ''}`;
            return (
              <button
                key={s.key}
                type="button"
                data-node={s.key}
                aria-pressed={on}
                aria-label={label}
                onClick={() => select(s.key, true)}
                className="group absolute rounded-full p-0"
                style={{ left: `${((p.x - R) / W) * 100}%`, top: `${((p.y - R) / H) * 100}%`, width: `${((2 * R) / W) * 100}%`, aspectRatio: '1 / 1' }}
              >
                <span className={cn('flex size-full flex-col items-center justify-center gap-[0.7cqw] rounded-full transition-colors duration-200', ring)}>
                  {s.planet ? (
                    <PlanetGlyph name={s.planet} size={15} className={glyphInk} style={{ width: '3.9cqw', height: '3.9cqw' }} title="" />
                  ) : s.key === 'malkhut' ? (
                    <SignGlyph sign={ascSign} size={15} className={glyphInk} style={{ width: '3.9cqw', height: '3.9cqw' }} title="" />
                  ) : null}
                  <span lang="he" dir="rtl" className="font-hebrew text-[length:5cqw] font-medium leading-none text-ink">
                    {s.hebrew}
                  </span>
                  <span className="hidden text-[length:3cqw] font-semibold leading-none text-ink-muted @min-[22rem]:block">{s.name}</span>
                </span>
              </button>
            );
          })}
        </div>
        <div className="grid w-full max-w-[400px] grid-cols-3 text-center">
          {(
            [
              ['Structure', tree.severity, 'text-rose-ink'],
              ['Middle', tree.middle, 'text-violet-ink'],
              ['Giving', tree.mercy, 'text-gold-ink'],
            ] as const
          ).map(([name, value, ink]) => (
            <p key={name} className={cn('flex flex-col items-center gap-1', ink)}>
              <span className="text-[13px] font-semibold">{name}</span>
              <span className="font-display text-[23px] leading-none tabular-nums lining-nums">{pct(value)}%</span>
            </p>
          ))}
        </div>
        <div className="flex flex-wrap items-center justify-center gap-x-5 gap-y-1.5 text-[14px] text-ink-2">
          <span className="inline-flex items-center gap-2">
            <span aria-hidden="true" className="size-3.5 rounded-full border-[2.25px] border-gold-ring" />
            Supported
          </span>
          <span className="inline-flex items-center gap-2">
            <span aria-hidden="true" className="size-3.5 rounded-full border-[2.25px] border-rose" />
            Tested
          </span>
          <span className="inline-flex items-center gap-2">
            <span aria-hidden="true" className="size-3.5 rounded-full border-[1.5px] border-[#b9b0dc]" />
            Resting
          </span>
          {motion && (
            <Button variant="text" size="sm" onClick={runFlow}>
              Replay the flow
            </Button>
          )}
        </div>
      </div>

      <div ref={readingRef} className="flex min-w-0 scroll-mt-28 flex-col gap-6">
        <div role="group" aria-label="Planets" className="flex flex-wrap gap-2 lg:hidden">
          {PLANETS.map((name) => {
            const key = SEFIRAH_OF_PLANET[name];
            const on = key === selected;
            return (
              <button
                key={name}
                type="button"
                aria-pressed={on}
                onClick={() => select(key)}
                className={cn(
                  'inline-flex min-h-11 items-center gap-2 rounded-[12px] border px-3.5 text-[15px] font-medium transition-colors',
                  on ? 'border-ink bg-ink text-vellum' : 'border-line bg-vellum text-ink-soft hover:border-line-strong hover:bg-[#f1edff]',
                )}
              >
                <PlanetGlyph name={name} size={16} title="" />
                {name}
              </button>
            );
          })}
        </div>

        <div data-rd className="flex flex-col gap-2.5">
          <div className="flex flex-wrap items-baseline gap-x-4 gap-y-1">
            <h3 className="font-display text-[40px] leading-none text-ink md:text-[50px]">{sef.name}</h3>
            <span lang="he" dir="rtl" className="font-hebrew text-[30px] font-medium leading-none text-ink-muted md:text-[36px]">
              {sef.hebrew}
            </span>
            <span className="text-[17px] text-ink-muted">{sef.gloss}</span>
          </div>
          <p className="flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[16px] leading-snug text-ink-2">
            <span>{reading.meta}</span>
            {reading.state && <StateLabel kind={reading.state.kind}>{reading.state.label}</StateLabel>}
          </p>
        </div>

        <p data-rd className="text-[19px] leading-[1.45] text-ink [text-wrap:pretty] md:text-[21px]">
          {reading.lead}
        </p>

        <dl data-rd className="flex flex-col gap-3.5">
          {reading.points.map((pt) => (
            <div key={pt.k} className="flex flex-col gap-0.5 md:grid md:grid-cols-[160px_minmax(0,1fr)] md:gap-5">
              <dt className="text-[15px] font-semibold leading-relaxed text-ink">{pt.k}</dt>
              <dd className="text-[17px] leading-[1.55] text-ink-2">{pt.v}</dd>
            </div>
          ))}
        </dl>

        {reading.contacts.length > 0 && (
          <div data-rd className="flex flex-col gap-2">
            <p className="text-[15px] font-semibold text-ink">Contacts in your chart</p>
            {reading.contacts.map((c) => {
              const kind = CONTACT[c.kind];
              const other = byKey[c.sefirah];
              return (
                <button
                  key={c.planet}
                  type="button"
                  onClick={() => select(c.sefirah)}
                  aria-label={`${c.planet}, ${c.type.toLowerCase()}, ${kind.label.toLowerCase()}. Open ${other.name}`}
                  className="grid w-full grid-cols-[24px_minmax(0,1fr)] items-start gap-x-3 gap-y-0.5 rounded-[14px] bg-violet-wash py-3 pl-3 pr-4 text-left transition-colors hover:bg-[#ebe6fc]"
                >
                  <PlanetGlyph name={c.planet} size={18} className={cn('mt-0.5 justify-self-center text-ink', c.note && 'row-span-2')} title="" />
                  <span className="flex flex-wrap items-baseline gap-x-2.5 gap-y-0.5 text-[16px]">
                    <span className="font-semibold text-ink">{c.planet}</span>
                    <span className="text-ink-muted">{c.type}</span>
                    <span className={cn('font-semibold', kind.ink)}>{kind.label}</span>
                  </span>
                  {c.note && <span className="text-[15px] leading-normal text-ink-2">{c.note}</span>}
                </button>
              );
            })}
          </div>
        )}

        {reading.full.length > 0 && (
          <ReadMore key={selected} label="Read the full reading">
            <div className="flex max-w-[62ch] flex-col gap-4">
              {reading.full.map((sec) => (
                <div key={sec.head} className="flex flex-col gap-1">
                  <p className="text-[15px] font-semibold text-ink">{sec.head}</p>
                  <p className="text-[16px] leading-[1.65] text-ink-2">{sec.body}</p>
                </div>
              ))}
            </div>
          </ReadMore>
        )}
      </div>
    </div>
  );
}
