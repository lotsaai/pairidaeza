import { View } from "nsh";
import { Input } from "../../../components/ui/Input";
import { CompatibleKeyField } from "./CompatibleKeyField";
import { apiKey, compatibleKeyRequired, credential, updateApiKey } from "./state";

/** The compatible connection's key field (rakazo connection-controls.tsx `CompatibleKeyInput`). */
export function CompatibleKeyInput() {
  return (
    <View class="mt-5">
      <CompatibleKeyField keyRequired={compatibleKeyRequired()}>
        <Input
          class="mt-2"
          accessibilityLabel="API key"
          value={apiKey()}
          onChange={({ value }) => updateApiKey(value)}
          placeholder={credential()?.hasKey ? "Paste a replacement key" : compatibleKeyRequired() ? undefined : "Optional"}
          masked
          autoComplete="new-password"
        />
      </CompatibleKeyField>
    </View>
  );
}
