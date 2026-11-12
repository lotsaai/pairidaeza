use protocol::StoredBot;

/// Application operation failure.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  /// Invalid space or parent relationship.
  #[error("invalid space or parent")]
  InvalidRelationship,
  /// Bot does not exist for this owner.
  #[error("bot not found")]
  NotFound,
  /// The owner's default bot cannot be deleted.
  #[error("default bot cannot be deleted")]
  DefaultBot,
  /// A different writer updated this bot.
  #[error("bot revision conflict")]
  Conflict(Box<StoredBot>),
  /// PostgreSQL operation or configuration failure.
  #[error(transparent)]
  Postgres(#[from] tokio_postgres::Error),
  /// Stored JSON is invalid.
  #[error(transparent)]
  Json(#[from] serde_json::Error),
  /// Revision is not representable.
  #[error(transparent)]
  Revision(#[from] std::num::TryFromIntError),
  /// Stored timestamp is outside the supported range.
  #[error(transparent)]
  Timestamp(#[from] jiff::Error),
}

/// Application operation result.
pub type Result<T, E = Error> = std::result::Result<T, E>;
