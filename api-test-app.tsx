import "./answer-gate";
import { mount, Text, View } from "nsh";
import { boot, bootStage, defineNamespace } from "./api";
import { signOutSession } from "./auth";
import { FailureNote } from "./components/ui/FailureNote";
import { TextButton } from "./components/ui/TextButton";
import { anyPending } from "./ops";

const test = defineNamespace("test", { value: "", items: [] as string[] });
const value = test.field("value");
const items = test.field("items");

// An assignment: the latest text wins, so the queue holds at most one unsent change.
const setValue = (next: string) =>
  void test.run({
    kind: "test.setValue",
    mode: "optimistic",
    fields: ["value"],
    coalesce: "test.setValue",
    apply: (state) => (state.value === next ? state : { ...state, value: next }),
  });

// Idempotent, so a retry after a lost answer adds nothing twice.
const addItem = () =>
  void test.run({
    kind: "test.addItem",
    mode: "pessimistic",
    retryable: true,
    fields: ["items"],
    apply: (state) => (state.items.includes("added") ? state : { ...state, items: [...state.items, "added"] }),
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
