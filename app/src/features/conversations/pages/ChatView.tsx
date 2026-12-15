// One chat: its header floating over the transcript, and the composer.
import { computed, effect, type ListRef, List, platform, reduceMotion, signal, Text, untracked, type ViewRef, View } from "nsh";
import { Button } from "nsh/base";
import { userBubbleColors } from "../../bots";
import { ChatAvatar } from "../components/ChatAvatar";

import { FailureNote } from "../../../components/FailureNote";
import { IconButton } from "../../../components/IconButton";
import { Spinner } from "../../../components/Spinner";
import {
  dismissFailedRun,
  dismissLoad,
  failedRunOf,
  followTranscript,
  loadOf,
  loadOlder,
  messagesOf,
  openTranscript,
  retryRun,
} from "../../../lib/transcripts";
import { nav, wide } from "../../shell";
import { messageTargetOf, messageTargetShown, openBotDetails, openBotModel } from "../navigation";
import { botById } from "../../bots";
import { botsOfChat, chatById } from "../state";
import { currentPreferences } from "../../preferences";
import { openSettings } from "../../settings";
import { Composer } from "../components/composer";
import { Row } from "../components/message";
import { buildRows } from "../transcript";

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

/** Above the first message: a spinner while an earlier page is read, and a note when reading one failed. */
function Earlier(props: { chatId: string }) {
  return (
    <View class="items-center pb-2">
      <If when={loadOf(props.chatId) === "older"}>
        <Spinner />
      </If>
      <FailureNote
        message={loadOf(props.chatId) === "olderFailed" ? "Couldn't load earlier messages. Try again." : null}
        onDismiss={() => dismissLoad(props.chatId)}
        onRetry={() => void loadOlder(props.chatId).catch(() => {})}
      />
    </View>
  );
}

/** Where the messages will be while the newest page is read, and a note when reading it failed. */
function Loading(props: { chatId: string }) {
  return (
    <View class="items-center py-6">
      <If when={loadOf(props.chatId) === "loading"}>
        <Spinner />
      </If>
      <FailureNote
        message={loadOf(props.chatId) === "failed" ? "Couldn't load messages. Try again." : null}
        onDismiss={() => dismissLoad(props.chatId)}
        onRetry={() => void openTranscript(props.chatId).catch(() => {})}
      />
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
  // An open chat reads its newest page and follows its events, so bots' replies show as they are written; it stops when the chat closes.
  effect(() => {
    const id = props.chatId;
    return untracked(() => followTranscript(id));
  });
  const failedRun = computed(() => failedRunOf(props.chatId));
  const showTools = () => currentPreferences().showToolActivity;
  const rows = computed(() => buildRows(messagesOf(props.chatId), showTools()));
  // Opened at a message (a routine's run): once its row is held, the list brings it to the middle of the view.
  effect(() => {
    const target = messageTargetOf(props.chatId);
    const index = target ? rows().findIndex((row) => row.id === target) : -1;
    if (index < 0) return;
    untracked(() => {
      list?.scrollToIndex({ index, animated: !reduceMotion(), viewPosition: 0.5 });
      messageTargetShown();
    });
  });
  return (
    <View class="flex-1 bg-background" style={{ paddingBottom: platform.os === "ios" ? "env(keyboard-inset-height)" : 0 }}>
      <View class="flex-1">
        <List
          testID="chat-messages"
          ref={(node: ListRef) => (list = node)}
          each={rows()}
          keyExtractor={(row) => row.id}
          estimatedItemSize={96}
          initialScrollAtEnd
          maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 40 }}
          keyboardShouldPersistTaps="handled"
          onLoadMoreAtStart={() => void loadOlder(props.chatId).catch(() => {})}
          header={<Earlier chatId={props.chatId} />}
          empty={<Loading chatId={props.chatId} />}
          onScroll={(e) => atEnd.set(e.offset.y + e.size.height >= e.contentSize.height - 40)}
          class="flex-1"
          contentClass={`pt-20 pb-6 ${wide() ? "px-7" : "px-4"}`}
        >
          {(row) => <Row chatId={props.chatId} row={row()} group={group()} showTools={showTools()} bubble={bubble()} />}
        </List>
        <ChatHeader chatId={props.chatId} />
        <If when={!atEnd()}>
          <View class="absolute inset-x-0 bottom-3 items-center" style={{ pointerEvents: "box-none" }}>
            <IconButton floating icon="arrow-down" label="Jump to latest" onPress={() => list?.scrollToEnd({ animated: true })} />
          </View>
        </If>
      </View>
      <FailureNote
        class={wide() ? "px-7 pb-2" : "px-4 pb-2"}
        message={failedRun()?.error?.summary}
        // The one action that fixes the run: another model for the bot that ran it, or the model
        // connections, to connect one or replace a rejected key.
        action={(() => {
          const run = failedRun();
          const recovery = run?.error?.recovery;
          if (!run || !recovery) return undefined;
          return recovery === "model"
            ? { label: "Choose a model", onPress: () => openBotModel(run.botId) }
            : { label: run.error?.kind === "auth" ? "Replace key" : "Connect a model", onPress: () => openSettings("models") };
        })()}
        onDismiss={() => dismissFailedRun(props.chatId)}
        onRetry={
          failedRun()?.error?.retryable
            ? () => {
                const run = failedRun();
                if (run) void retryRun(props.chatId, run.id).catch(() => {});
              }
            : undefined
        }
      />
      <Composer chatId={props.chatId} bubble={bubble()} />
    </View>
  );
}
