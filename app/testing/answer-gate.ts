// Test entries only. Holds the app's next answers until the test releases them (test-app.ts `hold`, `release`). The request reaches
// the server and finishes at once; only its answer waits, in the app, so no request stays open and a step still returns. While an
// answer is held, the chats' event streams hold what they hear too: the app hears what a request did after the request's own answer.
import { host } from "nsh";
import { setTransport } from "../src/lib/auth";
import { authenticatedRequest } from "../src/lib/auth";

let holds = 0;
const held: { method: string; release: () => void }[] = [];
/** Releases that came before their answer did. */
const early: (string | null)[] = [];
/** Event stream chunks waiting for every held answer to be released. */
const waiting: (() => void)[] = [];

async function quiet(): Promise<void> {
  while (holds > 0 || held.length > 0) await new Promise<void>((resume) => waiting.push(resume));
}

host.on("hold", () => void (holds += 1));
host.on<string | null>("release", (wanted) => {
  const at = held.findIndex((h) => wanted === null || h.method === wanted);
  if (at === -1) early.push(wanted);
  else held.splice(at, 1)[0].release();
  for (const resume of waiting.splice(0)) resume();
});

/** The chat list reads the space's runs and follows their changes on its own (`useSpaceRuns`): such a request answers no step of a
 * test, so a hold never takes it. */
const SPACE_RUNS = /^\/api\/v1\/spaces\/[^/?]+\/(?:runs\?|activity\/events$)/u;

setTransport(async (path, method = "GET", body, signal) => {
  // Decided when the request goes out: an answer still on its way from an earlier request is never the one held.
  const holding = holds > 0 && !SPACE_RUNS.test(path);
  if (holding) holds -= 1;
  const response = await authenticatedRequest(path, method, body, signal);
  if (!holding) {
    if (response.body === null || !response.headers.get("content-type")?.startsWith("text/event-stream")) return response;
    const body = response.body.pipeThrough(
      new TransformStream<Uint8Array, Uint8Array>({
        async transform(chunk, controller) {
          await quiet();
          controller.enqueue(chunk);
        },
      }),
    );
    return new Response(body, { status: response.status, headers: response.headers });
  }
  const at = early.findIndex((wanted) => wanted === null || wanted === method);
  if (at === -1) await new Promise<void>((release) => held.push({ method, release }));
  else early.splice(at, 1);
  return response;
});
