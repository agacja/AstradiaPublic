import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { signalStrength, signalStrengthText, SIGNAL_STRENGTH_HINT } from '../src/utils/signal-strength.ts';
import { serverSignalToCardSignal, type ServerSignal } from '../src/utils/bot-signal.ts';

const components = join(import.meta.dirname, '..', 'src', 'components');

test('strength is the size of the direction shown, to the nearest five', () => {
  const expected: Array<[direction: number, strength: number]> = [
    [0, 0], [5, 5], [10, 10], [15, 15], [20, 20], [25, 25], [30, 30], [35, 35], [40, 40], [45, 45], [50, 50],
    [55, 55], [60, 60], [65, 65], [70, 70], [75, 75], [80, 80], [85, 85], [90, 90], [95, 95], [100, 100],
  ];
  for (const [direction, strength] of expected) {
    assert.equal(signalStrength(direction), strength, `+${direction}`);
    // Which way the signal leans changes nothing about how strongly.
    assert.equal(signalStrength(-direction), strength, `-${direction}`);
  }
  // A direction that is not a step of five is treated the same way.
  assert.equal(signalStrength(12.3), 10);
  assert.equal(signalStrength(-33.4), 35);
});

test('strength stays between 0 and 100, in steps of five, whatever it is given', () => {
  for (let direction = -400; direction <= 400; direction += 0.5) {
    const strength = signalStrength(direction);
    assert.ok(strength >= 0 && strength <= 100 && strength % 5 === 0, `${direction} gave ${strength}`);
    // A stronger lean never reads as a weaker signal.
    assert.ok(signalStrength(Math.abs(direction) + 0.5) >= strength, `${direction}`);
  }
  assert.equal(signalStrength(250), 100);
  assert.equal(signalStrength(-250), 100);
  assert.equal(Object.is(signalStrength(-0), 0), true);
  // Not a number at all is no strength, never the highest one.
  for (const junk of [NaN, Infinity, -Infinity, undefined as unknown as number, '40' as unknown as number]) {
    assert.equal(signalStrength(junk), 0, String(junk));
  }
});

test('a weak reading shows a low strength whatever confidence the signal carries, the same for every strategy', () => {
  const now = +new Date('2026-11-23T09:30:00Z');
  const row = (strategy: ServerSignal['strategy'], confidence: number, direction: number): ServerSignal => ({
    coin: 'BTC', strategy, enabled: true, timestamp: now, decisionAt: now,
    action: 'SHORT', confidence, risk: 'LEVERAGE', blocked: false, targetExposure: -1,
    scores: { bullish: 35, bearish: 45, volatility: 10, direction, outlook: 'NEUTRAL' },
  });
  // The audited card: a daily signal of the top size tier, confidence 90, leaning only -10.
  const weak = serverSignalToCardSignal(row('archived-daily-v1', 90, -10));
  assert.equal(signalStrength(weak.direction), 10);
  assert.equal(signalStrengthText(weak.direction), 'Signal strength 10');
  // The field itself is still carried for whatever reads it.
  assert.equal(weak.confidence, 90);
  for (const direction of [-60, -10, 0, 25]) {
    const shown = (['revised', 'archived-daily-v1', 'website-backtest-v1'] as const)
      .map((strategy, i) => signalStrength(serverSignalToCardSignal(row(strategy, [90, 55, 0][i], direction)).direction));
    assert.deepEqual(shown, [shown[0], shown[0], shown[0]], `direction ${direction}`);
  }
});

test('it is labelled a strength, never a confidence or a probability', () => {
  assert.equal(signalStrengthText(25), 'Signal strength 25');
  assert.equal(signalStrengthText(-100), 'Signal strength 100');
  for (const direction of [0, 40, -85]) assert.doesNotMatch(signalStrengthText(direction), /confiden|probab|chance|%/i);
  assert.match(SIGNAL_STRENGTH_HINT, /not a probability/);
  assert.doesNotMatch(SIGNAL_STRENGTH_HINT, /confiden/i);
});

test('every place that showed a signal\'s confidence shows the strength of its direction instead', () => {
  // The bot page's two signal displays are drawn in bot/: today's call
  // (BotHero.tsx) and the coin cards (BotCoins.tsx).
  for (const file of ['AstroClanker.tsx', 'bot/BotHero.tsx', 'bot/BotCoins.tsx', 'AssetSignalSummary.tsx', 'CryptoComparison.tsx']) {
    const source = readFileSync(join(components, file), 'utf8');
    assert.doesNotMatch(source, /confidence/, `${file} still reads confidence`);
  }
  for (const file of ['bot/BotHero.tsx', 'bot/BotCoins.tsx', 'AssetSignalSummary.tsx', 'CryptoComparison.tsx']) {
    const source = readFileSync(join(components, file), 'utf8');
    assert.match(source, /signalStrengthText\((signal!?\.direction|p\.net)\)/, file);
    assert.ok(source.includes('SIGNAL_STRENGTH_HINT'), file);
  }
  // The bar on a comparison card is as long as the number beside it: the
  // toolkit Meter is drawn from the same strength, out of 100.
  const comparison = readFileSync(join(components, 'CryptoComparison.tsx'), 'utf8');
  assert.ok(comparison.includes('const strength = showsBias ? signalStrength(p.net) : null;'));
  assert.ok(comparison.includes('<Meter value={strength ?? 0}'));
});

test('the strength formula holds no number of the engine', () => {
  // The website bundle is public. The strength is the size of the direction
  // and nothing else: no weight or factor taken from the scoring.
  const source = readFileSync(join(import.meta.dirname, '..', 'src', 'utils', 'signal-strength.ts'), 'utf8');
  assert.doesNotMatch(source, /0\.7|7\s*\/\s*50|\*\s*7\b/);
});
