//! What kind of run failure a failed model call is, read from Rig's report of it: whether it was a refusal, its kind, whether it
//! may be retried, its HTTP status and the provider's machine code. Nothing here reads an error's words; whether the context
//! overflowed is Rig's own verdict. Rig releases after 0.47.2 classify a failure themselves (`FailureClass`); this module goes when
//! the workspace moves to one.

use bot_runtime::RunFailure;
use rig_core::error::{ErrorKind, ErrorReport};

/// The provider codes that name spent quota or credit, from the codes Rig's table calls final (rig-core
/// `provider_response.rs`, `FINAL`).
const SPENT: [&str; 3] = ["insufficient_quota", "quota_exceeded", "billing_hard_limit_reached"];

/// The provider codes that ask the caller to slow down, from the codes Rig's table calls transient (rig-core
/// `provider_response.rs`, `TRANSIENT`).
const RATE_LIMITED: [&str; 6] = [
  "rate_limit_error",
  "rate_limit_exceeded",
  "too_many_requests",
  "slow_down",
  "resource_exhausted",
  "ThrottlingException",
];

/// The provider codes that say the request ran out of time, from Rig's transient codes.
const TIMED_OUT: [&str; 2] = ["deadline_exceeded", "ModelTimeoutException"];

/// The provider codes that say the provider is overloaded or failed on its side, from Rig's transient codes.
const OVERLOADED: [&str; 9] = [
  "overloaded",
  "overloaded_error",
  "api_error",
  "server_error",
  "server_is_overloaded",
  "unavailable",
  "ServiceUnavailableException",
  "InternalServerException",
  "ModelNotReadyException",
];

/// Rig's report of a failed model call.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Diagnosis<'a>(pub(crate) &'a ErrorReport);

impl Diagnosis<'_> {
  /// Whether the report's machine code is one of `codes`, as Rig compares codes: case aside.
  fn coded(&self, codes: &[&str]) -> bool {
    self
      .0
      .code
      .as_deref()
      .is_some_and(|code| codes.iter().any(|known| known.eq_ignore_ascii_case(code)))
  }
}

impl From<Diagnosis<'_>> for RunFailure {
  fn from(diagnosis: Diagnosis<'_>) -> Self {
    let report = diagnosis.0;
    if report.refusal {
      return Self::Provider;
    }
    if report.kind == ErrorKind::Cancelled {
      return Self::Internal;
    }
    if report.is_context_overflow() {
      return Self::Context;
    }
    if report.http_status == Some(402) || diagnosis.coded(&SPENT) {
      return Self::Credit;
    }
    match report.http_status {
      Some(401 | 403) => return Self::Auth,
      Some(408 | 504) => return Self::Timeout,
      Some(429) => return Self::Rate,
      Some(500..=599) => return Self::Overloaded,
      Some(404) => return Self::Model,
      _ => {}
    }
    if report.kind == ErrorKind::Timeout || (report.retryable && diagnosis.coded(&TIMED_OUT)) {
      return Self::Timeout;
    }
    if !report.retryable {
      return Self::Provider;
    }
    if diagnosis.coded(&RATE_LIMITED) {
      Self::Rate
    } else if diagnosis.coded(&OVERLOADED) {
      Self::Overloaded
    } else {
      Self::Unreachable
    }
  }
}
