import { signal, Text, View } from "nsh";
import { failureText } from "../../../components/FailureNote";
import { DatalistInput } from "../components/DatalistInput";
import { Disclosure } from "../../../components/Disclosure";
import { FailureNote } from "../../../components/FailureNote";
import { Field } from "../../../components/Field";
import { Input } from "../../../components/Input";
import { SelectField } from "../../../components/SelectField";
import { Spinner } from "../../../components/Spinner";
import { SwitchField } from "../components/SwitchField";
import { TextButton } from "../../../components/TextButton";
import { VoiceModelConnectionActions, type VoiceSignIn } from "./VoiceModelConnectionActions";
import { connectProvider, disconnectProvider, finishSignIn, setVoiceSetting, startSignIn, voiceState } from "../state";

/** The self-hosted server's connection fields: typed into the form, saved when the provider is connected. */
type FormField = "serverUrl" | "ttsModel" | "sttModel" | "sttServerUrl" | "vocabulary";

const SELF_HOSTED = "openai-compatible";

const providers = () => voiceState().providers;
const voices = () => voiceState().voices;
const speechModels = () => voiceState().speechModels;
const oauth = () => voiceState().oauth;
const provider = () => voiceState().provider;
const connected = () => voiceState().connected;
const linked = () => voiceState().linked;
const serverUrl = () => voiceState().serverUrl;
const speechModel = () => voiceState().speechModel;
const ttsModel = () => voiceState().ttsModel;
const sttModel = () => voiceState().sttModel;
const sttServerUrl = () => voiceState().sttServerUrl;
const vocabulary = () => voiceState().vocabulary;
const autoLanguage = () => voiceState().autoLanguage;
const voice = () => voiceState().voice;
const setProvider = (value: string) => setVoiceSetting("provider", value);
const setSpeechModel = (value: string) => setVoiceSetting("speechModel", value);
const setVoice = (id: string, value: string) => setVoiceSetting("voice", { ...voice(), [id]: value });
const setAutoLanguage = (value: boolean) => setVoiceSetting("autoLanguage", value);
const cancelSignIn = () => setVoiceSetting("oauth", null);

export function VoiceSettings() {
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
  const pending = signal<"connect" | "disconnect" | "start" | "finish" | null>(null);
  const error = signal<string | null>(null);
  const retry = signal<(() => void) | null>(null);
  const showError = <T,>(failure: T) => {
    retry.set(null);
    error.set(failureText(failure));
  };
  const clearDrafts = (id: string) => {
    keyDrafts.update(({ [id]: _dropped, ...rest }) => rest);
    sttKeyDrafts.update(({ [id]: _dropped, ...rest }) => rest);
    form.set({});
  };
  async function connectVoice(id: string, via?: string, values?: Partial<Record<FormField, string>>) {
    pending.set("connect");
    error.set(null);
    const typed =
      values && Object.fromEntries(Object.entries(values).map(([key, value]) => [key, key === "vocabulary" ? value : value.trim()]));
    try {
      await connectProvider(id, via, typed);
      clearDrafts(id);
      notice.set(`Connected ${providers().find((item) => item.value === id)?.title ?? id}.`);
    } catch (failure) {
      showError(failure);
      retry.set(() => void connectVoice(id, via, values));
    } finally {
      pending.set(null);
    }
  }
  async function disconnectVoice(id: string) {
    pending.set("disconnect");
    error.set(null);
    try {
      await disconnectProvider(id);
      clearDrafts(id);
    } catch (failure) {
      showError(failure);
      retry.set(() => void disconnectVoice(id));
    } finally {
      pending.set(null);
    }
  }
  async function start(id: string) {
    pending.set("start");
    error.set(null);
    try {
      await startSignIn(id);
    } catch (failure) {
      showError(failure);
      retry.set(() => void start(id));
    } finally {
      pending.set(null);
    }
  }
  async function finish(id: string) {
    pending.set("finish");
    error.set(null);
    try {
      await finishSignIn(id);
      pasteCode.set("");
      clearDrafts(id);
      notice.set(`Connected ${providers().find((item) => item.value === id)?.title ?? id}.`);
    } catch (failure) {
      showError(failure);
      retry.set(() => void finish(id));
    } finally {
      pending.set(null);
    }
  }

  // The Speech model picker's "Default" item stands for the empty model; the picker ignores an empty item value.
  const DEFAULT_MODEL = "default";
  const URL_PLACEHOLDER = "http://192.168.1.10:8880/v1";

  const signInStarting = () => pending() === "start";
  const signingIn = () => Boolean(oauth()) || signInStarting();
  const signIn: VoiceSignIn = {
    get oauth() {
      return oauth() ?? null;
    },
    get pending() {
      return signInStarting();
    },
    get pasteCode() {
      return pasteCode();
    },
    setPasteCode: (code) => pasteCode.set(code),
    start: (id) => void start(id),
    cancel: () => void cancelSignIn().catch(showError),
    submitCode: () => void finish(provider()),
  };
  const entry = () => providers().find((item) => item.value === provider()) ?? providers()[0];
  const isConnected = () => connected().includes(provider());
  const bound = () => linked()[provider()];
  const isLinked = () => bound() !== undefined;
  const selfHosted = () => provider() === SELF_HOSTED;
  const keyless = () => Boolean(entry()?.keyless);
  // A connect, disconnect or sample running anywhere keeps the form still.
  const busy = () => pending() !== null || playing();
  // A model connection already serving this voice is not offered again; a sign-in is offered only while there is none.
  const modelConnections = () => (entry()?.modelConnections ?? []).filter((item) => item.value !== bound());
  const modelSignIn = () => (entry()?.modelConnections?.length ? undefined : (entry()?.modelSignIn ?? undefined));
  const offersModelConnection = () => modelConnections().length > 0 || Boolean(modelSignIn());
  const keyFolded = () => !isLinked() && !isConnected() && offersModelConnection() && keyShownFor() !== provider();
  const hiddenSelfHosted = () => !providers().some((item) => item.value === SELF_HOSTED) && connected().includes(SELF_HOSTED);
  const canConnect = () => keyless() || (selfHosted() ? serverUrlText().trim().length > 0 : apiKey().trim().length >= 8);
  const connect = () => void connectVoice(provider(), undefined, selfHosted() ? form() : undefined);
  const voiceList = () => voices()[provider()] ?? [];
  const voiceId = () => voice()[provider()] ?? "";
  // A provider that lists its models lists each model's voices, so typing is the way out only when a model names none.
  const typedVoice = () => Boolean(entry()?.freeformVoice) && (!entry()?.speechModels || voiceList().length === 0);
  const voiceOptions = () => (voiceList().length ? voiceList() : voiceId() ? [{ value: voiceId(), title: voiceId() }] : []);
  const commitVoice = (text: string) => {
    const next = text.trim();
    voiceDraft.set(null);
    if (next && next !== voiceId()) void setVoice(provider(), next).catch(showError);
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
    if (next !== speechModel()) void setSpeechModel(next).catch(showError);
  };
  return (
    <View>
      <If when={providers().length === 0}>
        <View class="items-center py-10" accessibilityLabel="Loading voice providers…">
          <Spinner size={20} />
        </View>
      </If>
      <FailureNote class="mb-4" message={error()} onDismiss={() => error.set(null)} onRetry={retry() ?? undefined} />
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
              void setProvider(value).catch(showError);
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
                void disconnectVoice(SELF_HOSTED);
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
            void connectVoice(provider(), id);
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
              loading={pending() === "connect"}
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
              loading={pending() === "disconnect"}
              busyLabel="Disconnecting…"
              onPress={() => {
                notice.set(null);
                void disconnectVoice(provider());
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
                    onChange={(value) => void setVoice(provider(), value).catch(showError)}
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
                    onChange={(value) => void setSpeechModel(value === DEFAULT_MODEL ? "" : value).catch(showError)}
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
        onChange={(checked) => void setAutoLanguage(checked).catch(showError)}
      />
    </View>
  );
}
