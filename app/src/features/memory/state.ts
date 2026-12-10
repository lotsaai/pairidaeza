import { signal } from "nsh";
import { type Bootstrap, MemoryDecoder, type MemoryScope, type MemoryState } from "pairidaeza/native";
import { mockDocument } from "../../lib/fixtures";

const document = mockDocument<MemoryState>("memory", (text) => MemoryDecoder.decode(text));
const state = signal<MemoryState>({ providers: [], config: null, docs: [] });

export function loadMemory(bootstrap: Bootstrap): void {
  if (document.load(bootstrap.user.id, bootstrap.documents.memory)) state.set(bootstrap.documents.memory.state);
}

export const providers = () => state().providers;
export const config = () => state().config;
export const docs = () => state().docs;

function connectionLabel(provider: string, settings: Record<string, string>): string {
  const selfHosted = `Self-hosted (${settings.baseUrl})`;
  switch (provider) {
    case "supermemory":
      return settings.mode === "cloud" ? "Supermemory Cloud" : selfHosted;
    case "serenity":
      return `${settings.brainLabel?.trim() || (settings.endpoint ?? "Serenity")}, ${settings.allowWrites === "true" ? "read/write" : "recall only"}`;
    case "honcho":
      return settings.mode === "local"
        ? [selfHosted, settings.workspaceId].filter(Boolean).join(", ")
        : settings.workspaceId
          ? `Honcho Cloud (${settings.workspaceId})`
          : "Honcho Cloud";
    case "hindsight":
      return settings.mode === "local" ? selfHosted : "Hindsight Cloud";
    default:
      return "Mnemoverse";
  }
}

export async function connect(provider: string, settings: Record<string, string>, scope: MemoryScope): Promise<void> {
  const next = { provider, settings, defaultMemoryScope: scope, connectionLabel: connectionLabel(provider, settings) };
  await document.patch(() => ({ config: next }));
  state.update((current) => ({ ...current, config: next }));
}

export async function update(settings: Record<string, string>): Promise<void> {
  const current = config();
  if (!current) return;
  let next = current;
  await document.patch(() => {
    const latest = config() ?? current;
    next = { ...latest, settings, connectionLabel: connectionLabel(latest.provider, settings) };
    return { config: next };
  });
  state.update((value) => ({ ...value, config: next }));
}

export async function setScope(scope: MemoryScope): Promise<void> {
  const current = config();
  if (!current) return;
  let next = current;
  await document.patch(() => {
    next = { ...(config() ?? current), defaultMemoryScope: scope };
    return { config: next };
  });
  state.update((value) => ({ ...value, config: next }));
}

export async function disconnect(): Promise<void> {
  await document.patch(() => ({ config: null }));
  state.update((value) => ({ ...value, config: null }));
}

export async function saveDoc(id: string, content: string): Promise<void> {
  let next = docs();
  await document.patch(() => {
    next = docs().map((doc) => (doc.id === id ? { ...doc, content, revision: doc.revision + 1 } : doc));
    return { docs: next };
  });
  state.update((value) => ({ ...value, docs: next }));
}

export async function removeDoc(id: string): Promise<void> {
  let next = docs();
  await document.patch(() => {
    next = docs().filter((doc) => doc.id !== id);
    return { docs: next };
  });
  state.update((value) => ({ ...value, docs: next }));
}
