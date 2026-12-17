import type { MockRoute } from '../fetch';
import { authRoutes } from './auth';
import { kabbalahRoutes } from './kabbalah';
import { briefingsRoutes } from './briefings';
import { paymentsRoutes } from './payments';
import { marketsRoutes } from './markets';
import { researchRoutes } from './research';
import { astrologyRoutes } from './astrology';
import { socialRoutes } from './social';
import { wellbeingRoutes } from './wellbeing';
import { botRoutes } from './bot';
import { tradingRoutes } from './trading';

/**
 * One table per screen group, so each group's mocks live together. The first
 * route that matches answers; add a route to your own group's file.
 */
export const mockRoutes: MockRoute[] = [
  ...authRoutes,
  ...kabbalahRoutes,
  ...briefingsRoutes,
  ...paymentsRoutes,
  ...marketsRoutes,
  ...researchRoutes,
  ...astrologyRoutes,
  ...socialRoutes,
  ...wellbeingRoutes,
  ...botRoutes,
  ...tradingRoutes,
];
