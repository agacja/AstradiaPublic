import { useEffect, useId, useState, type KeyboardEvent } from 'react';
import { cn } from '../cn';
import { Icon } from '../Icon';
import { inputClass } from './Field';

import { searchPlaces, type Place } from './places';

type SearchState = { query: string; state: 'searching' | 'failed' } | { query: string; state: 'found'; places: Place[] };

/**
 * Type a town, then pick it with the pointer or the arrow keys and Enter.
 * Typing alone picks nothing, so a half-typed name never becomes a place.
 */
export function PlaceSearch({
  id,
  value,
  onType,
  onPick,
  placeholder = 'Start typing a town or city',
  invalid,
  describedBy,
  autoFocus,
}: {
  id?: string;
  value: string;
  onType: (text: string) => void;
  onPick: (place: Place) => void;
  placeholder?: string;
  invalid?: boolean;
  describedBy?: string;
  autoFocus?: boolean;
}) {
  const fallbackId = useId();
  const inputId = id ?? fallbackId;
  const listId = `${inputId}-list`;
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState<SearchState | null>(null);
  const [active, setActive] = useState(0);
  const query = value.trim();

  useEffect(() => {
    if (!open || query.length < 2) return;
    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      setSearch({ query, state: 'searching' });
      searchPlaces(query, controller.signal).then(
        (places) => {
          setSearch({ query, state: 'found', places });
          setActive(0);
        },
        () => {
          if (!controller.signal.aborted) setSearch({ query, state: 'failed' });
        },
      );
    }, 300);
    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [open, query]);

  const current = open && search?.query === query ? search : null;
  const places = current?.state === 'found' ? current.places : [];
  const listed = places.length > 0;

  const pick = (place: Place) => {
    setOpen(false);
    onPick(place);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Escape') setOpen(false);
    if (!listed) return;
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      setActive((i) => (i + (event.key === 'ArrowDown' ? 1 : places.length - 1)) % places.length);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      pick(places[active]);
    }
  };

  return (
    <div className="relative">
      <span aria-hidden="true" className="pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-ink-muted">
        <Icon name="search" size={18} />
      </span>
      <input
        id={inputId}
        type="text"
        className={cn(inputClass, 'pl-11')}
        value={value}
        placeholder={placeholder}
        autoComplete="off"
        autoFocus={autoFocus}
        role="combobox"
        aria-expanded={listed}
        aria-controls={listId}
        aria-autocomplete="list"
        aria-activedescendant={listed ? `${inputId}-o${active}` : undefined}
        aria-invalid={invalid || undefined}
        aria-describedby={describedBy}
        onChange={(event) => {
          setOpen(true);
          onType(event.target.value);
        }}
        onFocus={() => setOpen(true)}
        onBlur={() => setOpen(false)}
        onKeyDown={onKeyDown}
      />
      {current?.state === 'searching' && (
        <span aria-hidden="true" className="absolute right-4 top-1/2 size-4 -translate-y-1/2 animate-skeleton rounded-full bg-violet-soft" />
      )}
      {(listed || current?.state === 'found' || current?.state === 'failed') && (
        <div className="absolute inset-x-0 top-[calc(100%+6px)] z-30 overflow-hidden rounded-[16px] border border-line bg-vellum shadow-pop">
          {listed ? (
            <ul id={listId} role="listbox" className="rd-scroll max-h-72 overflow-y-auto py-1.5" onMouseDown={(event) => event.preventDefault()}>
              {places.map((place, i) => (
                <li
                  key={place.id}
                  id={`${inputId}-o${i}`}
                  role="option"
                  aria-selected={i === active}
                  onMouseEnter={() => setActive(i)}
                  onClick={() => pick(place)}
                  className={cn('flex cursor-pointer items-center gap-3 px-4 py-2.5', i === active ? 'bg-violet-wash' : '')}
                >
                  <Icon name="pin" size={18} className="text-violet-ink" />
                  <span className="min-w-0 flex-1 truncate text-[15px] text-ink">{place.name}</span>
                  <span className="shrink-0 text-[13px] tabular-nums text-ink-muted">
                    {place.latitude.toFixed(2)}°, {place.longitude.toFixed(2)}°
                  </span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="px-4 py-3 text-[14px] leading-snug text-ink-2">
              {current?.state === 'failed' ? 'The place search could not be reached. Try again in a moment.' : 'No place found. Try another spelling, or the nearest larger town.'}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
