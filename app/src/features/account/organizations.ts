import { fixtures } from "../../lib/fixtures";

export type { Organization } from "pairidaeza/native";

const organizations = fixtures.field("organizations");
const activeOrganizationId = fixtures.field("activeOrganizationId");

export const allOrganizations = () => organizations();
export const activeOrganization = () => activeOrganizationId();
export const switchOrganization = (id: string): Promise<void> => {
  if (activeOrganizationId() === id) return Promise.resolve();
  activeOrganizationId.set(id);
  return fixtures.save({ kind: "organization.switch", target: id, fields: ["activeOrganizationId"] });
};
export const renameOrganization = (id: string, name: string): Promise<void> => {
  organizations.update((all) => all.map((o) => (o.id === id ? { ...o, name: name.trim() } : o)));
  return fixtures.save({ kind: "organization.rename", target: id, fields: ["organizations"] });
};
/** Deletes an organization other than the last; the active one moves to the first left. */
export function deleteOrganization(id: string): Promise<void> {
  if (organizations().length < 2) return Promise.resolve();
  const left = organizations().filter((o) => o.id !== id);
  return fixtures.commit({
    kind: "organization.delete",
    target: id,
    values: { organizations: left, activeOrganizationId: activeOrganizationId() === id ? (left[0]?.id ?? "") : activeOrganizationId() },
  });
}
