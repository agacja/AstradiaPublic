// Buffer polyfill for Alchemy SDK OAuth (some deps check globalThis.Buffer)
import { Buffer } from 'buffer'
globalThis.Buffer = globalThis.Buffer || Buffer

import { StrictMode, useCallback, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { AlchemyAccountProvider } from '@account-kit/react'
import { PrivyProvider } from '@privy-io/react-auth'
import { MigrationProvider } from '@privy-io/alchemy-migration'
import { alchemyConfig } from './config/alchemy'
import { migrationAlchemyConfig } from './config/privyMigration'
import { privyAppId, privyConfig, usePrivyAuth } from './config/privy'
import { AuthProvider } from './contexts/AuthContext'
import { PrivyAuthProvider } from './contexts/PrivyAuthProvider'
import { GuestAuthProvider } from './contexts/GuestAuthProvider'
import { signInMayExist } from './utils/sign-in-trace'
// REDESIGN REFERENCE BUILD: `npm run dev:mock` answers the API and sign-in
// from src/mocks. TODO(redesign): remove these two imports and both MOCK_MODE
// branches below when porting to production.
import { MOCK_MODE } from './mocks/mode'
import { MockAuthProvider } from './mocks/MockAuthProvider'
// Account Kit styles - import before index.css so our styles can override
// NOTE: '@account-kit/react/styles.css' is NOT imported here — a JS-side import
// lands unlayered and outranks every cascade layer. It is imported from
// index.css into layer(vendor) instead. See the comment there.
import '@privy-io/alchemy-migration/styles.css'
import './index.css'
import App from './App.tsx'

// Create a React Query client for Alchemy Account Kit
const queryClient = new QueryClient()

// Select the auth backend at the root. Default = Alchemy (existing login,
// untouched). Set VITE_AUTH_PROVIDER=privy + VITE_PRIVY_APP_ID to switch to
// Privy (Alchemy's migrated signer). Exactly one provider tree is mounted, so
// hooks from the unused SDK never run.
//
// Under Privy a visitor with no sign-in to restore gets GuestAuthProvider
// instead, and Privy is mounted when they press "Sign in". Mounted, Privy
// opens a hidden frame on auth.privy.io for every visitor; that frame breaks
// its own content policy and reports it to Datadog, which ad blockers refuse,
// so a guest's browser showed a blocked tracker on the first load of a page
// that needed nothing from Privy. The swap remounts the app once, at the press.
type SignIn = 'none' | 'restore' | 'open'

function AuthProviderTree({ children }: { children: React.ReactNode }) {
  const [signIn, setSignIn] = useState<SignIn>(() =>
    signInMayExist({
      stored: (key) => localStorage.getItem(key),
      cookies: document.cookie,
      search: window.location.search,
    })
      ? 'restore'
      : 'none',
  )
  const openSignIn = useCallback(() => setSignIn('open'), [])
  const restoreSession = useCallback(() => setSignIn('restore'), [])

  if (usePrivyAuth && privyAppId) {
    if (signIn === 'none') {
      return (
        <GuestAuthProvider onSignIn={openSignIn} onSession={restoreSession}>
          {children}
        </GuestAuthProvider>
      )
    }
    return (
      <PrivyProvider appId={privyAppId} config={privyConfig}>
        {/* MigrationProvider auto-detects a returning Alchemy user on first
            Privy login and transfers their wallet keys, preserving the address
            (and their funded HL account). Wraps inside PrivyProvider.
            DIAGNOSTIC: skipOrgVerification=true is temporary. Live testing
            showed every login minting a brand-new wallet instead of migrating
            the real one -- consistent with Privy having no org-verified
            AlchemyData for our users (the org-id check this flag bypasses).
            If migration starts working with this on, the real fix is
            establishing that org linkage properly, not leaving this set. */}
        <MigrationProvider alchemyConfig={migrationAlchemyConfig} privyAppId={privyAppId} skipOrgVerification>
          <PrivyAuthProvider openSignIn={signIn === 'open'}>{children}</PrivyAuthProvider>
        </MigrationProvider>
      </PrivyProvider>
    )
  }
  return (
    <AlchemyAccountProvider config={alchemyConfig} queryClient={queryClient}>
      <AuthProvider>{children}</AuthProvider>
    </AlchemyAccountProvider>
  )
}

const mocksReady = MOCK_MODE ? import('./mocks').then((m) => m.setupMocks()) : Promise.resolve()

// The page renders once the mock data, if any, is in place, whether or not it
// could be set up.
void Promise.allSettled([mocksReady]).then(() => {
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        {/* TODO(redesign): the mock signs everyone in; the real tree is AuthProviderTree. */}
        {MOCK_MODE ? (
          <MockAuthProvider>
            <App />
          </MockAuthProvider>
        ) : (
          <AuthProviderTree>
            <App />
          </AuthProviderTree>
        )}
      </QueryClientProvider>
    </StrictMode>,
  )
})
