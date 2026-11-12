//! OpenTelemetry setup, HTTP instrumentation and explicit shutdown for Pairidaeza binaries.

mod error;
mod http;
mod telemetry;

pub use error::{Error, Result};
pub use http::HttpTelemetry;
pub use telemetry::{Service, Telemetry};
