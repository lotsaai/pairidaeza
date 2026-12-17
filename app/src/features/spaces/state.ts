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

const spacesRead = signal<InitializedResource<Space[]> | null>(null);
const spaces = (): Space[] => spacesRead()?.() ?? [];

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

const currentSpace = signal<string | null>(null);
export const currentSpaceId = () => {
  const chosen = currentSpace();
  return chosen !== null && spaceById(chosen) ? chosen : (spaces().find((s) => s.isDefault)?.id ?? "");
};
export const allSpaces = () => spaces();
export const spaceById = (id: string) => spaces().find((s) => s.id === id);
export const isShared = (space: Space) => space.members.length > 1;
export const setCurrentSpace = (id: string) => currentSpace.set(id);

const spacePath = (space: Space) => `/api/v1/orgs/${encodeURIComponent(space.organizationId)}/spaces/${encodeURIComponent(space.id)}`;
const replace = (id: string, next: Space) => spacesRead()?.mutate(spaces().map((s) => (s.id === id ? next : s)));
const spaceApi = (id: string) => `/api/v1/spaces/${encodeURIComponent(id)}`;

export async function createSpace(name: string): Promise<Space> {
  const owner = sessionUser();
  const response = await send(`/api/v1/orgs/${encodeURIComponent(activeOrganization())}/spaces`, "POST", { name: name.trim() });
  if (!response.ok) throw new RequestError("http", response.status);
  const created = TenancyDecoder.space(await response.text());
  if (sessionUser() !== owner) throw new RequestError("unauthorized");
  spacesRead()?.refetch();
  return created;
}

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
  if (spaceById(id) === shown) replace(id, saved);
}

function refreshWorkspace() {
  spacesRead()?.refetch();
  refreshBots();
  refreshChats();
  refreshSections();
}

export async function deleteSpace(id: string): Promise<void> {
  const space = spaceById(id);
  if (!space || space.isDefault) return;
  const response = await send(spacePath(space), "DELETE");
  if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
  refreshWorkspace();
}

export const readMembers = async (id: string, abort?: AbortSignal): Promise<SpaceMembers> =>
  SpaceDecoder.members(await answer(`${spaceApi(id)}/members`, "GET", undefined, abort));

export async function addMember(id: string, userId: string): Promise<void> {
  await answer(`${spaceApi(id)}/members`, "POST", { userId });
  spacesRead()?.refetch();
}

export async function removeMember(id: string, userId: string): Promise<void> {
  await answer(`${spaceApi(id)}/members/${encodeURIComponent(userId)}`, "DELETE");
  spacesRead()?.refetch();
}

export async function leaveSpace(id: string): Promise<LeftSpace> {
  const left = SpaceDecoder.left(await answer(`${spaceApi(id)}/leave`, "POST"));
  setCurrentSpace(left.activeSpaceId);
  refreshWorkspace();
  return left;
}

export const createInvite = async (id: string, email?: string): Promise<SpaceInviteLink> =>
  SpaceDecoder.inviteLink(await answer(`${spaceApi(id)}/invites`, "POST", email === undefined ? {} : { email }));

export async function cancelInvites(id: string): Promise<void> {
  await answer(`${spaceApi(id)}/invites`, "DELETE");
}

const policies = signal<ReadonlyMap<string, SpacePolicyView>>(new Map());
const keepPolicy = (id: string, view: SpacePolicyView) => {
  policies.update((all) => new Map([...all, [id, view]]));
  return view;
};

export const readPolicy = async (id: string, abort?: AbortSignal): Promise<SpacePolicyView> =>
  keepPolicy(id, SpaceDecoder.policy(await answer(`${spaceApi(id)}/policy`, "GET", undefined, abort)));

export const savePolicy = async (
  id: string,
  policy: { model: { provider: string; modelId: string } | null; membersCreateBots: boolean; allowedTools: string[] | null },
): Promise<SpacePolicyView> => keepPolicy(id, SpaceDecoder.policy(await answer(`${spaceApi(id)}/policy`, "PUT", policy)));

export function useSpaceModelLock(spaceId: () => string | undefined): () => { provider: string; modelId: string } | null {
  effect(() => {
    const id = spaceId();
    if (id) void untracked(() => readPolicy(id)).catch(() => {});
  });
  return () => policies().get(spaceId() ?? "")?.model ?? null;
}

export type SpaceSetting = "models" | "voice" | "confirmations" | "credentials";
const overridePath: Record<SpaceSetting, string> = {
  models: "models",
  voice: "voice",
  confirmations: "approvals",
  credentials: "vault",
};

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

export async function setOverride(id: string, setting: SpaceSetting, enabled: boolean): Promise<void> {
  await answer(`${spaceApi(id)}/${overridePath[setting]}`, "PUT", { overridden: enabled });
}

export async function exportBots(id: string, botIds: string[]): Promise<void> {
  const { token }: ExportToken = AccountDecoder.exportToken(await answer(`${spaceApi(id)}/bots/export-token`, "POST", { botIds }));
  await openUrl(apiUrl(`/api/v1/bots/export?token=${encodeURIComponent(token)}`));
}
