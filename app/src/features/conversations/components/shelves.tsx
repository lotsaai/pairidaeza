// Snoozed and Archived: folded lists at the foot of the sidebar that open upward, capped together at 40% of the window.
import { type JSX, Scroll, signal, Text, View, windowSize } from "nsh";
import { Pressable } from "../../../components/Pressable";
import { Disclosure } from "../../../components/Disclosure";
import { AppContextMenu } from "../../../components/AppContextMenu";
import { ChatAvatar } from "./ChatAvatar";

import { MenuRow } from "../../../components/MenuRow";
import { Spinner } from "../../../components/Spinner";
import { TextButton } from "../../../components/TextButton";
import { archivedChats, botsOfChat, type Chat, isChatBusy, setChatArchived, snoozeChat, snoozedChats } from "../state";
import { canDelete, ChatFailureNote, confirmDelete, shownUnderRow, wakeLabel } from "../pages/chatActions";
import { openSpaceChat } from "../sidebar";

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
    <View class={isChatBusy(props.chat.id) ? "opacity-60" : ""}>
      <View class="flex-row items-center gap-1 rounded-(--radius) pe-1 hover:bg-sidebar-accent/60">
        <Pressable
          variant="shelfRow"
          accessibilityLabel={props.chat.title}
          onPress={() => openSpaceChat(props.chat.id)}
          class="min-w-0 flex-1 flex-row items-center gap-2"
        >
          <ChatAvatar bots={botsOfChat(props.chat.id)} size={28} />
          <Text class="flex-1 truncate text-sm text-sidebar-foreground">{props.chat.title}</Text>
          <If when={props.meta}>{(meta) => <Text class="text-xs text-muted-foreground tabular-nums">{meta()}</Text>}</If>
          <If when={isChatBusy(props.chat.id)}>
            <Spinner size={14} />
          </If>
        </Pressable>
        <TextButton
          variant="ghost"
          label={props.action}
          accessibilityLabel={`${props.action} ${props.chat.title}`}
          onPress={props.onAction}
        />
      </View>
      <ChatFailureNote chatId={props.chat.id} class="px-3" />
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
                onAction={() => snoozeChat(chat().id, null).catch(shownUnderRow)}
              />
            )}
          </Each>
        </Shelf>
      </If>
      <If when={archivedChats().length > 0}>
        <Shelf label="Archived" count={archivedChats().length}>
          <Each of={archivedChats()} key={(c) => c.id}>
            {(chat) => (
              <AppContextMenu
                trigger={
                  <ShelfRow chat={chat()} action="Restore" onAction={() => setChatArchived(chat().id, false).catch(shownUnderRow)} />
                }
              >
                <MenuRow icon="archive-restore" label="Restore" onSelect={() => setChatArchived(chat().id, false).catch(shownUnderRow)} />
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
