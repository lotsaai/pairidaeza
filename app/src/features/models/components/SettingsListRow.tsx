import { type JSX, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "../../../components/Icon";

/** One row of a settings list that opens its own page: what leads it, the label, what follows it, then a chevron. */
export function SettingsListRow(props: {
  label: string;
  disabled?: boolean;
  onPress: () => void;
  first?: boolean;
  testID?: string;
  leading?: JSX.Element;
  children?: JSX.Element;
}) {
  return (
    <Button
      testID={props.testID}
      accessibilityLabel={props.label}
      disabled={props.disabled}
      onPress={props.onPress}
      class={`min-h-[52px] w-full flex-row items-center gap-2.5 py-2 ps-3 pe-3 hover:bg-accent/50 disabled:opacity-40 ${props.first ? "" : "border-t border-border"}`}
    >
      {props.leading}
      <Text class="min-w-0 flex-1 truncate text-base text-foreground">{props.label}</Text>
      {props.children}
      <View class="shrink-0">
        <Icon name="chevron-right" size={16} tone="muted-foreground" />
      </View>
    </Button>
  );
}
