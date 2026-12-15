//! Authenticated HTTP storage of the caller's model connections and of the models they run for each purpose, sign-ins to the
//! providers people reach with a subscription, the models each connection's provider lists, and the providers the server calls. A
//! stored key or sign-in is never answered back.

use std::result::Result as StdResult;

use axum::{
  Json,
  extract::{Path, Query, State, rejection::JsonRejection},
  http::StatusCode,
};
use pairidaezad_engine::{Error as EngineError, Identity};
use protocol::{
  AccountModels, AddOrganizationModel, CredentialPath, DeploymentModelSettings, DeploymentModelUpdate, DisconnectPreview, DisconnectQuery,
  FinishModelSignIn, ListedModel, MediaModels, MediaPath, MediaSelection, ModelCatalog, ModelRole, ModelRolePatch, ModelSetup, ModelSignIn,
  ModelSignInState, OrganizationModels, ProbeModels, RoleModel, RolePath, RoleSaveQuery, SaveModelCredential, SelectOrganizationModel,
  SignInPath, SpaceModelRoles, SpaceModels, StartModelSignIn,
};
use utoipa_axum::{router::OpenApiRouter, routes};
use validator::Validate;

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
};

/// Routes and OpenAPI descriptions for the caller's model connections and model roles, their sign-ins, the models a connection's
/// provider lists and the providers the server calls.
pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new()
    .routes(routes!(save_credential, delete_credential))
    .routes(routes!(models))
    .routes(routes!(save_model_role))
    .routes(routes!(role_models))
    .routes(routes!(disconnect_preview))
    .routes(routes!(space_models, set_space_models))
    .routes(routes!(save_space_model_role))
    .routes(routes!(model_setup))
    .routes(routes!(connection_models))
    .routes(routes!(catalog))
    .routes(routes!(probe))
    .routes(routes!(media))
    .routes(routes!(save_media))
    .routes(routes!(organization_models, add_organization_model))
    .routes(routes!(remove_organization_model))
    .routes(routes!(select_organization_model))
    .routes(routes!(start_sign_in))
    .routes(routes!(sign_in_state, cancel_sign_in))
    .routes(routes!(finish_sign_in))
    .routes(routes!(deployment_model, update_deployment_model))
}

#[utoipa::path(get, path = "/admin/deployment-model", operation_id = "deploymentModel", tag = "Admin", security(("bearer" = [])),
  description = "The model members without their own run on, without its key, and the providers an admin can choose. Admins only \
    (403): the accounts `PAIRIDAEZA_ADMIN_EMAILS` names, once their email is verified.",
  responses((status = 200, body = DeploymentModelSettings), (status = 401, body = String), (status = 403), (status = 404),
    (status = 500, body = String)))]
async fn deployment_model(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<DeploymentModelSettings>> {
  Ok(Json(api.engine.deployment_model(&Identity::from(claims), &api.admins).await?))
}

#[utoipa::path(put, path = "/admin/deployment-model", operation_id = "updateDeploymentModel", tag = "Admin", security(("bearer" = [])),
  request_body = DeploymentModelUpdate,
  description = "Sets the model members without their own run on, with the key that pays for it, sealed under the deployment's \
    keyring and never answered back; without a key, keeps the saved one, which only the same provider can. A null provider removes \
    the model and its key. Admins only (403).",
  responses((status = 200, body = DeploymentModelSettings), (status = 400, body = String), (status = 401, body = String),
    (status = 403), (status = 404), (status = 500, body = String)))]
async fn update_deployment_model(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<DeploymentModelUpdate>, JsonRejection>,
) -> Result<Json<DeploymentModelSettings>> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  Ok(Json(
    api
      .engine
      .update_deployment_model(&Identity::from(claims), &api.admins, request)
      .await?,
  ))
}

#[utoipa::path(post, path = "/me/model-sign-ins", operation_id = "startModelSignIn", tag = "Account", security(("bearer" = [])),
  request_body = StartModelSignIn,
  description = "Starts signing the caller in to a provider, by a device code or by a pasted redirect address (`mode`, the \
    provider's default when absent), and answers the code and the page to enter it on, or the provider's sign-in page. Once the \
    caller entered the code, or pasted back where the page sent them to `POST /me/model-sign-ins/{id}/finish`, the sign-in creates \
    or replaces their connection `credentialId`, keeping its settings.",
  responses((status = 201, body = ModelSignIn), (status = 400, body = String), (status = 401, body = String),
    (status = 502, body = String)))]
async fn start_sign_in(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<StartModelSignIn>, JsonRejection>,
) -> Result<(StatusCode, Json<ModelSignIn>)> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  let started = api.sign_ins.start(&api.engine, Identity::from(claims), request).await?;
  Ok((StatusCode::CREATED, Json(started)))
}

#[utoipa::path(get, path = "/me/model-sign-ins/{id}", operation_id = "modelSignIn", tag = "Account",
  params(("id" = String, Path, description = "Sign-in identifier: a UUID")), security(("bearer" = [])),
  description = "Where one of the caller's sign-ins is: waiting for the code, signed in with the connection saved, or failed.",
  responses((status = 200, body = ModelSignInState), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn sign_in_state(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SignInPath>,
) -> Result<Json<ModelSignInState>> {
  path.validate()?;
  let state = api.sign_ins.state(&Identity::from(claims), &path.id);
  state.map(Json).ok_or(Error::Engine(EngineError::NotFound))
}

#[utoipa::path(delete, path = "/me/model-sign-ins/{id}", operation_id = "cancelModelSignIn", tag = "Account",
  params(("id" = String, Path, description = "Sign-in identifier: a UUID")), security(("bearer" = [])),
  description = "Ends one of the caller's sign-ins; a sign-in that already saved its connection leaves the connection as it is.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404)))]
async fn cancel_sign_in(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SignInPath>,
) -> Result<StatusCode> {
  path.validate()?;
  if api.sign_ins.cancel(&Identity::from(claims), &path.id) {
    Ok(StatusCode::NO_CONTENT)
  } else {
    Err(Error::Engine(EngineError::NotFound))
  }
}

#[utoipa::path(post, path = "/me/model-sign-ins/{id}/finish", operation_id = "finishModelSignIn", tag = "Account",
  params(("id" = String, Path, description = "Sign-in identifier: a UUID")), security(("bearer" = [])),
  request_body = FinishModelSignIn,
  description = "Finishes one of the caller's browser sign-ins with what they pasted back from the provider's page: the address \
    their browser was sent to, its query, the `code#state` the page shows, or a bare code. The code is exchanged and the connection \
    saved. A value with no code (400) or another sign-in's state (409) leaves the sign-in waiting for another paste.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 409, body = String), (status = 502, body = String)))]
async fn finish_sign_in(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<SignInPath>,
  request: StdResult<Json<FinishModelSignIn>, JsonRejection>,
) -> Result<StatusCode> {
  path.validate()?;
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  api
    .sign_ins
    .finish(&api.engine, &Identity::from(claims), &path.id, &request.pasted)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/me/credentials/{id}", operation_id = "saveModelCredential", tag = "Account",
  params(("id" = String, Path, description = "Model connection identifier: a UUID")),
  security(("bearer" = [])), request_body = SaveModelCredential,
  description = "Stores the caller's API key for a model connection, replacing any stored before. The key is never answered back.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 500, body = String)))]
async fn save_credential(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<CredentialPath>,
  request: StdResult<Json<SaveModelCredential>, JsonRejection>,
) -> Result<StatusCode> {
  path.validate()?;
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  api.engine.save_connection(&Identity::from(claims), &path.id, request).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/me/credentials/{id}", operation_id = "deleteModelCredential", tag = "Account",
  params(("id" = String, Path, description = "Model connection identifier: a UUID")),
  security(("bearer" = [])), description = "Deletes the caller's API key for a model connection; deleting one not stored succeeds.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 500, body = String)))]
async fn delete_credential(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<CredentialPath>,
) -> Result<StatusCode> {
  path.validate()?;
  api.engine.credentials.delete(&Identity::from(claims), &path.id).await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/me/models", operation_id = "listModels", tag = "Account", security(("bearer" = [])),
  description = "The caller's model connections without their keys, the models they run for each purpose across their account, \
    the deployment's default model, which their main role runs while they chose none, and whether the main model reads images.",
  responses((status = 200, body = AccountModels), (status = 401, body = String), (status = 500, body = String)))]
async fn models(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<AccountModels>> {
  Ok(Json(api.engine.account_models(&Identity::from(claims)).await?))
}

#[utoipa::path(put, path = "/me/models/{role}", operation_id = "saveModelRole", tag = "Account",
  params(("role" = String, Path, description = "`main`, `approval` or `computer`"), RoleSaveQuery), security(("bearer" = [])),
  request_body = ModelRolePatch,
  description = "Changes the models the caller runs for one purpose across their account; what the change leaves out stays. Each \
    choice must run on one of the caller's connections. A new main model replaces the organization model of the space named, while \
    that space follows the account's models.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn save_model_role(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<RolePath>,
  Query(query): Query<RoleSaveQuery>,
  request: StdResult<Json<ModelRolePatch>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  api
    .engine
    .save_model_role(&Identity::from(claims), path.role, &request, query.space_id.as_deref())
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/me/model-roles/{role}/models", operation_id = "roleModels", tag = "Account",
  params(("role" = String, Path, description = "`main`, `approval` or `computer`")), security(("bearer" = [])),
  description = "The models the caller may choose for one purpose, from the catalog and their connections.",
  responses((status = 200, body = Vec<RoleModel>), (status = 400, body = String), (status = 401, body = String),
    (status = 500, body = String)))]
async fn role_models(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<RolePath>,
) -> Result<Json<Vec<RoleModel>>> {
  Ok(Json(api.engine.role_models(&Identity::from(claims), path.role).await?))
}

#[utoipa::path(get, path = "/me/models/disconnect-preview", operation_id = "modelDisconnectPreview", tag = "Account",
  params(DisconnectQuery), security(("bearer" = [])),
  description = "What disconnecting one of the caller's connections takes with it.",
  responses((status = 200, body = DisconnectPreview), (status = 400, body = String), (status = 401, body = String),
    (status = 500, body = String)))]
async fn disconnect_preview(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Query(query): Query<DisconnectQuery>,
) -> Result<Json<DisconnectPreview>> {
  Ok(Json(
    api
      .engine
      .credentials
      .disconnect_preview(&Identity::from(claims), &query.credential_id)
      .await?,
  ))
}

#[utoipa::path(get, path = "/me/models/{id}/models", operation_id = "listConnectionModels", tag = "Account",
  params(("id" = String, Path, description = "Model connection identifier: a UUID")), security(("bearer" = [])),
  description = "The models the provider of one of the caller's connections lists with its key, asked now, each with what the \
    model catalog knows of it. A connection signed in to its provider holds no key to ask with (409).",
  responses((status = 200, body = Vec<ListedModel>), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 409, body = String), (status = 500, body = String), (status = 502, body = String)))]
async fn connection_models(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<CredentialPath>,
) -> Result<Json<Vec<ListedModel>>> {
  path.validate()?;
  Ok(Json(api.engine.connection_models(&Identity::from(claims), &path.id).await?))
}

#[utoipa::path(get, path = "/models/catalog", operation_id = "modelCatalog", tag = "Account", security(("bearer" = [])),
  description = "The providers the server calls models of or signs people in to, in the order the Models page offers them, each \
    with the model it recommends and how it connects; and the hosted OpenAI-compatible endpoints the server knows.",
  responses((status = 200, body = ModelCatalog), (status = 401, body = String)))]
async fn catalog(State(api): State<Api>, _: Claims<AccessClaims>) -> Json<ModelCatalog> {
  Json(api.engine.model_catalog())
}

#[utoipa::path(post, path = "/models/probe", operation_id = "probeModels", tag = "Account", security(("bearer" = [])),
  request_body = ProbeModels,
  description = "The models a provider lists, asked now, before a connection to it is saved: the provider named, else the \
    OpenAI-compatible endpoint at `baseUrl`; with the key given, else the key of the caller's connection named, else none. A named \
    connection that is not the caller's is 404, a signed-in one 409; a provider that does not answer is 502.",
  responses((status = 200, body = Vec<ListedModel>), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 409, body = String), (status = 502, body = String)))]
async fn probe(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  request: StdResult<Json<ProbeModels>, JsonRejection>,
) -> Result<Json<Vec<ListedModel>>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(Json(api.engine.probe_models(&Identity::from(claims), request).await?))
}

#[utoipa::path(get, path = "/me/models/media", operation_id = "mediaModels", tag = "Account", security(("bearer" = [])),
  description = "The models the caller's key connections make images and videos with, by what each provider makes (OpenRouter's \
    read from its public catalog), and the one chosen of each while its connection still makes it. A provider catalog that does not \
    answer is 502.",
  responses((status = 200, body = MediaModels), (status = 401, body = String), (status = 500, body = String),
    (status = 502, body = String)))]
async fn media(State(api): State<Api>, Claims { claims, .. }: Claims<AccessClaims>) -> Result<Json<MediaModels>> {
  Ok(Json(api.engine.media_models(&Identity::from(claims)).await?))
}

#[utoipa::path(put, path = "/me/models/media/{kind}", operation_id = "saveMediaModel", tag = "Account",
  params(("kind" = String, Path, description = "`image` or `video`")), security(("bearer" = [])), request_body = MediaSelection,
  description = "Chooses the model the caller makes one kind of media with: one of the options `GET /me/models/media` offers \
    (400 otherwise). Answers the media models after.",
  responses((status = 200, body = MediaModels), (status = 400, body = String), (status = 401, body = String), (status = 500, body = String)))]
async fn save_media(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(path): Path<MediaPath>,
  request: StdResult<Json<MediaSelection>, JsonRejection>,
) -> Result<Json<MediaModels>> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  Ok(Json(api.engine.save_media(&Identity::from(claims), path.kind, request).await?))
}

#[utoipa::path(get, path = "/organizations/{id}/models", operation_id = "organizationModels", tag = "Organizations",
  params(("id" = String, Path, description = "Organization identifier")), security(("bearer" = [])),
  description = "The connections the organization shares with its members, without their keys; the one the caller runs as their \
    main model in its spaces; whether the caller manages them. 404 for an organization the caller does not belong to.",
  responses((status = 200, body = OrganizationModels), (status = 400, body = String), (status = 401, body = String), (status = 404),
    (status = 500, body = String)))]
async fn organization_models(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Json<OrganizationModels>> {
  Ok(Json(
    api.engine.credentials.organization_models(&Identity::from(claims), &id).await?,
  ))
}

#[utoipa::path(post, path = "/organizations/{id}/models", operation_id = "addOrganizationModel", tag = "Organizations",
  params(("id" = String, Path, description = "Organization identifier")), security(("bearer" = [])), request_body = AddOrganizationModel,
  description = "Shares a connection with the organization's members: its provider, the one model it runs and its key, sealed \
    under the organization's keyring and never answered back. Owners and admins only (403).",
  responses((status = 201), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404),
    (status = 500, body = String)))]
async fn add_organization_model(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<AddOrganizationModel>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(mut request) = request.map_err(Error::InvalidRequest)?;
  request.normalize();
  request.validate()?;
  api.engine.add_organization_model(&Identity::from(claims), &id, request).await?;
  Ok(StatusCode::CREATED)
}

#[utoipa::path(delete, path = "/organizations/{id}/models/{connection}", operation_id = "removeOrganizationModel", tag = "Organizations",
  params(("id" = String, Path, description = "Organization identifier"), ("connection" = String, Path, description = "Connection identifier")),
  security(("bearer" = [])),
  description = "Stops sharing a connection; the members who ran it run their own main model again. Owners and admins only (403).",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 403), (status = 404),
    (status = 500, body = String)))]
async fn remove_organization_model(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path((id, connection)): Path<(String, String)>,
) -> Result<StatusCode> {
  api
    .engine
    .credentials
    .remove_organization_model(&Identity::from(claims), &id, &connection)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/organizations/{id}/models/selected", operation_id = "selectOrganizationModel", tag = "Organizations",
  params(("id" = String, Path, description = "Organization identifier")), security(("bearer" = [])), request_body = SelectOrganizationModel,
  description = "Makes the caller run one of the organization's shared connections as their main model in its spaces, in place of \
    their own main model, which stays saved; or, with `null`, their own again.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn select_organization_model(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<SelectOrganizationModel>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  api
    .engine
    .credentials
    .select_organization_model(&Identity::from(claims), &id, request.id.as_deref())
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/spaces/{id}/models", operation_id = "spaceModels", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier")), security(("bearer" = [])),
  description = "Whether the space uses the caller's own choices for it instead of their account's, those choices, and whether \
    its own main model reads images.",
  responses((status = 200, body = SpaceModelRoles), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn space_models(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Json<SpaceModelRoles>> {
  Ok(Json(api.engine.space_models(&Identity::from(claims), &id).await?))
}

#[utoipa::path(get, path = "/spaces/{id}/model-setup", operation_id = "spaceModelSetup", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier")), security(("bearer" = [])),
  description = "What runs for the caller in the space while no bot runs its own model, and whether they need to connect one.",
  responses((status = 200, body = ModelSetup), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn model_setup(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
) -> Result<Json<ModelSetup>> {
  Ok(Json(api.engine.credentials.model_setup(&Identity::from(claims), &id).await?))
}

#[utoipa::path(put, path = "/spaces/{id}/models", operation_id = "setSpaceModels", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier")), security(("bearer" = [])), request_body = SpaceModels,
  description = "Makes the space use the caller's own choices for it, or follow their account's models again and forget its own.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 500, body = String)))]
async fn set_space_models(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path(id): Path<String>,
  request: StdResult<Json<SpaceModels>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  api
    .engine
    .credentials
    .set_space_override(&Identity::from(claims), &id, request.overridden)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/spaces/{id}/models/{role}", operation_id = "saveSpaceModelRole", tag = "Spaces",
  params(("id" = String, Path, description = "Space identifier"), ("role" = String, Path, description = "`main`, `approval` or `computer`")),
  security(("bearer" = [])), request_body = ModelRolePatch,
  description = "Changes the models the caller runs for one purpose in the space; what the change leaves out stays. Each choice must \
    run on one of the caller's connections. With `requireActiveOverride`, a space that follows the account's models is refused.",
  responses((status = 204), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 409, body = String),
    (status = 500, body = String)))]
async fn save_space_model_role(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  Path((id, role)): Path<(String, ModelRole)>,
  request: StdResult<Json<ModelRolePatch>, JsonRejection>,
) -> Result<StatusCode> {
  let Json(request) = request.map_err(Error::InvalidRequest)?;
  request.validate()?;
  api
    .engine
    .save_space_model_role(&Identity::from(claims), &id, role, &request)
    .await?;
  Ok(StatusCode::NO_CONTENT)
}
