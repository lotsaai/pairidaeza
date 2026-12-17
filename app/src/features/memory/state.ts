import { openUrl } from "nsh";
import { AccountDecoder, type MemoryConfig, MemoryDecoder, type MemoryDoc, type MemoryProvider, type MemoryScope } from "pairidaeza/native";
import { apiUrl, RequestError } from "../../lib/auth";
import { answer } from "../../lib/requests";

const provider = (space?: string) => (space ? `/api/v1/spaces/${encodeURIComponent(space)}/memory/provider` : "/api/v1/me/memory/provider");
const spaceMemory = (space: string) => `/api/v1/spaces/${encodeURIComponent(space)}/memory`;
const document = (space: string, id: string) => `${spaceMemory(space)}/${encodeURIComponent(id)}`;

export async function readProviders(abort?: AbortSignal): Promise<MemoryProvider[]> {
  return MemoryDecoder.providers(await answer("/api/v1/memory/providers", "GET", undefined, abort));
}

export async function readConfig(space?: string, abort?: AbortSignal): Promise<MemoryConfig | null> {
  return MemoryDecoder.connection(await answer(provider(space), "GET", undefined, abort)).config ?? null;
}

export async function connect(
  space: string | undefined,
  id: string,
  draft: { settings: Record<string, string>; credentials: Record<string, string> },
  defaultMemoryScope: MemoryScope,
): Promise<MemoryConfig> {
  return MemoryDecoder.config(await answer(provider(space), "PUT", { provider: id, ...draft, defaultMemoryScope }));
}

export async function update(
  space: string | undefined,
  draft: { settings: Record<string, string>; credentials: Record<string, string> },
): Promise<MemoryConfig> {
  return MemoryDecoder.config(await answer(provider(space), "PATCH", draft));
}

export async function setScope(space: string | undefined, defaultMemoryScope: MemoryScope): Promise<MemoryConfig> {
  return MemoryDecoder.config(await answer(`${provider(space)}/scope`, "PUT", { defaultMemoryScope }));
}

export async function disconnect(space?: string): Promise<void> {
  await answer(provider(space), "DELETE");
}

export async function readDocs(space: string, abort?: AbortSignal): Promise<MemoryDoc[]> {
  return MemoryDecoder.docs(await answer(spaceMemory(space), "GET", undefined, abort));
}

export async function saveDoc(space: string, id: string, content: string, expectedRevision: number | undefined): Promise<MemoryDoc> {
  return MemoryDecoder.doc(
    await answer(document(space, id), "PUT", { content, ...(expectedRevision !== undefined ? { expectedRevision } : {}) }),
  );
}

export async function removeDoc(space: string, id: string): Promise<void> {
  await answer(document(space, id), "DELETE");
}

export async function downloadDoc(space: string, id: string): Promise<void> {
  const { token } = AccountDecoder.exportToken(await answer(`${document(space, id)}/download-token`, "POST"));
  await openUrl(apiUrl(`/api/v1/memory/download?token=${encodeURIComponent(token)}`));
}

export const isConflict = <T>(error: T) => error instanceof RequestError && error.status === 409;
