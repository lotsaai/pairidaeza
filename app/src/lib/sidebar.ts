import { cleanup, type InitializedResource, resource, signal } from "nsh";
import { type Bootstrap, type Chat, ChatDecoder, type Section } from "pairidaeza/native";
import { RequestError, send } from "./auth";

const chatRead = signal<InitializedResource<Chat[]> | null>(null);
const sectionRead = signal<InitializedResource<Section[]> | null>(null);

async function readChats(abort?: AbortSignal): Promise<Chat[]> {
  const response = await send("/api/v1/chats", "GET", undefined, abort);
  if (!response.ok) throw new RequestError("http", response.status);
  return ChatDecoder.chats(await response.text());
}

export function useSidebar(bootstrap: Bootstrap): void {
  chatRead.set(resource(({ signal }) => readChats(signal), { initialValue: bootstrap.documents.workspace.state.chats }));
  sectionRead.set(
    resource(
      async ({ signal }) => {
        const response = await send("/api/v1/sections", "GET", undefined, signal);
        if (!response.ok) throw new RequestError("http", response.status);
        return ChatDecoder.sections(await response.text());
      },
      { initialValue: bootstrap.documents.workspace.state.sections },
    ),
  );
  cleanup(() => {
    chatRead.set(null);
    sectionRead.set(null);
  });
}

export const chats = (): Chat[] => chatRead()?.() ?? [];
export const sections = (): Section[] => sectionRead()?.() ?? [];
export const changeChats = (update: (all: Chat[]) => Chat[]) => chatRead()?.mutate(update(chats()));
export const changeSections = (update: (all: Section[]) => Section[]) => sectionRead()?.mutate(update(sections()));
export const refreshChats = () => chatRead()?.refetch();
export const refreshSections = () => sectionRead()?.refetch();

export async function takeCurrentChats(): Promise<Chat[]> {
  const current = await readChats();
  chatRead()?.mutate(current);
  return current;
}
