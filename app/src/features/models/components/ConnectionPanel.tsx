import { View } from "nsh";
import { ConnectionForm } from "./ConnectionForm";
import { ModelError } from "./ModelError";
import { ModelNotice } from "./ModelNotice";
import { error, notice, savingConnection } from "../state";

/** A connection's errors, notice and form (ModelSettingsOverlay.tsx:340-370, `panelFor`). */
export function ConnectionPanel() {
  return (
    <View>
      <ModelError class="mb-4" message={error()} op={{ kind: "model.connect" }} copy="Could not connect this provider" />
      <ModelError class="mb-4" op={{ kind: "model.disconnect" }} copy="Could not disconnect this provider" />
      <ModelNotice class="mb-4" message={notice()} />
      {/* Edits made while a save is in flight would be replaced by what it saved. */}
      <View style={{ pointerEvents: savingConnection() ? "none" : "auto" }}>
        <ConnectionForm />
      </View>
    </View>
  );
}
