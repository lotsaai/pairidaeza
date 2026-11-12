use std::error::Error as StdError;
use std::fmt;
use std::io;

use axum_login::{AuthUser, AuthnBackend};
use secrecy::ExposeSecret;

use crate::session_data::{Identity, SessionData};

#[derive(Clone)]
pub(crate) struct User(pub(crate) Identity);

impl fmt::Debug for User {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("User").field("id", &self.0.id).finish_non_exhaustive()
  }
}

impl AuthUser for User {
  type Id = String;

  fn id(&self) -> Self::Id {
    self.0.id.clone()
  }

  fn session_auth_hash(&self) -> &[u8] {
    self.0.auth_hash.expose_secret().as_bytes()
  }
}

#[derive(Clone)]
pub(crate) struct Backend(pub(crate) SessionData);

impl AuthnBackend for Backend {
  type User = User;
  type Credentials = Identity;
  type Error = io::Error;

  async fn authenticate(&self, creds: Identity) -> Result<Option<User>, Self::Error> {
    self
      .0
      .save_identity(&creds)
      .await
      .map_err(|error| io::Error::other(Box::<dyn StdError + Send + Sync>::from(error)))?;
    Ok(Some(User(creds)))
  }

  async fn get_user(&self, user_id: &String) -> Result<Option<User>, Self::Error> {
    self
      .0
      .identity(user_id)
      .await
      .map(|identity| identity.map(User))
      .map_err(|error| io::Error::other(Box::<dyn StdError + Send + Sync>::from(error)))
  }
}
