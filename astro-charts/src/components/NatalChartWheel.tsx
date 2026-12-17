import { useMemo, useRef, useState } from 'react';
import { SIGNS, MONEY_HOUSES } from '../utils/astrology';
import type { NatalChart, PlanetPosition } from '../utils/astrology';
import { financialHouseReading, NATAL_POINT_MEANS, PLANET_ENERGY, NATAL_PLANET_IN_MONEY_HOUSE } from '../utils/astro-explain';
import type { FinancialHouseReading } from '../utils/astro-explain';
import { houseHeading, natalPlacementReading } from '../utils/natal-reading';
import { SIGN_PATHS, planetPath, signIndex } from './ui/Glyph';
import { SignGlyph, PlanetGlyph } from './ui/Glyph';
import { AstroExplainModal } from './ui/AstroExplainModal';
import { cn, gsap, Icon, IconButton, ReadMore, reducedMotion, useGSAP } from '../redesign/ui';

/* ─────────────────────────────────────────────────────────────────────────────
   Natal wheel (redesign). The math (Placidus cusps from chart.houses, aspect
   detection, collision avoidance) is unchanged. Rendering follows the
   redesign palette: violet for the member's own chart, gold for flowing
   aspects, rose for testing ones, Bona Nova in the centre.
   ──────────────────────────────────────────────────────────────────────────── */

interface NatalChartWheelProps {
  chart: NatalChart;
  /** Card title, e.g. "Bitcoin natal chart". */
  title?: string;
  /** Tint houses 2 · 8 · 11 (money houses) and name them under the title. */
  highlightMoneyHouses?: boolean;
  /** Explicit list of houses to tint — overrides highlightMoneyHouses. */
  highlightHouses?: number[];
  /** Whose chart this is. Omit for the signed-in user's own chart — the
   *  interpretations then read "your" instead of "Bitcoin's". */
  subject?: string;
  /** Text drawn in the centre of the wheel (e.g. 'BTC', 'YOU'). */
  centerLabel?: string;
  /** Smaller line under the centre label (e.g. 'Jan 3, 2009'). */
  centerSub?: string;
  /** Keep the card in view while the column beside it scrolls (wide screens). */
  sticky?: boolean;
  /** Render without the card chrome. */
  bare?: boolean;
  /** Show the Sun / Moon / Rising row under the wheel. */
  showBigThree?: boolean;
  /** Show the compact planetary-positions list under the wheel. */
  showPositions?: boolean;
  /** Render the money-houses natal reading card under the wheel card.
   *  Defaults to `highlightMoneyHouses` for backwards compatibility. Screens
   *  that place <MoneyHousesCard/> themselves should pass false. */
  showMoneyHouses?: boolean;
  /** Extra element rendered beside the card title. */
  headExtra?: React.ReactNode;
  /** Called when a planet glyph is clicked (the built-in panel still opens). */
  onPlanetClick?: (planet: PlanetPosition) => void;
  className?: string;
}

// Aspect definitions with orbs. Colour carries the nature: flowing (gold),
// testing (rose), blending (violet); sextiles are dashed.
const ASPECTS = [
  { name: 'Conjunction', angle: 0, orb: 8, color: '#5646d1', dash: undefined as string | undefined },
  { name: 'Opposition', angle: 180, orb: 8, color: '#c8455a', dash: undefined },
  { name: 'Trine', angle: 120, orb: 8, color: '#c08a12', dash: undefined },
  { name: 'Square', angle: 90, orb: 8, color: '#c8455a', dash: undefined },
  { name: 'Sextile', angle: 60, orb: 6, color: '#c08a12', dash: '4 4' },
];

const MONEY = [2, 8, 11];

function fmtDeg(p: PlanetPosition) {
  return `${p.degree}°${String(p.minute).padStart(2, '0')}'`;
}

/** Plain-language meaning for the selected-planet panel (content from astro-explain). */
function planetMeaning(p: PlanetPosition, isPersonal: boolean, subjectName: string): string {
  const point = NATAL_POINT_MEANS[p.name];
  const energy = PLANET_ENERGY[p.name];
  const whose = isPersonal ? 'your' : `${subjectName}’s`;
  const parts: string[] = [];
  if (point) parts.push(`${p.name} is ${point.replace(/the chart’s/g, `${whose}`).replace(/of the chart/g, `of ${whose} chart`)}.`);
  if (energy) parts.push(`It brings ${energy.brings}; in money terms it ${energy.money}.`);
  const money = isPersonal ? NATAL_PLANET_IN_MONEY_HOUSE[p.name]?.[p.house] : undefined;
  if (money) parts.push(money);
  else if (MONEY.includes(p.house)) parts.push(`Sitting in house ${p.house}, it acts permanently on ${p.house === 2 ? 'income and what is owned' : p.house === 8 ? 'leverage, debt and other people’s money' : 'profits, payouts and the crowd'}.`);
  if (p.retrograde) parts.push('Retrograde at birth: this energy works inward and matures late.');
  return parts.join(' ');
}

export function NatalChartWheel({
  chart, title, highlightMoneyHouses = false, highlightHouses, subject, centerLabel, centerSub,
  sticky = false, bare = false, showBigThree = true, showPositions = false, showMoneyHouses, headExtra,
  onPlanetClick, className,
}: NatalChartWheelProps) {
  const isPersonal = !subject;
  const subjectName = subject ?? 'you';
  const highlight = highlightHouses ?? (highlightMoneyHouses ? MONEY : []);
  // The member's own chart opens on the Sun, so the reading is in view before anyone taps.
  const [selected, setSelected] = useState<string | null>(isPersonal ? 'Sun' : null);
  // A planet picked in the list below brings its reading, which sits above the list, into view.
  const revealPanel = useRef(false);

  const size = 500;
  const c = size / 2;
  const RO = 230, ZI = 198, HI = 148, PR = 123, AC = 93;

  const planets = useMemo(() => [
    chart.sun, chart.moon, chart.mercury, chart.venus, chart.mars,
    chart.jupiter, chart.saturn, chart.uranus, chart.neptune, chart.pluto,
  ], [chart]);

  // Convert longitude to SVG coordinates (0° Aries at 9 o'clock, counter-clockwise)
  const pt = (longitude: number, radius: number) => {
    const a = (180 - longitude) * (Math.PI / 180);
    return { x: c + radius * Math.cos(a), y: c - radius * Math.sin(a) };
  };

  const aspects = useMemo(() => {
    const out: Array<{ p1: PlanetPosition; p2: PlanetPosition; aspect: typeof ASPECTS[0]; orb: number }> = [];
    for (let i = 0; i < planets.length; i++) {
      for (let j = i + 1; j < planets.length; j++) {
        const diff = Math.abs(planets[i].longitude - planets[j].longitude);
        const nd = diff > 180 ? 360 - diff : diff;
        for (const aspect of ASPECTS) {
          const orb = Math.abs(nd - aspect.angle);
          if (orb <= aspect.orb) { out.push({ p1: planets[i], p2: planets[j], aspect, orb }); break; }
        }
      }
    }
    return out;
  }, [planets]);

  // House cusps with actual longitude
  const cusps = chart.houses.map((house) => {
    const signIdx = SIGNS.findIndex(s => s.name === house.sign);
    const longitude = typeof house.cusp === 'number' && !Number.isNaN(house.cusp) ? house.cusp : signIdx * 30 + house.degree;
    return { house, longitude };
  });

  // Planet positions with collision avoidance
  const placed = (() => {
    const out: Array<PlanetPosition & { displayLongitude: number }> = [];
    for (const planet of planets) {
      let dl = planet.longitude;
      for (const p of out) {
        const diff = Math.abs(dl - p.displayLongitude);
        if ((diff > 180 ? 360 - diff : diff) < 9) dl = (dl + 9) % 360;
      }
      out.push({ ...planet, displayLongitude: dl });
    }
    return out;
  })();

  const sector = (startLon: number, endLon: number, r1: number, r2: number, fill: string, key: string) => {
    const span = ((endLon - startLon) % 360 + 360) % 360 || 360;
    const large = span > 180 ? 1 : 0;
    const p1 = pt(startLon, r2), p2 = pt(startLon + span, r2), p3 = pt(startLon + span, r1), p4 = pt(startLon, r1);
    return (
      <path key={key} fill={fill}
        d={`M${p1.x},${p1.y} A${r2},${r2} 0 ${large} 0 ${p2.x},${p2.y} L${p3.x},${p3.y} A${r1},${r1} 0 ${large} 1 ${p4.x},${p4.y} Z`} />
    );
  };

  const selPlanet = selected ? planets.find(p => p.name === selected) ?? null : null;
  // The member's own chart reads as a person's chart; an asset's keeps its money reading.
  const reading = isPersonal && selPlanet
    ? natalPlacementReading({
        planet: selPlanet.name,
        sign: selPlanet.sign,
        house: selPlanet.house,
        retrograde: selPlanet.retrograde,
        aspects: aspects
          .filter(a => a.p1.name === selPlanet.name || a.p2.name === selPlanet.name)
          .map(a => ({ other: a.p1.name === selPlanet.name ? a.p2.name : a.p1.name, type: a.aspect.name, orb: a.orb })),
      })
    : null;
  const asc = pt(chart.ascendant, RO);
  const mc = pt(chart.midheaven, RO);
  const label = centerLabel ?? (subject ? subject.toUpperCase().slice(0, 8) : 'YOU');
  const wantMoneyCard = showMoneyHouses ?? highlightMoneyHouses;

  const selRef = useRef<HTMLDivElement>(null);
  useGSAP(() => {
    if (!selected || !selRef.current) return;
    if (revealPanel.current) {
      revealPanel.current = false;
      selRef.current.scrollIntoView({ block: 'nearest', behavior: reducedMotion() ? 'auto' : 'smooth' });
    }
    if (reducedMotion()) return;
    gsap.fromTo(selRef.current, { y: 8, opacity: 0.4 }, { y: 0, opacity: 1, duration: 0.35, ease: 'power2.out', clearProps: 'transform,opacity' });
  }, { dependencies: [selected] });

  const wheel = (
    <svg viewBox={`0 0 ${size} ${size}`} className="block h-auto w-full" role="img" aria-label={title ?? 'Natal chart wheel'}>
      <circle cx={c} cy={c} r={RO} fill="#fdfcff" stroke="#d6cdf1" strokeWidth={1.5} />

      {/* Highlighted house wedges (between actual cusps) */}
      {highlight.map(h => {
        const cur = cusps[h - 1]; const nxt = cusps[h % 12];
        if (!cur || !nxt) return null;
        return sector(cur.longitude, nxt.longitude, HI, ZI, 'rgba(86,70,209,0.075)', `mh${h}`);
      })}

      {/* Zodiac ring: dividers + hand-drawn sign glyphs */}
      {SIGN_PATHS.map((d, i) => {
        const a1 = pt(i * 30, ZI), a2 = pt(i * 30, RO);
        const g = pt(i * 30 + 15, (RO + ZI) / 2);
        return (
          <g key={`z${i}`}>
            <line x1={a1.x} y1={a1.y} x2={a2.x} y2={a2.y} stroke="#e2dcf3" strokeWidth={1} />
            <path d={d} transform={`translate(${g.x.toFixed(1)},${g.y.toFixed(1)}) scale(0.82)`} fill="none" stroke="#4c3fc0" strokeWidth={1.7} strokeLinecap="round" strokeLinejoin="round" />
          </g>
        );
      })}

      {/* 5° ticks */}
      {Array.from({ length: 72 }, (_, i) => i * 5).filter(d => d % 30 !== 0).map(deg => {
        const t1 = pt(deg, ZI), t2 = pt(deg, ZI - 5);
        return <line key={`tk${deg}`} x1={t1.x} y1={t1.y} x2={t2.x} y2={t2.y} stroke="#d6cdf1" strokeWidth={0.8} />;
      })}

      <circle cx={c} cy={c} r={ZI} fill="none" stroke="#d6cdf1" strokeWidth={1} />
      <circle cx={c} cy={c} r={HI} fill="none" stroke="#e2dcf3" strokeWidth={1} />

      {/* House cusps + numbers */}
      {cusps.map(({ house, longitude }, i) => {
        const h1 = pt(longitude, AC), h2 = pt(longitude, ZI);
        const angular = i % 3 === 0;
        const nxt = cusps[(i + 1) % 12]?.longitude ?? longitude + 30;
        const span = ((nxt - longitude) % 360 + 360) % 360 || 30;
        const n = pt(longitude + span / 2, (ZI + HI) / 2 + 8);
        const hl = highlight.includes(house.number);
        return (
          <g key={`h${house.number}`}>
            <line x1={h1.x} y1={h1.y} x2={h2.x} y2={h2.y} stroke={angular ? '#a79fcb' : '#e2dcf3'} strokeWidth={angular ? 1.3 : 1} />
            <text x={n.x} y={n.y} textAnchor="middle" dominantBaseline="central" fontSize={10.5} fontFamily="system-ui, -apple-system, 'Segoe UI', sans-serif" fontWeight={hl ? 700 : 500} fill={hl ? '#4c3fc0' : '#8f88b3'}>{house.number}</text>
          </g>
        );
      })}

      {/* Aspect circle + lines */}
      <circle cx={c} cy={c} r={AC} fill="#f5f3fd" stroke="#d6cdf1" strokeWidth={1} />
      {aspects.map(({ p1, p2, aspect, orb }, idx) => {
        const q1 = pt(p1.longitude, AC), q2 = pt(p2.longitude, AC);
        const opacity = 0.35 + 0.45 * (1 - orb / aspect.orb);
        return <line key={`as${idx}`} x1={q1.x} y1={q1.y} x2={q2.x} y2={q2.y} stroke={aspect.color} strokeWidth={aspect.name === 'Conjunction' ? 1.5 : 1.2} strokeOpacity={opacity} strokeDasharray={aspect.dash} strokeLinecap="round" />;
      })}

      {/* Planets */}
      {placed.map((p) => {
        const g = pt(p.displayLongitude, PR);
        const t1 = pt(p.longitude, HI), t2 = pt(p.longitude, HI - 6);
        const isSel = selected === p.name;
        return (
          <g key={p.name}>
            <line x1={t1.x} y1={t1.y} x2={t2.x} y2={t2.y} stroke="#5646d1" strokeWidth={1.5} strokeLinecap="round" />
            <g
              className="cursor-pointer outline-none"
              role="button"
              tabIndex={0}
              aria-label={`${p.name} in ${p.sign}, house ${p.house}${p.retrograde ? ', retrograde' : ''}`}
              aria-pressed={isSel}
              onClick={() => { setSelected(isSel ? null : p.name); onPlanetClick?.(p); }}
              onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); setSelected(isSel ? null : p.name); onPlanetClick?.(p); } }}
            >
              <circle cx={g.x} cy={g.y} r={14} fill={isSel ? '#ece8fd' : 'transparent'} stroke={isSel ? '#5646d1' : 'none'} strokeWidth={1.3} />
              <path d={planetPath(p.name)} transform={`translate(${g.x.toFixed(1)},${g.y.toFixed(1)}) scale(0.85)`} fill="none" stroke="#1f1a3d" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" />
              <text x={g.x} y={g.y + 17} textAnchor="middle" fontSize={8} fontFamily="system-ui, -apple-system, 'Segoe UI', sans-serif" fill="#6a6490">{p.degree}°</text>
              {p.retrograde && <text x={g.x + 10} y={g.y - 9} fontSize={7} fontWeight={700} fontFamily="system-ui, -apple-system, 'Segoe UI', sans-serif" fill="#4c3fc0">R</text>}
              <title>{`${p.name} ${p.sign} ${fmtDeg(p)} · house ${p.house}${p.retrograde ? ' · retrograde' : ''}`}</title>
            </g>
          </g>
        );
      })}

      {/* Angles */}
      <text x={asc.x + (asc.x < c ? 14 : -14)} y={asc.y - 6} textAnchor="middle" fontSize={10} fontFamily="system-ui, -apple-system, 'Segoe UI', sans-serif" fontWeight={700} fill="#4c3fc0">ASC</text>
      <text x={mc.x + (mc.x < c ? 14 : -14)} y={mc.y + (mc.y < c ? -6 : 13)} textAnchor="middle" fontSize={10} fontFamily="system-ui, -apple-system, 'Segoe UI', sans-serif" fontWeight={700} fill="#4c3fc0">MC</text>

      {/* Centre label */}
      <text x={c} y={centerSub ? c - 6 : c} textAnchor="middle" dominantBaseline="central" fontFamily="'Bona Nova', Georgia, serif" fontSize={20} fill="#1f1a3d">{label}</text>
      {centerSub && <text x={c} y={c + 15} textAnchor="middle" dominantBaseline="central" fontSize={10.5} fontFamily="system-ui, -apple-system, 'Segoe UI', sans-serif" fill="#6a6490">{centerSub}</text>}
    </svg>
  );

  const risingIdx = Math.floor(((chart.ascendant % 360) + 360) % 360 / 30);
  const risingSign = SIGNS[risingIdx]?.name ?? '';
  const highlightNote = highlight.length > 0 && (highlight.length === 3 && MONEY.every(h => highlight.includes(h)) ? 'Money houses 2, 8 and 11 tinted' : `Houses ${highlight.join(', ')} tinted`);

  const body = (
    <div className="@container flex flex-col gap-5">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h3 className="font-display text-[24px] leading-tight text-ink">{title ?? (isPersonal ? 'Your natal chart' : `${subject} natal chart`)}</h3>
        {headExtra ?? (highlightNote && <p className="text-[14px] font-semibold text-violet-ink">{highlightNote}</p>)}
      </div>
      <div className="mx-auto w-full max-w-[520px]">{wheel}</div>
      <p className="text-center text-[14px] text-ink-muted">
        {showPositions ? 'Tap any planet, on the wheel or in the list below, to read what it means for you' : 'Tap a planet for its meaning'}
      </p>

      {selPlanet && (
        <div ref={selRef} className="flex items-start gap-3 rounded-[18px] bg-violet-wash p-4">
          <PlanetGlyph name={selPlanet.name} size={24} strokeWidth={1.6} className="mt-1 text-violet-ink" />
          <div className="flex min-w-0 flex-1 flex-col gap-1">
            <p className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5">
              <span className="font-display text-[22px] leading-tight text-ink">{selPlanet.name}</span>
              <span className="text-[15px] tabular-nums text-ink-2">{selPlanet.sign} {fmtDeg(selPlanet)}{selPlanet.retrograde ? ', retrograde' : ''}</span>
              <span className={cn('text-[14px] font-semibold', MONEY.includes(selPlanet.house) ? 'text-gold-ink' : 'text-ink-muted')}>House {selPlanet.house}{MONEY.includes(selPlanet.house) ? ', a money house' : ''}</span>
            </p>
            {reading ? (
              <div className="mt-2 flex flex-col gap-4">
                {[
                  { head: `In ${selPlanet.sign}`, body: reading.inSign },
                  { head: houseHeading(selPlanet.house), body: reading.inHouse },
                  ...(reading.retrograde ? [{ head: 'Born retrograde', body: reading.retrograde }] : []),
                ].map(part => (
                  <div key={part.head} className="flex flex-col gap-1">
                    <h4 className="text-[15px] font-semibold text-violet-ink">{part.head}</h4>
                    <p className="text-[16px] leading-relaxed text-ink-2">{part.body}</p>
                  </div>
                ))}
                {reading.aspects.length > 0 && (
                  <ReadMore key={selPlanet.name} label={`${selPlanet.name} and your other planets`}>
                    <ul className="m-0 flex list-none flex-col gap-3 p-0">
                      {reading.aspects.map(a => (
                        <li key={a.other} className="flex flex-col gap-0.5">
                          <p className="text-[15px] font-semibold text-ink">
                            {a.head}
                            {a.nature !== 'fused' && (
                              <span className={a.nature === 'flowing' ? 'text-gold-ink' : 'text-rose-ink'}>{` · ${a.nature}`}</span>
                            )}
                          </p>
                          <p className="text-[16px] leading-relaxed text-ink-2">{a.meaning}</p>
                        </li>
                      ))}
                    </ul>
                  </ReadMore>
                )}
              </div>
            ) : (
              <p className="text-[16px] leading-relaxed text-ink-2">{planetMeaning(selPlanet, isPersonal, subjectName)}</p>
            )}
          </div>
          <IconButton icon="close" label="Close" size="sm" onClick={() => setSelected(null)} className="-mr-1 -mt-1" />
        </div>
      )}

      <ul className="flex flex-wrap justify-center gap-x-5 gap-y-2 text-[14px] text-ink-2" aria-label="Aspect lines">
        <li className="inline-flex items-center gap-2"><svg width="22" height="6" aria-hidden="true"><line x1="1" y1="3" x2="21" y2="3" stroke="#c08a12" strokeWidth="2" strokeLinecap="round" /></svg>Flowing: trine, sextile</li>
        <li className="inline-flex items-center gap-2"><svg width="22" height="6" aria-hidden="true"><line x1="1" y1="3" x2="21" y2="3" stroke="#c8455a" strokeWidth="2" strokeLinecap="round" /></svg>Testing: square, opposition</li>
        <li className="inline-flex items-center gap-2"><svg width="22" height="6" aria-hidden="true"><line x1="1" y1="3" x2="21" y2="3" stroke="#5646d1" strokeWidth="2" strokeLinecap="round" /></svg>Conjunction</li>
      </ul>

      {showBigThree && (
        <dl className="grid grid-cols-3 gap-2 rounded-[18px] bg-violet-wash p-3 md:p-4">
          {[['Sun', chart.sun.sign], ['Moon', chart.moon.sign], ['Rising', risingSign]].map(([what, sign]) => (
            <div key={what} className="flex min-w-0 flex-col items-center gap-1 text-center">
              <dt className="text-[13px] font-semibold text-ink-muted">{what}</dt>
              <dd className="flex min-w-0 max-w-full items-center gap-1.5 text-violet-ink">
                <SignGlyph sign={sign} size={16} className="hidden sm:block" />
                <span className="truncate font-display text-[17px] text-ink sm:text-[19px] md:text-[21px]">{sign}</span>
              </dd>
            </div>
          ))}
        </dl>
      )}

      {showPositions && (
        <ul className="grid grid-cols-1 gap-x-6 gap-y-1 @md:grid-cols-2" aria-label="Your planets">
          {planets.map(p => (
            <li key={p.name} className="border-b border-line last:border-b-0">
              <button
                type="button"
                aria-pressed={selected === p.name}
                aria-label={`${p.name} in ${p.sign}, house ${p.house}${p.retrograde ? ', retrograde' : ''}`}
                onClick={() => { revealPanel.current = true; setSelected(p.name); onPlanetClick?.(p); }}
                className={cn('flex w-full items-center gap-2.5 rounded-[10px] px-1.5 py-2 text-left text-[15px] transition-colors hover:bg-violet-wash', selected === p.name && 'bg-violet-wash')}
              >
                <PlanetGlyph name={p.name} size={16} className="text-ink" />
                <span className="w-20 font-semibold text-ink">{p.name}</span>
                <SignGlyph sign={p.sign} size={14} className="text-violet-ink" />
                <span className="min-w-0 flex-1 truncate text-ink-2">{p.sign}</span>
                <span className={cn('shrink-0 tabular-nums', MONEY.includes(p.house) ? 'font-semibold text-gold-ink' : 'text-ink-muted')}>House {p.house}</span>
                <Icon name="chevronRight" size={16} className="shrink-0 text-ink-muted" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );

  return (
    <div className={cn('flex min-w-0 flex-col gap-5', sticky && 'lg:sticky lg:top-[88px] lg:self-start', className)}>
      <div className={cn(!bare && 'rounded-[24px] border border-line bg-vellum p-5 md:p-7')}>{body}</div>
      {wantMoneyCard && <MoneyHousesCard chart={chart} subject={subject} />}
    </div>
  );
}

/* ─────────────────────────────────────────────────────────────────────────────
   Money houses: three equal tiles (2 · 8 · 11). Each opens its full reading.
   ──────────────────────────────────────────────────────────────────────────── */
interface MoneyHousesCardProps {
  chart: NatalChart;
  subject?: string;
  title?: string;
  description?: string;
  className?: string;
}

export function MoneyHousesCard({ chart, subject, title, description, className }: MoneyHousesCardProps) {
  const isPersonal = !subject;
  const subjectName = subject ?? 'you';
  const [open, setOpen] = useState<{ label: string; sign: string; reading: FinancialHouseReading } | null>(null);

  return (
    <section className={cn('@container flex flex-col gap-5 rounded-[24px] border border-line bg-vellum p-5 md:p-7', className)}>
      <div className="flex flex-col gap-1">
        <h3 className="font-display text-[24px] leading-tight text-ink">{title ?? (isPersonal ? 'Your money houses' : `${subject}’s money houses`)}</h3>
        {description && <p className="text-[15px] text-ink-muted">{description}</p>}
      </div>
      <div className="grid grid-cols-1 gap-3 @lg:grid-cols-3">
        {MONEY.map((houseNum) => {
          const house = chart.houses[houseNum - 1];
          if (!house) return null;
          const houseInfo = MONEY_HOUSES[houseNum as keyof typeof MONEY_HOUSES];
          const reading = financialHouseReading(
            houseNum, house.sign,
            house.planets.map((p) => ({ name: p.name, symbol: p.symbol })),
            isPersonal, subjectName
          );
          return (
            <button
              key={houseNum}
              type="button"
              onClick={() => setOpen({ label: houseInfo.name, sign: house.sign, reading })}
              className="flex h-full min-w-0 flex-col items-start gap-2 rounded-[18px] bg-violet-wash p-4 text-left transition-colors hover:bg-violet-soft"
            >
              <span className="text-[14px] font-semibold text-violet-ink">House {houseNum} · {houseInfo.name}</span>
              <span className="flex items-center gap-2 text-ink">
                <SignGlyph sign={signIndex(house.sign)} size={18} className="text-violet-ink" />
                <span className="font-display text-[22px] leading-tight">{house.sign}</span>
              </span>
              <span className="mt-auto flex items-center gap-1.5 text-[14px] text-ink-2">
                {house.planets.length > 0 ? (
                  <>
                    {house.planets.map(p => <PlanetGlyph key={p.name} name={p.name} size={15} />)}
                    <span className="truncate">{house.planets.map(p => p.name).join(', ')}</span>
                  </>
                ) : 'No planets here'}
              </span>
            </button>
          );
        })}
      </div>
      {open && (
        <AstroExplainModal
          title={`${open.label}, ${open.sign}`}
          subtitle={isPersonal ? 'In your birth chart' : `In ${subjectName}’s chart`}
          lead={open.reading.headline}
          sections={[...open.reading.sections, ...open.reading.deepSections]}
          onClose={() => setOpen(null)}
        />
      )}
    </section>
  );
}
