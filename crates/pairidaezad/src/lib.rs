//! API configuration and JWT authentication used by the server executable.

mod api;
mod auth;
mod axumext;
mod bots;
mod config;
mod error;
mod mock_api;
mod server;
mod tenancy;
mod threads;
mod workspace;

pub use axumext::{
  AuthError, BearerTokenExtractor, Claims, CookieTokenExtractor, Decoder, ExtractorConfig, HeaderTokenExtractor, JwtDecoder, JwtError,
  LocalDecoder, RemoteJwksDecoder, RemoteJwksDecoderBuilder, RemoteJwksDecoderConfig, RemoteJwksDecoderConfigBuilder, TokenExtractor,
};
pub use config::{Auth, Config};
pub use error::{Error, Result};
pub use server::application;
