import { routes } from "../shell";
import { ArtifactsPage } from "./Artifacts";

declare module "../shell/nav" {
  interface Routes {
    /** In the main column on wide windows, a page on phones. */
    artifacts: { name: "artifacts" };
  }
}

routes.add("artifacts", [{ artifacts: { title: () => "Artifacts", page: () => <ArtifactsPage /> } }]);
