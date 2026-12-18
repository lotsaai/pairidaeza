import { Text } from "nsh";
import { ModelsLists } from "../components/ModelsLists";
import { ModelsPage } from "./ModelsPage";
import { catalog, connections, page } from "../state";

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

export function SpaceModelsSettings() {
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
