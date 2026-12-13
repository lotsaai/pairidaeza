//! Authenticated HTTP access to the caller's voice: the providers voice connects to, the caller's connections (account-wide), what their
//! account's copy of their voice or a space's own copy for them chose, the voices and speech models a connection offers, and speaking
//! with the copy's voice.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{Path, State, rejection::JsonRejection},
  http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
  response::IntoResponse,
};
use pairidaezad_engine::{Clip, Identity, VoiceCopy};
use protocol::{
  ConnectVoice, SetSpeechModel, SetVoice, SpeakVoice, VoiceCatalogEntry, VoiceCredential, VoiceInfo, VoiceModelInfo, VoiceStatus,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for voice.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(catalog))
    .routes(routes!(credentials))
    .routes(routes!(status))
    .routes(routes!(set_voice))
    .routes(routes!(connect, disconnect))
    .routes(routes!(voices))
    .routes(routes!(models))
    .routes(routes!(speech_model))
    .routes(routes!(speak))
    .routes(routes!(space_credentials))
    .routes(routes!(space_status))
    .routes(routes!(space_set_voice))
    .routes(routes!(space_connect))
    .routes(routes!(space_voices))
    .routes(routes!(space_models))
    .routes(routes!(space_speech_model))
    .routes(routes!(space_speak))
}

#[derive(Debug, Deserialize, IntoParams)]
struct ProviderPath {
  /// The provider's id.
  provider: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct SpacePath {
  /// The space's identifier.
  id: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct SpaceProviderPath {
  /// The space's identifier.
  id: String,
  /// The provider's id.
  provider: String,
}

/// A request body, parsed and validated once.
fn body<T: Validate>(request: StdResult<Json<T>, JsonRejection>) -> Result<T> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(request)
}

/// The answer of a sample: the audio, never cached, with the voice the provider spoke with when it used another.
fn clip(clip: Clip) -> Result<impl IntoResponse> {
  let mut headers = HeaderMap::new();
  headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(clip.mime));
  headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
  if let Some(voice) = clip.voice_id {
    headers.insert(
      HeaderName::from_static("x-voice-id"),
      HeaderValue::from_str(&voice).map_err(Error::Header)?,
    );
  }
  Ok((headers, clip.bytes))
}

#[utoipa::path(get, path = "/voice/catalog", operation_id = "voiceCatalog", tag = "Voice", security(("bearer" = [])),
  description = "The speech providers voice connects to, with what each one's connection form needs; one that can use a model \
    connection lists the caller's connections to it.",
  responses((status = 200, body = [VoiceCatalogEntry]), (status = 401, body = String)))]
async fn catalog(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<VoiceCatalogEntry>>> {
  Ok(Json(api.engine.voice_catalog(&Identity::from(claims)).await?))
}

#[utoipa::path(get, path = "/me/voice/credentials", operation_id = "voiceCredentials", tag = "Voice", security(("bearer" = [])),
  description = "The caller's voice connections, newest first, never their keys, with what their account's voice chose for each.",
  responses((status = 200, body = [VoiceCredential]), (status = 401, body = String), (status = 404)))]
async fn credentials(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<Vec<VoiceCredential>>> {
  Ok(Json(
    api.engine.voice.credentials(&Identity::from(claims), VoiceCopy::Account).await?,
  ))
}

#[utoipa::path(get, path = "/me/voice/status", operation_id = "voiceStatus", tag = "Voice", security(("bearer" = [])),
  description = "What the caller's account voice speaks with.",
  responses((status = 200, body = VoiceStatus), (status = 401, body = String), (status = 404)))]
async fn status(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<VoiceStatus>> {
  Ok(Json(api.engine.voice.status(&Identity::from(claims), VoiceCopy::Account).await?))
}

#[utoipa::path(put, path = "/me/voice/voice", operation_id = "setVoice", tag = "Voice", security(("bearer" = [])), request_body = SetVoice,
  description = "Makes a connection's voice the one the caller's account speaks with.",
  responses((status = 200, body = VoiceStatus), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn set_voice(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<SetVoice>, JsonRejection>,
) -> Result<Json<VoiceStatus>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .voice
      .set_voice(&Identity::from(claims), VoiceCopy::Account, &request)
      .await?,
  ))
}

#[utoipa::path(put, path = "/me/voice/providers/{provider}", operation_id = "connectVoice", tag = "Voice", params(ProviderPath),
  security(("bearer" = [])), request_body = ConnectVoice,
  description = "Connects a speech provider, or replaces its connection, after checking the key with the provider, and makes it the \
    voice the caller's account speaks with.",
  responses((status = 200, body = VoiceCredential), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn connect(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ProviderPath>,
  request: StdResult<Json<ConnectVoice>, JsonRejection>,
) -> Result<Json<VoiceCredential>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .connect_voice(&Identity::from(claims), VoiceCopy::Account, &path.provider, request)
      .await?,
  ))
}

#[utoipa::path(delete, path = "/me/voice/providers/{provider}", operation_id = "disconnectVoice", tag = "Voice", params(ProviderPath),
  security(("bearer" = [])), description = "Disconnects a speech provider, with what every copy of the caller's voice chose for it.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn disconnect(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ProviderPath>,
) -> Result<StatusCode> {
  api.engine.voice.disconnect(&Identity::from(claims), &path.provider).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/me/voice/providers/{provider}/voices", operation_id = "voiceVoices", tag = "Voice", params(ProviderPath),
  security(("bearer" = [])),
  description = "The voices of the caller's connection to the provider, of the speech model their account chose; none when it is not \
    connected.",
  responses((status = 200, body = [VoiceInfo]), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 503, body = String)))]
async fn voices(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ProviderPath>,
) -> Result<Json<Vec<VoiceInfo>>> {
  Ok(Json(
    api
      .engine
      .voice_voices(&Identity::from(claims), VoiceCopy::Account, &path.provider)
      .await?,
  ))
}

#[utoipa::path(get, path = "/me/voice/providers/{provider}/models", operation_id = "voiceModels", tag = "Voice", params(ProviderPath),
  security(("bearer" = [])), description = "The speech models the caller's connection to the provider lists.",
  responses((status = 200, body = [VoiceModelInfo]), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 503, body = String)))]
async fn models(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ProviderPath>,
) -> Result<Json<Vec<VoiceModelInfo>>> {
  Ok(Json(
    api
      .engine
      .voice_models(&Identity::from(claims), VoiceCopy::Account, &path.provider)
      .await?,
  ))
}

#[utoipa::path(put, path = "/me/voice/providers/{provider}/speech-model", operation_id = "setVoiceSpeechModel", tag = "Voice",
  params(ProviderPath), security(("bearer" = [])), request_body = SetSpeechModel,
  description = "Sets the speech model the caller's account uses with the provider; a voice the model lacks is replaced with its first.",
  responses((status = 200, body = VoiceCredential), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn speech_model(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<ProviderPath>,
  request: StdResult<Json<SetSpeechModel>, JsonRejection>,
) -> Result<Json<VoiceCredential>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .set_speech_model(&Identity::from(claims), VoiceCopy::Account, &path.provider, &request)
      .await?,
  ))
}

#[utoipa::path(post, path = "/me/voice/speak", operation_id = "speakVoice", tag = "Voice", security(("bearer" = [])),
  request_body = SpeakVoice,
  description = "Speaks the text with the voice the caller's account speaks with. `x-voice-id` names the voice the provider used when it \
    was another than the one chosen.",
  responses((status = 200, content_type = "audio/mpeg", body = Vec<u8>), (status = 400, body = String), (status = 401, body = String),
    (status = 404), (status = 503, body = String)))]
async fn speak(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<SpeakVoice>, JsonRejection>,
) -> Result<impl IntoResponse> {
  let request = body(request)?;
  clip(api.engine.speak(&Identity::from(claims), VoiceCopy::Account, &request.text).await?)
}

#[utoipa::path(get, path = "/spaces/{id}/voice/credentials", operation_id = "spaceVoiceCredentials", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])),
  description = "The caller's voice connections, with what the space's own voice for them chose for each.",
  responses((status = 200, body = [VoiceCredential]), (status = 401, body = String), (status = 404)))]
async fn space_credentials(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<Vec<VoiceCredential>>> {
  Ok(Json(
    api
      .engine
      .voice
      .credentials(&Identity::from(claims), VoiceCopy::Space(&path.id))
      .await?,
  ))
}

#[utoipa::path(get, path = "/spaces/{id}/voice/status", operation_id = "spaceVoiceStatus", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), description = "What the space's own voice for the caller speaks with.",
  responses((status = 200, body = VoiceStatus), (status = 401, body = String), (status = 404)))]
async fn space_status(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
) -> Result<Json<VoiceStatus>> {
  Ok(Json(
    api.engine.voice.status(&Identity::from(claims), VoiceCopy::Space(&path.id)).await?,
  ))
}

#[utoipa::path(put, path = "/spaces/{id}/voice/voice", operation_id = "setSpaceVoice", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), request_body = SetVoice,
  description = "Makes a connection's voice the one the space's own voice for the caller speaks with.",
  responses((status = 200, body = VoiceStatus), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn space_set_voice(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<SetVoice>, JsonRejection>,
) -> Result<Json<VoiceStatus>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .voice
      .set_voice(&Identity::from(claims), VoiceCopy::Space(&path.id), &request)
      .await?,
  ))
}

#[utoipa::path(put, path = "/spaces/{id}/voice/providers/{provider}", operation_id = "connectSpaceVoice", tag = "Spaces",
  params(SpaceProviderPath), security(("bearer" = [])), request_body = ConnectVoice,
  description = "Connects a speech provider the caller lacks, account-wide, and makes it the space's own voice for them.",
  responses((status = 200, body = VoiceCredential), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn space_connect(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpaceProviderPath>,
  request: StdResult<Json<ConnectVoice>, JsonRejection>,
) -> Result<Json<VoiceCredential>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .connect_voice(&Identity::from(claims), VoiceCopy::Space(&path.id), &path.provider, request)
      .await?,
  ))
}

#[utoipa::path(get, path = "/spaces/{id}/voice/providers/{provider}/voices", operation_id = "spaceVoiceVoices", tag = "Spaces",
  params(SpaceProviderPath), security(("bearer" = [])),
  description = "The voices of the caller's connection to the provider, of the speech model the space's own voice chose.",
  responses((status = 200, body = [VoiceInfo]), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 503, body = String)))]
async fn space_voices(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpaceProviderPath>,
) -> Result<Json<Vec<VoiceInfo>>> {
  Ok(Json(
    api
      .engine
      .voice_voices(&Identity::from(claims), VoiceCopy::Space(&path.id), &path.provider)
      .await?,
  ))
}

#[utoipa::path(get, path = "/spaces/{id}/voice/providers/{provider}/models", operation_id = "spaceVoiceModels", tag = "Spaces",
  params(SpaceProviderPath), security(("bearer" = [])), description = "The speech models the caller's connection to the provider lists.",
  responses((status = 200, body = [VoiceModelInfo]), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 503, body = String)))]
async fn space_models(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpaceProviderPath>,
) -> Result<Json<Vec<VoiceModelInfo>>> {
  Ok(Json(
    api
      .engine
      .voice_models(&Identity::from(claims), VoiceCopy::Space(&path.id), &path.provider)
      .await?,
  ))
}

#[utoipa::path(put, path = "/spaces/{id}/voice/providers/{provider}/speech-model", operation_id = "setSpaceVoiceSpeechModel",
  tag = "Spaces", params(SpaceProviderPath), security(("bearer" = [])), request_body = SetSpeechModel,
  description = "Sets the speech model the space's own voice for the caller uses with the provider.",
  responses((status = 200, body = VoiceCredential), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn space_speech_model(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpaceProviderPath>,
  request: StdResult<Json<SetSpeechModel>, JsonRejection>,
) -> Result<Json<VoiceCredential>> {
  let request = body(request)?;
  Ok(Json(
    api
      .engine
      .set_speech_model(&Identity::from(claims), VoiceCopy::Space(&path.id), &path.provider, &request)
      .await?,
  ))
}

#[utoipa::path(post, path = "/spaces/{id}/voice/speak", operation_id = "speakSpaceVoice", tag = "Spaces", params(SpacePath),
  security(("bearer" = [])), request_body = SpeakVoice,
  description = "Speaks the text with the voice the space's own voice for the caller speaks with.",
  responses((status = 200, content_type = "audio/mpeg", body = Vec<u8>), (status = 400, body = String), (status = 401, body = String),
    (status = 404), (status = 503, body = String)))]
async fn space_speak(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SpacePath>,
  request: StdResult<Json<SpeakVoice>, JsonRejection>,
) -> Result<impl IntoResponse> {
  let request = body(request)?;
  clip(
    api
      .engine
      .speak(&Identity::from(claims), VoiceCopy::Space(&path.id), &request.text)
      .await?,
  )
}
