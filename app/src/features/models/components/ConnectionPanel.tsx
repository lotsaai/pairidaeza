import { View } from "nsh";
import { ConnectionForm } from "./ConnectionForm";
import { ModelError } from "./ModelError";
import { error, savingConnection } from "../state";

export function ConnectionPanel() {
  return (
    <View>
      <ModelError class="mb-4" message={error()} />
      <View style={{ pointerEvents: savingConnection() ? "none" : "auto" }}>
        <ConnectionForm />
      </View>
    </View>
  );
}
