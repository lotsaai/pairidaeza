use bot_runtime::RunFailure;
use rig_core::error::{ErrorKind, ErrorReport};

const SPENT: [&str; 3] = ["insufficient_quota", "quota_exceeded", "billing_hard_limit_reached"];

const RATE_LIMITED: [&str; 6] = [
  "rate_limit_error",
  "rate_limit_exceeded",
  "too_many_requests",
  "slow_down",
  "resource_exhausted",
  "ThrottlingException",
];

const TIMED_OUT: [&str; 2] = ["deadline_exceeded", "ModelTimeoutException"];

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

#[derive(Clone, Copy, Debug)]
pub(crate) struct Diagnosis<'a>(pub(crate) &'a ErrorReport);

impl Diagnosis<'_> {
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
