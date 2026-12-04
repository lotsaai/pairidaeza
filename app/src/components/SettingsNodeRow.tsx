import { type JSX, View } from "nsh";

/** A settings row whose label is content, not a line of text (rakazo's `SettingsRow` with a node label): label then control, detail below. */
export function SettingsNodeRow(props: { label: JSX.Element; control?: JSX.Element; children?: JSX.Element; first?: boolean }) {
  return (
    <View class={`px-4 py-3 ${props.first ? "" : "border-t border-border"}`}>
      <View class="min-h-9 flex-row flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <View class="min-w-0 shrink">{props.label}</View>
        <If when={props.control}>
          <View class="max-w-full min-w-0 flex-row items-center gap-2">{props.control}</View>
        </If>
      </View>
      {props.children}
    </View>
  );
}
