import { effect, signal } from "nsh";
import { Kept, type Organization, TenancyDecoder } from "pairidaeza/native";
import { sessionUser } from "../../lib/auth";
import { boot, bootstrapped, send } from "../../lib/api";
import { reject, track } from "../../lib/ops";
import { persistedPerUser } from "../../lib/persisted";

export type { Organization } from "pairidaeza/native";

// Organizations are written through /api/v1/orgs and only read through bootstrap.
const organizations = signal<Organization[]>([]);
effect(() => {
  const loaded = bootstrapped();
  if (loaded) organizations.set(loaded.documents.workspace.state.organizations);
});
effect(() => {
  if (sessionUser() === null) organizations.set([]);
});

/** The organization the user chose on this device; the oldest one (their personal organization) until they choose. */
const chosenOrganization = persistedPerUser("pairidaeza.activeOrganization", "", (text) => Kept.text(text));

const organizationPath = (id: string) => `/api/v1/orgs/${encodeURIComponent(id)}`;

export const allOrganizations = () => organizations();
export const activeOrganization = () => {
  const chosen = chosenOrganization();
  return organizations().some((o) => o.id === chosen) ? chosen : (organizations()[0]?.id ?? "");
};
export const switchOrganization = (id: string): Promise<void> => {
  chosenOrganization.set(id);
  return Promise.resolve();
};

/** Renames an organization: the name shows at once, and goes back if the save fails; another device's rename wins a race. */
export function renameOrganization(id: string, name: string): Promise<void> {
  const before = organizations().find((o) => o.id === id);
  if (!before) return Promise.resolve();
  organizations.update((all) => all.map((o) => (o.id === id ? { ...o, name: name.trim() } : o)));
  return track({ kind: "organization.rename", target: id }, async () => {
    const response = await send(organizationPath(id), "PUT", { revision: before.revision, name: name.trim() });
    if (response.status === 409) {
      const current = TenancyDecoder.organization(await response.text());
      organizations.update((all) => all.map((o) => (o.id === id ? current : o)));
      throw new Error("Another device renamed this organization.");
    }
    if (!response.ok) {
      organizations.update((all) => all.map((o) => (o.id === id ? before : o)));
      throw new Error(`Renaming organization failed (HTTP ${response.status})`);
    }
    const saved = TenancyDecoder.organization(await response.text());
    organizations.update((all) => all.map((o) => (o.id === id ? saved : o)));
  });
}

/** Deletes an organization other than the user's personal one, with its spaces and bots; the workspace reloads without them. */
export function deleteOrganization(id: string): Promise<void> {
  const organization = organizations().find((o) => o.id === id);
  if (!organization || organization.isPersonal) return reject({ kind: "organization.delete", target: id }, "rejected");
  return track({ kind: "organization.delete", target: id }, async () => {
    const response = await send(organizationPath(id), "DELETE");
    if (!response.ok && response.status !== 404) throw new Error(`Deleting organization failed (HTTP ${response.status})`);
    organizations.update((all) => all.filter((o) => o.id !== id));
    boot.refetch();
  });
}
