import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { prefsDocToSave } from '../src/utils/social-prefs.ts';

const starter = [{ id: 'w-today', type: 'personal-today' as const, shared: false }];
const stored = {
  widgets: [{ id: 'w-1', type: 'asset' as const, symbol: 'BTC', shared: true }],
  profile: { headline: 'hello', aboutMe: 'about me' },
  top8: ['friend-1', 'friend-2'],
};

test('nothing is saved until the stored dashboard has been read', () => {
  // The read failed: the page holds starter widgets, an empty profile and an
  // empty Top 8. Saving any change would replace what the member stored.
  const placeholder = { widgets: starter, profile: {}, top8: [] };
  assert.equal(prefsDocToSave(false, placeholder, { widgets: [...starter, { id: 'w-2', type: 'transits', shared: false }] }), null);
  assert.equal(prefsDocToSave(false, placeholder, { profile: { headline: 'typed before the page loaded' } }), null);
  assert.equal(prefsDocToSave(false, placeholder, { top8: ['friend-1'] }), null);
  // Still loading: no widgets at all yet.
  assert.equal(prefsDocToSave(false, { widgets: null, profile: {}, top8: [] }, { profile: { headline: 'x' } }), null);
  assert.equal(prefsDocToSave(true, { widgets: null, profile: {}, top8: [] }, { profile: { headline: 'x' } }), null);
});

test('once read, a save carries every field it does not change', () => {
  assert.deepEqual(prefsDocToSave(true, stored, { profile: { ...stored.profile, headline: 'new' } }), {
    widgets: stored.widgets, profile: { headline: 'new', aboutMe: 'about me' }, top8: stored.top8,
  });
  assert.deepEqual(prefsDocToSave(true, stored, { top8: ['friend-2'] }), {
    widgets: stored.widgets, profile: stored.profile, top8: ['friend-2'],
  });
  assert.deepEqual(prefsDocToSave(true, stored, { widgets: [] }), {
    widgets: [], profile: stored.profile, top8: stored.top8,
  });
});

test('the dashboard saves only through that check, and a failed read is not taken for an empty dashboard', () => {
  const page = readFileSync(join(import.meta.dirname, '..', 'src', 'components', 'SocialDashboard.tsx'), 'utf8');
  assert.equal(page.split('socialApi.setPrefs(').length - 1, 1, 'one place saves the document');
  const save = page.slice(page.indexOf('const saveDoc'), page.indexOf('const savePrefs'));
  assert.ok(save.includes('prefsDocToSave(prefsLoaded,'));
  assert.ok(save.indexOf('if (!doc)') < save.indexOf('setWidgets(') && save.indexOf('if (!doc)') < save.indexOf('socialApi.setPrefs('),
    'a refused save must change nothing, on screen or on the server');
  // The failed read: marks nothing as loaded.
  const failed = page.slice(page.indexOf('const loadPrefs'), page.indexOf('const loadFriends'));
  const onFailure = failed.slice(failed.indexOf('.catch('));
  assert.ok(onFailure.includes('setPrefsFailed(true)') && !onFailure.includes('setPrefsLoaded(true)'));
});

test('the page speaks to members, not about deployments', () => {
  const page = readFileSync(join(import.meta.dirname, '..', 'src', 'components', 'SocialDashboard.tsx'), 'utf8');
  assert.ok(page.includes('Friends and profiles are temporarily unavailable. Try again in a moment.'));
  // Wording about the service being "deployed" is for the people who run it.
  const said = page.split('\n').filter(line => !line.trim().startsWith('//'));
  for (const line of said) assert.ok(!/until it is deployed|after deployment/i.test(line), line.trim());
});
