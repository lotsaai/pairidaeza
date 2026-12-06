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
use pairidaezad_engine::{BotService, Identity};
use protocol::{Organization, OrganizationRole, StoredBot, User};
use serde::Serialize;
use serde_json::{Value, json};
use utoipa_axum::{router::OpenApiRouter, routes};

/// The space id the fixture document's chats and sections were written against.
const FIXTURE_SPACE: &str = "personal";

#[derive(Serialize, utoipa::ToSchema)]
struct Bootstrap {
  user: User,
  documents: MockSnapshot,
}

pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new().routes(routes!(bootstrap)).routes(routes!(patch_document))
}

/// What the workspace document shows from durable state: the caller's profile, organizations and bots.
struct Durable {
  user: User,
  organizations: Vec<Organization>,
  bots: Vec<StoredBot>,
}

impl Api {
  async fn durable(&self, claims: &AccessClaims, token: &str) -> Result<Durable> {
    let user = self.user(claims, token).await?;
    let organizations = self.organizations(claims, &user).await?;
    let client = self.pool.get().await?;
    let bots = BotService::new(&client).list(&Identity::from(claims.clone())).await?;
    Ok(Durable { user, organizations, bots })
  }
}

fn overlay(document: &mut MockDocument, durable: &Durable) -> Result<()> {
  let Durable { user, organizations, bots } = durable;
  let personal_space = organizations
    .iter()
    .filter(|organization| organization.is_personal)
    .flat_map(|organization| &organization.spaces)
    .find(|space| space.is_default)
    .ok_or(Error::InvalidWorkspace("default space"))?;
  document
    .state
    .insert("account".into(), json!({ "name": user.name, "email": user.email }));
  document.state.insert("bots".into(), serde_json::to_value(bots)?);
  let spaces: Vec<Value> = organizations
    .iter()
    .flat_map(|organization| &organization.spaces)
    .map(|space| {
      let members: Vec<Value> = space
        .members
        .iter()
        .map(|member| json!({ "id": member.id, "name": member.name, "email": member.email, "role": member.role }))
        .collect();
      json!({
        "id": space.id, "organizationId": space.organization_id, "name": space.name, "isDefault": space.is_default,
        "revision": space.revision, "members": members, "openInvites": 0,
      })
    })
    .collect();
  document.state.insert("spaces".into(), spaces.into());
  let organizations: Vec<Value> = organizations
    .iter()
    .map(|organization| {
      json!({
        "id": organization.id, "name": organization.name, "isPersonal": organization.is_personal,
        "revision": organization.revision, "memberCount": organization.member_count,
        "canManage": matches!(organization.role, OrganizationRole::Owner | OrganizationRole::Admin), "role": organization.role,
      })
    })
    .collect();
  document.state.insert("organizations".into(), organizations.into());
  // Fixture chats and sections still name the fixture's space; they belong to the caller's own default space.
  for field in ["chats", "sections"] {
    let items = document
      .state
      .get_mut(field)
      .and_then(Value::as_array_mut)
      .ok_or(Error::InvalidWorkspace(field))?;
    for item in items.iter_mut() {
      if let Some(space_id) = item.get_mut("spaceId").filter(|space_id| *space_id == FIXTURE_SPACE) {
        *space_id = personal_space.id.clone().into();
      }
    }
  }
  let chats = document
    .state
    .get_mut("chats")
    .and_then(Value::as_array_mut)
    .ok_or(Error::InvalidWorkspace("chats"))?;
  for bot in bots {
    let mut found = false;
    for chat in chats.iter_mut() {
      let Some(chat) = chat.as_object_mut() else {
        return Err(Error::InvalidWorkspace("chats"));
      };
      let Some(ids) = chat.get("botIds").and_then(Value::as_array) else {
        return Err(Error::InvalidWorkspace("chat botIds"));
      };
      if ids.len() == 1 && ids.first().and_then(Value::as_str) == Some(bot.id.as_str()) {
        chat.insert("title".into(), bot.definition.name.clone().into());
        found = true;
      }
    }
    if !found {
      chats.push(
        json!({ "id": bot.id, "botIds": [bot.id], "title": bot.definition.name, "preview": "", "time": "", "spaceId": bot.space_id }),
      );
    }
  }
  // Chats keep only bots that exist: a bot's own chat goes with it, a group under two members dissolves.
  let mut pruned = Vec::with_capacity(chats.len());
  for mut chat in chats.drain(..) {
    let ids = chat
      .get_mut("botIds")
      .and_then(Value::as_array_mut)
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
  let durable = api.durable(&claims, bearer.token()).await?;
  let mut documents = api.documents.snapshot(claims.iss, claims.sub).await;
  overlay(documents.get_mut("workspace").ok_or(Error::MissingWorkspace)?, &durable)?;
  Ok(Json(Bootstrap {
    user: durable.user,
    documents,
  }))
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
  let durable = if namespace == "workspace" {
    Some(api.durable(&claims, bearer.token()).await?)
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
  if let Some(durable) = durable {
    overlay(&mut document, &durable)?;
  }
  Ok((status, Json(document)).into_response())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::mock_api::MockDocuments;
  use protocol::{BotDefinition, ComputerMode, Member, ReplyMode, Space, SpaceRole};

  fn bot(id: &str, name: &str) -> StoredBot {
    StoredBot {
      id: id.into(),
      space_id: "space-1".into(),
      parent_bot_id: None,
      is_default: false,
      revision: 1,
      created_at: "2026-01-01T00:00:00Z".into(),
      updated_at: "2026-01-01T00:00:00Z".into(),
      definition: BotDefinition {
        name: name.into(),
        color: "#123456".into(),
        instructions: String::new(),
        description: String::new(),
        avatar_set: None,
        notify_on_finish: false,
        computer_mode: ComputerMode::default(),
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
        reply_mode: ReplyMode::Chat,
        disabled_builtin_tools: Vec::new(),
      },
    }
  }

  fn durable(bots: Vec<StoredBot>) -> Durable {
    Durable {
      user: User {
        id: "issuer|subject".into(),
        name: "Real user".into(),
        email: "user@example.com".into(),
        email_verified: true,
        picture: None,
        username: None,
        given_name: None,
        family_name: None,
        locale: None,
      },
      organizations: vec![Organization {
        id: "org-1".into(),
        name: "Real user".into(),
        is_personal: true,
        revision: 2,
        member_count: 1,
        role: OrganizationRole::Owner,
        spaces: vec![Space {
          id: "space-1".into(),
          organization_id: "org-1".into(),
          name: "Personal".into(),
          is_default: true,
          revision: 3,
          role: SpaceRole::Owner,
          members: vec![Member {
            id: "user-1".into(),
            name: "Real user".into(),
            email: "user@example.com".into(),
            picture: Some("https://example.com/me.png".into()),
            role: SpaceRole::Owner,
          }],
        }],
      }],
      bots,
    }
  }

  #[test]
  fn overlay_shows_durable_spaces_bots_and_their_chats() {
    let mut document = MockDocuments::fixtures().unwrap().remove("workspace").unwrap();
    let messages = document.state["messages"].clone();
    let bots = vec![
      bot("chief", "Renamed"),
      bot("new-bot", "New bot"),
      bot("researcher", "Researcher"),
      bot("writer", "Writer"),
    ];
    overlay(&mut document, &durable(bots)).unwrap();
    assert_eq!(document.state["messages"], messages);
    assert_eq!(document.state["bots"].as_array().unwrap().len(), 4);
    assert_eq!(document.state["account"]["name"], "Real user");
    assert_eq!(
      document.state["spaces"],
      json!([{ "id": "space-1", "organizationId": "org-1", "name": "Personal", "isDefault": true, "revision": 3, "openInvites": 0,
        "members": [{ "id": "user-1", "name": "Real user", "email": "user@example.com", "role": "owner" }] }])
    );
    assert_eq!(
      document.state["organizations"],
      json!([{ "id": "org-1", "name": "Real user", "isPersonal": true, "revision": 2, "memberCount": 1, "canManage": true, "role": "owner" }])
    );
    assert!(
      document.state["sections"]
        .as_array()
        .unwrap()
        .iter()
        .all(|section| section["spaceId"] == "space-1")
    );
    let chats = document.state["chats"].as_array().unwrap();
    assert!(
      chats.iter().all(|chat| chat["spaceId"] == "space-1"),
      "fixture chats move into the real default space"
    );
    assert!(
      chats
        .iter()
        .any(|chat| chat["id"] == "chief" && chat["title"] == "Renamed" && chat["preview"].as_str().is_some_and(|s| !s.is_empty()))
    );
    assert!(chats.iter().any(|chat| chat["id"] == "new-bot" && chat["botIds"][0] == "new-bot"));
    assert!(!chats.iter().any(|chat| chat["id"] == "inbox"), "a missing bot's own chat goes");
    assert!(
      chats
        .iter()
        .any(|chat| chat["id"] == "launch" && chat["botIds"] == json!(["researcher", "writer"])),
      "a group keeps its remaining bots"
    );
    overlay(&mut document, &durable(vec![bot("researcher", "Researcher")])).unwrap();
    let chats = document.state["chats"].as_array().unwrap();
    assert!(!chats.iter().any(|chat| chat["id"] == "launch"), "a group under two bots dissolves");
    overlay(&mut document, &durable(Vec::new())).unwrap();
    assert!(document.state["bots"].as_array().unwrap().is_empty());
    assert!(document.state["chats"].as_array().unwrap().is_empty());
    assert_eq!(document.state["messages"], messages);
  }
}
