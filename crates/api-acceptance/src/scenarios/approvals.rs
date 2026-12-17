use protocol::{ApprovalRule, SpendingStatus};
use reqwest::Method;
use serde_json::{Value, json};

use super::{
  Scenario,
  models::{listed_models, picked},
  settings_session,
};
use crate::{Result, journeys::decode, recorder::Api};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "approvals-mode",
    seeded: true,
    run: |api| Box::pin(mode(api)),
  },
  Scenario {
    name: "approvals-rules",
    seeded: true,
    run: |api| Box::pin(rules(api)),
  },
  Scenario {
    name: "approvals-spending",
    seeded: true,
    run: |api| Box::pin(spending(api)),
  },
];

const RULES: &str = "/api/v1/me/approvals/rules";

const MODE: &str = "/api/v1/me/approvals/mode";

const LIMIT: &str = "/api/v1/me/spending-limit";

const APPROVAL_MODEL: &str = "/api/v1/me/models/approval?spaceId=";

async fn open_approvals(api: &mut Api) -> Result<()> {
  api.get::<Value>(MODE).await?;
  api.get::<Vec<ApprovalRule>>(RULES).await?;
  api.get::<Vec<String>>("/api/v1/approvals/tools").await?;
  let status: SpendingStatus = api.get(LIMIT).await?;
  if status.shown {
    api.get::<Value>("/api/v1/me/spending-limit/payments").await?;
  }
  Ok(())
}

async fn mode(api: &mut Api) -> Result<()> {
  let session = settings_session(api).await?;
  let (_, _, main) = listed_models(api, &session).await?;
  let approval_model = format!("{APPROVAL_MODEL}{}", session.space);
  api
    .write(
      Method::PUT,
      &approval_model,
      Some(&json!({ "primary": picked(&main)?, "backups": [] })),
    )
    .await?;
  open_approvals(api).await?;
  for mode in ["never", "auto"] {
    api.write(Method::PUT, MODE, Some(&json!({ "mode": mode }))).await?;
  }
  api
    .write(Method::PUT, &approval_model, Some(&json!({ "primary": null, "backups": [] })))
    .await
    .map(drop)
}

async fn rules(api: &mut Api) -> Result<()> {
  settings_session(api).await?;
  open_approvals(api).await?;
  let rule = |effect: &str, tool: &str| json!({ "effect": effect, "matchKind": "tool", "matchValue": tool });
  api.write(Method::PUT, RULES, Some(&rule("require_approval", "send_email"))).await?;
  let blocked: ApprovalRule = decode(RULES, &api.write(Method::PUT, RULES, Some(&rule("deny", "send_email"))).await?)?;
  let explicit: ApprovalRule = decode(
    RULES,
    &api
      .write(Method::PUT, RULES, Some(&rule("require_approval", "set_child_instructions")))
      .await?,
  )?;
  for id in [blocked.id, explicit.id] {
    api.write::<Value>(Method::DELETE, &format!("{RULES}/{id}"), None).await?;
  }
  Ok(())
}

async fn spending(api: &mut Api) -> Result<()> {
  settings_session(api).await?;
  open_approvals(api).await?;
  let monthly = json!({ "limit": { "amount": 5000, "currency": "usd", "period": "month" } });
  for limit in [monthly, json!({ "limit": null })] {
    api.write(Method::PUT, LIMIT, Some(&limit)).await?;
  }
  Ok(())
}
