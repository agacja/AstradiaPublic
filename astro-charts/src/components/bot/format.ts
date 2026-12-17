/**
 * Number and time formats for the trading screens (The Magician and Trade).
 * Money and prices always print with fixed decimals so columns line up
 * (use them with `tabular-nums`), and a minus is a true minus sign.
 */

const grouped = (value: number, min: number, max: number) =>
  value.toLocaleString('en-US', { minimumFractionDigits: min, maximumFractionDigits: max });

/** $1,234.56, or −$12.30 below zero. A value that is not a number is a dash. */
export function usd(value: number | null | undefined, digits = 2): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return `${value < 0 ? '−' : ''}$${grouped(Math.abs(value), digits, digits)}`;
}

/** +$186.40 or −$12.30, for profit and loss. */
export function signedUsd(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  const sign = value > 0 ? '+' : value < 0 ? '−' : '';
  return `${sign}$${grouped(Math.abs(value), 2, 2)}`;
}

/** A market price with as many decimals as its size needs. */
export function price(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  const size = Math.abs(value);
  const [min, max] = size >= 1000 ? [2, 2] : size >= 1 ? [2, 4] : [4, 6];
  return `$${grouped(value, min, max)}`;
}

/** A position or order size in coins. */
export function qty(value: number | null | undefined, digits = 4): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return grouped(value, digits, digits);
}

/** 0x7d3a9c…9a01 */
export function shortAddress(address: string, head = 6, tail = 4): string {
  return address.length > head + tail + 1 ? `${address.slice(0, head)}…${address.slice(-tail)}` : address;
}

/** "Today 10:42", "Yesterday 22:10" or "26 Nov, 22:10", in the member's time. */
export function when(input: string | number | Date): string {
  const date = new Date(input);
  if (Number.isNaN(date.getTime())) return '—';
  const time = date.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
  const today = new Date();
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  if (date.toDateString() === today.toDateString()) return `Today ${time}`;
  if (date.toDateString() === yesterday.toDateString()) return `Yesterday ${time}`;
  return `${date.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })}, ${time}`;
}

/** 10:42:13, for "updated at". */
export function clock(date: Date): string {
  return date.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

/** Keeps what a member types into an amount box to digits and one point. */
export function amountText(raw: string): string {
  const cleaned = raw.replace(/,/g, '.').replace(/[^\d.]/g, '');
  const [whole, ...rest] = cleaned.split('.');
  return rest.length ? `${whole}.${rest.join('')}` : whole;
}
