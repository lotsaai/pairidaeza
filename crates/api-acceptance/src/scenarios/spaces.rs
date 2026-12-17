use protocol::{ExportToken, SpaceApprovals, SpaceInviteLink, SpaceMembers, SpaceModelRoles, SpacePolicyView, SpaceVault, SpaceVoice};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Scenario, settings_session};
use crate::{
  Result,
  journeys::{decode, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[Scenario {
  name: "spaces-page",
  seeded: true,
  run: |api| Box::pin(space_page(api)),
}];

async fn open_page(api: &mut Api, base: &str) -> Result<()> {
  api.get::<SpaceMembers>(&format!("{base}/members")).await?;
  api.get::<SpacePolicyView>(&format!("{base}/policy")).await?;
  api.get::<SpaceModelRoles>(&format!("{base}/models")).await?;
  api.get::<SpaceVoice>(&format!("{base}/voice")).await?;
  api.get::<SpaceApprovals>(&format!("{base}/approvals")).await?;
  api.get::<SpaceVault>(&format!("{base}/vault")).await?;
  api.get::<Value>(&format!("{base}/memory/provider")).await.map(drop)
}

async fn space_page(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
  let base = format!("/api/v1/spaces/{}", session.space);
  open_page(api, &base).await?;
  let invites = format!("{base}/invites");
  let link: SpaceInviteLink = decode(&invites, &api.write(Method::POST, &invites, Some(&json!({}))).await?)?;
  if !link.url.contains("/invite/") {
    return Err(no_such("invite link", &link.url));
  }
  let listed: SpaceMembers = api.get(&format!("{base}/members")).await?;
  if listed.open_invites == 0 {
    return Err(no_such("open invite", &link.url));
  }
  api.write::<Value>(Method::DELETE, &invites, None).await?;
  api.get::<SpaceMembers>(&format!("{base}/members")).await?;
  let bot_ids: Vec<&str> = session
    .bots
    .iter()
    .filter(|bot| bot.space_id == session.space)
    .map(|bot| bot.id.as_str())
    .collect();
  let export = format!("{base}/bots/export-token");
  let token: ExportToken = decode(
    &export,
    &api.write(Method::POST, &export, Some(&json!({ "botIds": bot_ids }))).await?,
  )?;
  if token.token.is_empty() {
    return Err(no_such("export token", ""));
  }
  Ok(())
}
