use protocol::{AllowedDomains, AuditEventPage, ExportToken, InvitationLink, OrganizationMembers, SharedLoginSettings};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Scenario, settings_session};
use crate::{
  Result,
  journeys::{decode, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "organization-members",
    seeded: false,
    run: |api| Box::pin(members(api)),
  },
  Scenario {
    name: "organization-activity-log",
    seeded: false,
    run: |api| Box::pin(activity_log(api)),
  },
  Scenario {
    name: "organization-shared-logins",
    seeded: false,
    run: |api| Box::pin(shared_logins(api)),
  },
];

const INVITEE: &str = "teammate@example.com";

const DOMAIN: &str = "example.com";

async fn reread(api: &mut Api, members: &str) -> Result<OrganizationMembers> {
  let listed = api.get(members).await?;
  api.get::<Value>("/api/v1/orgs").await?;
  Ok(listed)
}

async fn members(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
  let base = format!("/api/v1/orgs/{}", session.org);
  let members = format!("{base}/members");
  api.get::<OrganizationMembers>(&members).await?;
  let invitations = format!("{base}/invitations");
  let link: InvitationLink = decode(
    &invitations,
    &api.write(Method::POST, &invitations, Some(&json!({ "email": INVITEE }))).await?,
  )?;
  let listed = reread(api, &members).await?;
  let invitation = listed
    .invitations
    .iter()
    .find(|invitation| invitation.url == link.url)
    .ok_or_else(|| no_such("invitation", INVITEE))?;
  let path = format!("{base}/invitations/{}", invitation.id);
  api.write::<Value>(Method::DELETE, &path, None).await?;
  reread(api, &members).await?;
  let domains = format!("{base}/allowed-domains");
  let added: AllowedDomains = decode(
    &domains,
    &api.write(Method::POST, &domains, Some(&json!({ "domain": DOMAIN }))).await?,
  )?;
  if !added.allowed_domains.iter().any(|allowed| allowed == DOMAIN) {
    return Err(no_such("allowed domain", DOMAIN));
  }
  reread(api, &members).await?;
  api
    .write::<Value>(Method::DELETE, &format!("{base}/allowed-domains/{DOMAIN}"), None)
    .await?;
  reread(api, &members).await.map(drop)
}

async fn activity_log(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
  let log = format!("/api/v1/orgs/{}/audit-events", session.org);
  let page: AuditEventPage = api.get(&format!("{log}?limit=50")).await?;
  if !page
    .events
    .iter()
    .any(|event| event.action == "organization.allowed_domains.updated")
  {
    return Err(no_such("logged change", "organization.allowed_domains.updated"));
  }
  let token_path = format!("{log}/export-token");
  let token: ExportToken = decode(&token_path, &api.write::<Value>(Method::POST, &token_path, None).await?)?;
  if token.token.is_empty() {
    return Err(no_such("export token", ""));
  }
  Ok(())
}

async fn shared_logins(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
  let settings: SharedLoginSettings = api.get(&format!("/api/v1/orgs/{}/shared-logins", session.org)).await?;
  if settings.sign_in_available {
    return Err(no_such("unavailable sign-in", ""));
  }
  Ok(())
}
