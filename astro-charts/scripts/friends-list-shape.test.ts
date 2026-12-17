import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { avatarInitial } from '../src/utils/avatar-initial.ts';

const components = join(import.meta.dirname, '..', 'src', 'components');
const page = readFileSync(join(components, 'SocialDashboard.tsx'), 'utf8');
// The page's parts: the profile (Top 8, wall) and the avatar live in social/.
const social = join(components, 'social');
const parts = readdirSync(social).filter((name) => name.endsWith('.tsx')).map((name) => readFileSync(join(social, name), 'utf8'));
const avatarFile = readFileSync(join(social, 'avatar.tsx'), 'utf8');
const profile = readFileSync(join(social, 'profile.tsx'), 'utf8');

test('a friend or request without a picture gets the letter placeholder', () => {
  assert.equal(avatarInitial('luna'), 'L');
  assert.equal(avatarInitial('  seeker-1a2b'), 'S');
  assert.equal(avatarInitial('9lives'), '9');
  // No nick to take a letter from must not break the row either.
  for (const none of ['', '   ', undefined, null]) assert.equal(avatarInitial(none), '?', JSON.stringify(none));
});

test('every picture on the dashboard is drawn by the one component that has the placeholder', () => {
  // The only <img> on the social page and its parts is inside Avatar, and only when there is a picture.
  assert.equal([page, ...parts].join('\n').split('<img').length - 1, 1);
  const avatar = avatarFile.slice(avatarFile.indexOf('export function Avatar('));
  assert.ok(avatar.split('<img').length - 1 === 1, 'the one picture is in Avatar');
  assert.ok(avatar.indexOf('if (src) {') > -1 && avatar.indexOf('if (src) {') < avatar.indexOf('<img'));
  assert.ok(avatar.includes('avatarInitial(email)'));
  assert.ok(avatar.includes('src?: string | null'), 'a missing and a null picture are both allowed');
  // Friends, requests and the Top 8 all go through it.
  for (const row of ['<Avatar src={r.avatar} email={r.nick}', '<Avatar src={f.avatar} email={f.nick} size={24}', '<Avatar src={f.avatar} email={f.nick} size={52}']) {
    assert.ok(page.includes(row), row);
  }
  assert.ok(profile.includes('<Avatar src={person.avatar} email={person.nick}'), 'the Top 8');
});

test('a request the member sent is only ever shown as pending, never as declined', () => {
  const friendsPanel = page.slice(page.indexOf('{friends && ('), page.indexOf('No friends yet'));
  assert.ok(friendsPanel.includes('Request pending: {r.nick}'));
  assert.ok(!/declin/i.test(friendsPanel), 'the friends list must not expect to see a decline');
  // Synastry consent is the one place a decline is named, and the member who
  // was declined is offered exactly what a member who never asked is.
  assert.ok(page.includes("(viewing.synastry === 'none' || viewing.synastry === 'declined')"));
});

test('a request the member sent can be cancelled, in the same words whatever became of it', () => {
  const friendsPanel = page.slice(page.indexOf('{friends && ('), page.indexOf('No friends yet'));
  const sent = friendsPanel.slice(friendsPanel.indexOf('{friends.outgoing.map('));
  // One control per sent request, beside "Request pending", with nothing that depends on the request.
  assert.ok(sent.includes('Request pending: {r.nick}'));
  assert.ok(sent.includes('onClick={() => cancelFriendRequest(r.userId, r.requestId)}'));
  assert.equal(sent.split('Cancel\n').length - 1, 1);
  assert.ok(!sent.includes('?'), 'a sent request must not be worded or offered differently by its state');

  // It withdraws that one request and never ends a friendship: the list on
  // screen can be old, and the request may have been accepted meanwhile.
  const cancel = page.slice(page.indexOf('const cancelFriendRequest'), page.indexOf('const askSynastry'));
  assert.ok(cancel.includes('await socialApi.withdrawFriendRequest(userId, requestId);'));
  assert.ok(!cancel.includes('removeFriend('));
  const api = readFileSync(join(import.meta.dirname, '..', 'src', 'utils', 'api.ts'), 'utf8');
  assert.ok(api.includes('`/social/friends/${userId}?request=${encodeURIComponent(requestId)}`'));
  assert.ok(cancel.includes('await refreshFriends();'));
  assert.ok(!/\.success/.test(cancel), '"nothing to cancel" is done too: the answer must not be branched on');
  assert.ok(!/declin/i.test(cancel));
});
