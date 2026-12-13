import { cleanup, signal, Sound, View } from "nsh";
import type { VoiceCatalogEntry, VoiceCredential, VoiceInfo, VoiceModelInfo, VoiceStatus } from "pairidaeza/native";
import { Disclosure } from "../../../components/Disclosure";
import { Field } from "../../../components/Field";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { Notice } from "../../../components/Notice";
import { SelectField } from "../../../components/SelectField";
import { SettingsGroup } from "../../../components/SettingsGroup";
import { SettingsRow } from "../../../components/SettingsRow";
import { Spinner } from "../../../components/Spinner";
import { SwitchSetting } from "../../../components/SwitchSetting";
import { TextButton } from "../../../components/TextButton";
import { toast } from "../../../components/Toast";
import { errorText } from "../../../lib/requests";
import { currentPreferences, setPreference } from "../../preferences";
import { setSettingsBusy } from "../../settings";
import { DatalistInput } from "../components/DatalistInput";
import {
  type ConnectRequest,
  connect as connectVoice,
  disconnect as disconnectVoice,
  readCatalog,
  readCredentials,
  readModels,
  readStatus,
  readVoices,
  setSpeechModel as saveSpeechModelRequest,
  setVoice as saveVoice,
  speak,
  voiceSpace,
} from "../state";
import { VoiceModelConnectionActions } from "./VoiceModelConnectionActions";

// Ported from rakazo VoiceSettingsOverlay.tsx (account scope); line numbers below are that file's.
const SELF_HOSTED = "openai-compatible";
const URL_PLACEHOLDER = "http://192.168.1.10:8880/v1";
const DEFAULT_TTS_MODEL = "mlx-community/Kokoro-82M-bf16";
const DEFAULT_STT_MODEL = "mlx-community/whisper-large-v3-turbo-asr-fp16";
const MIN_KEY_LENGTH = 8;
const SAMPLE = "Hi, this is how I'll sound when I read replies out loud.";
// The Speech model picker's "Default" item stands for the empty model; the picker ignores an empty item value.
const DEFAULT_MODEL = "default";

type Pending = "connect" | "disconnect" | "voice" | "test" | null;

/** The base URL as the server stores it (rakazo `normalizeOpenAiCompatibleBaseUrl`), or null while it is not one yet. */
function normalized(raw: string): string | null {
  try {
    const url = new URL(raw.trim());
    if (url.protocol !== "http:" && url.protocol !== "https:") return null;
    let path = url.pathname.replace(/\/+$/u, "").replace(/\/(?:chat\/completions|completions|responses|models|embeddings)$/iu, "");
    if (!path.split("/").some((segment) => /^v\d+[a-z]*$/u.test(segment))) path = path ? `${path}/v1` : "/v1";
    return `${url.origin}${path}`;
  } catch {
    return null;
  }
}

/** Settings > Voice, or a space's own voice with `spaceId`, embedded in that space's settings (VoiceSettingsOverlay.tsx `scope`);
 * embedded, its busy state goes to `onBusyChange` instead of settings. */
export function VoiceSettings(props: { spaceId?: string; onBusyChange?: (busy: boolean) => void } = {}) {
  const inSpace = props.spaceId !== undefined;
  voiceSpace.set(props.spaceId ?? null);
  const reportBusy = props.onBusyChange ?? setSettingsBusy;
  const catalog = signal<VoiceCatalogEntry[]>([]);
  const credentials = signal<VoiceCredential[]>([]);
  const status = signal<VoiceStatus | null>(null);
  const provider = signal("");
  const voices = signal<{ provider: string; voices: VoiceInfo[] }>({ provider: "", voices: [] });
  const models = signal<{ provider: string; models: VoiceModelInfo[] }>({ provider: "", models: [] });
  const apiKey = signal("");
  const voiceId = signal("");
  const speechModel = signal("");
  const baseUrl = signal("");
  const ttsModel = signal("");
  const sttModel = signal("");
  // Undefined shows the saved vocabulary of the server that receives the recording (rakazo `savedVoiceTranscriptionVocabulary`).
  const vocabulary = signal<string | undefined>(undefined);
  const sttBaseUrl = signal("");
  const sttApiKey = signal("");
  const loading = signal(true);
  const pending = signal<Pending>(null);
  const error = signal<string | null>(null);
  // With a model connection on offer, the key form stays folded until asked for.
  const keyShownFor = signal<string | null>(null);
  let voicesRequest = 0;
  cleanup(() => {
    reportBusy(false);
    voiceSpace.set(null);
  });

  const busy = () => pending() !== null;
  const markPending = (next: Pending) => {
    pending.set(next);
    reportBusy(next !== null);
  };
  const selected = () => catalog().find((entry) => entry.id === provider()) ?? catalog()[0];
  const credential = () => credentials().find((entry) => entry.provider === provider());
  const providerVoices = () => (voices().provider === provider() ? voices().voices : []);
  const speechModelChoices = () => (models().provider === provider() ? models().models : []);
  const selfHosted = () => selected()?.id === SELF_HOSTED;
  const keyless = () => Boolean(selected()?.keyless);
  // A provider that lists its models lists each model's voices, so typing is the way out only when a model names none.
  const typedVoice = () => Boolean(selected()?.freeformVoice) && (!selected()?.speechModels || providerVoices().length === 0);
  const hiddenSelfHosted = () =>
    !catalog().some((entry) => entry.id === SELF_HOSTED) && credentials().some((entry) => entry.provider === SELF_HOSTED);
  const voiceOptions = () =>
    (providerVoices().length ? providerVoices() : voiceId() ? [{ id: voiceId(), label: voiceId(), description: null }] : []).map(
      (voice) => ({
        value: voice.id,
        title: voice.description ? `${voice.label} (${voice.description})` : voice.label,
      }),
    );
  // Offers a Models connection and omits the one already serving voice (rakazo `voiceConnectionForm`).
  const choices = () => selected()?.modelConnections ?? [];
  const linked = () => {
    const bound = credential()?.modelCredentialId;
    return credential()?.hasKey === false && (bound ? choices().some((choice) => choice.id === bound) : choices().length > 0);
  };
  const modelConnections = () => {
    const bound = credential()?.modelCredentialId;
    if (linked() && bound) return choices().filter((choice) => choice.id !== bound);
    if (linked() && !bound && choices().length === 1) return [];
    return choices();
  };
  const modelSignIn = () => (choices().length ? undefined : (selected()?.modelSignIn ?? undefined));
  const serverEndpoint = () => Boolean(selected()?.serverEndpoint ?? credential()?.endpoint);
  const canConnect = () => keyless() || (serverEndpoint() ? baseUrl().trim().length > 0 : apiKey().trim().length >= MIN_KEY_LENGTH);
  const offersModelConnection = () => modelConnections().length > 0 || Boolean(modelSignIn());
  const keyFolded = () => !linked() && !credential()?.hasKey && offersModelConnection() && keyShownFor() !== selected()?.id;
  const savedVocabulary = () => {
    const saved = credential();
    if (!saved?.transcriptionVocabulary) return "";
    return normalized(sttBaseUrl().trim() || baseUrl()) === (saved.sttEndpoint || saved.endpoint) ? saved.transcriptionVocabulary : "";
  };

  /** Fills the form from the provider's saved connection; voices load without blocking the form (rakazo `showProvider`). */
  async function showProvider(next: string, saved: VoiceCredential[]) {
    const request = ++voicesRequest;
    const cred = saved.find((entry) => entry.provider === next);
    provider.set(next);
    voices.set({ provider: next, voices: [] });
    voiceId.set(cred?.voiceId ?? "");
    speechModel.set(cred?.speechModel ?? "");
    baseUrl.set(cred?.endpoint ?? "");
    ttsModel.set(cred?.ttsModel ?? "");
    sttModel.set(cred?.sttModel ?? "");
    vocabulary.set(undefined);
    sttBaseUrl.set(cred?.sttEndpoint ?? "");
    if (!cred) return;
    const entry = catalog().find((item) => item.id === next);
    if (entry?.speechModels)
      void readModels(next).then(
        (listed) => models.set({ provider: next, models: listed }),
        () => undefined,
      );
    const listed = await readVoices(next);
    if (request !== voicesRequest) return;
    voices.set({ provider: next, voices: listed });
    if (!cred.voiceId && listed[0]) voiceId.set(listed[0].id);
  }

  /** Reads the catalog, connections and status again, keeping the provider on screen (rakazo `refresh`). */
  async function refresh(next?: string) {
    const [nextCatalog, nextCredentials, nextStatus] = await Promise.all([readCatalog(), readCredentials(), readStatus()]);
    catalog.set(nextCatalog);
    credentials.set(nextCredentials);
    status.set(nextStatus);
    const chosen =
      [next, provider(), nextStatus.provider].find((id) => id && nextCatalog.some((entry) => entry.id === id)) ?? nextCatalog[0]?.id ?? "";
    await showProvider(chosen, nextCredentials);
  }

  void refresh()
    .catch((failure) => error.set(errorText(failure, "Could not load voice settings")))
    .finally(() => loading.set(false));

  async function chooseProvider(next: string) {
    apiKey.set("");
    sttApiKey.set("");
    error.set(null);
    const cred = credentials().find((entry) => entry.provider === next);
    // A keyless option has nothing to connect; choosing it turns voice on (VoiceSettingsOverlay.tsx:296-317).
    if (catalog().find((entry) => entry.id === next)?.keyless && cred?.voiceId && status()?.provider !== next) {
      markPending("voice");
      try {
        status.set(await saveVoice(cred.voiceId, next));
      } catch (failure) {
        error.set(errorText(failure, "Could not save that voice"));
        return;
      } finally {
        markPending(null);
      }
    }
    await showProvider(next, credentials()).catch((failure) => error.set(errorText(failure, "Could not load voice settings")));
  }

  /** Connects with the key form, or through the account's model connection when given one. */
  async function connect(modelCredentialId?: string) {
    const entry = selected();
    if (!entry || (!modelCredentialId && !canConnect())) return;
    error.set(null);
    const request: ConnectRequest = {
      apiKey: modelCredentialId ? "" : apiKey().trim(),
      ...(modelCredentialId ? { modelCredentialId } : {}),
      ...(voiceId() ? { voiceId: voiceId() } : {}),
      ...(entry.speechModel ? { speechModel: speechModel().trim() } : {}),
      ...(selfHosted()
        ? {
            baseUrl: baseUrl().trim(),
            ...(ttsModel().trim() ? { ttsModel: ttsModel().trim() } : {}),
            ...(sttModel().trim() ? { sttModel: sttModel().trim() } : {}),
            ...(entry.transcriptionVocabulary && vocabulary() !== undefined ? { transcriptionVocabulary: vocabulary() } : {}),
            sttBaseUrl: sttBaseUrl().trim(),
            sttApiKey: sttApiKey().trim(),
          }
        : {}),
    };
    markPending("connect");
    try {
      try {
        await connectVoice(entry.id, request);
      } catch (failure) {
        error.set(errorText(failure, "Could not connect this voice provider"));
        return;
      }
      apiKey.set("");
      sttApiKey.set("");
      toast(`Connected ${entry.name}`);
      // The connect is saved; a failed read after it only leaves the form behind.
      await refresh(entry.id).catch((failure) => error.set(errorText(failure, "Could not load voice settings")));
    } finally {
      markPending(null);
    }
  }

  async function disconnect(id = credential()?.provider) {
    if (!id) return;
    error.set(null);
    markPending("disconnect");
    try {
      try {
        await disconnectVoice(id);
      } catch (failure) {
        error.set(errorText(failure, "Could not disconnect this voice provider"));
        return;
      }
      apiKey.set("");
      sttApiKey.set("");
      await refresh(id).catch((failure) => error.set(errorText(failure, "Could not load voice settings")));
    } finally {
      markPending(null);
    }
  }

  async function chooseVoice(next: string) {
    voiceId.set(next);
    if (!credential()) return;
    markPending("voice");
    error.set(null);
    try {
      try {
        status.set(await saveVoice(next, selected()?.id));
      } catch (failure) {
        error.set(errorText(failure, "Could not save that voice"));
        return;
      }
      await refresh(selected()?.id).catch((failure) => error.set(errorText(failure, "Could not load voice settings")));
    } finally {
      markPending(null);
    }
  }

  async function saveSpeechModel(value = speechModel()) {
    const saved = credential();
    const entry = selected();
    if (!saved || !entry?.speechModel) return;
    const next = value.trim();
    if (next === saved.speechModel) return;
    error.set(null);
    markPending("voice");
    try {
      const updated = await saveSpeechModelRequest(entry.id, next);
      speechModel.set(updated.speechModel);
      // The server moved the voice to one the new model has.
      voiceId.set(updated.voiceId);
      credentials.update((all) => all.map((item) => (item.id === updated.id ? updated : item)));
    } catch (failure) {
      error.set(errorText(failure, "Could not save that speech model"));
      return;
    } finally {
      markPending(null);
    }
    if (entry.speechModels) {
      const request = ++voicesRequest;
      await readVoices(entry.id).then(
        (listed) => request === voicesRequest && voices.set({ provider: entry.id, voices: listed }),
        (failure) => {
          if (request !== voicesRequest) return;
          voices.set({ provider: entry.id, voices: [] });
          error.set(errorText(failure, "Could not load voice settings"));
        },
      );
    }
  }

  async function testVoice() {
    error.set(null);
    markPending("test");
    try {
      const { audio, servedVoice } = await speak(SAMPLE);
      const sound = await Sound.load(audio);
      sound.play();
      toast(
        servedVoice ? `That voice isn't offered by this server, so it used ${servedVoice} instead.` : "If you heard that, voice is ready.",
      );
    } catch (failure) {
      error.set(errorText(failure, "Could not play a test clip"));
    } finally {
      markPending(null);
    }
  }

  return (
    <View class="gap-4" testID="voice-settings">
      <If when={loading() && catalog().length === 0}>
        <View class="items-center py-10" accessibilityLabel="Loading voice providers…">
          <Spinner size={20} tone="muted-foreground" />
        </View>
      </If>
      <If when={error()}>{(message) => <Notice>{message()}</Notice>}</If>
      <If when={catalog().length > 0}>
        <SettingsGroup>
          <>
            <SettingsRow
              first
              label="Provider"
              control={
                <>
                  <SelectField
                    label="Provider"
                    value={provider()}
                    disabled={busy()}
                    items={catalog().map((entry) => ({
                      value: entry.id,
                      title: credentials().some((cred) => cred.provider === entry.id) ? `${entry.name} (Connected)` : entry.name,
                    }))}
                    onChange={(next) => void chooseProvider(next)}
                  />
                  {/* A space's own copy picks among the account's connections; only the account connects or disconnects (:368, :609). */}
                  <If when={credential() && !inSpace}>
                    <TextButton
                      variant="secondary"
                      label={pending() === "disconnect" ? "Disconnecting…" : keyless() ? "Turn off" : "Disconnect"}
                      disabled={busy()}
                      onPress={() => void disconnect()}
                    />
                  </If>
                </>
              }
            >
              <View class="mt-3">
                <If when={hiddenSelfHosted() && !inSpace}>
                  <View class="flex-row">
                    <TextButton
                      variant="ghost"
                      label="Disconnect Self-hosted"
                      disabled={busy()}
                      onPress={() => void disconnect(SELF_HOSTED)}
                    />
                  </View>
                </If>
                <If when={!inSpace || !credential()}>
                  <VoiceModelConnectionActions
                    choices={modelConnections()}
                    linked={linked()}
                    disabled={busy()}
                    onChoose={(id) => void connect(id)}
                  />
                  <If when={keyFolded()}>
                    <View class="mt-5">
                      <Disclosure
                        variant="summary"
                        labelClass="text-[13px] leading-[1.5] text-muted-foreground"
                        label="Or paste an API key"
                        open={false}
                        onToggle={() => keyShownFor.set(selected()?.id ?? null)}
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
                          value={baseUrl()}
                          onChange={({ value }) => baseUrl.set(value)}
                          placeholder={URL_PLACEHOLDER}
                          autoCapitalize="none"
                          autoCorrect={false}
                          autoComplete="off"
                        />
                      </Field>
                    </View>
                  </If>
                  <If when={!(keyless() || linked() || keyFolded())}>
                    <View class="mt-5">
                      <Field label="API key">
                        <Input
                          accessibilityLabel="API key"
                          masked
                          value={apiKey()}
                          onChange={({ value }) => apiKey.set(value)}
                          placeholder={selfHosted() ? "Optional" : credential() ? "Paste a replacement key" : "Paste your API key"}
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
                          value={ttsModel()}
                          onChange={({ value }) => ttsModel.set(value)}
                          placeholder={DEFAULT_TTS_MODEL}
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
                          value={sttModel()}
                          onChange={({ value }) => sttModel.set(value)}
                          placeholder={DEFAULT_STT_MODEL}
                          maxLength={200}
                          autoCapitalize="none"
                          autoCorrect={false}
                          autoComplete="off"
                        />
                      </Field>
                    </View>
                    <If when={selected()?.transcriptionVocabulary}>
                      <View class="mt-5">
                        <Field label="Transcription vocabulary">
                          <Input
                            accessibilityLabel="Transcription vocabulary"
                            value={vocabulary() ?? savedVocabulary()}
                            onChange={({ value }) => vocabulary.set(value)}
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
                          value={sttBaseUrl()}
                          onChange={({ value }) => sttBaseUrl.set(value)}
                          placeholder={baseUrl().trim() || URL_PLACEHOLDER}
                          autoCapitalize="none"
                          autoCorrect={false}
                          autoComplete="off"
                        />
                      </Field>
                    </View>
                    <If when={sttBaseUrl().trim().length > 0}>
                      <View class="mt-5">
                        <Field label="Transcription API key">
                          <Input
                            accessibilityLabel="Transcription API key"
                            masked
                            value={sttApiKey()}
                            onChange={({ value }) => sttApiKey.set(value)}
                            placeholder="Optional"
                            autoCapitalize="none"
                            autoCorrect={false}
                            autoComplete="new-password"
                          />
                        </Field>
                      </View>
                    </If>
                  </If>
                  <If when={!((keyless() && credential()) || linked() || keyFolded())}>
                    <View class="mt-3 flex-row">
                      <TextButton
                        variant={offersModelConnection() ? "default" : "primary"}
                        label={
                          pending() === "connect"
                            ? "Connecting…"
                            : keyless()
                              ? "Turn on"
                              : credential() && selfHosted()
                                ? "Reconnect"
                                : credential()
                                  ? "Replace key"
                                  : "Connect"
                        }
                        disabled={busy() || !canConnect()}
                        onPress={() => void connect()}
                      />
                    </View>
                  </If>
                </If>
              </View>
            </SettingsRow>
            <If when={credential()}>
              <SettingsRow
                label="Voice"
                control={
                  <>
                    <If
                      when={typedVoice()}
                      else={
                        <SelectField
                          label="Voice"
                          value={voiceId()}
                          disabled={busy()}
                          items={voiceOptions()}
                          onChange={(next) => void chooseVoice(next)}
                        />
                      }
                    >
                      <DatalistInput
                        label="Voice"
                        class="w-56"
                        items={voiceOptions()}
                        value={voiceId()}
                        disabled={busy()}
                        onInput={(text) => voiceId.set(text)}
                        onCommit={(text) => {
                          const next = text.trim();
                          if (next && next !== credential()?.voiceId) void chooseVoice(next);
                        }}
                      />
                    </If>
                    <IconButton
                      icon="play"
                      label={pending() === "test" ? "Playing…" : "Hear a sample"}
                      loading={pending() === "test"}
                      disabled={busy() || !status()?.ready}
                      onPress={() => void testVoice()}
                    />
                  </>
                }
              />
            </If>
            <If when={credential() && selected()?.speechModel}>
              <SettingsRow
                label="Speech model"
                control={
                  <If
                    when={selected()?.speechModels && speechModelChoices().length > 0}
                    else={
                      <View class="w-56">
                        <Input
                          accessibilityLabel="Speech model"
                          readonly={busy()}
                          value={speechModel()}
                          onChange={({ value }) => speechModel.set(value)}
                          onBlur={() => void saveSpeechModel()}
                          placeholder="Optional"
                          maxLength={64}
                          autoCapitalize="none"
                          autoCorrect={false}
                          autoComplete="off"
                        />
                      </View>
                    }
                  >
                    <SelectField
                      label="Speech model"
                      value={speechModel() || DEFAULT_MODEL}
                      disabled={busy()}
                      items={[
                        { value: DEFAULT_MODEL, title: "Default" },
                        ...(speechModel() && !speechModelChoices().some((model) => model.id === speechModel())
                          ? [{ value: speechModel(), title: speechModel() }]
                          : []),
                        ...speechModelChoices().map((model) => ({ value: model.id, title: model.label })),
                      ]}
                      onChange={(next) => {
                        const value = next === DEFAULT_MODEL ? "" : next;
                        speechModel.set(value);
                        void saveSpeechModel(value);
                      }}
                    />
                  </If>
                }
              />
            </If>
            <If when={!inSpace}>
              <SwitchSetting
                label="Detect call language automatically"
                checked={currentPreferences().callAutoLanguage}
                onChange={(on) => void setPreference("callAutoLanguage", on).catch(() => toast("Could not save"))}
              />
            </If>
          </>
        </SettingsGroup>
      </If>
    </View>
  );
}
