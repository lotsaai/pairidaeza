import { fixtures } from "../../lib/fixtures";

export type { Artifact } from "pairidaeza/native";

const artifacts = fixtures.field("artifacts");

/** Newest first (tracked where read). */
export const allArtifacts = () => [...artifacts()].sort((a, b) => b.createdAt - a.createdAt);
export const artifactById = (id: string) => artifacts().find((a) => a.id === id);
export const deleteArtifact = (id: string): Promise<void> =>
  fixtures.commit({ kind: "artifact.delete", target: id, values: { artifacts: artifacts().filter((a) => a.id !== id) } });
