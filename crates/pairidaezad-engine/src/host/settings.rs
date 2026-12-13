use bot_runtime::{Bot, BotId, ConnectionId, Member, ModelConnection, PersonId, Settings, SpaceId, ThreadId};
use deadpool_postgres::GenericClient;
use pairidaezad_storage::{GetBot, ListThreadMembers};
use protocol::ModelSelection;
use secrecy::SecretString;

use super::PostgresStore;
use crate::{Identity, Result};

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

  async fn models(&self, person: &PersonId, space: &SpaceId, bot_model: Option<&ModelSelection>) -> Result<Vec<ModelConnection>> {
    let (person, space) = (*person.as_ref(), *space.as_ref());
    let resolved = self.credentials.resolve(&self.client, person, space, bot_model).await?;
    Ok(
      resolved
        .into_iter()
        .map(|model| ModelConnection {
          max_tokens: model.connection.settings.for_model(&model.model_id).max_tokens.map(u64::from),
          credential: model.connection.credential,
          thinking: model.thinking,
          provider: model.connection.provider,
          base_url: model.connection.base_url,
          model: model.model_id,
        })
        .collect(),
    )
  }

  async fn has_model(&self, person: &PersonId, space: &SpaceId, bot_model: Option<&ModelSelection>) -> Result<bool> {
    let resolved = self
      .credentials
      .resolve(&self.client, *person.as_ref(), *space.as_ref(), bot_model)
      .await?;
    Ok(!resolved.is_empty())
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
