import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { refreshSession, sessionRejected, signInRefused } from '../src/utils/session-refresh.ts';

// What the app's request helper throws for a non-2xx answer.
const httpError = (status: number) => Object.assign(new Error(`HTTP ${status}`), { status });

function session() {
  const seen = { user: null as string | null, ended: 0 };
  return { seen, on: { valid: (user: string) => { seen.user = user; }, invalid: () => { seen.ended++; } } };
}

test('only the server refusing the session counts as the session being over', () => {
  for (const refused of [401, 403]) assert.equal(sessionRejected(httpError(refused)), true, String(refused));
  for (const other of [400, 404, 408, 409, 429, 500, 502, 503, 504]) assert.equal(sessionRejected(httpError(other)), false, String(other));
  // No answer at all: fetch rejects with a TypeError that has no status.
  for (const none of [new TypeError('Failed to fetch'), new Error('timeout'), undefined, null, 'offline']) {
    assert.equal(sessionRejected(none), false, String(none));
  }
});

test('a session the server confirms is refreshed', async () => {
  const s = session();
  await refreshSession(async () => ({ success: true, user: 'alice' }), s.on);
  assert.deepEqual(s.seen, { user: 'alice', ended: 0 });
});

test('a session the server refuses is ended', async () => {
  for (const status of [401, 403]) {
    const s = session();
    await refreshSession<string>(async () => { throw httpError(status); }, s.on);
    assert.deepEqual(s.seen, { user: null, ended: 1 }, String(status));
  }
  // An answer that names no member is the server not confirming the session.
  const s = session();
  await refreshSession<string>(async () => ({ success: false }), s.on);
  assert.equal(s.seen.ended, 1);
});

test('a check that could not be completed leaves the member signed in and tells the caller', async () => {
  for (const failure of [new TypeError('Failed to fetch'), httpError(500), httpError(502), httpError(503), httpError(504), httpError(429)]) {
    const s = session();
    await assert.rejects(refreshSession<string>(async () => { throw failure; }, s.on), (thrown) => thrown === failure);
    assert.deepEqual(s.seen, { user: null, ended: 0 }, failure.message);
  }
});

test('a sign-in is turned down for good by any refusal, but not by a timeout, a rate limit or a server failure', () => {
  // 409: the wallet belongs to another account. Asking again gets the same answer.
  for (const refused of [400, 401, 403, 404, 409, 422]) assert.equal(signInRefused(httpError(refused)), true, String(refused));
  for (const unsure of [408, 429, 500, 502, 503, 504]) assert.equal(signInRefused(httpError(unsure)), false, String(unsure));
  for (const none of [new TypeError('Failed to fetch'), undefined, null]) assert.equal(signInRefused(none), false, String(none));
});

test('a sign-in that could not reach the server changes nothing; one the server turned down shows signed out', async () => {
  for (const failure of [new TypeError('Failed to fetch'), httpError(503), httpError(429)]) {
    const s = session();
    await assert.rejects(refreshSession<string>(async () => { throw failure; }, s.on, signInRefused), (thrown) => thrown === failure);
    assert.deepEqual(s.seen, { user: null, ended: 0 }, failure.message);
  }
  for (const status of [401, 409]) {
    const s = session();
    await refreshSession<string>(async () => { throw httpError(status); }, s.on, signInRefused);
    assert.deepEqual(s.seen, { user: null, ended: 1 }, String(status));
  }
  // A session check keeps the stricter rule: 409 says nothing about a session.
  const s = session();
  await assert.rejects(refreshSession<string>(async () => { throw httpError(409); }, s.on));
  assert.equal(s.seen.ended, 0);
});

const contexts = join(import.meta.dirname, '..', 'src', 'contexts');

test('the Privy provider ends a session in one place only, and only on the server\'s word', () => {
  const provider = readFileSync(join(contexts, 'PrivyAuthProvider.tsx'), 'utf8');
  // The one place: the session check, where the server refused the session.
  assert.equal(provider.split('clearAuthToken()').length - 1, 1);
  const verify = provider.slice(provider.indexOf('const verifySession'), provider.indexOf('// React to Privy auth state.'));
  assert.ok(verify.includes('refreshSession(authApi.verify,') && verify.includes('clearAuthToken()'));

  // The sign-in, the page-load check and the refresh all go through the helper.
  const signIn = provider.slice(provider.indexOf('const syncPrivyUser'), provider.indexOf('const verifySession'));
  assert.ok(signIn.includes('await refreshSession(') && signIn.includes('signInRefused'));
  assert.ok(!signIn.includes('catch'), 'a sign-in that failed must not be turned into "signed out"');

  const onLoad = provider.slice(provider.indexOf('// React to Privy auth state.'), provider.indexOf('const refreshAuth'));
  assert.ok(onLoad.includes('check = syncPrivyUser') && onLoad.includes('check = verifySession'));
  assert.ok(onLoad.includes('retryingRead('), 'a check that could not reach the server is tried again');
  assert.ok(!onLoad.includes('.catch('), 'the page-load check must not end the session on a failure of its own');

  const refresh = provider.slice(provider.indexOf('const refreshAuth'), provider.indexOf('// Legacy email/password'));
  assert.ok(refresh.includes('await verifySession()') && !refresh.includes('catch'));
});

test('the Alchemy provider refreshes through the same check', () => {
  const provider = readFileSync(join(contexts, 'AuthContext.tsx'), 'utf8');
  const refresh = provider.slice(provider.indexOf('const refreshAuth'), provider.indexOf('// Initial auth check on mount'));
  assert.ok(refresh.includes('await refreshSession(authApi.verify,'));
  assert.ok(!refresh.includes('catch'), 'refreshAuth must not end the session on a failure of its own');
  assert.equal(refresh.split('clearAuthToken()').length - 1, 1, 'the session ends only where the server refused it');
  const onLoad = provider.slice(provider.indexOf('// Initial auth check on mount'), provider.indexOf('// Legacy login function'));
  assert.ok(onLoad.includes('retryingRead('), 'a check that could not reach the server is tried again');
});
