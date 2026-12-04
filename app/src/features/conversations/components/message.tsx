// One row of a chat's transcript: a message with its speaker, reply line, hover actions and reactions, or a divider.
import { Clipboard, computed, type JSX, platform, type Signal, signal, Text, View } from "nsh";
import { Button, TextView } from "nsh/base";
import { Popover } from "../../../components/Popover";
import { Disclosure } from "../../../components/Disclosure";
import { AppMenu } from "../../../components/AppMenu";
import { BotFace } from "../../bots";
import { FailureNote } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { MenuRow } from "../../../components/MenuRow";
import { TextButton } from "../../../components/TextButton";
import { dismiss, failedOp, retry } from "../../../lib/ops";
import { type Bot } from "../../bots";
import { botById } from "../../bots";
import { deliveryOf, markMessageUnread, type Message, reactToMessage, unreadMarker } from "../state";
import { avatarColor } from "../../bots";
import { AskCard } from "./ask";
import { plainText, replyTo, speakingId, toggleSpeak } from "../composer-state";

/** Colors of the user's messages: the bot's own in a one-bot chat, the neutral ones in a group. */
export interface BubbleColors {
  background: string;
  foreground: string;
}

const REACTIONS = ["👍", "👎", "❤️", "😂", "🎉", "😮"];

/** A flag per message id. A list cell is reused for other messages, so message UI state is keyed by id and never lives in a cell. */
type Flags = Signal<Record<string, boolean>>;

const hovered: Flags = signal({});
const reactOpen: Flags = signal({});
const moreOpen: Flags = signal({});
const copied: Flags = signal({});
const toolOpen: Flags = signal({});

/** Sets or clears one message's flag; nothing is written when it already has that value. */
function setFlag(flags: Flags, id: string, on: boolean) {
  flags.update((current) => {
    if (!!current[id] === on) return current;
    const next = { ...current };
    if (on) next[id] = true;
    else delete next[id];
    return next;
  });
}

/** Reply, React and More beside a message with a mouse (while the pointer is over it); under it on touch. */
function Rail(props: { chatId: string; message: Message; mine: boolean }) {
  const align = computed(() => (props.mine ? "end" : "start"));
  const button = computed(() => `${platform.desktop ? "size-7" : "size-11"} items-center justify-center rounded-md hover:bg-accent`);
  const isCopied = computed(() => !!copied()[props.message.id]);
  const copy = () => {
    const key = props.message.id;
    void Clipboard.writeText(plainText(props.message));
    setFlag(copied, key, true);
    setTimeout(() => setFlag(copied, key, false), 1500);
  };
  return (
    <View
      class={
        platform.desktop
          ? `absolute inset-y-0 justify-center ${props.mine ? "right-full mr-1" : "left-full ml-1"}`
          : `mt-1 w-full ${props.mine ? "items-end" : "items-start"}`
      }
    >
      <View class="flex-row items-center gap-0.5">
        <Popover
          open={!!reactOpen()[props.message.id]}
          onOpenChange={({ open }) => setFlag(reactOpen, props.message.id, open)}
          placement="top"
          align={align()}
          trigger={
            <Button accessibilityLabel="React" class={button()}>
              <Icon name="smile" size={15} tone="muted-foreground" />
            </Button>
          }
        >
          <View class="flex-row">
            <Each of={REACTIONS} key={(emoji) => emoji}>
              {(emoji) => (
                <Button
                  accessibilityLabel={emoji()}
                  onPress={() => {
                    setFlag(reactOpen, props.message.id, false);
                    void reactToMessage(props.chatId, props.message.id, emoji());
                  }}
                  class="size-11 items-center justify-center rounded-xl hover:bg-accent"
                >
                  <Text class="text-xl">{emoji()}</Text>
                </Button>
              )}
            </Each>
          </View>
        </Popover>
        <Button accessibilityLabel="Reply" onPress={() => replyTo(props.chatId, props.message)} class={button()}>
          <Icon name="reply" size={15} tone="muted-foreground" />
        </Button>
        <AppMenu
          align={align()}
          onOpenChange={(open) => setFlag(moreOpen, props.message.id, open)}
          trigger={
            <Button accessibilityLabel={isCopied() ? "Copied" : "More"} class={button()}>
              <Icon name={isCopied() ? "check" : "ellipsis"} size={15} tone="muted-foreground" />
            </Button>
          }
        >
          <MenuRow icon="reply" label="Reply" onSelect={() => replyTo(props.chatId, props.message)} />
          <If when={unreadMarker(props.chatId) !== props.message.id}>
            <MenuRow
              icon="message-square-dot"
              label="Mark as unread"
              onSelect={() => void markMessageUnread(props.chatId, props.message.id)}
            />
          </If>
          <MenuRow icon="copy" label="Copy" onSelect={copy} />
        </AppMenu>
      </View>
    </View>
  );
}

/** A message's box: the width bubbles stop at, and its actions. */
function Frame(props: { chatId: string; message: Message; mine?: boolean; card?: boolean; children: JSX.Element }) {
  // Each Frame reruns this cheap lookup when any message's flag changes, but only a change of this message's result reaches its bindings.
  const shown = computed(() => {
    const id = props.message.id;
    // A message that was not sent is a row of its own (Retry, Delete): it takes no reaction, reply or unread mark.
    if (deliveryOf(id) === "failed") return false;
    return !platform.desktop || !!hovered()[id] || !!reactOpen()[id] || !!moreOpen()[id] || !!copied()[id];
  });
  return (
    <View testID={`message-${props.message.id}`} class={`w-full flex-row ${props.mine ? "justify-end" : "justify-start"}`}>
      {/* Bubbles stop at 39rem, or at most 84% / 88% of the column, whichever is less; cards at 36rem. */}
      <View class={`flex-row ${props.card ? "w-full max-w-xl" : props.mine ? "max-w-[84%] justify-end" : "max-w-[88%]"}`}>
        <View
          onMouseEnter={() => setFlag(hovered, props.message.id, true)}
          onMouseLeave={() => setFlag(hovered, props.message.id, false)}
          class={props.card ? "w-full" : "max-w-[39rem]"}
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

/** The bot a group chat's message is from. */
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

/** Who a reply quotes, above the message. */
function ReplyLine(props: { author: string; text: string; mine: boolean }) {
  return (
    <View class={`flex-row ${props.mine ? "justify-end" : ""}`}>
      <Text class="mb-1 max-w-full truncate text-xs text-muted-foreground">{`↩ ${props.author}: ${props.text.slice(0, 120)}`}</Text>
    </View>
  );
}

function Reactions(props: { reactions: Record<string, number>; mine: boolean }) {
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

/** Marks where the messages the user marked as unread begin. */
function UnreadDivider() {
  return (
    <View class="flex-row items-center gap-2.5 pt-3.5 pb-2">
      <View class="h-px flex-1 bg-unread opacity-50" />
      <Text class="text-xs font-semibold tracking-wide text-unread uppercase">New</Text>
      <View class="h-px flex-1 bg-unread opacity-50" />
    </View>
  );
}

/** A run of tool calls, folded to one line; each one expands on its own. */
function ToolActivity(props: { id: string; label: string }) {
  const open = computed(() => !!toolOpen()[props.id]);
  return (
    <View class="self-start ps-1">
      <Disclosure label="Done" detail="1 tool" open={open()} onToggle={() => setFlag(toolOpen, props.id, !open())}>
        <View class="ms-[7px] mt-0.5 border-s border-border ps-3">
          <View class="flex-row items-center gap-2">
            <Text class="text-xs text-success">✓</Text>
            <Text class="min-w-0 flex-1 text-sm text-muted-foreground">{props.label}</Text>
          </View>
        </View>
      </Disclosure>
    </View>
  );
}

function Speak(props: { message: Message }) {
  const speaking = computed(() => speakingId() === props.message.id);
  return (
    <Button
      accessibilityLabel={speaking() ? "Stop speaking" : "Speak this reply"}
      onPress={() => toggleSpeak(props.message)}
      class="mt-2 self-start rounded-md py-0.5"
    >
      <Text class="text-xs text-muted-foreground hover:text-foreground">{speaking() ? "Stop" : "Speak"}</Text>
    </Button>
  );
}

/** Where the user's message is, from the ledger: on its way, or not sent with Retry (the same message again) and Delete. Nothing once it is saved. */
function Delivery(props: { id: string }) {
  const failed = () => failedOp({ kind: "message.send", target: props.id });
  return (
    <If when={deliveryOf(props.id) !== "sent"}>
      <View class="mt-1 flex-row items-center justify-end gap-2">
        <If
          when={failed()}
          else={
            <Text accessibilityState={{ busy: true }} class="text-xs text-muted-foreground">
              Sending…
            </Text>
          }
        >
          {(record) => (
            <>
              <Text role="alert" class="text-xs text-destructive">
                Not sent.
              </Text>
              <TextButton label="Retry" variant="ghost" onPress={() => retry(record().id)} />
              <TextButton label="Delete" variant="ghost" onPress={() => dismiss(record().id)} />
            </>
          )}
        </If>
      </View>
    </If>
  );
}

type Kind<K extends Message["kind"]> = Extract<Message, { kind: K }>;

const isKind = <K extends Message["kind"]>(message: Message, kind: K): message is Kind<K> => message.kind === kind;

/** A transcript row. A list cell is reused for other messages, so every read of `props.message` sits in JSX or a closure, and a branch is rebuilt only when the message's kind changes. */
export function Row(props: { chatId: string; message: Message; group: boolean; bubble?: BubbleColors }) {
  const mine = computed(() => props.message.kind === "user");
  const ofKind = <K extends Message["kind"]>(kind: K) => (isKind(props.message, kind) ? props.message : undefined);
  const speaker = () =>
    props.group && (props.message.kind === "bot" || props.message.kind === "ask") ? botById(props.message.botId) : undefined;
  const chatMessage = () => (props.message.kind !== "date" && props.message.kind !== "tool" ? props.message : undefined);
  return (
    <View class="items-center py-1">
      <View class="w-full max-w-[60rem]">
        <If when={ofKind("date")}>
          {(d) => (
            <Text role="header" class="my-3 select-none self-center text-xs text-muted-foreground">
              {d().label}
            </Text>
          )}
        </If>
        <If when={ofKind("tool")}>{(t) => <ToolActivity id={t().id} label={t().label} />}</If>
        <If when={chatMessage()}>
          <>
            <If when={unreadMarker(props.chatId) === props.message.id}>
              <UnreadDivider />
            </If>
            <If when={speaker()}>{(bot) => <Speaker bot={bot()} />}</If>
            <If when={ofKind("user")?.reply}>{(reply) => <ReplyLine author={reply().author} text={reply().text} mine />}</If>
            <Frame chatId={props.chatId} message={props.message} mine={mine()} card={props.message.kind === "ask"}>
              <If when={ofKind("user")}>
                {(u) => (
                  <View
                    class="rounded-2xl bg-chat-user px-[18px] py-3"
                    style={props.bubble ? { backgroundColor: props.bubble.background } : undefined}
                  >
                    <Text class="text-chat-user-foreground" style={props.bubble ? { color: props.bubble.foreground } : undefined}>
                      {u().text}
                    </Text>
                  </View>
                )}
              </If>
              <If when={ofKind("bot")}>
                {(b) => (
                  <View class="rounded-2xl bg-muted px-[18px] py-3">
                    <TextView markdown={b().markdown} selectable class="text-foreground" />
                    <Speak message={props.message} />
                  </View>
                )}
              </If>
              <If when={ofKind("ask")}>{(a) => <AskCard chatId={props.chatId} message={a()} />}</If>
            </Frame>
            <If when={ofKind("user")}>{(u) => <Delivery id={u().id} />}</If>
            <If when={props.message.reactions}>{(reactions) => <Reactions reactions={reactions()} mine={mine()} />}</If>
            <FailureNote kind={["message.react", "message.markUnread"]} target={props.message.id} class="mt-1" />
          </>
        </If>
      </View>
    </View>
  );
}
