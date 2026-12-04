// The + menu: New bot, New group chat, New private space, then every bot of the space to open.
import { platform, Scroll, signal, Text, View } from "nsh";
import { Button, type CommandItem } from "nsh/base";
import { CommandMenu } from "../../../components/CommandMenu";
import { Popover } from "../../../components/Popover";
import { Tooltip } from "../../../components/Tooltip";
import { Input } from "../../../components/Input";
import { BotFace } from "../../bots";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import type { IconName } from "../../../components/icons";

import { newBotOpen } from "../../bots";
import type { Bot } from "../../bots";
import { botsInSpace } from "../state";
import { currentSpaceId } from "../../spaces";
import { newSpaceOpen } from "../../spaces";
import { openNewGroup } from "../navigation";
import { openSpaceChat } from "../sidebar";

const open = signal(false);
const text = signal("");

/** A row and what choosing it does: a create action, or a bot of the space to open. */
interface Row {
  item: CommandItem;
  icon?: IconName;
  bot?: Bot;
  /** Explains the row while it is highlighted. */
  hint?: string;
  choose(): void;
}

const rows = (): Row[] => {
  const needle = text().trim().toLowerCase();
  // New bot stays while the text is part of its name, or every word is.
  const showNewBot = !needle || "new bot".includes(needle) || needle.split(/\s+/u).every((part) => "new bot".includes(part));
  return [
    ...(showNewBot
      ? [{ item: { id: "new-bot", label: "New bot", group: "create" }, icon: "plus" as const, choose: () => newBotOpen.set(true) }]
      : []),
    { item: { id: "new-group", label: "New group chat", group: "create" }, icon: "users", choose: openNewGroup },
    {
      item: { id: "new-space", label: "New private space", group: "create" },
      icon: "lock",
      hint: "Private workspace with its own bots and groups.",
      choose: () => newSpaceOpen.set(true),
    },
    ...botsInSpace(currentSpaceId())
      .filter((bot) => !needle || bot.name.toLowerCase().includes(needle))
      .map((bot) => ({ item: { id: `bot:${bot.id}`, label: bot.name, group: "bots" }, bot, choose: () => openSpaceChat(bot.id) })),
  ];
};

function choose(row: Row | undefined) {
  open.set(false);
  text.set("");
  row?.choose();
}
const rowOf = (id: string) => rows().find((row) => row.item.id === id);

/** Shown on the row when it is highlighted; pressing it explains without choosing the row. */
function RowHint(props: { label: string }) {
  return (
    <View
      accessibilityLabel={props.label}
      onPress={() => {}}
      tooltip={<Tooltip placement="right" label={props.label} />}
      class="rounded p-1 opacity-0 group-focus:opacity-100"
    >
      <Icon name="info" size={14} tone="muted-foreground" />
    </View>
  );
}

function PickerRow(props: { row: Row }) {
  return (
    <View class="flex-row items-center gap-2">
      <View class="size-[22px] items-center justify-center">
        <If when={props.row.icon} else={<If when={props.row.bot}>{(bot) => <BotFace bot={bot()} size={22} />}</If>}>
          {(icon) => <Icon name={icon()} size={16} />}
        </If>
      </View>
      <Text class="min-w-0 flex-1 truncate text-sm text-popover-foreground">{props.row.item.label}</Text>
      <If when={props.row.hint}>{(hint) => <RowHint label={hint()} />}</If>
    </View>
  );
}

// Command does not expose its internal Scroll's keyboard tap policy.
function TouchPicker() {
  return (
    <View testID="bot-create-picker">
      <View class="min-h-10 flex-row items-center gap-2 border-b border-border px-3 py-2">
        <Text class="shrink-0 text-sm text-muted-foreground">To:</Text>
        <Input
          value={text()}
          onChange={({ value }) => text.set(value)}
          onSubmit={() => {
            const first = rows().at(0);
            if (first) choose(first);
          }}
          autoFocus
          placeholder="Search"
          accessibilityLabel="Create or open a bot"
          variant="menu"
          class="min-w-0 flex-1 text-left"
        />
      </View>
      <Scroll keyboardShouldPersistTaps="handled" class="h-80" contentClass="p-1">
        <Each of={rows()} key={(row) => row.item.id}>
          {(row) => (
            <Button
              accessibilityLabel={row().item.label}
              onPress={() => choose(row())}
              class="group min-h-11 justify-center rounded-md px-2.5 py-1.5 text-sm text-popover-foreground active:bg-accent focus:bg-accent"
            >
              <PickerRow row={row()} />
            </Button>
          )}
        </Each>
      </Scroll>
    </View>
  );
}

export function CreateMenu() {
  return (
    <Popover
      open={open()}
      onOpenChange={({ open: next }) => {
        open.set(next);
        if (!next) text.set("");
      }}
      placement="right"
      align="start"
      flush
      popupClass="w-80"
      trigger={<IconButton icon="plus" label="Create" selected={open()} />}
    >
      <If when={platform.desktop} else={<TouchPicker />}>
        <CommandMenu
          testID="bot-create-picker"
          items={rows().map((row) => row.item)}
          query={text()}
          onQueryChange={({ query }) => text.set(query)}
          filterable={false}
          autoFocus
          placeholder="Search"
          accessibilityLabel="Create or open a bot"
          // "To:" inline before the field, left-aligned.
          searchPrefix={<Text class="shrink-0 text-sm text-muted-foreground">To:</Text>}
          onSelect={({ id }) => choose(rowOf(id))}
          onCancel={() => open.set(false)}
          renderGroup={() => <View />}
          renderItem={(item) => <If when={rowOf(item.id)}>{(row) => <PickerRow row={row()} />}</If>}
          emptyLabel="No bots match"
        />
      </If>
    </Popover>
  );
}
