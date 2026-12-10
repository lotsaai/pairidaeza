import { signal } from "nsh";
import { type Artifact, type ArtifactsViewMode, type Bootstrap, Kept } from "pairidaeza/native";
import { workspace } from "../../lib/fixtures";
import { keep, readKept } from "../../lib/persisted";

export type { Artifact } from "pairidaeza/native";

const artifacts = signal<Artifact[]>([]);

/** Takes the artifacts of a workspace load. */
export function loadArtifacts(bootstrap: Bootstrap): void {
  if (workspace.load(bootstrap.user.id, bootstrap.documents.workspace)) artifacts.set(bootstrap.documents.workspace.state.artifacts);
}

/** Newest first (tracked where read). */
export const allArtifacts = () => [...artifacts()].sort((a, b) => b.createdAt - a.createdAt);
export const artifactById = (id: string) => artifacts().find((a) => a.id === id);

/** Deletes an artifact; it leaves the list once the server has it. */
export async function deleteArtifact(id: string): Promise<void> {
  const next = artifacts().filter((a) => a.id !== id);
  await workspace.patch({ artifacts: next });
  artifacts.set(next);
}

/** The artifacts other than those `botId` made: what a deleted bot's cleanup writes (tracked where read). */
export const artifactsWithout = (botId: string) => artifacts().filter((a) => a.botId !== botId);
/** Shows the artifacts a deleted bot's cleanup saved. */
export const showArtifacts = (next: Artifact[]) => artifacts.set(next);

const VIEW_MODE = "pairidaeza.artifactsViewMode";
const viewMode = signal<ArtifactsViewMode>("grid");
/** Cards or a list, as the user chose on this device (tracked where read). */
export const artifactsViewMode = () => viewMode();
export function setArtifactsViewMode(next: ArtifactsViewMode) {
  viewMode.set(next);
  keep(VIEW_MODE, next);
}
/** Reads the choice kept on this device. */
export async function loadArtifactsViewMode(): Promise<void> {
  viewMode.set((await readKept(VIEW_MODE, (text) => Kept.artifactsViewMode(text))) ?? "grid");
}
