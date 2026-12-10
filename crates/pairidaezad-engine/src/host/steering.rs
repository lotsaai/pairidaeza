use bot_runtime::{BotId, Held, MessageId, PersonId, Run, RunId, Running, SteeringStore, ThreadId};
use deadpool_postgres::GenericClient;
use pairidaezad_storage::{
  AssignSteering, ClaimSteering, DeleteAnsweredSteering, DeleteThreadSteering, GetPendingSteering, InsertSteering, ReleaseSteering,
};

use super::PostgresStore;
use crate::Result;

impl<C: GenericClient + Send + Sync> SteeringStore for PostgresStore<C> {
  async fn hold(&self, message: MessageId, thread: &ThreadId, bot: &BotId, person: &PersonId) -> Result<()> {
    InsertSteering::builder()
      .message_id(*message.as_ref())
      .thread_id(*thread.as_ref())
      .bot_id(*bot.as_ref())
      .user_id(*person.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(())
  }

  async fn take_held(&self, run: &Run<Running>) -> Result<Vec<MessageId>> {
    let owner = *run.lease().owner.as_ref();
    let rows = ClaimSteering::builder()
      .run_id(*run.id().as_ref())
      .owner(Some(owner))
      .fence(i64::from(run.fence()))
      .build()
      .query_many(&self.client)
      .await?;
    Ok(rows.into_iter().map(|row| MessageId::from(row.message_id)).collect())
  }

  async fn oldest_held(&self, thread: &ThreadId, bot: &BotId) -> Result<Option<Held>> {
    let row = GetPendingSteering::builder()
      .thread_id(*thread.as_ref())
      .bot_id(*bot.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| Held {
      message: MessageId::from(row.message_id),
      person: PersonId::from(row.user_id),
    }))
  }

  async fn assign_held(&self, run: RunId, thread: &ThreadId, bot: &BotId, person: &PersonId) -> Result<()> {
    AssignSteering::builder()
      .run_id(*run.as_ref())
      .thread_id(*thread.as_ref())
      .bot_id(*bot.as_ref())
      .user_id(*person.as_ref())
      .build()
      .query_many(&self.client)
      .await?;
    Ok(())
  }

  async fn release_held(&self, run: RunId, after: Option<MessageId>) -> Result<()> {
    ReleaseSteering::builder()
      .run_id(*run.as_ref())
      .source_message_id(after.map(|id| *id.as_ref()))
      .build()
      .query_many(&self.client)
      .await?;
    Ok(())
  }

  async fn forget_answered(&self, run: RunId) -> Result<()> {
    DeleteAnsweredSteering::builder()
      .run_id(*run.as_ref())
      .build()
      .query_many(&self.client)
      .await?;
    Ok(())
  }

  async fn forget_held(&self, thread: &ThreadId) -> Result<()> {
    DeleteThreadSteering::builder()
      .thread_id(*thread.as_ref())
      .build()
      .query_many(&self.client)
      .await?;
    Ok(())
  }
}
