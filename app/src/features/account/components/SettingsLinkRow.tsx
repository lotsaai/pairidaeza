import { Text, View } from "nsh";
import { Pressable } from "../../../components/Pressable";
import { Icon } from "../../../components/Icon";

export function SettingsLinkRow(props: { label: string; value?: string; onPress: () => void; first?: boolean }) {
  return (
    <Pressable variant="listRow" divided={!props.first} onPress={props.onPress} class="w-full flex-row items-center justify-between gap-4">
      <Text class="text-foreground">{props.label}</Text>
      <View class="flex-row items-center gap-1">
        <If when={props.value}>{(v) => <Text class="text-muted-foreground">{v()}</Text>}</If>
        <Icon name="chevron-right" size={16} tone="muted-foreground" />
      </View>
    </Pressable>
  );
}
