import { Clipboard, computed, type JSX, locale, platform, type Signal, signal, Text, View } from "nsh";
import { Pressable } from "../../../components/Pressable";
import { RichText } from "../../../components/RichText";
import { Popover } from "../../../components/Popover";
import { Disclosure } from "../../../components/Disclosure";
import { AppMenu } from "../../../components/AppMenu";
import { BotFace } from "../../bots";
import { FailureNote } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { MenuRow } from "../../../components/MenuRow";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { isLive } from "../../../lib/transcripts";
import { type Bot } from "../../bots";
import { botById } from "../../bots";
import { wide } from "../../shell";
import {
  deliveryOf,
  discardUnsent,
  dismissMessageFailure,
  isMine,
  markMessageUnread,
  messageFailure,
  type MessageBlock,
  reactToMessage,
  speakerName,
  resendMessage,
  type ThreadMessage,
  unreadMarker,
} from "../state";
import { avatarColor } from "../../bots";
import { AskCard } from "./ask";
import { replyTo, speakingId, toggleSpeak } from "../composer-state";
import {
  dividerLabel,
  isDrawn,
  quoteOf,
  type Reactions as ReactionCounts,
  REACTIONS,
  type Row as TranscriptRow,
  spokenText,
} from "../transcript";

export interface BubbleColors {
  background: string;
  foreground: string;
}

type Flags = Signal<Record<string, boolean>>;

const hovered: Flags = signal({});
const reactOpen: Flags = signal({});
const moreOpen: Flags = signal({});
const copied: Flags = signal({});
const toolOpen: Flags = signal({});
const beside = () => platform.desktop && wide();

function setFlag(flags: Flags, id: string, on: boolean) {
  flags.update((current) => {
    if (!!current[id] === on) return current;
    const next = { ...current };
    if (on) next[id] = true;
    else delete next[id];
    return next;
  });
}

function Rail(props: { chatId: string; message: ThreadMessage; mine: boolean }) {
  const align = computed(() => (props.mine ? "end" : "start"));
  const isCopied = computed(() => !!copied()[props.message.id]);
  const local = computed(() => isLive(props.chatId, props.message.id));
  const copy = () => {
    const key = props.message.id;
    void Clipboard.writeText(spokenText(props.message));
    setFlag(copied, key, true);
    setTimeout(() => setFlag(copied, key, false), 1500);
  };
  return (
    <View
      onMouseEnter={() => setFlag(hovered, props.message.id, true)}
      onMouseLeave={() => setFlag(hovered, props.message.id, false)}
      class={
        beside()
          ? `absolute inset-y-0 justify-center ${props.mine ? "right-full pr-1" : "left-full pl-1"}`
          : `mt-1 w-full ${props.mine ? "items-end" : "items-start"}`
      }
    >
      <View class="flex-row items-center gap-0.5">
        <If when={!local()}>
          <Popover
            open={!!reactOpen()[props.message.id]}
            onOpenChange={({ open }) => setFlag(reactOpen, props.message.id, open)}
            placement="top"
            align={align()}
            trigger={
              <Pressable variant="messageAction" accessibilityLabel="React" class="items-center justify-center">
                <Icon name="smile" size={15} tone="muted-foreground" />
              </Pressable>
            }
          >
            <View class="flex-row">
              <Each of={REACTIONS} key={(emoji) => emoji}>
                {(emoji) => (
                  <Pressable
                    variant="emoji"
                    accessibilityLabel={emoji()}
                    onPress={() => {
                      setFlag(reactOpen, props.message.id, false);
                      void reactToMessage(props.chatId, props.message.id, emoji()).catch(() => {});
                    }}
                    class="items-center justify-center"
                  >
                    <Text class="text-xl">{emoji()}</Text>
                  </Pressable>
                )}
              </Each>
            </View>
          </Popover>
        </If>
        <If when={!local()}>
          <Pressable
            variant="messageAction"
            accessibilityLabel="Reply"
            onPress={() => replyTo(props.chatId, props.message)}
            class="items-center justify-center"
          >
            <Icon name="reply" size={15} tone="muted-foreground" />
          </Pressable>
        </If>
        <AppMenu
          align={align()}
          onOpenChange={(open) => setFlag(moreOpen, props.message.id, open)}
          trigger={
            <Pressable variant="messageAction" accessibilityLabel={isCopied() ? "Copied" : "More"} class="items-center justify-center">
              <Icon name={isCopied() ? "check" : "ellipsis"} size={15} tone="muted-foreground" />
            </Pressable>
          }
        >
          <If when={!local()}>
            <MenuRow icon="reply" label="Reply" onSelect={() => replyTo(props.chatId, props.message)} />
            <If when={unreadMarker(props.chatId) !== props.message.id}>
              <MenuRow
                icon="message-square-dot"
                label="Mark as unread"
                onSelect={() => void markMessageUnread(props.chatId, props.message.id).catch(() => {})}
              />
            </If>
          </If>
          <MenuRow icon="copy" label="Copy" onSelect={copy} />
        </AppMenu>
      </View>
    </View>
  );
}

function Frame(props: { chatId: string; message: ThreadMessage; mine?: boolean; card?: boolean; children: JSX.Element }) {
  const shown = computed(() => {
    const id = props.message.id;
    if (deliveryOf(id) !== "sent") return false;
    return !beside() || !!hovered()[id] || !!reactOpen()[id] || !!moreOpen()[id] || !!copied()[id];
  });
  return (
    <View testID={`message-${props.message.id}`} role="group" class={`w-full flex-row ${props.mine ? "justify-end" : "justify-start"}`}>
      <View
        testID={props.message.role === "bot" && !isLive(props.chatId, props.message.id) ? "bot-reply" : undefined}
        class={`flex-row ${props.card ? "w-full max-w-xl" : props.mine ? "max-w-[84%] justify-end" : "max-w-[88%]"}`}
      >
        <View
          onMouseEnter={() => setFlag(hovered, props.message.id, true)}
          onMouseLeave={() => setFlag(hovered, props.message.id, false)}
          class={props.card ? "w-full" : "min-w-0 max-w-[39rem] shrink"}
        >
          {props.children}
          <If when={shown()}>
            <Rail chatId={props.chatId} message={props.message} mine={!!props.mine} />
          </If>
        </View>
      </View>
    </View>
  );
}

function Speaker(props: { bot: Bot }) {
  return (
    <View class="mb-1.5 flex-row items-center gap-2">
      <BotFace bot={props.bot} size={22} />
      <Text class="text-sm font-semibold" style={{ color: avatarColor(props.bot.color) }}>
        {props.bot.name}
      </Text>
    </View>
  );
}

function ReplyLine(props: { author: string; text: string; mine: boolean }) {
  return (
    <View class={`flex-row ${props.mine ? "justify-end" : ""}`}>
      <Text class="mb-1 max-w-full truncate text-xs text-muted-foreground">{`↩ ${props.author}: ${quoteOf(props.text).slice(0, 120)}`}</Text>
    </View>
  );
}

function Reactions(props: { reactions: ReactionCounts; mine: boolean }) {
  return (
    <View class={`mt-1 flex-row flex-wrap gap-1 ${props.mine ? "justify-end" : ""}`}>
      <Each of={Object.entries(props.reactions)} key={([emoji]) => emoji}>
        {(entry) => (
          <View class="rounded-full border border-border bg-muted px-2 py-0.5">
            <Text class="text-xs text-foreground">{`${entry()[0]}${entry()[1] > 1 ? ` ${entry()[1]}` : ""}`}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

function UnreadDivider() {
  return (
    <View class="flex-row items-center gap-2.5 pt-3.5 pb-2">
      <View class="h-px flex-1 bg-unread opacity-50" />
      <Text class="text-xs font-semibold tracking-wide text-unread uppercase">New</Text>
      <View class="h-px flex-1 bg-unread opacity-50" />
    </View>
  );
}

type Of<K extends MessageBlock["kind"]> = Extract<MessageBlock, { kind: K }>;

const isKind = <K extends MessageBlock["kind"]>(block: MessageBlock, kind: K): block is Of<K> => block.kind === kind;

function StepsActivity(props: { id: string; block: Of<"steps"> }) {
  const open = computed(() => !!toolOpen()[props.id]);
  const calls = () => props.block.steps.reduce((sum, step) => sum + step.count, 0);
  return (
    <View class="self-start ps-1">
      <Disclosure
        label="Done"
        detail={`${calls()} ${calls() === 1 ? "tool" : "tools"}`}
        open={open()}
        onToggle={() => setFlag(toolOpen, props.id, !open())}
      >
        <View class="ms-[7px] mt-0.5 gap-1 border-s border-border ps-3">
          <Each of={props.block.steps} key="index">
            {(step) => (
              <View class="flex-row items-center gap-2">
                <Text class="text-xs text-success">✓</Text>
                <Text class="min-w-0 flex-1 text-sm text-muted-foreground">
                  {step().count > 1 ? `${step().label} ×${step().count}` : step().label}
                </Text>
              </View>
            )}
          </Each>
        </View>
      </Disclosure>
    </View>
  );
}

function Speak(props: { message: ThreadMessage }) {
  const speaking = computed(() => speakingId() === props.message.id);
  return (
    <Pressable
      variant="caption"
      accessibilityLabel={speaking() ? "Stop speaking" : "Speak this reply"}
      onPress={() => toggleSpeak(props.message)}
      class="mt-2 self-start"
    >
      <Text class="text-xs text-muted-foreground hover:text-foreground">{speaking() ? "Stop" : "Speak"}</Text>
    </Pressable>
  );
}

function Delivery(props: { chatId: string; id: string }) {
  return (
    <View>
      <If when={deliveryOf(props.id) !== "sent"}>
        <View class="mt-1 flex-row items-center justify-end gap-2">
          <If
            when={deliveryOf(props.id) === "failed"}
            else={
              <Text accessibilityState={{ busy: true }} class="text-xs text-muted-foreground">
                Sending…
              </Text>
            }
          >
            <Text role="alert" class="text-xs text-destructive">
              Not sent.
            </Text>
            <TextButton label="Retry" variant="ghost" onPress={() => void resendMessage(props.chatId, props.id).catch(() => {})} />
            <TextButton label="Delete" variant="ghost" onPress={() => discardUnsent(props.chatId, props.id)} />
          </If>
        </View>
      </If>
    </View>
  );
}

function TextBubble(props: { message: ThreadMessage; text: string; mine: boolean; bubble?: BubbleColors }) {
  return (
    <If
      when={props.mine}
      else={
        <View class="rounded-2xl bg-muted px-[18px] py-3">
          <If when={props.message.role === "bot"} else={<Text class="text-foreground">{props.text}</Text>}>
            <>
              <RichText markdown={props.text} selectable />
              <Speak message={props.message} />
            </>
          </If>
        </View>
      }
    >
      <View class="rounded-2xl bg-chat-user px-[18px] py-3" style={props.bubble ? { backgroundColor: props.bubble.background } : undefined}>
        <Text class="text-chat-user-foreground" style={props.bubble ? { color: props.bubble.foreground } : undefined}>
          {props.text}
        </Text>
      </View>
    </If>
  );
}

function Blocks(props: { chatId: string; message: ThreadMessage; mine: boolean; showTools: boolean; bubble?: BubbleColors }) {
  return (
    <View class="gap-1.5">
      <Each of={props.message.blocks.filter((block) => isDrawn(block, props.showTools))} key="index">
        {(block, index) => {
          const ofKind = <K extends MessageBlock["kind"]>(kind: K) => {
            const current = block();
            return isKind(current, kind) ? current : undefined;
          };
          return (
            <>
              <If when={ofKind("text")}>
                {(t) => <TextBubble message={props.message} text={t().text} mine={props.mine} bubble={props.bubble} />}
              </If>
              <If when={ofKind("ask")}>{(a) => <AskCard chatId={props.chatId} message={props.message} block={a()} />}</If>
              <If when={ofKind("steps")}>{(s) => <StepsActivity id={`${props.message.id}:${index()}`} block={s()} />}</If>
              <If when={ofKind("progress")}>{(p) => <Text class="text-sm text-muted-foreground">{p().text}</Text>}</If>
              <If when={ofKind("meta")}>{(m) => <Text class="self-center text-xs text-muted-foreground">{m().text}</Text>}</If>
            </>
          );
        }}
      </Each>
    </View>
  );
}

function Entry(props: {
  chatId: string;
  message: ThreadMessage;
  reactions: ReactionCounts | undefined;
  group: boolean;
  showTools: boolean;
  bubble?: BubbleColors;
}) {
  const mine = computed(() => isMine(props.message));
  const speaker = () => (props.group && props.message.role === "bot" && props.message.botId ? botById(props.message.botId) : undefined);
  const person = () => (props.message.role === "user" && !mine() ? props.message.author?.name : undefined);
  const card = () => props.message.blocks.some((block) => block.kind === "ask");
  return (
    <>
      <If when={unreadMarker(props.chatId) === props.message.id}>
        <UnreadDivider />
      </If>
      <If when={speaker()}>{(bot) => <Speaker bot={bot()} />}</If>
      <If when={person()}>{(name) => <Text class="mb-1.5 text-sm font-semibold text-muted-foreground">{name()}</Text>}</If>
      <If when={props.message.replyPreview}>{(reply) => <ReplyLine author={speakerName(reply())} text={reply().text} mine={mine()} />}</If>
      <Frame chatId={props.chatId} message={props.message} mine={mine()} card={card()}>
        <Blocks chatId={props.chatId} message={props.message} mine={mine()} showTools={props.showTools} bubble={props.bubble} />
      </Frame>
      <If when={props.message.role === "user"}>
        <Delivery chatId={props.chatId} id={props.message.id} />
      </If>
      <If when={props.reactions}>{(reactions) => <Reactions reactions={reactions()} mine={mine()} />}</If>
      <FailureNote
        message={messageFailure(props.message.id) ? failureText(messageFailure(props.message.id)?.error) : null}
        onDismiss={() => dismissMessageFailure(props.message.id)}
        onRetry={() => {
          const failure = messageFailure(props.message.id);
          if (!failure) return;
          if ("react" in failure.action) void reactToMessage(props.chatId, props.message.id, failure.action.react).catch(() => {});
          else void markMessageUnread(props.chatId, props.message.id).catch(() => {});
        }}
        class="mt-1"
      />
    </>
  );
}

export function Row(props: { chatId: string; row: TranscriptRow; group: boolean; showTools: boolean; bubble?: BubbleColors }) {
  const divider = () => (props.row.kind === "date" ? props.row : undefined);
  const entry = () => (props.row.kind === "message" ? props.row : undefined);
  return (
    <View class="items-center py-1">
      <View class="w-full max-w-[60rem]">
        <If when={divider()}>
          {(d) => (
            <Text role="header" class="my-3 select-none self-center text-xs text-muted-foreground">
              {dividerLabel(d().at, locale())}
            </Text>
          )}
        </If>
        <If when={entry()}>
          {(e) => (
            <Entry
              chatId={props.chatId}
              message={e().message}
              reactions={e().reactions}
              group={props.group}
              showTools={props.showTools}
              bubble={props.bubble}
            />
          )}
        </If>
      </View>
    </View>
  );
}
