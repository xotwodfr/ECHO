import { reportDown } from './connection.ts';
import { sessionExpired, sessionStore } from './session.ts';
import { isTauri } from './tauri.ts';

const signedIn = () => sessionStore.getState().status === 'signedIn';

// The ECHO server's API. In a browser the page is same-origin with the server
// (TECHNICAL_ARCHITECTURE.md §6.2): `fetch('/api/v1…')` with `credentials: 'same-origin'` and the
// session cookie. Under Tauri the webview is a different origin, so the API base URL comes from a
// per-device setting (`serverUrl`, default `http://127.0.0.1:8080`, stored in localStorage) and
// requests use `credentials: 'include'` so the session cookie travels to the Node.js server and
// back. `ECHO_CORS_ORIGIN` on the server must list the Tauri origin for cookie-authenticated
// unsafe methods to pass the CSRF check (http.ts §5.3).

const DEFAULT_SERVER = 'http://127.0.0.1:8080';

function serverUrl(): string {
  if (typeof localStorage !== 'undefined') {
    try {
      const v = localStorage.getItem('echo.serverUrl');
      if (v) return v.replace(/\/+$/, '');
    } catch {} // private windows / blocked storage: the default stands
  }
  return DEFAULT_SERVER;
}

/** The origin the API calls go to: the page's own origin in a browser, the configured server under Tauri. */
export function apiBase(): string {
  return isTauri() ? serverUrl() : '';
}

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly userMessage: string | null;
  /** The whole error body (e.g. the lyric sources tried with a 404). */
  readonly body: Record<string, unknown>;
  constructor(status: number, body: { error?: string; code?: string; userMessage?: string }) {
    super(body.code ?? body.error ?? `HTTP ${status}`);
    this.status = status;
    this.code = body.code ?? body.error ?? `http_${status}`;
    this.userMessage = body.userMessage ?? null;
    this.body = body as Record<string, unknown>;
  }
}

/** How often a read over the API budget asks again, and the longest Retry-After it waits for. */
const BUDGET_RETRIES = 2;
const BUDGET_WAIT_MAX_S = 5;
const BUDGET_JITTER_MS = 300;

export async function api<T>(
  path: string,
  init: { method?: string; body?: unknown; keepalive?: boolean } = {},
  retries = BUDGET_RETRIES,
): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`${apiBase()}/api/v1${path}`, {
      method: init.method ?? 'GET',
      credentials: isTauri() ? 'include' : 'same-origin',
      headers: init.body === undefined ? undefined : { 'content-type': 'application/json' },
      body: init.body === undefined ? undefined : JSON.stringify(init.body),
      // Outlives the page (a save on `pagehide`); such a body may be at most 64 KB.
      ...(init.keepalive && { keepalive: true }),
    });
  } catch (err) {
    reportDown('server');
    throw err;
  }
  let body: unknown = null;
  try {
    body = await res.json();
  } catch {}
  // Over the per-user API budget (§5.6: bursts of 50, then 10 a second): a read asks again after
  // the server's Retry-After, rather than showing an error for a burst (pages opened in quick
  // succession). The second try waits twice as long, and each a little more at random, so a burst
  // refused at once does not come back at once. Writes are not repeated, and sign-in limits send
  // no Retry-After.
  const wait = Number(res.headers.get('retry-after'));
  if (
    res.status === 429 &&
    (init.method ?? 'GET') === 'GET' &&
    retries > 0 &&
    wait > 0 &&
    wait <= BUDGET_WAIT_MAX_S
  ) {
    const attempt = BUDGET_RETRIES - retries + 1;
    const ms = wait * 1000 * attempt + Math.random() * BUDGET_JITTER_MS;
    await new Promise((r) => setTimeout(r, ms));
    return api<T>(path, init, retries - 1);
  }
  if (!res.ok) {
    const e = new ApiError(res.status, (body ?? {}) as Record<string, string>);
    if (e.code === 'navidrome.unreachable') reportDown('navidrome');
    // A 502–504 without ECHO's own error body came from the proxy in front of it (Caddy while ECHO
    // restarts): unreachable, as when the fetch itself fails.
    else if (res.status >= 502 && res.status <= 504 && e.code === `http_${res.status}`)
      reportDown('server');
    // A signed-in page whose session ended: sign in again in place (REL-05).
    if (res.status === 401 && e.code === 'unauthenticated' && signedIn())
      sessionExpired.setState({ expired: true });
    throw e;
  }
  return body as T;
}
