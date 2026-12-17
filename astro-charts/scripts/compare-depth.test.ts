import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const texts = JSON.parse(read('server-rust/data/compare-depth.json')) as Record<string, unknown>;
const page = read('src/components/compare/Depth.tsx');
const engine = read('server-rust/src/platform/compare/depth.rs');

const every = (node: unknown): string[] =>
  typeof node === 'string' ? [node] : node && typeof node === 'object' ? Object.values(node).flatMap(every) : [];

test('the texts of the in-depth reading keep the house style', () => {
  const all = every(texts);
  assert.ok(all.length > 550, `${all.length}`);
  for (const text of all) {
    assert.doesNotMatch(text, /[–—!;"]| {2}|'/, text);
    // Both people are named by tokens the engine knows, and never by a gender.
    for (const [, token] of text.matchAll(/\{(\w+)\}/g)) assert.match(token, /^([aAbB]|[aAbB]s|[ab]o)$/, text);
    assert.doesNotMatch(text, /\b(he|she|him|his|hers?|husband|wife|boyfriend|girlfriend)\b/i, text);
  }
  assert.equal(new Set(all).size, all.length, 'no sentence stands twice');
});

test('nothing in it reads the markets, promises money or plays the doctor', () => {
  for (const text of every(texts)) assert.doesNotMatch(text, /\b(bitcoin|crypto|stocks?|shares? price|bullish|bearish|signal|cure|diagnos|disease|medicine)\b/i, text);
});

test('the page keeps to the house style and shows all four views', () => {
  for (const [, words] of page.matchAll(/(?:>|'|")([A-Z][^<>'"{}\n]*[a-z] [^<>'"{}\n]*)(?:<|'|")/g)) assert.doesNotMatch(words, /[–—!;]/, words);
  for (const view of ['Reading', 'Houses', 'Composite', 'Ahead']) assert.match(page, new RegExp(`label: '${view}'`));
});

test('the reading is closed to members without Pro, on the page as on the server', () => {
  assert.match(page, /opens\(plan, 'pro'\)/);
  assert.match(read('server-rust/src/platform/access.rs'), /"\/api\/compare\/depth"/);
  // The link of a member never leads to it: houses would give their hour away.
  assert.doesNotMatch(read('src/components/compare/WithPage.tsx'), /Depth/);
  assert.doesNotMatch(read('server-rust/src/platform/compare.rs').match(/async fn with_member[\s\S]*?\n}\n/)?.[0] ?? 'in_depth', /in_depth|depth::/);
});

test('the parts of it are the six the short reading has', () => {
  const short = read('server-rust/src/platform/compare.rs');
  const names = [...(short.match(/const PARTS: \[Part; 6\] = \[[\s\S]*?\n\];/)?.[0] ?? '').matchAll(/name: "([^"]+)"/g)].map((m) => m[1]);
  assert.equal(names.length, 6);
  assert.deepEqual(Object.keys(texts.parts as object), names);
  assert.deepEqual(Object.keys(texts.signs as object), names);
  assert.match(engine, /const SPEAKS: \[&str; 6\]/);
});
