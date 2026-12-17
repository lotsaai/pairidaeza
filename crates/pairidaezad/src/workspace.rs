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
use pairidaezad_engine::{Identity, Workspace};
use protocol::{Preferences, User};
use serde::Serialize;
use serde_json::{Value, json};
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(Serialize, utoipa::ToSchema)]
struct Bootstrap {
  user: User,
  preferences: Preferences,
  documents: MockSnapshot,
}

pub(crate) fn router() -> OpenApiRouter<Api> {
  OpenApiRouter::new().routes(routes!(bootstrap)).routes(routes!(patch_document))
}

fn overlay(document: &mut MockDocument, workspace: &Workspace) -> Result<()> {
  let Workspace {
    user,
    organizations,
    bots,
    chats,
    sections,
    ..
  } = workspace;
  document
    .state
    .insert("account".into(), json!({ "name": user.name, "email": user.email }));
  document.state.insert("bots".into(), serde_json::to_value(bots)?);
  let spaces: Vec<Value> = organizations
    .iter()
    .flat_map(|managed| &managed.organization.spaces)
    .map(|space| {
      let members: Vec<Value> = space
        .members
        .iter()
        .map(|member| json!({ "id": member.id, "name": member.name, "email": member.email, "role": member.role }))
        .collect();
      json!({
        "id": space.id, "organizationId": space.organization_id, "name": space.name, "isDefault": space.is_default,
        "revision": space.revision, "members": members, "role": space.role,
      })
    })
    .collect();
  document.state.insert("spaces".into(), spaces.into());
  let organizations: Vec<Value> = organizations
    .iter()
    .map(|managed| {
      let organization = &managed.organization;
      json!({
        "id": organization.id, "name": organization.name, "isPersonal": organization.is_personal,
        "revision": organization.revision, "memberCount": organization.member_count,
        "canManage": managed.can_manage, "role": organization.role,
      })
    })
    .collect();
  document.state.insert("organizations".into(), organizations.into());
  document.state.insert("chats".into(), serde_json::to_value(chats)?);
  document.state.insert("sections".into(), serde_json::to_value(sections)?);
  Ok(())
}

#[utoipa::path(get, path = "/data/bootstrap", operation_id = "bootstrapWorkspace", tag = "Workspace",
  security(("bearer" = [])), responses((status = 200, body = Bootstrap), (status = 401, body = String), (status = 500, body = String)))]
async fn bootstrap(
  State(api): State<Api>,
  Claims { claims, .. }: Claims<AccessClaims>,
  TypedHeader(bearer): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<Bootstrap>> {
  let workspace = api.engine.workspace(&Identity::from(claims.clone()), bearer.token()).await?;
  let mut documents = api.documents.snapshot(claims.iss, claims.sub).await;
  overlay(
    documents.get_mut("workspace").ok_or(Error::MissingFixture("workspace"))?,
    &workspace,
  )?;
  Ok(Json(Bootstrap {
    user: workspace.user,
    preferences: workspace.preferences,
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
  let workspace = if namespace == "workspace" {
    Some(api.engine.workspace(&Identity::from(claims.clone()), bearer.token()).await?)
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
  if let Some(workspace) = workspace {
    overlay(&mut document, &workspace)?;
  }
  Ok((status, Json(document)).into_response())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::mock_api::MockDocuments;
  use pairidaezad_engine::ManagedOrganization;
  use protocol::{
    AppLocale, Appearance, AvatarSet, BotDefinition, Chat, ComputerMode, Member, Organization, OrganizationRole, ReplyMode, Section,
    SidebarDensity, Space, SpaceRole, StoredBot,
  };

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

  fn workspace(bots: Vec<StoredBot>, chats: Vec<Chat>, sections: Vec<Section>) -> Workspace {
    Workspace {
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
      preferences: Preferences {
        appearance: Appearance::System,
        bot_avatar_set: AvatarSet::Organic,
        sidebar_density: SidebarDensity::Comfortable,
        language: AppLocale::En,
        timezone: None,
        send_with_enter: true,
        composer_model_picker: false,
        stream_replies: true,
        show_tool_activity: false,
        load_web_images: false,
        notification_sounds: false,
        call_auto_language: false,
        labs: Vec::new(),
      },
      organizations: vec![ManagedOrganization {
        can_manage: true,
        organization: Organization {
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
        },
      }],
      bots,
      chats,
      sections,
    }
  }

  fn chat(id: &str, title: &str) -> Chat {
    Chat {
      id: id.into(),
      bot_ids: vec![id.into()],
      title: title.into(),
      preview: String::new(),
      time: String::new(),
      space_id: "space-1".into(),
      pinned: true,
      unread: true,
      archived: false,
      section_id: Some("section-1".into()),
      snoozed_until: Some(1_800_000_000_000),
      unread_marker: Some("message-1".into()),
    }
  }

  #[test]
  fn overlay_shows_durable_spaces_bots_chats_and_sections_over_the_fixture() {
    let mut document = MockDocuments::fixtures().unwrap().remove("workspace").unwrap();
    for field in ["chats", "sections", "unreadMarkers", "messages"] {
      assert!(!document.state.contains_key(field), "the fixture no longer holds {field}");
    }
    let chats = vec![chat("chief", "Renamed"), chat("new-bot", "New bot")];
    let sections = vec![Section {
      id: "section-1".into(),
      space_id: "space-1".into(),
      name: "Operations".into(),
    }];
    let bots = vec![bot("chief", "Renamed"), bot("new-bot", "New bot")];
    overlay(&mut document, &workspace(bots, chats, sections)).unwrap();
    assert_eq!(document.state["bots"].as_array().unwrap().len(), 2);
    assert_eq!(document.state["account"]["name"], "Real user");
    assert_eq!(
      document.state["spaces"],
      json!([{ "id": "space-1", "organizationId": "org-1", "name": "Personal", "isDefault": true, "revision": 3, "role": "owner",
        "members": [{ "id": "user-1", "name": "Real user", "email": "user@example.com", "role": "owner" }] }])
    );
    assert_eq!(
      document.state["organizations"],
      json!([{ "id": "org-1", "name": "Real user", "isPersonal": true, "revision": 2, "memberCount": 1, "canManage": true, "role": "owner" }])
    );
    assert_eq!(
      document.state["sections"],
      json!([{ "id": "section-1", "spaceId": "space-1", "name": "Operations" }])
    );
    assert_eq!(
      document.state["chats"][0],
      json!({ "id": "chief", "botIds": ["chief"], "title": "Renamed", "preview": "", "time": "", "spaceId": "space-1",
        "pinned": true, "unread": true, "archived": false, "sectionId": "section-1", "snoozedUntil": 1_800_000_000_000_u64,
        "unreadMarker": "message-1" })
    );
    assert_eq!(document.state["chats"].as_array().unwrap().len(), 2);
    assert!(!document.state.contains_key("unreadMarkers"));
    overlay(&mut document, &workspace(Vec::new(), Vec::new(), Vec::new())).unwrap();
    assert!(document.state["bots"].as_array().unwrap().is_empty());
    assert!(document.state["chats"].as_array().unwrap().is_empty());
  }
}
