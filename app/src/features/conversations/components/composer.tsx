import { Picker, platform, safeAreaInsets, signal, Text, View } from "nsh";
import { Pressable } from "../../../components/Pressable";
import { SendButton } from "../../../components/SendButton";
import { Input } from "../../../components/Input";
import { AppMenu } from "../../../components/AppMenu";
import { Icon } from "../../../components/Icon";
import { IconButton } from "../../../components/IconButton";
import { MenuRow } from "../../../components/MenuRow";
import { currentPreferences } from "../../preferences";
import { botById } from "../../bots";
import { chatRunning } from "../activity-state";
import { chatById, dismissSendError, sendErrorOf, stopChat } from "../state";
import { openSettings } from "../../settings";
import { ComposerModelPicker } from "./ComposerModelPicker";
import { wide } from "../../shell";
import type { BubbleColors } from "./message";
import { attachmentsOf, draftOf, replyOf, sendDraft, setAttachments, setDraft, setReply } from "../composer-state";

const MODEL_REQUIRED = "Connect a model to start a run.";

export function Composer(props: { chatId: string; bubble?: BubbleColors }) {
  const attachments = () => attachmentsOf(props.chatId);
  const picking = signal(false);
  const pickerError = signal("");
  const attachMenuOpen = signal(false);
  const insets = safeAreaInsets();
  const draft = () => draftOf(props.chatId);
  const canSend = () => draft().trim().length > 0 || attachments().length > 0;
  const working = () => wide() && chatRunning(props.chatId);
  const pickerBot = () => {
    const bots = chatById(props.chatId)?.botIds ?? [];
    return currentPreferences().composerModelPicker && bots.length === 1 ? botById(bots[0] ?? "") : undefined;
  };
  const stopping = signal(false);
  const stopError = signal("");
  const stop = async () => {
    stopping.set(true);
    stopError.set("");
    try {
      await stopChat(props.chatId);
    } catch {
      stopError.set("Failed to stop");
    } finally {
      stopping.set(false);
    }
  };
  const attach = async (source: "files" | "photos") => {
    if (picking()) return;
    picking.set(true);
    pickerError.set("");
    try {
      const picked = source === "photos" ? await Picker.pickImages({ multiple: true }) : await Picker.pickFiles({ multiple: true });
      if (picked.length) {
        setAttachments(props.chatId, [...new Set([...attachments(), ...picked.map((p) => ("name" in p ? p.name : p.file.name))])]);
      }
    } catch {
      pickerError.set("Could not open the file picker. Please try again.");
    } finally {
      picking.set(false);
    }
  };
  const enterSends = () => currentPreferences().sendWithEnter;
  return (
    <View
      class="mx-auto w-full max-w-[60rem] pt-2"
      style={{ paddingBottom: Math.max(insets().bottom, 12), paddingHorizontal: wide() ? 28 : 16 }}
    >
      <If when={replyOf(props.chatId)}>
        {(reply) => (
          <View class="mb-2 flex-row items-center gap-2 rounded-xl border border-border bg-muted px-3 py-1.5">
            <Text class="min-w-0 flex-1 truncate text-sm text-muted-foreground">{`${reply().author}: ${reply().preview.text}`}</Text>
            <IconButton small icon="x" label="Cancel reply" onPress={() => setReply(props.chatId, undefined)} />
          </View>
        )}
      </If>
      <If when={sendErrorOf(props.chatId)}>
        {(error) => (
          <View
            role="alert"
            testID="composer-error"
            class="mb-3 flex-row items-center gap-2 rounded-[14px] border border-destructive/40 bg-destructive/10 px-4 py-2"
          >
            <If when={error() === MODEL_REQUIRED} else={<Text class="min-w-0 flex-1 text-sm text-destructive">{error()}</Text>}>
              <Pressable variant="plain" testID="composer-error-open-models" onPress={() => openSettings("models")} class="min-w-0 flex-1">
                <Text class="text-sm text-destructive underline">{error()}</Text>
              </Pressable>
            </If>
            <IconButton small icon="x" label="Dismiss error" onPress={() => dismissSendError(props.chatId)} />
          </View>
        )}
      </If>
      <View class="gap-1 rounded-[26px] border border-border bg-background py-[9px] ps-3 pe-2.5 dark:bg-card">
        <If when={attachments().length > 0}>
          <View class="flex-row flex-wrap gap-1.5 pb-1">
            <Each of={attachments()} key={(name) => name}>
              {(name) => (
                <View class="flex-row items-center gap-1.5 rounded-full border border-border bg-background py-1 ps-2.5 pe-1">
                  <Icon name="paperclip" size={14} tone="muted-foreground" />
                  <Text class="text-sm text-foreground">{name()}</Text>
                  <IconButton
                    small
                    icon="x"
                    label={`Remove ${name()}`}
                    onPress={() =>
                      setAttachments(
                        props.chatId,
                        attachments().filter((n) => n !== name()),
                      )
                    }
                  />
                </View>
              )}
            </Each>
          </View>
        </If>
        <View class="flex-row items-end gap-3.5">
          <If
            when={!platform.desktop}
            else={
              <Pressable
                variant="tool"
                accessibilityLabel="Attach file"
                disabled={picking()}
                onPress={() => attach("files")}
                class="items-center justify-center"
              >
                <Icon name="plus" size={16} tone="muted-foreground" />
              </Pressable>
            }
          >
            <AppMenu
              onOpenChange={(open) => attachMenuOpen.set(open)}
              trigger={
                <Pressable
                  variant="touchTool"
                  accessibilityLabel="Attach file"
                  disabled={picking()}
                  selected={attachMenuOpen()}
                  class="items-center justify-center"
                >
                  <Icon name="plus" size={16} tone="muted-foreground" />
                </Pressable>
              }
            >
              <View style={{ paddingBottom: insets().bottom }}>
                <MenuRow class="min-h-11" icon="image" label="Photo library…" onSelect={() => attach("photos")} />
                <MenuRow class="min-h-11" icon="folder-open" label="Browse files…" onSelect={() => attach("files")} />
              </View>
            </AppMenu>
          </If>
          <Input
            value={draft()}
            onChange={({ value }) => setDraft(props.chatId, value)}
            onSubmit={() => enterSends() && sendDraft(props.chatId)}
            multiline
            submitBehavior={enterSends() ? "submit" : "newline"}
            placeholder={`Message ${chatById(props.chatId)?.title ?? ""}`}
            variant="bare"
            class="flex-1"
          />
          {/* Stop comes first, so Send and the model picker stay where they are as a run starts and ends. */}
          <View class="flex-row items-center gap-2">
            <If when={working()}>
              <Pressable
                variant="raisedTool"
                accessibilityLabel="Stop"
                disabled={stopping()}
                onPress={() => void stop()}
                class="items-center justify-center"
              >
                {/* Lucide's filled Square at 11px: an 8.25px square, corners rounded 2/24 of the icon. */}
                <View class="bg-foreground/80" style={{ width: 8.25, height: 8.25, borderRadius: 0.9 }} />
              </Pressable>
            </If>
            <If when={pickerBot()}>{(bot) => <ComposerModelPicker bot={bot()} />}</If>
            <SendButton disabled={!canSend()} onPress={() => sendDraft(props.chatId)} color={props.bubble} />
          </View>
        </View>
      </View>
      <If when={pickerError()}>{(error) => <Text class="px-3 pt-1 text-sm text-destructive">{error()}</Text>}</If>
      <If when={stopError()}>
        {(error) => (
          <Text role="alert" class="px-3 pt-1 text-sm text-destructive">
            {error()}
          </Text>
        )}
      </If>
    </View>
  );
}
