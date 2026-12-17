//! API configuration and JWT authentication used by the server executable.

mod account;
mod api;
mod approvals;
mod auth;
mod axumext;
mod bots;
mod computers;
mod config;
mod credentials;
mod error;
mod memory;
mod messages;
mod mock_api;
mod organizations;
mod routines;
mod runs;
mod search;
mod server;
mod spaces;
mod tenancy;
mod threads;
mod usage;
mod vault;
mod voice;
mod workspace;

pub use axumext::{
  AuthError, BearerTokenExtractor, Claims, CookieTokenExtractor, Decoder, ExtractorConfig, HeaderTokenExtractor, JwtDecoder, JwtError,
  LocalDecoder, RemoteJwksDecoder, RemoteJwksDecoderBuilder, RemoteJwksDecoderConfig, RemoteJwksDecoderConfigBuilder, TokenExtractor,
};
pub use config::{
  Auth, Config, EmailSettings, EmailTransportKind, KeySettings, SecretsKind, SecretsSettings, UnknownEmailTransport, UnknownSecretsKind,
};
pub use error::{Error, Result};
pub use server::{Background, application, import_memory, import_transcript, reseal_stored_values, rewrap_data_keys, rotate_data_keys};
