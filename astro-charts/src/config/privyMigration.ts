// Alchemy → Privy key-migration config.
//
// @privy-io/alchemy-migration's <MigrationProvider> re-authenticates a returning
// Alchemy user on their first Privy login and transfers their embedded-wallet
// KEYS from Alchemy's TEE to Privy's — so the wallet ADDRESS (and therefore
// their funded Hyperliquid account) is preserved. Without this, a Privy login
// would mint a brand-new empty wallet and orphan the user's funds.
//
// The alchemyConfig here MUST mirror the app's ORIGINAL Account Kit config
// (same API key + chain) so the SDK can find each user's existing wallet.
import { createMigrationConfig } from '@privy-io/alchemy-migration';
import {
  sepolia, mainnet, base, baseSepolia, arbitrum, arbitrumSepolia, hyperliquid, alchemy,
} from '@account-kit/infra';

const apiKey = import.meta.env.VITE_ALCHEMY_API_KEY || 'demo-api-key';

const networkMap = {
  sepolia, mainnet, base, 'base-sepolia': baseSepolia,
  arbitrum, 'arbitrum-sepolia': arbitrumSepolia, hyperliquid,
} as const;

const networkName = (import.meta.env.VITE_ALCHEMY_NETWORK || 'hyperliquid') as keyof typeof networkMap;
const chain = networkMap[networkName] || hyperliquid;

// Same auth options the app has always shown (email + Google/Apple social).
export const migrationAlchemyConfig = createMigrationConfig(
  {
    transport: alchemy({ apiKey }),
    chain,
    ssr: false,
  },
  {
    auth: {
      sections: [
        [{ type: 'email' as const }],
        [
          { type: 'social' as const, authProviderId: 'google' as const, mode: 'popup' as const },
          { type: 'social' as const, authProviderId: 'apple' as const, mode: 'popup' as const },
        ],
      ],
    },
  },
);
