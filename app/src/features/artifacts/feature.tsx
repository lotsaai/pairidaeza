import type { RouteDefs } from "../shell";
import { ArtifactsPage } from "./Artifacts";

declare module "../shell/nav" {
  interface Routes {
    artifacts: { name: "artifacts" };
  }
}

export const artifactsRoutes: RouteDefs = { artifacts: { title: () => "Artifacts", page: () => <ArtifactsPage /> } };
