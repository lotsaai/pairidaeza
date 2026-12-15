import { View } from "nsh";
import { ConnectionForm } from "./ConnectionForm";
import { ModelError } from "./ModelError";
import { error, savingConnection } from "../state";

/** A connection's error and form. */
export function ConnectionPanel() {
  return (
    <View>
      <ModelError class="mb-4" message={error()} />
      {/* Edits made while a save is in flight would be replaced by what it saved. */}
      <View style={{ pointerEvents: savingConnection() ? "none" : "auto" }}>
        <ConnectionForm />
      </View>
    </View>
  );
}
