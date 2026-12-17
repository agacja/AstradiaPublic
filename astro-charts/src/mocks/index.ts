import { installMockFetch } from './fetch';
import { mockRoutes } from './handlers';

/** Called once from main.tsx in mock mode, before the first render. */
export function setupMocks() {
  try {
    // Some reads check for a stored session token before calling the API.
    localStorage.setItem('auth_token', 'mock-token');
  } catch { /* storage may be disabled */ }
  installMockFetch(mockRoutes);
}
