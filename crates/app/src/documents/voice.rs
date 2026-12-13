//! What the voice routes answer: the speech providers, the person's connections, what a copy of their voice speaks with, and the voices
//! and speech models a connection offers.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

/// One of the account's model connections a provider's voice can use in place of a key.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceModelConnection {
  /// The model connection's id.
  pub id: String,
  /// How Models names it.
  pub label: String,
}

/// A speech provider and what its connection form needs.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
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
  pub transcription_vocabulary: Option<bool>,
  /// It needs no key.
  pub keyless: Option<bool>,
  /// The person gives the speech server's address.
  pub server_endpoint: Option<bool>,
  /// The connection takes a speech model id.
  pub speech_model: Option<bool>,
  /// One of the account's model connections can stand in for the key.
  pub model_connection: Option<bool>,
  /// The account's model connections to this provider.
  pub model_connections: Option<Vec<VoiceModelConnection>>,
  /// The Models sign-in button text, when voice can use a sign-in and the account has no model connection to the provider yet.
  pub model_sign_in: Option<String>,
  /// It lists its voices for one language.
  pub languages: Option<bool>,
  /// It lists its speech models.
  pub speech_models: Option<bool>,
  /// A voice id can be typed.
  pub freeform_voice: Option<bool>,
}

/// One voice a provider speaks with.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceInfo {
  /// The id the provider takes.
  pub id: String,
  /// Its name.
  pub label: String,
  /// Its accent, language or character.
  pub description: Option<String>,
}

/// One speech model a provider lists.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceModelInfo {
  /// The id the provider takes.
  pub id: String,
  /// Its name.
  pub label: String,
}

/// A voice connection, never its key, with what the copy chose for it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCredential {
  /// The connection's id.
  pub id: String,
  /// The provider's id.
  pub provider: String,
  /// The provider's name.
  pub provider_name: Option<String>,
  /// False when it uses a model connection in place of a key.
  pub has_key: bool,
  /// The model connection it uses, when it names one.
  pub model_credential_id: Option<String>,
  /// The copy speaks with it.
  pub is_default: bool,
  /// The voice the copy chose; empty before one is.
  pub voice_id: String,
  /// The speech model over the provider's default; empty for the default.
  pub speech_model: String,
  /// It transcribes speech too.
  pub transcribe: bool,
  /// The self-hosted server's address.
  pub endpoint: String,
  /// A separate self-hosted transcription server.
  pub stt_endpoint: String,
  /// The self-hosted server's speech model.
  pub tts_model: String,
  /// The self-hosted server's transcription model.
  pub stt_model: String,
  /// The self-hosted transcription vocabulary.
  pub transcription_vocabulary: Option<String>,
}

/// What a copy of the person's voice speaks with.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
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
  /// The voice it speaks with.
  pub voice_id: String,
}

/// Decodes what the voice routes answer.
#[module]
pub struct VoiceDecoder;

#[module]
impl VoiceDecoder {
  /// The speech providers.
  pub fn catalog(text: String) -> Result<Vec<VoiceCatalogEntry>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// The person's connections.
  pub fn credentials(text: String) -> Result<Vec<VoiceCredential>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// One saved connection.
  pub fn credential(text: String) -> Result<VoiceCredential, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// What a copy speaks with.
  pub fn status(text: String) -> Result<VoiceStatus, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// A connection's voices.
  pub fn voices(text: String) -> Result<Vec<VoiceInfo>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }

  /// A connection's speech models.
  pub fn models(text: String) -> Result<Vec<VoiceModelInfo>, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::VoiceDecoder;

  #[test]
  fn a_self_hosted_connection_decodes_without_its_optional_fields() {
    let credential = VoiceDecoder::credential(
      r#"{"id":"019b0a00-0000-7000-8000-000000000001","provider":"openai-compatible","hasKey":true,"isDefault":true,"voiceId":"af_heart",
        "speechModel":"","transcribe":true,"endpoint":"http://127.0.0.1:8880/v1","sttEndpoint":"","ttsModel":"kokoro","sttModel":"whisper"}"#
        .into(),
    )
    .unwrap();
    assert_eq!((credential.voice_id.as_str(), credential.provider_name), ("af_heart", None));
    VoiceDecoder::status("{}".into()).unwrap_err();
  }
}
