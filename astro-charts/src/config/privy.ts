// Privy configuration (Alchemy migrated its embedded signer to Privy).
//
// This is only used when VITE_AUTH_PROVIDER=privy. Until you create a Privy app
// and set VITE_PRIVY_APP_ID, the app stays on Alchemy Account Kit (the default),
// so nothing here affects the current login.
//
// Dashboard setup (https://dashboard.privy.io):
//   1. Create an app → copy its App ID into VITE_PRIVY_APP_ID.
//   2. Enable Login methods: Email and Google (to match the current UX).
//   3. Enable Embedded wallets (EVM) so users get a self-custodial wallet.
//   4. Put the App ID (and, server-side, the same value in PRIVY_APP_ID) so the
//      backend can verify access tokens.
//   5. Add https://astradia.xyz under App settings > Domains > Allowed origins.
//      Login stays on the current domain; there is no legacy-domain redirect.
import type { PrivyClientConfig } from '@privy-io/react-auth';

// Your Privy App ID, read from VITE_PRIVY_APP_ID. The product's own id is not
// part of the public source.
export const privyAppId = (import.meta.env.VITE_PRIVY_APP_ID as string) || '';

// Whether Privy is the active auth backend. Defaults to Alchemy.
export const authProvider = (import.meta.env.VITE_AUTH_PROVIDER as string) || 'alchemy';
export const usePrivyAuth = authProvider === 'privy';

export const privyConfig: PrivyClientConfig = {
  // Both methods must also be enabled in the Privy dashboard.
  loginMethods: ['email', 'google'],
  appearance: {
    theme: 'dark',
    accentColor: '#818cf8',
    logo: undefined,
  },
  // CRITICAL: do NOT auto-create a wallet on login. Per Alchemy's own migration
  // docs, `createOnLogin: 'users-without-wallets'` (or leaving it unset) makes
  // Privy create a fresh wallet immediately on login -- BEFORE MigrationProvider
  // gets a chance to check whether this user has an existing Alchemy wallet to
  // transfer instead. This was the root cause of every login minting a brand
  // new, unfunded wallet instead of migrating the real one. Wallet creation for
  // genuinely new users (who have nothing to migrate) is done manually in
  // PrivyAuthProvider, gated on useMigration().needsMigration === false.
  embeddedWallets: {
    ethereum: {
      createOnLogin: 'off',
    },
  },
};
