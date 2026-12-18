import { resource } from "nsh";
import { type Chat, ChatDecoder, type Section } from "pairidaeza/native";
import { RequestError, send, workspaceState } from "./auth";

const chatRead = resource(
  workspaceState,
  async ({ bootstrap, changes }, { refetching, signal }) => {
    if (changes === 0 && !refetching) return bootstrap.documents.workspace.state.chats;
    const response = await send("/api/v1/chats", "GET", undefined, signal);
    if (!response.ok) throw new RequestError("http", response.status);
    return ChatDecoder.chats(await response.text());
  },
  { initialValue: [] },
);
const sectionRead = resource(
  workspaceState,
  async ({ bootstrap, changes }, { refetching, signal }) => {
    if (changes === 0 && !refetching) return bootstrap.documents.workspace.state.sections;
    const response = await send("/api/v1/sections", "GET", undefined, signal);
    if (!response.ok) throw new RequestError("http", response.status);
    return ChatDecoder.sections(await response.text());
  },
  { initialValue: [] },
);

export const chats = (): Chat[] => chatRead();
export const sections = (): Section[] => sectionRead();
export const changeChats = (update: (all: Chat[]) => Chat[]) => chatRead.mutate(update(chats()));
export const changeSections = (update: (all: Section[]) => Section[]) => sectionRead.mutate(update(sections()));
