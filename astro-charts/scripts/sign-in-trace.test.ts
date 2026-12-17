import { test } from 'node:test';
import assert from 'node:assert/strict';
import { signInMayExist } from '../src/utils/sign-in-trace.ts';

const browser = (stored: Record<string, string> = {}, cookies = '', search = '') => ({
  stored: (key: string) => stored[key] ?? null,
  cookies,
  search,
});

test('a first-time visitor has no sign-in to restore', () => {
  assert.equal(signInMayExist(browser()), false);
});

test('what the sign-in library leaves with every guest is not a sign-in', () => {
  // Read from a guest's browser after one visit to the live page, 2026-11-27.
  const guest = {
    'privy:caid': 'an-analytics-id',
    'privy:connections': '[]',
    'privy:sent:app-id:7288515146478520': '1',
    'alchemy-account-state': '{}',
    'base-acc-sdk.store': '{}',
    astrocharts_birth_owner: 'guest',
  };
  assert.equal(signInMayExist(browser(guest, 'cf_clearance=x; theme=light')), false);
});

test('our own session token is a sign-in', () => {
  assert.equal(signInMayExist(browser({ auth_token: 'a.b.c' })), true);
});

test("the library's tokens are a sign-in, in storage or in cookies", () => {
  for (const key of ['privy:token', 'privy:refresh_token', 'privy:id_token', 'privy:pat']) {
    assert.equal(signInMayExist(browser({ [key]: 'x' })), true, key);
  }
  for (const cookie of ['privy-token=x', 'privy-refresh-token=x', 'privy-id-token=x', 'privy-session=t']) {
    assert.equal(signInMayExist(browser({}, `theme=light; ${cookie}`)), true, cookie);
    assert.equal(signInMayExist(browser({}, cookie)), true, cookie);
  }
  assert.equal(signInMayExist(browser({}, 'not-privy-token=x; xprivy-session=t')), false);
});

test('a visitor on the way back from Google is in the middle of a sign-in', () => {
  assert.equal(signInMayExist(browser({ 'privy:state_code': 's', 'privy:code_verifier': 'v' })), true);
  assert.equal(signInMayExist(browser({}, '', '?privy_oauth_state=s&privy_oauth_code=c&privy_oauth_provider=google')), true);
  assert.equal(signInMayExist(browser({}, '', '?utm_source=friend')), false);
});

test('storage that cannot be read means a guest, not a crash', () => {
  const blocked = { stored: () => { throw new Error('storage is disabled'); }, cookies: '', search: '' };
  assert.equal(signInMayExist(blocked), false);
});
