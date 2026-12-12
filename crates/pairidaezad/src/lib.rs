//! API configuration and JWT authentication used by the server executable.

mod api;
mod auth;
mod axumext;
mod bots;
mod config;
mod credentials;
mod error;
mod messages;
mod mock_api;
mod routines;
mod runs;
mod search;
mod server;
mod tenancy;
mod threads;
mod workspace;

pub use axumext::{
  AuthError, BearerTokenExtractor, Claims, CookieTokenExtractor, Decoder, ExtractorConfig, HeaderTokenExtractor, JwtDecoder, JwtError,
  LocalDecoder, RemoteJwksDecoder, RemoteJwksDecoderBuilder, RemoteJwksDecoderConfig, RemoteJwksDecoderConfigBuilder, TokenExtractor,
};
pub use config::{Auth, Config, KeySettings, SecretsKind, SecretsSettings, UnknownSecretsKind};
pub use error::{Error, Result};
pub use server::{Background, application, import_transcript, reseal_stored_values, rewrap_data_keys, rotate_data_keys};
