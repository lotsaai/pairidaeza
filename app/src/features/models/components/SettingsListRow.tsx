import { type JSX, Text, View } from "nsh";
import { Pressable } from "../../../components/Pressable";
import { Icon } from "../../../components/Icon";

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
    <Pressable
      variant="settingsRow"
      divided={!props.first}
      testID={props.testID}
      accessibilityLabel={props.label}
      disabled={props.disabled}
      onPress={props.onPress}
      class="w-full flex-row items-center gap-2.5"
    >
      {props.leading}
      <Text class="min-w-0 flex-1 truncate text-base text-foreground">{props.label}</Text>
      {props.children}
      <View class="shrink-0">
        <Icon name="chevron-right" size={16} tone="muted-foreground" />
      </View>
    </Pressable>
  );
}
