import { WorkspaceDecoder, type WorkspaceState } from "pairidaeza/native";
import { RequestError, send } from "./auth";
export interface MockDocumentState<S> {
  revision: number;
  state: S;
}

export interface MockDocument<S> {
  load(userId: string, document: MockDocumentState<S>): boolean;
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

export const workspace = mockDocument<WorkspaceState>("workspace", (text) => WorkspaceDecoder.decode(text));
