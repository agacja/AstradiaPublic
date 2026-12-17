/**
 * What the bot screen may say about the member's bot.
 *
 * Until the server has answered, nothing is known: the member may have a bot
 * that is trading right now. So a status that has not been read, or could not
 * be read, is never shown as "offline" and never offers wallet setup. It is
 * shown as being checked, or as unverified with a way to try again.
 *
 * Whether a bot trades is not its member's switch alone. The service can hold
 * back every order that opens or adds to a position, for all members at once,
 * and says so in the status (`newPositions`). A bot that is on is then not
 * called running: the screen says that it opens nothing for now, that open
 * positions can still be closed, and that the member has nothing to do. It
 * says nothing about why. The member's own switch stays theirs to use.
 */
export interface BotStatusView {
  /** The server's answer is in hand. Everything else here is a fact only then. */
  known: boolean;
  /**
   * The member's own switch is on. A bot that is on still looks after the
   * positions it holds while new ones are held back.
   */
  on: boolean;
  /** On, and the service holds nothing back: the bot trades. */
  running: boolean;
  /** On, while the service holds new positions back. */
  onHold: boolean;
  /** The line in the status bar. */
  headline: string;
  /** The sentence under the bot's name. */
  description: string;
  /** What the main button does. */
  action: 'wait' | 'retry' | 'setup' | 'stop' | 'start';
}

/** A bot that is on, while the service holds new positions back. */
const HELD_BOT_ON =
  'Astradia is holding new positions back for now, so your bot is opening none. Open positions can still be closed. There is nothing you need to do.';
/** A bot that is off, while the service holds new positions back. */
const HELD_BOT_OFF =
  'Astradia is holding new positions back for now. If you start the bot, it will open none until that ends. Open positions can still be closed.';
/** A bot that is on, when the server did not say whether anything is held back. */
const UNCHECKED_BOT_ON =
  'Your bot is switched on. Whether it is trading right now could not be checked.';

export function botStatusView(
  read: { loaded: boolean; failed: boolean },
  status: { hasApiKey: boolean; botEnabled: boolean; newPositions?: string },
): BotStatusView {
  if (!read.loaded) {
    return read.failed
      ? {
          known: false, on: false, running: false, onHold: false, action: 'retry',
          headline: 'Bot status could not be verified',
          description: 'Your bot status could not be loaded. This does not stop or change your bot. Trying again…',
        }
      : {
          known: false, on: false, running: false, onHold: false, action: 'wait',
          headline: 'Checking bot status…',
          description: 'Checking your bot status…',
        };
  }
  const on = status.botEnabled;
  // The server's word for new positions. Only its own "allowed" lets the
  // screen say that the bot trades: an answer without the word, or with one
  // this page does not know, claims neither trading nor a hold.
  const allowed = status.newPositions === 'allowed';
  const held = status.newPositions === 'held';
  return {
    known: true,
    on,
    running: on && allowed,
    onHold: on && held,
    headline: !on ? 'Bot Offline' : allowed ? 'Bot Running' : held ? 'Bot On Hold' : 'Bot On',
    description: !status.hasApiKey
      ? 'Connect your Hyperliquid wallet to start automated trading'
      : on
        ? allowed ? 'Actively trading on astrological signals' : held ? HELD_BOT_ON : UNCHECKED_BOT_ON
        : held ? HELD_BOT_OFF : 'Ready. Start the bot to begin trading',
    // A hold changes nothing here: stopping and starting the bot stay the
    // member's own to do.
    action: !status.hasApiKey ? 'setup' : on ? 'stop' : 'start',
  };
}

/**
 * How often a screen that says whether new positions are held back reads the
 * status again while it is open. A hold begins and ends without the member
 * doing anything, so a screen that read the status once would go on saying
 * "running" through a hold, or "held back" after it has ended.
 */
export const STATUS_REREAD_MS = 60_000;

/**
 * The line the manual-trading desk shows above its order button while the
 * service holds new positions back, or null when it has nothing to say.
 *
 * It follows the rule of the bot screen: it is shown only on the server's own
 * word, never before the status has been read, and it gives no reason. The
 * desk's button stays as it is. What the page read may be a minute old, so it
 * is the server's answer to the order that refuses it or places it.
 */
export function deskHoldNotice(read: { loaded: boolean }, status: { newPositions?: string }): string | null {
  if (!read.loaded || status.newPositions !== 'held') return null;
  return 'Astradia is holding new positions back for now, so an order that opens or adds to a position will not be placed. You can still close open positions.';
}

/**
 * Whether the answer to an order says something about new positions that the
 * desk does not show, so that the status is worth reading at once instead of
 * at the next minute: the order was refused as held back while no line says
 * so, or an order that opens or adds was placed while the line says none
 * will be.
 */
export function holdNoticeOutdated(shown: boolean, answer: { placedOpening: boolean; heldBack: boolean }): boolean {
  return answer.heldBack ? !shown : answer.placedOpening && shown;
}

/** An action on the bot that the member asked for and the server carried out. */
export type BotAction = 'stop' | 'start' | 'connect';

/**
 * What the bot screen says after such an action: what was actually done.
 *
 * It used to say "Bot started" whenever the status still read as running, so
 * a stop whose status had not been read again yet was confirmed as a start,
 * and otherwise only "Success". Stopping switches the bot off and nothing
 * else: it does not close what the bot has open, and the member should know.
 * Saving a wallet key also starts the bot.
 */
export function botActionDone(action: BotAction): string {
  if (action === 'stop') return 'Bot stopped. Open positions stay open.';
  if (action === 'start') return 'Bot started';
  return 'Wallet connected and bot started';
}
