/* eslint-disable react-refresh/only-export-components -- the readings and their small text and
   format helpers are one unit; AstroCartography imports both from here. */
// ═══════════════════════════════════════════════════════════════════════════
// The Astro Map's readings: one line, one place the member clicked (which
// lines' zones reach it, how strongly, the crossings near it and the parans on
// its latitude), one crossing, and the member's lines for one area of life.
// The numbers come from ../utils/astromap-zones, the words from the member's
// chart on the server. Each reading leads with its takeaway; the depth sits
// behind "Read more" and labelled disclosures. AstroCartography frames them:
// a side panel on wide screens, a sheet on phones.
// ═══════════════════════════════════════════════════════════════════════════
import type { ReactNode } from 'react';
import { getLineLabel, type LineRisk } from '../utils/astrocartography';
import type { CarrySection, TensePattern } from '../utils/astromap-carry';
import { type AngleAspect } from '../utils/astromap-aspects';
import {
  CROSSING_KM,
  THEMES,
  ZONE_KM,
  formatKm,
  houseArea,
  lineName,
  pairName,
  placeTop,
  themeLabel,
  type ChartAt,
  type Crossing,
  type HouseMove,
  type LineRef,
  type NearCrossing,
  type NearLine,
  type NearParan,
  type Overlap,
  type PairReading,
  type PersonalTheme,
  type PlaceTheme,
  type ThemeId,
  type ThemeInfo,
  type ThemeLevel,
  type ZoneBand,
} from '../utils/astromap-zones';
import { Button, Disclosure, Icon, IconButton, Label, Mark, Meter, ReadMore, StateLabel, cn, type MarkKind } from '../redesign/ui';
import { PlanetGlyph } from './ui/Glyph';

/* ─── Shared pieces ──────────────────────────────────────────────────────── */

/** What a line is for the member: supportive (gold), testing (rose) or neither. */
export type Tone = 'flow' | 'test' | 'rest';

/**
 * The text colour of a tone. The natal map's other lines are the member's own
 * (violet); the live map's are the sky's, so they stay muted.
 */
export function toneClass(tone: Tone, night = false, own = true): string {
  if (tone === 'flow') return night ? 'text-gold-bright' : 'text-gold-ink';
  if (tone === 'test') return night ? 'text-rose-bright' : 'text-rose-ink';
  if (own) return night ? 'text-night-ink-2' : 'text-violet-ink';
  return night ? 'text-night-muted' : 'text-ink-muted';
}

const TONE_WORD: Readonly<Record<Tone, string>> = { flow: 'A supportive line', test: 'A testing line', rest: 'A neutral line' };
const TONE_MARK: Readonly<Record<Tone, MarkKind>> = { flow: 'flow', test: 'test', rest: 'rest' };

/** The app's house style has no em dashes: a single one becomes a colon (a comma beside another colon), a pair becomes commas. */
export function plainText(text: string): string {
  return text
    .split(/(?<=[.!?])\s+/)
    .map(sentence => {
      const parts = sentence.split(/\s*—\s*/);
      // A sentence that already has a colon takes a comma instead of a second one.
      if (parts.length === 2) return `${parts[0]}${parts[1]?.includes(':') || parts[0]?.includes(':') ? ',' : ':'} ${parts[1]}`;
      return parts.length > 2 ? parts.join(', ') : sentence;
    })
    .join(' ');
}

/** The takeaway (the first sentence, or two when the first is short) and the rest. */
export function splitLead(text: string, min = 80): [string, string] {
  const boundary = /[.!?](?=\s+[A-Z"(])/g;
  let match: RegExpExecArray | null;
  while ((match = boundary.exec(text))) {
    const end = match.index + 1;
    if (end >= min) return [text.slice(0, end), text.slice(end).trim()];
  }
  return [text, ''];
}

/** A takeaway paragraph with the rest of the text one tap away. Nothing is cut. */
export function LeadText({ text, night, className }: { text: string; night?: boolean; className?: string }) {
  const [lead, rest] = splitLead(plainText(text));
  return (
    <div className={cn('flex flex-col gap-1', className)}>
      <p className={cn('text-[17px] leading-relaxed [text-wrap:pretty]', night ? 'text-night-ink' : 'text-ink-soft')}>{lead}</p>
      {rest && (
        <ReadMore tone={night ? 'night' : 'light'}>
          <p className={cn('text-[17px] leading-relaxed [text-wrap:pretty]', night ? 'text-night-ink-2' : 'text-ink-soft')}>{rest}</p>
        </ReadMore>
      )}
    </div>
  );
}

function SubHeading({ children, night }: { children: ReactNode; night?: boolean }) {
  return <h3 className={cn('text-[16px] font-semibold', night ? 'text-night-ink' : 'text-ink')}>{children}</h3>;
}

/** The planets as the app's own drawn glyphs, hidden from screen readers where the name is written beside them. */
export function Glyphs({ planets, size = 20, className }: { planets: readonly string[]; size?: number; className?: string }) {
  return (
    <span aria-hidden="true" className={cn('inline-flex shrink-0 items-center gap-0.5', className)}>
      {planets.map(planet => <PlanetGlyph key={planet} name={planet} size={size} />)}
    </span>
  );
}

/** A reading's title row in the wide side panel (a sheet brings its own). */
export function ReadingHeader({ title, meta, planets = [], tone = 'rest', own = true, night, onClose, closeLabel = 'Close this reading' }: {
  title: string;
  meta?: ReactNode;
  planets?: readonly string[];
  tone?: Tone;
  own?: boolean;
  night?: boolean;
  onClose: () => void;
  closeLabel?: string;
}) {
  return (
    <div className="flex items-start gap-3">
      {planets.length > 0 && <Glyphs planets={planets} size={26} className={cn('mt-1', toneClass(tone, night, own))} />}
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <h2 className={cn('font-display text-[27px] leading-[1.12] [text-wrap:balance]', night ? 'text-night-ink' : 'text-ink')}>{title}</h2>
        {meta && <p className={cn('text-[14px] tabular-nums', night ? 'text-night-muted' : 'text-ink-muted')}>{meta}</p>}
      </div>
      <IconButton icon="close" label={closeLabel} tone={night ? 'night' : 'light'} onClick={onClose} className="-mr-2 -mt-1" />
    </div>
  );
}

const LEVEL_WORD: Readonly<Record<ThemeLevel, string>> = { strong: 'strong', moderate: 'moderate', mild: 'mild' };

function LevelWord({ kind, level }: { kind: 'good' | 'caution'; level: ThemeLevel }) {
  return <span className={cn('text-[14px] font-semibold', kind === 'good' ? 'text-gold-ink' : 'text-rose-ink')}>{LEVEL_WORD[level]}</span>;
}

const BAND_WORD: Readonly<Record<ZoneBand, string>> = { line: 'On the line', zone: 'In its zone', edge: 'Zone edge' };

export const formatLatitude = (latitude: number): string => `${Math.abs(latitude).toFixed(1)}°${latitude >= 0 ? 'N' : 'S'}`;
export const formatPlace = (latitude: number, longitude: number): string =>
  `${formatLatitude(latitude)} ${Math.abs(longitude).toFixed(1)}°${longitude >= 0 ? 'E' : 'W'}`;

export const ordinal = (n: number): string => {
  const teen = n % 100 >= 11 && n % 100 <= 13;
  return `${n}${teen ? 'th' : (['th', 'st', 'nd', 'rd'][n % 10] ?? 'th')}`;
};
const named = (planet: string): string => (planet === 'Sun' || planet === 'Moon' ? `the ${planet}` : planet);

/* ─── One line ───────────────────────────────────────────────────────────── */

const RISK_WORD: Readonly<Record<LineRisk['health']['level'], string>> = { high: 'high', moderate: 'moderate', low: 'low', none: '' };

function RiskRow({ label, risk, night }: { label: string; risk: LineRisk['health']; night?: boolean }) {
  const pressing = risk.level === 'high' || risk.level === 'moderate';
  return (
    <div className="flex flex-col gap-1">
      <p className="flex flex-wrap items-baseline gap-x-2">
        <StateLabel kind={pressing ? 'test' : 'rest'} tone={night ? 'night' : 'light'} className="text-[15px]">{label}</StateLabel>
        <span className={cn('text-[14px] font-semibold', pressing ? (night ? 'text-rose-bright' : 'text-rose-ink') : night ? 'text-night-muted' : 'text-ink-muted')}>{RISK_WORD[risk.level]}</span>
      </p>
      {risk.warning && <p className={cn('text-[15px] leading-relaxed', night ? 'text-night-ink-2' : 'text-ink-2')}>{plainText(risk.warning)}</p>}
    </div>
  );
}

/** A line's reading: what it brings, what it is best for, what to watch, and (Pro) what it means for the member. */
export function LineReading({ interp, risks, tone, live, mundane, themes, themesReady, pro, night }: {
  interp: { keywords: string; interpretation: string; bestFor: string; caution: string };
  risks: LineRisk;
  tone: Tone;
  /** The live map: the sky's line, read for the world first. */
  live?: boolean;
  mundane?: string;
  themes: readonly PersonalTheme[];
  themesReady: boolean;
  pro: boolean;
  night?: boolean;
}) {
  const surface = night ? 'night' : 'light';
  return (
    <div className="flex flex-col gap-7">
      <div className="flex flex-col gap-2">
        <p className={cn('text-[16px] font-semibold leading-snug', night ? 'text-gold-bright' : 'text-violet-ink')}>{plainText(interp.keywords)}</p>
        <StateLabel kind={TONE_MARK[tone]} tone={surface} className="text-[15px]">{TONE_WORD[tone]}</StateLabel>
      </div>
      {live && mundane && (
        <div className="flex flex-col gap-2">
          <SubHeading night={night}>For the world right now</SubHeading>
          <LeadText text={mundane} night={night} />
        </div>
      )}
      <div className="flex flex-col gap-2">
        {live && <SubHeading night={night}>If you are under this line right now</SubHeading>}
        <LeadText text={interp.interpretation} night={night} />
      </div>
      <dl className="flex flex-col gap-5">
        <div className="flex flex-col gap-1">
          <dt><StateLabel kind="flow" tone={surface} className="text-[15px]">Best for</StateLabel></dt>
          <dd className={cn('text-[16px] leading-relaxed', night ? 'text-night-ink-2' : 'text-ink-2')}>{plainText(interp.bestFor)}</dd>
        </div>
        <div className="flex flex-col gap-1">
          <dt><StateLabel kind="test" tone={surface} className="text-[15px]">Take care</StateLabel></dt>
          <dd className={cn('text-[16px] leading-relaxed', night ? 'text-night-ink-2' : 'text-ink-2')}>{plainText(interp.caution)}</dd>
        </div>
      </dl>
      {(risks.health.level !== 'none' || risks.finance.level !== 'none') && (
        <div className="flex flex-col gap-4">
          {risks.health.level !== 'none' && <RiskRow label="Health" risk={risks.health} night={night} />}
          {risks.finance.level !== 'none' && <RiskRow label="Money" risk={risks.finance} night={night} />}
        </div>
      )}
      {pro && themesReady && <LineThemes themes={themes} />}
      {pro && <ZoneNote />}
    </div>
  );
}

/** A line's themes from the member's chart: good for, and watch for, each with its reasons. */
export function LineThemes({ themes }: { themes: readonly PersonalTheme[] }) {
  const good = themes.filter(theme => theme.kind === 'good').slice(0, 4);
  const caution = themes.filter(theme => theme.kind === 'caution').slice(0, 3);
  const column = (kind: 'good' | 'caution', list: readonly PersonalTheme[]) => (
    <div className="flex flex-col gap-3">
      <StateLabel kind={kind === 'good' ? 'flow' : 'test'} className="text-[15px]">
        {kind === 'good' ? 'For you, good for' : 'For you, watch for'}
      </StateLabel>
      {list.length === 0 ? (
        <p className="text-[15px] leading-relaxed text-ink-2">
          {kind === 'good' ? 'Nothing stands out as a gift on this line for you.' : 'Nothing on this line stands out as a risk for you.'}
        </p>
      ) : (
        <ul className="flex flex-col gap-3">
          {list.map(theme => (
            <li key={theme.id} className="flex flex-col gap-0.5">
              <p className="flex flex-wrap items-baseline gap-x-2">
                <span className="text-[16px] font-semibold text-ink">{themeLabel(theme.id)}</span>
                <LevelWord kind={kind} level={theme.level} />
              </p>
              {theme.why.length > 0 && <p className="text-[15px] leading-relaxed text-ink-2">{theme.why.join('. ')}.</p>}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
  return (
    <div className="flex flex-col gap-6">
      {column('good', good)}
      {column('caution', caution)}
    </div>
  );
}

/** How far a line's pull reaches. */
export function ZoneNote() {
  return (
    <p className="text-[14px] leading-relaxed text-ink-muted">
      A line's pull is strongest within about {formatKm(ZONE_KM.line)} of it, clear to about {formatKm(ZONE_KM.zone)} and faint out to {formatKm(ZONE_KM.edge)}.
    </p>
  );
}

/* ─── One place ──────────────────────────────────────────────────────────── */

function PlaceThemes({ themes }: { themes: readonly PlaceTheme[] }) {
  const { good, caution } = placeTop(themes);
  const column = (kind: 'good' | 'caution', list: readonly PlaceTheme[]) => (
    <div className="flex flex-col gap-2.5">
      <StateLabel kind={kind === 'good' ? 'flow' : 'test'} className="text-[15px]">{kind === 'good' ? 'Here, good for' : 'Here, watch for'}</StateLabel>
      {list.length === 0 ? (
        <p className="text-[15px] leading-relaxed text-ink-2">
          {kind === 'good' ? 'No area of life is singled out for the better here.' : 'Nothing here stands out as a risk for you.'}
        </p>
      ) : (
        <ul className="flex flex-col gap-2">
          {list.map(theme => (
            <li key={theme.id} className="flex flex-col">
              <p className="flex flex-wrap items-baseline gap-x-2">
                <span className="text-[17px] font-semibold text-ink">{themeLabel(theme.id)}</span>
                <LevelWord kind={kind} level={theme.level} />
              </p>
              <p className="text-[14px] leading-snug text-ink-muted">from {theme.from.join(', ')}</p>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
  return (
    <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-1">
      {column('good', good)}
      {column('caution', caution)}
    </div>
  );
}

/** "the Sun stood on the Midheaven", or without the verb: "Pluto on the Ascendant". */
const stood = ({ planet, lineType }: LineRef, verb = true): string =>
  `${planet === 'Sun' || planet === 'Moon' ? `the ${planet}` : planet}${verb ? ' stood' : ''} on the ${getLineLabel(lineType)}`;

/** A line whose zone reaches a place, with what it means for the member. */
export interface PlaceLine extends NearLine {
  themes: readonly PersonalTheme[];
}

export interface PlaceReadingView {
  latitude: number;
  longitude: number;
  name: string | null;
  verdict: string;
  /** Lines whose zone reaches the place, nearest first. */
  lines: readonly PlaceLine[];
  themes: readonly PlaceTheme[];
  /** Pairs of lines whose zones overlap here, the strongest blend first. */
  overlaps: readonly Overlap[];
  /** The birth chart cast for this place, against the birth place. */
  relocated: { here: ChartAt; natal: ChartAt; moves: readonly HouseMove[] } | null;
  /** What the birth chart brings everywhere: partners, love and feelings, in this place's houses. */
  carry: readonly CarrySection[];
  /** The birth chart's tense patterns, in this place's houses. */
  tense: readonly TensePattern[];
  /** How far this place is from the birthplace. */
  fromBirthplace: number;
  /** The planets' aspects to this place's own angles (aspect lines), closest first, with what they bring. */
  aspects: readonly (AngleAspect & { themes: readonly PersonalTheme[] })[];
  crossings: readonly NearCrossing[];
  parans: readonly NearParan[];
}

/** Which side of the line a place is on, and what the literature says of that side. */
function sideNote(line: PlaceLine): string {
  const where = `${line.degrees.toFixed(1)}° from the ${getLineLabel(line.lineType)}`;
  return line.side === 'west'
    ? `West of the line: ${named(line.planet)} ${where}, still on the angular side (the ${ordinal(line.house)}-house side).`
    : `East of the line: ${named(line.planet)} ${where}, just past the angle (the ${ordinal(line.house)}-house side).`;
}

/** The line's top themes for the member, in a few words. */
function themeSummary(themes: readonly PersonalTheme[]): string {
  const good = themes.filter(theme => theme.kind === 'good').slice(0, 2).map(theme => `${themeLabel(theme.id).toLowerCase()} (${theme.level})`);
  const caution = themes.filter(theme => theme.kind === 'caution').slice(0, 1).map(theme => `${themeLabel(theme.id).toLowerCase()} (${theme.level})`);
  const parts = [good.length > 0 ? `good for ${good.join(', ')}` : '', caution.length > 0 ? `watch ${caution.join(', ')}` : ''].filter(Boolean);
  return parts.length > 0 ? ` For you: ${parts.join('; ')}.` : '';
}

const ASPECT_VERBS: Readonly<Record<AngleAspect['kind'], string>> = { Square: 'squares', Trine: 'trines', Sextile: 'is sextile to' };
const ASPECT_WORDS: Readonly<Record<AngleAspect['kind'], string>> = { Square: 'square', Trine: 'trine', Sextile: 'sextile' };

/** What a planet's aspect to this place's angle brings, for the member. */
function angleAspectText(aspect: AngleAspect & { themes: readonly PersonalTheme[] }): string {
  const angle = aspect.angle === 'ASC' ? 'Ascendant' : 'Midheaven';
  const area = aspect.angle === 'ASC' ? 'self and partners' : 'career and home';
  const side = aspect.kind === 'Square' ? `its harder side presses on ${area} here` : `its easier side supports ${area} here`;
  const themes = aspect.themes.map(theme => `${themeLabel(theme.id).toLowerCase()} (${theme.level})`);
  const forYou = themes.length > 0 ? ` For you: ${aspect.kind === 'Square' ? 'watch' : 'good for'} ${themes.join(', ')}.` : '';
  return `${named(aspect.planet)} ${ASPECT_VERBS[aspect.kind]} this place's ${angle}, ${aspect.orb.toFixed(1)}° from exact: ${side}.${forYou}`;
}

/** Close enough to the birthplace that the chart there is almost the birth chart. */
const NEAR_BIRTHPLACE_KM = 400;

/** What the birth chart brings everywhere, as it stands at this place. */
function CarryEverywhere({ reading }: { reading: PlaceReadingView }) {
  return (
    <div className="flex flex-col gap-4 pt-1">
      <p className="text-[15px] leading-relaxed text-ink-2">
        Your birth chart goes with you everywhere. A place does not remove its patterns: it turns some planets up (the lines
        above) and moves them into other houses, the parts of life they work through. Here is how yours stand at this place.
      </p>
      {reading.fromBirthplace < NEAR_BIRTHPLACE_KM && (
        <p className="text-[15px] leading-relaxed text-ink-2">
          This place is {formatKm(reading.fromBirthplace)} from where you were born, so your chart here is almost your birth chart:
          everything in it plays out as it was set at birth. Being near home also brings you near your family, your history and
          your old patterns, which can colour how a place feels, whatever the lines say.
        </p>
      )}
      {reading.tense.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <StateLabel kind="test" className="text-[15px]">Your tense patterns here</StateLabel>
          {reading.tense.map(pattern => (
            <p key={pattern.planets.join('-')} className="text-[15px] leading-relaxed text-ink-2">{pattern.text}</p>
          ))}
        </div>
      )}
      {reading.carry.map(section => (
        <div key={section.title} className="flex flex-col gap-1">
          <SubHeading>{section.title}</SubHeading>
          {section.lines.map((line, index) => (
            <p key={index} className="text-[15px] leading-relaxed text-ink-2">{line}</p>
          ))}
        </div>
      ))}
    </div>
  );
}

/** How two overlapping lines share a place: by distance, the nearer leading. */
function leanOf({ a, b }: Overlap): string {
  const [near, far] = a.km <= b.km ? [a, b] : [b, a];
  return near.strength - far.strength < 0.15
    ? `Both reach here about equally (${formatKm(near.km)} and ${formatKm(far.km)}), so they blend evenly.`
    : `You are nearer your ${lineName(near)} line (${formatKm(near.km)}) than your ${lineName(far)} line (${formatKm(far.km)}), so ${named(near.planet)} leads the mix and ${named(far.planet)} colours it.`;
}

/** A row that opens another reading: glyphs, a name, a value, and its note. */
function OpenRow({ planets, tone, title, value, note, onClick, children }: {
  planets: readonly string[];
  tone: Tone;
  title: string;
  value?: ReactNode;
  note?: ReactNode;
  onClick: () => void;
  children?: ReactNode;
}) {
  return (
    <button type="button" onClick={onClick} className="flex w-full items-start gap-3 rounded-[14px] px-3 py-3 text-left transition-colors duration-200 hover:bg-mist">
      <Glyphs planets={planets} size={20} className={cn('mt-0.5', toneClass(tone))} />
      <span className="flex min-w-0 flex-1 flex-col gap-1.5">
        <span className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-0.5">
          <span className="text-[16px] font-semibold text-ink">{title}</span>
          {value && <span className="text-[14px] tabular-nums text-ink-muted">{value}</span>}
        </span>
        {children}
        {note && <span className="text-[14px] leading-snug text-ink-2">{note}</span>}
      </span>
      <Icon name="chevronRight" size={18} className="mt-0.5 text-ink-muted" />
    </button>
  );
}

export function placeTitle(reading: PlaceReadingView): string {
  return reading.name ?? formatPlace(reading.latitude, reading.longitude);
}

export function PlacePanel({ reading, pairs, toneOf, themesReady, onSelectLine, onSelectCrossing }: {
  reading: PlaceReadingView;
  pairs: Readonly<Record<string, PairReading>>;
  toneOf: (line: LineRef) => Tone;
  themesReady: boolean;
  onSelectLine: (line: LineRef) => void;
  onSelectCrossing: (crossing: Crossing) => void;
}) {
  const reaching = reading.lines.filter((line): line is PlaceLine & { band: ZoneBand } => line.band !== null);
  const pairTone = (crossing: Crossing): Tone => {
    const main = pairs[crossing.pair]?.themes[0];
    return main ? (main.kind === 'good' ? 'flow' : 'test') : 'rest';
  };
  return (
    <div className="flex flex-col gap-8">
      {themesReady && reaching.length > 0 ? (
        <PlaceThemes themes={reading.themes} />
      ) : (
        !themesReady && reaching.length > 0 && (
          <p className="text-[15px] leading-relaxed text-ink-2">Your personal reading of these lines is still loading, or could not be loaded. Reload the page to try again.</p>
        )
      )}

      <section className="flex flex-col gap-3">
        <SubHeading>Your lines here</SubHeading>
        <LeadText text={reading.verdict} />
        {reaching.length > 0 && (
          <ul className="-mx-3 flex flex-col gap-0.5">
            {reaching.map(line => (
              <li key={lineName(line)}>
                <OpenRow
                  planets={[line.planet]}
                  tone={toneOf(line)}
                  title={`${line.planet} ${line.lineType}`}
                  value={`${BAND_WORD[line.band]} · ${formatKm(line.km)}`}
                  note={`${sideNote(line)}${themeSummary(line.themes)}`}
                  onClick={() => onSelectLine(line)}
                >
                  <Meter value={line.strength * 100} className="h-1.5 max-w-[180px]" />
                </OpenRow>
              </li>
            ))}
          </ul>
        )}
      </section>

      {reading.crossings.length > 0 && (
        <section className="flex flex-col gap-2">
          <SubHeading>Where your lines cross, near here</SubHeading>
          <ul className="-mx-3 flex flex-col gap-0.5">
            {reading.crossings.map(({ crossing, km }) => (
              <li key={crossing.id}>
                <OpenRow
                  planets={[crossing.a.planet, crossing.b.planet]}
                  tone={pairTone(crossing)}
                  title={pairName(crossing)}
                  value={`${formatKm(km)} away`}
                  note={<>{lineName(crossing.a)} × {lineName(crossing.b)}{pairs[crossing.pair] ? `. ${pairs[crossing.pair]?.text}` : ''}</>}
                  onClick={() => onSelectCrossing(crossing)}
                />
              </li>
            ))}
          </ul>
        </section>
      )}

      <div className="flex flex-col gap-1">
        {reading.overlaps.length > 0 && (
          <Disclosure title="Where your zones overlap">
            <div className="flex flex-col gap-4 pb-3 pt-1">
              <p className="text-[15px] leading-relaxed text-ink-2">Most places sit in more than one zone, and the mix of the lines says more than any one of them.</p>
              {reading.overlaps.map(overlap => {
                const pair = pairs[overlap.pair];
                return (
                  <div key={overlap.pair} className="flex flex-col gap-1">
                    <p className="flex items-center gap-2 text-[16px] font-semibold text-ink">
                      <Glyphs planets={[overlap.a.planet, overlap.b.planet]} size={18} className="text-violet-ink" />
                      {lineName(overlap.a)} + {lineName(overlap.b)}
                    </p>
                    <p className="text-[15px] leading-relaxed text-ink-2">{leanOf(overlap)}{pair ? ` ${pair.text} ${pair.note}` : ''}</p>
                  </div>
                );
              })}
            </div>
          </Disclosure>
        )}
        {(reading.carry.length > 0 || reading.tense.length > 0) && (
          <Disclosure title="What you carry everywhere">
            <div className="pb-3"><CarryEverywhere reading={reading} /></div>
          </Disclosure>
        )}
        {reading.parans.length > 0 && (
          <Disclosure title="On your latitude (parans)">
            <div className="flex flex-col gap-2 pb-3 pt-1">
              <p className="text-[15px] leading-relaxed text-ink-2">A crossing's pairing runs around the world along its latitude, more softly than at the crossing itself.</p>
              <ul className="-mx-3 flex flex-col gap-0.5">
                {reading.parans.map(({ crossing, degrees }) => (
                  <li key={crossing.id}>
                    <OpenRow
                      planets={[crossing.a.planet, crossing.b.planet]}
                      tone={pairTone(crossing)}
                      title={pairName(crossing)}
                      value={formatLatitude(crossing.latitude)}
                      note={<>({lineName(crossing.a)} × {lineName(crossing.b)}) {degrees < 1 ? 'within its 1° orb' : 'just outside its orb, faint'}{pairs[crossing.pair] ? `: ${pairs[crossing.pair]?.text.split('. ')[0]}.` : ''}</>}
                      onClick={() => onSelectCrossing(crossing)}
                    />
                  </li>
                ))}
              </ul>
            </div>
          </Disclosure>
        )}
        {reading.aspects.length > 0 && (
          <Disclosure title="Your planets and this place's angles">
            <div className="flex flex-col gap-3 pb-3 pt-1">
              <p className="text-[15px] leading-relaxed text-ink-2">
                Between the main lines, your planets also make aspects to this place's own Ascendant and Midheaven (the dotted
                aspect lines). They count less than the main lines, within 3° of exact.
              </p>
              <ul className="flex flex-col gap-3">
                {reading.aspects.map(aspect => (
                  <li key={`${aspect.planet}-${aspect.kind}-${aspect.angle}`} className="flex flex-col gap-0.5">
                    <p className={cn('flex items-center gap-2 text-[16px] font-semibold', aspect.kind === 'Square' ? 'text-rose-ink' : 'text-gold-ink')}>
                      <Glyphs planets={[aspect.planet]} size={18} />
                      <span className="text-ink">{aspect.planet} {ASPECT_WORDS[aspect.kind]} {aspect.angle}</span>
                    </p>
                    <p className="text-[15px] leading-relaxed text-ink-2">{angleAspectText(aspect)}</p>
                  </li>
                ))}
              </ul>
            </div>
          </Disclosure>
        )}
        {reading.relocated && (
          <Disclosure title="Your chart here (relocated)">
            <div className="flex flex-col gap-3 pb-3 pt-1">
              <p className="text-[15px] leading-relaxed text-ink-2">
                Cast for this place, your birth chart has its Ascendant in {reading.relocated.here.ascendantSign} and its Midheaven
                in {reading.relocated.here.midheavenSign} (at your birthplace: {reading.relocated.natal.ascendantSign} and {reading.relocated.natal.midheavenSign}).
                {reading.relocated.moves.length === 0 ? ' Every planet stays in its birth house here.' : ' These planets work through other houses here:'}
              </p>
              {reading.relocated.moves.length > 0 && (
                <ul className="flex flex-col gap-2">
                  {reading.relocated.moves.map(move => (
                    <li key={move.planet} className="flex items-start gap-2.5 text-[15px] leading-relaxed text-ink-2">
                      <Glyphs planets={[move.planet]} size={18} className="mt-1 text-violet-ink" />
                      <span><span className="font-semibold text-ink">{move.planet}</span>: from your {ordinal(move.from)} house into your {ordinal(move.to)}, so here it acts on {houseArea(move.to)}.</span>
                    </li>
                  ))}
                </ul>
              )}
              <p className="text-[14px] leading-relaxed text-ink-muted">
                The lines show which planets stand out here; the relocated houses show which areas of life your planets work through here.
                Lines follow where a planet really stands in the sky, houses its zodiac degree, so a planet far from the ecliptic (often
                Pluto, sometimes the Moon or Venus) can sit in the next house in the chart than its line suggests: Astrodienst notes the
                same, its maps count a planet's latitude and its charts do not.
              </p>
            </div>
          </Disclosure>
        )}
        <Disclosure title="Sources and method">
          <p className="pb-3 pt-1 text-[14px] leading-relaxed text-ink-muted">
            Zones follow the astrocartography orbs: strongest within {formatKm(ZONE_KM.line)} of a line, clear to {formatKm(ZONE_KM.zone)},
            faint to {formatKm(ZONE_KM.edge)}; crossings within {formatKm(CROSSING_KM)}. West of a line its planet is still on the angular
            side, which Jim Lewis held stronger ("west was best"); east of it the planet has just passed the angle, where Gauquelin's birth
            statistics found planets most marked. Symbolic astrology, not a measured effect.
          </p>
        </Disclosure>
      </div>
    </div>
  );
}

/* ─── One crossing ───────────────────────────────────────────────────────── */

export function crossingTitle(crossing: Crossing): string {
  return `${pairName(crossing)} crossing`;
}

export function crossingMeta(crossing: Crossing): string {
  return `${lineName(crossing.a)} × ${lineName(crossing.b)} · ${formatPlace(crossing.latitude, crossing.longitude)}`;
}

export function CrossingPanel({ crossing, pair }: { crossing: Crossing; pair: PairReading | undefined }) {
  const themes = pair?.themes ?? [];
  return (
    <div className="flex flex-col gap-6">
      {pair && <p className="text-[18px] leading-relaxed text-ink [text-wrap:pretty]">{pair.text}</p>}
      <p className="text-[16px] leading-relaxed text-ink-2">
        Here, at the moment you were born, {stood(crossing.a)} and {stood(crossing.b, false)}: both planets on an angle at once.
      </p>
      {pair && <p className="text-[16px] leading-relaxed text-ink-2">{pair.note}</p>}
      {themes.length > 0 && (
        <ul className="flex flex-col gap-2">
          {themes.map(theme => (
            <li key={theme.id} className="flex flex-wrap items-baseline gap-x-2">
              <StateLabel kind={theme.kind === 'good' ? 'flow' : 'test'} className="text-[16px]">
                <span className="text-ink">{themeLabel(theme.id)}</span>
              </StateLabel>
              <LevelWord kind={theme.kind} level={theme.level} />
            </li>
          ))}
        </ul>
      )}
      <p className="text-[14px] leading-relaxed text-ink-muted">
        The pairing is strongest within about {formatKm(CROSSING_KM)} of this point. It also runs around the world along{' '}
        {formatLatitude(crossing.latitude)} (the dashed line): within about 1° of that latitude you feel a milder version of it,
        its paran, wherever you are on it.
      </p>
    </div>
  );
}

/* ─── Areas of life ──────────────────────────────────────────────────────── */

export function ThemePicker({ value, onChange }: { value: ThemeId | null; onChange: (theme: ThemeId | null) => void }) {
  const option = (theme: ThemeInfo) => {
    const on = value === theme.id;
    const good = theme.kind === 'good';
    return (
      <button
        key={theme.id}
        type="button"
        onClick={() => onChange(on ? null : theme.id)}
        aria-pressed={on}
        className={cn(
          'inline-flex min-h-10 items-center gap-2 rounded-[12px] px-3 text-[15px] font-semibold transition-colors duration-200',
          on
            ? good ? 'bg-gold-soft text-gold-ink shadow-[inset_0_0_0_1.5px_var(--color-gold-ring)]' : 'bg-rose-soft text-rose-ink shadow-[inset_0_0_0_1.5px_var(--color-rose)]'
            : 'bg-mist text-ink-2 hover:bg-haze hover:text-ink',
        )}
      >
        <Mark kind={good ? 'flow' : 'test'} className="size-[9px]" />
        {theme.label}
      </button>
    );
  };
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-2">
        <Label tone="muted">Good for</Label>
        <div className="flex flex-wrap gap-2">{THEMES.filter(theme => theme.kind === 'good').map(option)}</div>
      </div>
      <div className="flex flex-col gap-2">
        <Label tone="muted">Watch for</Label>
        <div className="flex flex-wrap gap-2">{THEMES.filter(theme => theme.kind === 'caution').map(option)}</div>
      </div>
    </div>
  );
}

export interface ThemeLine extends LineRef {
  theme: PersonalTheme;
}

export function themeTitle(theme: ThemeId): string {
  return `Your lines for ${themeLabel(theme).toLowerCase()}`;
}

export function themeMeta(theme: ThemeId): string {
  return THEMES.find(info => info.id === theme)?.kind === 'caution' ? 'Where to take care, from your chart' : 'Where this goes best for you, from your chart';
}

/** The member's lines for one area of life, strongest first. */
export function ThemeLines({ theme, lines, toneOf, onSelect }: {
  theme: ThemeId;
  lines: readonly ThemeLine[];
  toneOf: (line: LineRef) => Tone;
  onSelect: (line: LineRef) => void;
}) {
  const kind = THEMES.find(info => info.id === theme)?.kind ?? 'good';
  if (lines.length === 0) return <p className="text-[16px] text-ink-2">None of your lines stands out for this.</p>;
  return (
    <ul className="-mx-3 flex flex-col gap-0.5">
      {lines.slice(0, 8).map(line => (
        <li key={lineName(line)}>
          <OpenRow
            planets={[line.planet]}
            tone={toneOf(line)}
            title={`${line.planet} ${line.lineType}, ${getLineLabel(line.lineType)}`}
            value={<LevelWord kind={kind} level={line.theme.level} />}
            note={line.theme.why[0] ? `${line.theme.why.join('. ')}.` : undefined}
            onClick={() => onSelect(line)}
          />
        </li>
      ))}
    </ul>
  );
}

/** What a free member is missing, with the way to get it. */
export function ProTeaser({ onUpgrade }: { onUpgrade?: () => void }) {
  return (
    <div className="flex flex-col items-start gap-4 rounded-[24px] border border-line bg-vellum p-5 md:p-7">
      <h3 className="font-display text-[24px] leading-tight text-ink">Your map, read from your chart</h3>
      <p className="text-[16px] leading-relaxed text-ink-2">
        With Pro you click any place and read what it brings you, see which lines are good for love, career, money or a move and which are
        risky, and read where your lines cross.
      </p>
      {onUpgrade && (
        <Button icon="crown" onClick={onUpgrade}>
          Upgrade
        </Button>
      )}
    </div>
  );
}
