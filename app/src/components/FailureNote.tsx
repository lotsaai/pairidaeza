import { Text, View } from "nsh";
import { RequestError } from "../lib/auth";
import { TextButton } from "./TextButton";
/** The line a control shows under itself when its save failed. */
export function failureText<T>(error: T): string {
  if (!(error instanceof RequestError)) return "Couldn't save. Try again.";
  switch (error.code) {
    case "network":
      return "Couldn't save. Check your connection and try again.";
    case "conflict":
      return "This changed on another device. Try again.";
    case "unauthorized":
      return "Authentication failed. Try again.";
    default:
      return error.status === 422 ? "Connect a model in Settings to chat." : "Couldn't save. Try again.";
  }
}

/** The recoverable error of a failed action, next to the control that started it. Renders nothing without a message. */
export function FailureNote(props: {
  /** What went wrong; nothing shows while it is null. */
  message: string | null | undefined;
  onDismiss: () => void;
  /** Runs the action again; without it there is no Try again. */
  onRetry?: () => void;
  /** The one action that fixes the failure elsewhere, offered before Try again. */
  action?: { label: string; onPress: () => void };
  class?: string;
}) {
  return (
    <If when={props.message}>
      {(message) => (
        <View class={`flex-row flex-wrap items-center gap-x-2 gap-y-1 ${props.class ?? ""}`}>
          <Text role="alert" class="shrink text-sm text-destructive">
            {message()}
          </Text>
          <If when={props.action}>
            {(action) => <TextButton label={action().label} variant="ghost" onPress={() => action().onPress()} />}
          </If>
          <If when={props.onRetry}>{(retry) => <TextButton label="Try again" variant="ghost" onPress={() => retry()()} />}</If>
          <TextButton label="Dismiss" variant="ghost" onPress={props.onDismiss} />
        </View>
      )}
    </If>
  );
}
