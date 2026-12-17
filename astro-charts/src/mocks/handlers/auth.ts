import type { MockRoute } from '../fetch';
import { MOCK_USER } from '../user';

/** A fictional member, so every chart-driven screen has a chart on first load. */
export const MOCK_BIRTH = {
  birthDate: '1993-11-02',
  birthTime: '08:40',
  birthLocation: 'Kraków, Poland',
  birthLatitude: 50.0647,
  birthLongitude: 19.945,
  birthTimezoneOffset: 1,
  currentLocation: 'Lisbon, Portugal',
  currentLatitude: 38.7223,
  currentLongitude: -9.1393,
};

const signedIn = () => ({ success: true, user: MOCK_USER, token: 'mock-token' });

export const authRoutes: MockRoute[] = [
  { method: 'POST', path: /^\/auth\/(login|register|alchemy|privy)$/, handler: signedIn },
  { method: 'GET', path: '/auth/verify', handler: signedIn },
  { method: 'GET', path: '/auth/birth-data', handler: () => ({ success: true, birthData: MOCK_BIRTH }) },
  { method: 'POST', path: '/auth/birth-data', handler: () => ({ success: true }) },
];
