//! The journeys of `app/src/features/approvals/approvals.test.tsx`: Settings > Approvals against the approvals routes.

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

/// The account's approval rules.
const RULES: &str = "/api/v1/me/approvals/rules";

/// The account's approval mode.
const MODE: &str = "/api/v1/me/approvals/mode";

/// The account's spending limit.
const LIMIT: &str = "/api/v1/me/spending-limit";

/// The approval model's saves (`saveRole`), naming the space the app is in.
const APPROVAL_MODEL: &str = "/api/v1/me/models/approval?spaceId=";

/// Opening Settings at Approvals reads the mode again, the rules, the tools a rule can name and the spending limit, then the payments
/// once the limit shows.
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

/// Makes the test model the approval model (Models), so Approvals offers Auto; picks Never ask, then Auto; then removes the approval
/// model, so other tests find the account as it was.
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

/// Adds a rule for Send email (Always ask), blocks it, adds one for Set child instructions, which offers no Allow, then removes both.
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

/// Sets a monthly limit of $50, then removes it from its form, as the seeded payment shows the setting.
async fn spending(api: &mut Api) -> Result<()> {
  settings_session(api).await?;
  open_approvals(api).await?;
  let monthly = json!({ "limit": { "amount": 5000, "currency": "usd", "period": "month" } });
  for limit in [monthly, json!({ "limit": null })] {
    api.write(Method::PUT, LIMIT, Some(&limit)).await?;
  }
  Ok(())
}
