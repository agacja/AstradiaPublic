// Reduces the private daily research curves (scripts/data/curve-<SYM>.json)
// to the only form that may be published: one rounded point per calendar
// month. Daily bot-versus-hold values let a reader divide one day's return by
// the other and recover the simulated position for every day, so the daily
// files must never reach the browser build.
//
// Run: npm run export:public-curves
import { readdirSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export interface CurvePoint { t: string; bot: number; hold: number }
export interface CurveFile {
  scoringVersion?: string;
  symbol: string;
  generated: string;
  days: number;
  oosStartDate: string;
  full: CurvePoint[];
  test: CurvePoint[];
}

export const SIGNIFICANT_DIGITS = 3;

export function roundSignificant(value: number, digits = SIGNIFICANT_DIGITS): number {
  if (!Number.isFinite(value) || value === 0) return 0;
  return Number(value.toPrecision(digits));
}

/** First day, then the last available day of every calendar month. Values are
 *  rebased to the first day and rounded, so neither the daily path nor the
 *  private file's absolute level survives. */
export function monthEndPoints(points: CurvePoint[]): CurvePoint[] {
  if (points.length === 0) return [];
  const first = points[0];
  const lastOfMonth = new Map<string, CurvePoint>();
  for (const p of points) lastOfMonth.set(p.t.slice(0, 7), p);
  const kept = [first, ...[...lastOfMonth.values()].filter(p => p.t !== first.t)];
  return kept.map(p => ({
    t: p.t,
    bot: roundSignificant(p.bot / first.bot),
    hold: roundSignificant(p.hold / first.hold),
  }));
}

export function reduceCurve(file: CurveFile): CurveFile {
  return {
    ...(file.scoringVersion ? { scoringVersion: file.scoringVersion } : {}),
    symbol: file.symbol,
    generated: file.generated,
    days: file.days,
    oosStartDate: file.oosStartDate,
    full: monthEndPoints(file.full),
    test: monthEndPoints(file.test),
  };
}

const here = dirname(fileURLToPath(import.meta.url));
export const PRIVATE_DIR = join(here, 'data');
export const PUBLIC_DIR = join(here, '..', 'src', 'data', 'public-curves');

export function exportAll(): string[] {
  mkdirSync(PUBLIC_DIR, { recursive: true });
  const written: string[] = [];
  for (const name of readdirSync(PRIVATE_DIR).sort()) {
    const match = /^curve-([A-Z0-9]+)\.json$/.exec(name);
    if (!match) continue;
    const reduced = reduceCurve(JSON.parse(readFileSync(join(PRIVATE_DIR, name), 'utf8')) as CurveFile);
    const target = join(PUBLIC_DIR, `${match[1]}.json`);
    writeFileSync(target, `${JSON.stringify(reduced)}\n`);
    written.push(target);
  }
  return written;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  for (const file of exportAll()) console.log(`wrote ${file}`);
}
