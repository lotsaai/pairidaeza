//! The journeys of `app/src/features/account/account.test.tsx`.

use serde_json::{Value, json};

use super::{Scenario, open_only};
use crate::{
  Result,
  journeys::{Session, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "account-skill-edit",
    seeded: true,
    run: |api| Box::pin(skill_edit(api)),
  },
  Scenario {
    name: "account-plugin-skill",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
  Scenario {
    name: "account-artifacts",
    seeded: true,
    run: |api| Box::pin(artifacts(api)),
  },
  Scenario {
    name: "account-invite",
    seeded: true,
    run: |api| Box::pin(open_only(api)),
  },
];

/// The closing line of a SKILL.md's frontmatter.
const FENCE: &str = "\n---\n";

/// The "changelog" skill gets a line added to its SKILL.md, then is deleted.
async fn skill_edit(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let mut skills = session.list("workspace", "skills")?;
  let skill = skills
    .iter_mut()
    .find(|s| s.get("name").and_then(Value::as_str) == Some("changelog"))
    .ok_or_else(|| no_such("skill", "changelog"))?;
  // The web field's caret is at the line after the frontmatter, where the typed text goes.
  let content = skill.get("content").and_then(Value::as_str).unwrap_or_default();
  let (head, tail) = content
    .find(FENCE)
    .and_then(|fence| fence.checked_add(FENCE.len()))
    .and_then(|at| content.split_at_checked(at))
    .ok_or_else(|| no_such("frontmatter in skill", "changelog"))?;
  let edited = format!("{head}\nExtra line.{tail}");
  skill["content"] = json!(edited);
  session.save_document(api, "workspace", json!({ "skills": skills.clone() })).await?;
  skills.retain(|s| s.get("name").and_then(Value::as_str) != Some("changelog"));
  session.save_document(api, "workspace", json!({ "skills": skills })).await
}

/// The "Weekly growth review" artifact is deleted.
async fn artifacts(api: &mut Api) -> Result<()> {
  let mut session = Session::open(api).await?;
  let mut artifacts = session.list("workspace", "artifacts")?;
  artifacts.retain(|a| a.get("name").and_then(Value::as_str) != Some("Weekly growth review"));
  session.save_document(api, "workspace", json!({ "artifacts": artifacts })).await
}
