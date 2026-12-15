import { MenuRow } from "../../../components/MenuRow";
import { approvalMode } from "../../approvals";
import { currentSpaceId } from "../../spaces";
import { MediaModelSettings } from "./MediaModelSettings";
import { ModelError } from "./ModelError";
import { ModelRoleSettings } from "./ModelRoleSettings";
import { PanelFrame } from "./PanelFrame";
import { ProvidersSection } from "./ProvidersSection";
import { SpaceBotsModelButton } from "./SpaceBotsModelButton";
import {
  addableProviders,
  choiceKey,
  computerOpened,
  connectionAt,
  error,
  isFirstConnection,
  mainChoice,
  mainSeesImages,
  modelSetup,
  needsModel,
  openModel,
  openProvider,
  showComputer,
} from "../state";

const panelAt = (at: string) => (connectionAt() === at ? <PanelFrame /> : null);
// The model members' bots follow in this space: the main choice, else what runs for them.
const mainKey = () => {
  const choice = mainChoice();
  return `${currentSpaceId()}:${choice ? choiceKey(choice) : `${modelSetup()?.defaultProvider ?? ""}:${modelSetup()?.defaultModel ?? ""}`}`;
};

/** The lists; `space` edits that space's own roles. */
export function ModelsLists(props: { space?: boolean } = {}) {
  const first = () => isFirstConnection(props.space);
  return (
    <>
      <ModelError message={error() && !connectionAt() ? error() : null} />
      <ModelRoleSettings
        modelRole="main"
        title="Main model"
        hideHeading={first()}
        defaultLabel={first() ? "Connect a model" : "Choose a model"}
        providers={addableProviders()}
        onManage={(id) => openProvider(id)}
        onManageModel={(choice) => openModel(choice.credentialId, choice.modelId, null)}
        panel={panelAt("main")}
        thinking
        // Waits for what runs for the person, so its first key is what was already saved.
        headerAction={modelSetup() && !needsModel() ? <SpaceBotsModelButton mainModelKey={mainKey()} /> : undefined}
        primaryMenuItems={showComputer() ? undefined : <MenuRow label="Computer-use model…" onSelect={() => computerOpened.set(true)} />}
      />
      {/* The approval model only judges actions in Auto. */}
      <If when={!first() && approvalMode() === "auto"}>
        <ModelRoleSettings
          modelRole="approval"
          title="Approval model"
          defaultLabel="Choose a model"
          providers={addableProviders()}
          onManage={(id) => openProvider(id)}
          onManageModel={(choice) => openModel(choice.credentialId, choice.modelId, null)}
          panel={panelAt("approval")}
        />
      </If>
      <If when={!first() && showComputer()}>
        <ModelRoleSettings
          modelRole="computer"
          title="Computer-use model"
          defaultLabel={mainSeesImages() ? "Same as main model" : "Choose a model that can see the screen"}
          providers={addableProviders()}
          onManage={(id) => openProvider(id)}
          onManageModel={(choice) => openModel(choice.credentialId, choice.modelId, null)}
          panel={panelAt("computer")}
        />
      </If>
      {/* No space has media models of its own here; Providers are the account's. */}
      <If when={!first() && !props.space}>
        <MediaModelSettings />
      </If>
      <If when={!first() && !props.space}>
        <ProvidersSection panel={panelAt("providers:add")} />
      </If>
    </>
  );
}
