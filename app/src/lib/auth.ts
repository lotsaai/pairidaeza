import { batch, computed, openUrl, platform, signal } from "nsh";
import { type Bootstrap, Decode, NativeAuth, type Tokens, type User } from "pairidaeza/native";

export type { User };

const browserOrigin = globalThis.origin !== undefined && globalThis.origin !== "null" ? globalThis.origin : undefined;
const baseUrl =
  platform.os === "web"
    ? browserOrigin || process.env.PAIRIDAEZA_WEB_URL || ""
    : process.env.PAIRIDAEZA_API_URL || "http://127.0.0.1:17810";
let tokens: Tokens | null = null;
let transaction: string | null = null;
let attempt = 0;
let refreshInFlight: Promise<boolean> | null = null;
let storageWrites: Promise<void> = Promise.resolve();

const signedIn = signal<Bootstrap | null>(null);
// Changes of membership since the sign-in.
const changes = signal(0);
/**
 * What the stores show: the sign-in's workspace, then, after each change of membership, their own reads of it.
 * A store loads `bootstrap` while `changes` is 0 and reads its part from the API after.
 */
export const workspaceState = computed(() => {
  const bootstrap = signedIn();
  return bootstrap && { bootstrap, changes: changes() };
});
export const sessionUser = () => signedIn()?.user ?? null;
export const signInState = signal<"idle" | "starting" | "waiting" | "finishing">("idle");
export const signInError = signal("");

async function saveTokens(next: Tokens, current: number): Promise<void> {
  const write = storageWrites.then(async () => {
    if (current !== attempt) return;
    await NativeAuth.store(next);
    if (current !== attempt) await NativeAuth.forget();
    else tokens = next;
  });
  storageWrites = write.catch(() => {});
  await write;
}

async function refreshTokens(): Promise<boolean> {
  if (refreshInFlight) return refreshInFlight;
  const refreshToken = tokens?.refreshToken;
  if (!refreshToken) return false;
  const current = attempt;
  refreshInFlight = (async () => {
    const next = await NativeAuth.refresh(refreshToken);
    await saveTokens(next, current);
    return current === attempt;
  })();
  try {
    return await refreshInFlight;
  } finally {
    refreshInFlight = null;
  }
}

export async function loadSessionToken(): Promise<boolean> {
  if (platform.os === "web") return true;
  tokens = (await NativeAuth.stored()) ?? null;
  if (tokens?.expiresAt !== null && tokens?.expiresAt !== undefined && tokens.expiresAt * 1000 <= Date.now() + 30000) {
    return refreshTokens();
  }
  return tokens !== null;
}

export const apiUrl = (path: string) => `${baseUrl}${path}`;

export async function authenticatedRequest<Body>(path: string, method = "GET", body?: Body, signal?: AbortSignal): Promise<Response> {
  const raw = body instanceof Blob ? body : undefined;
  const send = () => {
    const headers: Record<string, string> = {};
    if (tokens) headers.Authorization = `Bearer ${tokens.accessToken}`;
    if (raw) headers["Content-Type"] = raw.type || "application/octet-stream";
    else if (body !== undefined) headers["Content-Type"] = "application/json";
    if (platform.os === "web" && method !== "GET" && method !== "HEAD" && method !== "OPTIONS") headers["X-Pairidaeza-Request"] = "1";
    return fetch(apiUrl(path), {
      method,
      headers,
      credentials: "same-origin",
      body: raw ?? (body === undefined ? undefined : JSON.stringify(body)),
      signal,
    });
  };
  const response = await send();
  if (platform.os !== "web" && response.status === 401 && (await refreshTokens())) return send();
  return response;
}
let request = authenticatedRequest;
export function setTransport(next: typeof authenticatedRequest): void {
  request = next;
}

const writes = signal(0);

export const saving = () => writes() > 0;

export const send: typeof authenticatedRequest = async (path, method = "GET", body, abort) => {
  if (method === "GET") return request(path, method, body, abort);
  writes.update((n) => n + 1);
  try {
    return await request(path, method, body, abort);
  } finally {
    writes.update((n) => n - 1);
  }
};

/** The signed-in person's workspace, or `null` when the API no longer accepts the sign-in. */
export async function readBootstrap(abort?: AbortSignal): Promise<Bootstrap | null> {
  const response = await send("/api/v1/data/bootstrap", "GET", undefined, abort);
  if (response.status === 401) return null;
  if (!response.ok) throw new RequestError("http", response.status);
  return Decode.bootstrap(await response.text());
}

export function openSession(bootstrap: Bootstrap | null): void {
  batch(() => {
    changes.set(0);
    signedIn.set(bootstrap);
  });
}

/** After a change of membership (joined, left or deleted, a bot deleted, data imported): each store reads its part again. */
export const workspaceChanged = () => changes.update((count) => count + 1);

export type RequestErrorCode = "network" | "http" | "conflict" | "unauthorized";

export class RequestError extends Error {
  readonly name = "RequestError";
  constructor(
    readonly code: RequestErrorCode,
    readonly status?: number,
    readonly reason?: string,
  ) {
    super(status === undefined ? code : `${code} (HTTP ${status})`);
  }
}

export async function refusedWith(response: Response): Promise<RequestError> {
  if (response.status === 401) return new RequestError("unauthorized", 401);
  const plain = response.status < 500 && response.headers.get("content-type")?.startsWith("text/plain") === true;
  const reason = plain ? (await response.text()).trim() : "";
  return new RequestError("http", response.status, reason || undefined);
}

export function cancelSignIn(): void {
  attempt++;
  transaction = null;
  signInState.set("idle");
  signInError.set("");
}

export async function signInSession(): Promise<void> {
  if (signInState() !== "idle") return;
  const current = ++attempt;
  signInError.set("");
  signInState.set("starting");
  try {
    if (platform.os === "web") {
      if (!globalThis.top) throw new Error("No browser window");
      globalThis.top.location.assign("/auth/begin");
      return;
    }
    const started = await NativeAuth.begin();
    if (current !== attempt) return;
    transaction = started.transaction;
    signInState.set("waiting");
    if (!(await openUrl(started.url)).opened) throw new Error("Could not open the browser");
  } catch {
    if (current !== attempt) return;
    transaction = null;
    signInState.set("idle");
    signInError.set("Authentication failed. Try again.");
  }
}

export async function finishSignIn(url: string, onSignedIn: () => Promise<void>): Promise<void> {
  if (!transaction || signInState() !== "waiting") return;
  let link: URL;
  try {
    link = new URL(url);
  } catch {
    return;
  }
  if (link.protocol !== "ai.lotsa.pairidaeza:" || link.host !== "" || link.pathname !== "/auth" || link.hash) return;
  const current = attempt;
  const pending = transaction;
  transaction = null;
  signInState.set("finishing");
  try {
    const next = await NativeAuth.finish(pending, url);
    await saveTokens(next, current);
    if (current !== attempt) return;
    signInState.set("idle");
    await onSignedIn();
  } catch {
    if (current !== attempt) return;
    signInState.set("idle");
    signInError.set("Authentication failed. Try again.");
  }
}

export async function signOutSession(): Promise<void> {
  if (platform.os === "web") {
    const response = await authenticatedRequest("/auth/logout", "POST");
    if (!response.ok) throw new Error("Authentication failed. Try again.");
  } else {
    cancelSignIn();
    await storageWrites;
    await NativeAuth.forget();
  }
  tokens = null;
  cancelSignIn();
  signedIn.set(null);
}
