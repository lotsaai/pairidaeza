// What can be done to a chat: its row's context menu.
import { AlertDialog } from "nsh/base";
import { MenuDivider } from "../../../components/MenuDivider";
import { MenuRow } from "../../../components/MenuRow";
import { SubmenuRow } from "../components/SubmenuRow";
import { archiveChat, nameSection, snoozeAndLeave } from "../navigation";
import {
  chatFailure,
  dismissChatFailure,
  allSections,
  chatById,
  clearHistory,
  deleteChat,
  isChatBusy,
  isSnoozed,
  setChatPinned,
  setChatSection,
  setChatUnread,
  snoozeChat,
} from "../state";
import { botById } from "../../bots";
import { FailureNote } from "../../../components/FailureNote";
import { failureText } from "../../../components/FailureNote";

// A chat change, clear or delete that fails shows under the chat's row (`ChatFailureNote`); the menu moves on.
export const shownUnderRow = () => {};

/** Why a chat's last change failed, under its row. */
export function ChatFailureNote(props: { chatId: string; class?: string }) {
  return (
    <FailureNote
      message={chatFailure(props.chatId) ? failureText(chatFailure(props.chatId)) : null}
      onDismiss={() => dismissChatFailure(props.chatId)}
      class={props.class}
    />
  );
}

const HOUR = 60 * 60 * 1000;

/** When each snooze wakes, in the device's time zone: mornings at 9, next week on Monday. */
const snoozePresets = [
  { label: "1 hour", wake: (now: Date) => new Date(now.getTime() + HOUR) },
  { label: "3 hours", wake: (now: Date) => new Date(now.getTime() + 3 * HOUR) },
  { label: "Tomorrow", wake: (now: Date) => morning(now, 1) },
  { label: "Next week", wake: (now: Date) => morning(now, (8 - now.getDay()) % 7 || 7) },
];

function morning(now: Date, days: number) {
  const wake = new Date(now);
  wake.setHours(9, 0, 0, 0);
  wake.setDate(wake.getDate() + days);
  return wake;
}

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** A wake time: the clock today, with the weekday within a week, else with the date. */
export function wakeLabel(wake: Date, now = new Date()) {
  const clock = `${wake.getHours() % 12 || 12}:${String(wake.getMinutes()).padStart(2, "0")} ${wake.getHours() < 12 ? "AM" : "PM"}`;
  const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  // Calendar days, so a daylight-saving change doesn't move a wake across the cutoff.
  const days = Math.round((startOfDay(wake) - startOfDay(now)) / (24 * HOUR));
  if (days === 0) return clock;
  if (days < 7) return `${WEEKDAYS[wake.getDay()]} ${clock}`;
  return `${MONTHS[wake.getMonth()]} ${wake.getDate()}, ${clock}`;
}

async function confirmClear(id: string) {
  const { action } = await AlertDialog.show({
    title: `Clear "${chatById(id)?.title}"?`,
    description: "The messages go. The bot keeps its settings, routines and pages.",
    actions: [
      { label: "Cancel", role: "cancel", id: "cancel" },
      { label: "Clear history", role: "destructive", id: "clear" },
    ],
  });
  if (action === "clear") clearHistory(id).catch(shownUnderRow);
}

/** The default bot's own chat cannot be deleted, like the bot. */
export const canDelete = (id: string) => !botById(id)?.isDefault;

/** Deletes a chat; a bot's own chat deletes the bot with everything it made. */
export async function confirmDelete(id: string) {
  const bot = botById(id);
  const { action } = await AlertDialog.show(
    bot
      ? {
          title: `Delete ${bot.name}?`,
          description: "Its conversation, files, and routines will be permanently deleted. Bots it created stay in your list.",
          actions: [
            { label: "Cancel", role: "cancel", id: "cancel" },
            { label: "Delete", role: "destructive", id: "delete" },
          ],
        }
      : {
          title: `Delete "${chatById(id)?.title}"?`,
          description: "Its messages, routines and pages go too. This can't be undone.",
          actions: [
            { label: "Cancel", role: "cancel", id: "cancel" },
            { label: "Delete", role: "destructive", id: "delete" },
          ],
        },
  );
  if (action !== "delete") return;
  deleteChat(id).catch(shownUnderRow);
}

/** The chat's menu items. */
export function ChatActions(props: { chatId: string }) {
  const chat = () => chatById(props.chatId);
  const isChatSnoozed = () => {
    const current = chat();
    return current !== undefined && isSnoozed(current);
  };
  return (
    <>
      <MenuRow
        icon={chat()?.pinned ? "pin-off" : "pin"}
        label={chat()?.pinned ? "Unpin" : "Pin"}
        onSelect={() => setChatPinned(props.chatId, !chat()?.pinned).catch(shownUnderRow)}
      />
      <MenuRow
        icon="message-square-dot"
        label={chat()?.unread ? "Mark as read" : "Mark as unread"}
        onSelect={() => setChatUnread(props.chatId, !chat()?.unread).catch(shownUnderRow)}
      />
      <SubmenuRow icon="folder-input" label="Move to">
        <Each of={allSections()} key={(s) => s.id}>
          {(section) => (
            <MenuRow
              icon={chat()?.sectionId === section().id ? "check" : "folder-input"}
              label={section().name}
              onSelect={() => setChatSection(props.chatId, section().id).catch(shownUnderRow)}
            />
          )}
        </Each>
        <MenuRow
          icon={chat()?.sectionId ? "folder-input" : "check"}
          label="No section"
          onSelect={() => setChatSection(props.chatId, null).catch(shownUnderRow)}
        />
        <MenuDivider />
        <MenuRow icon="plus" label="New section…" onSelect={() => nameSection({ id: null, chatId: props.chatId })} />
      </SubmenuRow>
      <If
        when={isChatSnoozed()}
        else={
          <SubmenuRow icon="alarm-clock" label="Snooze">
            <Each of={snoozePresets} key={(p) => p.label}>
              {(preset) => (
                <MenuRow
                  icon="clock"
                  label={preset().label}
                  detail={wakeLabel(preset().wake(new Date()))}
                  onSelect={() => snoozeAndLeave(props.chatId, preset().wake(new Date()).getTime())}
                />
              )}
            </Each>
          </SubmenuRow>
        }
      >
        <MenuRow icon="alarm-clock" label="Unsnooze" onSelect={() => snoozeChat(props.chatId, null).catch(shownUnderRow)} />
      </If>
      <MenuRow icon="archive" label="Archive" onSelect={() => archiveChat(props.chatId)} />
      <MenuDivider />
      <MenuRow icon="eraser" label="Clear history…" loading={isChatBusy(props.chatId)} onSelect={() => void confirmClear(props.chatId)} />
      <If when={canDelete(props.chatId)}>
        <MenuRow
          icon="trash"
          label="Delete…"
          destructive
          loading={isChatBusy(props.chatId)}
          onSelect={() => void confirmDelete(props.chatId)}
        />
      </If>
    </>
  );
}
