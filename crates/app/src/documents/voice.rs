//! The `voice` namespace document: the speech providers, their voices and models, and what the account chose.

use std::collections::BTreeMap;

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use super::ModelOAuthBegin;
use crate::record::StringRecord;

/// A value the user picks, with the title it shows as.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceChoice {
  /// What is saved when it is picked.
  pub value: String,
  /// What the picker shows.
  pub title: String,
}

/// One voice catalog entry: the flags that shape the provider's form.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceProvider {
  /// The provider's id.
  pub value: String,
  /// The provider's name.
  pub title: String,
  /// The provider needs no key.
  pub keyless: Option<bool>,
  /// The provider has a speech model to choose.
  pub speech_model: Option<bool>,
  /// The provider lists several speech models.
  pub speech_models: Option<bool>,
  /// The voice is typed rather than picked.
  pub freeform_voice: Option<bool>,
  /// The provider's transcription takes a vocabulary.
  pub transcription_vocabulary: Option<bool>,
  /// The account's model connections this provider's voice can use instead of a key.
  pub model_connections: Option<Vec<VoiceChoice>>,
  /// The Models sign-in button text, when voice can use a sign-in and the account has no model connection to it yet.
  pub model_sign_in: Option<String>,
}

/// A sign-in a provider's Models button starts, and the model connection that sign-in saves.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceSignIn {
  /// The sign-in the server starts.
  pub begin: ModelOAuthBegin,
  /// The model connection the sign-in saves.
  pub saved: VoiceChoice,
}

/// Everything the voice settings page shows and saves.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceState {
  /// The speech providers.
  pub providers: Vec<VoiceProvider>,
  /// Provider id to the voices it offers.
  pub voices: StringRecord<Vec<VoiceChoice>>,
  /// Provider id to the speech models it offers.
  pub speech_models: StringRecord<Vec<VoiceChoice>>,
  /// Provider id to the sign-in its Models button starts, and the model connection that sign-in saves.
  pub sign_in: StringRecord<VoiceSignIn>,
  /// The sign-in in progress.
  pub oauth: Option<ModelOAuthBegin>,
  /// The chosen provider.
  pub provider: String,
  /// The providers that are connected.
  pub connected: Vec<String>,
  /// Provider id to the model connection its voice uses instead of a key.
  pub linked: BTreeMap<String, String>,
  /// The self-hosted server's URL.
  pub server_url: String,
  /// The chosen speech model.
  pub speech_model: String,
  /// The self-hosted text-to-speech model.
  pub tts_model: String,
  /// The self-hosted speech-to-text model.
  pub stt_model: String,
  /// The self-hosted transcription server's URL.
  pub stt_server_url: String,
  /// The transcription vocabulary.
  pub vocabulary: String,
  /// The language is detected.
  pub auto_language: bool,
  /// Provider id to the chosen voice.
  pub voice: BTreeMap<String, String>,
}

/// The `voice` document as the server holds it.
#[derive(Debug, Clone, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceDocument {
  /// The document's revision.
  pub revision: u64,
  /// The state at that revision.
  pub state: VoiceState,
}

/// Decodes the voice document a save answers with.
#[module]
pub struct VoiceDecoder;

#[module]
impl VoiceDecoder {
  /// The voice document in `text`.
  pub fn decode(text: String) -> Result<VoiceDocument, String> {
    serde_json::from_str(&text).map_err(|e| e.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::{VoiceDecoder, VoiceState};

  const FIXTURE: &str = include_str!("../../../pairidaezad/fixtures/voice.json");

  #[test]
  fn fixture_round_trips() {
    let state: VoiceState = serde_json::from_str(FIXTURE).unwrap();
    let text = format!(r#"{{"revision":1,"state":{}}}"#, serde_json::to_string(&state).unwrap());
    let document = VoiceDecoder::decode(text).unwrap();
    assert_eq!(document.state, state);
    VoiceDecoder::decode("{}".into()).unwrap_err();
  }
}
