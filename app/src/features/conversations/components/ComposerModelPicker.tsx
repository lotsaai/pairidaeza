// The chat's model beside Send, for people who turned it on: its panel lists the models with the thinking levels beside them, each pick saves to the bot, and
// Cmd/Ctrl+Shift+M opens and closes the list while Cmd/Ctrl+Shift+E steps the thinking level.
import { cleanup, effect, keymap, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "../../../components/Icon";
import { toast } from "../../../components/Toast";
import { RequestError } from "../../../lib/auth";
import { errorText } from "../../../lib/requests";
import { type Bot, revertBotModel, updateBot } from "../../bots";
import type { ModelThinkingLevel as ThinkingLevel } from "pairidaeza/native";
import {
  botModelKey,
  botModelOf,
  botModelState,
  ChatModelPicker,
  connections,
  modelSetup,
  modelsReady,
  roleCatalog,
  thinkingLabel,
} from "../../models";
import { openSettings } from "../../settings";
import { useSpaceModelLock } from "../../spaces";

const MODEL_KEYS = "mod+shift+m";
const THINKING_KEYS = "mod+shift+e";

export function ComposerModelPicker(props: { bot: Bot }) {
  // A model the space locks is not the chat's to change.
  const locked = useSpaceModelLock(() => props.bot.spaceId);
  const ready = () => modelsReady() && locked() === null;
  const saving = signal(false);
  // Another chat starts with its list closed.
  const openFor = signal<string | null>(null);
  const open = () => ready() && openFor() === props.bot.id;
  const stateFor = (modelKey: string) =>
    botModelState({ credentials: connections(), catalog: roleCatalog("main"), me: modelSetup(), modelKey });
  const state = () => stateFor(botModelKey(props.bot.model));
  // The level in use: the saved one, or the model's default while none is saved.
  const level = () => props.bot.thinkingLevel ?? state().defaultThinkingLevel;
  const save = (patch: Pick<Bot, "model" | "thinkingLevel">) => {
    saving.set(true);
    void updateBot(props.bot.id, patch)
      .catch((cause) => {
        // A refusal puts back what the server holds; an unreached server keeps the change for the bot's save note to send again.
        if (cause instanceof RequestError && cause.code === "http" && (cause.status ?? 500) < 500) revertBotModel(props.bot.id);
        toast(errorText(cause, "Could not change the model"));
      })
      .finally(() => saving.set(false));
  };
  const saveThinking = (next: ThinkingLevel) => {
    const value = state().savedThinkingLevel(next);
    if (value !== props.bot.thinkingLevel) save({ model: props.bot.model, thinkingLevel: value });
  };
  // Steps from the level in use to the next, wrapping; landing on the default's level saves Default, so the bot keeps following later
  // default changes.
  const stepThinking = () => {
    const levels = state().thinkingLevels;
    const next = levels[(levels.indexOf(level()) + 1) % levels.length];
    if (next !== undefined && !saving()) saveThinking(next);
  };
  effect(() => {
    if (!ready()) return;
    cleanup(
      keymap.bind(
        {
          // A pick made mid-save would be dropped, so the key opens the list only when a click could.
          [MODEL_KEYS]: () => openFor.set(open() || saving() ? null : props.bot.id),
          [THINKING_KEYS]: stepThinking,
        },
        { when: "always" },
      ),
    );
  });
  return (
    <If when={ready()}>
      <ChatModelPicker
        testID="composer-model"
        compact
        choices={state().choices}
        value={state().shownKey}
        // The button names the model alone; the list keeps each row's full name.
        selectedLabel={state().selectedName}
        mark={state().selectedMark}
        detail={state().thinkingLevels.length > 0 ? thinkingLabel(level()) : undefined}
        disabled={saving()}
        open={open()}
        onOpenChange={(next) => openFor.set(next ? props.bot.id : null)}
        hint={`Model ${keymap.label(MODEL_KEYS)}${state().thinkingLevels.length > 1 ? `  Thinking ${keymap.label(THINKING_KEYS)}` : ""}`}
        onChange={(key) => {
          const picked = state().pickedModelKey(key);
          // A new model starts on its own default thinking level.
          if (picked !== undefined) save({ model: botModelOf(picked), thinkingLevel: null });
        }}
        // With no provider connected there is nothing to switch to, so the list offers a connection.
        onConnect={state().nothingConnected ? () => openSettings("models") : undefined}
        // A model with thinking levels keeps the panel open, so its level can be set next.
        staysOpen={(key) => stateFor(key).thinkingLevels.length > 0}
        aside={
          state().thinkingLevels.length > 0
            ? (close) => (
                <View class="p-1" accessibilityLabel="Thinking">
                  <Text class="px-2 pb-1 pt-2 text-xs font-medium text-muted-foreground">Thinking</Text>
                  <Each of={state().thinkingLevels} key={(option) => option}>
                    {(option) => (
                      <Button
                        accessibilityLabel={thinkingLabel(option())}
                        accessibilityState={{ selected: option() === level() }}
                        // A model save resets thinking, so a level picked meanwhile would be lost.
                        disabled={saving()}
                        onPress={() => {
                          saveThinking(option());
                          close();
                        }}
                        class="min-h-8 flex-row items-center gap-2 rounded-md px-2 hover:bg-accent disabled:opacity-40"
                      >
                        <Text class="flex-1 text-sm text-popover-foreground">{thinkingLabel(option())}</Text>
                        <If when={option() === level()}>
                          <Icon name="check" size={16} tone="popover-foreground" />
                        </If>
                      </Button>
                    )}
                  </Each>
                </View>
              )
            : undefined
        }
      />
    </If>
  );
}
