import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import * as React from 'react';
import { ScreenErrorBoundary } from '../src/components/ScreenErrorBoundary.tsx';

// The test runner compiles JSX to React.createElement calls; the app's own
// build does not need React in scope, so the component does not import it.
Object.assign(globalThis, { React });

test('a screen that throws is marked failed, and stays failed while the member is on it', () => {
  const failed = { screen: 'dashboard', ...ScreenErrorBoundary.getDerivedStateFromError() };
  assert.equal(failed.failed, true);
  assert.equal(ScreenErrorBoundary.getDerivedStateFromProps({ screen: 'dashboard', children: null }, { failed: true, screen: 'dashboard' }), null);
});

test('moving to another screen clears the fault, so one broken screen does not block the rest', () => {
  assert.deepEqual(
    ScreenErrorBoundary.getDerivedStateFromProps({ screen: 'clanker', children: null }, { failed: true, screen: 'dashboard' }),
    { failed: false, screen: 'clanker' },
  );
});

test('a failed screen shows a message with a reload, and a working one shows itself', () => {
  const working = new ScreenErrorBoundary({ screen: 'dashboard', children: 'the screen' });
  assert.equal(working.render(), 'the screen');

  const broken = new ScreenErrorBoundary({ screen: 'dashboard', children: 'the screen' });
  broken.state = { failed: true, screen: 'dashboard' };
  const shown = JSON.stringify(broken.render());
  assert.match(shown, /Something went wrong/);
  assert.match(shown, /Reload/);
  assert.ok(!shown.includes('the screen'));
});

test('the app wraps its screens, and only its screens, in the boundary', () => {
  const app = readFileSync(join(import.meta.dirname, '..', 'src', 'App.tsx'), 'utf8');
  assert.equal(app.split('<ScreenErrorBoundary ').length - 1, 1, 'one boundary');
  const open = app.indexOf('<ScreenErrorBoundary screen={activeTab}>');
  const close = app.indexOf('</ScreenErrorBoundary>');
  assert.ok(open > -1 && close > open);
  const inside = app.slice(open, close);
  for (const screen of ['<AstroClanker', '<SocialDashboard', '<PrivyManualTrading', '<MarketOverview', '<PersonalChartSection', '<PaywallPage']) {
    assert.ok(inside.includes(screen), `${screen} must be inside the boundary`);
  }
  // The ways out of a failed screen stay outside it.
  assert.ok(app.indexOf('className="astr-sidebar"') < open && app.indexOf('className="astr-primary-nav"') < open);
});
