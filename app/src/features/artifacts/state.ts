import { signal } from "nsh";
import { type Artifact, type ArtifactsViewMode, type Bootstrap, Kept } from "pairidaeza/native";
import { workspace } from "../../lib/fixtures";
import { keep, readKept } from "../../lib/persisted";

export type { Artifact } from "pairidaeza/native";

const artifacts = signal<Artifact[]>([]);

export function loadArtifacts(bootstrap: Bootstrap): void {
  if (workspace.load(bootstrap.user.id, bootstrap.documents.workspace)) artifacts.set(bootstrap.documents.workspace.state.artifacts);
}

export const allArtifacts = () => [...artifacts()].sort((a, b) => b.createdAt - a.createdAt);
export const artifactById = (id: string) => artifacts().find((a) => a.id === id);

export async function deleteArtifact(id: string): Promise<void> {
  const next = artifacts().filter((a) => a.id !== id);
  await workspace.patch({ artifacts: next });
  artifacts.set(next);
}

export const artifactsWithout = (botId: string) => artifacts().filter((a) => a.botId !== botId);
export const showArtifacts = (next: Artifact[]) => artifacts.set(next);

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
