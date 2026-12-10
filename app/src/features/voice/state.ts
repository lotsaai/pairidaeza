import { signal } from "nsh";
import { VoiceDecoder, type Bootstrap, type VoiceState } from "pairidaeza/native";
import { mockDocument } from "../../lib/fixtures";

const document = mockDocument<VoiceState>("voice", (text) => VoiceDecoder.decode(text));
const state = signal<VoiceState>({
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

export function loadVoice(bootstrap: Bootstrap): void {
  if (document.load(bootstrap.user.id, bootstrap.documents.voice)) state.set(bootstrap.documents.voice.state);
}
export const voiceState = () => state();

const revisions = new Map<keyof VoiceState, number>();
export async function setVoiceSetting<K extends keyof VoiceState>(key: K, value: VoiceState[K]): Promise<void> {
  const before = state()[key];
  if (before === value) return;
  const revision = (revisions.get(key) ?? 0) + 1;
  revisions.set(key, revision);
  state.update((current) => ({ ...current, [key]: value }));
  try {
    await document.patch({ [key]: value });
  } catch (error) {
    if (revisions.get(key) === revision) state.update((current) => ({ ...current, [key]: before }));
    throw error;
  }
}

/** Runs `compute` on the store's state when the PATCH's turn comes, sends its changes, and keeps them once the server confirmed. */
async function confirmed(compute: (current: VoiceState) => Partial<VoiceState>): Promise<void> {
  let changes: Partial<VoiceState> = {};
  await document.patch(() => (changes = compute(state())));
  state.update((value) => ({ ...value, ...changes }));
}

export const connectProvider = (
  id: string,
  via?: string,
  form?: Partial<Pick<VoiceState, "serverUrl" | "ttsModel" | "sttModel" | "sttServerUrl" | "vocabulary">>,
): Promise<void> =>
  confirmed((current) => {
    const { [id]: _unlinked, ...linked } = current.linked;
    const first = current.voices[id]?.[0]?.value;
    return {
      ...form,
      connected: current.connected.includes(id) ? current.connected : [...current.connected, id],
      linked: via ? { ...linked, [id]: via } : linked,
      voice: current.voice[id] || !first ? current.voice : { ...current.voice, [id]: first },
    };
  });

export const disconnectProvider = (id: string): Promise<void> =>
  confirmed((current) => {
    const { [id]: _unlinked, ...linked } = current.linked;
    const { [id]: _voice, ...voice } = current.voice;
    return {
      connected: current.connected.filter((item) => item !== id),
      linked,
      voice,
      ...(id === "openai-compatible" ? { serverUrl: "", ttsModel: "", sttModel: "", sttServerUrl: "", vocabulary: "" } : {}),
    };
  });

export const startSignIn = (id: string): Promise<void> => confirmed((current) => ({ oauth: current.signIn[id]?.begin ?? null }));

export const finishSignIn = (id: string): Promise<void> =>
  confirmed((current) => {
    const saved = current.signIn[id]?.saved;
    return saved
      ? {
          oauth: null,
          providers: current.providers.map((item) =>
            item.value === id ? { ...item, modelConnections: [...(item.modelConnections ?? []), saved] } : item,
          ),
          connected: current.connected.includes(id) ? current.connected : [...current.connected, id],
          linked: { ...current.linked, [id]: saved.value },
        }
      : { oauth: null };
  });
