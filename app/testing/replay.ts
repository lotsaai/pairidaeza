// The browser UI tests answer the app's API requests from a recording the acceptance run made against the real API
// (crates/api-acceptance, `.mise/lib/test-api.sh` record_api): a test imports its scenario's `<name>.recording.json`, and a
// missing recording fails the test file's bundle.
import type { StubRequest, StubResponse } from "nsh/test";

/** What the acceptance run wrote for one scenario (app/testing/recordings.d.ts). */
export type Recording = ApiRecording;
type Exchange = ApiExchange;
type Json = ApiJson;

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/u;
const EVENTS = /^\/api\/v1\/chats\/([^/?]+)\/events\?after=(-?\d+)$/u;
const SPACE_CHANGES = /^\/api\/v1\/spaces\/[^/?]+\/activity\/events$/u;

/** The app's answers for one test: writes match the recording's in order, reads answer with the state as of the last write, and a
 * chat's events come once the writes before them were sent. */
export class Replay {
  readonly #exchanges: Exchange[];
  /** The indices of the recording's writes, in order. */
  readonly #writes: number[];
  /** How many of them the app sent. */
  #sent = 0;
  /** Ids the app made in place of the recording's, by the recording's. */
  readonly #ids = new Map<string, string>();

  constructor(recording: Recording) {
    this.#exchanges = recording.exchanges;
    this.#writes = recording.exchanges.flatMap((e, i) => (e.method === "GET" ? [] : [i]));
  }

  /** The `network` routes of `open`. */
  get routes(): Record<string, (request: StubRequest) => StubResponse> {
    const answer = (request: StubRequest) => this.#answer(request);
    return { "GET *": answer, "POST *": answer, "PUT *": answer, "PATCH *": answer, "DELETE *": answer };
  }

  /** Throws when the app did not send every write the recording holds: the journey stopped short of the one recorded. */
  finished() {
    if (this.#sent < this.#writes.length) {
      const next = this.#exchanges[this.#writes[this.#sent] ?? -1];
      throw new Error(`the app sent ${this.#sent} of the recording's ${this.#writes.length} writes; next: ${next?.method} ${next?.path}`);
    }
  }

  #answer(request: StubRequest): StubResponse {
    const path = request.url.replace(/^[a-z]+:\/\/[^/]+/u, "");
    if (request.method !== "GET") return this.#write(request.method, path, request.body ? (JSON.parse(request.body) as Json) : null);
    const events = EVENTS.exec(path);
    if (events) return this.#events(events[1] ?? "", Number(events[2]));
    if (SPACE_CHANGES.test(path)) return this.#spaceChanges(path);
    const before = this.#writes[this.#sent] ?? this.#exchanges.length;
    const reads = this.#exchanges
      .slice(0, before)
      .filter((e) => e.method === "GET")
      .reverse();
    // A read the recording made of this very path answers it; only then may an id the app made stand for one the recording holds, so
    // a seeded id (another space) never takes the answer recorded for a different one.
    const read = reads.find((e) => e.path === path) ?? reads.find((e) => this.#paths(e.path, path));
    if (read) return this.#response(read);
    throw new Error(`the recording has no answer to GET ${path} after ${this.#sent} writes`);
  }

  /** A chat's events after `after`, from every stream of the chat the recording followed: those that came before the writes the app
   * has sent. While more are still to come the response ends, and the app follows again from its last cursor, as it does when a
   * connection drops. */
  #events(chat: string, after: number): StubResponse {
    const recorded = [...this.#ids].find(([, to]) => to === chat)?.[0] ?? chat;
    const frames = new Map<number, { body: string; after: number }>();
    for (const e of this.#exchanges) {
      if (e.method !== "GET" || EVENTS.exec(e.path)?.[1] !== recorded) continue;
      for (const part of e.parts ?? [])
        for (const frame of part.body.split("\n\n")) {
          const cursor = /^id: (-?\d+)$/mu.exec(frame)?.[1];
          if (cursor !== undefined && !frames.has(Number(cursor))) frames.set(Number(cursor), { body: `${frame}\n\n`, after: part.after });
        }
    }
    const later = [...frames].filter(([cursor]) => cursor > after).sort(([a], [b]) => a - b);
    const waiting = later.findIndex(([, frame]) => frame.after > this.#sent);
    const due = waiting === -1 ? later : later.slice(0, waiting);
    return {
      status: 200,
      headers: { "content-type": "text/event-stream" },
      body: "",
      parts: due.map(([, frame]) => ({ body: this.#mapped(frame.body) })),
      open: waiting === -1,
    };
  }

  /** A space's change stream: the changes the app's last write made, from every stream of the space the recording followed (the
   * reads answer as of the last write, so earlier changes have nothing new to say). While changes of writes still to come are
   * recorded the response ends, and the app follows again, as it does when a connection drops. */
  #spaceChanges(path: string): StubResponse {
    const parts = this.#exchanges.filter((e) => e.method === "GET" && this.#paths(e.path, path)).flatMap((e) => e.parts ?? []);
    return {
      status: 200,
      headers: { "content-type": "text/event-stream" },
      body: "",
      parts: parts.filter((part) => part.after === this.#sent).map((part) => ({ body: part.body })),
      open: !parts.some((part) => part.after > this.#sent),
    };
  }

  #write(method: string, path: string, body: Json): StubResponse {
    const index = this.#writes[this.#sent];
    const recorded = index === undefined ? undefined : this.#exchanges[index];
    const bound = new Map<string, string>();
    if (
      !recorded ||
      recorded.method !== method ||
      !this.#paths(recorded.path, path, bound) ||
      !this.#same(recorded.request ?? null, body, bound)
    ) {
      const expected = recorded ? `${recorded.method} ${recorded.path} ${JSON.stringify(recorded.request ?? null)}` : "nothing more";
      throw new Error(`the app sent ${method} ${path} ${JSON.stringify(body)}; the recording expects ${expected}`);
    }
    for (const [from, to] of bound) this.#ids.set(from, to);
    this.#sent += 1;
    return this.#response(recorded);
  }

  #response(e: Exchange): StubResponse {
    return { status: e.status, headers: { "content-type": e.contentType }, body: this.#mapped(e.body) };
  }

  /** `text` with the recording's ids replaced by the app's. */
  #mapped(text: string): string {
    let mapped = text;
    for (const [from, to] of this.#ids) mapped = mapped.replaceAll(from, to);
    return mapped;
  }

  /** Whether the app's path is the recorded one, with ids the app made in place of the recording's. */
  #paths(recorded: string, actual: string, bound = new Map<string, string>()): boolean {
    const a = recorded.split(/([/?&=])/u);
    const b = actual.split(/([/?&=])/u);
    return a.length === b.length && a.every((part, i) => this.#text(part, b[i] ?? "", bound));
  }

  #same(recorded: Json, actual: Json, bound: Map<string, string>): boolean {
    if (typeof recorded === "string" && typeof actual === "string") return this.#text(recorded, actual, bound);
    if (Array.isArray(recorded))
      return (
        Array.isArray(actual) && recorded.length === actual.length && recorded.every((v, i) => this.#same(v, actual[i] ?? null, bound))
      );
    if (recorded && typeof recorded === "object") {
      if (!actual || typeof actual !== "object" || Array.isArray(actual)) return false;
      const keys = new Set([...Object.keys(recorded), ...Object.keys(actual)]);
      return [...keys].every((k) => this.#same(recorded[k] ?? null, actual[k] ?? null, bound));
    }
    return recorded === actual;
  }

  /** Equal, or an id the app made in place of the recording's, bound the first time it appears. */
  #text(recorded: string, actual: string, bound: Map<string, string>): boolean {
    if (recorded === actual) return true;
    if (!UUID.test(recorded) || !UUID.test(actual)) return false;
    const known = this.#ids.get(recorded) ?? bound.get(recorded);
    if (known !== undefined) return known === actual;
    bound.set(recorded, actual);
    return true;
  }
}
