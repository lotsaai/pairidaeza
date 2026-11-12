// Snoozed and Archived: folded lists at the foot of the sidebar that open upward, capped together at 40% of the window.
import { type JSX, Scroll, signal, Text, View, windowSize } from "nsh";
import { Button } from "nsh/base";
import { Disclosure } from "../../components/ui/Disclosure";
import { AppContextMenu } from "../../components/ui/AppContextMenu";
import { ChatAvatar } from "../../components/bots/ChatAvatar";
import { FailureNote } from "../../components/ui/FailureNote";

import { MenuRow } from "../../components/ui/MenuRow";
import { Spinner } from "../../components/ui/Spinner";
import { TextButton } from "../../components/ui/TextButton";
import { isBusy } from "../../ops";
import { archivedChats, botsOfChat, type Chat, setChatArchived, snoozeChat, snoozedChats } from "../../store";
import { canDelete, chatOpKinds, confirmDelete, deleteOpKinds, wakeLabel } from "../chatActions";
import { openSpaceChat } from "./state";

function Shelf(props: { label: string; count: number; children: JSX.Element }) {
  const open = signal(false);
  return (
    <Disclosure variant="section" label={props.label} detail={String(props.count)} open={open()} onToggle={() => open.update((o) => !o)}>
      <View class="gap-0.5">{props.children}</View>
    </Disclosure>
  );
}

/** A chat on a shelf: opens on press, with its one action always visible. */
function ShelfRow(props: { chat: Chat; meta?: string; action: string; onAction: () => void }) {
  return (
    <View class={isBusy({ kind: [...deleteOpKinds, "chat.clearHistory"], target: props.chat.id }) ? "opacity-60" : ""}>
      <View class="flex-row items-center gap-1 rounded-(--radius) pe-1 hover:bg-sidebar-accent/60">
        <Button
          accessibilityLabel={props.chat.title}
          onPress={() => openSpaceChat(props.chat.id)}
          class="min-w-0 flex-1 flex-row items-center gap-2 rounded-(--radius) px-3 py-1.5"
        >
          <ChatAvatar bots={botsOfChat(props.chat.id)} size={28} />
          <Text class="flex-1 truncate text-sm text-sidebar-foreground">{props.chat.title}</Text>
          <If when={props.meta}>{(meta) => <Text class="text-xs text-muted-foreground tabular-nums">{meta()}</Text>}</If>
          <If when={isBusy({ kind: [...deleteOpKinds, "chat.clearHistory"], target: props.chat.id })}>
            <Spinner size={14} />
          </If>
        </Button>
        <TextButton
          variant="ghost"
          label={props.action}
          accessibilityLabel={`${props.action} ${props.chat.title}`}
          onPress={props.onAction}
        />
      </View>
      <FailureNote kind={chatOpKinds} target={props.chat.id} class="px-3" />
    </View>
  );
}

export function Shelves() {
  return (
    <Scroll class="shrink-0 grow-0" style={{ maxHeight: windowSize().height * 0.4 }} contentClass="px-2">
      <If when={snoozedChats().length > 0}>
        <Shelf label="Snoozed" count={snoozedChats().length}>
          <Each of={snoozedChats()} key={(c) => c.id}>
            {(chat) => (
              <ShelfRow
                chat={chat()}
                meta={wakeLabel(new Date(chat().snoozedUntil ?? 0))}
                action="Unsnooze"
                onAction={() => void snoozeChat(chat().id, null)}
              />
            )}
          </Each>
        </Shelf>
      </If>
      <If when={archivedChats().length > 0}>
        <Shelf label="Archived" count={archivedChats().length}>
          <Each of={archivedChats()} key={(c) => c.id}>
            {(chat) => (
              <AppContextMenu trigger={<ShelfRow chat={chat()} action="Restore" onAction={() => void setChatArchived(chat().id, false)} />}>
                <MenuRow icon="archive-restore" label="Restore" onSelect={() => void setChatArchived(chat().id, false)} />
                <If when={canDelete(chat().id)}>
                  <MenuRow icon="trash" label="Delete…" destructive onSelect={() => void confirmDelete(chat().id)} />
                </If>
              </AppContextMenu>
            )}
          </Each>
        </Shelf>
      </If>
    </Scroll>
  );
}
