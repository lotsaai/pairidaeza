import { cleanup, type InitializedResource, resource, signal } from "nsh";
import { type Bootstrap, Kept, type Organization, TenancyDecoder } from "pairidaeza/native";
import { RequestError, send, sessionUser } from "../../lib/auth";
import { refreshChats, refreshSections } from "../../lib/sidebar";
import { refreshBots } from "../bots";
import { refreshSpaces } from "../spaces";
import { keep, readKept, userKey } from "../../lib/persisted";

export type { Organization } from "pairidaeza/native";

/** The organization read while someone is signed in (`useOrganizations`); none while signed out. */
const organizationsRead = signal<InitializedResource<Organization[]> | null>(null);
const organizations = (): Organization[] => organizationsRead()?.() ?? [];

/** Starts the organization read with the bootstrap's value, for as long as the calling component lives. */
export function useOrganizations(bootstrap: Bootstrap): void {
  organizationsRead.set(
    resource(
      async ({ signal: abort }) => {
        const response = await send("/api/v1/orgs", "GET", undefined, abort);
        if (!response.ok) throw new RequestError("http", response.status);
        return TenancyDecoder.organizations(await response.text());
      },
      { initialValue: bootstrap.documents.workspace.state.organizations },
    ),
  );
  cleanup(() => organizationsRead.set(null));
}

const CHOSEN_ORGANIZATION = "pairidaeza.activeOrganization";
/** The organization the user chose on this device; the oldest one (their personal organization) until they choose. */
const chosenOrganization = signal("");

/** Reads the user's choice on this device. */
export async function loadChosenOrganization(userId: string): Promise<void> {
  chosenOrganization.set((await readKept(userKey(CHOSEN_ORGANIZATION, userId), (text) => Kept.text(text))) ?? "");
}

const organizationPath = (id: string) => `/api/v1/orgs/${encodeURIComponent(id)}`;

export const allOrganizations = () => organizations();
export const activeOrganization = () => {
  const chosen = chosenOrganization();
  return organizations().some((o) => o.id === chosen) ? chosen : (organizations()[0]?.id ?? "");
};
/** Shows organization `id` on this device from now on. */
export function switchOrganization(id: string): void {
  chosenOrganization.set(id);
  const user = sessionUser();
  if (user) keep(userKey(CHOSEN_ORGANIZATION, user.id), id);
}

const replace = (id: string, next: Organization) => organizationsRead()?.mutate(organizations().map((o) => (o.id === id ? next : o)));

/** Renames an organization: the name shows at once and goes back if the save fails; another device's rename wins a race. */
export async function renameOrganization(id: string, name: string): Promise<void> {
  const before = organizations().find((o) => o.id === id);
  if (!before) return;
  const shown = { ...before, name: name.trim() };
  replace(id, shown);
  const response = await send(organizationPath(id), "PUT", { revision: before.revision, name: shown.name }).catch(() => null);
  const current = organizations().find((o) => o.id === id);
  if (response?.status === 409) {
    replace(id, TenancyDecoder.organization(await response.text()));
    throw new RequestError("conflict", 409);
  }
  if (!response?.ok) {
    if (current === shown) replace(id, before);
    throw response ? new RequestError("http", response.status) : new RequestError("network");
  }
  const saved = TenancyDecoder.organization(await response.text());
  // A newer rename made meanwhile stays on screen; its own answer follows.
  if (organizations().find((o) => o.id === id) === shown) replace(id, saved);
}

/** Reads the organizations again, after their members changed (rakazo's `organizationsQuery` made stale). */
export const refreshOrganizations = () => organizationsRead()?.refetch();

/** Reads the organizations, spaces, bots, chats and sections again, after something changed many of them at once. */
export function refreshWorkspace(): void {
  organizationsRead()?.refetch();
  refreshSpaces();
  refreshBots();
  refreshChats();
  refreshSections();
}

/** Deletes an organization other than the user's personal one, with its spaces and bots; the workspace reloads without them. */
export async function deleteOrganization(id: string): Promise<void> {
  const organization = organizations().find((o) => o.id === id);
  if (!organization || organization.isPersonal) return;
  const response = await send(organizationPath(id), "DELETE");
  if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
  refreshWorkspace();
}
