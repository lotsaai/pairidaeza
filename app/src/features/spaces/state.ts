import { cleanup, type InitializedResource, resource, signal } from "nsh";
import { type Bootstrap, type Space, TenancyDecoder } from "pairidaeza/native";
import { RequestError, send, sessionUser } from "../../lib/auth";
import { workspace } from "../../lib/fixtures";
import { newId } from "../../lib/id";
import { changeChats, refreshChats, refreshSections } from "../../lib/sidebar";
import { refreshBots } from "../bots";
import { activeOrganization } from "../account";

export type { Member, Space } from "pairidaeza/native";

export const SPACE_NAME_MAX_LENGTH = 60;

// Invites and members remain fixture-backed until their endpoints exist.
/** The space read while someone is signed in (`useSpaces`); none while signed out. */
const spacesRead = signal<InitializedResource<Space[]> | null>(null);
const spaces = (): Space[] => spacesRead()?.() ?? [];

/** Starts the space read with the bootstrap's value, for as long as the calling component lives. */
export function useSpaces(bootstrap: Bootstrap): void {
  spacesRead.set(
    resource(
      async ({ signal: abort }) => {
        const response = await send("/api/v1/orgs", "GET", undefined, abort);
        if (!response.ok) throw new RequestError("http", response.status);
        const loaded = TenancyDecoder.spaces(await response.text());
        const current = spaces();
        return loaded.map((space) => {
          const fixture = current.find((item) => item.id === space.id);
          return fixture ? { ...space, members: fixture.members, openInvites: fixture.openInvites } : space;
        });
      },
      { initialValue: bootstrap.documents.workspace.state.spaces },
    ),
  );
  cleanup(() => spacesRead.set(null));
}

export const refreshSpaces = () => spacesRead()?.refetch();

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
const replace = (id: string, next: Space) => spacesRead()?.mutate(spaces().map((s) => (s.id === id ? next : s)));

/** Creates a private space with only the user in it, in the organization in use; resolves with it once saved. */
export async function createSpace(name: string): Promise<Space> {
  const owner = sessionUser();
  const response = await send(`/api/v1/orgs/${encodeURIComponent(activeOrganization())}/spaces`, "POST", { name: name.trim() });
  if (!response.ok) throw new RequestError("http", response.status);
  const created = TenancyDecoder.space(await response.text());
  if (sessionUser() !== owner) throw new RequestError("unauthorized");
  spacesRead()?.refetch();
  return created;
}

/** Renames a space: the name shows at once, and goes back if the save fails; another device's rename wins a race. */
export async function renameSpace(id: string, name: string): Promise<void> {
  const before = spaceById(id);
  if (!before) return;
  const shown = { ...before, name: name.trim() };
  replace(id, shown);
  const response = await send(spacePath(before), "PUT", { revision: before.revision, name: shown.name }).catch(() => null);
  if (response?.status === 409) {
    replace(id, TenancyDecoder.space(await response.text()));
    throw new RequestError("conflict", 409);
  }
  if (!response?.ok) {
    if (spaceById(id) === shown) replace(id, before);
    throw response ? new RequestError("http", response.status) : new RequestError("network");
  }
  const saved = TenancyDecoder.space(await response.text());
  // A newer rename made meanwhile stays on screen; its own answer follows.
  if (spaceById(id) === shown) replace(id, saved);
}

/** Deletes a space and everything in it; the default space can't be deleted. The server removes its bots, so the workspace reloads. */
export async function deleteSpace(id: string): Promise<void> {
  const space = spaceById(id);
  if (!space || space.isDefault) return;
  const response = await send(spacePath(space), "DELETE");
  if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
  spacesRead()?.refetch();
  refreshBots();
  refreshChats();
  refreshSections();
}

/** Writes `next` as the fixture's spaces, then shows it. */
async function saveSpaces(next: Space[]): Promise<void> {
  await workspace.patch({ spaces: next });
  spacesRead()?.mutate(next);
}

/** A new invite link to a space (a placeholder URL: no backend yet); resolves with the link once saved. */
export async function createInvite(spaceId: string): Promise<string> {
  await saveSpaces(spaces().map((x) => (x.id === spaceId ? { ...x, openInvites: x.openInvites + 1 } : x)));
  return `https://pairidaeza.example/invite/${spaceId}-${newId()}`;
}

export const cancelInvites = (spaceId: string): Promise<void> =>
  saveSpaces(spaces().map((x) => (x.id === spaceId ? { ...x, openInvites: 0 } : x)));

export const removeMember = (spaceId: string, memberId: string): Promise<void> =>
  saveSpaces(spaces().map((x) => (x.id === spaceId ? { ...x, members: x.members.filter((m) => m.id !== memberId) } : x)));

/** The user leaves a space: it leaves their sidebar. */
export async function leaveSpace(spaceId: string): Promise<void> {
  await saveSpaces(spaces().filter((x) => x.id !== spaceId));
  changeChats((all) => all.filter((c) => c.spaceId !== spaceId));
}
