// The chat list: a space's Pinned, sections and Chats as foldable groups of rows, or the 72pt rail of tiles. Bot rows drag and reorder.
import { type Accessor, type Bounds, computed, keymap, List, PanResponder, platform, signal, Text, View } from "nsh";
import { AlertDialog } from "../../../components/AlertDialog";
import { Tooltip } from "../../../components/Tooltip";
import { AppContextMenu } from "../../../components/AppContextMenu";
import { AppMenu } from "../../../components/AppMenu";
import { ChatAvatar } from "./ChatAvatar";
import { FailureNote } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { MenuRow } from "../../../components/MenuRow";
import { Spinner } from "../../../components/Spinner";
import { failureText } from "../../../components/FailureNote";
import { formatRosterTime } from "../../../lib/relativeTime";
import { nameSection, openChatId } from "../navigation";
import { sidebarDensity } from "../../preferences";
import { sidebarRail, wide } from "../../shell";
import { openSpaceSettings } from "../../spaces";
import {
  allSections,
  botsOfChat,
  type Chat,
  chatById,
  deleteSection,
  hasWoken,
  isChatBusy,
  joinGroup,
  latestRun,
  listedChats,
  reorderChat,
  setChatSection,
} from "../state";
import { allSpaces, deleteSpace, setCurrentSpace, spaceById } from "../../spaces";
import { GROUP_MEMBER_MAX } from "../../bots";
import { ChatActions, ChatFailureNote, shownUnderRow } from "../pages/chatActions";
import {
  type DropAction,
  type DropSource,
  type DropTarget,
  resolveDrop,
  rowAt,
  type SidebarGroup,
  sidebarGroups,
  WORK_LINE,
} from "../sidebar-logic";
import { activityMode, draggedId, dropKey, focusedRowId, isOpen, openSpaceChat, query, toggle } from "../sidebar";

type Row = { kind: "header"; id: string; group: SidebarGroup } | { kind: "chat"; id: string; chat: Chat; group: SidebarGroup };

/** The rows a roster shows: its groups (search narrowed, folded ones without chats) and, on the rail, the tiles a line separates. */
function rosterRows() {
  // The rail has no search; otherwise the search text narrows chats.
  const needle = computed(() => (sidebarRail() || activityMode() ? "" : query().trim().toLowerCase()));
  const groups = computed(() => sidebarGroups({ spaces: allSpaces(), chats: listedChats(), sections: allSections(), query: needle() }));
  const rows = computed<Row[]>(() => {
    const rail = sidebarRail();
    return groups().flatMap((group): Row[] => {
      const chats = rail || isOpen(group.key) ? group.chats.map((chat) => ({ kind: "chat" as const, id: chat.id, chat, group })) : [];
      return rail ? chats : [{ kind: "header", id: `h:${group.key}`, group }, ...chats];
    });
  });
  // The list's items are row ids, so a change to a chat's data keeps its rows (and what the list measured of them); the same ids keep the same array.
  const rowIds = computed(() => rows().map((r) => r.id), {
    equals: (a, b) => a.length === b.length && a.every((id, i) => id === b[i]),
  });
  const rowById = computed(() => new Map(rows().map((r) => [r.id, r])));
  // The first tile of every group after the first: the rail separates groups with a line.
  const separatedIds = computed(() => {
    const ids = new Set<string>();
    if (!sidebarRail()) return ids;
    let seen = false;
    for (const g of groups()) {
      if (g.chats.length === 0) continue;
      if (seen) ids.add(g.chats[0].id);
      seen = true;
    }
    return ids;
  });
  return { rows, rowIds, rowById, separatedIds };
}

const isBot = (chat: Chat) => chat.botIds.length === 1;

/** Moves a bot row one place within its group, none past the ends. */
function moveRow(list: readonly Row[], id: string, step: -1 | 1) {
  const row = list.find((r) => r.id === id);
  if (row?.kind !== "chat" || !isBot(row.chat)) return;
  const ids = row.group.chats.filter(isBot).map((c) => c.id);
  const target = ids[ids.indexOf(id) + step];
  if (target) reorderChat(id, target).catch(shownUnderRow);
}

// Rows report their height so a drag can tell which row it ends over; unseen rows count as typical ones.
// Read only while a drag runs, so the measurements need not be reactive.
const heights = new Map<string, number>();
const measure = (id: string) => (e: { bounds: Bounds }) => void heights.set(id, e.bounds.size.height);
const heightOf = (row: Row) =>
  heights.get(row.id) ?? (row.kind === "header" ? 36 : sidebarRail() ? 48 : sidebarDensity() === "compact" ? 44 : 64);

function dropTarget(row: Row): DropTarget | null {
  if (row.kind === "header") {
    const { kind, spaceId, sectionId } = row.group;
    return kind === "section" || kind === "chats" ? { kind: "section", spaceId, sectionId } : null;
  }
  const { chat, group } = row;
  return isBot(chat)
    ? { kind: "bot", id: chat.id, spaceId: chat.spaceId, pinned: !!chat.pinned, sectionId: group.sectionId }
    : { kind: "group", id: chat.id, spaceId: chat.spaceId, memberIds: chat.botIds };
}

/** Where a bot row dragged `dy` points would land, and what dropping there does. */
function dropAt(list: readonly Row[], id: string, dy: number): { key: string; action: DropAction; source: DropSource } | null {
  const from = list.findIndex((r) => r.id === id);
  const source = list[from];
  if (source?.kind !== "chat") return null;
  const over = list[rowAt(list.map(heightOf), from, dy)];
  const target = dropTarget(over);
  const dragged = {
    id,
    botId: source.chat.botIds[0],
    spaceId: source.chat.spaceId,
    pinned: !!source.chat.pinned,
    sectionId: source.group.sectionId,
  };
  const action = target && resolveDrop(dragged, target, GROUP_MEMBER_MAX);
  return action ? { key: over.id, action, source: dragged } : null;
}

function drop(list: readonly Row[], id: string, dy: number) {
  const hit = dropAt(list, id, dy);
  if (!hit) return;
  const { action, source } = hit;
  if (action.action === "reorder") reorderChat(id, action.targetId).catch(shownUnderRow);
  else if (action.action === "move") setChatSection(id, action.sectionId).catch(shownUnderRow);
  else joinGroup(action.groupId, source.botId).catch(shownUnderRow);
}

const headerDeletes = signal<ReadonlySet<string>>(new Set());
const headerFailures = signal<Readonly<Record<string, string>>>({});
const dismissHeaderFailure = (key: string) =>
  headerFailures.update((all) => Object.fromEntries(Object.entries(all).filter(([other]) => other !== key)));

const markHeaderDeleting = (key: string, on: boolean) =>
  headerDeletes.update((keys) => (on ? new Set([...keys, key]) : new Set([...keys].filter((other) => other !== key))));

async function deleteSpaceFromHeader(id: string) {
  const key = `space:${id}`;
  markHeaderDeleting(key, true);
  dismissHeaderFailure(key);
  try {
    await deleteSpace(id);
  } catch (error) {
    headerFailures.update((all) => ({ ...all, [key]: failureText(error) }));
  } finally {
    markHeaderDeleting(key, false);
  }
}

async function deleteSectionFromHeader(id: string) {
  const key = `section:${id}`;
  markHeaderDeleting(key, true);
  dismissHeaderFailure(key);
  try {
    await deleteSection(id);
  } catch (error) {
    headerFailures.update((all) => ({ ...all, [key]: failureText(error) }));
  } finally {
    markHeaderDeleting(key, false);
  }
}

async function confirmDeleteSpace(id: string) {
  const { action } = await AlertDialog.show({
    title: `Delete "${spaceById(id)?.name}"?`,
    description: "Its bots, groups and chats go too. This can't be undone.",
    actions: [
      { label: "Cancel", role: "cancel", id: "cancel" },
      { label: "Delete space", role: "destructive", id: "delete" },
    ],
  });
  if (action === "delete") await deleteSpaceFromHeader(id);
}

function SpaceActions(props: { spaceId: string; name: string }) {
  return (
    <AppMenu
      align="end"
      trigger={
        <View
          role="button"
          accessibilityLabel={`Actions for ${props.name}`}
          class="mt-2 size-7 items-center justify-center rounded-full hover:bg-sidebar-accent/60"
        >
          <Icon name="more-horizontal" size={16} tone="muted-foreground" />
        </View>
      }
    >
      <MenuRow icon="settings" label="Settings" onSelect={() => openSpaceSettings(props.spaceId)} />
      <If when={!spaceById(props.spaceId)?.isDefault}>
        <MenuRow icon="trash" label="Delete space" destructive onSelect={() => void confirmDeleteSpace(props.spaceId)} />
      </If>
    </AppMenu>
  );
}

/** A group's title: the space (with its lock or users icon) over the muted section name once there are several spaces. */
function HeaderTitle(props: { group: SidebarGroup }) {
  const toggleButton = () => (
    <View
      role="button"
      accessibilityLabel={
        props.group.kind === "empty"
          ? `Open ${props.group.title}`
          : props.group.subtitle
            ? `${props.group.title}, ${props.group.subtitle}`
            : props.group.title
      }
      accessibilityState={props.group.kind === "empty" ? {} : { expanded: isOpen(props.group.key) }}
      onPress={() => (props.group.kind === "empty" ? setCurrentSpace(props.group.spaceId) : toggle(props.group.key))}
      class="min-w-0 flex-1 flex-row items-center gap-1.5 rounded-(--radius) px-3 pt-3 pb-1 hover:bg-sidebar-accent/60"
    >
      <If when={props.group.showLock}>
        <Icon name={props.group.shared ? "users" : "lock"} size={12} tone="muted-foreground" />
      </If>
      <View class="min-w-0 flex-1">
        <Text role="header" class="truncate text-xs font-medium text-muted-foreground">
          {props.group.title}
        </Text>
        <If when={props.group.subtitle}>{(subtitle) => <Text class="truncate text-xs text-muted-foreground">{subtitle()}</Text>}</If>
      </View>
      <If when={props.group.kind !== "empty"}>
        <Icon name={isOpen(props.group.key) ? "chevron-down" : "chevron-right"} size={14} tone="muted-foreground" />
      </If>
    </View>
  );
  return (
    <If when={props.group.kind === "section" ? props.group.sectionId : null} else={toggleButton()}>
      {(id) => (
        <AppContextMenu trigger={toggleButton()}>
          <MenuRow
            icon="pencil"
            label="Rename section…"
            onSelect={() => nameSection({ id: id() }, props.group.subtitle ?? props.group.title)}
          />
          <MenuRow
            icon="trash"
            label="Delete section"
            destructive
            loading={headerDeletes().has(`section:${id()}`)}
            onSelect={() => void deleteSectionFromHeader(id())}
          />
        </AppContextMenu>
      )}
    </If>
  );
}

/** The section a group header names, if any. */
const sectionOf = (g: SidebarGroup) => (g.kind === "section" ? g.sectionId : null);

/** A delete of the header's space or section is pending: its header dims. */
function headerDeleting(g: SidebarGroup) {
  const section = sectionOf(g);
  return headerDeletes().has(`space:${g.spaceId}`) || (section ? headerDeletes().has(`section:${section}`) : false);
}

function HeaderFailure(props: { failureKey: string }) {
  return <FailureNote message={headerFailures()[props.failureKey]} onDismiss={() => dismissHeaderFailure(props.failureKey)} class="px-3" />;
}

function RosterHeader(props: { group: SidebarGroup }) {
  const id = () => `h:${props.group.key}`;
  return (
    <View
      onLayout={(e) => measure(id())(e)}
      class={`rounded-(--radius) ${headerDeleting(props.group) ? "opacity-60" : ""}`}
      classList={{ "bg-sidebar-accent": dropKey() === id() }}
    >
      <View class="flex-row items-center">
        <HeaderTitle group={props.group} />
        <If when={props.group.firstOfSpace}>
          <SpaceActions spaceId={props.group.spaceId} name={props.group.spaceName} />
        </If>
      </View>
      <If when={props.group.firstOfSpace}>
        <HeaderFailure failureKey={`space:${props.group.spaceId}`} />
      </If>
      <If when={sectionOf(props.group)}>{(section) => <HeaderFailure failureKey={`section:${section()}`} />}</If>
    </View>
  );
}

function ChatRow(props: { chatId: string; rows: Accessor<Row[]>; separated: boolean }) {
  const chat = computed(() => chatById(props.chatId));
  const status = computed(() => latestRun(props.chatId)?.status);
  const workLine = computed(() => {
    const s = status();
    return s ? WORK_LINE[s] : undefined;
  });
  const compact = computed(() => sidebarDensity() === "compact");
  const failed = computed(() => status() === "failed");
  const unread = computed(() => !!chat()?.unread);
  const highlighted = computed(() => (wide() && openChatId() === props.chatId) || dropKey() === props.chatId);
  const woke = () => {
    const c = chat();
    return !!c && hasWoken(c);
  };
  const rowClass = () =>
    `hover:bg-sidebar-accent/60 active:bg-sidebar-accent focus:bg-sidebar-accent/60 selected:bg-sidebar-accent ${
      sidebarRail()
        ? "mx-auto size-12 items-center justify-center rounded-xl"
        : compact()
          ? "min-h-11 flex-row items-center gap-2 rounded-(--radius) px-3 py-1.5"
          : "flex-row items-center gap-3 rounded-(--radius) px-3 py-2.5"
    }`;

  // A bot row follows the pointer on desktops; touch screens keep the drag for scrolling.
  const pan = PanResponder.create({
    onMoveShouldSetPanResponder: (_e, g) => {
      const c = chat();
      return platform.desktop && c !== undefined && isBot(c) && Math.abs(g.dy) > 8 && Math.abs(g.dy) > Math.abs(g.dx);
    },
    onPanResponderGrant: () => draggedId.set(props.chatId),
    onPanResponderMove: (_e, g) => dropKey.set(dropAt(props.rows(), props.chatId, g.dy)?.key ?? null),
    onPanResponderRelease: (_e, g) => {
      drop(props.rows(), props.chatId, g.dy);
      draggedId.set(null);
      dropKey.set(null);
    },
    onPanResponderTerminate: () => {
      draggedId.set(null);
      dropKey.set(null);
    },
  });

  const deleting = () => isChatBusy(props.chatId);
  return (
    <View
      onLayout={(e) => measure(props.chatId)(e)}
      class={`${props.separated ? "mt-2 border-t border-sidebar-border pt-2" : ""} ${deleting() ? "opacity-60" : ""}`}
    >
      <AppContextMenu
        trigger={
          <View
            role="button"
            accessibilityLabel={chat()?.title}
            accessibilityState={{ selected: wide() && openChatId() === props.chatId }}
            onPress={() => openSpaceChat(props.chatId)}
            onFocus={() => focusedRowId.set(props.chatId)}
            onBlur={() => focusedRowId.update((id) => (id === props.chatId ? null : id))}
            {...pan.panHandlers}
            class={rowClass()}
            classList={{ "bg-sidebar-accent": dropKey() === props.chatId }}
            style={{ opacity: draggedId() === props.chatId ? 0.55 : 1 }}
            tooltip={
              sidebarRail() ? (
                <Tooltip placement="right" label={workLine() ? `${chat()?.title}: ${workLine()}` : (chat()?.title ?? "")} />
              ) : undefined
            }
          >
            <If
              when={!sidebarRail()}
              else={
                <View>
                  <ChatAvatar bots={botsOfChat(props.chatId)} size={40} />
                  <If when={unread()}>
                    <View
                      class="absolute -right-0.5 top-0 size-2.5 rounded-full border-2 border-sidebar bg-unread"
                      accessibilityLabel="Unread"
                    />
                  </If>
                  <If when={failed()}>
                    <View
                      class="absolute -right-0.5 bottom-0 size-2.5 rounded-full border-2 border-sidebar bg-destructive"
                      accessibilityLabel="Error"
                    />
                  </If>
                </View>
              }
            >
              <ChatAvatar bots={botsOfChat(props.chatId)} size={compact() ? 28 : 40} />
              <View class="min-w-0 flex-1 gap-0.5">
                <View class="flex-row items-center gap-2">
                  <Text
                    class={`flex-1 truncate ${highlighted() ? "text-sidebar-accent-foreground" : "text-sidebar-foreground"} ${unread() ? "font-semibold" : "font-medium"}`}
                  >
                    {chat()?.title}
                  </Text>
                  <If
                    when={woke()}
                    else={
                      <If when={!compact()}>
                        <Text class={`text-xs ${highlighted() ? "text-sidebar-accent-foreground" : "text-muted-foreground"}`}>
                          {formatRosterTime(chat()?.time ?? "")}
                        </Text>
                      </If>
                    }
                  >
                    <Text class={`text-xs font-medium ${highlighted() ? "text-sidebar-accent-foreground" : "text-foreground"}`}>Woke</Text>
                  </If>
                  <If when={deleting()}>
                    <Spinner size={14} />
                  </If>
                  <If when={compact() && unread()}>
                    <View class="size-2 rounded-full bg-unread" accessibilityLabel="Unread" />
                  </If>
                </View>
                <If when={compact() ? workLine() : (workLine() ?? chat()?.preview)}>
                  {(line) => (
                    <View class="flex-row items-center gap-2">
                      <Text
                        class={`flex-1 truncate text-sm ${highlighted() ? "text-sidebar-accent-foreground" : failed() ? "text-destructive" : "text-muted-foreground"}`}
                      >
                        {line()}
                      </Text>
                      <If when={!compact() && unread()}>
                        <View class="size-2 rounded-full bg-unread" accessibilityLabel="Unread" />
                      </If>
                    </View>
                  )}
                </If>
              </View>
            </If>
          </View>
        }
      >
        <ChatActions chatId={props.chatId} />
      </AppContextMenu>
      <If when={!sidebarRail()}>
        <ChatFailureNote chatId={props.chatId} class="px-3 pb-1" />
      </If>
    </View>
  );
}

export function Roster() {
  const { rows, rowIds, rowById, separatedIds } = rosterRows();
  // Alt+Up and Alt+Down move the focused bot row (else the open chat's) within its group.
  keymap.bind(
    {
      "alt+up": () => moveRow(rows(), focusedRowId() ?? openChatId() ?? "", -1),
      "alt+down": () => moveRow(rows(), focusedRowId() ?? openChatId() ?? "", 1),
    },
    { when: "notEditing", repeat: true },
  );
  return (
    <List
      testID="chat-list"
      each={rowIds()}
      keyExtractor={(id) => id}
      estimatedItemSize={64}
      keyboardShouldPersistTaps="handled"
      class="flex-1"
      contentClass={sidebarRail() ? "pb-2" : "px-2 pb-2"}
    >
      {(id) => {
        // A cell is reused for other rows: read the row through the accessor, and rebuild a branch only when the kind changes.
        const row = () => rowById().get(id());
        const header = () => {
          const r = row();
          return r?.kind === "header" ? r : undefined;
        };
        const chatRow = () => {
          const r = row();
          return r?.kind === "chat" ? r : undefined;
        };
        return (
          <>
            <If when={header()}>{(h) => <RosterHeader group={h().group} />}</If>
            <If when={chatRow()}>{(c) => <ChatRow chatId={c().chat.id} rows={rows} separated={separatedIds().has(c().chat.id)} />}</If>
          </>
        );
      }}
    </List>
  );
}
