import { host } from "nsh";
import { setTransport } from "../src/lib/auth";
import { authenticatedRequest } from "../src/lib/auth";

let holds = 0;
const held: { method: string; release: () => void }[] = [];
const early: (string | null)[] = [];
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

const SPACE_RUNS = /^\/api\/v1\/spaces\/[^/?]+\/(?:runs\?|activity\/events$)/u;

setTransport(async (path, method = "GET", body, signal) => {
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
