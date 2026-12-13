//! A person's data as one zip, to move between Pairidaeza servers (rakazo `account-export.ts`): `manifest.json` first, with the
//! format, version, person and the spaces exported, then `spaces/<space id>/records.jsonl` for each space, one record per line. A
//! record refers only to records before it in its file. Content is opened; an import gives every record a new identifier and rewrites
//! the references. Model connections, runs and keys stay with the server they belong to.

use std::{
  collections::HashMap,
  io::{BufRead, BufReader, Cursor, Write},
};

use bot_runtime::{Bot, Host, Runtime, Session, SpaceId, ThreadId, Work};
use futures_util::FutureExt;
use jiff::Timestamp;
use pairidaezad_storage::GetUserIdentity;
use protocol::{
  BotDefinition, Create, CreateBot, CreateGroup, ImportResult, ImportedSpace, MessageBlock, MessageRole, MessagesQuery, ThreadMessage,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{Engine, Error, Identity, Result, host::PostgresHost, ids::Named, transcripts::RestoredMessage};

/// What `manifest.json` says the archive is.
const FORMAT: &str = "pairidaeza-account-export";
/// The version of the format this server writes and reads.
const VERSION: u32 = 1;
/// Where the manifest is.
const MANIFEST: &str = "manifest.json";
/// How many messages one page of an export reads.
const PAGE: u32 = 100;

/// The archive's first file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
  format: String,
  version: u32,
  exported_at: String,
  user: ManifestUser,
  spaces: Vec<ManifestSpace>,
}

/// Who exported the archive.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ManifestUser {
  name: String,
  email: String,
  timezone: Option<String>,
}

/// A space of the archive.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ManifestSpace {
  id: String,
  name: String,
}

/// One line of a space's `records.jsonl`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
enum Record {
  /// A bot of the space; its own chat has its identifier.
  Bot {
    id: String,
    parent_bot_id: Option<String>,
    definition: BotDefinition,
    created_at: String,
  },
  /// A group chat of the space's bots.
  ChatGroup { id: String, name: String, bot_ids: Vec<String> },
  /// A message of a bot's own chat or of a group chat.
  Message {
    id: String,
    thread_id: String,
    role: MessageRole,
    bot_id: Option<String>,
    blocks: Vec<MessageBlock>,
    reply_to_message_id: Option<String>,
    created_at: String,
  },
}

/// The path of a space's records in the archive.
fn records_path(space_id: &str) -> String {
  format!("spaces/{space_id}/records.jsonl")
}

impl<R: Runtime<Host = PostgresHost>> Engine<R> {
  /// The data of the person the export token `token` was made for, as a zip: every space they belong to, with its bots, group chats
  /// and the messages of both. The token works once.
  ///
  /// # Errors
  /// Returns not found for a token that expired, was used or was never made, or a database, decryption or archive error.
  pub async fn export_account(&self, token: &str) -> Result<Vec<u8>> {
    let user_id = self.accounts.take_export_token(token).await?;
    let client = self.host.session().await?;
    let row = GetUserIdentity::builder()
      .id(user_id)
      .build()
      .query_opt(client.client())
      .await?
      .ok_or(Error::NotFound)?;
    drop(client);
    let caller = Identity {
      issuer: row.issuer,
      subject: row.subject,
    };
    let profile = self.accounts.profile(&caller).await?;
    let preferences = self.accounts.preferences(&caller).await?;
    let spaces: Vec<ManifestSpace> = self
      .tenancy
      .organizations(user_id)
      .await?
      .into_iter()
      .flat_map(|organization| organization.spaces)
      .map(|space| ManifestSpace {
        id: space.id,
        name: space.name,
      })
      .collect();
    let bots = self.bots.list(&caller).await?;
    let chats = self.transcripts.chats(&caller).await?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for space in &spaces {
      zip.start_file(records_path(&space.id), options)?;
      for bot in bots.iter().filter(|bot| bot.space_id == space.id) {
        let record = Record::Bot {
          id: bot.id.clone(),
          parent_bot_id: bot.parent_bot_id.clone(),
          definition: bot.definition.clone(),
          created_at: bot.created_at.clone(),
        };
        Self::write_record(&mut zip, &record)?;
      }
      let space_chats: Vec<_> = chats.iter().filter(|chat| chat.space_id == space.id).collect();
      for chat in &space_chats {
        if chat.bot_ids.len() == 1 && chat.bot_ids.first() == Some(&chat.id) {
          continue;
        }
        let record = Record::ChatGroup {
          id: chat.id.clone(),
          name: chat.title.clone(),
          bot_ids: chat.bot_ids.clone(),
        };
        Self::write_record(&mut zip, &record)?;
      }
      for chat in &space_chats {
        for message in self.transcript(&caller, &chat.id).await? {
          let record = Record::Message {
            id: message.id,
            thread_id: message.thread_id,
            role: message.role,
            bot_id: message.bot_id,
            blocks: message.blocks,
            reply_to_message_id: message.reply_to_message_id,
            created_at: message.created_at,
          };
          Self::write_record(&mut zip, &record)?;
        }
      }
    }
    let manifest = Manifest {
      format: FORMAT.to_owned(),
      version: VERSION,
      exported_at: Timestamp::now().to_string(),
      user: ManifestUser {
        name: profile.name,
        email: profile.email,
        timezone: preferences.timezone,
      },
      spaces,
    };
    zip.start_file(MANIFEST, options)?;
    zip.write_all(&serde_json::to_vec(&manifest)?).map_err(Error::ArchiveIo)?;
    Ok(zip.finish()?.into_inner())
  }

  /// Every message of a chat the caller reaches, oldest first.
  pub(crate) async fn transcript(&self, caller: &Identity, chat_id: &str) -> Result<Vec<ThreadMessage>> {
    let thread: ThreadId = chat_id.parse().map_err(Error::UnknownId)?;
    let mut messages = Vec::new();
    let mut before = None;
    loop {
      let query = MessagesQuery { before, limit: Some(PAGE) };
      let page = self.runtime.page(caller, &thread, query).await?;
      messages.extend(page.messages);
      match page.next_cursor {
        Some(cursor) => before = Some(cursor),
        None => break,
      }
    }
    messages.reverse();
    Ok(messages)
  }

  fn write_record(zip: &mut ZipWriter<Cursor<Vec<u8>>>, record: &Record) -> Result<()> {
    serde_json::to_writer(&mut *zip, record)?;
    zip.write_all(b"\n").map_err(Error::ArchiveIo)
  }

  /// Brings an archive [`Self::export_account`] made into the caller's personal organization: a new space for each of its spaces,
  /// with its bots (who introduce themselves to nobody), its group chats and their messages, under new identifiers. A person's
  /// message becomes the caller's.
  ///
  /// # Errors
  /// Returns an archive error for bytes that are not such an archive, an invalid relationship for a record that refers to one that
  /// is not before it, or a database, encryption or analysis error.
  pub async fn import_account(&self, caller: &Identity, archive: &[u8]) -> Result<ImportResult> {
    let mut zip = ZipArchive::new(Cursor::new(archive))?;
    let manifest: Manifest = serde_json::from_reader(zip.by_name(MANIFEST)?).map_err(Error::ArchiveRecord)?;
    if manifest.format != FORMAT || manifest.version != VERSION {
      return Err(Error::ArchiveFormat);
    }
    let mut spaces = Vec::with_capacity(manifest.spaces.len());
    for space in &manifest.spaces {
      let mut records = Vec::new();
      for line in BufReader::new(zip.by_name(&records_path(&space.id))?).lines() {
        let line = line.map_err(Error::ArchiveIo)?;
        if !line.trim().is_empty() {
          records.push(serde_json::from_str::<Record>(&line).map_err(Error::ArchiveRecord)?);
        }
      }
      spaces.push((space, records));
    }
    let session = self.host.session().await?;
    let user_id = self.tenancy.user_id(session.client(), caller).await?;
    drop(session);
    let organization = self
      .tenancy
      .organizations(user_id)
      .await?
      .into_iter()
      .find(|organization| organization.is_personal)
      .ok_or(Error::NotFound)?;
    let mut imported = Vec::with_capacity(spaces.len());
    for (space, records) in spaces {
      let created = self
        .tenancy
        .create_space(caller, &organization.id, Create { name: space.name.clone() })
        .await?;
      self.import_records(caller, user_id, &created.id, records).await?;
      imported.push(ImportedSpace {
        id: created.id,
        name: created.name,
      });
    }
    Ok(ImportResult { spaces: imported })
  }

  /// Brings one space's records into the space `space_id` just made for them.
  async fn import_records(&self, caller: &Identity, user_id: Uuid, space_id: &str, records: Vec<Record>) -> Result<()> {
    let space: SpaceId = space_id.named()?;
    let mut ids: HashMap<String, String> = HashMap::new();
    for record in records {
      match record {
        Record::Bot {
          id,
          parent_bot_id,
          definition,
          ..
        } => {
          let request = CreateBot {
            space_id: space_id.to_owned(),
            parent_bot_id: parent_bot_id.and_then(|parent| ids.get(&parent).cloned()),
            definition,
          };
          let mut session = self.host.session().await?;
          let mut work = session.begin().await?;
          let stored = self.bots.insert(work.client(), caller, request).await?;
          let bot = Bot {
            id: stored.id.named()?,
            parent_bot_id: stored.parent_bot_id.as_deref().map(Named::named).transpose()?,
            definition: stored.definition.clone(),
          };
          // Boxed: the compiler cannot yet prove a future over a unit of work is `Send` for every lifetime (rust-lang/rust#100013).
          self.runtime.start_bot(&mut work, None, &bot, &space).boxed().await?;
          work.commit().await?;
          ids.insert(id, stored.id);
        }
        Record::ChatGroup { id, name, bot_ids } => {
          let bot_ids = bot_ids
            .iter()
            .map(|bot| ids.get(bot).cloned().ok_or(Error::InvalidRelationship))
            .collect::<Result<Vec<_>>>()?;
          let request = CreateGroup {
            space_id: space_id.to_owned(),
            name,
            bot_ids,
          };
          let chat = self.create_group(caller, request).await?;
          ids.insert(id, chat.id);
        }
        Record::Message {
          id,
          thread_id,
          role,
          bot_id,
          blocks,
          reply_to_message_id,
          created_at,
        } => {
          let new_id = Uuid::now_v7();
          let related = |old: &str| -> Result<Uuid> { ids.get(old).ok_or(Error::InvalidRelationship)?.as_str().related() };
          let message = RestoredMessage {
            id: new_id,
            space_id: *space.as_ref(),
            thread_id: related(&thread_id)?,
            role,
            bot_id: bot_id.as_deref().map(related).transpose()?,
            author_user_id: (role == MessageRole::User).then_some(user_id),
            blocks,
            reply_to_message_id: reply_to_message_id.as_deref().map(related).transpose()?,
            created_at: created_at.parse().map_err(Error::Timestamp)?,
          };
          self.transcripts.restore(&message).await?;
          ids.insert(id, new_id.to_string());
        }
      }
    }
    Ok(())
  }
}
