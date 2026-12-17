mod messages;
mod search;
mod threads;

use deadpool_postgres::Pool;
use pairidaeza_cipher::ContentCipher;
use pairidaeza_search::SearchIndex;

use crate::host::Postgres;

pub use messages::ImportedMessage;
pub(crate) use messages::{CHAT_PREVIEW_CHARS, RestoredMessage, snippet};

/// The conversations of the spaces a caller belongs to; a caller reaches a thread only through membership of its space.
#[derive(Clone, Debug)]
pub struct Transcripts {
  data: Postgres,
  pool: Pool,
  cipher: ContentCipher,
  index: SearchIndex,
}

impl Transcripts {
  /// Transcripts over the database behind `pool` through `data`, sealing messages with `cipher` and indexing them with `index`,
  /// without accessing any of them.
  pub(crate) fn new(data: Postgres, pool: Pool, cipher: ContentCipher, index: SearchIndex) -> Self {
    Self { data, pool, cipher, index }
  }
}
