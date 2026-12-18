import { cleanup, effect, keymap, signal, Text, View } from "nsh";
import { Pressable } from "../../../components/Pressable";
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
  const locked = useSpaceModelLock(() => props.bot.spaceId);
  const ready = () => modelsReady() && locked() === null;
  const saving = signal(false);
  const openFor = signal<string | null>(null);
  const open = () => ready() && openFor() === props.bot.id;
  const stateFor = (modelKey: string) =>
    botModelState({ credentials: connections(), catalog: roleCatalog("main"), me: modelSetup(), modelKey });
  const state = () => stateFor(botModelKey(props.bot.model));
  const level = () => props.bot.thinkingLevel ?? state().defaultThinkingLevel;
  const save = (patch: Pick<Bot, "model" | "thinkingLevel">) => {
    saving.set(true);
    void updateBot(props.bot.id, patch)
      .catch((cause) => {
        if (cause instanceof RequestError && cause.code === "http" && (cause.status ?? 500) < 500) revertBotModel(props.bot.id);
        toast(errorText(cause, "Could not change the model"));
      })
      .finally(() => saving.set(false));
  };
  const saveThinking = (next: ThinkingLevel) => {
    const value = state().savedThinkingLevel(next);
    if (value !== props.bot.thinkingLevel) save({ model: props.bot.model, thinkingLevel: value });
  };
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
        selectedLabel={state().selectedName}
        mark={state().selectedMark}
        detail={state().thinkingLevels.length > 0 ? thinkingLabel(level()) : undefined}
        disabled={saving()}
        open={open()}
        onOpenChange={(next) => openFor.set(next ? props.bot.id : null)}
        hint={`Model ${keymap.label(MODEL_KEYS)}${state().thinkingLevels.length > 1 ? `  Thinking ${keymap.label(THINKING_KEYS)}` : ""}`}
        onChange={(key) => {
          const picked = state().pickedModelKey(key);
          if (picked !== undefined) save({ model: botModelOf(picked), thinkingLevel: null });
        }}
        onConnect={state().nothingConnected ? () => openSettings("models") : undefined}
        staysOpen={(key) => stateFor(key).thinkingLevels.length > 0}
        aside={
          state().thinkingLevels.length > 0
            ? (close) => (
                <View class="p-1" accessibilityLabel="Thinking">
                  <Text class="px-2 pb-1 pt-2 text-xs font-medium text-muted-foreground">Thinking</Text>
                  <Each of={state().thinkingLevels} key={(option) => option}>
                    {(option) => (
                      <Pressable
                        variant="popupOption"
                        accessibilityLabel={thinkingLabel(option())}
                        accessibilityState={{ selected: option() === level() }}
                        disabled={saving()}
                        onPress={() => {
                          saveThinking(option());
                          close();
                        }}
                        class="flex-row items-center gap-2"
                      >
                        <Text class="flex-1 text-sm text-popover-foreground">{thinkingLabel(option())}</Text>
                        <If when={option() === level()}>
                          <Icon name="check" size={16} tone="popover-foreground" />
                        </If>
                      </Pressable>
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
