//! Server secrets and the key provider that wraps data keys.
//!
//! Secrets come from a `secret-vault` source ([`Secrets`]): [`vault_secrets`] reads OpenBao's or HashiCorp Vault's KV v2 engine, and
//! [`memory_secrets`] serves secrets the entrypoint already holds, for development and tests. Data keys are wrapped by a kms-aead
//! provider ([`Keys`]): the local KMS under master keys from a secrets source, or a Transit key that never leaves OpenBao. This crate
//! reads neither process environment nor files.

mod error;
mod keys;
mod sources;

pub use error::{Error, Result};
pub use keys::{KeyProviderKind, Keys, MasterKeyVersion};
pub use kms_aead::formats::SymmetricKeyFormat;
pub use sources::{Secrets, memory_secrets, vault_secrets};
