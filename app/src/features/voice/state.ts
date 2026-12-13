import { signal } from "nsh";
import { RequestError, send } from "../../lib/auth";
import { answer } from "../../lib/requests";
import {
  type VoiceCatalogEntry,
  type VoiceCredential,
  VoiceDecoder,
  type VoiceInfo,
  type VoiceModelInfo,
  type VoiceStatus,
} from "pairidaeza/native";

/** The account's voice, or a space's own for the caller while `voiceSpace` names it (rakazo `voice.*` with scope "account" or
 * "space"). Disconnecting is the account's: a space has no disconnect route. */
export const voiceSpace = signal<string | null>(null);
const ME = "/api/v1/me/voice";
const base = () => {
  const space = voiceSpace();
  return space ? `/api/v1/spaces/${encodeURIComponent(space)}/voice` : ME;
};
const provider = (id: string) => `${base()}/providers/${encodeURIComponent(id)}`;

export const readCatalog = async (abort?: AbortSignal): Promise<VoiceCatalogEntry[]> =>
  VoiceDecoder.catalog(await answer("/api/v1/voice/catalog", "GET", undefined, abort));
export const readCredentials = async (abort?: AbortSignal): Promise<VoiceCredential[]> =>
  VoiceDecoder.credentials(await answer(`${base()}/credentials`, "GET", undefined, abort));
export const readStatus = async (abort?: AbortSignal): Promise<VoiceStatus> =>
  VoiceDecoder.status(await answer(`${base()}/status`, "GET", undefined, abort));
export const readVoices = async (id: string): Promise<VoiceInfo[]> => VoiceDecoder.voices(await answer(`${provider(id)}/voices`));
export const readModels = async (id: string): Promise<VoiceModelInfo[]> => VoiceDecoder.models(await answer(`${provider(id)}/models`));

/** What a connect sends: the key or model connection, and the self-hosted server's fields. */
export type ConnectRequest = {
  apiKey: string;
  modelCredentialId?: string;
  voiceId?: string;
  speechModel?: string;
  baseUrl?: string;
  ttsModel?: string;
  sttModel?: string;
  transcriptionVocabulary?: string;
  sttBaseUrl?: string;
  sttApiKey?: string;
};

export const connect = async (id: string, request: ConnectRequest): Promise<VoiceCredential> =>
  VoiceDecoder.credential(await answer(provider(id), "PUT", request));
export async function disconnect(id: string): Promise<void> {
  await answer(`${ME}/providers/${encodeURIComponent(id)}`, "DELETE");
}
export const setVoice = async (voiceId: string, providerId?: string): Promise<VoiceStatus> =>
  VoiceDecoder.status(await answer(`${base()}/voice`, "PUT", { voiceId, ...(providerId ? { provider: providerId } : {}) }));
export const setSpeechModel = async (id: string, speechModel: string): Promise<VoiceCredential> =>
  VoiceDecoder.credential(await answer(`${provider(id)}/speech-model`, "PUT", { speechModel }));

/** Speaks `text` with the voice: the audio, and the voice the server spoke with when it used another. */
export async function speak(text: string): Promise<{ audio: Uint8Array; servedVoice: string | null }> {
  let response: Response;
  try {
    response = await send(`${base()}/speak`, "POST", { text });
  } catch {
    throw new RequestError("network");
  }
  if (!response.ok) throw new RequestError("http", response.status);
  return { audio: new Uint8Array(await response.arrayBuffer()), servedVoice: response.headers.get("x-voice-id") };
}
