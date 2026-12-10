import { type JSX, Text, View } from "nsh";
import { Spinner } from "../../../components/Spinner";

/** A paired device in Settings > Computer: its name with its status beside it on one line, then its control (rakazo's ComputerDeviceSettings row). */
export function ComputerDeviceRow(props: { name: string; status: string; control: JSX.Element; first?: boolean; loading?: boolean }) {
  return (
    <View class={`gap-2 px-4 py-3 ${props.first ? "" : "border-t border-border"} ${props.loading ? "opacity-60" : ""}`}>
      <View class="min-h-9 flex-row flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <View class="min-w-0 shrink flex-row items-baseline gap-2">
          <Text class="min-w-0 shrink truncate text-foreground">{props.name}</Text>
          <Text class="shrink-0 text-sm text-muted-foreground">{props.status}</Text>
        </View>
        <View class="max-w-full min-w-0 flex-row items-center gap-2">
          <If when={props.loading}>
            <Spinner />
          </If>
          {props.control}
        </View>
      </View>
    </View>
  );
}
