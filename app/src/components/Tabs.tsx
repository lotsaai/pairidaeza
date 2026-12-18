import type { JSX } from "nsh";
import { Text } from "nsh";
import { Tab as BaseTab, Tabs as BaseTabs } from "nsh/base";

/** A row of `Tab`s over a line, the selected one underlined. `class` places it. */
export function Tabs(props: { label?: string; class?: string; children: JSX.Element }) {
  return (
    <BaseTabs
      accessibilityLabel={props.label}
      class={`flex-row gap-1 border-b border-border px-3 ${props.class ?? ""}`}
      indicatorClass="bottom-0 h-[2px] bg-foreground"
    >
      {props.children}
    </BaseTabs>
  );
}

/** One tab of `Tabs`, saying `label`. */
export function Tab(props: { label: string; selected: boolean; onPress: () => void; testID?: string }) {
  return (
    <BaseTab selected={props.selected} onPress={props.onPress} testID={props.testID} class="group px-3 py-2.5">
      <Text class="text-sm text-muted-foreground group-selected:font-medium group-selected:text-foreground">{props.label}</Text>
    </BaseTab>
  );
}
