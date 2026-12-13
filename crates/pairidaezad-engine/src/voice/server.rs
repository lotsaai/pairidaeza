//! A self-hosted, OpenAI-compatible speech server (rakazo `openai-compatible-voice.ts`): what its connection form becomes, the
//! addresses it may be reached at, and how its answers read.

use std::{mem::take, net::IpAddr};

use lazy_regex::{Lazy, Regex, lazy_regex};
use protocol::VoiceInfo;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::{Error, Result};

/// The speech model a server uses when none is given (rakazo `DEFAULT_COMPATIBLE_TTS_MODEL`).
pub(crate) const DEFAULT_TTS_MODEL: &str = "mlx-community/Kokoro-82M-bf16";

/// The transcription model a server uses when none is given (rakazo `DEFAULT_COMPATIBLE_STT_MODEL`).
pub(crate) const DEFAULT_STT_MODEL: &str = "mlx-community/whisper-large-v3-turbo-asr-fp16";

/// The longest model id.
const MODEL_ID_MAX: usize = 200;

/// The most voices a listing keeps.
const LISTED_VOICES_MAX: usize = 500;

/// The longest voice label kept.
const VOICE_LABEL_MAX: usize = 120;

/// The most voices a refusal's hint offers back.
const SUGGESTED_VOICES_MAX: usize = 8;

/// A model id a server takes.
static MODEL_ID: Lazy<Regex> = lazy_regex!(r"^[\w.:/@+-]+$");

/// A request path people paste from provider docs in place of the base URL.
static PASTED_ENDPOINT: Lazy<Regex> = lazy_regex!(r"(?i)/(?:chat/completions|completions|responses|models|embeddings)$");

/// A path segment that is an API version.
static VERSION_SEGMENT: Lazy<Regex> = lazy_regex!(r"^v\d+[a-z]*$");

/// A Kokoro voice id: its language, its gender, its name (`af_heart`).
static KOKORO_ID: Lazy<Regex> = lazy_regex!(r"^([abefhijpz])([fm])_([a-z]+)$");

/// "supported voice(s):", "try using a supported voice:", "valid voices are:".
static VOICE_HINT: Lazy<Regex> = lazy_regex!(
  r"(?i)\b(?:supported|valid|available|allowed)\s+voices?|\btry\s+(?:using\s+)?(?:one\s+of\s+)?(?:the\s+|a\s+)?(?:supported\s+|valid\s+)?voices?"
);

/// A voice id a refusal may name.
static SUGGESTED_VOICE: Lazy<Regex> = lazy_regex!(r"^[\w.-]{1,64}$");

/// The words of a refusal that name a field the server does not take.
static UNRECOGNIZED_KEY: Lazy<Regex> = lazy_regex!(r"(?i)unrecognized|unrecognised|unknown|unexpected|unsupported|not allowed|extra");

/// What the sealed secret of a self-hosted connection holds (rakazo `OpenAiCompatibleVoiceSecret`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Server {
  /// The server's address, normalized.
  pub(crate) base_url: String,
  /// A separate transcription server; none when the main one transcribes.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub(crate) stt_base_url: Option<String>,
  /// The key sent to the main server.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub(crate) api_key: Option<String>,
  /// The key sent only to the transcription server.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub(crate) stt_api_key: Option<String>,
  /// The speech model.
  pub(crate) tts_model: String,
  /// The transcription model.
  pub(crate) stt_model: String,
  /// Names and terms the transcription server is told to expect.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub(crate) transcription_vocabulary: Option<String>,
}

/// The connection form of a self-hosted server.
#[derive(Debug, Default)]
pub(crate) struct ServerForm<'a> {
  pub(crate) base_url: &'a str,
  /// Left out keeps the saved transcription server; empty means the main server transcribes.
  pub(crate) stt_base_url: Option<&'a str>,
  pub(crate) api_key: &'a str,
  pub(crate) stt_api_key: Option<&'a str>,
  pub(crate) tts_model: Option<&'a str>,
  pub(crate) stt_model: Option<&'a str>,
  pub(crate) transcription_vocabulary: Option<&'a str>,
}

fn setup(message: impl Into<String>) -> Error {
  Error::VoiceSetup { message: message.into() }
}

/// The address the server stores (rakazo `normalizeOpenAiCompatibleBaseUrl`): trailing slashes and a pasted request path dropped, `/v1`
/// added when no path segment is a version.
pub(crate) fn normalize_base_url(raw: &str) -> Result<String> {
  let url = Url::parse(raw.trim()).map_err(|_cause| setup("Base URL must be an absolute HTTP(S) URL"))?;
  if url.scheme() != "http" && url.scheme() != "https" {
    return Err(setup("Base URL must use http or https"));
  }
  if !url.username().is_empty() || url.password().is_some() {
    return Err(setup("Base URL must not contain credentials"));
  }
  let trimmed = url.path().trim_end_matches('/');
  let mut path = PASTED_ENDPOINT.replace(trimmed, "").into_owned();
  if !path.split('/').any(|segment| VERSION_SEGMENT.is_match(segment)) {
    path.push_str("/v1");
  }
  Ok(format!("{}{path}", url.origin().ascii_serialization()))
}

/// Whether the host is this machine or a private network's.
fn private_host(url: &Url) -> bool {
  match url.host_str() {
    Some("localhost") => true,
    Some(host) => host
      .trim_start_matches('[')
      .trim_end_matches(']')
      .parse::<IpAddr>()
      .is_ok_and(|address| match address {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
      }),
    None => false,
  }
}

/// Refuses a cloud metadata or link-local host, and a public `http://` address a key would cross in the clear (rakazo
/// `assertAllowedOpenAiCompatibleUrl`, `assertHttpsForKeyedOpenAiCompatibleUrl`).
fn checked_url(normalized: &str, key: Option<&str>) -> Result<()> {
  let url = Url::parse(normalized).map_err(|_cause| setup("Model server URL must be an absolute HTTP(S) URL"))?;
  let blocked = match url
    .host_str()
    .map(|host| host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>())
  {
    Some(Ok(IpAddr::V4(v4))) => v4.is_link_local(),
    Some(Ok(IpAddr::V6(v6))) => v6.is_unicast_link_local(),
    Some(Err(_)) => url.host_str() == Some("metadata.google.internal"),
    None => true,
  };
  if blocked {
    return Err(setup("Base URL targets a blocked metadata or link-local host"));
  }
  if key.is_some_and(|key| !key.trim().is_empty()) && url.scheme() != "https" && !private_host(&url) {
    return Err(setup(
      "OpenAI-compatible endpoints that send an API key must use HTTPS. Use an https:// URL, or omit the API key on a private HTTP \
       endpoint.",
    ));
  }
  Ok(())
}

/// A model id, or `fallback` when none is given.
fn model_or(value: Option<&str>, fallback: &str, label: &str) -> Result<String> {
  let trimmed = value.map_or("", str::trim);
  if trimmed.is_empty() {
    return Ok(fallback.to_owned());
  }
  if trimmed.len() > MODEL_ID_MAX || !MODEL_ID.is_match(trimmed) {
    return Err(setup(format!("{label} model id is not valid.")));
  }
  Ok(trimmed.to_owned())
}

/// A key holds visible ASCII only, so it never breaks the Authorization header.
fn checked_key(key: Option<&str>) -> Result<()> {
  if key.is_some_and(|key| !key.bytes().all(|byte| (0x21..=0x7e).contains(&byte))) {
    return Err(setup("That API key has characters a key cannot contain."));
  }
  Ok(())
}

/// The secret to store for `form` (rakazo `serializeOpenAiCompatibleVoiceSecret`). Blank fields keep the previous keys and models, but
/// only for the same server, so a key is never carried to a new address.
pub(crate) fn server_secret(form: &ServerForm<'_>, previous: Option<&Server>) -> Result<Server> {
  let base_url = normalize_base_url(form.base_url)?;
  let same = previous.filter(|saved| saved.base_url == base_url);
  let stt_input = match form.stt_base_url {
    None => previous.and_then(|saved| saved.stt_base_url.clone()),
    Some(raw) => Some(raw.trim().to_owned()).filter(|raw| !raw.is_empty()),
  };
  let stt_base_url = stt_input
    .as_deref()
    .map(normalize_base_url)
    .transpose()
    .map_err(|error| setup(format!("Transcription server URL: {error}")))?;
  let same_stt =
    previous.filter(|saved| saved.stt_base_url.as_deref().unwrap_or(&saved.base_url) == stt_base_url.as_deref().unwrap_or(&base_url));
  let typed = Some(form.api_key.trim()).filter(|key| !key.is_empty()).map(str::to_owned);
  let api_key = typed.or_else(|| same.and_then(|saved| saved.api_key.clone()));
  let stt_api_key = stt_base_url.as_ref().and_then(|stt| {
    form
      .stt_api_key
      .map(str::trim)
      .filter(|key| !key.is_empty())
      .map(str::to_owned)
      .or_else(|| {
        previous
          .filter(|saved| saved.stt_base_url.as_ref() == Some(stt))
          .and_then(|saved| saved.stt_api_key.clone())
      })
  });
  checked_key(api_key.as_deref())?;
  checked_key(stt_api_key.as_deref())?;
  checked_url(&base_url, api_key.as_deref())?;
  if let Some(stt) = &stt_base_url {
    checked_url(stt, stt_api_key.as_deref()).map_err(|error| setup(format!("Transcription server URL: {error}")))?;
  }
  let transcription_vocabulary = form
    .transcription_vocabulary
    .map(|vocabulary| vocabulary.trim().to_owned())
    .or_else(|| same_stt.and_then(|saved| saved.transcription_vocabulary.clone()))
    .filter(|vocabulary| !vocabulary.is_empty());
  let tts_model = model_or(
    form
      .tts_model
      .filter(|model| !model.is_empty())
      .or(same.map(|saved| saved.tts_model.as_str())),
    DEFAULT_TTS_MODEL,
    "Speech",
  )?;
  let stt_model = model_or(
    form
      .stt_model
      .filter(|model| !model.is_empty())
      .or(same_stt.map(|saved| saved.stt_model.as_str())),
    DEFAULT_STT_MODEL,
    "Transcription",
  )?;
  Ok(Server {
    base_url,
    stt_base_url,
    api_key,
    stt_api_key,
    tts_model,
    stt_model,
    transcription_vocabulary,
  })
}

/// Another server or speech model has its own voices, so saved voice choices cannot carry over (rakazo `voiceChoicesChanged`).
pub(crate) fn choices_changed(previous: Option<&Server>, next: &Server) -> bool {
  previous.is_some_and(|saved| saved.base_url != next.base_url || saved.tts_model != next.tts_model)
}

/// A voice as a listing shows it: a Kokoro id read as its name, language and gender; another named by the server, its label cleaned.
fn voice_info(id: &str, name: Option<&str>) -> VoiceInfo {
  let Some(parts) = KOKORO_ID.captures(id) else {
    let label: String = name
      .map(|name| name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>())
      .map(|name| name.trim().chars().take(VOICE_LABEL_MAX).collect())
      .unwrap_or_default();
    return VoiceInfo {
      id: id.to_owned(),
      label: if label.is_empty() { id.to_owned() } else { label },
      description: None,
    };
  };
  let language = match parts.get(1).map(|part| part.as_str()) {
    Some("a") => "American English",
    Some("b") => "British English",
    Some("e") => "Spanish",
    Some("f") => "French",
    Some("h") => "Hindi",
    Some("i") => "Italian",
    Some("j") => "Japanese",
    Some("p") => "Brazilian Portuguese",
    _ => "Mandarin Chinese",
  };
  let gender = if parts.get(2).map(|part| part.as_str()) == Some("f") {
    "female"
  } else {
    "male"
  };
  let base = parts.get(3).map_or("", |part| part.as_str());
  let mut chars = base.chars();
  let label = chars
    .next()
    .map(|first| first.to_uppercase().chain(chars).collect())
    .unwrap_or_default();
  VoiceInfo {
    id: id.to_owned(),
    label,
    description: Some(format!("{language}, {gender}")),
  }
}

/// Kokoro's language code: the voice id's first letter (`af_heart` → `a`).
pub(crate) fn kokoro_lang_code(voice: &str) -> Option<&str> {
  KOKORO_ID.captures(voice).and_then(|parts| parts.get(1)).map(|part| part.as_str())
}

/// The voices of a server that lists none: Kokoro's when the model is Kokoro, `af_heart` first so it becomes the default, else the
/// standard OpenAI names.
pub(crate) fn fallback_voices(tts_model: &str, openai: &[VoiceInfo]) -> Vec<VoiceInfo> {
  if tts_model.to_lowercase().contains("kokoro") {
    [
      "af_heart",
      "af_bella",
      "af_nicole",
      "am_michael",
      "am_fenrir",
      "bf_emma",
      "bm_george",
      "bm_fable",
    ]
    .into_iter()
    .map(|id| voice_info(id, None))
    .collect()
  } else {
    openai.to_vec()
  }
}

/// A server's voice list in any of its shapes: `{ data: [{ id, name }] }`, `{ voices: [{ id, name }] }`, `{ voices: ["af_heart"] }`
/// or a bare array (rakazo `parseCompatibleVoiceList`).
pub(crate) fn parse_voice_list(body: &Value) -> Vec<VoiceInfo> {
  let entries = body
    .as_array()
    .or_else(|| body.get("data").and_then(Value::as_array))
    .or_else(|| body.get("voices").and_then(Value::as_array));
  let mut voices: Vec<VoiceInfo> = Vec::new();
  for entry in entries.into_iter().flatten() {
    if voices.len() >= LISTED_VOICES_MAX {
      break;
    }
    let id = entry.as_str().or_else(|| entry.get("id").and_then(Value::as_str));
    let Some(id) = id.filter(|id| !id.trim().is_empty() && id.len() <= 120) else {
      continue;
    };
    if voices.iter().any(|voice| voice.id == id) {
      continue;
    }
    voices.push(voice_info(id, entry.get("name").and_then(Value::as_str)));
  }
  if let Some(at) = voices.iter().position(|voice| voice.id == "af_heart") {
    let preferred = voices.remove(at);
    voices.insert(0, preferred);
  }
  voices
}

/// The voices a strict server's refusal names as the ones the model takes ("Try using a supported voice: Vivian, Serena, ...")
/// (rakazo `suggestedVoices`).
pub(crate) fn suggested_voices(body: &Value) -> Vec<String> {
  let text = body.to_string();
  let Some(phrase) = VOICE_HINT.find(&text) else {
    return Vec::new();
  };
  let rest: String = text
    .get(phrase.end()..)
    .unwrap_or_default()
    .chars()
    .take(400)
    .filter(|c| *c != '\\')
    .collect();
  let Some(colon) = rest.find(':').filter(|colon| *colon <= 20) else {
    return Vec::new();
  };
  let listed = rest.get(colon.saturating_add(1)..).unwrap_or_default();
  let mut voices: Vec<String> = Vec::new();
  let mut part = String::new();
  let mut chars = listed.chars().peekable();
  let mut parts = Vec::new();
  while let Some(c) = chars.next() {
    let sentence_end = c == '.' && chars.peek().is_none_or(|next| next.is_whitespace());
    if sentence_end || matches!(c, ',' | ';' | '\n') {
      parts.push(take(&mut part));
    } else {
      part.push(c);
    }
  }
  parts.push(part);
  for part in parts {
    if voices.len() >= SUGGESTED_VOICES_MAX {
      break;
    }
    let id = part
      .trim()
      .trim_matches(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.' || c == '-'))
      .trim_end_matches('.');
    if !id.chars().any(char::is_alphanumeric) || !SUGGESTED_VOICE.is_match(id) || voices.iter().any(|voice| voice == id) {
      continue;
    }
    voices.push(id.to_owned());
  }
  voices
}

/// Whether a strict server's refusal names `key` as a field it does not take.
pub(crate) fn rejects_key(body: &Value, key: &str) -> bool {
  let text = body.to_string();
  let named = text.match_indices(key).any(|(at, _)| {
    let before = text.get(..at).and_then(|start| start.chars().next_back());
    let after = text.get(at.saturating_add(key.len())..).and_then(|end| end.chars().next());
    let opens = before.is_none_or(|c| matches!(c, '"' | '\'' | '`') || c.is_whitespace());
    let closes = after.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
    opens && closes
  });
  named && UNRECOGNIZED_KEY.is_match(&text)
}

#[cfg(test)]
mod tests {
  use serde_json::json;

  use super::{ServerForm, normalize_base_url, parse_voice_list, rejects_key, server_secret, suggested_voices};

  #[test]
  fn an_address_is_stored_with_its_version_and_without_a_pasted_path() {
    assert_eq!(
      normalize_base_url("http://192.168.1.10:8880").unwrap(),
      "http://192.168.1.10:8880/v1"
    );
    assert_eq!(
      normalize_base_url("https://speech.example/v1/models/").unwrap(),
      "https://speech.example/v1"
    );
    assert_eq!(
      normalize_base_url("https://gw.example/v4/route").unwrap(),
      "https://gw.example/v4/route"
    );
    normalize_base_url("ftp://speech.example").unwrap_err();
    normalize_base_url("https://user:pass@speech.example").unwrap_err();
  }

  #[test]
  fn a_key_never_follows_the_server_to_a_new_address_nor_crosses_the_internet_in_the_clear() {
    let first = server_secret(
      &ServerForm {
        base_url: "https://speech.example",
        api_key: "sk-first-key",
        ..ServerForm::default()
      },
      None,
    )
    .unwrap();
    let kept = server_secret(
      &ServerForm {
        base_url: "https://speech.example/v1",
        ..ServerForm::default()
      },
      Some(&first),
    )
    .unwrap();
    assert_eq!(kept.api_key.as_deref(), Some("sk-first-key"));
    let moved = server_secret(
      &ServerForm {
        base_url: "https://other.example",
        ..ServerForm::default()
      },
      Some(&first),
    )
    .unwrap();
    assert_eq!(moved.api_key, None);
    server_secret(
      &ServerForm {
        base_url: "http://speech.example",
        api_key: "sk-first-key",
        ..ServerForm::default()
      },
      None,
    )
    .unwrap_err();
    server_secret(
      &ServerForm {
        base_url: "http://127.0.0.1:8880",
        api_key: "sk-first-key",
        ..ServerForm::default()
      },
      None,
    )
    .unwrap();
  }

  #[test]
  fn a_voice_list_reads_in_each_shape_with_kokoro_voices_named() {
    let listed = parse_voice_list(&json!({ "voices": ["am_michael", "af_heart"] }));
    assert_eq!(
      listed.first().map(|voice| (voice.id.as_str(), voice.label.as_str())),
      Some(("af_heart", "Heart"))
    );
    assert_eq!(
      listed.get(1).and_then(|voice| voice.description.as_deref()),
      Some("American English, male")
    );
    let data = parse_voice_list(&json!({ "data": [{ "id": "vivian", "name": "Vivian" }] }));
    assert_eq!(data.first().map(|voice| voice.label.as_str()), Some("Vivian"));
  }

  #[test]
  fn a_strict_servers_refusal_offers_its_voices_and_names_the_field_it_refuses() {
    let refusal = json!({ "detail": "Unknown voice. Try using a supported voice: Vivian, Serena, voice.v1." });
    assert_eq!(suggested_voices(&refusal), ["Vivian", "Serena", "voice.v1"]);
    assert!(suggested_voices(&json!({ "detail": "voice not found" })).is_empty());
    assert!(rejects_key(
      &json!({ "detail": "Unrecognized key(s) in object: 'lang_code'" }),
      "lang_code"
    ));
    assert!(!rejects_key(&json!({ "detail": "model not found" }), "lang_code"));
  }
}
