import type { RouteDefs } from "../shell";
import { ArtifactsPage } from "./Artifacts";

declare module "../shell/nav" {
  interface Routes {
    /** In the main column on wide windows, a page on phones. */
    artifacts: { name: "artifacts" };
  }
}

/** How the artifacts route shows. */
export const artifactsRoutes: RouteDefs = { artifacts: { title: () => "Artifacts", page: () => <ArtifactsPage /> } };
