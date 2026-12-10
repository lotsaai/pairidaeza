use std::fmt::{self, Debug, Formatter};

use futures_util::{StreamExt, stream};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio_postgres::{AsyncMessage, Client, Config};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::{Result, connection::parse};

/// Opens connections outside the pool that listen for PostgreSQL notifications.
#[derive(Clone)]
pub struct Listener {
  config: Config,
  tls: MakeRustlsConnect,
}

impl Debug for Listener {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("Listener").finish_non_exhaustive()
  }
}

/// A listener on the database a URI or keyword/value connection string names, read as [`crate::postgres_pool`] reads it. It does
/// not open a connection.
///
/// # Errors
/// Returns invalid settings, certificate loading, or TLS configuration errors.
pub fn listener(conninfo: &str) -> Result<Listener> {
  let (config, tls) = parse(conninfo)?;
  Ok(Listener { config, tls })
}

/// The notifications of one channel, on a connection of their own that closes when this is dropped.
#[derive(Debug)]
pub struct Notifications {
  _client: Client,
  payloads: UnboundedReceiver<String>,
}

impl Notifications {
  /// The payload of the next notification, or `None` once the connection ended.
  pub async fn recv(&mut self) -> Option<String> {
    self.payloads.recv().await
  }
}

impl Listener {
  /// Opens a connection that listens on `channel`.
  ///
  /// # Errors
  /// Returns a connection failure, or a failure to start listening.
  pub async fn listen(&self, channel: &str) -> Result<Notifications> {
    let (client, mut connection) = self.config.connect(self.tls.clone()).await?;
    let (sender, payloads) = unbounded_channel();
    let mut messages = stream::poll_fn(move |context| connection.poll_message(context));
    tokio::spawn(async move {
      while let Some(Ok(message)) = messages.next().await {
        if let AsyncMessage::Notification(notification) = message
          && sender.send(notification.payload().to_owned()).is_err()
        {
          break;
        }
      }
    });
    client
      .batch_execute(&format!("LISTEN \"{}\"", channel.replace('"', "\"\"")))
      .await?;
    Ok(Notifications { _client: client, payloads })
  }
}
