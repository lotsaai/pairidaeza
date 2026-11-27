import { type JSX, Text, View } from "nsh";
import { IconButton } from "../ui/IconButton";

/** A settings sub-page's header: the way back, then its title (and a muted line), and one action for the page at its end. */
export function SettingsPageHeader(props: {
  title: string;
  subtitle?: string;
  leading?: JSX.Element;
  trailing?: JSX.Element;
  onBack: () => void;
}) {
  return (
    <View class="flex-row items-center gap-3">
      <View class="-ms-2">
        <IconButton icon="arrow-left" label="Back" onPress={props.onBack} />
      </View>
      {props.leading}
      <View class="min-w-0 shrink">
        <Text role="header" class="truncate text-base font-medium text-foreground">
          {props.title}
        </Text>
        <If when={props.subtitle}>{(s) => <Text class="text-sm text-muted-foreground">{s()}</Text>}</If>
      </View>
      <If when={props.trailing}>
        <View class="ms-auto shrink-0">{props.trailing}</View>
      </If>
    </View>
  );
}
