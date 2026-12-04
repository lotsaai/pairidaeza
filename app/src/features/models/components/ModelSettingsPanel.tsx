import { signal, View } from "nsh";
import { ModelSettingsFields } from "./ModelSettingsFields";
import { ModelError } from "./ModelError";
import { ModelNotice } from "./ModelNotice";
import type { ModelConnection as Connection, ModelSettings, ModelThinkingLevel as ThinkingLevel } from "pairidaeza/native";
import {
  capabilitiesConfigurable,
  connections,
  credentialSettings,
  entryFor,
  hasOwnSettings,
  MAX_MODEL_CONTEXT_WINDOW,
  OPENAI_COMPATIBLE,
  saveModelSettings,
  settingsThinkingLevels,
  thinkingLabel,
} from "../state";
import { TextButton } from "../../../components/TextButton";
import { isPending } from "../../../lib/ops";

type Fields = { contextWindow: string; maxTokens: string; images: boolean; maxImagesPerPrompt: string; thinkingLevel: ThinkingLevel };

/** core model-settings-form.ts:modelSettingsFields */
function fieldsOf(settings: ModelSettings, entry: { images?: boolean } | undefined, levels: ThinkingLevel[]): Fields {
  const reasoning = settings.reasoning ?? false;
  const level = settings.thinkingLevel ?? "medium";
  const offered: ThinkingLevel[] = levels.filter((entry) => entry !== "off");
  const clamped = offered.includes(level) ? level : (offered[0] ?? null);
  return {
    contextWindow: settings.contextWindow !== undefined ? String(settings.contextWindow) : "",
    maxTokens: settings.maxTokens !== undefined ? String(settings.maxTokens) : "",
    images: settings.images ?? entry?.images ?? false,
    maxImagesPerPrompt: settings.maxImagesPerPrompt !== undefined ? String(settings.maxImagesPerPrompt) : "",
    thinkingLevel: reasoning && clamped ? clamped : "off",
  };
}

const wholeNumber = (text: string, max: number) => {
  const parsed = Number(text);
  return Number.isInteger(parsed) && parsed >= 1 && parsed <= max ? parsed : undefined;
};

/** One model's own settings on the connection that runs it (rakazo model-settings-panel.tsx). */
export function ModelSettingsPanel(props: { credentialId: string; modelId: string }) {
  return (
    <If when={connections().find((entry) => entry.id === props.credentialId)}>
      {(credential) => <ModelSettingsForm credential={credential()} modelId={props.modelId} />}
    </If>
  );
}

function ModelSettingsForm(props: { credential: Connection; modelId: string }) {
  const credential = () => props.credential;
  const entry = () => entryFor(credential().provider, props.modelId);
  const levels = () => settingsThinkingLevels(credential(), entry());
  const own = () => credentialSettings(credential(), props.modelId);
  const saved = () => fieldsOf(own(), entry(), levels());
  // Unedited fields follow what is saved, including after a save or reset.
  const edited = signal<Fields | null>(null);
  const fields = () => edited() ?? saved();
  const error = signal<string | null>(null);
  const notice = signal<string | null>(null);
  const op = () => ({ kind: "model.saveModelSettings", target: `${props.credential.id}:${props.modelId}` });
  const pending = () => isPending(op());
  const runs = () => credential().modelDefaults?.[props.modelId];
  const compatible = () => credential().provider === OPENAI_COMPATIBLE;
  const defaults = () =>
    compatible()
      ? { contextWindow: runs()?.contextWindow ?? 262_144, maxTokens: runs()?.maxTokens ?? 4_096 }
      : { contextWindow: undefined, maxTokens: undefined };
  const dirty = () => (Object.keys(fields()) as (keyof Fields)[]).some((key) => fields()[key] !== saved()[key]);
  const customized = () => hasOwnSettings(credential(), props.modelId);
  const update = (patch: Partial<Fields>) => {
    edited.set({ ...fields(), ...patch });
    error.set(null);
    notice.set(null);
  };
  const run = (settings: ModelSettings) => {
    if (pending()) return;
    error.set(null);
    notice.set(null);
    void saveModelSettings(props.credential.id, props.modelId, settings).then(
      () => {
        edited.set(null);
        notice.set("Saved.");
      },
      () => undefined, // the failed record shows above the fields
    );
  };
  /** core model-settings-form.ts:modelSettingsRequest */
  const save = () => {
    const next = fields();
    const settings: ModelSettings = {};
    if (next.contextWindow.trim()) {
      const contextWindow = wholeNumber(next.contextWindow.trim(), MAX_MODEL_CONTEXT_WINDOW);
      if (contextWindow === undefined)
        return error.set(`Enter a whole number from 1 to ${MAX_MODEL_CONTEXT_WINDOW} for the context limit.`);
      settings.contextWindow = contextWindow;
    }
    if (next.maxTokens.trim()) {
      const maxTokens = wholeNumber(next.maxTokens.trim(), MAX_MODEL_CONTEXT_WINDOW);
      if (maxTokens === undefined)
        return error.set(`Enter a whole number from 1 to ${MAX_MODEL_CONTEXT_WINDOW} for maximum output tokens.`);
      settings.maxTokens = maxTokens;
    }
    const maxTokens = settings.maxTokens ?? defaults().maxTokens;
    const contextWindow = settings.contextWindow ?? defaults().contextWindow;
    if (
      (settings.maxTokens !== undefined || settings.contextWindow !== undefined) &&
      typeof maxTokens === "number" &&
      contextWindow !== undefined &&
      maxTokens >= contextWindow
    )
      return error.set("Maximum output tokens must be below the context limit.");
    if (capabilitiesConfigurable(credential().provider, entry())) {
      settings.images = next.images;
      settings.reasoning = next.thinkingLevel !== "off";
      if (settings.reasoning && next.thinkingLevel !== (own().thinkingLevel ? undefined : saved().thinkingLevel))
        settings.thinkingLevel = next.thinkingLevel;
    }
    if (next.images && next.maxImagesPerPrompt.trim()) {
      const images = wholeNumber(next.maxImagesPerPrompt.trim(), 1000);
      if (images === undefined) return error.set("Enter a whole number from 1 to 1000 for the image limit.");
      settings.maxImagesPerPrompt = images;
    }
    run(settings);
  };
  return (
    <View>
      <ModelError class="mb-4" message={error()} op={op()} copy="Could not save model settings" />
      <ModelNotice class="mb-4" message={notice()} />
      <ModelSettingsFields
        disabled={pending()}
        contextWindow={fields().contextWindow}
        onContextWindowChange={(contextWindow) => update({ contextWindow })}
        contextWindowLabel="Context limit"
        contextWindowPlaceholder={defaults().contextWindow?.toString()}
        maxTokens={fields().maxTokens}
        onMaxTokensChange={(maxTokens) => update({ maxTokens })}
        maxTokensLabel="Maximum output tokens"
        maxTokensPlaceholder={defaults().maxTokens?.toString()}
        capabilities={capabilitiesConfigurable(credential().provider, entry())}
        images={fields().images}
        onImagesChange={(images) => update({ images })}
        imagesLabel="Supports images"
        maxImagesPerPrompt={fields().maxImagesPerPrompt}
        onMaxImagesPerPromptChange={(maxImagesPerPrompt) => update({ maxImagesPerPrompt })}
        maxImagesLabel="Maximum images per request"
        thinkingLevel={fields().thinkingLevel}
        thinkingLevels={levels().map((level) => ({ value: level, title: thinkingLabel(level) }))}
        onThinkingLevelChange={(thinkingLevel) => update({ thinkingLevel: thinkingLevel as ThinkingLevel })}
        thinkingLabel="Thinking"
      />
      <If when={dirty() || customized()}>
        <View class="mt-4 flex-row items-center gap-2">
          <If when={dirty()}>
            <TextButton variant="secondary" label="Save" busyLabel="Saving…" busy={pending()} onPress={save} />
          </If>
          <If when={customized()}>
            <TextButton variant="ghost" label="Reset to defaults" disabled={pending()} onPress={() => run({})} />
          </If>
        </View>
      </If>
    </View>
  );
}
