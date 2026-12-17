import { Icon, Segmented, TextInput, type SegmentOption } from '../../redesign/ui';
import type { KindFilter } from './assets';

const OPTIONS: SegmentOption<KindFilter>[] = [
  { value: 'all', label: 'All' },
  { value: 'crypto', label: 'Crypto' },
  { value: 'stock', label: 'Stocks' },
  { value: 'index', label: 'Indices' },
  { value: 'commodity', label: 'Commodities' },
];

/** The way to one asset among many: a search by name or symbol, and its kind. */
export function AssetFilter({
  query,
  onQuery,
  kind,
  onKind,
}: {
  query: string;
  onQuery: (query: string) => void;
  kind: KindFilter;
  onKind: (kind: KindFilter) => void;
}) {
  return (
    <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between md:gap-6">
      <div className="relative md:w-[320px]">
        <Icon name="search" size={18} className="pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-ink-muted" />
        <TextInput type="search" value={query} onChange={(event) => onQuery(event.target.value)} placeholder="Search assets" aria-label="Search assets" autoComplete="off" spellCheck={false} className="pl-11" />
      </div>
      <div className="rd-noscrollbar -mx-4 overflow-x-auto px-4 sm:mx-0 sm:px-0">
        <Segmented label="Kind of asset" options={OPTIONS} value={kind} onChange={onKind} size="sm" className="w-max max-w-none!" />
      </div>
    </div>
  );
}

/** What a list says when nothing in it answers the search. */
export function NothingFound({ query }: { query: string }) {
  return <p className="text-[16px] text-ink-2">{query.trim() ? `No asset matches "${query.trim()}".` : 'There is nothing of this kind yet.'}</p>;
}
