/**
 * A picture to share: a sentence on the night sky, in the site's own type and
 * colours, with the wolf and the name under it. Drawn in the browser, so what
 * someone shares is never sent anywhere first.
 */
export interface ShareCard {
  /** What it is, in a word or two: "Tuesday 1 December". */
  over: string;
  title: string;
  /** What it rests on. */
  under: string;
  /** A day's things to do and to leave, drawn in place of the sentence. */
  dos?: string[];
  donts?: string[];
}

// The site's night panel, as `@theme` in index.css has it.
const NIGHT = '#1b1533';
const NIGHT_GLOW = '#31285a';
const INK = '#f3effc';
const INK_2 = '#d3cbec';
const MUTED = '#a99fd0';
const GOLD = '#f2c14e';
const ROSE = '#ff9aaa';
const WIDTH = 1080;
const HEIGHT = 1350;
const MARGIN = 96;

/** A text broken into lines no wider than `width` in the context's font. */
export function wrapped(text: string, width: number, measure: (line: string) => number): string[] {
  const lines: string[] = [];
  let line = '';
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const longer = line ? `${line} ${word}` : word;
    if (line && measure(longer) > width) {
      lines.push(line);
      line = word;
    } else line = longer;
  }
  return line ? [...lines, line] : lines;
}

/** The same stars on every picture: a sky, not a pattern. */
function stars(): Array<{ x: number; y: number; r: number; alpha: number }> {
  let seed = 11;
  const next = () => {
    seed = (seed * 9301 + 49297) % 233280;
    return seed / 233280;
  };
  return Array.from({ length: 90 }, () => ({ x: next() * WIDTH, y: next() * HEIGHT, r: 0.8 + next() * 2, alpha: 0.15 + next() * 0.45 }));
}

const picture = (src: string) =>
  new Promise<HTMLImageElement | null>((resolve) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => resolve(null);
    image.src = src;
  });

type Font = (size: number, weight?: number) => string;

/** The sentence, as large as it can be in at most six lines, and what it rests on under it. */
function sentence(c: CanvasRenderingContext2D, card: ShareCard, display: Font, sans: Font) {
  // The sentence, as large as it can be in at most six lines.
  let size = 116;
  let lines: string[] = [];
  for (; size > 56; size -= 4) {
    c.font = display(size);
    lines = wrapped(card.title, WIDTH - 2 * MARGIN, (line) => c.measureText(line).width);
    if (lines.length <= 6) break;
  }
  c.fillStyle = INK;
  const step = size * 1.1;
  let y = (HEIGHT - lines.length * step) / 2 + size * 0.78;
  for (const line of lines) {
    c.fillText(line, MARGIN, y);
    y += step;
  }
  c.fillStyle = GOLD;
  c.fillRect(MARGIN, y - step + size * 0.62, 64, 4);
  c.fillStyle = INK_2;
  c.font = sans(36);
  for (const [i, line] of wrapped(card.under, WIDTH - 2 * MARGIN, (text) => c.measureText(text).width).slice(0, 2).entries()) {
    c.fillText(line, MARGIN, y - step + size * 0.62 + 72 + i * 48);
  }
}

/** A day's two lists: each word in its colour, then the things, each on one line. */
function lists(c: CanvasRenderingContext2D, card: ShareCard, display: Font, sans: Font) {
  const width = WIDTH - 2 * MARGIN;
  c.fillStyle = INK;
  c.font = display(76);
  c.fillText(card.title, MARGIN, 300);
  let y = 420;
  for (const [word, items, colour] of [
    ['DO', card.dos ?? [], GOLD],
    ['DON’T', card.donts ?? [], ROSE],
  ] as const) {
    c.fillStyle = colour;
    c.font = sans(30, 700);
    c.fillText(word, MARGIN, y);
    y += 76;
    c.fillStyle = INK;
    for (const item of items) {
      let size = 56;
      c.font = display(size);
      while (size > 36 && c.measureText(item).width > width) c.font = display((size -= 2));
      c.fillText(item, MARGIN, y);
      y += 74;
    }
    y += 40;
  }
}

export async function drawShareCard(card: ShareCard): Promise<Blob | null> {
  const canvas = document.createElement('canvas');
  canvas.width = WIDTH;
  canvas.height = HEIGHT;
  const c = canvas.getContext('2d');
  if (!c) return null;
  const display = (size: number) => `${size}px 'Bona Nova', 'Iowan Old Style', Palatino, Georgia, serif`;
  const sans = (size: number, weight = 400) => `${weight} ${size}px system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif`;
  // The display face may not be in use on this page yet.
  await document.fonts?.load(display(80)).catch(() => undefined);
  const wolf = await picture('/sirius-logo.jpeg');

  c.fillStyle = NIGHT;
  c.fillRect(0, 0, WIDTH, HEIGHT);
  const glow = c.createRadialGradient(WIDTH * 0.8, HEIGHT * 0.12, 40, WIDTH * 0.8, HEIGHT * 0.12, 900);
  glow.addColorStop(0, NIGHT_GLOW);
  glow.addColorStop(1, 'rgba(49, 40, 90, 0)');
  c.fillStyle = glow;
  c.fillRect(0, 0, WIDTH, HEIGHT);
  for (const star of stars()) {
    c.globalAlpha = star.alpha;
    c.fillStyle = INK;
    c.beginPath();
    c.arc(star.x, star.y, star.r, 0, 2 * Math.PI);
    c.fill();
  }
  c.globalAlpha = 1;

  c.textBaseline = 'alphabetic';
  c.fillStyle = MUTED;
  c.font = sans(34, 600);
  c.fillText(card.over, MARGIN, 168);

  if (card.dos?.length) {
    lists(c, card, display, sans);
  } else {
    sentence(c, card, display, sans);
  }

  const foot = HEIGHT - MARGIN;
  if (wolf) {
    c.save();
    c.beginPath();
    c.roundRect(MARGIN, foot - 72, 72, 72, 18);
    c.clip();
    c.drawImage(wolf, MARGIN, foot - 72, 72, 72);
    c.restore();
  }
  c.fillStyle = INK;
  c.font = display(46);
  c.fillText('Astradia', MARGIN + (wolf ? 96 : 0), foot - 22);
  c.fillStyle = MUTED;
  c.font = sans(30);
  c.textAlign = 'right';
  c.fillText('astradia.xyz', WIDTH - MARGIN, foot - 22);

  return new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
}

/**
 * Hands the picture to the device's own share sheet, or saves it where there
 * is none. Answers what happened; `null` when the reader closed the sheet.
 */
export async function shareCard(card: ShareCard, name = 'astradia'): Promise<'shared' | 'saved' | null> {
  const blob = await drawShareCard(card);
  if (!blob) return null;
  const file = new File([blob], `${name}.png`, { type: 'image/png' });
  if (navigator.canShare?.({ files: [file] })) {
    try {
      await navigator.share({ files: [file] });
      return 'shared';
    } catch (error) {
      if (error instanceof DOMException && error.name === 'AbortError') return null;
    }
  }
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = file.name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
  return 'saved';
}
