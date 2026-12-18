import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Submenu } from "nsh/base";
import { Icon } from "./Icon";
import type { IconName } from "./icons";
import { menuRowClass } from "./MenuRow";

/** A menu row opening more items: beside the menu on desktops, in place of its items on phones. */
export function SubmenuRow(props: { icon: IconName; label: string; children: JSX.Element }) {
  return (
    <Submenu
      offset={4}
      trigger={
        <View class={menuRowClass}>
          <Icon name={props.icon} size={16} tone="muted-foreground" />
          <Text class="flex-1 text-sm text-popover-foreground">{props.label}</Text>
          <Icon name="chevron-right" size={14} tone="muted-foreground" />
        </View>
      }
      back={
        <View class={menuRowClass}>
          <Icon name="chevron-left" size={16} tone="muted-foreground" />
          <Text class="text-sm font-medium text-popover-foreground">{props.label}</Text>
        </View>
      }
    >
      {props.children}
    </Submenu>
  );
}
