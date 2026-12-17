import { useState } from 'react';
import { Button, Card, cn, Collapse, Icon } from '../../redesign/ui';
import { TarotReading } from '../TarotReading';
import { price } from './format';
import { CoinMark, CoinSearch } from './ui';

/**
 * Picking a market: a search over every listed perp (with live prices), then
 * the favourites as a row of tickers. The row sits beside the search when
 * there is room and scrolls sideways when there is not.
 */
export function MarketBar({
  universe,
  favorites,
  selected,
  onSelect,
  priceOf,
  showAll = false,
}: {
  universe: string[];
  favorites: string[];
  selected: string;
  onSelect: (coin: string) => void;
  priceOf: (coin: string) => number | null;
  /** Opening the search lists every market (the Alchemy desk's full list). */
  showAll?: boolean;
}) {
  const row = [...new Set([...favorites, ...(favorites.includes(selected) ? [] : [selected])])];
  return (
    <div className="flex flex-wrap items-center gap-3">
      <CoinSearch
        coins={universe}
        onPick={onSelect}
        label="Find a market"
        placeholder={`Search ${universe.length} markets`}
        meta={(coin) => {
          const px = priceOf(coin);
          return px ? price(px) : '';
        }}
        showAll={showAll}
        className="w-full sm:w-[256px] sm:shrink-0"
      />
      <nav
        aria-label="Favourite markets"
        className="rd-noscrollbar -mx-4 flex w-[calc(100%+2rem)] gap-1 overflow-x-auto px-4 sm:-mx-6 sm:w-[calc(100%+3rem)] sm:px-6 md:mx-0 md:w-auto md:max-w-full md:px-0"
      >
        {row.map((coin) => {
          const on = coin === selected;
          return (
            <button
              key={coin}
              type="button"
              aria-current={on ? 'true' : undefined}
              onClick={() => onSelect(coin)}
              className={cn(
                'inline-flex min-h-11 shrink-0 items-center gap-1.5 rounded-[12px] pl-2.5 pr-3 text-[15px] font-semibold transition-colors duration-200',
                on ? 'bg-ink text-vellum' : 'text-ink-2 hover:bg-mist hover:text-ink',
              )}
            >
              <CoinMark symbol={coin} size={18} />
              {coin}
            </button>
          );
        })}
      </nav>
    </div>
  );
}

/** Tarot guidance under the desk: a reading drawn on request. */
export function TarotGuidance() {
  const [showTarot, setShowTarot] = useState(false);
  return (
    <Card className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <Icon name="tarot" size={24} className="text-violet" />
          <h2 className="font-display text-[26px] leading-tight text-ink md:text-[30px]">Tarot guidance</h2>
        </div>
        <Button variant="quiet" chevron aria-expanded={showTarot} onClick={() => setShowTarot((value) => !value)}>
          {showTarot ? 'Hide the reading' : 'Draw cards'}
        </Button>
      </div>
      <Collapse open={showTarot}>
        <div className="pt-4">
          <TarotReading />
        </div>
      </Collapse>
    </Card>
  );
}
