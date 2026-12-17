//! The engine's background work, and the operations that maintain its keys and stored values.

use bot_runtime::Runtime;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::{Engine, RememberedDocument, Result, host::PostgresHost};

impl<R: Runtime<Host = PostgresHost> + Clone> Engine<R> {
  /// Proves that the configured master key wraps every stored keyring and unwraps its active data key, so that the server refuses to
  /// start rather than fail on the first value it cannot open; gives every keyring without a beacon version one; then runs, until the
  /// engine stops, the re-index of messages indexed under another analyzer version, and the bot runtime's workers and its relay of
  /// event signals to this process's followers. A run cut short by the stop is taken over by a worker once its lease expires.
  ///
  /// # Errors
  /// Returns a key, cipher or database error before any background work starts.
  pub async fn start(&self) -> Result<JoinHandle<()>> {
    self.keys.check().await?;
    let added = self.keys.add_beacon_versions().await?;
    if added > 0 {
      tracing::info!(added, "keyrings given a beacon version for search");
    }
    let (runtime, transcripts) = (self.runtime.clone(), self.transcripts.clone());
    let stop = self.stop.clone();
    let reindexing = tokio::spawn(async move {
      tokio::select! {
        () = stop.cancelled() => {}
        outcome = Box::pin(transcripts.reindex()) => match outcome {
          Ok(indexed) => tracing::info!(indexed, "messages indexed"),
          Err(error) => tracing::error!(%error, "re-indexing messages failed"),
        },
      }
    });
    let stop = self.stop.clone();
    let working = tokio::spawn(async move {
      tokio::select! {
        () = stop.cancelled() => {}
        () = runtime.work() => {}
      }
    });
    Ok(tokio::spawn(async move {
      if let Err(error) = reindexing.await {
        tracing::error!(%error, "the message re-index task failed");
      }
      if let Err(error) = working.await {
        tracing::error!(%error, "the run worker failed");
      }
    }))
  }

  /// The token that stops the engine's background work and sign-ins once cancelled; event streams an interface serves end with it
  /// too.
  pub fn stopping(&self) -> CancellationToken {
    self.stop.clone()
  }

  /// Seals again, under its keyring's active data key version, every message, model credential, task prompt, vault value, memory
  /// document, memory provider secret and voice connection secret sealed under another, once the keys are proven. Answers how many
  /// values were sealed again.
  ///
  /// # Errors
  /// Returns a key or database error, or the value that does not open or seal.
  pub async fn reseal(&self) -> Result<u64> {
    self.keys.check().await?;
    let messages = self.transcripts.reseal().await?;
    let credentials = self.credentials.reseal().await?;
    let prompts = self.runs.reseal().await?;
    let vault = self.vault.reseal().await?;
    let memory = self.memory.reseal().await?;
    let voice = self.voice.reseal().await?;
    Ok(
      messages
        .saturating_add(credentials)
        .saturating_add(prompts)
        .saturating_add(vault)
        .saturating_add(memory)
        .saturating_add(voice),
    )
  }

  /// Gives every keyring a new data key version that seals from now on, once the keys are proven; older versions keep opening until
  /// [`Self::reseal`] moves the stored values. Answers how many keyrings rotated.
  ///
  /// # Errors
  /// Returns a key or database error, or the keyring whose new data key cannot be wrapped or written.
  pub async fn rotate_keys(&self) -> Result<u64> {
    self.keys.check().await?;
    self.keys.rotate().await
  }

  /// Wraps again, under the master key version that wraps new data keys, every data key that an older version wraps, once the keys
  /// are proven, so that the old version can be removed from the configuration. Answers how many keys were rewrapped.
  ///
  /// # Errors
  /// Returns a key or database error, or the key that does not unwrap or wrap.
  pub async fn rewrap_keys(&self) -> Result<u64> {
    self.keys.check().await?;
    self.keys.rewrap().await
  }

  /// Writes the shared memory `documents`, each as its bot's memory tool writes it: all of them, or none.
  ///
  /// # Errors
  /// Returns not found for a bot that does not exist, or a database or cipher error.
  pub async fn import_memory(&self, documents: &[RememberedDocument]) -> Result<()> {
    self.memory.import(documents).await
  }
}

#[cfg(test)]
mod tests {
  use test_context::test_context;

  use crate::{
    Error, RememberedDocument,
    test_database::{Database, bot, say, sign_in_with_model as sign_in},
  };

  // The test engine's identity provider is an address nothing answers at.
  #[test_context(Database)]
  #[tokio::test]
  async fn key_maintenance_and_imports_run_while_the_identity_provider_is_unreachable(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Keeper").await;
    say(database, &ada, &thread, "sealed before the rotation").await;
    let engine = &database.engine;
    let documents = [RememberedDocument {
      bot: thread,
      path: "MEMORY.md".into(),
      content: "Kept\n".into(),
    }];

    let rotated = engine.rotate_keys().await.expect("rotate");
    let resealed = engine.reseal().await.expect("reseal");
    engine.rewrap_keys().await.expect("rewrap");
    engine.import_memory(&documents).await.expect("import memory");
    let user = engine.user(&ada.identity, "token").await;

    assert!(rotated > 0 && resealed > 0, "rotated {rotated}, resealed {resealed}");
    assert!(
      matches!(user, Err(Error::Discovery { .. })),
      "the identity provider is unreachable: {user:?}"
    );
  }
}
