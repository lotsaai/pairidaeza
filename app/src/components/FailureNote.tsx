import { Text, View } from "nsh";
import { dismiss, failedOp, failureMessage, type OpRef, retry } from "../lib/ops";
import { TextButton } from "./TextButton";

/** The recoverable error of a failed operation, next to the control that started it. Renders nothing without a failed record. */
export function FailureNote(props: OpRef & { class?: string }) {
  return (
    <If when={failedOp({ kind: props.kind, target: props.target })}>
      {(record) => (
        <View class={`flex-row flex-wrap items-center gap-x-2 gap-y-1 ${props.class ?? ""}`}>
          <Text role="alert" class="shrink text-sm text-destructive">
            {failureMessage(record())}
          </Text>
          <If when={record().retryable}>
            <TextButton label="Try again" variant="ghost" onPress={() => retry(record().id)} />
          </If>
          <TextButton label="Dismiss" variant="ghost" onPress={() => dismiss(record().id)} />
        </View>
      )}
    </If>
  );
}
