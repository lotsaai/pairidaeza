import { Text, View } from "nsh";
import { Icon } from "./Icon";

export function SuccessPop(props: { label: string }) {
  return (
    <View class="flex-row items-center gap-2">
      <View class="size-6 items-center justify-center rounded-full bg-success">
        <Icon name="check" size={12} tone="background" />
      </View>
      <Text class="text-[13px] font-medium text-foreground">{props.label}</Text>
    </View>
  );
}
