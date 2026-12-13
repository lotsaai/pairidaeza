//! HTTP representations of a person's voice: the speech providers there are, their connections, the voice and speech model each copy
//! of their voice chose, and the sample it speaks.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

/// The longest transcription vocabulary (rakazo `MAX_TRANSCRIPTION_VOCABULARY_LENGTH`).
pub const VOICE_VOCABULARY_MAX: u64 = 500;

/// The shortest key a provider is connected with (rakazo `MIN_VOICE_API_KEY_LENGTH`).
pub const VOICE_KEY_MIN: usize = 8;

/// The longest text spoken at once (rakazo `MAX_SPEAK_CHARS`).
pub const VOICE_SPEAK_MAX: u64 = 2000;

/// The provider of a speech server the person runs at their own address.
pub const SELF_HOSTED_VOICE: &str = "openai-compatible";

/// One of the account's model connections a provider's voice can use in place of a key.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceModelConnection {
  /// The model connection's id.
  pub id: String,
  /// How Models names it.
  pub label: String,
}

/// A speech provider and what its connection form needs (rakazo `VoiceCatalogEntry`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCatalogEntry {
  /// The provider's id.
  pub id: String,
  /// Its name.
  pub name: String,
  /// One line on what it offers.
  pub description: String,
  /// It transcribes speech too.
  pub transcribe: bool,
  /// The connection takes vocabulary hints for transcription.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub transcription_vocabulary: Option<bool>,
  /// It needs no key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub keyless: Option<bool>,
  /// The person gives the speech server's address.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub server_endpoint: Option<bool>,
  /// The connection takes a speech model id over the provider's default.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub speech_model: Option<bool>,
  /// One of the account's model connections to this provider can stand in for the key; set only for an account that has one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub model_connection: Option<bool>,
  /// The account's model connections to this provider that voice can use in place of a key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub model_connections: Option<Vec<VoiceModelConnection>>,
  /// The Models sign-in button text, when voice can use a sign-in and the account has no model connection to the provider yet.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub model_sign_in: Option<String>,
  /// It lists its voices for one language.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub languages: Option<bool>,
  /// It lists its speech models.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub speech_models: Option<bool>,
  /// A voice id can be typed, because a model's voices may be missing from its listing.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub freeform_voice: Option<bool>,
}

/// One voice a provider speaks with.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceInfo {
  /// The id the provider takes.
  pub id: String,
  /// Its name.
  pub label: String,
  /// Its accent, language or character.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
}

/// One speech model a provider lists.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceModelInfo {
  /// The id the provider takes.
  pub id: String,
  /// Its name.
  pub label: String,
}

/// A voice connection, never its key, with what the copy asked for chose for it (rakazo `VoiceCredential`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCredential {
  /// The connection's id.
  pub id: String,
  /// The provider's id.
  pub provider: String,
  /// The provider's name.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub provider_name: Option<String>,
  /// False when it uses one of the account's model connections in place of a key.
  pub has_key: bool,
  /// The model connection it uses, when it names one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub model_credential_id: Option<String>,
  /// The copy speaks with it.
  pub is_default: bool,
  /// The voice the copy chose; empty before one is.
  pub voice_id: String,
  /// The speech model over the provider's default; empty for the default.
  pub speech_model: String,
  /// It transcribes speech too.
  pub transcribe: bool,
  /// The self-hosted server's address; empty for a hosted provider.
  pub endpoint: String,
  /// A separate self-hosted transcription server; empty when `endpoint` transcribes.
  pub stt_endpoint: String,
  /// The self-hosted server's speech model.
  pub tts_model: String,
  /// The self-hosted server's transcription model.
  pub stt_model: String,
  /// The self-hosted transcription vocabulary.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub transcription_vocabulary: Option<String>,
}

/// What a copy of the person's voice speaks with (rakazo `VoiceStatus`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceStatus {
  /// A provider is connected for it.
  pub configured: bool,
  /// It has a voice, so it can speak.
  pub ready: bool,
  /// Its provider transcribes speech.
  pub transcribe: bool,
  /// The provider it speaks with.
  pub provider: Option<String>,
  /// The voice it speaks with; empty before one is chosen.
  pub voice_id: String,
}

/// A provider to connect, or its connection to replace (rakazo `voice.connect`); the provider is the path's.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectVoice {
  /// The key; empty for a provider that needs none, a model connection, or a self-hosted server without one.
  #[serde(default)]
  #[validate(length(max = 4096))]
  pub api_key: String,
  /// The account's model connection to use in place of a key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 64))]
  pub model_credential_id: Option<String>,
  /// The voice to keep, unless the server or speech model really changed.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 200))]
  pub voice_id: Option<String>,
  /// The speech model over the provider's default; empty for the default.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 64))]
  pub speech_model: Option<String>,
  /// The self-hosted server's address.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 2048))]
  pub base_url: Option<String>,
  /// The self-hosted server's speech model.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 200))]
  pub tts_model: Option<String>,
  /// The self-hosted server's transcription model.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 200))]
  pub stt_model: Option<String>,
  /// Names and terms the transcription server is told to expect.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = VOICE_VOCABULARY_MAX))]
  pub transcription_vocabulary: Option<String>,
  /// A separate transcription server's address; empty when the main server transcribes, left out to keep the saved one.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 2048))]
  pub stt_base_url: Option<String>,
  /// The transcription server's key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(max = 4096))]
  pub stt_api_key: Option<String>,
}

/// The voice a copy speaks with, and the provider it is one of (rakazo `voice.setVoice`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetVoice {
  /// The voice's id.
  #[validate(length(min = 1, max = 200))]
  pub voice_id: String,
  /// The provider; left out, the one the copy speaks with.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  #[validate(length(min = 1, max = 64))]
  pub provider: Option<String>,
}

/// A connection's speech model in a copy (rakazo `voice.setSpeechModel`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetSpeechModel {
  /// The model's id; empty for the provider's default.
  #[validate(length(max = 64))]
  pub speech_model: String,
}

/// Text to speak with the copy's voice (rakazo `/api/voice/speak`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, ToSchema, Validate)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpeakVoice {
  /// The text.
  #[validate(length(min = 1, max = VOICE_SPEAK_MAX))]
  pub text: String,
}
