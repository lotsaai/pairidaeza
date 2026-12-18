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

/** A space's own voice settings, or the person's own when `space` is undefined. */
type Space = string | undefined;

const ME = "/api/v1/me/voice";
const base = (space: Space) => (space ? `/api/v1/spaces/${encodeURIComponent(space)}/voice` : ME);
const provider = (space: Space, id: string) => `${base(space)}/providers/${encodeURIComponent(id)}`;

export const readCatalog = async (abort?: AbortSignal): Promise<VoiceCatalogEntry[]> =>
  VoiceDecoder.catalog(await answer("/api/v1/voice/catalog", "GET", undefined, abort));
export const readCredentials = async (space: Space, abort?: AbortSignal): Promise<VoiceCredential[]> =>
  VoiceDecoder.credentials(await answer(`${base(space)}/credentials`, "GET", undefined, abort));
export const readStatus = async (space: Space, abort?: AbortSignal): Promise<VoiceStatus> =>
  VoiceDecoder.status(await answer(`${base(space)}/status`, "GET", undefined, abort));
export const readVoices = async (space: Space, id: string, abort?: AbortSignal): Promise<VoiceInfo[]> =>
  VoiceDecoder.voices(await answer(`${provider(space, id)}/voices`, "GET", undefined, abort));
export const readModels = async (space: Space, id: string, abort?: AbortSignal): Promise<VoiceModelInfo[]> =>
  VoiceDecoder.models(await answer(`${provider(space, id)}/models`, "GET", undefined, abort));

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

export const connect = async (space: Space, id: string, request: ConnectRequest): Promise<VoiceCredential> =>
  VoiceDecoder.credential(await answer(provider(space, id), "PUT", request));
export async function disconnect(id: string): Promise<void> {
  await answer(`${ME}/providers/${encodeURIComponent(id)}`, "DELETE");
}
export const setVoice = async (space: Space, voiceId: string, providerId?: string): Promise<VoiceStatus> =>
  VoiceDecoder.status(await answer(`${base(space)}/voice`, "PUT", { voiceId, ...(providerId ? { provider: providerId } : {}) }));
export const setSpeechModel = async (space: Space, id: string, speechModel: string): Promise<VoiceCredential> =>
  VoiceDecoder.credential(await answer(`${provider(space, id)}/speech-model`, "PUT", { speechModel }));

export async function speak(space: Space, text: string): Promise<{ audio: Uint8Array; servedVoice: string | null }> {
  let response: Response;
  try {
    response = await send(`${base(space)}/speak`, "POST", { text });
  } catch {
    throw new RequestError("network");
  }
  if (!response.ok) throw new RequestError("http", response.status);
  return { audio: new Uint8Array(await response.arrayBuffer()), servedVoice: response.headers.get("x-voice-id") };
}
