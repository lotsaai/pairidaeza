use bot_runtime::{Access, PersonId, Reach, SpaceId, ThreadId};
use deadpool_postgres::GenericClient;
use pairidaezad_storage::{GetSpaceMember, GetThread, GetUserIdentity};

use super::PostgresStore;
use crate::{Identity, Result};

impl<C: GenericClient + Send + Sync> Access for PostgresStore<C> {
  async fn reach(&self, caller: &Identity, thread: &ThreadId) -> Result<Option<Reach>> {
    let row = GetThread::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| Reach {
      space: SpaceId::from(row.space_id),
      person: PersonId::from(row.user_id),
    }))
  }

  async fn reach_space(&self, caller: &Identity, space: &SpaceId) -> Result<Option<PersonId>> {
    let row = GetSpaceMember::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(*space.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| PersonId::from(row.user_id)))
  }

  async fn caller(&self, person: &PersonId) -> Result<Option<Identity>> {
    let row = GetUserIdentity::builder()
      .id(*person.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| Identity {
      issuer: row.issuer,
      subject: row.subject,
    }))
  }
}
