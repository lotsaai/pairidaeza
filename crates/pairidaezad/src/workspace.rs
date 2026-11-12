//! Authenticated workspace bootstrap and fixture document transport.

use crate::{
  Claims, Error, Result,
  api::{AccessClaims, Api},
  mock_api::{MockDocument, MockDocumentPatch, MockSnapshot},
};
use axum::{
  Json,
  extract::{Path, State},
  http::StatusCode,
  response::{IntoResponse, Response},
};
use axum_extra::{
  TypedHeader,
  headers::{Authorization, authorization::Bearer},
};
use pairidaezad_engine::{BotService, Owner};
use protocol::{StoredBot, User};
use serde::{Deserialize, Serialize};
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Clone)]
pub(crate) struct Workspace {
  spaces: Vec<String>,
  default_space: String,
}

#[derive(Deserialize)]
struct FixtureWorkspace {
  spaces: Vec<FixtureSpace>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FixtureSpace {
  id: String,
  is_default: bool,
}

impl Workspace {
  pub(crate) fn new() -> Result<Self> {
    let fixture: FixtureWorkspace = serde_json::from_str(include_str!("../fixtures/workspace.json"))?;
    let default_space = fixture
      .spaces
      .iter()
      .find(|space| space.is_default)
      .ok_or(Error::InvalidWorkspace("default space"))?
      .id
      .clone();
    let spaces = fixture.spaces.into_iter().map(|space| space.id).collect();
    Ok(Self { spaces, default_space })
  }

  pub(crate) fn spaces(&self) -> &[String] {
    &self.spaces
  }
}

pub(crate) fn current_spaces(documents: &MockSnapshot) -> Result<Vec<String>> {
  let workspace = documents.get("workspace").ok_or(Error::MissingWorkspace)?;
  let spaces = workspace.state.get("spaces").ok_or(Error::InvalidWorkspace("spaces"))?;
  let spaces: Vec<FixtureSpace> = serde_json::from_value(spaces.clone())?;
  Ok(spaces.into_iter().map(|space| space.id).collect())
}

#[derive(Serialize, utoipa::ToSchema)]
struct Bootstrap {
  user: User,
  documents: MockSnapshot,
}

pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new().routes(routes!(bootstrap)).routes(routes!(patch_document))
}

async fn durable_bots(api: &Api, claims: &AccessClaims) -> Result<Vec<StoredBot>> {
  let owner = Owner {
    issuer: claims.iss.clone(),
    subject: claims.sub.clone(),
  };
  let mut client = api.pool.get().await?;
  let mut service = BotService::new(&mut client, api.workspace.spaces());
  service.ensure_default(&owner, &api.workspace.default_space).await?;
  service.list(&owner).await.map_err(Into::into)
}

fn overlay(document: &mut MockDocument, user: &User, bots: &[StoredBot]) -> Result<()> {
  document
    .state
    .insert("account".into(), serde_json::json!({ "name": user.name, "email": user.email }));
  document.state.insert("bots".into(), serde_json::to_value(bots)?);
  let chats = document
    .state
    .get_mut("chats")
    .and_then(serde_json::Value::as_array_mut)
    .ok_or(Error::InvalidWorkspace("chats"))?;
  for bot in bots {
    let mut found = false;
    for chat in chats.iter_mut() {
      let Some(chat) = chat.as_object_mut() else {
        return Err(Error::InvalidWorkspace("chats"));
      };
      let Some(ids) = chat.get("botIds").and_then(serde_json::Value::as_array) else {
        return Err(Error::InvalidWorkspace("chat botIds"));
      };
      if ids.len() == 1 && ids.first().and_then(serde_json::Value::as_str) == Some(bot.id.as_str()) {
        chat.insert("title".into(), bot.definition.name.clone().into());
        found = true;
      }
    }
    if !found {
      chats.push(serde_json::json!({ "id": bot.id, "botIds": [bot.id], "title": bot.definition.name, "preview": "", "time": "", "spaceId": bot.space_id }));
    }
  }
  // Chats keep only bots that exist: a bot's own chat goes with it, a group under two members dissolves.
  let mut pruned = Vec::with_capacity(chats.len());
  for mut chat in chats.drain(..) {
    let ids = chat
      .get_mut("botIds")
      .and_then(serde_json::Value::as_array_mut)
      .ok_or(Error::InvalidWorkspace("chat botIds"))?;
    let own = ids.len() == 1;
    ids.retain(|id| bots.iter().any(|bot| id.as_str() == Some(bot.id.as_str())));
    if ids.len() >= if own { 1 } else { 2 } {
      pruned.push(chat);
    }
  }
  *chats = pruned;
  Ok(())
}

#[utoipa::path(get, path = "/data/bootstrap", operation_id = "bootstrapWorkspace", tag = "Workspace",
  security(("bearer" = [])), responses((status = 200, body = Bootstrap), (status = 401, body = String), (status = 500, body = String)))]
async fn bootstrap(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<Bootstrap>> {
  let user = api.user(&claims, bearer.token()).await?;
  let bots = durable_bots(&api, &claims).await?;
  let mut documents = api.documents.snapshot(claims.iss, claims.sub).await;
  overlay(documents.get_mut("workspace").ok_or(Error::MissingWorkspace)?, &user, &bots)?;
  Ok(Json(Bootstrap { user, documents }))
}

#[utoipa::path(patch, path = "/data/documents/{namespace}", operation_id = "patchMockDocument", tag = "Workspace",
  params(("namespace" = String, Path)), request_body = MockDocumentPatch, security(("bearer" = [])),
  responses((status = 200, body = MockDocument), (status = 400, body = String), (status = 401, body = String), (status = 404), (status = 409, body = MockDocument)))]
async fn patch_document(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
  Path(namespace): Path<String>,
  Json(patch): Json<MockDocumentPatch>,
) -> Result<Response> {
  let overlay_data = if namespace == "workspace" {
    Some((api.user(&claims, bearer.token()).await?, durable_bots(&api, &claims).await?))
  } else {
    None
  };
  let result = api
    .documents
    .update(claims.iss.clone(), claims.sub.clone(), &namespace, patch)
    .await;
  let (status, mut document) = match result {
    Ok(document) => (StatusCode::OK, document),
    Err((status, Some(document))) => (status, document),
    Err((status, None)) => return Ok(status.into_response()),
  };
  if let Some((user, bots)) = overlay_data {
    overlay(&mut document, &user, &bots)?;
  }
  Ok((status, Json(document)).into_response())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn overlay_shows_only_existing_bots_and_their_chats() {
    let bot = StoredBot {
      id: "chief".into(),
      space_id: "personal".into(),
      parent_bot_id: None,
      is_default: false,
      revision: 1,
      created_at: "2026-01-01T00:00:00Z".into(),
      updated_at: "2026-01-01T00:00:00Z".into(),
      definition: protocol::BotDefinition {
        name: "Renamed".into(),
        color: "#123456".into(),
        instructions: String::new(),
        description: String::new(),
        avatar_set: None,
        notify_on_finish: false,
        computer_mode: protocol::ComputerMode::default(),
        model: None,
        thinking_level: None,
        memory_scope: None,
        voice_id: None,
        auto_speak: false,
        team_chat_ambient_enabled: false,
        team_chat_rules: String::new(),
        cross_space_communication: true,
        daily_check_ins: true,
        fleet_management: true,
        reply_mode: protocol::ReplyMode::Chat,
        disabled_builtin_tools: Vec::new(),
      },
    };
    let mut created = bot.clone();
    created.id = "new-bot".into();
    created.definition.name = "New bot".into();
    let mut researcher = bot.clone();
    researcher.id = "researcher".into();
    let mut writer = bot.clone();
    writer.id = "writer".into();
    let user = User {
      id: "issuer|subject".into(),
      name: "Real user".into(),
      email: "user@example.com".into(),
      email_verified: true,
      picture: None,
      username: None,
      given_name: None,
      family_name: None,
      locale: None,
    };
    let mut document = crate::mock_api::MockDocuments::fixtures().unwrap().remove("workspace").unwrap();
    let messages = document.state["messages"].clone();
    overlay(&mut document, &user, &[bot, created, researcher.clone(), writer]).unwrap();
    assert_eq!(document.state["messages"], messages);
    assert_eq!(document.state["bots"].as_array().unwrap().len(), 4);
    assert_eq!(document.state["account"]["name"], "Real user");
    let chats = document.state["chats"].as_array().unwrap();
    assert!(
      chats
        .iter()
        .any(|chat| chat["id"] == "chief" && chat["title"] == "Renamed" && chat["preview"].as_str().is_some_and(|s| !s.is_empty()))
    );
    assert!(
      chats
        .iter()
        .any(|chat| chat["id"] == "new-bot" && chat["botIds"][0] == "new-bot" && chat["spaceId"] == "personal")
    );
    assert!(!chats.iter().any(|chat| chat["id"] == "inbox"), "a missing bot's own chat goes");
    assert!(
      chats
        .iter()
        .any(|chat| chat["id"] == "launch" && chat["botIds"] == serde_json::json!(["researcher", "writer"])),
      "a group keeps its remaining bots"
    );
    overlay(&mut document, &user, &[researcher]).unwrap();
    let chats = document.state["chats"].as_array().unwrap();
    assert!(!chats.iter().any(|chat| chat["id"] == "launch"), "a group under two bots dissolves");
    overlay(&mut document, &user, &[]).unwrap();
    assert!(document.state["bots"].as_array().unwrap().is_empty());
    assert!(document.state["chats"].as_array().unwrap().is_empty());
    assert_eq!(document.state["messages"], messages);
  }
}
