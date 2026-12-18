import { split, Text, View } from "nsh";
import { Command, type CommandEntry, type CommandProps } from "nsh/base";

export type { CommandItem, CommandRef } from "nsh/base";

export function CommandMenu(props: CommandProps & { emptyLabel: string; detail?: (id: string) => string | undefined }) {
  const [own, rest] = split(props, ["emptyLabel", "detail"]);
  return (
    <Command
      {...rest}
      renderItem={
        own.detail
          ? (entry: CommandEntry) => (
              <View class="min-w-0 gap-0.5">
                <Text class="truncate text-sm text-popover-foreground">{entry.label}</Text>
                <If when={own.detail?.(entry.id)}>{(detail) => <Text class="truncate text-xs text-muted-foreground">{detail()}</Text>}</If>
              </View>
            )
          : rest.renderItem
      }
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
