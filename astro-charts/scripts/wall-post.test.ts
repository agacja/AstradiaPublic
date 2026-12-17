import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { wallPicture, wallPostFailureText } from '../src/utils/wall-post.ts';

const OFFLINE = 'Could not post — social service offline.';

test('posting too fast on one wall says so', () => {
  assert.equal(wallPostFailureText({ status: 429, code: 'WALL_RATE_LIMITED' }, true), "You're posting too fast here. Try again later.");
  assert.equal(wallPostFailureText({ status: 429, code: 'WALL_RATE_LIMITED' }, false), "You're posting too fast here. Try again later.");
});

test('a wall full of the member\'s own comments says so, and says to delete one only where that can be done', () => {
  assert.equal(wallPostFailureText({ status: 429, code: 'WALL_FULL' }, true),
    "You've reached the limit of comments on this wall. Delete an old one to post again.");
  assert.equal(wallPostFailureText({ status: 429, code: 'WALL_FULL' }, false),
    "You've reached the limit of comments on this wall.");
});

test('posting on the wall of someone who is no longer a friend says so', () => {
  assert.equal(wallPostFailureText({ status: 403 }, true), "You can only post on a friend's wall.");
  assert.equal(wallPostFailureText({ status: 403, code: 'FORBIDDEN' }, true), "You can only post on a friend's wall.");
});

test('anything else keeps the general sentence', () => {
  // A rate limit that is not about this wall, a server failure, no answer at all.
  for (const other of [{ status: 429 }, { status: 429, code: 'RATE_LIMITED' }, { status: 500 }, { status: 503 }, { status: 400, code: 'BAD_REQUEST' }, {}, null, undefined]) {
    assert.equal(wallPostFailureText(other, true), OFFLINE, JSON.stringify(other));
  }
});

test('the wall uses that mapping, and a post that went through is never reported as failed', () => {
  const page = readFileSync(join(import.meta.dirname, '..', 'src', 'components', 'SocialDashboard.tsx'), 'utf8');
  const post = page.slice(page.indexOf('const postOnWall'), page.indexOf('const deleteWallComment'));
  assert.ok(post.includes('wallPostFailureText(e instanceof ApiError ? e : null, !!myUserId)'));
  // Only the post itself is inside the try: the wall is read again outside it.
  const tried = post.slice(post.indexOf('try {'), post.indexOf('} catch'));
  assert.ok(tried.includes('socialApi.postWall(') && !tried.includes('friendWall('));
  // The control the "delete an old one" sentence points at: one's own comments on a friend's wall.
  assert.ok(page.includes('<WallFeed page={friendWall} canRemove={(note) => note.authorId === myUserId}'));
  const feed = wallFeed();
  assert.ok(feed.includes('{canRemove(note) && (') && feed.includes('label="Remove this note"'));
});

test('a wall page with a pictures map draws each picture from it', () => {
  const page = { pictures: { u1: 'data:image/png;base64,AAAA', u2: 'data:image/jpeg;base64,BBBB' } };
  assert.equal(wallPicture(page, { authorId: 'u1' }), 'data:image/png;base64,AAAA');
  assert.equal(wallPicture(page, { authorId: 'u2' }), 'data:image/jpeg;base64,BBBB');
  // An author with no picture is not in the map: the letter placeholder.
  assert.equal(wallPicture(page, { authorId: 'u3' }), undefined);
  // Names every object answers to are not pictures.
  for (const id of ['constructor', '__proto__', 'toString', 'hasOwnProperty']) {
    assert.equal(wallPicture(page, { authorId: id }), undefined, id);
  }
  // With a map, the comment's own field is not what is drawn.
  assert.equal(wallPicture({ pictures: {} }, { authorId: 'u1', authorAvatar: 'data:stale' }), undefined);
});

test('a wall page from an older social service draws the picture on each comment', () => {
  assert.equal(wallPicture({}, { authorId: 'u1', authorAvatar: 'data:image/png;base64,AAAA' }), 'data:image/png;base64,AAAA');
  assert.equal(wallPicture({ pictures: null }, { authorId: 'u1', authorAvatar: 'data:x' }), 'data:x');
  assert.equal(wallPicture({}, { authorId: 'u1' }), undefined);
  assert.equal(wallPicture({}, { authorId: 'u1', authorAvatar: null }), undefined);
});

test('both walls ask for the pictures map and draw from it', () => {
  const api = readFileSync(join(import.meta.dirname, '..', 'src', 'utils', 'api.ts'), 'utf8');
  assert.ok(api.includes("'/social/wall?pictures=map'"));
  assert.ok(api.includes('`/social/friends/${userId}/wall?pictures=map`'));
  const page = readFileSync(join(import.meta.dirname, '..', 'src', 'components', 'SocialDashboard.tsx'), 'utf8');
  // Both walls are drawn by the one feed, and the feed draws each picture from the page's map.
  assert.ok(page.includes('<WallFeed page={friendWall}') && page.includes('<WallFeed page={wall}'));
  const feed = wallFeed();
  assert.ok(feed.includes('const picture = wallPicture(page, note);'));
  assert.ok(feed.includes('<Avatar src={picture} email={note.authorNick}'));
  assert.ok(!feed.includes('authorAvatar') && !page.includes('authorAvatar'), 'no wall picture is drawn from the comment directly');
});

/** The wall's feed, which draws the notes of both walls (src/components/social/profile.tsx). */
function wallFeed(): string {
  const profile = readFileSync(join(import.meta.dirname, '..', 'src', 'components', 'social', 'profile.tsx'), 'utf8');
  const start = profile.indexOf('export function WallFeed(');
  assert.ok(start > -1, 'WallFeed is in profile.tsx');
  return profile.slice(start, profile.indexOf('\nexport function', start + 1));
}
