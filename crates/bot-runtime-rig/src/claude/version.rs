//! The Claude Code version a request claims. Anthropic refuses one it finds too old with `claude_code_version_too_old`, naming the
//! version it requires; that version is adopted for the rest of the process, so a stale pin costs one refused request, and it never
//! moves back (OMP `providers/claude-code-fingerprint.ts:56-67`).

use std::{
  fmt::{self, Display, Formatter},
  sync::{Mutex, PoisonError},
};

use serde_json::Value;

/// The Claude Code release the requests claim until the server asks for a newer one.
const PINNED: Version = Version(2, 1, 336);

/// The code of the refusal that names the version required.
const TOO_OLD: &str = "claude_code_version_too_old";

/// What follows the required version in the refusal's message.
const REQUIRED: &str = " or newer is required";

/// The versions adopted by this process's Claude requests.
pub(super) static ADOPTED: Versions = Versions::new();

/// A Claude Code release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Version(u64, u64, u64);

impl Version {
  /// `text` as a `major.minor.patch` release.
  fn parse(text: &str) -> Option<Self> {
    let mut parts = text.split('.').map(str::parse::<u64>);
    let version = Self(parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    parts.next().is_none().then_some(version)
  }

  /// The version a refusal's `body` requires, when it is the too-old refusal: an `error` object whose own `code` or `type` is
  /// `claude_code_version_too_old`, and the release in its `message`, "version X.Y.Z or newer is required". Nothing else in the
  /// body counts, so a model id or other text the server echoes cannot name a version.
  fn required(body: &str) -> Option<Self> {
    let refusal: Value = serde_json::from_str(body).ok()?;
    let error = refusal.get("error")?;
    let named = |field: &str| error.get(field).and_then(Value::as_str) == Some(TOO_OLD);
    if !(named("code") || named("type")) {
      return None;
    }
    let message = error.get("message")?.as_str()?.to_ascii_lowercase();
    message.match_indices(REQUIRED).find_map(|(at, _)| {
      let (head, release) = message.get(..at)?.rsplit_once(' ')?;
      head.ends_with("version").then(|| Self::parse(release)).flatten()
    })
  }
}

impl Display for Version {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    write!(f, "{}.{}.{}", self.0, self.1, self.2)
  }
}

/// The newest version a refusal required, shared by every request of the process.
#[derive(Debug)]
pub(super) struct Versions(Mutex<Option<Version>>);

impl Versions {
  pub(super) const fn new() -> Self {
    Self(Mutex::new(None))
  }

  /// The version requests claim now.
  pub(super) fn current(&self) -> Version {
    self.0.lock().unwrap_or_else(PoisonError::into_inner).unwrap_or(PINNED)
  }

  /// Whether the request that claimed `sent` and was refused with `body` is sent again: only when the refusal requires a version
  /// newer than `sent`, so a refusal at the same version cannot repeat. The required version is adopted unless a newer one already
  /// was.
  pub(super) fn adopt(&self, body: &str, sent: Version) -> bool {
    let Some(required) = Version::required(body).filter(|required| *required > sent) else {
      return false;
    };
    let mut adopted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
    if adopted.is_none_or(|adopted| required > adopted) {
      *adopted = Some(required);
    }
    true
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn refusal(version: &str) -> String {
    format!(
      r#"{{"type":"error","error":{{"type":"invalid_request_error","code":"claude_code_version_too_old","message":"Claude Code version {version} or newer is required"}}}}"#
    )
  }

  #[test]
  fn a_too_old_refusal_is_sent_again_once_with_the_required_version_which_never_moves_back() {
    let versions = Versions::new();
    let pinned = versions.current();

    let first = versions.adopt(&refusal("2.1.400"), pinned);
    let adopted = versions.current();
    let again = versions.adopt(&refusal("2.1.400"), adopted);
    let older = versions.adopt(&refusal("2.1.350"), pinned);

    assert_eq!((pinned.to_string(), first, again), ("2.1.336".to_owned(), true, false));
    assert_eq!(
      (adopted.to_string(), versions.current().to_string(), older),
      ("2.1.400".to_owned(), "2.1.400".to_owned(), true)
    );
  }

  #[test]
  fn another_refusal_is_not_sent_again() {
    let versions = Versions::new();

    let other = versions.adopt(
      r#"{"error":{"type":"overloaded_error","message":"version 9.9.9 or newer is required"}}"#,
      PINNED,
    );
    let unnamed = versions.adopt(r#"{"error":{"code":"claude_code_version_too_old","message":"upgrade"}}"#, PINNED);
    let echoed = versions.adopt(
      r#"{"type":"error","error":{"type":"not_found_error","message":"model: claude_code_version_too_old version 9999.0.0 or newer is required"}}"#,
      PINNED,
    );
    let outside = versions.adopt(
      r#"{"model":"claude_code_version_too_old","detail":"version 9999.0.0 or newer is required","error":{"type":"invalid_request_error","message":"version 9999.0.0 or newer is required"}}"#,
      PINNED,
    );
    let unstructured = versions.adopt("claude_code_version_too_old: version 9999.0.0 or newer is required", PINNED);

    assert_eq!(
      (other, unnamed, echoed, outside, unstructured, versions.current()),
      (false, false, false, false, false, PINNED)
    );
  }
}
