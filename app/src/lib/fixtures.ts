// Placeholder: the fixture document the mock API serves until each feature has its own endpoints. A feature store that reads or
// writes it holds its own fields' signals and writes them here; giving the feature its backend removes that import.
import { WorkspaceDecoder, type WorkspaceState } from "pairidaeza/native";
import { RequestError, send } from "./auth";
/** A mock document as the server holds it. */
export interface MockDocumentState<S> {
  revision: number;
  state: S;
}

/** How a store writes one mock document. PATCHes are serialized because the API revisions the whole document, so overlapping
 * writes from one device conflict. Delete this queue with the mock documents in T9. The store's signals hold the visible state. */
export interface MockDocument<S> {
  /** Takes the revision of the document a workspace load read for `userId`, and says whether the store should take its state: not
   * while one of the store's writes is on its way, nor when one was answered with a newer revision than the load read. */
  load(userId: string, document: MockDocumentState<S>): boolean;
  /** Sends `changes` once the PATCH before it answered. A function is called then, so the fields it reads from the store's signals are
   * their values at send time and a later local change is never overwritten by an earlier write's snapshot. A 409 (another device
   * wrote first) takes the server's revision and rejects with `conflict`: the next write goes through. */
  patch(changes: Partial<S> | (() => Partial<S>)): Promise<void>;
}

export function mockDocument<S>(name: string, decode: (text: string) => MockDocumentState<S>): MockDocument<S> {
  let revision = 0;
  let owner: string | null = null;
  let inFlight = 0;
  let tail: Promise<void> = Promise.resolve();
  const path = `/api/v1/data/documents/${encodeURIComponent(name)}`;
  const write = async (changes: Partial<S>) => {
    let response: Response;
    try {
      response = await send(path, "PATCH", { revision, changes });
    } catch {
      throw new RequestError("network");
    }
    if (response.status === 401) throw new RequestError("unauthorized", 401);
    if (!response.ok && response.status !== 409) throw new RequestError("http", response.status);
    const answer = decode(await response.text());
    revision = Math.max(revision, answer.revision);
    if (response.status === 409) throw new RequestError("conflict", 409);
  };
  return {
    load(userId, document) {
      if (owner === userId && (inFlight > 0 || document.revision < revision)) return false;
      owner = userId;
      revision = document.revision;
      return true;
    },
    patch(changes) {
      inFlight += 1;
      const run = tail.then(() => write(typeof changes === "function" ? changes() : changes)).finally(() => (inFlight -= 1));
      tail = run.then(
        () => {},
        () => {},
      );
      return run;
    },
  };
}

/** The `workspace` document: each store sends only its own fields. */
export const workspace = mockDocument<WorkspaceState>("workspace", (text) => WorkspaceDecoder.decode(text));
