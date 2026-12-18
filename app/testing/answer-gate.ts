import { host, Storage } from "nsh";
import { setTransport } from "../src/lib/auth";
import { authenticatedRequest } from "../src/lib/auth";

const holds: ({ method: string; suffix?: string } | null)[] = [];
const held: { method: string; release: () => void }[] = [];
const early: (string | null)[] = [];
const waiting: (() => void)[] = [];

async function quiet(): Promise<void> {
  while (holds.length > 0 || held.length > 0) await new Promise<void>((resume) => waiting.push(resume));
}

host.on<{ method: string; suffix?: string } | null>("hold", (wanted) => holds.push(wanted));
host.on<{ method: string | null; newest: boolean }>("release", ({ method, newest }) => {
  const matches = held.flatMap((h, at) => (method === null || h.method === method ? [at] : []));
  const at = (newest ? matches.at(-1) : matches[0]) ?? -1;
  if (at === -1) early.push(method);
  else held.splice(at, 1)[0].release();
  for (const resume of waiting.splice(0)) resume();
});

const SPACE_RUNS = /^\/api\/v1\/spaces\/[^/?]+\/(?:runs\?|activity\/events$)/u;

setTransport(async (path, method = "GET", body, signal) => {
  const holdAt = SPACE_RUNS.test(path)
    ? -1
    : holds.findIndex((wanted) => wanted === null || (wanted.method === method && (!wanted.suffix || path.endsWith(wanted.suffix))));
  const holding = holdAt !== -1;
  const named = holding && holds[holdAt]?.suffix;
  if (holding) holds.splice(holdAt, 1);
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
  if (named) await Storage.setItem("test.held-response", path);
  const at = early.findIndex((wanted) => wanted === null || wanted === method);
  if (at === -1) await new Promise<void>((release) => held.push({ method, release }));
  else early.splice(at, 1);
  return response;
});
