/**
 * Answers every same-origin `/api/*` request from the route table in
 * ./handlers, with a short, slightly random delay so skeleton states show.
 * Anything else (Hyperliquid, Binance, map tiles, fonts) goes to the network.
 */
export interface MockRequest {
  url: URL;
  method: string;
  /** Path after `/api`, e.g. `/social/status`. */
  path: string;
  body: unknown;
}

export interface MockRoute {
  method?: string;
  path: string | RegExp;
  handler: (req: MockRequest) => unknown;
  /** Fixed delay in ms; defaults to 350-750ms. */
  delay?: number;
  status?: number;
}

const json = (data: unknown, status = 200) =>
  new Response(JSON.stringify(data ?? {}), { status, headers: { 'Content-Type': 'application/json' } });

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

export function installMockFetch(routes: MockRoute[]) {
  const realFetch = window.fetch.bind(window);

  window.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    const raw = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
    const url = new URL(raw, window.location.origin);
    if (url.origin !== window.location.origin || !url.pathname.startsWith('/api/')) return realFetch(input, init);

    const method = (init?.method || (input instanceof Request ? input.method : 'GET')).toUpperCase();
    const path = url.pathname.slice(4);
    const route = routes.find(
      (r) => (!r.method || r.method === method) && (typeof r.path === 'string' ? r.path === path : r.path.test(path)),
    );

    await sleep(route?.delay ?? 350 + Math.random() * 400);
    if (!route) {
      console.warn(`[mock] no handler for ${method} ${url.pathname}${url.search}`);
      return json({ success: false, error: 'Not available in the redesign build' }, 501);
    }

    let body: unknown;
    try {
      body = init?.body ? JSON.parse(String(init.body)) : undefined;
    } catch {
      body = init?.body;
    }
    const answer = await route.handler({ url, method, path, body });
    // A handler may answer with a full Response (an audio file, an error page).
    if (answer instanceof Response) return answer;
    return json(answer, route.status ?? 200);
  };
}
