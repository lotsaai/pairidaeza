//! The speech providers voice connects to (rakazo `voice-providers.ts` and each `providers/voice/*`): what Settings lists for each, and
//! the requests that check a key, list voices and speech models, and speak.

use std::{env::temp_dir, path::Path, process::Stdio, time::Duration};

use lazy_regex::{Lazy, Regex, lazy_regex};
use protocol::{SELF_HOSTED_VOICE, VoiceCatalogEntry, VoiceInfo, VoiceModelInfo};
use reqwest::{Client, RequestBuilder, Response, StatusCode, header::CONTENT_TYPE};
use serde_json::{Value, from_slice, json};
use tokio::{fs, io::AsyncWriteExt, process::Command, time::timeout};
use uuid::Uuid;

use super::server::{Server, fallback_voices, kokoro_lang_code, parse_voice_list, rejects_key, suggested_voices};
use crate::{Error, Result};

/// The most bytes of audio a provider may answer (rakazo `MAX_VOICE_AUDIO_BYTES`).
const AUDIO_MAX: usize = 16 * 1024 * 1024;

/// The most bytes of JSON a provider may answer (rakazo `MAX_VOICE_JSON_BYTES`).
const JSON_MAX: usize = 1024 * 1024;

/// How long a key check or a listing may take.
const LIST_TIMEOUT: Duration = Duration::from_secs(20);

/// How long speaking may take.
const SPEAK_TIMEOUT: Duration = Duration::from_secs(60);

/// How long a self-hosted server may take to list its voices.
const SERVER_LIST_TIMEOUT: Duration = Duration::from_secs(15);

/// A header-safe speech model id (rakazo `isSpeechModelId`).
static SPEECH_MODEL_ID: Lazy<Regex> = lazy_regex!(r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,63}$");

/// OpenAI's own words for an account that cannot pay, which it also answers with 429.
static BILLING: Lazy<Regex> = lazy_regex!(r"(?i)\bcredits?\b|billing|exceeded your current quota|paid subscription|account is not active");

/// A refusal of the audio format a model cannot make.
static FORMAT_REFUSAL: Lazy<Regex> = lazy_regex!(r"(?i)\b(?:mp3|mpeg|pcm|format)\b");

/// xAI's words for a key it does not know, which it answers with 400.
static XAI_BAD_KEY: Lazy<Regex> = lazy_regex!(r"(?i)\b(?:incorrect|invalid) api key\b");

/// xAI's words for an account that cannot pay, which it answers with 403.
static XAI_BILLING: Lazy<Regex> = lazy_regex!(r"(?i)\bcredits?\b|billing|paid subscription|account is not active");

/// Where `say` is on a Mac.
const SAY: &str = "/usr/bin/say";

/// OpenAI's voices, which it does not list (rakazo `OPENAI_VOICES`).
const OPENAI_VOICES: [(&str, &str, Option<&str>); 13] = [
  ("alloy", "Alloy", Some("Neutral")),
  ("ash", "Ash", Some("Clear")),
  ("ballad", "Ballad", Some("Warm")),
  ("cedar", "Cedar", None),
  ("coral", "Coral", Some("Bright")),
  ("echo", "Echo", Some("Even")),
  ("fable", "Fable", Some("Narrative")),
  ("marin", "Marin", None),
  ("onyx", "Onyx", Some("Deep")),
  ("nova", "Nova", Some("Energetic")),
  ("sage", "Sage", Some("Calm")),
  ("shimmer", "Shimmer", Some("Soft")),
  ("verse", "Verse", Some("Expressive")),
];

/// A speech provider this server has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Provider {
  MacOs,
  ElevenLabs,
  OpenAi,
  Cartesia,
  FishAudio,
  Xai,
  OpenRouter,
  SelfHosted,
}

/// What reaches a provider: nothing, its key, or a self-hosted server's settings.
#[derive(Clone, Debug)]
pub(crate) enum Access {
  /// The provider needs no key.
  Keyless,
  /// The key, the person's or the one of the model connection voice uses.
  Key(String),
  /// A self-hosted server.
  Server(Server),
}

impl Access {
  fn key(&self) -> &str {
    match self {
      Self::Key(key) => key,
      Self::Keyless | Self::Server(_) => "",
    }
  }
}

/// Spoken audio.
#[derive(Debug)]
pub struct Clip {
  /// The audio file.
  pub bytes: Vec<u8>,
  /// Its type.
  pub mime: &'static str,
  /// The voice spoken with, when the provider used another than the one asked for.
  pub voice_id: Option<String>,
}

/// Whether `value` is a speech model id a header can carry.
pub(crate) fn speech_model_id(value: &str) -> bool {
  SPEECH_MODEL_ID.is_match(value)
}

impl Provider {
  /// Every provider, in the order Settings lists them.
  pub(crate) const ALL: [Self; 8] = [
    Self::MacOs,
    Self::ElevenLabs,
    Self::OpenAi,
    Self::Cartesia,
    Self::FishAudio,
    Self::Xai,
    Self::OpenRouter,
    Self::SelfHosted,
  ];

  /// The provider of `id` this server can run.
  pub(crate) fn of(id: &str) -> Result<Self> {
    Self::ALL
      .into_iter()
      .find(|provider| provider.id() == id && provider.available())
      .ok_or(Error::UnknownVoiceProvider)
  }

  pub(crate) const fn id(self) -> &'static str {
    match self {
      Self::MacOs => "macos",
      Self::ElevenLabs => "elevenlabs",
      Self::OpenAi => "openai",
      Self::Cartesia => "cartesia",
      Self::FishAudio => "fish-audio",
      Self::Xai => "xai",
      Self::OpenRouter => "openrouter",
      Self::SelfHosted => SELF_HOSTED_VOICE,
    }
  }

  pub(crate) const fn name(self) -> &'static str {
    match self {
      Self::MacOs => "Server (Mac)",
      Self::ElevenLabs => "ElevenLabs",
      Self::OpenAi => "OpenAI",
      Self::Cartesia => "Cartesia",
      Self::FishAudio => "Fish Audio",
      Self::Xai => "xAI",
      Self::OpenRouter => "OpenRouter",
      Self::SelfHosted => "Self-hosted",
    }
  }

  /// Whether this server can run it: `say` only on a Mac.
  pub(crate) fn available(self) -> bool {
    self != Self::MacOs || (cfg!(target_os = "macos") && Path::new(SAY).exists())
  }

  /// It needs no key.
  pub(crate) const fn keyless(self) -> bool {
    matches!(self, Self::MacOs)
  }

  /// One of the account's model connections to it can stand in for the key.
  pub(crate) const fn model_connection(self) -> bool {
    matches!(self, Self::Xai | Self::OpenRouter)
  }

  /// The connection takes a speech model id.
  pub(crate) const fn speech_model(self) -> bool {
    matches!(self, Self::ElevenLabs | Self::FishAudio | Self::OpenRouter)
  }

  /// It lists its speech models.
  pub(crate) const fn speech_models(self) -> bool {
    matches!(self, Self::OpenRouter)
  }

  /// It transcribes speech too.
  pub(crate) const fn transcribe(self) -> bool {
    !matches!(self, Self::MacOs | Self::Cartesia)
  }

  /// What Settings lists for it, before the account's model connections.
  pub(crate) fn catalog(self) -> VoiceCatalogEntry {
    let description = match self {
      Self::MacOs => "Voices installed on the Mac running the server.",
      Self::ElevenLabs => "Highest quality and cloning. Flash v2.5 for conversational calls.",
      Self::OpenAi => "Simple TTS plus Whisper-class transcription. Reuse an OpenAI key.",
      Self::Cartesia => "Lowest-latency Sonic voices for interruptible calls.",
      Self::FishAudio => "Voice models, cloning, and expressive speech with optional transcription.",
      Self::Xai => "Expressive Grok voices and transcription, with a key or a Grok sign-in.",
      Self::OpenRouter => "Speech and transcription from many providers, with one key.",
      Self::SelfHosted => "Any OpenAI-compatible speech server, like Kokoro or Whisper.",
    };
    let flag = |on: bool| on.then_some(true);
    VoiceCatalogEntry {
      id: self.id().to_owned(),
      name: self.name().to_owned(),
      description: description.to_owned(),
      transcribe: self.transcribe(),
      transcription_vocabulary: flag(self == Self::SelfHosted),
      keyless: flag(self.keyless()),
      server_endpoint: flag(self == Self::SelfHosted),
      speech_model: flag(self.speech_model()),
      model_connection: flag(self.model_connection()),
      model_connections: None,
      model_sign_in: None,
      languages: flag(self == Self::FishAudio),
      speech_models: flag(self.speech_models()),
      freeform_voice: flag(matches!(self, Self::OpenRouter | Self::SelfHosted)),
    }
  }

  /// Checks the key reaches the provider (rakazo `verify`).
  ///
  /// # Errors
  /// Returns the provider's refusal, or that it could not be reached, as the person reads it.
  pub(crate) async fn verify(self, http: &Client, access: &Access) -> Result<()> {
    let key = access.key();
    match (self, access) {
      (Self::MacOs, _) => {
        if installed_voices().await.is_ok_and(|voices| !voices.is_empty()) {
          Ok(())
        } else {
          Err(Error::VoiceRefused {
            message: "No voices are installed.".to_owned(),
          })
        }
      }
      (Self::ElevenLabs, _) => verify_get(http.get("https://api.elevenlabs.io/v1/voices").header("xi-api-key", key), self).await,
      (Self::OpenAi, _) => verify_get(http.get("https://api.openai.com/v1/models").bearer_auth(key), self).await,
      (Self::Cartesia, _) => verify_get(cartesia(http.get("https://api.cartesia.ai/voices?limit=1"), key), self).await,
      (Self::FishAudio, _) => {
        verify_get(
          http.get("https://api.fish.audio/model?page_size=1&page_number=1").bearer_auth(key),
          self,
        )
        .await
      }
      (Self::OpenRouter, _) => verify_get(http.get("https://openrouter.ai/api/v1/key").bearer_auth(key), self).await,
      (Self::Xai, _) => {
        let response = http
          .get("https://api.x.ai/v1/tts/voices")
          .bearer_auth(key)
          .timeout(LIST_TIMEOUT)
          .send()
          .await
          .map_err(|_cause| unreachable(self.name()))?;
        if response.status().is_success() {
          return Ok(());
        }
        let status = response.status();
        let body = json_of(response).await;
        Err(xai_error(status, "checking that key", &body))
      }
      (Self::SelfHosted, Access::Server(server)) => verify_server(http, server).await,
      (Self::SelfHosted, _) => Err(Error::VoiceSetup {
        message: "Saved speech server settings are unreadable. Connect the server again.".to_owned(),
      }),
    }
  }

  /// The voices it speaks with, those of `model` when it lists voices per speech model (rakazo `listVoices`).
  ///
  /// # Errors
  /// Returns the provider's refusal, or that it failed or could not be reached.
  pub(crate) async fn voices(self, http: &Client, access: &Access, model: Option<&str>) -> Result<Vec<VoiceInfo>> {
    let key = access.key();
    match (self, access) {
      (Self::MacOs, _) => installed_voices().await,
      (Self::OpenAi, _) => Ok(openai_voices()),
      (Self::ElevenLabs, _) => {
        let body = listing(
          http.get("https://api.elevenlabs.io/v1/voices").header("xi-api-key", key),
          self,
          "listing voices",
        )
        .await?;
        Ok(
          items(&body, "voices")
            .filter_map(|voice| {
              let id = text_of(voice, "voice_id")?;
              let labels = voice.get("labels");
              let description = [
                labels.and_then(|labels| text_of(labels, "accent")),
                labels.and_then(|labels| text_of(labels, "description")),
              ]
              .into_iter()
              .flatten()
              .collect::<Vec<_>>()
              .join(" · ");
              Some(VoiceInfo {
                id: id.to_owned(),
                label: text_of(voice, "name").unwrap_or("Voice").to_owned(),
                description: Some(description).filter(|text| !text.is_empty()),
              })
            })
            .collect(),
        )
      }
      (Self::Cartesia, _) => cartesia_voices(http, key).await,
      (Self::FishAudio, _) => fish_voices(http, key).await,
      (Self::Xai, _) => {
        let response = http
          .get("https://api.x.ai/v1/tts/voices")
          .bearer_auth(key)
          .timeout(LIST_TIMEOUT)
          .send()
          .await
          .map_err(|error| Error::VoiceUnavailable(Some(error)))?;
        let status = response.status();
        if !status.is_success() {
          let body = json_of(response).await;
          return Err(xai_error(status, "listing voices", &body));
        }
        let body = json_required(response).await?;
        let mut voices: Vec<VoiceInfo> = items(&body, "voices")
          .filter_map(|voice| {
            let id = text_of(voice, "voice_id")?;
            let name = text_of(voice, "name").unwrap_or_default();
            Some(VoiceInfo {
              id: id.to_owned(),
              label: if name.is_empty() { id.to_owned() } else { name.to_owned() },
              description: None,
            })
          })
          .collect();
        voices.sort_by(|left, right| left.label.cmp(&right.label));
        Ok(voices)
      }
      (Self::OpenRouter, _) => {
        let model = model.filter(|model| !model.is_empty()).unwrap_or("mistralai/voxtral-mini-tts-2603");
        let models = openrouter_models(http, key).await?;
        Ok(
          models
            .into_iter()
            .find(|(info, _)| info.id == model)
            .map(|(_, voices)| voices)
            .unwrap_or_default()
            .into_iter()
            .map(|id| VoiceInfo {
              label: id.clone(),
              id,
              description: None,
            })
            .collect(),
        )
      }
      (Self::SelfHosted, Access::Server(server)) => server_voices(http, server).await,
      (Self::SelfHosted, _) => Ok(Vec::new()),
    }
  }

  /// The speech models it lists, by name (rakazo `listModels`); none for a provider that lists none.
  ///
  /// # Errors
  /// Returns the provider's refusal, or that it failed or could not be reached.
  pub(crate) async fn models(self, http: &Client, access: &Access) -> Result<Vec<VoiceModelInfo>> {
    if self != Self::OpenRouter {
      return Ok(Vec::new());
    }
    let mut models: Vec<VoiceModelInfo> = openrouter_models(http, access.key())
      .await?
      .into_iter()
      .map(|(info, _)| info)
      .collect();
    models.sort_by(|left, right| left.label.cmp(&right.label));
    Ok(models)
  }

  /// Speaks `text` with `voice` and the speech model `model` over the provider's default (rakazo `synthesize`).
  ///
  /// # Errors
  /// Returns the provider's refusal, that it failed or could not be reached, or audio that cannot be played.
  pub(crate) async fn speak(self, http: &Client, access: &Access, text: &str, voice: &str, model: Option<&str>) -> Result<Clip> {
    let key = access.key();
    let model = model.filter(|model| !model.trim().is_empty());
    let mpeg = |bytes| Clip {
      bytes,
      mime: "audio/mpeg",
      voice_id: None,
    };
    match (self, access) {
      (Self::MacOs, _) => say(text, voice).await,
      (Self::OpenAi, _) => {
        let request = http.post("https://api.openai.com/v1/audio/speech").bearer_auth(key).json(&json!({
          "model": model.unwrap_or("gpt-4o-mini-tts"), "voice": voice, "input": text, "response_format": "mp3",
        }));
        Ok(mpeg(audio(request, self).await?))
      }
      (Self::ElevenLabs, _) => {
        let request = http
          .post(format!(
            "https://api.elevenlabs.io/v1/text-to-speech/{}?output_format=mp3_44100_64",
            urlencoded(voice)
          ))
          .header("xi-api-key", key)
          .header("accept", "audio/mpeg")
          .json(&json!({ "text": text, "model_id": model.map_or("eleven_flash_v2_5", str::trim) }));
        Ok(mpeg(audio(request, self).await?))
      }
      (Self::Cartesia, _) => {
        let request = cartesia(http.post("https://api.cartesia.ai/tts/bytes"), key).json(&json!({
          "model_id": "sonic-3", "transcript": text, "voice": { "id": voice },
          "output_format": { "container": "mp3", "sample_rate": 44100, "bit_rate": 128_000 },
        }));
        Ok(mpeg(audio(request, self).await?))
      }
      (Self::FishAudio, _) => {
        let model = model.map(str::trim).filter(|model| speech_model_id(model)).unwrap_or("s2.1-pro");
        let request = http
          .post("https://api.fish.audio/v1/tts")
          .bearer_auth(key)
          .header("accept", "audio/mpeg")
          .header("model", model)
          .json(&json!({
            "text": text, "reference_id": voice, "format": "mp3", "mp3_bitrate": 64, "latency": "balanced", "normalize": true,
          }));
        Ok(mpeg(audio(request, self).await?))
      }
      (Self::Xai, _) => {
        let response = http
          .post("https://api.x.ai/v1/tts")
          .bearer_auth(key)
          .json(&json!({ "text": text, "voice_id": voice, "language": "auto" }))
          .timeout(SPEAK_TIMEOUT)
          .send()
          .await
          .map_err(|error| Error::VoiceUnavailable(Some(error)))?;
        let status = response.status();
        if !status.is_success() {
          let body = json_of(response).await;
          return Err(xai_error(status, "speaking", &body));
        }
        Ok(mpeg(capped(response, AUDIO_MAX).await?))
      }
      (Self::OpenRouter, _) => openrouter_speak(http, key, text, voice, model).await,
      (Self::SelfHosted, Access::Server(server)) => server_speak(http, server, text, voice).await,
      (Self::SelfHosted, _) => Err(Error::VoiceSetup {
        message: "Saved speech server settings are unreadable. Connect the server again.".to_owned(),
      }),
    }
  }
}

/// OpenAI's voices.
fn openai_voices() -> Vec<VoiceInfo> {
  OPENAI_VOICES
    .iter()
    .map(|(id, label, description)| VoiceInfo {
      id: (*id).to_owned(),
      label: (*label).to_owned(),
      description: description.map(str::to_owned),
    })
    .collect()
}

/// A path segment, percent-encoded.
fn urlencoded(segment: &str) -> String {
  segment
    .bytes()
    .map(|byte| {
      if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
        char::from(byte).to_string()
      } else {
        format!("%{byte:02X}")
      }
    })
    .collect()
}

/// A request to Cartesia, with its key and API version.
fn cartesia(request: RequestBuilder, key: &str) -> RequestBuilder {
  request.bearer_auth(key).header("Cartesia-Version", "2026-08-14")
}

/// The string field `key` of `value`, when it is a non-empty one.
fn text_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
  value
    .get(key)
    .and_then(Value::as_str)
    .map(str::trim)
    .filter(|text| !text.is_empty())
}

/// The objects of the array field `key` of `body`.
fn items<'a>(body: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
  body
    .get(key)
    .and_then(Value::as_array)
    .into_iter()
    .flatten()
    .filter(|item| item.is_object())
}

/// The body read whole, refused past `max` bytes.
async fn capped(mut response: Response, max: usize) -> Result<Vec<u8>> {
  let too_large = || Error::VoiceAnswer {
    message: "Voice response is too large.",
  };
  if response
    .content_length()
    .is_some_and(|length| usize::try_from(length).map_or(true, |length| length > max))
  {
    return Err(too_large());
  }
  let mut bytes = Vec::new();
  while let Some(chunk) = response.chunk().await.map_err(|error| Error::VoiceUnavailable(Some(error)))? {
    if bytes.len().saturating_add(chunk.len()) > max {
      return Err(too_large());
    }
    bytes.extend_from_slice(&chunk);
  }
  Ok(bytes)
}

/// An error answer's JSON; null when it cannot be read.
async fn json_of(response: Response) -> Value {
  capped(response, JSON_MAX)
    .await
    .ok()
    .and_then(|bytes| from_slice(&bytes).ok())
    .unwrap_or(Value::Null)
}

/// A successful answer's JSON.
async fn json_required(response: Response) -> Result<Value> {
  from_slice(&capped(response, JSON_MAX).await?).map_err(|_cause| Error::VoiceAnswer {
    message: "Voice provider returned invalid JSON.",
  })
}

/// The provider's own reason in an error answer (rakazo `voiceErrorDetail`).
fn detail(body: &Value) -> String {
  let text = |value: Option<&Value>| {
    value
      .and_then(Value::as_str)
      .map(str::trim)
      .filter(|text| !text.is_empty())
      .map(str::to_owned)
  };
  if let Some(found) = text(body.get("detail")) {
    return found;
  }
  if let Some(list) = body.get("detail").and_then(Value::as_array) {
    let joined = list
      .iter()
      .filter_map(|item| text(item.get("msg")).or_else(|| text(Some(item))))
      .collect::<Vec<_>>()
      .join("; ");
    if !joined.is_empty() {
      return joined;
    }
  }
  text(body.get("detail").and_then(|value| value.get("message")))
    .or_else(|| text(body.get("message")))
    .or_else(|| text(body.get("error")))
    .or_else(|| text(body.get("error").and_then(|value| value.get("message"))))
    .unwrap_or_default()
}

/// ElevenLabs' machine-readable `detail.status`.
fn reason_code(body: &Value) -> Option<&str> {
  body.get("detail").and_then(|value| value.get("status")).and_then(Value::as_str)
}

/// The message of a failed request (rakazo `voiceHttpError`).
fn http_message(status: StatusCode, provider: &str, what: &str, body: &Value) -> String {
  let theirs = detail(body);
  let or = |fallback: String| if theirs.is_empty() { fallback } else { theirs.clone() };
  match status.as_u16() {
    401 | 403 => match reason_code(body) {
      Some("missing_permissions") => or(format!("That {provider} key is missing a permission this needs.")),
      None | Some("invalid_api_key") => format!("{provider} rejected that key. Check the key and that it has speech permissions."),
      Some(_) if theirs.is_empty() => format!("{provider} rejected that key. Check the key and that it has speech permissions."),
      Some(_) => theirs,
    },
    429 => or(format!("{provider} is rate-limiting this account. Wait a moment and try again.")),
    402 => or(format!("{provider} says this account is out of credit.")),
    code if theirs.is_empty() => format!("{what} failed ({code})"),
    _ => format!("{what} failed: {theirs}"),
  }
}

/// The account issue a failure is (rakazo `voiceAccountIssue`): `Some(true)` a rejected key, `Some(false)` an account out of credit.
fn account_issue(status: StatusCode, body: &Value) -> Option<bool> {
  match status.as_u16() {
    402 => Some(false),
    429 => {
      let error = body.get("error");
      let code = error
        .and_then(|error| error.get("code").or_else(|| error.get("type")))
        .and_then(Value::as_str);
      if code == Some("rate_limit_exceeded") {
        return None;
      }
      (code == Some("insufficient_quota") || BILLING.is_match(&detail(body))).then_some(false)
    }
    401 | 403 => match reason_code(body) {
      Some("quota_exceeded") => Some(false),
      None | Some("invalid_api_key") => Some(true),
      Some(_) => None,
    },
    _ => None,
  }
}

/// The error a failed request is (rakazo `voiceRequestError`): the account's to fix, an outage to wait out, or a refusal.
fn request_error(status: StatusCode, provider: &str, what: &str, body: &Value) -> Error {
  let message = http_message(status, provider, what, body);
  match account_issue(status, body) {
    Some(rejected_key) => Error::VoiceAccount { message, rejected_key },
    None if matches!(status.as_u16(), 401 | 403) => Error::VoiceAccount {
      message,
      rejected_key: false,
    },
    None if status.is_server_error() => Error::VoiceUnavailable(None),
    None => Error::VoiceRefused { message },
  }
}

/// xAI's statuses read as the other providers': a bad key it answers with 400, an account out of credit with 403.
fn xai_error(status: StatusCode, what: &str, body: &Value) -> Error {
  let message = detail(body);
  let status = if status == StatusCode::BAD_REQUEST && XAI_BAD_KEY.is_match(&message) {
    StatusCode::UNAUTHORIZED
  } else if status == StatusCode::FORBIDDEN && XAI_BILLING.is_match(&message) {
    StatusCode::PAYMENT_REQUIRED
  } else {
    status
  };
  request_error(status, "xAI", what, body)
}

/// The provider could not be reached to check a key.
fn unreachable(provider: &str) -> Error {
  Error::VoiceRefused {
    message: format!("Couldn't reach {provider} to check that key. Check your connection."),
  }
}

/// Checks a key with one read (rakazo `verifyVoiceHttpGet`).
async fn verify_get(request: RequestBuilder, provider: Provider) -> Result<()> {
  let response = request
    .timeout(LIST_TIMEOUT)
    .send()
    .await
    .map_err(|_cause| unreachable(provider.name()))?;
  let status = response.status();
  if status.is_success() {
    return Ok(());
  }
  let body = json_of(response).await;
  let message = http_message(status, provider.name(), "checking that key", &body);
  Err(match account_issue(status, &body) {
    Some(rejected_key) => Error::VoiceAccount { message, rejected_key },
    None => Error::VoiceRefused { message },
  })
}

/// A successful listing's JSON.
async fn listing(request: RequestBuilder, provider: Provider, what: &str) -> Result<Value> {
  let response = request
    .timeout(LIST_TIMEOUT)
    .send()
    .await
    .map_err(|error| Error::VoiceUnavailable(Some(error)))?;
  let status = response.status();
  if !status.is_success() {
    let body = json_of(response).await;
    return Err(request_error(status, provider.name(), what, &body));
  }
  json_required(response).await
}

/// The audio of a successful speech request.
async fn audio(request: RequestBuilder, provider: Provider) -> Result<Vec<u8>> {
  let response = request
    .timeout(SPEAK_TIMEOUT)
    .send()
    .await
    .map_err(|error| Error::VoiceUnavailable(Some(error)))?;
  let status = response.status();
  if !status.is_success() {
    let body = json_of(response).await;
    return Err(request_error(status, provider.name(), "speaking", &body));
  }
  capped(response, AUDIO_MAX).await
}

/// Every voice in Cartesia's library, a page at a time, up to 20 pages.
async fn cartesia_voices(http: &Client, key: &str) -> Result<Vec<VoiceInfo>> {
  let mut voices = Vec::new();
  let mut after: Option<String> = None;
  for _ in 0..20 {
    let mut url = "https://api.cartesia.ai/voices?limit=100".to_owned();
    if let Some(cursor) = &after {
      url.push_str("&starting_after=");
      url.push_str(&urlencoded(cursor));
    }
    let body = listing(cartesia(http.get(url), key), Provider::Cartesia, "listing voices").await?;
    let page: Vec<&Value> = body
      .as_array()
      .or_else(|| body.get("data").and_then(Value::as_array))
      .or_else(|| body.get("voices").and_then(Value::as_array))
      .into_iter()
      .flatten()
      .collect();
    let last = page
      .last()
      .and_then(|voice| text_of(voice, "id").or_else(|| text_of(voice, "voice_id")))
      .map(str::to_owned);
    for voice in &page {
      if let Some(id) = text_of(voice, "id").or_else(|| text_of(voice, "voice_id")) {
        voices.push(VoiceInfo {
          id: id.to_owned(),
          label: text_of(voice, "name").unwrap_or("Voice").to_owned(),
          description: voice.get("description").and_then(Value::as_str).map(str::to_owned),
        });
      }
    }
    if page.is_empty() || body.get("has_more") != Some(&Value::Bool(true)) {
      break;
    }
    after = text_of(&body, "next_page").map(str::to_owned).or(last);
    if after.is_none() {
      break;
    }
  }
  Ok(voices)
}

/// The person's own Fish Audio voices, then the best-scored public ones (rakazo `FishAudioVoiceProvider.listVoices`).
async fn fish_voices(http: &Client, key: &str) -> Result<Vec<VoiceInfo>> {
  let own = fish_models(http, key, true).await?;
  let public = fish_models(http, key, false).await?;
  let mut voices: Vec<VoiceInfo> = Vec::new();
  for model in own.iter().chain(public.iter()) {
    if model.get("dmca_taken_down") == Some(&Value::Bool(true)) || model.get("state").and_then(Value::as_str) == Some("failed") {
      continue;
    }
    let Some(id) = text_of(model, "_id").or_else(|| text_of(model, "id")) else {
      continue;
    };
    if voices.iter().any(|voice| voice.id == id) {
      continue;
    }
    let languages = model
      .get("languages")
      .and_then(Value::as_array)
      .map(|languages| {
        languages
          .iter()
          .filter_map(Value::as_str)
          .filter(|language| !language.trim().is_empty())
          .collect::<Vec<_>>()
          .join(", ")
      })
      .unwrap_or_default();
    let description = [text_of(model, "description").unwrap_or_default(), languages.as_str()]
      .into_iter()
      .filter(|part| !part.is_empty())
      .collect::<Vec<_>>()
      .join(" · ");
    voices.push(VoiceInfo {
      id: id.to_owned(),
      label: text_of(model, "title")
        .or_else(|| text_of(model, "name"))
        .unwrap_or("Voice")
        .to_owned(),
      description: Some(description).filter(|text| !text.is_empty()),
    });
  }
  Ok(voices)
}

/// Fish Audio's voice models, the person's own (up to 20 pages) or the public ones (up to 5), 100 a page.
async fn fish_models(http: &Client, key: &str, own: bool) -> Result<Vec<Value>> {
  let pages: u32 = if own { 20 } else { 5 };
  let mut models = Vec::new();
  for page in 1..=pages {
    let filter = if own { "&self=true" } else { "" };
    let url = format!("https://api.fish.audio/model?page_size=100&page_number={page}&sort_by=score{filter}");
    let response = http
      .get(url)
      .bearer_auth(key)
      .timeout(LIST_TIMEOUT)
      .send()
      .await
      .map_err(|error| Error::VoiceUnavailable(Some(error)))?;
    let status = response.status();
    if !status.is_success() {
      let body = json_of(response).await;
      let message = detail(&body).replace(key, "[Redacted]");
      return Err(request_error(
        status,
        "Fish Audio",
        "listing voices",
        &json!({ "message": message }),
      ));
    }
    let body = json_required(response).await?;
    let found: Vec<Value> = items(&body, "items").cloned().collect();
    let count = found.len();
    models.extend(found);
    let more = match (
      body.get("has_more").and_then(Value::as_bool),
      body.get("total").and_then(Value::as_u64),
    ) {
      (Some(more), _) => more,
      (None, Some(total)) => u64::from(page).saturating_mul(100) < total,
      (None, None) => count == 100,
    };
    if count == 0 || !more {
      break;
    }
  }
  Ok(models)
}

/// Every speech model OpenRouter lists, with the voices each one takes.
async fn openrouter_models(http: &Client, key: &str) -> Result<Vec<(VoiceModelInfo, Vec<String>)>> {
  let body = listing(
    http
      .get("https://openrouter.ai/api/v1/models?output_modalities=speech")
      .bearer_auth(key),
    Provider::OpenRouter,
    "listing models",
  )
  .await?;
  Ok(
    items(&body, "data")
      .take(500)
      .filter_map(|entry| {
        let id = entry.get("id").and_then(Value::as_str).filter(|id| !id.is_empty())?;
        let voices = entry
          .get("supported_voices")
          .and_then(Value::as_array)
          .map(|voices| {
            voices
              .iter()
              .filter_map(Value::as_str)
              .filter(|voice| !voice.is_empty())
              .map(str::to_owned)
              .collect()
          })
          .unwrap_or_default();
        Some((
          VoiceModelInfo {
            id: id.to_owned(),
            label: text_of(entry, "name").unwrap_or(id).to_owned(),
          },
          voices,
        ))
      })
      .collect(),
  )
}

/// The media type of an answer, lowercase, without its parameters.
fn media_type(response: &Response) -> String {
  response
    .headers()
    .get(CONTENT_TYPE)
    .and_then(|value| value.to_str().ok())
    .and_then(|value| value.split(';').next())
    .map(|value| value.trim().to_lowercase())
    .unwrap_or_default()
}

/// The sample rate and channel count of an `audio/pcm;rate=…;channels=…` type (rakazo `parsePcmContentType`).
fn pcm_format(content_type: &str) -> Option<(u32, u16)> {
  let mut parts = content_type.split(';').map(str::trim);
  if !parts.next()?.eq_ignore_ascii_case("audio/pcm") {
    return None;
  }
  let params: Vec<&str> = parts.collect();
  let value = |name: &str| {
    params
      .iter()
      .find_map(|param| param.to_lowercase().strip_prefix(&format!("{name}=")).map(str::to_owned))
  };
  let rate: u32 = value("rate")?.parse().ok().filter(|rate| (1..=192_000).contains(rate))?;
  let channels: u16 = match value("channels") {
    Some(channels) => channels.parse().ok().filter(|channels| (1..=8).contains(channels))?,
    None => 1,
  };
  Some((rate, channels))
}

/// Raw 16-bit little-endian samples as a WAV file; a trailing partial frame is dropped (rakazo `pcmToWav`).
fn pcm_to_wav(pcm: &[u8], rate: u32, channels: u16) -> Option<Vec<u8>> {
  let block = channels.checked_mul(2)?;
  let data_len = pcm.len().checked_sub(pcm.len().checked_rem(usize::from(block))?)?;
  let data_bytes = u32::try_from(data_len).ok()?;
  let mut wav = Vec::with_capacity(data_len.checked_add(44)?);
  wav.extend_from_slice(b"RIFF");
  wav.extend_from_slice(&data_bytes.checked_add(36)?.to_le_bytes());
  wav.extend_from_slice(b"WAVEfmt ");
  wav.extend_from_slice(&16_u32.to_le_bytes());
  wav.extend_from_slice(&1_u16.to_le_bytes());
  wav.extend_from_slice(&channels.to_le_bytes());
  wav.extend_from_slice(&rate.to_le_bytes());
  wav.extend_from_slice(&rate.checked_mul(u32::from(block))?.to_le_bytes());
  wav.extend_from_slice(&block.to_le_bytes());
  wav.extend_from_slice(&16_u16.to_le_bytes());
  wav.extend_from_slice(b"data");
  wav.extend_from_slice(&data_bytes.to_le_bytes());
  wav.extend_from_slice(pcm.get(..data_len)?);
  Some(wav)
}

/// Speaks through OpenRouter: MP3, or raw samples as WAV for a model that refuses MP3.
async fn openrouter_speak(http: &Client, key: &str, text: &str, voice: &str, model: Option<&str>) -> Result<Clip> {
  let send = |format: &'static str| {
    http
      .post("https://openrouter.ai/api/v1/audio/speech")
      .bearer_auth(key)
      .json(&json!({
        "model": model.unwrap_or("mistralai/voxtral-mini-tts-2603"), "voice": voice, "input": text, "response_format": format,
      }))
      .timeout(SPEAK_TIMEOUT)
      .send()
  };
  let mut response = send("mp3").await.map_err(|error| Error::VoiceUnavailable(Some(error)))?;
  if response.status() == StatusCode::BAD_REQUEST {
    let refusal = json_of(response).await;
    if !FORMAT_REFUSAL.is_match(&detail(&refusal)) {
      return Err(request_error(StatusCode::BAD_REQUEST, "OpenRouter", "speaking", &refusal));
    }
    response = send("pcm").await.map_err(|error| Error::VoiceUnavailable(Some(error)))?;
  }
  let status = response.status();
  if !status.is_success() {
    let body = json_of(response).await;
    return Err(request_error(status, "OpenRouter", "speaking", &body));
  }
  let content_type = response
    .headers()
    .get(CONTENT_TYPE)
    .and_then(|value| value.to_str().ok())
    .unwrap_or_default()
    .to_owned();
  let mime = media_type(&response);
  let bytes = capped(response, AUDIO_MAX).await?;
  match mime.as_str() {
    "audio/pcm" => {
      let (rate, channels) = pcm_format(&content_type).ok_or(Error::VoiceAnswer {
        message: "This speech model did not say how its audio is encoded.",
      })?;
      let wav = pcm_to_wav(&bytes, rate, channels).ok_or(Error::VoiceAnswer {
        message: "This speech model returned audio that can't be played.",
      })?;
      Ok(Clip {
        bytes: wav,
        mime: "audio/wav",
        voice_id: None,
      })
    }
    "audio/mpeg" | "audio/mp3" => Ok(Clip {
      bytes,
      mime: "audio/mpeg",
      voice_id: None,
    }),
    _ => Err(Error::VoiceAnswer {
      message: "This speech model returned audio that can't be played.",
    }),
  }
}

/// A request to a self-hosted server, with its key when it has one.
fn server_request(request: RequestBuilder, key: Option<&str>) -> RequestBuilder {
  match key {
    Some(key) => request.bearer_auth(key),
    None => request,
  }
}

/// The address of `path` on the server.
fn on_server(server: &Server, path: &str) -> String {
  format!("{}/{path}", server.base_url)
}

/// The server's voice list address for its speech model.
fn voices_url(server: &Server) -> String {
  format!("{}?model={}", on_server(server, "audio/voices"), urlencoded(&server.tts_model))
}

/// Reaches the server and checks its key: its model list, or its voice list when it has none (rakazo
/// `OpenAiCompatibleVoiceProvider.verify`).
async fn verify_server(http: &Client, server: &Server) -> Result<()> {
  let origin = server.base_url.split('/').take(3).collect::<Vec<_>>().join("/");
  let unreachable = || Error::VoiceRefused {
    message: format!("Couldn't reach the speech server at {origin}."),
  };
  let key = server.api_key.as_deref();
  let mut response = server_request(http.get(on_server(server, "models")), key)
    .timeout(LIST_TIMEOUT)
    .send()
    .await
    .map_err(|_cause| unreachable())?;
  if matches!(response.status().as_u16(), 404 | 405) {
    response = server_request(http.get(voices_url(server)), key)
      .timeout(LIST_TIMEOUT)
      .send()
      .await
      .map_err(|_cause| unreachable())?;
  }
  let status = response.status();
  if status.is_success() {
    return Ok(());
  }
  Err(Error::VoiceRefused {
    message: http_message(status, "The speech server", "Checking the speech server", &Value::Null),
  })
}

/// The server's voices, or the ones its speech model takes when it lists none or cannot be reached (rakazo
/// `OpenAiCompatibleVoiceProvider.listVoices`).
async fn server_voices(http: &Client, server: &Server) -> Result<Vec<VoiceInfo>> {
  let fallback = || fallback_voices(&server.tts_model, &openai_voices());
  let Ok(response) = server_request(http.get(voices_url(server)), server.api_key.as_deref())
    .timeout(SERVER_LIST_TIMEOUT)
    .send()
    .await
  else {
    return Ok(fallback());
  };
  if !response.status().is_success() {
    return Ok(fallback());
  }
  let voices = parse_voice_list(&json_of(response).await);
  Ok(if voices.is_empty() { fallback() } else { voices })
}

/// A self-hosted server's error, its own words kept short and single-line, the key never echoed.
fn server_error(status: StatusCode, what: &str, body: &Value, key: Option<&str>) -> Error {
  let mut short = detail(body);
  if let Some(key) = key.filter(|key| !key.is_empty()) {
    short = short.replace(key, "[Redacted]");
  }
  let short: String = short
    .chars()
    .map(|c| if c.is_control() { ' ' } else { c })
    .collect::<String>()
    .trim()
    .chars()
    .take(160)
    .collect();
  let body = if short.is_empty() {
    Value::Null
  } else {
    json!({ "detail": short })
  };
  request_error(status, "The speech server", what, &body)
}

/// One attempt to speak on a self-hosted server.
enum Attempt {
  /// The server spoke.
  Spoke(Response),
  /// The server refused, with its status and body.
  Refused(StatusCode, Value),
}

/// Speaks with one voice on a self-hosted server: Kokoro voices with their language, retried without it once the server refuses the
/// field; `lang_refused` remembers that, so no later attempt sends it again.
async fn server_attempt(http: &Client, server: &Server, text: &str, voice: &str, lang_refused: &mut bool) -> Result<Attempt> {
  let send = |lang: Option<&str>| {
    let mut body = json!({ "model": server.tts_model, "voice": voice, "input": text, "response_format": "mp3" });
    if let (Some(lang), Some(fields)) = (lang, body.as_object_mut()) {
      fields.insert("lang_code".to_owned(), Value::from(lang));
    }
    server_request(http.post(on_server(server, "audio/speech")), server.api_key.as_deref())
      .json(&body)
      .timeout(SPEAK_TIMEOUT)
      .send()
  };
  let lang = if *lang_refused { None } else { kokoro_lang_code(voice) };
  let mut response = send(lang).await.map_err(|error| Error::VoiceUnavailable(Some(error)))?;
  if response.status().is_success() {
    return Ok(Attempt::Spoke(response));
  }
  let mut status = response.status();
  let mut refusal = json_of(response).await;
  if lang.is_some() && refusing(status) && rejects_key(&refusal, "lang_code") {
    *lang_refused = true;
    response = send(None).await.map_err(|error| Error::VoiceUnavailable(Some(error)))?;
    if response.status().is_success() {
      return Ok(Attempt::Spoke(response));
    }
    status = response.status();
    refusal = json_of(response).await;
  }
  Ok(Attempt::Refused(status, refusal))
}

/// A status a strict server refuses a request's fields with.
fn refusing(status: StatusCode) -> bool {
  matches!(status.as_u16(), 400 | 422)
}

/// Speaks on a self-hosted server; a strict server that refuses the voice is tried once with the first voice it names, and the clip
/// reports the voice it used (rakazo `OpenAiCompatibleVoiceProvider.synthesize`).
async fn server_speak(http: &Client, server: &Server, text: &str, voice: &str) -> Result<Clip> {
  let mut lang_refused = false;
  let key = server.api_key.as_deref();
  let (status, body) = match server_attempt(http, server, text, voice, &mut lang_refused).await? {
    Attempt::Spoke(response) => return server_clip(response, None).await,
    Attempt::Refused(status, body) => (status, body),
  };
  let alternative = refusing(status)
    .then(|| suggested_voices(&body).into_iter().find(|other| other != voice))
    .flatten();
  let Some(alternative) = alternative else {
    return Err(server_error(status, "speaking", &body, key));
  };
  match server_attempt(http, server, text, &alternative, &mut lang_refused).await? {
    Attempt::Spoke(response) => server_clip(response, Some(alternative)).await,
    Attempt::Refused(status, body) => Err(server_error(status, "speaking", &body, key)),
  }
}

/// A self-hosted server's MP3; anything else is not a clip.
async fn server_clip(response: Response, voice_id: Option<String>) -> Result<Clip> {
  let mime = media_type(&response);
  if mime != "audio/mpeg" && mime != "audio/mp3" {
    return Err(Error::VoiceAnswer {
      message: "The speech server did not return MP3 audio.",
    });
  }
  Ok(Clip {
    bytes: capped(response, AUDIO_MAX).await?,
    mime: "audio/mpeg",
    voice_id,
  })
}

/// The voices of `say -v ?`, the full name kept and the locale as the description, Premium and Enhanced first (rakazo `parseSayVoices`).
fn parse_say_voices(output: &str) -> Vec<VoiceInfo> {
  static LINE: Lazy<Regex> = lazy_regex!(r"^(.+?)\s+([a-z]{2,3}[_-][A-Za-z0-9_-]+)\s+#");
  let mut voices: Vec<VoiceInfo> = output
    .lines()
    .filter_map(|line| {
      let parts = LINE.captures(line)?;
      let name = parts.get(1)?.as_str().trim();
      (!name.is_empty()).then(|| VoiceInfo {
        id: name.to_owned(),
        label: name.to_owned(),
        description: parts.get(2).map(|locale| locale.as_str().to_owned()),
      })
    })
    .collect();
  voices.sort_by_key(|voice| !(voice.id.ends_with("(Premium)") || voice.id.ends_with("(Enhanced)")));
  voices
}

/// The voices installed on the Mac running the server.
async fn installed_voices() -> Result<Vec<VoiceInfo>> {
  let output = timeout(
    Duration::from_secs(10),
    Command::new(SAY)
      .args(["-v", "?"])
      .env_clear()
      .env("PATH", "/usr/bin:/bin")
      .output(),
  )
  .await
  .map_err(|_cause| Error::VoiceUnavailable(None))?
  .map_err(Error::VoiceSay)?;
  Ok(parse_say_voices(&String::from_utf8_lossy(&output.stdout)))
}

/// Speaks `text` with an installed voice into a WAV file and reads it back (rakazo `MacOsVoiceProvider.synthesize`).
async fn say(text: &str, voice: &str) -> Result<Clip> {
  if !installed_voices().await?.iter().any(|installed| installed.id == voice) {
    return Err(Error::VoiceRefused {
      message: "That voice is not installed on this Mac.".to_owned(),
    });
  }
  let file = temp_dir().join(format!("pairidaeza-say-{}.wav", Uuid::now_v7().simple()));
  // `say` reads `[[…]]` as embedded commands; replies are spoken as plain text.
  let plain = text.replace("[[", "[ [");
  let spoken = async {
    let mut child = Command::new(SAY)
      .args(["-v", voice, "--file-format=WAVE", "--data-format=LEI16@22050", "-o"])
      .arg(&file)
      .args(["-f", "-"])
      .env_clear()
      .env("PATH", "/usr/bin:/bin")
      .stdin(Stdio::piped())
      .kill_on_drop(true)
      .spawn()
      .map_err(Error::VoiceSay)?;
    if let Some(mut stdin) = child.stdin.take() {
      stdin.write_all(plain.as_bytes()).await.map_err(Error::VoiceSay)?;
    }
    let status = timeout(SPEAK_TIMEOUT, child.wait())
      .await
      .map_err(|_cause| Error::VoiceUnavailable(None))?
      .map_err(Error::VoiceSay)?;
    if !status.success() {
      return Err(Error::VoiceAnswer {
        message: "macOS speech failed.",
      });
    }
    let bytes = fs::read(&file).await.map_err(Error::VoiceSay)?;
    if bytes.len() > AUDIO_MAX {
      return Err(Error::VoiceAnswer {
        message: "Voice response is too large.",
      });
    }
    Ok(Clip {
      bytes,
      mime: "audio/wav",
      voice_id: None,
    })
  }
  .await;
  // The file is gone either way; a missing one is nothing to remove.
  let _removed = fs::remove_file(&file).await;
  spoken
}

#[cfg(test)]
mod tests {
  use reqwest::StatusCode;
  use serde_json::json;

  use super::{Provider, account_issue, http_message, parse_say_voices, pcm_format, pcm_to_wav, speech_model_id};

  #[test]
  fn a_failure_reads_as_the_account_issue_it_is() {
    assert_eq!(account_issue(StatusCode::PAYMENT_REQUIRED, &json!(null)), Some(false));
    assert_eq!(
      account_issue(StatusCode::TOO_MANY_REQUESTS, &json!({ "error": { "code": "insufficient_quota" } })),
      Some(false)
    );
    assert_eq!(
      account_issue(
        StatusCode::TOO_MANY_REQUESTS,
        &json!({ "error": { "code": "rate_limit_exceeded" } })
      ),
      None
    );
    assert_eq!(
      account_issue(StatusCode::UNAUTHORIZED, &json!({ "detail": { "status": "quota_exceeded" } })),
      Some(false)
    );
    assert_eq!(account_issue(StatusCode::UNAUTHORIZED, &json!({})), Some(true));
    assert_eq!(
      http_message(StatusCode::UNAUTHORIZED, "ElevenLabs", "speaking", &json!({})),
      "ElevenLabs rejected that key. Check the key and that it has speech permissions."
    );
    assert_eq!(
      http_message(
        StatusCode::BAD_REQUEST,
        "OpenAI",
        "speaking",
        &json!({ "error": { "message": "bad voice" } })
      ),
      "speaking failed: bad voice"
    );
  }

  #[test]
  fn raw_samples_become_a_wav_file_and_a_speech_model_id_is_header_safe() {
    assert_eq!(pcm_format("audio/pcm;rate=24000;channels=2"), Some((24_000, 2)));
    assert_eq!(pcm_format("audio/pcm;rate=24000"), Some((24_000, 1)));
    assert_eq!(pcm_format("audio/mpeg"), None);
    let wav = pcm_to_wav(&[1, 2, 3, 4, 5], 24_000, 1).unwrap();
    assert_eq!(wav.len(), 48);
    assert_eq!(wav.get(..4), Some(&b"RIFF"[..]));
    assert!(speech_model_id("s2.1-pro"));
    assert!(!speech_model_id("bad model"));
  }

  #[test]
  fn installed_mac_voices_read_with_premium_ones_first() {
    let voices = parse_say_voices("Eddy (English (US))   en_US    # Hello!\nAva (Premium)        en_US    # Hello!\nnot a voice\n");
    assert_eq!(
      voices.iter().map(|voice| voice.id.as_str()).collect::<Vec<_>>(),
      ["Ava (Premium)", "Eddy (English (US))"]
    );
  }

  #[test]
  fn settings_lists_the_providers_in_order_with_their_forms() {
    let ids: Vec<_> = Provider::ALL.iter().map(|provider| provider.id()).collect();
    assert_eq!(
      ids,
      [
        "macos",
        "elevenlabs",
        "openai",
        "cartesia",
        "fish-audio",
        "xai",
        "openrouter",
        "openai-compatible"
      ]
    );
    let openrouter = Provider::OpenRouter.catalog();
    assert_eq!((openrouter.speech_models, openrouter.freeform_voice), (Some(true), Some(true)));
  }
}
