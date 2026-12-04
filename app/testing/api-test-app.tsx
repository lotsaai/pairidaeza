import "./answer-gate";
import { mount, Text, View } from "nsh";
import { VoiceDecoder } from "pairidaeza/native";
import { boot, bootStage, defineNamespace } from "../src/lib/api";
import { signOutSession } from "../src/lib/auth";
import { FailureNote } from "../src/components/FailureNote";
import { TextButton } from "../src/components/TextButton";
import { anyPending } from "../src/lib/ops";

// The sync layer on the real `voice` namespace, through one string field (`serverUrl`) and one string-array field (`connected`).
const voice = defineNamespace<{ serverUrl: string; connected: string[] }>(
  "voice",
  { serverUrl: "", connected: [] },
  { select: (bootstrap) => bootstrap.documents.voice, decode: (text) => VoiceDecoder.decode(text) },
);
const value = voice.field("serverUrl");
const items = voice.field("connected");

// An assignment: each save sends the current value, so rapid changes end with the latest one.
const setValue = (next: string) => {
  value.set(next);
  void voice.save({ kind: "test.setValue", fields: ["serverUrl"] });
};

// Idempotent, so a retry after a lost answer adds nothing twice.
const addItem = () =>
  void voice.commit({
    kind: "test.addItem",
    values: { connected: items().includes("added") ? items() : [...items(), "added"] },
    retryable: true,
  });

function App() {
  return (
    <View>
      <Text>{bootStage()}</Text>
      <Text>{`Value: ${value()}`}</Text>
      <Text>{`Items: ${items().join(",")}`}</Text>
      <Text>{anyPending() ? "Saving" : "Saved"}</Text>
      <TextButton label="First" onPress={() => setValue("first")} />
      <TextButton label="Second" onPress={() => setValue("second")} />
      <TextButton label="Third" onPress={() => setValue("third")} />
      <TextButton label="Add item" busyLabel="Adding…" op={{ kind: "test.addItem" }} onPress={addItem} />
      <TextButton label="Refresh" onPress={boot.refetch} />
      <TextButton label="Sign out" onPress={() => void signOutSession()} />
      <FailureNote kind="test.setValue" />
      <FailureNote kind="test.addItem" />
    </View>
  );
}
mount(App);
