import { signal } from "nsh";
import type { Space } from "pairidaeza/native";
import { sessionUser } from "../../lib/auth";
import { fixtures } from "../../lib/fixtures";
import { newId } from "../../lib/id";

export type { Member, Space } from "pairidaeza/native";

export const SPACE_NAME_MAX_LENGTH = 60;

const spaces = fixtures.field("spaces");
const sections = fixtures.field("sections");
const storedChats = fixtures.field("chats");
const runs = fixtures.field("runs");

/** The space new bots, groups and sections go into: the one the user chose, while it exists. */
const currentSpace = signal("personal");
export const currentSpaceId = () => (spaceById(currentSpace()) ? currentSpace() : "personal");
export const allSpaces = () => spaces();
export const spaceById = (id: string) => spaces().find((s) => s.id === id);
/** More than one person belongs. */
export const isShared = (space: Space) => space.members.length > 1;
export const setCurrentSpace = (id: string) => currentSpace.set(id);

/** Creates a private space with only the user in it; resolves with it once saved. */
export function createSpace(name: string): Promise<Space> {
  const user = sessionUser();
  const space: Space = {
    id: newId(),
    name: name.trim(),
    isDefault: false,
    members: [{ id: user?.id ?? "", name: user?.name ?? "", email: user?.email ?? "", role: "owner" }],
    openInvites: 0,
  };
  return fixtures.commit({ kind: "space.create", values: { spaces: [...spaces(), space] }, result: space });
}

export const renameSpace = (id: string, name: string): Promise<void> => {
  spaces.update((all) => all.map((x) => (x.id === id ? { ...x, name: name.trim() } : x)));
  return fixtures.save({ kind: "space.rename", target: id, fields: ["spaces"] });
};

/** Deletes a space and everything in it; the default space can't be deleted. */
export function deleteSpace(id: string): Promise<void> {
  if (spaceById(id)?.isDefault) return Promise.resolve();
  const gone = new Set(
    storedChats()
      .filter((c) => c.spaceId === id)
      .map((c) => c.id),
  );
  return fixtures.commit({
    kind: "space.delete",
    target: id,
    values: {
      spaces: spaces().filter((x) => x.id !== id),
      sections: sections().filter((x) => x.spaceId !== id),
      chats: storedChats().filter((c) => !gone.has(c.id)),
      runs: runs().filter((r) => !gone.has(r.chatId)),
    },
  });
}

/** A new invite link to a space (a placeholder URL: no backend yet); resolves with the link once saved. */
export const createInvite = (spaceId: string): Promise<string> =>
  fixtures.commit({
    kind: "space.invite",
    target: spaceId,
    values: { spaces: spaces().map((x) => (x.id === spaceId ? { ...x, openInvites: x.openInvites + 1 } : x)) },
    result: `https://pairidaeza.example/invite/${spaceId}-${newId()}`,
  });

export const cancelInvites = (spaceId: string): Promise<void> =>
  fixtures.commit({
    kind: "space.cancelInvites",
    target: spaceId,
    values: { spaces: spaces().map((x) => (x.id === spaceId ? { ...x, openInvites: 0 } : x)) },
  });

export const removeMember = (spaceId: string, memberId: string): Promise<void> =>
  fixtures.commit({
    kind: "space.removeMember",
    target: `${spaceId}:${memberId}`,
    values: {
      spaces: spaces().map((x) => (x.id === spaceId ? { ...x, members: x.members.filter((m) => m.id !== memberId) } : x)),
    },
  });

/** The user leaves a space: it leaves their sidebar. */
export const leaveSpace = (spaceId: string): Promise<void> => {
  const gone = new Set(
    storedChats()
      .filter((c) => c.spaceId === spaceId)
      .map((c) => c.id),
  );
  return fixtures.commit({
    kind: "space.leave",
    target: spaceId,
    values: { spaces: spaces().filter((x) => x.id !== spaceId), chats: storedChats().filter((c) => !gone.has(c.id)) },
  });
};
