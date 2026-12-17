import { useEffect, useState } from 'react';
import { tarotApi, type TarotSpreadOffer, type TarotWindow } from '../../utils/api';

/** The three cards, which the page draws and reads itself. */
export const THREE: TarotSpreadOffer = {
  id: 'three',
  name: 'Three cards',
  short: 'Past, present, future',
  purpose: 'Past, present and future for one area of your life.',
  when: 'Choose it for a quick and clear answer.',
  cards: 3,
  area: true,
  moon: null,
  window: null,
  width: 3.4,
  height: 5 / 3,
  places: [
    { title: 'Past', asks: 'What brought you here', x: 0.5, y: 5 / 6, turned: false },
    { title: 'Present', asks: 'Where you stand now', x: 1.7, y: 5 / 6, turned: false },
    { title: 'Future', asks: 'Where this is heading', x: 2.9, y: 5 / 6, turned: false },
  ],
};

/** The spreads on offer, the three cards first. They are there at once; the others when the server has answered. */
export function useSpreads(): TarotSpreadOffer[] {
  const [others, setOthers] = useState<TarotSpreadOffer[]>([]);
  useEffect(() => {
    let live = true;
    tarotApi
      .spreads()
      .then((answer) => live && setOthers(answer.spreads))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, []);
  return [THREE, ...others];
}

const day = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'long' });
export const dayOf = (iso: string) => day.format(new Date(iso));

/** What a spread that waits for the Moon says about itself: "Opens 22 December", "Open until 10 December". */
export const windowLine = (window: TarotWindow) => (window.open ? `Open until ${dayOf(window.closesAt)}` : `Opens ${dayOf(window.opensAt)}`);

const NUMBERS = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve', 'thirteen'];
export const numberWord = (n: number) => NUMBERS[n] ?? String(n);
/** "ten cards". */
export const cardCount = (n: number) => `${numberWord(n)} ${n === 1 ? 'card' : 'cards'}`;
/** The element a card's reading stands in, for a card on the table to lead to. */
export const placeId = (number: number) => `tarot-place-${number}`;
