import { View } from "nsh";
import { TextButton } from "../../../components/TextButton";
import { CompatibleKeyInput } from "./CompatibleKeyInput";
import { CompatibleModelFields } from "./CompatibleModelFields";
import { ConnectionControls } from "./ConnectionControls";
import { busy, connectKey, credential, isOpenAiCompatible, openAiCompatibleReady, pendingKind, selected, settingsDirty } from "../state";

/** The connection's sign-in or key controls, or the compatible server's fields (ModelSettingsOverlay.tsx:236). */
export function ConnectionForm() {
  return (
    <If when={selected()}>
      <If
        when={isOpenAiCompatible()}
        else={
          <If when={credential()} else={<ConnectionControls />}>
            <>
              <ConnectionControls />
              <If when={settingsDirty()}>
                <View class="mt-4 flex-row">
                  <TextButton
                    variant="secondary"
                    label="Save"
                    busyLabel="Saving…"
                    loading={pendingKind() === "settings"}
                    disabled={busy()}
                    onPress={() => void connectKey({ settingsOnly: true })}
                  />
                </View>
              </If>
            </>
          </If>
        }
      >
        <>
          <CompatibleModelFields keyField={<CompatibleKeyInput />} />
          <View class="mt-3 flex-row">
            <TextButton
              variant="secondary"
              label="Save"
              busyLabel="Saving…"
              loading={pendingKind() === "connect"}
              disabled={busy() || !openAiCompatibleReady()}
              onPress={() => void connectKey()}
            />
          </View>
        </>
      </If>
    </If>
  );
}
