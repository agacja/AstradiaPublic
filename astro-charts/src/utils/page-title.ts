import { itemOf, type TabType } from '../redesign/shell/nav';

const DOOR_TITLE = {
  life: 'Astradia: For Finance Bros and Astro Girls',
  markets: 'Astradia for the markets',
} as const;

/** What the browser's tab says: the page and the name, or the door of the landing page. */
export function pageTitle(tab: TabType, door: 'life' | 'markets' | null): string {
  if (door) return DOOR_TITLE[door];
  const label = tab === 'upgrade' ? 'Astradia Pro and Markets' : tab === 'with' ? 'Compare charts' : itemOf(tab)?.label;
  return !label || label.startsWith('Astradia') ? label ?? 'Astradia' : `${label} · Astradia`;
}
