import { type InitializedResource, resource, signal, untracked } from "nsh";
import { type Artifact, type ArtifactsViewMode, Kept } from "pairidaeza/native";
import { workspaceState } from "../../lib/auth";
import { workspace } from "../../lib/fixtures";
import { keep, readKept } from "../../lib/persisted";

export type { Artifact } from "pairidaeza/native";

// The sign-in's artifacts, kept as they are here while a change of the workspace document is in flight or newer.
const artifacts: InitializedResource<Artifact[]> = resource(
  () => workspaceState()?.bootstrap,
  ({ user, documents }) => (workspace.load(user.id, documents.workspace) ? documents.workspace.state.artifacts : untracked(artifacts)),
  { initialValue: [] },
);

export const allArtifacts = () => [...artifacts()].sort((a, b) => b.createdAt - a.createdAt);
export const artifactById = (id: string) => artifacts().find((a) => a.id === id);

export async function deleteArtifact(id: string): Promise<void> {
  const next = artifacts().filter((a) => a.id !== id);
  await workspace.patch({ artifacts: next });
  artifacts.mutate(next);
}

export const artifactsWithout = (botId: string) => artifacts().filter((a) => a.botId !== botId);
/** After its bot was deleted: the bot's artifacts go. */
export const forgetBotArtifacts = (botId: string) => artifacts.mutate(artifactsWithout(botId));

const VIEW_MODE = "pairidaeza.artifactsViewMode";
const viewMode = signal<ArtifactsViewMode>("grid");
export const artifactsViewMode = () => viewMode();
export function setArtifactsViewMode(next: ArtifactsViewMode) {
  viewMode.set(next);
  keep(VIEW_MODE, next);
}
export async function loadArtifactsViewMode(): Promise<void> {
  viewMode.set((await readKept(VIEW_MODE, (text) => Kept.artifactsViewMode(text))) ?? "grid");
}
