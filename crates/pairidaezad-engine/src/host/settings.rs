use bot_runtime::{Bot, BotId, ConnectionId, HeldModel, Member, ModelConnection, ModelStart, PersonId, Settings, SpaceId, ThreadId};
use deadpool_postgres::GenericClient;
use pairidaezad_storage::{GetBot, ListThreadMembers};
use secrecy::SecretString;

use super::PostgresStore;
use crate::{
  Identity, Result,
  credentials::{Resolved, Start},
};

/// A selected model as the runtime calls it.
fn model_connection(resolved: Resolved) -> ModelConnection {
  let settings = resolved.connection.settings.for_model(&resolved.model_id);
  ModelConnection {
    own_model: resolved.connection.settings.model_id.as_deref() == Some(resolved.model_id.as_str()),
    max_tokens: settings.max_tokens.map(u64::from),
    connection: resolved.connection.id.map(ConnectionId::from),
    credential: resolved.connection.credential,
    thinking: resolved.thinking,
    provider: resolved.connection.provider,
    base_url: resolved.connection.base_url,
    model: resolved.model_id,
  }
}

impl<C: GenericClient + Send + Sync> Settings for PostgresStore<C> {
  async fn bot(&self, caller: &Identity, bot: &BotId) -> Result<Option<Bot>> {
    let row = GetBot::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(*bot.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    row
      .map(|row| {
        Ok(Bot {
          id: BotId::from(row.id),
          parent_bot_id: row.parent_bot_id.map(BotId::from),
          definition: serde_json::from_value(row.definition)?,
        })
      })
      .transpose()
  }

  async fn members(&self, thread: &ThreadId) -> Result<Vec<Member>> {
    let rows = ListThreadMembers::builder()
      .thread_id(*thread.as_ref())
      .build()
      .query_many(&self.client)
      .await?;
    Ok(
      rows
        .into_iter()
        .map(|row| Member {
          bot: BotId::from(row.id),
          name: row.name,
        })
        .collect(),
    )
  }

  async fn models(&self, person: &PersonId, space: &SpaceId, bot: &Bot, held: Option<&HeldModel>) -> Result<ModelStart> {
    let start = self
      .credentials
      .start(&self.client, *person.as_ref(), *space.as_ref(), &bot.definition, held)
      .await?;
    Ok(match start {
      Start::Ready { model, backups, held } => ModelStart::Ready {
        model: model_connection(*model),
        backups: backups.into_iter().map(model_connection).collect(),
        held,
      },
      Start::Refused(failure) => ModelStart::Refused(failure),
    })
  }

  async fn needs_model(&self, person: &PersonId, space: &SpaceId) -> Result<bool> {
    self.credentials.needs_model(&self.client, *person.as_ref(), *space.as_ref()).await
  }

  async fn runs_own_model(&self, person: &PersonId, _space: &SpaceId, bot: &Bot) -> Result<bool> {
    self
      .credentials
      .runs_own_model(&self.client, *person.as_ref(), &bot.definition)
      .await
  }

  async fn sign_in(&self, person: &PersonId, connection: &ConnectionId) -> Result<Option<SecretString>> {
    self.credentials.sign_in(&self.client, *person.as_ref(), *connection.as_ref()).await
  }

  async fn keep_sign_in(&self, person: &PersonId, connection: &ConnectionId, credential: &SecretString) -> Result<()> {
    self
      .credentials
      .keep_sign_in(&self.client, *person.as_ref(), *connection.as_ref(), credential)
      .await
  }

  async fn lose_sign_in(&self, person: &PersonId, connection: &ConnectionId) -> Result<()> {
    self
      .credentials
      .lose_sign_in(&self.client, *person.as_ref(), *connection.as_ref())
      .await
  }
}
