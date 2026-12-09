//! Transcripts: the conversations among a space's actors, its people and its bots. A bot's own thread and group threads, each
//! person's sections and state of them, and the messages, sealed at rest under the space's data key and found by search.

mod messages;
mod search;
mod threads;

use deadpool_postgres::Pool;
use pairidaeza_cipher::ContentCipher;
use pairidaeza_search::SearchIndex;

use crate::Identity;

pub use messages::{ImportedMessage, Sent};

/// The conversations of the spaces a caller belongs to; a caller reaches a thread only through membership of its space.
#[derive(Clone, Debug)]
pub struct Transcripts {
  pool: Pool,
  cipher: ContentCipher,
  index: SearchIndex,
}

impl Transcripts {
  /// Transcripts over the database behind `pool`, sealing messages with `cipher` and indexing them with `index`, without accessing
  /// any of them.
  pub fn new(pool: Pool, cipher: ContentCipher, index: SearchIndex) -> Self {
    Self { pool, cipher, index }
  }

  /// The threads and messages `caller` reaches, as a bot run reads them.
  pub fn reader<'a>(&'a self, caller: &'a Identity) -> TranscriptReader<'a> {
    TranscriptReader { transcripts: self, caller }
  }
}

/// The threads and messages a caller reaches, as a bot run reads them.
#[derive(Debug)]
pub struct TranscriptReader<'a> {
  transcripts: &'a Transcripts,
  caller: &'a Identity,
}
