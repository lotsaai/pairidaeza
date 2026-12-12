//! Runs: the task prompts people's runs read and the instructions of routines, sealed at rest under their space's data key. The bot
//! runtime decides everything else about tasks, runs and routines, through the host.

use deadpool_postgres::Pool;
use pairidaeza_cipher::ContentCipher;
use pairidaezad_storage::{ListSealedRoutineInstructions, ListSealedTaskPrompts, ResealRoutineInstruction, ResealTaskPrompt};

use crate::{
  Result,
  host::{RoutineRow, SealedText, TaskRow},
};

/// How many task prompts or routine instructions one page of resealing reads.
const PAGE: i64 = 500;

/// The sealed task prompts and routine instructions of every space.
#[derive(Clone, Debug)]
pub struct Runs {
  pool: Pool,
  cipher: ContentCipher,
}

impl Runs {
  /// Task prompts in the database behind `pool`, sealed with `cipher`, without accessing either.
  pub(crate) fn new(pool: Pool, cipher: ContentCipher) -> Self {
    Self { pool, cipher }
  }

  /// Seal again, under its space keyring's active data key version, every task prompt and routine instruction sealed under another.
  /// Answers how many were sealed again.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a prompt or an instruction does not open or seal.
  pub async fn reseal(&self) -> Result<u64> {
    let prompts = self.reseal_prompts().await?;
    let instructions = self.reseal_instructions().await?;
    Ok(prompts.saturating_add(instructions))
  }

  /// Seal again every task prompt sealed under another than its keyring's active data key version.
  async fn reseal_prompts(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after = None;
    loop {
      let rows = ListSealedTaskPrompts::builder()
        .after(after)
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(resealed);
      };
      after = Some(last.id);
      for row in rows {
        let Some(previous) = row.prompt else {
          continue;
        };
        let location = TaskRow::new(row.space_id, row.id, row.thread_id);
        let Some(sealed) = self.cipher.reseal::<SealedText>(&location.prompt(), previous.clone()).await? else {
          continue;
        };
        let replaced = ResealTaskPrompt::builder()
          .prompt(&sealed)
          .id(row.id)
          .previous(&previous)
          .build()
          .query_opt(&client)
          .await?;
        if replaced.is_some() {
          resealed = resealed.saturating_add(1);
        }
      }
    }
  }

  /// Seal again every routine instruction sealed under another than its keyring's active data key version.
  async fn reseal_instructions(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after = None;
    loop {
      let rows = ListSealedRoutineInstructions::builder()
        .after(after)
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(resealed);
      };
      after = Some(last.id);
      for row in rows {
        let location = RoutineRow::new(row.space_id, row.id, row.thread_id);
        let Some(sealed) = self
          .cipher
          .reseal::<SealedText>(&location.instruction(), row.instruction.clone())
          .await?
        else {
          continue;
        };
        let replaced = ResealRoutineInstruction::builder()
          .instruction(&sealed)
          .id(row.id)
          .previous(&row.instruction)
          .build()
          .query_opt(&client)
          .await?;
        if replaced.is_some() {
          resealed = resealed.saturating_add(1);
        }
      }
    }
  }
}
