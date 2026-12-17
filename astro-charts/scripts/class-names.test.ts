import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

// Ad blockers hide elements by class name and id. Their shared lists (EasyList
// and the ones built on it, which Brave, uBlock Origin and AdGuard all load)
// hold some 1,500 rules beginning `ad-`: `.ad-sidebar`, `.ad-label`, `.ad-main`,
// `.ad-card`... The app's own classes used that prefix, and in Brave the menu,
// the form labels and the footer were gone for every visitor.
//
// The lists grow, so no single name beginning `ad-` is safe to keep.

const root = join(import.meta.dirname, '..');

function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return sources(path);
    return /\.(tsx?|css|html)$/.test(entry.name) ? [path] : [];
  });
}

// `ad-` starting a name: not the tail of another word (`load-more`, `pad-4`)
// and not a custom property (`--ad-page`), which is no class and no id.
const AD_NAME = /(?<![A-Za-z0-9_-])ad-[A-Za-z$]/;

test('no class or id in the page begins with ad-, the prefix ad blockers hide', () => {
  const found: string[] = [];
  for (const file of [join(root, 'index.html'), ...sources(join(root, 'src'))]) {
    readFileSync(file, 'utf8').split('\n').forEach((line, i) => {
      if (AD_NAME.test(line)) found.push(`${file.slice(root.length + 1)}:${i + 1}: ${line.trim().slice(0, 100)}`);
    });
  }
  assert.deepEqual(found, [], 'rename these (the shared prefix is astr-)');
});

test('the check sees a class, a selector and a built name, and leaves other words alone', () => {
  for (const line of ['<div className="ad-card">', '.ad-sidebar { width: 0 }', 'className={`ad-${tone}`}', "closest('.ad-tile')"]) {
    assert.ok(AD_NAME.test(line), line);
  }
  for (const line of ['color: var(--ad-muted);', 'className="load-more pad-4"', '<div className="astr-card">', 'key={`pad-${i}`}', 'a head-on aspect']) {
    assert.ok(!AD_NAME.test(line), line);
  }
});
