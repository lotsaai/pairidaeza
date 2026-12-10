// Test entries only. Holds the app's next answers until the test releases them (test-app.ts `hold`, `release`). The request reaches
// the server and finishes at once; only its answer waits, in the app, so no request stays open and a step still returns.
import { host } from "nsh";
import { setTransport } from "../src/lib/auth";
import { authenticatedRequest } from "../src/lib/auth";

let holds = 0;
const held: { method: string; release: () => void }[] = [];
/** Releases that came before their answer did. */
const early: (string | null)[] = [];

host.on("hold", () => void (holds += 1));
host.on<string | null>("release", (wanted) => {
  const at = held.findIndex((h) => wanted === null || h.method === wanted);
  if (at === -1) early.push(wanted);
  else held.splice(at, 1)[0].release();
});

setTransport(async (path, method = "GET", body, signal) => {
  // Decided when the request goes out: an answer still on its way from an earlier request is never the one held.
  const holding = holds > 0;
  if (holding) holds -= 1;
  const response = await authenticatedRequest(path, method, body, signal);
  if (!holding) return response;
  const at = early.findIndex((wanted) => wanted === null || wanted === method);
  if (at === -1) await new Promise<void>((release) => held.push({ method, release }));
  else early.splice(at, 1);
  return response;
});
