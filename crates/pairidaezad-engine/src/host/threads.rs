use std::collections::HashMap;

use bot_runtime::{BotId, LockedThread, SpaceId, Thread, ThreadId, ThreadKind, ThreadStore};
use deadpool_postgres::GenericClient;
use jiff::Timestamp;
use pairidaezad_storage::{
  DeleteGroup, DeleteGroupsLeftSmall, GetThreadSpace, InsertBotThread, InsertGroup, InsertGroupBot, InsertGroupBots, ListChats,
  ListGroupBots, ListLatestSpoken, LockBotThreads, LockGroup, LockThread, ShareThread,
};
use protocol::{BotDefinition, Chat};
use uuid::Uuid;

use super::PostgresStore;
use crate::{
  Error, Identity, Result,
  transcripts::{CHAT_PREVIEW_CHARS, snippet},
};

/// What a chat's latest message with words says, and when it was written.
#[derive(Debug)]
struct Preview {
  text: String,
  time: String,
}

/// A time as milliseconds since the Unix epoch.
struct Millis(u64);

impl TryFrom<Timestamp> for Millis {
  type Error = Error;

  fn try_from(time: Timestamp) -> Result<Self> {
    Ok(Self(u64::try_from(time.as_millisecond())?))
  }
}

impl<C: GenericClient + Send + Sync> PostgresStore<C> {
  /// The previews of the listed threads that have a message with words, keyed by thread.
  async fn previews(&self, thread_ids: &[Uuid]) -> Result<HashMap<Uuid, Preview>> {
    if thread_ids.is_empty() {
      return Ok(HashMap::new());
    }
    let mut previews = HashMap::new();
    for row in ListLatestSpoken::builder()
      .thread_ids(thread_ids)
      .build()
      .query_many(&self.client)
      .await?
    {
      let blocks = self.open_blocks(row.space_id, row.id, row.thread_id, row.blocks).await?;
      let preview = Preview {
        text: snippet(&blocks, CHAT_PREVIEW_CHARS),
        time: row.created_at.to_string(),
      };
      previews.insert(row.thread_id, preview);
    }
    Ok(previews)
  }
}

impl<C: GenericClient + Send + Sync> ThreadStore for PostgresStore<C> {
  async fn lock_thread(&self, thread: &ThreadId) -> Result<Option<LockedThread>> {
    let row = LockThread::builder()
      .thread_id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| LockedThread {
      id: ThreadId::from(row.id),
      space: SpaceId::from(row.space_id),
      bot: row.bot_id.map(BotId::from),
    }))
  }

  async fn share_thread(&self, thread: &ThreadId) -> Result<bool> {
    let row = ShareThread::builder()
      .thread_id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.is_some())
  }

  async fn lock_bot_threads(&self, bot: &BotId) -> Result<()> {
    LockBotThreads::builder()
      .bot_id(Some(*bot.as_ref()))
      .build()
      .query_many(&self.client)
      .await?;
    Ok(())
  }

  async fn thread_space(&self, thread: &ThreadId) -> Result<Option<SpaceId>> {
    let row = GetThreadSpace::builder()
      .thread_id(*thread.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.map(|row| SpaceId::from(row.space_id)))
  }

  async fn open_direct(&self, space: &SpaceId, bot: &BotId) -> Result<()> {
    InsertBotThread::builder()
      .id(*bot.as_ref())
      .bot_id(Some(*bot.as_ref()))
      .space_id(*space.as_ref())
      .build()
      .query_one(&self.client)
      .await?;
    Ok(())
  }

  async fn delete_groups_left_small(&self, bot: &BotId) -> Result<()> {
    DeleteGroupsLeftSmall::builder()
      .bot_id(*bot.as_ref())
      .build()
      .query_many(&self.client)
      .await?;
    Ok(())
  }

  async fn insert_group(&self, caller: &Identity, group: &ThreadId, space: &SpaceId, name: &str) -> Result<bool> {
    let row = InsertGroup::builder()
      .id(*group.as_ref())
      .name(Some(name))
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(*space.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.is_some())
  }

  async fn insert_group_bots(&self, group: &ThreadId, bots: &[BotId]) -> Result<Vec<BotId>> {
    let bot_ids: Vec<Uuid> = bots.iter().map(|bot| *bot.as_ref()).collect();
    let rows = InsertGroupBots::builder()
      .bot_ids(&bot_ids)
      .thread_id(*group.as_ref())
      .build()
      .query_many(&self.client)
      .await?;
    Ok(rows.into_iter().map(|row| BotId::from(row.bot_id)).collect())
  }

  async fn lock_group(&self, caller: &Identity, group: &ThreadId) -> Result<bool> {
    let row = LockGroup::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(*group.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.is_some())
  }

  async fn insert_group_bot(&self, group: &ThreadId, bot: &BotId) -> Result<bool> {
    let row = InsertGroupBot::builder()
      .bot_id(*bot.as_ref())
      .thread_id(*group.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.is_some())
  }

  async fn delete_group(&self, caller: &Identity, group: &ThreadId) -> Result<bool> {
    let row = DeleteGroup::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .id(*group.as_ref())
      .build()
      .query_opt(&self.client)
      .await?;
    Ok(row.is_some())
  }

  async fn chats(&self, caller: &Identity) -> Result<Vec<Chat>> {
    let mut groups: HashMap<Uuid, Vec<BotId>> = HashMap::new();
    for row in ListGroupBots::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&self.client)
      .await?
    {
      groups.entry(row.thread_id).or_default().push(BotId::from(row.bot_id));
    }
    let rows = ListChats::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_many(&self.client)
      .await?;
    let thread_ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let mut previews = self.previews(&thread_ids).await?;
    rows
      .into_iter()
      .map(|row| {
        let (preview, time) = previews
          .remove(&row.id)
          .map_or_else(Default::default, |latest| (latest.text, latest.time));
        let (kind, title) = match (row.bot_id, row.name) {
          (Some(bot_id), _) => {
            let bot = row
              .bot_definition
              .map(serde_json::from_value::<BotDefinition>)
              .transpose()?
              .ok_or(Error::UntitledThread { id: row.id })?;
            (ThreadKind::Direct(BotId::from(bot_id)), bot.name)
          }
          (None, Some(name)) => {
            let bots = groups.remove(&row.id).unwrap_or_default();
            (ThreadKind::Group { name: name.clone(), bots }, name)
          }
          (None, None) => return Err(Error::UntitledThread { id: row.id }),
        };
        let thread = Thread {
          id: ThreadId::from(row.id),
          kind,
        };
        Ok(Chat {
          bot_ids: thread.participants().iter().map(ToString::to_string).collect(),
          id: thread.id.to_string(),
          title,
          preview,
          time,
          space_id: row.space_id.to_string(),
          pinned: row.pinned,
          unread: row.unread,
          archived: row.archived,
          section_id: row.section_id.map(|id| id.to_string()),
          snoozed_until: row.snoozed_until.map(Millis::try_from).transpose()?.map(|millis| millis.0),
          unread_marker: row.unread_marker.map(|id| id.to_string()),
        })
      })
      .collect()
  }
}
