import { Text, View } from "nsh";
import { TextButton } from "../../../components/TextButton";
import { CompatibleKeyInput } from "./CompatibleKeyInput";
import { CompatibleModelFields } from "./CompatibleModelFields";
import { ConnectionControls } from "./ConnectionControls";
import {
  busy,
  connectKey,
  credential,
  isOpenAiCompatible,
  me,
  openAiCompatibleReady,
  pendingKind,
  provider,
  selected,
  selectedProviderName,
  settingsDirty,
} from "../state";

/** The connection's sign-in or key controls, or the compatible server's fields (ModelSettingsOverlay.tsx:236). */
export function ConnectionForm() {
  return (
    <If when={selected()}>
      <If
        when={isOpenAiCompatible()}
        else={
          <If
            when={credential()}
            else={
              <>
                <If when={provider() === me().hostCredentialProvider}>
                  <Text class="mb-5 text-[13px] text-muted-foreground">
                    {`Uses this server's own ${me().hostCredentialSource} credentials to access ${selectedProviderName()}.`}
                  </Text>
                </If>
                <ConnectionControls />
              </>
            }
          >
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
