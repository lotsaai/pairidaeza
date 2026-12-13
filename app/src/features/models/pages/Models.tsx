// Account Models settings: rakazo apps/web/src/pages/model-settings/ModelSettingsOverlay.tsx rendered `embedded` with scope="account".
import { Text } from "nsh";
import { ModelsLists } from "../components/ModelsLists";
import { ModelsPage } from "./ModelsPage";
import { catalog, connections, page, useSpaceModels } from "../state";

const pageCredential = () => {
  const shown = page();
  return shown ? connections().find((entry) => entry.id === shown.credentialId) : undefined;
};

export function ModelsSettings() {
  return (
    <If
      when={page() && pageCredential()}
      else={
        <If when={catalog().length > 0} else={<Text class="text-[13px] text-muted-foreground">No model catalog is available.</Text>}>
          <ModelsLists />
        </If>
      }
    >
      {(entry) => <ModelsPage entry={entry()} />}
    </If>
  );
}

/** A space's own models, embedded in its settings (ModelSettingsOverlay.tsx with `embedded` and scope="space"). */
export function SpaceModelsSettings(props: { spaceId: string }) {
  useSpaceModels(props.spaceId);
  return (
    <If
      when={page() && pageCredential()}
      else={
        <If when={catalog().length > 0} else={<Text class="text-[13px] text-muted-foreground">No model catalog is available.</Text>}>
          <ModelsLists space />
        </If>
      }
    >
      {(entry) => <ModelsPage entry={entry()} />}
    </If>
  );
}
