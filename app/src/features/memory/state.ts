import { openUrl } from "nsh";
import { AccountDecoder, type MemoryConfig, MemoryDecoder, type MemoryDoc, type MemoryProvider, type MemoryScope } from "pairidaeza/native";
import { apiUrl, RequestError } from "../../lib/auth";
import { answer } from "../../lib/requests";

/** The memory provider of the account, or of space `space` when given (rakazo `memory.*Provider` with scope "account" or "space"). */
const provider = (space?: string) => (space ? `/api/v1/spaces/${encodeURIComponent(space)}/memory/provider` : "/api/v1/me/memory/provider");
const spaceMemory = (space: string) => `/api/v1/spaces/${encodeURIComponent(space)}/memory`;
const document = (space: string, id: string) => `${spaceMemory(space)}/${encodeURIComponent(id)}`;

/** The providers a connection can be made to, with the settings form each one asks for. */
export async function readProviders(abort?: AbortSignal): Promise<MemoryProvider[]> {
  return MemoryDecoder.providers(await answer("/api/v1/memory/providers", "GET", undefined, abort));
}

/** The connection, `null` when nothing is connected. */
export async function readConfig(space?: string, abort?: AbortSignal): Promise<MemoryConfig | null> {
  return MemoryDecoder.connection(await answer(provider(space), "GET", undefined, abort)).config ?? null;
}

/** Connects a provider, replacing the connection there was. */
export async function connect(
  space: string | undefined,
  id: string,
  draft: { settings: Record<string, string>; credentials: Record<string, string> },
  defaultMemoryScope: MemoryScope,
): Promise<MemoryConfig> {
  return MemoryDecoder.config(await answer(provider(space), "PUT", { provider: id, ...draft, defaultMemoryScope }));
}

/** Changes the connected provider's settings; secrets left empty keep the stored ones. */
export async function update(
  space: string | undefined,
  draft: { settings: Record<string, string>; credentials: Record<string, string> },
): Promise<MemoryConfig> {
  return MemoryDecoder.config(await answer(provider(space), "PATCH", draft));
}

/** Sets whether new bots keep their own memory or share it. */
export async function setScope(space: string | undefined, defaultMemoryScope: MemoryScope): Promise<MemoryConfig> {
  return MemoryDecoder.config(await answer(`${provider(space)}/scope`, "PUT", { defaultMemoryScope }));
}

/** Disconnects the provider. */
export async function disconnect(space?: string): Promise<void> {
  await answer(provider(space), "DELETE");
}

/** A space's shared memory documents (rakazo `memory.list` with scope "user"). */
export async function readDocs(space: string, abort?: AbortSignal): Promise<MemoryDoc[]> {
  return MemoryDecoder.docs(await answer(spaceMemory(space), "GET", undefined, abort));
}

/** Saves a document's text from the revision it was edited from; another save since then refuses it as a conflict. */
export async function saveDoc(space: string, id: string, content: string, expectedRevision: number | undefined): Promise<MemoryDoc> {
  return MemoryDecoder.doc(
    await answer(document(space, id), "PUT", { content, ...(expectedRevision !== undefined ? { expectedRevision } : {}) }),
  );
}

/** Removes a document. */
export async function removeDoc(space: string, id: string): Promise<void> {
  await answer(document(space, id), "DELETE");
}

/** Downloads the document as it is saved now: the browser fetches it with a one-time token in place of the sign-in. */
export async function downloadDoc(space: string, id: string): Promise<void> {
  const { token } = AccountDecoder.exportToken(await answer(`${document(space, id)}/download-token`, "POST"));
  await openUrl(apiUrl(`/api/v1/memory/download?token=${encodeURIComponent(token)}`));
}

/** The save was refused because the document changed since it was read. */
export const isConflict = <T>(error: T) => error instanceof RequestError && error.status === 409;
