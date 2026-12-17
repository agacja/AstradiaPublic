import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { positionsAnswer, positionsView, TRACK_PARTIAL } from '../src/utils/positions-view.ts';

const src = join(import.meta.dirname, '..', 'src', 'components');
const btc = { coin: 'BTC', side: 'LONG', size: 0.01 };

test('"no positions" is said only when a read of the positions said so', () => {
  // Never read, whatever the list holds meanwhile: loading, then "could not be loaded".
  for (const count of [0, 3]) {
    assert.equal(positionsView({ loaded: false, failed: false }, count), 'loading');
    assert.equal(positionsView({ loaded: false, failed: true }, count), 'unread');
  }
  assert.equal(positionsView({ loaded: true, failed: false }, 0), 'none');
  assert.equal(positionsView({ loaded: true, failed: false }, 2), 'some');
});

test('after one good read, a later failure keeps what that read said', () => {
  assert.equal(positionsView({ loaded: true, failed: true }, 2), 'some');
  assert.equal(positionsView({ loaded: true, failed: true }, 0), 'none');
});

test('an answer that lists positions is read, with the coins opened by hand and the account figures', () => {
  const answer = positionsAnswer(true, {
    success: true, positions: [btc], manualCoins: ['BTC', 7], partial: false,
    accountSummary: { accountValue: 500, withdrawable: 180 },
  });
  assert.deepEqual(answer, { positions: [btc], manualCoins: ['BTC'], accountSummary: { accountValue: 500, withdrawable: 180 }, partial: false });
  // No wallet yet: the server answers with an empty list, and that is a "none".
  assert.deepEqual(positionsAnswer(true, { success: true, positions: [], message: 'No wallet configured' }),
    { positions: [], manualCoins: [], accountSummary: null, partial: false });
});

test('a refusal, a server failure or a body that is not a list of positions says nothing', () => {
  assert.equal(positionsAnswer(false, { success: false, error: 'Service unavailable' }), null);
  assert.equal(positionsAnswer(false, { success: true, positions: [] }), null, 'a failed request is not an answer, whatever its body');
  assert.equal(positionsAnswer(true, { success: false, positions: [] }), null);
  assert.equal(positionsAnswer(true, { success: true }), null);
  assert.equal(positionsAnswer(true, { success: true, positions: null }), null);
  for (const notAnAnswer of [null, undefined, 'ok', 42, []]) assert.equal(positionsAnswer(true, notAnAnswer), null);
});

test('a read that missed one order book is shown for what it found and marked as not the whole picture', () => {
  // What it found replaces what was shown, so a closed position does not linger.
  const empty = positionsAnswer(true, { success: true, positions: [], partial: true });
  assert.deepEqual(empty?.positions, []);
  assert.equal(empty?.partial, true);
  const some = positionsAnswer(true, { success: true, positions: [btc], partial: true });
  assert.deepEqual(some?.positions, [btc]);
  assert.equal(some?.partial, true);
  // Neither screen words an empty partial answer as "no positions". The bot's
  // list is drawn by bot/BotPositions.tsx from what AstroClanker.tsx hands it;
  // the trade desk draws its own.
  const clanker = readFileSync(join(src, 'AstroClanker.tsx'), 'utf8');
  assert.ok(clanker.includes('shown={positionsShown}') && clanker.includes('partial={positionsPartial}'), 'AstroClanker.tsx hands the view on');
  for (const { file, shown, partial } of POSITION_VIEWS) {
    const source = readFileSync(join(src, file), 'utf8');
    const start = source.indexOf(`${shown} === 'none' ? (`);
    assert.ok(start > -1, `${file} has a branch for an empty partial answer`);
    const partialEmpty = source.slice(start, source.indexOf(') : (', start));
    assert.ok(partialEmpty.includes('POSITIONS_PARTIAL'), `${file}: an empty partial answer carries the partial note`);
    assert.ok(source.includes(`${shown} === 'none' && !${partial}`), `${file}: "no positions" is for a whole answer only`);
  }
});

// Where each trading screen draws its positions. The bot page reads them and
// bot/BotPositions.tsx draws them; the trade desk does both.
const POSITION_VIEWS = [
  { page: 'AstroClanker.tsx', file: 'bot/BotPositions.tsx', empty: 'No open positions', shown: 'shown', partial: 'partial', count: 'positions.length' },
  { page: 'PrivyManualTrading.tsx', file: 'PrivyManualTrading.tsx', empty: 'No open positions', shown: 'positionsShown', partial: 'positionsPartial', count: 'livePositions.length' },
] as const;

test('both trading screens draw their positions from that view', () => {
  for (const { page: pageFile, file, empty, shown, partial, count } of POSITION_VIEWS) {
    const page = readFileSync(join(src, pageFile), 'utf8');
    const view = readFileSync(join(src, file), 'utf8');
    assert.ok(page.includes('positionsAnswer<'), `${pageFile} must read the answer through positionsAnswer`);
    const none = view.indexOf(empty);
    // Only a whole read that found nothing: a partial one has its own wording.
    const guard = view.lastIndexOf(`${shown} === 'none' && !${partial} ? (`, none);
    assert.ok(none > -1 && guard > -1 && none - guard < 400, `${file} may say "${empty}" only for a read that said so`);
    assert.ok(view.includes(`${shown} === 'unread' ? (`), `${file} must say when positions could not be loaded`);
    assert.ok(page.includes(`positionsLoaded ? ${count}`), `${pageFile} must not show a count of 0 before anything was read`);
  }
});

test('a realized track record read only in part says so, and never that nothing closed', () => {
  const page = readFileSync(join(src, 'SocialDashboard.tsx'), 'utf8');
  const realized = page.slice(page.indexOf("pnlView === 'realized' ? ("), page.indexOf('Connect a trading wallet to see your realized record.'));
  assert.ok(realized.includes('{rep.truncated && <p role="status"') && realized.includes('{TRACK_PARTIAL}</p>}'),
    'a partial record carries the partial note');
  assert.ok(realized.includes("rep.truncated ? TRACK_PARTIAL : 'Nothing has closed in the last 90 days.'"),
    '"nothing has closed" is said only of a whole record');
  assert.match(TRACK_PARTIAL, /^Partial: /);
  const api = readFileSync(join(import.meta.dirname, '..', 'src', 'utils', 'api.ts'), 'utf8');
  assert.ok(api.includes('truncated?: boolean;'), 'the track record type carries the flag');
});
