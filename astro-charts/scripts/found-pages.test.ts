import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { CALCULATORS, isFoundPath } from '../src/components/found/paths.ts';
import { ALL_ITEMS } from '../src/redesign/shell/nav.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const pages = JSON.parse(read('../server-rust/data/pages.json')) as Array<{ path: string; opens: string }>;
const skies = JSON.parse(read('../server-rust/data/asset-skies.json')) as { assets: Record<string, { slug: string; signs: string[] }> };

test('the browser and the server know the same calculators', () => {
  assert.deepEqual([...CALCULATORS].sort(), pages.map((page) => page.path).sort());
});

test('every calculator opens a screen of the app', () => {
  const screens = new Set(ALL_ITEMS.map((item) => item.id as string));
  for (const page of pages) assert.ok(screens.has(page.opens), `${page.path} opens ${page.opens}`);
});

test('a path is found by its own name only', () => {
  for (const path of [...CALCULATORS, '/birth-charts', '/birth-charts/nvidia', '/birth-charts/nvidia/', '/Birth-Chart-Calculator']) assert.ok(isFoundPath(path), path);
  for (const path of ['/', '/compare', '/with/0123456789', '/birth-cards', '/birth-chartsx', '/birth-charts/a/b', '/today']) assert.ok(!isFoundPath(path), path);
});

test('every market has a page with its ten signs', () => {
  const all = Object.values(skies.assets);
  assert.equal(all.length, 60);
  for (const { slug, signs } of all) {
    assert.ok(isFoundPath(`/birth-charts/${slug}`), slug);
    assert.equal(signs.length, 10);
  }
});

test('the built page has the marks the server fills', () => {
  const html = read('../index.html');
  for (const mark of ['<!--head-->', '<!--/head-->', '<!--root-->', '<!--/root-->']) assert.equal(html.split(mark).length, 2, mark);
  const order = ['<!--head-->', '<title>', '<!--/head-->', '<!--root-->', 'id="boot"', '<!--/root-->'].map((part) => html.indexOf(part));
  assert.deepEqual(order, [...order].sort((a, b) => a - b));
  // One title and one description, both between the marks, or a path would have two.
  const outside = html.slice(0, html.indexOf('<!--head-->')) + html.slice(html.indexOf('<!--/head-->'));
  assert.ok(!/<title>|name="description"|property="og:/.test(outside));
});
