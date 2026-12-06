import { effect, signal } from "nsh";
import { type Space, TenancyDecoder } from "pairidaeza/native";
import { sessionUser } from "../../lib/auth";
import { boot, bootstrapped, send } from "../../lib/api";
import { fixtures } from "../../lib/fixtures";
import { newId } from "../../lib/id";
import { reject, track } from "../../lib/ops";
import { activeOrganization } from "../account";

export type { Member, Space } from "pairidaeza/native";

export const SPACE_NAME_MAX_LENGTH = 60;

// Spaces are written through /api/v1/orgs/{org}/spaces and only read through bootstrap.
const spaces = signal<Space[]>([]);
effect(() => {
  const loaded = bootstrapped();
  if (loaded) spaces.set(loaded.documents.workspace.state.spaces);
});
effect(() => {
  if (sessionUser() === null) spaces.set([]);
});
const storedChats = fixtures.field("chats");

/** The space new bots, groups and sections go into: the one the user chose while it exists, else the default space. */
const currentSpace = signal<string | null>(null);
export const currentSpaceId = () => {
  const chosen = currentSpace();
  return chosen !== null && spaceById(chosen) ? chosen : (spaces().find((s) => s.isDefault)?.id ?? "");
};
export const allSpaces = () => spaces();
export const spaceById = (id: string) => spaces().find((s) => s.id === id);
/** More than one person belongs. */
export const isShared = (space: Space) => space.members.length > 1;
export const setCurrentSpace = (id: string) => currentSpace.set(id);

const spacePath = (space: Space) => `/api/v1/orgs/${encodeURIComponent(space.organizationId)}/spaces/${encodeURIComponent(space.id)}`;

/** Creates a private space with only the user in it, in the organization in use; resolves with it once saved. */
export function createSpace(name: string): Promise<Space> {
  const owner = sessionUser();
  if (!owner) return reject({ kind: "space.create" }, "signed-out");
  return track({ kind: "space.create" }, async () => {
    const response = await send(`/api/v1/orgs/${encodeURIComponent(activeOrganization())}/spaces`, "POST", { name: name.trim() });
    if (!response.ok) throw new Error(`Creating space failed (HTTP ${response.status})`);
    const created = TenancyDecoder.space(await response.text());
    if (sessionUser() !== owner) throw new Error("Session changed while creating space. Reload the app.");
    spaces.update((all) => (all.some((s) => s.id === created.id) ? all : [...all, created]));
    return created;
  });
}

/** Renames a space: the name shows at once, and goes back if the save fails; another device's rename wins a race. */
export function renameSpace(id: string, name: string): Promise<void> {
  const before = spaceById(id);
  if (!before) return Promise.resolve();
  spaces.update((all) => all.map((s) => (s.id === id ? { ...s, name: name.trim() } : s)));
  return track({ kind: "space.rename", target: id }, async () => {
    const response = await send(spacePath(before), "PUT", { revision: before.revision, name: name.trim() });
    if (response.status === 409) {
      const current = TenancyDecoder.space(await response.text());
      spaces.update((all) => all.map((s) => (s.id === id ? current : s)));
      throw new Error("Another device renamed this space.");
    }
    if (!response.ok) {
      spaces.update((all) => all.map((s) => (s.id === id ? before : s)));
      throw new Error(`Renaming space failed (HTTP ${response.status})`);
    }
    const saved = TenancyDecoder.space(await response.text());
    spaces.update((all) => all.map((s) => (s.id === id ? saved : s)));
  });
}

/** Deletes a space and everything in it; the default space can't be deleted. The server removes its bots, so the workspace reloads. */
export function deleteSpace(id: string): Promise<void> {
  const space = spaceById(id);
  if (!space || space.isDefault) return reject({ kind: "space.delete", target: id }, "rejected");
  return track({ kind: "space.delete", target: id }, async () => {
    const response = await send(spacePath(space), "DELETE");
    if (!response.ok && response.status !== 404) throw new Error(`Deleting space failed (HTTP ${response.status})`);
    spaces.update((all) => all.filter((s) => s.id !== id));
    boot.refetch();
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
