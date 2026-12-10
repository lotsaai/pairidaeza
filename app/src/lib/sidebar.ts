// Chats and sections belong to the signed-in shell and refresh from their endpoints.
import { cleanup, type InitializedResource, resource, signal } from "nsh";
import { type Bootstrap, type Chat, ChatDecoder, type Section } from "pairidaeza/native";
import { RequestError, send } from "./auth";

/** The chat and section reads while someone is signed in (`useSidebar`); none while signed out. */
const chatRead = signal<InitializedResource<Chat[]> | null>(null);
const sectionRead = signal<InitializedResource<Section[]> | null>(null);

async function readChats(abort?: AbortSignal): Promise<Chat[]> {
  const response = await send("/api/v1/chats", "GET", undefined, abort);
  if (!response.ok) throw new RequestError("http", response.status);
  return ChatDecoder.chats(await response.text());
}

/** Starts the signed-in user's sidebar reads with bootstrap values, for as long as the calling component lives. */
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

/** Every chat, in the sidebar's order (tracked where read). */
export const chats = (): Chat[] => chatRead()?.() ?? [];
/** Every section (tracked where read). */
export const sections = (): Section[] => sectionRead()?.() ?? [];
/** Shows `update`'s chats at once, with no load. */
export const changeChats = (update: (all: Chat[]) => Chat[]) => chatRead()?.mutate(update(chats()));
/** Shows `update`'s sections at once, with no load. */
export const changeSections = (update: (all: Section[]) => Section[]) => sectionRead()?.mutate(update(sections()));
/** Loads the chats again from the server. */
export const refreshChats = () => chatRead()?.refetch();
/** Loads the sections again from the server. */
export const refreshSections = () => sectionRead()?.refetch();

/** Reads the server's chats once and shows them: a caller that compares before and after (a bot's deletion) awaits it. */
export async function takeCurrentChats(): Promise<Chat[]> {
  const current = await readChats();
  chatRead()?.mutate(current);
  return current;
}
