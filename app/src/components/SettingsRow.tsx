import { type JSX, Text, View } from "nsh";
import { FailureNote } from "./FailureNote";
import { Spinner } from "./Spinner";

/** One setting: label (and a muted line under it) then its control, wrapping below when they do not fit. */
export function SettingsRow(props: {
  label: string;
  detail?: string;
  control?: JSX.Element;
  children?: JSX.Element;
  first?: boolean;
  /** The row's control is saving and the screen waits for it: the row dims and shows a spinner. */
  loading?: boolean;
  /** Why the control's last save failed, shown under the content; `onDismiss` clears it. */
  error?: string | null;
  onDismiss?: () => void;
  /** Saves again after a failure. */
  onRetry?: () => void;
}) {
  return (
    <View class={`gap-2 px-4 py-3 ${props.first ? "" : "border-t border-border"} ${props.loading ? "opacity-60" : ""}`}>
      <View class="min-h-9 flex-row flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <View class="min-w-0 shrink gap-0.5">
          <Text class="text-foreground">{props.label}</Text>
          <If when={props.detail}>{(d) => <Text class="text-sm text-muted-foreground">{d()}</Text>}</If>
        </View>
        <If when={props.control}>
          <View class="max-w-full min-w-0 flex-row items-center gap-2">
            <If when={props.loading}>
              <Spinner />
            </If>
            {props.control}
          </View>
        </If>
      </View>
      {props.children}
      <FailureNote message={props.error} onDismiss={() => props.onDismiss?.()} onRetry={props.onRetry} />
    </View>
  );
}
