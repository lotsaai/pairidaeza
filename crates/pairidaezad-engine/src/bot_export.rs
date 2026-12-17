use std::io::{Cursor, Write};

use bot_runtime::{Host, Routines, Runtime};
use jiff::Timestamp;
use pairidaezad_storage::{GetSpaceCaller, InsertBotExportToken, ListSpaceBotsByIds, TakeBotExportToken};
use protocol::{AvatarSet, BotDefinition, ExportBots, ExportQuery, ExportToken, ThreadMessage, bot_export_paths};
use serde::Serialize;
use uuid::Uuid;
use validator::Validate;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
  Engine, Error, Identity, Result,
  accounts::{EXPORT_TOKEN_LIFETIME, digest, random_secret},
  host::PostgresHost,
  ids::Named,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
  version: u32,
  exported_at: String,
  bot: ManifestBot,
  memory: Vec<()>,
  routines: Vec<ManifestRoutine>,
  files: Vec<()>,
  history: Vec<ThreadMessage>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManifestBot {
  name: String,
  description: String,
  instructions: String,
  color: String,
  avatar_set: Option<AvatarSet>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManifestRoutine {
  name: String,
  prompt: String,
  crons: Vec<String>,
  timezone: String,
}

impl<R: Runtime<Host = PostgresHost> + Routines<Host = PostgresHost>> Engine<R> {
  /// A one-time token that downloads the bots `request` names of the space `space_id` the caller belongs to.
  ///
  /// # Errors
  /// Returns an invalid request, not found for a space the caller is not in or a bot that is not one of its, or a randomness, time
  /// or database error.
  pub async fn bots_export_token(&self, caller: &Identity, space_id: &str, request: &ExportBots) -> Result<ExportToken> {
    request.validate()?;
    let space_id: Uuid = space_id.named()?;
    let asked: Vec<Uuid> = request.bot_ids.iter().map(|id| id.as_str().related()).collect::<Result<_>>()?;
    let mut ids = asked.clone();
    ids.sort();
    ids.dedup();
    let session = self.host.session().await?;
    let client = session.client();
    let me = GetSpaceCaller::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .space_id(space_id)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)?;
    let found = ListSpaceBotsByIds::builder()
      .space_id(space_id)
      .ids(&ids)
      .build()
      .query_many(client)
      .await?;
    if found.len() != ids.len() {
      return Err(Error::NotFound);
    }
    let token = random_secret()?;
    InsertBotExportToken::builder()
      .token_hash(&digest(&token))
      .user_id(me.user_id)
      .space_id(space_id)
      .bot_ids(&asked)
      .expires_at(&Timestamp::now().checked_add(EXPORT_TOKEN_LIFETIME)?)
      .build()
      .query_one(client)
      .await?;
    Ok(ExportToken { token })
  }

  /// The bots `query.token` was made for, as a zip of each one's Export file, in the order they were asked for; the token works
  /// once, while its person still belongs to the space.
  ///
  /// # Errors
  /// Returns an invalid request, not found for a token that expired, was used or was never made, or a database, decryption or
  /// archive error.
  pub async fn export_bots(&self, query: &ExportQuery) -> Result<Vec<u8>> {
    query.validate()?;
    let session = self.host.session().await?;
    let grant = TakeBotExportToken::builder()
      .token_hash(&digest(&query.token))
      .build()
      .query_opt(session.client())
      .await?
      .ok_or(Error::NotFound)?;
    let rows = ListSpaceBotsByIds::builder()
      .space_id(grant.space_id)
      .ids(&grant.bot_ids)
      .build()
      .query_many(session.client())
      .await?;
    drop(session);
    let caller = Identity {
      issuer: grant.issuer,
      subject: grant.subject,
    };
    let mut bots = Vec::new();
    let mut seen = Vec::new();
    for id in &grant.bot_ids {
      if seen.contains(id) {
        continue;
      }
      seen.push(*id);
      let row = rows.iter().find(|row| row.id == *id).ok_or(Error::NotFound)?;
      let definition: BotDefinition = serde_json::from_value(row.definition.clone())?;
      bots.push((*id, definition));
    }
    let paths = bot_export_paths(&bots.iter().map(|(_, definition)| definition.name.clone()).collect::<Vec<_>>());
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for ((id, definition), path) in bots.into_iter().zip(paths) {
      let id = id.to_string();
      let routines = self
        .routines(&caller, &id)
        .await?
        .into_iter()
        .map(|routine| ManifestRoutine {
          name: routine.name,
          prompt: routine.instruction,
          crons: routine.crons,
          timezone: routine.timezone,
        })
        .collect();
      let manifest = Manifest {
        version: 1,
        exported_at: Timestamp::now().to_string(),
        history: self.transcript(&caller, &id).await?,
        bot: ManifestBot {
          name: definition.name,
          description: definition.description,
          instructions: definition.instructions,
          color: definition.color,
          avatar_set: definition.avatar_set,
        },
        memory: Vec::new(),
        routines,
        files: Vec::new(),
      };
      zip.start_file(path, options)?;
      zip.write_all(&serde_json::to_vec_pretty(&manifest)?).map_err(Error::ArchiveIo)?;
    }
    Ok(zip.finish()?.into_inner())
  }
}
