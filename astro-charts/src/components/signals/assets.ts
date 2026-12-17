/** A listed asset as the server names it beside its signal. */
export interface ListedAsset {
  name: string;
  /** crypto, stock, index, commodity; 'custom' for a member's own coin. */
  kind: string;
  /** When and where it was born: "First traded 22 Jan 1999, based in Santa Clara". */
  born: string;
  /** The exchange's market of it, where that is not its own symbol. */
  market?: string;
}

export type KindFilter = 'all' | 'crypto' | 'stock' | 'index' | 'commodity';

/** The kinds in the order a page lists them. A kind this build does not know comes last. */
export const KINDS: ReadonlyArray<{ id: string; title: string; one: string }> = [
  { id: 'crypto', title: 'Crypto', one: 'Crypto' },
  { id: 'stock', title: 'Stocks', one: 'Stock' },
  { id: 'index', title: 'Indices', one: 'Index' },
  { id: 'commodity', title: 'Commodities', one: 'Commodity' },
  { id: 'custom', title: 'Your own', one: 'Your own' },
];

export const kindName = (kind: string | undefined) => KINDS.find((k) => k.id === kind)?.one ?? 'Market';

/** One row of a list of assets: its symbol and, when the server named it, what it is. */
export interface AssetRow {
  symbol: string;
  asset?: ListedAsset;
}

export const nameOf = (row: AssetRow) => row.asset?.name ?? row.symbol;

/** Whether a row answers a search for its name, its symbol or its kind. */
function found(row: AssetRow, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  return !wanted || [nameOf(row), row.symbol, kindName(row.asset?.kind)].some((text) => text.toLowerCase().includes(wanted));
}

/** The rows that answer the search and the kind, grouped by kind in the order of `KINDS`. */
export function grouped<Row extends AssetRow>(rows: Row[], query: string, kind: KindFilter): Array<{ id: string; title: string; rows: Row[] }> {
  const shown = rows.filter((row) => found(row, query) && (kind === 'all' || row.asset?.kind === kind));
  const known = new Set(KINDS.map((k) => k.id));
  const groups = [...KINDS, { id: 'other', title: 'Other', one: 'Market' }];
  return groups
    .map(({ id, title }) => ({ id, title, rows: shown.filter((row) => (id === 'other' ? !known.has(row.asset?.kind ?? '') : row.asset?.kind === id)) }))
    .filter((group) => group.rows.length > 0);
}
