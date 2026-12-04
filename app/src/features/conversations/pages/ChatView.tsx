// One chat: its header floating over the transcript, and the composer.
import { computed, type ListRef, List, platform, signal, Text, type ViewRef, View } from "nsh";
import { Button } from "nsh/base";
import { userBubbleColors } from "../../bots";
import { ChatAvatar } from "../components/ChatAvatar";

import { IconButton } from "../../../components/IconButton";
import { nav, wide } from "../../shell";
import { openBotDetails } from "../navigation";
import { botById } from "../../bots";
import { botsOfChat, chatById, transcriptOf } from "../state";
import { currentPreferences } from "../../preferences";
import { Composer } from "../components/composer";
import { Row } from "../components/message";

let detailsButton: ViewRef | undefined;
/** Moves the keyboard focus to the open chat's details button in its header. */
export function focusDetailsButton() {
  detailsButton?.focus();
}

function ChatHeader(props: { chatId: string }) {
  const chat = computed(() => chatById(props.chatId));
  return (
    <View class="absolute inset-x-0 top-0 flex-row items-center gap-2 px-3 py-[13px]" style={{ pointerEvents: "box-none" }}>
      <View class="flex-1 flex-row">
        <If when={!wide()}>
          <IconButton icon="chevron-left" label="Back" floating onPress={() => nav.pop()} />
        </If>
      </View>
      <Button
        ref={(node: ViewRef) => (detailsButton = node)}
        accessibilityLabel={`${chat()?.title ?? ""} details`}
        onPress={() => {
          const current = chat();
          if (current) openBotDetails(current.botIds[0]);
        }}
        class="flex-row items-center gap-2 rounded-full bg-card py-1 ps-1 pe-3.5 hover:bg-accent active:bg-accent"
      >
        <ChatAvatar bots={botsOfChat(props.chatId)} size={26} />
        <Text class="font-medium text-foreground">{chat()?.title}</Text>
      </Button>
      <View class="flex-1" />
    </View>
  );
}

export function ChatView(props: { chatId: string }) {
  let list: ListRef | undefined;
  const atEnd = signal(true);
  const chat = computed(() => chatById(props.chatId));
  const group = computed(() => (chat()?.botIds.length ?? 0) > 1);
  // A one-bot chat's user messages wear the bot's color; a group's stay neutral.
  const bubble = computed(() => {
    const current = chat();
    const bot = current?.botIds.length === 1 ? botById(current.botIds[0]) : undefined;
    return bot ? userBubbleColors(bot.color) : undefined;
  });
  const shown = () => transcriptOf(props.chatId).filter((m) => m.kind !== "tool" || currentPreferences().showToolActivity);
  return (
    <View class="flex-1 bg-background" style={{ paddingBottom: platform.os === "ios" ? "env(keyboard-inset-height)" : 0 }}>
      <View class="flex-1">
        <List
          testID="chat-messages"
          ref={(node: ListRef) => (list = node)}
          each={shown()}
          keyExtractor={(m) => m.id}
          estimatedItemSize={96}
          initialScrollAtEnd
          maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 40 }}
          onScroll={(e) => atEnd.set(e.offset.y + e.size.height >= e.contentSize.height - 40)}
          class="flex-1"
          contentClass={`pt-20 pb-6 ${wide() ? "px-7" : "px-4"}`}
        >
          {(message) => <Row chatId={props.chatId} message={message()} group={group()} bubble={bubble()} />}
        </List>
        <ChatHeader chatId={props.chatId} />
        <If when={!atEnd()}>
          <View class="absolute inset-x-0 bottom-3 items-center" style={{ pointerEvents: "box-none" }}>
            <IconButton floating icon="arrow-down" label="Jump to latest" onPress={() => list?.scrollToEnd({ animated: true })} />
          </View>
        </If>
      </View>
      <Composer chatId={props.chatId} bubble={bubble()} />
    </View>
  );
}
