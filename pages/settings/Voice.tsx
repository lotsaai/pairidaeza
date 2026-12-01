import { signal, Text, View } from "nsh";
import { defineNamespace } from "../../api";
import { DatalistInput } from "../../components/ui/DatalistInput";
import { Disclosure } from "../../components/ui/Disclosure";
import { FailureNote } from "../../components/ui/FailureNote";
import { Field } from "../../components/ui/Field";
import { Input } from "../../components/ui/Input";
import { SelectField } from "../../components/ui/SelectField";
import { Spinner } from "../../components/ui/Spinner";
import type { ModelOAuthBegin } from "../../components/settings/SubscriptionSignInSteps";
import { SwitchField } from "../../components/ui/SwitchField";
import { TextButton } from "../../components/ui/TextButton";
import { VoiceModelConnectionActions, type VoiceSignIn } from "./VoiceModelConnectionActions";
import { isPending, onConfirmed } from "../../ops";

type Choice = { value: string; title: string };
/** One voice catalog entry: the flags rakazo's `VoiceCatalogEntry` (packages/contracts/src/models/voice.ts:5-34) uses to shape the form. */
type VoiceProvider = Choice & {
  keyless?: boolean;
  speechModel?: boolean;
  speechModels?: boolean;
  freeformVoice?: boolean;
  transcriptionVocabulary?: boolean;
  /** The account's model connections this provider's voice can use instead of a key. */
  modelConnections?: Choice[];
  /** The Models sign-in button text, when voice can use a sign-in and the account has no model connection to it yet. */
  modelSignIn?: string;
};
/** The self-hosted server's connection fields: typed into the form, saved when the provider is connected. */
type FormField = "serverUrl" | "ttsModel" | "sttModel" | "sttServerUrl" | "vocabulary";
type VoiceState = {
  providers: VoiceProvider[];
  voices: Record<string, Choice[]>;
  speechModels: Record<string, Choice[]>;
  /** Provider id to the sign-in its Models button starts, and the model connection that sign-in saves. */
  signIn: Record<string, { begin: ModelOAuthBegin; saved: Choice }>;
  /** The sign-in in progress. */
  oauth: ModelOAuthBegin | null;
  provider: string;
  connected: string[];
  /** Provider id to the model connection its voice uses instead of a key. */
  linked: Record<string, string>;
  serverUrl: string;
  speechModel: string;
  ttsModel: string;
  sttModel: string;
  sttServerUrl: string;
  vocabulary: string;
  autoLanguage: boolean;
  voice: Record<string, string>;
};

const FORM_FIELDS = ["serverUrl", "ttsModel", "sttModel", "sttServerUrl", "vocabulary"] as const;
const SELF_HOSTED = "openai-compatible";

const voiceNs = defineNamespace<VoiceState>("voice", {
  providers: [],
  voices: {},
  speechModels: {},
  signIn: {},
  oauth: null,
  provider: "",
  connected: [],
  linked: {},
  serverUrl: "",
  speechModel: "",
  ttsModel: "",
  sttModel: "",
  sttServerUrl: "",
  vocabulary: "",
  autoLanguage: true,
  voice: {},
});
const providers = voiceNs.field("providers");
const voices = voiceNs.field("voices");
const speechModels = voiceNs.field("speechModels");
const oauth = voiceNs.field("oauth");
const provider = voiceNs.field("provider");
const connected = voiceNs.field("connected");
const linked = voiceNs.field("linked");
const serverUrl = voiceNs.field("serverUrl");
const speechModel = voiceNs.field("speechModel");
const ttsModel = voiceNs.field("ttsModel");
const sttModel = voiceNs.field("sttModel");
const sttServerUrl = voiceNs.field("sttServerUrl");
const vocabulary = voiceNs.field("vocabulary");
const autoLanguage = voiceNs.field("autoLanguage");
const voice = voiceNs.field("voice");

// Choosing a provider, a voice and the speech model are reversible settings, saved as they change. Connecting waits for the server.
// Credentials are validation-only in this mock and are never part of an operation.
const setProvider = (value: string) =>
  voiceNs.run({
    kind: "voice.setProvider",
    mode: "optimistic",
    fields: ["provider"],
    coalesce: "voice.setProvider",
    apply: (s) => (s.provider === value ? s : { ...s, provider: value }),
  });
const setSpeechModel = (value: string) =>
  voiceNs.run({
    kind: "voice.set",
    target: "speechModel",
    mode: "optimistic",
    fields: ["speechModel"],
    coalesce: "voice.set:speechModel",
    apply: (s) => (s.speechModel === value ? s : { ...s, speechModel: value }),
  });
const setVoice = (providerId: string, value: string) =>
  voiceNs.run({
    kind: "voice.set",
    target: "voice",
    mode: "optimistic",
    fields: ["voice"],
    coalesce: `voice.set:voice:${providerId}`,
    apply: (s) => (s.voice[providerId] === value ? s : { ...s, voice: { ...s.voice, [providerId]: value } }),
  });
const setAutoLanguage = (value: boolean) =>
  voiceNs.run({
    kind: "voice.set",
    target: "autoLanguage",
    mode: "optimistic",
    fields: ["autoLanguage"],
    coalesce: "voice.set:autoLanguage",
    apply: (s) => (s.autoLanguage === value ? s : { ...s, autoLanguage: value }),
  });
/** Connects with a key, or through the model connection `via` when given one; `form` carries the self-hosted fields typed meanwhile. */
const connectProvider = (id: string, via?: string, form?: Partial<Record<FormField, string>>) =>
  voiceNs.run({
    kind: "voice.connect",
    target: id,
    mode: "pessimistic",
    fields: form ? ["connected", "linked", "voice", ...FORM_FIELDS] : ["connected", "linked", "voice"],
    apply: (s) => {
      const { [id]: _unlinked, ...others } = s.linked;
      // The provider's first listed voice is the one a new connection starts with.
      const first = s.voices[id]?.[0]?.value;
      const typed: Partial<Record<FormField, string>> = {};
      for (const field of FORM_FIELDS) {
        const text = form?.[field];
        if (text !== undefined) typed[field] = field === "vocabulary" ? text : text.trim();
      }
      return {
        ...s,
        ...typed,
        connected: s.connected.includes(id) ? s.connected : [...s.connected, id],
        linked: via ? { ...others, [id]: via } : others,
        voice: s.voice[id] || !first ? s.voice : { ...s.voice, [id]: first },
      };
    },
  });
const disconnectProvider = (id: string) =>
  voiceNs.run({
    kind: "voice.disconnect",
    target: id,
    mode: "pessimistic",
    fields: ["connected", "linked", "voice", ...FORM_FIELDS],
    apply: (s) => {
      const { [id]: _unlinked, ...others } = s.linked;
      const { [id]: _voice, ...voiceRest } = s.voice;
      return {
        ...s,
        connected: s.connected.filter((item) => item !== id),
        linked: others,
        voice: voiceRest,
        // The form shows what the provider has saved: nothing, once it is disconnected.
        ...(id === SELF_HOSTED ? { serverUrl: "", ttsModel: "", sttModel: "", sttServerUrl: "", vocabulary: "" } : {}),
      };
    },
  });
const startSignIn = (id: string) =>
  voiceNs.run({
    kind: "voice.signIn.start",
    target: id,
    mode: "pessimistic",
    fields: ["oauth"],
    apply: (s) => ({ ...s, oauth: s.signIn[id]?.begin ?? null }),
  });
const cancelSignIn = () =>
  voiceNs.run({
    kind: "voice.signIn.cancel",
    mode: "optimistic",
    fields: ["oauth"],
    coalesce: "voice.signIn.cancel",
    apply: (s) => (s.oauth === null ? s : { ...s, oauth: null }),
  });
/** The sign-in saved a model connection: Models lists it, and this provider's voice uses it. */
const finishSignIn = (id: string) =>
  voiceNs.run({
    kind: "voice.signIn.finish",
    target: id,
    mode: "pessimistic",
    fields: ["oauth", "providers", "connected", "linked"],
    apply: (s) => {
      const saved = s.signIn[id]?.saved;
      if (!saved) return { ...s, oauth: null };
      return {
        ...s,
        oauth: null,
        providers: s.providers.map((item) =>
          item.value === id ? { ...item, modelConnections: [...(item.modelConnections ?? []), saved] } : item,
        ),
        connected: s.connected.includes(id) ? s.connected : [...s.connected, id],
        linked: { ...s.linked, [id]: saved.value },
      };
    },
  });

/** The API key typed for each provider; choosing another provider drops them. */
const keyDrafts = signal<Record<string, string>>({});
const apiKey = () => keyDrafts()[provider()] ?? "";
/** The transcription server's key, typed per provider the same way. */
const sttKeyDrafts = signal<Record<string, string>>({});
const sttApiKey = () => sttKeyDrafts()[provider()] ?? "";
/** The self-hosted fields typed since the form was last filled from what is saved. */
const form = signal<Partial<Record<FormField, string>>>({});
const serverUrlText = () => form().serverUrl ?? serverUrl();
const ttsModelText = () => form().ttsModel ?? ttsModel();
const sttModelText = () => form().sttModel ?? sttModel();
const vocabularyText = () => form().vocabulary ?? vocabulary();
const sttServerUrlText = () => form().sttServerUrl ?? sttServerUrl();
const typeInto = (field: FormField, value: string) => form.update((drafts) => ({ ...drafts, [field]: value }));
/** The voice and the speech model as typed, saved when the field is left. */
const voiceDraft = signal<string | null>(null);
const speechModelDraft = signal<string | null>(null);
const pasteCode = signal("");
const playing = signal(false);
/** The provider whose key form was asked for while a model connection is on offer. */
const keyShownFor = signal<string | null>(null);
const notice = signal<string | null>(null);

// The key was only checked: its draft is dropped once that provider is connected or disconnected, and what was typed is saved by a connect.
for (const kind of ["voice.connect", "voice.disconnect", "voice.signIn.finish"])
  onConfirmed("pages/settings/Voice", kind, (_result, record) => {
    keyDrafts.update(({ [record.target]: _dropped, ...rest }) => rest);
    sttKeyDrafts.update(({ [record.target]: _dropped, ...rest }) => rest);
    form.set({});
  });
for (const kind of ["voice.connect", "voice.signIn.finish"])
  onConfirmed("pages/settings/Voice", kind, (_result, record) => {
    const name = providers().find((item) => item.value === record.target)?.title ?? record.target;
    notice.set(`Connected ${name}.`);
  });

// The Speech model picker's "Default" item stands for the empty model; the picker ignores an empty item value.
const DEFAULT_MODEL = "default";
const URL_PLACEHOLDER = "http://192.168.1.10:8880/v1";

const signInStarting = () => isPending({ kind: "voice.signIn.start" });
const signingIn = () => oauth() !== null || signInStarting();
const signIn: VoiceSignIn = {
  get oauth() {
    return oauth();
  },
  get pending() {
    return signInStarting();
  },
  get pasteCode() {
    return pasteCode();
  },
  setPasteCode: (code) => pasteCode.set(code),
  start: (id) => void startSignIn(id),
  cancel: () => void cancelSignIn(),
  submitCode: () => {
    pasteCode.set("");
    void finishSignIn(provider());
  },
};

export function VoiceSettings() {
  const entry = () => providers().find((item) => item.value === provider()) ?? providers()[0];
  const isConnected = () => connected().includes(provider());
  const bound = () => linked()[provider()];
  const isLinked = () => bound() !== undefined;
  const selfHosted = () => provider() === SELF_HOSTED;
  const keyless = () => Boolean(entry()?.keyless);
  // A connect, disconnect or sample running anywhere keeps the form still.
  const busy = () => isPending({ kind: ["voice.connect", "voice.disconnect", "voice.signIn.finish"] }) || playing();
  // A model connection already serving this voice is not offered again; a sign-in is offered only while there is none.
  const modelConnections = () => (entry()?.modelConnections ?? []).filter((item) => item.value !== bound());
  const modelSignIn = () => (entry()?.modelConnections?.length ? undefined : entry()?.modelSignIn);
  const offersModelConnection = () => modelConnections().length > 0 || Boolean(modelSignIn());
  const keyFolded = () => !isLinked() && !isConnected() && offersModelConnection() && keyShownFor() !== provider();
  const hiddenSelfHosted = () => !providers().some((item) => item.value === SELF_HOSTED) && connected().includes(SELF_HOSTED);
  const canConnect = () => keyless() || (selfHosted() ? serverUrlText().trim().length > 0 : apiKey().trim().length >= 8);
  const connect = () => {
    notice.set(null);
    void connectProvider(provider(), undefined, selfHosted() ? form() : undefined);
  };
  const voiceList = () => voices()[provider()] ?? [];
  const voiceId = () => voice()[provider()] ?? "";
  // A provider that lists its models lists each model's voices, so typing is the way out only when a model names none.
  const typedVoice = () => Boolean(entry()?.freeformVoice) && (!entry()?.speechModels || voiceList().length === 0);
  const voiceOptions = () => (voiceList().length ? voiceList() : voiceId() ? [{ value: voiceId(), title: voiceId() }] : []);
  const commitVoice = (text: string) => {
    const next = text.trim();
    voiceDraft.set(null);
    if (next && next !== voiceId()) void setVoice(provider(), next);
  };
  const modelChoices = () => (entry()?.speechModels && isConnected() ? (speechModels()[provider()] ?? []) : []);
  const speechModelOptions = () => [
    { value: DEFAULT_MODEL, title: "Default" },
    ...(speechModel() && !modelChoices().some((item) => item.value === speechModel())
      ? [{ value: speechModel(), title: speechModel() }]
      : []),
    ...modelChoices(),
  ];
  const saveSpeechModel = () => {
    const draft = speechModelDraft();
    if (draft === null) return;
    speechModelDraft.set(null);
    const next = draft.trim();
    if (next !== speechModel()) void setSpeechModel(next);
  };
  return (
    <View>
      <If when={providers().length === 0}>
        <View class="items-center py-10" accessibilityLabel="Loading voice providers…">
          <Spinner size={20} />
        </View>
      </If>
      <FailureNote
        class="mb-4"
        kind={["voice.connect", "voice.disconnect", "voice.signIn.start", "voice.signIn.finish", "voice.set", "voice.setProvider"]}
      />
      <If when={notice()}>{(text) => <Text class="mb-4 text-sm text-success">{text()}</Text>}</If>
      <If when={providers().length > 0}>
        <Field label="Provider">
          <SelectField
            label="Provider"
            class="w-full"
            value={provider()}
            disabled={busy() || signingIn()}
            items={providers().map((item) => ({
              value: item.value,
              title: `${item.title}${connected().includes(item.value) ? " (Connected)" : ""}`,
            }))}
            onChange={(value) => {
              notice.set(null);
              keyDrafts.set({});
              sttKeyDrafts.set({});
              form.set({});
              voiceDraft.set(null);
              speechModelDraft.set(null);
              void setProvider(value);
            }}
          />
        </Field>
        <If when={hiddenSelfHosted()}>
          <View class="flex-row">
            <TextButton
              variant="ghost"
              label="Disconnect Self-hosted"
              disabled={busy()}
              onPress={() => {
                notice.set(null);
                void disconnectProvider(SELF_HOSTED);
              }}
            />
          </View>
        </If>
        <VoiceModelConnectionActions
          provider={provider()}
          choices={modelConnections()}
          signInLabel={modelSignIn()}
          linked={isLinked()}
          disabled={busy() || signingIn()}
          signIn={signIn}
          onChoose={(id) => {
            notice.set(null);
            void connectProvider(provider(), id);
          }}
        />
        <If when={keyFolded()}>
          <View class="mt-5">
            <Disclosure
              variant="summary"
              labelClass="text-[13px] leading-[1.5] text-muted-foreground"
              label="Or paste an API key"
              open={false}
              onToggle={() => keyShownFor.set(provider())}
            >
              <View />
            </Disclosure>
          </View>
        </If>
        <If when={selfHosted()}>
          <View class="mt-5">
            <Field label="Server URL">
              <Input
                accessibilityLabel="Server URL"
                keyboardType="url"
                value={serverUrlText()}
                onChange={({ value }) => typeInto("serverUrl", value)}
                placeholder={URL_PLACEHOLDER}
                autoCapitalize="none"
                autoCorrect={false}
                autoComplete="off"
              />
            </Field>
          </View>
        </If>
        <If when={!keyless() && !isLinked() && !keyFolded()}>
          <View class="mt-5">
            <Field label="API key">
              <Input
                accessibilityLabel="API key"
                masked
                value={apiKey()}
                onChange={({ value }) => keyDrafts.update((drafts) => ({ ...drafts, [provider()]: value }))}
                placeholder={selfHosted() ? "Optional" : isConnected() ? "Paste a replacement key" : "Paste your API key"}
                autoCapitalize="none"
                autoCorrect={false}
                autoComplete="new-password"
              />
            </Field>
          </View>
        </If>
        <If when={selfHosted()}>
          <View class="mt-5">
            <Field label="Speech model">
              <Input
                accessibilityLabel="Speech model"
                value={ttsModelText()}
                onChange={({ value }) => typeInto("ttsModel", value)}
                placeholder="mlx-community/Kokoro-82M-bf16"
                maxLength={200}
                autoCapitalize="none"
                autoCorrect={false}
                autoComplete="off"
              />
            </Field>
          </View>
          <View class="mt-5">
            <Field label="Transcription model">
              <Input
                accessibilityLabel="Transcription model"
                value={sttModelText()}
                onChange={({ value }) => typeInto("sttModel", value)}
                placeholder="mlx-community/whisper-large-v3-turbo-asr-fp16"
                maxLength={200}
                autoCapitalize="none"
                autoCorrect={false}
                autoComplete="off"
              />
            </Field>
          </View>
          <If when={entry()?.transcriptionVocabulary}>
            <View class="mt-5">
              <Field label="Transcription vocabulary">
                <Input
                  accessibilityLabel="Transcription vocabulary"
                  value={vocabularyText()}
                  onChange={({ value }) => typeInto("vocabulary", value)}
                  placeholder="Names and terms (optional)"
                  maxLength={500}
                  autoCapitalize="none"
                  autoCorrect={false}
                  autoComplete="off"
                />
              </Field>
            </View>
          </If>
          <View class="mt-5">
            <Field label="Transcription server URL">
              <Input
                accessibilityLabel="Transcription server URL"
                keyboardType="url"
                value={sttServerUrlText()}
                onChange={({ value }) => typeInto("sttServerUrl", value)}
                placeholder={serverUrlText().trim() || URL_PLACEHOLDER}
                autoCapitalize="none"
                autoCorrect={false}
                autoComplete="off"
              />
            </Field>
          </View>
          <If when={sttServerUrlText().trim().length > 0}>
            <View class="mt-5">
              <Field label="Transcription API key">
                <Input
                  accessibilityLabel="Transcription API key"
                  masked
                  value={sttApiKey()}
                  onChange={({ value }) => sttKeyDrafts.update((drafts) => ({ ...drafts, [provider()]: value }))}
                  placeholder="Optional"
                  autoCapitalize="none"
                  autoCorrect={false}
                  autoComplete="new-password"
                />
              </Field>
            </View>
          </If>
        </If>
        <If when={!((keyless() && isConnected()) || isLinked() || keyFolded())}>
          <View class="mt-3 flex-row">
            <TextButton
              variant={offersModelConnection() ? "default" : "primary"}
              label={keyless() ? "Turn on" : isConnected() ? (selfHosted() ? "Reconnect" : "Replace key") : "Connect"}
              disabled={busy() || signingIn() || !canConnect()}
              op={{ kind: "voice.connect", target: provider() }}
              busyLabel="Connecting…"
              onPress={connect}
            />
          </View>
        </If>
        <If when={isConnected()}>
          <View class="mt-3 flex-row">
            <TextButton
              label={keyless() ? "Turn off" : "Disconnect"}
              disabled={busy() || signingIn()}
              op={{ kind: "voice.disconnect", target: provider() }}
              busyLabel="Disconnecting…"
              onPress={() => {
                notice.set(null);
                void disconnectProvider(provider());
              }}
            />
          </View>
          <View class="mt-6">
            <Field label="Voice">
              <If
                when={typedVoice()}
                else={
                  <SelectField
                    label="Voice"
                    class="w-full"
                    value={voiceId()}
                    disabled={busy()}
                    items={voiceOptions()}
                    onChange={(value) => void setVoice(provider(), value)}
                  />
                }
              >
                <DatalistInput
                  label="Voice"
                  class="w-full"
                  items={voiceOptions()}
                  value={voiceDraft() ?? voiceId()}
                  disabled={busy()}
                  onInput={(text) => voiceDraft.set(text)}
                  onCommit={commitVoice}
                />
              </If>
            </Field>
          </View>
          <If when={entry()?.speechModel}>
            <View class="mt-6">
              <Field label="Speech model">
                <If
                  when={modelChoices().length > 0}
                  else={
                    <Input
                      accessibilityLabel="Speech model"
                      readonly={busy()}
                      value={speechModelDraft() ?? speechModel()}
                      onChange={({ value }) => speechModelDraft.set(value)}
                      onBlur={saveSpeechModel}
                      placeholder="Optional"
                      maxLength={64}
                      autoCapitalize="none"
                      autoCorrect={false}
                      autoComplete="off"
                    />
                  }
                >
                  <SelectField
                    label="Speech model"
                    class="w-full"
                    value={speechModel() || DEFAULT_MODEL}
                    disabled={busy()}
                    items={speechModelOptions()}
                    onChange={(value) => void setSpeechModel(value === DEFAULT_MODEL ? "" : value)}
                  />
                </If>
              </Field>
            </View>
          </If>
          <View class="mt-4 flex-row">
            <TextButton
              variant="secondary"
              label={playing() ? "Playing…" : "Hear a sample"}
              disabled={busy()}
              onPress={() => {
                notice.set(null);
                playing.set(true);
                setTimeout(() => {
                  playing.set(false);
                  notice.set("If you heard that, voice is ready.");
                }, 1200);
              }}
            />
          </View>
        </If>
      </If>
      <SwitchField
        class="mt-6"
        label="Detect call language automatically"
        checked={autoLanguage()}
        onChange={(checked) => void setAutoLanguage(checked)}
      />
    </View>
  );
}
