import { type JSX, Text, View } from "nsh";
import { isBusy, type OpRef } from "../../ops";
import { FailureNote } from "../ui/FailureNote";
import { Spinner } from "../ui/Spinner";

/** One setting: label (and a muted line under it) then its control, wrapping below when they do not fit. */
export function SettingsRow(props: {
  label: string;
  detail?: string;
  control?: JSX.Element;
  children?: JSX.Element;
  first?: boolean;
  /** The operation the row's control starts: the row dims and shows a spinner while a pessimistic one is pending, and shows its failure under the content. */
  op?: OpRef;
}) {
  return (
    <View class={`gap-2 px-4 py-3 ${props.first ? "" : "border-t border-border"} ${isBusy(props.op) ? "opacity-60" : ""}`}>
      <View class="min-h-9 flex-row flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <View class="min-w-0 shrink gap-0.5">
          <Text class="text-foreground">{props.label}</Text>
          <If when={props.detail}>{(d) => <Text class="text-sm text-muted-foreground">{d()}</Text>}</If>
        </View>
        <If when={props.control}>
          <View class="max-w-full min-w-0 flex-row items-center gap-2">
            <If when={isBusy(props.op)}>
              <Spinner />
            </If>
            {props.control}
          </View>
        </If>
      </View>
      {props.children}
      <If when={props.op}>{(op) => <FailureNote kind={op().kind} target={op().target} />}</If>
    </View>
  );
}
