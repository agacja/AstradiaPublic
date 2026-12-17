// The tarot's shared tables, as the server's spreads read them.
//
// The deck, its meanings and its advice are kept in src/utils/tarot*.ts, where
// the three-card reading uses them. The server reads the other spreads, in
// Rust, from the same words: this writes them to server-rust/data/tarot/base.json.
// Run it after changing those tables: npx tsx scripts/tarot-data.ts
// scripts/tarot.test.ts fails while the two differ.
import { writeFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { GENERAL_MEANINGS, LIFE_AREAS, MAJOR_CORRESPONDENCES, TAROT_DECK, cardThumbnail, elementOf, rankOf } from '../src/utils/tarot.js';
import { CARD_ADVICE, COURT_ROLES, ELEMENT_FOCUS, ELEMENT_GIFTS, MAJOR_THEMES, RANKS, RANK_EFFECTS, RANK_NAMES, SUIT_IN_AREA, SUIT_TRAITS } from '../src/utils/tarot-meanings.js';
import { CARD_TEXTS } from '../src/utils/tarot-cards.js';

export const BASE = fileURLToPath(new URL('../server-rust/data/tarot/base.json', import.meta.url));

export function tarotData() {
  return {
    cards: TAROT_DECK.map((card) => {
      const text = CARD_TEXTS[card.name];
      const [upright, reversed] = GENERAL_MEANINGS[card.name];
      const advice = CARD_ADVICE[card.name];
      const rank = rankOf(card);
      return {
        name: card.name,
        suit: card.suit ?? null,
        rank: rank === null ? null : String(rank),
        element: elementOf(card),
        image: cardThumbnail(card),
        picture: text.image,
        question: text.question,
        // Upright, then reversed.
        short: [upright, reversed],
        essence: [text.upright, text.reversed],
        advice: [advice[0], advice[1]],
        ...(card.arcana === 'major' ? { correspondence: MAJOR_CORRESPONDENCES[card.name], theme: MAJOR_THEMES[card.name] } : {}),
      };
    }),
    areas: LIFE_AREAS.map(({ id, house, title, covers, sign, ruler, element }) => ({ id, house, title, covers, sign, ruler, element })),
    ranks: Object.fromEntries(
      Object.entries(RANKS).map(([rank, { plural, meaning }]) => [
        rank,
        { plural, meaning, name: RANK_NAMES[rank as keyof typeof RANK_NAMES], effect: RANK_EFFECTS[rank as keyof typeof RANK_EFFECTS] },
      ]),
    ),
    suitInArea: SUIT_IN_AREA,
    suitTraits: SUIT_TRAITS,
    courtRoles: COURT_ROLES,
    elementFocus: ELEMENT_FOCUS,
    elementGifts: ELEMENT_GIFTS,
  };
}

/** The file's text: one card to a line, so a change to one reads as one. */
export function tarotText(): string {
  const { cards, areas, ...tables } = tarotData();
  const lines = (rows: unknown[]) => rows.map((row) => JSON.stringify(row)).join(',\n');
  const rest = Object.entries(tables).map(([name, table]) => `"${name}": ${JSON.stringify(table)}`).join(',\n');
  return `{\n"cards": [\n${lines(cards)}\n],\n"areas": [\n${lines(areas)}\n],\n${rest}\n}\n`;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  writeFileSync(BASE, tarotText());
}
