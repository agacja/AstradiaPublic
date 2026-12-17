/**
 * REDESIGN REFERENCE BUILD — mock mode.
 *
 * `npm run dev:mock` (vite --mode mock, which loads .env.mock) sets VITE_MOCK=1.
 * In that mode the app needs no backend, no bot and no real sign-in:
 *   - main.tsx mounts MockAuthProvider (a signed-in member with Pro unlocked)
 *   - every `/api/*` request is answered by src/mocks/handlers
 *
 * The constant is replaced at build time, so a normal build drops every mock.
 * TODO(redesign): delete src/mocks and the two MOCK_MODE branches in main.tsx
 * when the design is ported to production.
 */
export const MOCK_MODE = import.meta.env.VITE_MOCK === '1';
