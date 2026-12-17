import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { botActionDone, botStatusView, deskHoldNotice, holdNoticeOutdated, STATUS_REREAD_MS } from '../src/utils/bot-status-view.ts';

const src = join(import.meta.dirname, '..', 'src');
// Every status the placeholder or a stale answer could hold.
const anyStatus = [
  { hasApiKey: false, botEnabled: false },
  { hasApiKey: true, botEnabled: false },
  { hasApiKey: true, botEnabled: true },
  { hasApiKey: false, botEnabled: true },
];
// What the status may say about new positions: the server's three words, no
// word at all (the placeholder, or a server from before it said), and words
// this page does not know.
const anyWord = [undefined, 'allowed', 'held', 'unknown', 'closing-only', '', 'ALLOWED'];
const read = { loaded: true, failed: false };
const said = (view: { headline: string; description: string }) => `${view.headline} ${view.description}`;
// What would say more than "held back for now": a cause, or an operator's word.
const aReason = /because|due to|stop|halt|emergency|kill|store|mark|armed|redis|operator|maintenance|incident/i;

test('a bot status that has not been read is never shown as offline and never offers wallet setup', () => {
  for (const failed of [false, true]) {
    for (const status of anyStatus) {
      for (const newPositions of anyWord) {
        const view = botStatusView({ loaded: false, failed }, { ...status, newPositions });
        assert.equal(view.known, false);
        assert.equal(view.running, false, 'nothing is claimed to be running either');
        assert.equal(view.on, false);
        assert.equal(view.onHold, false, 'a hold is a fact only once the server has said so');
        assert.ok(!/offline/i.test(said(view)), said(view));
        assert.ok(!/connect your|set ?up/i.test(said(view)), said(view));
        assert.ok(!/trading on|holding|on hold/i.test(said(view)), said(view));
        assert.ok(view.action === 'wait' || view.action === 'retry', view.action);
      }
    }
  }
});

test('a status still being read waits; one that could not be read says so and offers a retry', () => {
  const checking = botStatusView({ loaded: false, failed: false }, anyStatus[0]);
  assert.equal(checking.action, 'wait');
  assert.match(checking.headline, /checking/i);

  const unverified = botStatusView({ loaded: false, failed: true }, anyStatus[0]);
  assert.equal(unverified.action, 'retry');
  assert.match(unverified.headline, /could not be verified/i);
});

test('once the server has answered, the bot is shown as it is', () => {
  const noKey = botStatusView(read, { hasApiKey: false, botEnabled: false, newPositions: 'allowed' });
  assert.deepEqual([noKey.known, noKey.headline, noKey.action], [true, 'Bot Offline', 'setup']);

  const stopped = botStatusView(read, { hasApiKey: true, botEnabled: false, newPositions: 'allowed' });
  assert.deepEqual([stopped.headline, stopped.running, stopped.action], ['Bot Offline', false, 'start']);
  assert.equal(stopped.description, 'Ready. Start the bot to begin trading');

  const running = botStatusView(read, { hasApiKey: true, botEnabled: true, newPositions: 'allowed' });
  assert.deepEqual([running.headline, running.running, running.action], ['Bot Running', true, 'stop']);
  assert.equal(running.description, 'Actively trading on astrological signals');
  assert.deepEqual([running.on, running.onHold], [true, false]);
});

test('while the service holds new positions back, a bot that is on is not called running or trading', () => {
  const view = botStatusView(read, { hasApiKey: true, botEnabled: true, newPositions: 'held' });
  assert.equal(view.known, true);
  assert.equal(view.headline, 'Bot On Hold');
  assert.equal(view.running, false);
  assert.equal(view.onHold, true);
  assert.ok(!/running|trading|active/i.test(said(view)), said(view));
  // The three things the member is told, plainly.
  assert.match(view.description, /holding new positions back for now, so your bot is opening none\./);
  assert.match(view.description, /Open positions can still be closed\./);
  assert.match(view.description, /There is nothing you need to do\.$/);
  // And nothing about why.
  assert.ok(!aReason.test(said(view)), said(view));
  // The member's own switch is still on, and still theirs: the button stops the bot.
  assert.equal(view.on, true);
  assert.equal(view.action, 'stop');
});

test('while new positions are held back, a bot that is off is not said to start trading', () => {
  const view = botStatusView(read, { hasApiKey: true, botEnabled: false, newPositions: 'held' });
  assert.deepEqual([view.headline, view.on, view.running, view.onHold], ['Bot Offline', false, false, false]);
  assert.ok(!/begin trading|actively|running/i.test(said(view)), said(view));
  assert.match(view.description, /holding new positions back for now\./);
  assert.match(view.description, /If you start the bot, it will open none until that ends\./);
  assert.match(view.description, /Open positions can still be closed\.$/);
  assert.ok(!aReason.test(said(view)), said(view));
  // Starting the bot is still offered: it is the member's switch.
  assert.equal(view.action, 'start');
});

test('a member without a wallet is asked to connect one, whatever is held back', () => {
  for (const newPositions of anyWord) {
    const view = botStatusView(read, { hasApiKey: false, botEnabled: false, newPositions });
    assert.deepEqual([view.headline, view.action, view.running, view.onHold], ['Bot Offline', 'setup', false, false]);
    assert.match(view.description, /^Connect your Hyperliquid wallet/);
  }
});

test('only the server\'s own word lets the screen say that the bot trades', () => {
  // No word (a server from before it said), "unknown" (it could not tell),
  // and words this page does not know: neither trading nor a hold is claimed.
  for (const newPositions of anyWord.filter(word => word !== 'allowed' && word !== 'held')) {
    const on = botStatusView(read, { hasApiKey: true, botEnabled: true, newPositions });
    assert.deepEqual([on.headline, on.on, on.running, on.onHold, on.action], ['Bot On', true, false, false, 'stop'], String(newPositions));
    assert.equal(on.description, 'Your bot is switched on. Whether it is trading right now could not be checked.');
    assert.ok(!/actively|running|holding|on hold/i.test(said(on)), said(on));

    const off = botStatusView(read, { hasApiKey: true, botEnabled: false, newPositions });
    assert.deepEqual([off.headline, off.running, off.onHold, off.action], ['Bot Offline', false, false, 'start'], String(newPositions));
    assert.equal(off.description, 'Ready. Start the bot to begin trading');
  }
});

test('whatever is held back, the main button does what the member\'s own switch decides', () => {
  for (const status of anyStatus) {
    const usual = botStatusView(read, { ...status, newPositions: 'allowed' }).action;
    assert.equal(usual, !status.hasApiKey ? 'setup' : status.botEnabled ? 'stop' : 'start');
    for (const newPositions of anyWord) {
      const view = botStatusView(read, { ...status, newPositions });
      assert.equal(view.action, usual, `${JSON.stringify(status)} ${newPositions}`);
      assert.equal(view.on, status.botEnabled);
      // Running and on hold are never both said, and neither of a bot that is off.
      assert.equal(view.running, status.botEnabled && newPositions === 'allowed');
      assert.equal(view.onHold, status.botEnabled && newPositions === 'held');
    }
  }
});

test('a later failed read does not take away an answer the server already gave', () => {
  const view = botStatusView({ loaded: true, failed: true }, { hasApiKey: true, botEnabled: true, newPositions: 'allowed' });
  assert.deepEqual([view.known, view.headline, view.action], [true, 'Bot Running', 'stop']);
  // Nor a hold it was told of: the screen goes on saying so until a read says otherwise.
  const held = botStatusView({ loaded: true, failed: true }, { hasApiKey: true, botEnabled: true, newPositions: 'held' });
  assert.deepEqual([held.known, held.headline, held.onHold, held.action], [true, 'Bot On Hold', true, 'stop']);
});

test('the bot screens take what they say from the read state, not from the placeholder', () => {
  // The placeholder status says "no key, bot off". These are the places that
  // used to show it as fact when the read had failed.
  const hook = readFileSync(join(src, 'hooks', 'useTradingConfig.ts'), 'utf8');
  assert.ok(hook.includes('statusLoaded,') && hook.includes('statusError,'), 'the hook must expose whether the status was read');
  // The placeholder has no word about new positions, so it can never read as "allowed".
  assert.ok(hook.includes("useState<TradingConfigStatus>({ hasApiKey: false, botEnabled: false, enabledCoins: ['BTC'] })"));
  assert.ok(hook.includes('newPositions?: string;'), 'the status carries the server\'s word as it came');

  const clanker = readFileSync(join(src, 'components', 'AstroClanker.tsx'), 'utf8');
  const hero = readFileSync(join(src, 'components', 'bot', 'BotHero.tsx'), 'utf8');
  assert.ok(clanker.includes('botStatusView({ loaded: statusLoaded, failed: statusError }, status)'));
  assert.ok(clanker.includes('<BotHero\n        bot={bot}'), 'the hero draws the view the page made');
  for (const file of [clanker, hero]) assert.ok(!file.includes("'Bot Offline'"), 'the bot screen must not word the status itself');
  // Today's call and the coin cards both wait for the coins the bot trades.
  assert.equal(clanker.match(/: !enabledCoinsLoaded(\s*\/\/[^\n]*)*\s*\?/g)?.length, 2, 'the signal matrix must wait for the coins the bot trades');

  const manual = readFileSync(join(src, 'components', 'PrivyManualTrading.tsx'), 'utf8');
  const waits = manual.indexOf('if (!statusLoaded) {');
  assert.ok(waits > -1 && waits < manual.indexOf('if (!status.hasApiKey) {'),
    'manual trading must not ask for wallet setup before the status is read');

  const signals = readFileSync(join(src, 'hooks', 'useBotSignals.ts'), 'utf8');
  assert.ok(signals.includes('enabledCoinsLoaded,') && signals.includes('enabledCoinsError,'));
});

test('the bot screen shows a bot as trading only while it is, and learns of a hold without a reload', () => {
  const clanker = readFileSync(join(src, 'components', 'AstroClanker.tsx'), 'utf8');
  const hero = readFileSync(join(src, 'components', 'bot', 'BotHero.tsx'), 'utf8');
  const ui = readFileSync(join(src, 'components', 'bot', 'ui.tsx'), 'utf8');
  // What shows a bot at work goes by `running`, which a hold switches off: the
  // status mark (its spark travels only while the bot trades, and a hold has
  // its own look) and the button that clears a daily-loss pause.
  assert.ok(hero.includes("return bot.running ? 'running' : bot.onHold ? 'hold' : bot.on ? 'on' : 'off';"), 'the status mark');
  assert.ok(ui.includes("const moving = mood === 'running';"), 'the mark moves only while the bot trades');
  assert.match(hero, /\{bot\.running && \(\s*<Button[^>]*onClick=\{onClearPause\}/, 'the pause button');
  // The screen words none of it itself: the headline and the line under it are the view's.
  assert.ok(hero.includes('{bot.headline}') && hero.includes('{bot.description}'), 'the words are the view\'s');
  for (const [name, file] of [['AstroClanker.tsx', clanker], ['BotHero.tsx', hero]] as const) {
    for (const worded of ['Actively trading', 'Bot Running', 'Bot On Hold', 'opening none']) {
      assert.ok(!file.includes(worded), `${name}: ${worded}`);
    }
  }
  // The main button, and what a signal card says the bot keeps, go by the
  // member's own switch, as they did.
  assert.ok(hero.includes("action === 'stop' ? 'Stop the bot' : 'Start the bot'"), 'the main button follows the view\'s action');
  assert.ok(clanker.includes('isEnabled && bot.on)'));
  // A hold begins and ends without the member doing anything, so the status is
  // read again every minute while the screen is open, through the hook's own
  // reader.
  assert.equal(STATUS_REREAD_MS, 60_000);
  assert.ok(clanker.includes('setInterval(() => { void refreshStatus(); }, STATUS_REREAD_MS)'));
  const hook = readFileSync(join(src, 'hooks', 'useTradingConfig.ts'), 'utf8');
  assert.ok(hook.includes('refreshStatus: fetchStatus,'));
});

test('the trade desk says, before an order is tried, that new positions are held back', () => {
  const notice = deskHoldNotice({ loaded: true }, { newPositions: 'held' });
  assert.ok(notice);
  assert.match(notice, /^Astradia is holding new positions back for now, /);
  assert.match(notice, /so an order that opens or adds to a position will not be placed\./);
  assert.match(notice, /You can still close open positions\.$/);
  // Nothing about why, and nothing about the bot: this is the member's own order.
  assert.ok(!aReason.test(notice), notice);
  assert.ok(!/bot/i.test(notice), notice);
  // Only on the server's own word...
  for (const newPositions of anyWord.filter(word => word !== 'held')) {
    assert.equal(deskHoldNotice({ loaded: true }, { newPositions }), null, String(newPositions));
  }
  // ...and never before the status has been read, whatever the placeholder holds.
  for (const newPositions of anyWord) {
    assert.equal(deskHoldNotice({ loaded: false }, { newPositions }), null, String(newPositions));
  }
});

test('an answer that contradicts the line on the desk has the status read at once', () => {
  // Refused as held back while no line says so.
  assert.equal(holdNoticeOutdated(false, { placedOpening: false, heldBack: true }), true);
  // An order that opens was placed while the line says none will be.
  assert.equal(holdNoticeOutdated(true, { placedOpening: true, heldBack: false }), true);
  // Answers that agree with what is shown...
  assert.equal(holdNoticeOutdated(true, { placedOpening: false, heldBack: true }), false);
  assert.equal(holdNoticeOutdated(false, { placedOpening: true, heldBack: false }), false);
  // ...and answers that say nothing about new positions: a close, any other refusal.
  for (const shown of [false, true]) {
    assert.equal(holdNoticeOutdated(shown, { placedOpening: false, heldBack: false }), false, String(shown));
  }
});

test('the trade desk shows the line above its button, keeps the button, and learns of a hold without a reload', () => {
  const manual = readFileSync(join(src, 'components', 'PrivyManualTrading.tsx'), 'utf8');
  // The line is the view's, on the status as it was read, and the desk words none of it.
  assert.ok(manual.includes('const holdNotice = deskHoldNotice({ loaded: statusLoaded }, status);'));
  // The desk draws it in a Callout (bot/ui.tsx), which is announced as a status.
  assert.ok(manual.includes('{holdNotice && <Callout>{holdNotice}</Callout>}'));
  const ui = readFileSync(join(src, 'components', 'bot', 'ui.tsx'), 'utf8');
  assert.match(ui.slice(ui.indexOf('export function Callout(')), /^[^]*?return \(\s*<div role="status"/, 'the line is a status');
  assert.ok(!manual.includes('Astradia is holding'));
  // It stands before the order button, and the button is as it was: only an
  // order in flight disables it. What the page read may be a minute old, so
  // the server's answer is what refuses the order or places it.
  const line = manual.indexOf('{holdNotice && <Callout>');
  const button = manual.indexOf('onClick={() => submitOrder({})}');
  assert.ok(line > -1 && line < button);
  assert.match(manual, /disabled=\{busy\}\s+onClick=\{\(\) => submitOrder\(\{\}\)\}/);
  assert.ok(!/disabled=\{[^}]*holdNotice/.test(manual));
  // The status is read again every minute, and at once when an order's answer
  // contradicts the line.
  assert.ok(manual.includes('setInterval(() => { void refreshStatus(); }, STATUS_REREAD_MS)'));
  assert.ok(manual.includes("const answered = { placedOpening: d.success === true && !attempt.body.reduceOnly, heldBack: answerCode(d) === 'NEW_POSITIONS_HELD' };"));
  assert.ok(manual.includes('if (holdNoticeOutdated(holdNotice !== null, answered)) void refreshStatus();'));
});

test('after an action on the bot, the screen says what was done', () => {
  assert.match(botActionDone('stop'), /^Bot stopped/);
  assert.ok(!/started/i.test(botActionDone('stop')), 'a stop must never be confirmed as a start');
  assert.match(botActionDone('stop'), /positions stay open/i);
  assert.equal(botActionDone('start'), 'Bot started');
  // Saving a wallet key also switches the bot on.
  assert.match(botActionDone('connect'), /wallet connected/i);
  assert.match(botActionDone('connect'), /bot started/i);
  for (const action of ['stop', 'start', 'connect'] as const) assert.notEqual(botActionDone(action), 'Success');

  // The bot screen takes the sentence from the action, not from the status.
  const clanker = readFileSync(join(src, 'components', 'AstroClanker.tsx'), 'utf8');
  assert.ok(!clanker.includes("? 'Bot started' : 'Success'"));
  for (const action of ["showDone('stop')", "showDone('start')", "showDone('connect')"]) assert.ok(clanker.includes(action), action);
});
