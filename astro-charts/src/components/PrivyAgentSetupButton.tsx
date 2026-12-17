import { usePrivyAgentSetup } from '../hooks/usePrivyAgentSetup';
import { Button, ReadMore } from '../redesign/ui';
import { CopyButton, Notice } from './bot/ui';

// One-click "enable automated trading" — creates the user's dedicated trading
// wallet (server-side USER wallet: owned by them, bot signs automatically).
// Only mount this under the Privy provider (or the mock build, whose routes
// answer the same request).
export function PrivyAgentSetupButton({ onDone }: { onDone?: () => void }) {
  const { setupAgent, status, error, isSetup, agentAddress } = usePrivyAgentSetup();

  const busy = status === 'registering';
  const label =
    status === 'registering' ? 'Creating your trading wallet…'
    : status === 'done' ? 'Your trading wallet is ready'
    : isSetup ? 'Run the setup again'
    : 'Create my trading wallet';

  const run = async () => {
    try { await setupAgent(); onDone?.(); } catch { /* surfaced via error */ }
  };

  // Trading needs the wallet funded — HL rejects an unfunded account with
  // "Must deposit before performing actions".
  const needsDeposit = !!error && /deposit/i.test(error);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-1">
        <p className="max-w-[56ch] text-[16px] leading-relaxed text-ink-2">
          One tap creates a trading wallet that is yours. The bot trades with it for you.
        </p>
        <ReadMore label="Who owns this wallet">
          <p className="max-w-[60ch] text-[15px] leading-relaxed text-ink-2">
            You own it: its key can be exported from your account at any time, so you can always use it on Hyperliquid directly. The bot trades with it automatically.
          </p>
        </ReadMore>
      </div>

      {status === 'done' ? (
        <Notice tone="ok">{label}</Notice>
      ) : (
        // Quiet, so it reads as this step's action and not as the form's Continue below it.
        <Button variant="quiet" size="lg" icon="wallet" onClick={run} disabled={busy} className="self-start">
          {label}
        </Button>
      )}

      {status === 'done' && agentAddress && (
        <div className="flex flex-col gap-3 rounded-[18px] bg-mist p-4 md:p-5">
          <p className="text-[16px] font-semibold text-ink">Deposit USDC to it to start trading</p>
          <div className="flex items-center gap-2 rounded-[12px] bg-vellum px-3 py-2">
            <code className="min-w-0 flex-1 select-all break-all text-[14px] text-ink-2">{agentAddress}</code>
            <CopyButton text={agentAddress} />
          </div>
          <p className="text-[15px] leading-relaxed text-ink-2">
            Send USDC on Hyperliquid (Portfolio, then Send) or bridge it on Arbitrum. The bot handles the rest: it moves funds to Perps and trades the coins you switch on.
          </p>
        </div>
      )}

      {error && (
        <Notice tone={needsDeposit ? 'info' : 'error'}>
          {needsDeposit
            ? 'Your trading wallet has no funds yet. Deposit USDC to it, wait for it to arrive, and the bot takes over from there.'
            : error}
        </Notice>
      )}
    </div>
  );
}
