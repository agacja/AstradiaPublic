import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import {
  GENERAL_MEANINGS,
  LIFE_AREAS,
  cardThumbnail,
  MAJOR_CORRESPONDENCES,
  TAROT_DECK,
  cardAffinity,
  drawSpread,
  interpretCard,
  rankOf,
  readSpread,
  type DrawnCard,
  type LifeArea,
  type Position,
  type TarotCard,
} from '../src/utils/tarot.js';
import { CARD_ADVICE, MAJOR_THEMES, RANKS, SUIT_IN_AREA } from '../src/utils/tarot-meanings.js';
import { CARD_TEXTS } from '../src/utils/tarot-cards.js';
import { BASE, tarotText } from './tarot-data.js';

const card = (name: string): TarotCard => {
  const found = TAROT_DECK.find(c => c.name === name);
  assert.ok(found, name);
  return found;
};
const house = (n: number): LifeArea => {
  const found = LIFE_AREAS.find(a => a.house === n);
  assert.ok(found, String(n));
  return found;
};
const drawn = (name: string, reversed: boolean, position: Position): DrawnCard => ({ card: card(name), reversed, position });

test('the deck is the whole Rider-Waite deck, and every card can be read for any question', () => {
  assert.equal(TAROT_DECK.length, 78);
  assert.equal(new Set(TAROT_DECK.map(c => c.name)).size, 78);
  assert.equal(TAROT_DECK.filter(c => c.arcana === 'major').length, 22);
  for (const suit of ['wands', 'cups', 'swords', 'pentacles'] as const) {
    assert.equal(TAROT_DECK.filter(c => c.suit === suit).length, 14, suit);
  }
  // Both tables name exactly the deck's cards, so no card falls back or goes unread.
  assert.deepEqual(Object.keys(GENERAL_MEANINGS).sort(), TAROT_DECK.map(c => c.name).sort());
  for (const [name, [upright, reversed]] of Object.entries(GENERAL_MEANINGS)) {
    assert.ok(upright.length > 5 && reversed.length > 5 && upright !== reversed, name);
  }
  assert.deepEqual(
    Object.keys(MAJOR_CORRESPONDENCES).sort(),
    TAROT_DECK.filter(c => c.arcana === 'major').map(c => c.name).sort(),
  );
});

test('every card image points where Wikimedia keeps that file', () => {
  // Commons stores a file under the first one and two hex digits of the MD5 of its name.
  for (const c of TAROT_DECK) {
    const match = /\/commons\/([0-9a-f])\/([0-9a-f]{2})\/([^/]+)$/.exec(c.imageUrl);
    assert.ok(match, c.name);
    const md5 = createHash('md5').update(match[3]).digest('hex');
    assert.equal(`${match[1]}/${match[2]}`, `${md5[0]}/${md5.slice(0, 2)}`, `${c.name}: ${c.imageUrl}`);
  }
});

test('a card is shown from the 330 px copy of its scan on Wikimedia', () => {
  assert.equal(
    cardThumbnail(card('The Fool')),
    'https://upload.wikimedia.org/wikipedia/commons/thumb/9/90/RWS_Tarot_00_Fool.jpg/330px-RWS_Tarot_00_Fool.jpg',
  );
  assert.equal(
    cardThumbnail(card('Ace of Wands')),
    'https://upload.wikimedia.org/wikipedia/commons/thumb/1/11/Wands01.jpg/330px-Wands01.jpg',
  );
});

test('the twelve areas are the twelve houses, with their signs, rulers and elements', () => {
  assert.deepEqual(LIFE_AREAS.map(a => a.house), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
  assert.equal(new Set(LIFE_AREAS.map(a => a.id)).size, 12);
  assert.deepEqual(LIFE_AREAS.map(a => a.sign), [
    'Aries', 'Taurus', 'Gemini', 'Cancer', 'Leo', 'Virgo',
    'Libra', 'Scorpio', 'Sagittarius', 'Capricorn', 'Aquarius', 'Pisces',
  ]);
  assert.deepEqual(LIFE_AREAS.map(a => a.ruler), [
    'Mars', 'Venus', 'Mercury', 'Moon', 'Sun', 'Mercury',
    'Venus', 'Mars', 'Jupiter', 'Saturn', 'Saturn', 'Jupiter',
  ]);
  // The triplicities: Fire 1, 5, 9; Earth 2, 6, 10; Air 3, 7, 11; Water 4, 8, 12.
  assert.deepEqual(LIFE_AREAS.map(a => a.element), [
    'Fire', 'Earth', 'Air', 'Water', 'Fire', 'Earth', 'Air', 'Water', 'Fire', 'Earth', 'Air', 'Water',
  ]);
  assert.deepEqual(LIFE_AREAS.map(a => a.latin), [
    'Vita', 'Lucrum', 'Fratres', 'Genitor', 'Nati', 'Valetudo', 'Uxor', 'Mors', 'Iter', 'Regnum', 'Benefacta', 'Carcer',
  ]);
  assert.equal(house(2).id, 'money');
});

test('a draw is three different cards, past to future, each upright or reversed', () => {
  const upright = drawSpread(() => 0.2);
  assert.deepEqual(upright.map(d => d.position), ['past', 'present', 'future']);
  assert.ok(upright.every(d => !d.reversed));
  assert.ok(drawSpread(() => 0.9).every(d => d.reversed));
  for (let i = 0; i < 500; i++) {
    const spread = drawSpread();
    assert.equal(new Set(spread.map(d => d.card.name)).size, 3);
  }
});

test('a card is at home in the house of its sign or planet, otherwise its element decides', () => {
  assert.equal(cardAffinity(card('Death'), house(8)), 'home'); // Scorpio, the 8th's sign
  assert.equal(cardAffinity(card('The Empress'), house(7)), 'home'); // Venus rules the 7th
  assert.equal(cardAffinity(card('The Sun'), house(5)), 'home');
  assert.equal(cardAffinity(card('The Sun'), house(2)), 'neutral'); // a planet has no element
  assert.equal(cardAffinity(card('The Fool'), house(3)), 'same'); // Air in an Air house
  assert.equal(cardAffinity(card('Two of Cups'), house(4)), 'same');
  assert.equal(cardAffinity(card('Ace of Wands'), house(7)), 'friendly'); // Fire feeds Air
  assert.equal(cardAffinity(card('Ace of Pentacles'), house(12)), 'friendly'); // Earth holds Water
  assert.equal(cardAffinity(card('Ace of Wands'), house(4)), 'contrary'); // Fire and Water
  assert.equal(cardAffinity(card('Ace of Swords'), house(10)), 'contrary'); // Air and Earth
  assert.equal(cardAffinity(card('Ace of Pentacles'), house(5)), 'neutral'); // Earth and Fire
});

test('money is read with the Trade tab\'s financial meanings, every other area in its own words', () => {
  const four = card('Four of Pentacles');
  assert.equal(
    interpretCard(drawn('Four of Pentacles', false, 'present'), house(2)).meaning,
    `Where you stand now, in your finances: ${four.upright} Pentacles stand for money itself (income, savings and possessions), and the Four brings stability, or a standstill.`,
  );
  assert.equal(
    interpretCard(drawn('Five of Wands', false, 'past'), house(7)).meaning,
    'What brought you here, in your relationships and partnerships: Wands stand for desire and initiative (who leads and who pursues), and the Five brings conflict or loss into it.',
  );
  // The same card in another area: its suit is read for that area.
  assert.equal(
    interpretCard(drawn('Five of Wands', false, 'future'), house(10)).meaning,
    'Where this is heading, in your career and reputation: Wands stand for ambition (leadership, projects and the will to rise), and the Five brings conflict or loss into it.',
  );
  assert.equal(
    interpretCard(drawn('The Tower', false, 'future'), house(10)).meaning,
    'Where this is heading, in your career and reputation: The Tower stands for sudden upheaval that reveals the truth, and here it acts on career, ambition, reputation and standing.',
  );
});

test('every card is read in depth: its picture, its meaning either way up, a question, advice and why', () => {
  const five = interpretCard(drawn('Five of Wands', false, 'past'), house(7));
  assert.equal(five.image, CARD_TEXTS['Five of Wands'].image);
  assert.equal(five.essence, CARD_TEXTS['Five of Wands'].upright);
  assert.equal(five.question, 'What are you really fighting for?');
  assert.equal(five.advice, 'Say plainly what you want, and choose which contest is worth having.');
  assert.equal(five.why, 'Fives stand for conflict: disruption or loss that forces a change. Wands are the suit of Fire.');
  const fool = interpretCard(drawn('The Fool', true, 'future'), house(7));
  assert.equal(fool.essence, CARD_TEXTS['The Fool'].reversed);
  assert.equal(fool.why, 'The Fool is the card of Air. Reversed, its energy is blocked, delayed or turned inward.');
  assert.equal(fool.advice, 'Pause before you jump: plan the leap, or admit what holds you back.');
  // At home in the house, the card's sign is named once, by the house note.
  const justice = interpretCard(drawn('Justice', false, 'past'), house(7));
  assert.equal(justice.why, '');
  assert.equal(justice.note, 'Justice belongs to Libra, the sign of the 7th house: the strongest sign the cards can give on this question.');
});

test('every card has its picture, both readings and a question', () => {
  assert.deepEqual(Object.keys(CARD_TEXTS).sort(), TAROT_DECK.map(c => c.name).sort());
  for (const [name, text] of Object.entries(CARD_TEXTS)) {
    assert.ok(text.image.endsWith('.') && text.upright.endsWith('.') && text.reversed.endsWith('.'), name);
    assert.ok(text.question.endsWith('?'), name);
    assert.ok(text.upright.split('. ').length >= 2 && text.upright !== text.reversed, name);
  }
});

test('every card, rank, suit and area has its words', () => {
  const names = TAROT_DECK.map(c => c.name).sort();
  assert.deepEqual(Object.keys(CARD_ADVICE).sort(), names);
  for (const [name, [upright, reversed]] of Object.entries(CARD_ADVICE)) {
    assert.ok(upright.endsWith('.') && reversed.endsWith('.') && upright !== reversed, name);
  }
  assert.deepEqual(Object.keys(MAJOR_THEMES).sort(), TAROT_DECK.filter(c => c.arcana === 'major').map(c => c.name).sort());
  for (const suit of ['wands', 'cups', 'swords', 'pentacles'] as const) {
    assert.deepEqual(Object.keys(SUIT_IN_AREA[suit]).sort(), LIFE_AREAS.map(a => a.id).sort(), suit);
  }
  // Every minor card has a rank (Ace to Ten, Page to King), and no Major Arcana card has one.
  for (const c of TAROT_DECK) {
    const rank = rankOf(c);
    if (c.arcana === 'major') assert.equal(rank, null, c.name);
    else assert.ok(rank !== null && RANKS[rank] !== undefined, c.name);
  }
  assert.equal(rankOf(card('Ace of Cups')), 1);
  assert.equal(rankOf(card('Ten of Swords')), 10);
  assert.equal(rankOf(card('Queen of Pentacles')), 'queen');
});

test('each card says how it stands to the house', () => {
  const note = (name: string, n: number) => interpretCard(drawn(name, false, 'past'), house(n)).note;
  assert.equal(note('Death', 8), 'Death belongs to Scorpio, the sign of the 8th house: the strongest sign the cards can give on this question.');
  assert.equal(note('The Empress', 7), 'The Empress belongs to Venus, the ruler of the 7th house: the strongest sign the cards can give on this question.');
  assert.equal(note('Ace of Pentacles', 2), 'An Earth card in an Earth house: it speaks directly to this question.');
  assert.equal(note('Ace of Wands', 1), 'A Fire card in a Fire house: it speaks directly to this question.');
  assert.equal(note('Ace of Wands', 7), 'Fire supports the Air of the 7th house: a helpful influence.');
  assert.equal(note('Ace of Wands', 4), 'Fire works against the Water of the 4th house: expect friction before it settles.');
  assert.equal(note('Ace of Pentacles', 5), 'Earth sits neutrally with the Fire of the 5th house.');
  assert.equal(note('The Sun', 2), 'A Major Arcana card: a turning point larger than everyday events.');
});

test('the spread is read as a whole: the story, the balance and what to do', () => {
  const love = readSpread([
    drawn('Five of Wands', false, 'past'),
    drawn('Queen of Cups', false, 'present'),
    drawn('The Fool', true, 'future'),
  ], house(7));
  assert.ok(love);
  assert.equal(
    love.story,
    'One Major Arcana card marks a pivotal moment in your relationships and partnerships. '
      + 'From Five of Wands to Queen of Cups, Fire meets Water, and the two work against each other: this step is not smooth. '
      + 'From Queen of Cups to The Fool reversed, Water gives way to Air, neither helping nor hindering. '
      + 'Queen of Cups may stand for a person in this story: someone mature and caring, warm and intuitive; or for that side of you.',
  );
  assert.equal(
    love.balance,
    'No Earth card: practical ground (money, time, the body) is not yet part of the picture. '
      + 'The cards sit easily in the 7th house: they speak clearly to this question. '
      + 'Only the outcome card is reversed: unless something changes, the result is delayed or turned inward.',
  );
  assert.deepEqual(love.advice, [
    { when: 'Now', text: 'Listen with compassion, to yourself too.' },
    { when: 'Looking ahead', text: 'Pause before you jump: plan the leap, or admit what holds you back.' },
  ]);

  // A planet's card in the middle turns the story; rising numbers mean a matter developing.
  const career = readSpread([
    drawn('Three of Pentacles', false, 'past'),
    drawn('The Tower', false, 'present'),
    drawn('Nine of Pentacles', false, 'future'),
  ], house(10));
  assert.ok(career);
  assert.equal(
    career.story,
    'One Major Arcana card marks a pivotal moment in your career and reputation. '
      + 'The Tower stands between Three of Pentacles and Nine of Pentacles: as the card of Mars, a planet, it turns the story rather than letting it flow. '
      + 'The numbers rise from 3 to 9: the matter is moving towards completion.',
  );
  assert.ok(career.balance.startsWith('Earth leads, in 2 of the 3 cards: this question turns on practical matters. No Fire, Water or Air card: drive, feeling and clear thought are not yet part of the picture.'));

  // An unsettled past gets advice too; clashing elements and reversals are named.
  const home = readSpread([
    drawn('Five of Wands', true, 'past'),
    drawn('Seven of Wands', true, 'present'),
    drawn('Nine of Swords', false, 'future'),
  ], house(4));
  assert.ok(home);
  assert.equal(home.advice[0].when, 'To settle the past');
  assert.ok(home.story.includes('The numbers rise from 5 to 9'));
  assert.ok(home.balance.includes('Most of the cards pull against the 4th house: expect friction, and go slowly.'));
  assert.ok(home.balance.includes('2 cards are reversed: much here is blocked or turned inward, so reflect before acting.'));
  assert.equal(readSpread([], house(1)), null);
});

// The server reads its spreads from a copy of these tables (scripts/tarot-data.ts).
test("the server's copy of the deck is the deck", () => {
  assert.equal(readFileSync(BASE, 'utf8'), tarotText(), 'run npx tsx scripts/tarot-data.ts');
});

test('the server has every line of every card, both ways up', () => {
  for (const [suit, cards] of [['majors', 22], ['wands', 14], ['cups', 14], ['swords', 14], ['pentacles', 14]] as const) {
    const lines: Record<string, string[][]> = JSON.parse(readFileSync(new URL(`../server-rust/data/tarot/${suit}.json`, import.meta.url), 'utf8'));
    assert.equal(Object.keys(lines).length, cards, suit);
    for (const [name, ways] of Object.entries(lines)) {
      assert.ok(card(name), name);
      assert.equal(ways.length, 2, name);
      for (const way of ways) {
        assert.equal(way.length, 6, name);
        for (const line of way.slice(1)) assert.match(line, /^[A-Z][^!;\u2013\u2014]*[.?]$/, `${name}: ${line}`);
      }
    }
  }
});
