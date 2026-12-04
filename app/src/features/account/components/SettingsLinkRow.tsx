import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "../../../components/Icon";

/** A settings row that opens a sub-page: its label, then an optional muted value and a chevron (rakazo's `settingsLinkClassName` row). */
export function SettingsLinkRow(props: { label: string; value?: string; onPress: () => void; first?: boolean }) {
  return (
    <Button
      onPress={props.onPress}
      class={`min-h-15 w-full flex-row items-center justify-between gap-4 px-4 py-3 hover:bg-accent active:bg-accent ${props.first ? "" : "border-t border-border"}`}
    >
      <Text class="text-foreground">{props.label}</Text>
      <View class="flex-row items-center gap-1">
        <If when={props.value}>{(v) => <Text class="text-muted-foreground">{v()}</Text>}</If>
        <Icon name="chevron-right" size={16} tone="muted-foreground" />
      </View>
    </Button>
  );
}
