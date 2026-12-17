import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { pageTitle } from '../src/utils/page-title.js';

import { collections, deck, searchCollections } from '../src/components/landing/feature-deck.js';
import { ALL_ITEMS, findTools, groupOf, SHORTCUTS, PHONE_TABS, TAB_TO_PATH } from '../src/redesign/shell/nav.js';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const doors = read('src/components/landing/doors.tsx');
const page = read('src/components/landing/LandingPage.tsx');
const html = read('index.html');

test('the site has one name wherever a visitor reads it', () => {
  for (const [file, text] of [['index.html', html], ['doors', doors], ['LandingPage', page]] as const) {
    assert.doesNotMatch(text, /AstroCharts|astroclanker|Celestial Trading/i, file);
  }
  assert.match(html, /<title>Astradia: /);
});

test('the phone is for reading: nothing on the landing page says it trades', () => {
  assert.doesNotMatch(doors + page, /trade on the go|mobile trading/i);
  const phone = [...doors.matchAll(/title: 'iPhone App', body: '([^']*)'/g)].map((m) => m[1]);
  assert.equal(phone.length, 2);
  for (const text of phone) assert.doesNotMatch(text, /trad|bot|buy|sell|order/i);
});

test('a shared link shows a picture that is there', () => {
  assert.match(html, /property="og:image" content="https:\/\/astradia\.xyz\/og\.jpg"/);
  assert.ok(existsSync(new URL('../public/og.jpg', import.meta.url)));
  for (const [, path] of doors.matchAll(/`\$\{A\}(\/[^`]+)`/g)) assert.ok(existsSync(new URL(`../public/landing${path}`, import.meta.url)), path);
});

test('the screens the server lists for search engines need no account', () => {
  // The sitemap itself is written by the server (pages.rs), whose tests hold it to the pages there are.
  const listed = read('server-rust/src/platform/pages.rs').match(/const SCREENS[\s\S]*?\n\];/)?.[0] ?? '';
  const paths = [...listed.matchAll(/^\s+\(?\n?\s*"(\/[a-z-]*)",$/gm)].map((m) => m[1]);
  assert.ok(paths.length > 10 && paths.includes('/today') && paths.includes('/compare'), paths.join(' '));
  const closed = [...read('public/robots.txt').matchAll(/^Disallow: (\S+)$/gm)].map((m) => m[1]);
  for (const path of paths) assert.ok(!closed.some((prefix) => path.startsWith(prefix)), path);
  // A member's link is kept out of the lists by its own page, and not here: a messenger must be able to preview it.
  assert.ok(!closed.some((prefix) => '/with/0123456789'.startsWith(prefix)));
});

test('the browser tab names the page, or the door of the landing page', () => {
  assert.equal(pageTitle('today', null), 'Your day · Astradia');
  assert.equal(pageTitle('upgrade', null), 'Astradia Pro and Markets');
  assert.equal(pageTitle('market', 'markets'), 'Astradia for the markets');
  assert.match(pageTitle('market', 'life'), /^Astradia: /);
});

test('both doors offer every section of Astradia at its current route', () => {
  const ids = new Set(deck.map(card => card.id));
  assert.equal(ids.size, deck.length);
  for (const { id } of ALL_ITEMS) {
    assert.equal(deck.find(card => card.id === id)?.path, TAB_TO_PATH[id], id);
  }
  for (const group of collections) {
    assert.ok(group.cards.length > 0);
    for (const card of group.cards) {
      assert.ok(card.title && card.body && card.action && card.access);
      assert.ok(existsSync(new URL(`../public/landing/cards/uniform-${card.art}.jpg`, import.meta.url)), card.id);
    }
  }
});

test('features beyond the main menu have an opening screen and the game points to the iPhone section', () => {
  const path = (id: string) => deck.find(card => card.id === id)?.path;
  assert.equal(path('found'), '/birth-charts');
  assert.equal(path('briefing'), '/personal');
  assert.equal(path('hermetic'), '/wellbeing?journal=hermetic');
  assert.equal(path('challenge'), '/today/challenge');
  assert.equal(path('journey'), '#iphone');
  assert.match(page, /id="iphone"/);
});

test('visitors can find tools by theme or membership before opening them', () => {
  const results = (query: string) => searchCollections(query).flatMap(group => group.cards);
  assert.deepEqual(results('  '), deck);
  assert.deepEqual(results('  bot MAGICIAN  ').map(card => card.id), ['signals', 'clanker']);
  for (const tier of ['Free', 'Pro', 'Markets']) {
    assert.deepEqual(results(tier), deck.filter(card => card.access.split(' + ').some(label => label.startsWith(tier))));
  }
  for (const id of ['medical', 'oracle']) {
    assert.equal(deck.find(card => card.id === id)?.access, 'Pro');
  }
  for (const id of ['personal', 'tarot']) {
    for (const tier of ['Free', 'Pro']) assert.ok(results(tier).some(card => card.id === id));
  }
  assert.equal(results('no-such-tool').length, 0);
});

test('one place per tool in the app, with matching shortcuts and phone sections', () => {
  const unique = new Set(ALL_ITEMS.map(item => item.id));
  assert.equal(unique.size, ALL_ITEMS.length);
  for (const tab of [...PHONE_TABS, ...SHORTCUTS]) assert.ok(unique.has(tab));
  for (const tab of ['market', 'signals'] as const) assert.ok(SHORTCUTS.includes(tab));
  assert.equal(new Set(PHONE_TABS.map(groupOf)).size, PHONE_TABS.length);
  assert.equal(groupOf('signals'), groupOf('market'));
  assert.equal(groupOf('medical'), groupOf('personal'));
  const ids = (q: string) => findTools(q).flatMap(g => g.items.map(i => i.id));
  assert.deepEqual(ids('  bAZi  '), ['chinese']);
  assert.deepEqual(ids('sleep journal'), ['wellbeing']);
  assert.deepEqual(ids('bot'), ['clanker']);
  assert.deepEqual(ids('no-such-tool'), []);
});
