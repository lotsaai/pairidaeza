import { resource, signal } from "nsh";
import { Kept, type Organization, TenancyDecoder } from "pairidaeza/native";
import { RequestError, send, sessionUser, workspaceChanged, workspaceState } from "../../lib/auth";
import { keep, readKept, userKey } from "../../lib/persisted";

export type { Organization } from "pairidaeza/native";

const organizationsRead = resource(
  workspaceState,
  async ({ bootstrap, changes }, { refetching, signal: abort }) => {
    if (changes === 0 && !refetching) return bootstrap.documents.workspace.state.organizations;
    const response = await send("/api/v1/orgs", "GET", undefined, abort);
    if (!response.ok) throw new RequestError("http", response.status);
    return TenancyDecoder.organizations(await response.text());
  },
  { initialValue: [] },
);
const organizations = (): Organization[] => organizationsRead();

const CHOSEN_ORGANIZATION = "pairidaeza.activeOrganization";
const chosenOrganization = signal("");

export async function loadChosenOrganization(userId: string): Promise<void> {
  chosenOrganization.set((await readKept(userKey(CHOSEN_ORGANIZATION, userId), (text) => Kept.text(text))) ?? "");
}

const organizationPath = (id: string) => `/api/v1/orgs/${encodeURIComponent(id)}`;

export const allOrganizations = () => organizations();
export const activeOrganization = () => {
  const chosen = chosenOrganization();
  return organizations().some((o) => o.id === chosen) ? chosen : (organizations()[0]?.id ?? "");
};
export function switchOrganization(id: string): void {
  chosenOrganization.set(id);
  const user = sessionUser();
  if (user) keep(userKey(CHOSEN_ORGANIZATION, user.id), id);
}

const replace = (id: string, next: Organization) => organizationsRead.mutate(organizations().map((o) => (o.id === id ? next : o)));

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
  if (organizations().find((o) => o.id === id) === shown) replace(id, saved);
}

export const refreshOrganizations = () => organizationsRead.refetch();

export async function deleteOrganization(id: string): Promise<void> {
  const organization = organizations().find((o) => o.id === id);
  if (!organization || organization.isPersonal) return;
  const response = await send(organizationPath(id), "DELETE");
  if (!response.ok && response.status !== 404) throw new RequestError("http", response.status);
  workspaceChanged();
}
