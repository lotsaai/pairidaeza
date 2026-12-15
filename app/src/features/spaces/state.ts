import { cleanup, effect, type InitializedResource, openUrl, resource, signal, untracked } from "nsh";
import {
  type Bootstrap,
  type ExportToken,
  type LeftSpace,
  type Space,
  SpaceDecoder,
  type SpaceInviteLink,
  type SpaceMembers,
  type SpacePolicyView,
  TenancyDecoder,
  AccountDecoder,
} from "pairidaeza/native";
import { apiUrl, RequestError, send, sessionUser } from "../../lib/auth";
import { answer } from "../../lib/requests";
import { refreshChats, refreshSections } from "../../lib/sidebar";
import { refreshBots } from "../bots";
import { activeOrganization } from "../account";

export type { Member, Space } from "pairidaeza/native";

export const SPACE_NAME_MAX_LENGTH = 60;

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
        return TenancyDecoder.spaces(await response.text());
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
const spaceApi = (id: string) => `/api/v1/spaces/${encodeURIComponent(id)}`;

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

/** Reads the workspace again after a space changed hands or went away. */
function refreshWorkspace() {
  spacesRead()?.refetch();
  refreshBots();
  refreshChats();
  refreshSections();
}

/** Deletes a space and everything in it; the default space can't be deleted. The server removes its bots, so the workspace reloads. */
export async function deleteSpace(id: string): Promise<void> {
  const space = spaceById(id);
  if (!space || space.isDefault) return;
  const response = await send(spacePath(space), "DELETE");
  if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
  refreshWorkspace();
}

/** The space's people as the reader sees them. */
export const readMembers = async (id: string, abort?: AbortSignal): Promise<SpaceMembers> =>
  SpaceDecoder.members(await answer(`${spaceApi(id)}/members`, "GET", undefined, abort));

/** Adds someone already in the space's organization. */
export async function addMember(id: string, userId: string): Promise<void> {
  await answer(`${spaceApi(id)}/members`, "POST", { userId });
  spacesRead()?.refetch();
}

/** Removes someone from the space. */
export async function removeMember(id: string, userId: string): Promise<void> {
  await answer(`${spaceApi(id)}/members/${encodeURIComponent(userId)}`, "DELETE");
  spacesRead()?.refetch();
}

/** The user leaves a space and lands in the one the server names. */
export async function leaveSpace(id: string): Promise<LeftSpace> {
  const left = SpaceDecoder.left(await answer(`${spaceApi(id)}/leave`, "POST"));
  setCurrentSpace(left.activeSpaceId);
  refreshWorkspace();
  return left;
}

/** A new single-use link into the space. */
export const createInvite = async (id: string, email?: string): Promise<SpaceInviteLink> =>
  SpaceDecoder.inviteLink(await answer(`${spaceApi(id)}/invites`, "POST", email === undefined ? {} : { email }));

/** Every unused link stops working. */
export async function cancelInvites(id: string): Promise<void> {
  await answer(`${spaceApi(id)}/invites`, "DELETE");
}

/** Each space's policy as last read or saved, by space id: what the owner saves shows at once where members' limits are read. */
const policies = signal<ReadonlyMap<string, SpacePolicyView>>(new Map());
const keepPolicy = (id: string, view: SpacePolicyView) => {
  policies.update((all) => new Map([...all, [id, view]]));
  return view;
};

/** The space's policy. */
export const readPolicy = async (id: string, abort?: AbortSignal): Promise<SpacePolicyView> =>
  keepPolicy(id, SpaceDecoder.policy(await answer(`${spaceApi(id)}/policy`, "GET", undefined, abort)));

/** Replaces the space's whole policy. */
export const savePolicy = async (
  id: string,
  policy: { model: { provider: string; modelId: string } | null; membersCreateBots: boolean; allowedTools: string[] | null },
): Promise<SpacePolicyView> => keepPolicy(id, SpaceDecoder.policy(await answer(`${spaceApi(id)}/policy`, "PUT", policy)));

/** The model a space's policy runs every bot on, for everyone in it, its owners too: the policy of the space `spaceId` names is read while the calling component lives; null while none
 * is set, the policy is unread or its read failed. */
export function useSpaceModelLock(spaceId: () => string | undefined): () => { provider: string; modelId: string } | null {
  effect(() => {
    const id = spaceId();
    if (id) void untracked(() => readPolicy(id)).catch(() => {});
  });
  return () => policies().get(spaceId() ?? "")?.model ?? null;
}

/** The account settings a space can replace with its own for the reader. */
export type SpaceSetting = "models" | "voice" | "confirmations" | "credentials";
const overridePath: Record<SpaceSetting, string> = {
  models: "models",
  voice: "voice",
  confirmations: "approvals",
  credentials: "vault",
};

/** Which settings the space has its own copy of for the reader. The models route answers the space's
 * own roles with the flag; the others answer only the flag. */
export async function readOverrides(id: string, abort?: AbortSignal): Promise<SpaceSetting[]> {
  const settings = Object.keys(overridePath) as SpaceSetting[];
  const states = await Promise.all(
    settings.map(async (setting) => {
      const text = await answer(`${spaceApi(id)}/${overridePath[setting]}`, "GET", undefined, abort);
      return setting === "models" ? SpaceDecoder.models(text).overridden : SpaceDecoder.overrideState(text).overridden;
    }),
  );
  return settings.filter((_, index) => states[index]);
}

/** Starts or ends the space's own copy of one setting. */
export async function setOverride(id: string, setting: SpaceSetting, enabled: boolean): Promise<void> {
  await answer(`${spaceApi(id)}/${overridePath[setting]}`, "PUT", { overridden: enabled });
}

/** Downloads a zip of the space's bots named: the browser fetches it with a one-time token in place of the sign-in. */
export async function exportBots(id: string, botIds: string[]): Promise<void> {
  const { token }: ExportToken = AccountDecoder.exportToken(await answer(`${spaceApi(id)}/bots/export-token`, "POST", { botIds }));
  await openUrl(apiUrl(`/api/v1/bots/export?token=${encodeURIComponent(token)}`));
}
