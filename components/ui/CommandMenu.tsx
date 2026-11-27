import { split, Text, View } from "nsh";
import { Command, type CommandProps } from "nsh/base";

/** A search line over a list of commands the keys move through, in the app's popup look; `emptyLabel` shows when nothing matches. */
export function CommandMenu(props: CommandProps & { emptyLabel: string }) {
  const [own, rest] = split(props, ["emptyLabel"]);
  return (
    <Command
      {...rest}
      searchBarClass="min-h-11 flex-row items-center gap-2 border-b border-border px-3 py-2"
      searchClass="min-w-0 flex-1 text-left text-popover-foreground placeholder:text-muted-foreground"
      listClass="max-h-80 p-1"
      itemClass="group rounded-md px-2.5 py-1.5 text-sm text-popover-foreground focus:bg-accent"
      groupClass="px-2.5 pt-2 pb-1 text-xs text-muted-foreground"
      separatorClass="my-1 h-px bg-border"
      empty={
        <View class="p-4">
          <Text class="text-center text-sm text-muted-foreground">{own.emptyLabel}</Text>
        </View>
      }
    />
  );
}
