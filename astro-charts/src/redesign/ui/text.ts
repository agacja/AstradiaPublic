/**
 * Copy helpers for long readings that come from the engine (src/utils,
 * server/lib). They change punctuation and split text; they never drop words.
 *
 * TODO(redesign): the source copy still uses em dashes. When porting, rewrite
 * it at the source and delete `tidy`.
 */

/** Em dashes become a colon, a semicolon or a pair of commas. */
export function tidy(text: string): string {
  if (!text) return text;
  // A short aside between two dashes inside one sentence reads as commas.
  let out = text.replace(/\s+—\s+([^—.:;]{1,90}?)\s+—\s+/g, ', $1, ');
  // Any other dash: a colon, unless its sentence already has one.
  out = out.replace(/\s+—\s+/g, (match, offset: number, whole: string) => {
    const before = whole.slice(0, offset);
    const after = whole.slice(offset + match.length);
    const sentenceStart = Math.max(before.lastIndexOf('. '), before.lastIndexOf('? '), before.lastIndexOf('! '));
    const sentenceEnd = after.search(/[.!?](\s|$)/);
    const head = before.slice(sentenceStart + 1);
    const tail = sentenceEnd === -1 ? after : after.slice(0, sentenceEnd);
    if (/^(or|and|but|yet|then|so)\b/.test(after)) return ', ';
    return head.includes(':') || tail.includes(':') ? '; ' : ': ';
  });
  return out.replace(/—/g, ', ');
}

/** The calendar's day texts without em dashes: a single one becomes a colon (a comma beside another colon), a pair becomes commas. */
export function plainText(text: string): string {
  return text
    .split(/(?<=[.!?])\s+/)
    .map((sentence) => {
      const parts = sentence.split(/\s*—\s*/);
      // A sentence that already has a colon takes a comma instead of a second one.
      if (parts.length === 2) return `${parts[0]}${parts[1]?.includes(':') || parts[0]?.includes(':') ? ',' : ':'} ${parts[1]}`;
      return parts.length > 2 ? parts.join(', ') : sentence;
    })
    .join(' ');
}

const ABBREVIATION =/(?:\b[A-Za-z]|\be\.g|\bi\.e|\bcf|\bvs|\bSt|\bDr|\bMr|\bMrs|\bNo|\bRav|\bR)\.$/;

/** Splits prose into sentences, keeping "R. Chanina" and "b. Levi" whole. */
export function sentences(text: string): string[] {
  const parts: string[] = [];
  const boundary = /[.!?]["'”’)\]]*\s+/g;
  let start = 0;
  let match: RegExpExecArray | null;
  while ((match = boundary.exec(text))) {
    const end = match.index + match[0].length;
    const next = text[end];
    const stop = text.slice(Math.max(0, match.index - 4), match.index + 1);
    if (next && /["'“‘(A-Z0-9]/.test(next) && !ABBREVIATION.test(stop)) {
      parts.push(text.slice(start, end).trim());
      start = end;
    }
  }
  if (start < text.length) parts.push(text.slice(start).trim());
  return parts.filter(Boolean);
}

/** The first sentence (the takeaway) and the rest (for "Read more"). */
export function splitLead(text: string, count = 1): { lead: string; rest: string } {
  const all = sentences(text);
  return { lead: all.slice(0, count).join(' '), rest: all.slice(count).join(' ') };
}

export function capitalize(text: string): string {
  return text ? text.charAt(0).toUpperCase() + text.slice(1) : text;
}

/** "weighing, pairing, allergic to imbalance" → "Weighing, pairing, allergic to imbalance." */
export function asSentence(text: string): string {
  const t = capitalize(tidy(text.trim()));
  return /[.!?]$/.test(t) ? t : `${t}.`;
}
