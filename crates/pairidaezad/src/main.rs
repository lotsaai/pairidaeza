//! API server executable: loads configuration, initializes telemetry, and serves bearer-authenticated routes, or runs a key
//! maintenance command.

use clap::{Parser, Subcommand};
use pairidaezad::{Config, application, reseal_stored_values, rewrap_data_keys, rotate_data_keys};
use telemetry::{Service, Telemetry};

/// The Pairidaeza API server.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
  /// A maintenance command to run instead of serving.
  #[command(subcommand)]
  command: Option<Command>,
}

/// Key maintenance commands.
#[derive(Debug, Subcommand)]
enum Command {
  /// Give every keyring a new data key version that seals from now on; run `reseal` afterwards to move stored values.
  RotateKeys,
  /// Wrap every stored data key again under the newest master key version, so an older version can be removed.
  RewrapKeys,
  /// Seal every stored message, model credential, task prompt and vault value again under its keyring's active data key version.
  Reseal,
}

fn main() -> eyre::Result<()> {
  let cli = Cli::parse();
  if rustls::crypto::aws_lc_rs::default_provider().install_default().is_err() {
    return Err(eyre::eyre!("a Rustls crypto provider is already installed"));
  }

  // Telemetry is built before the runtime: the OTLP exporter creates a blocking HTTP client.
  let telemetry = Telemetry::init(&Service {
    name: env!("CARGO_PKG_NAME"),
    version: env!("CARGO_PKG_VERSION"),
  })?;

  let outcome = run(cli.command);
  if let Err(error) = &outcome {
    tracing::error!(%error, "API exited with an error");
  }
  telemetry.shutdown();
  outcome
}

fn run(command: Option<Command>) -> eyre::Result<()> {
  let config = Config::load()?;
  tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(async {
    match command {
      Some(Command::RotateKeys) => {
        let rotated = rotate_data_keys(&config).await?;
        tracing::info!(rotated, "data keys rotated");
        return Ok(());
      }
      Some(Command::RewrapKeys) => {
        let rewrapped = rewrap_data_keys(&config).await?;
        tracing::info!(rewrapped, "data keys rewrapped");
        return Ok(());
      }
      Some(Command::Reseal) => {
        let resealed = reseal_stored_values(&config).await?;
        tracing::info!(resealed, "messages, credentials, task prompts and vault values sealed again");
        return Ok(());
      }
      None => {}
    }
    let shutdown = shutdown_signal()?;
    let listener = tokio::net::TcpListener::bind(config.listen).await?;
    let bound = listener.local_addr()?;
    let (app, background) = application(&config).await?;
    tracing::info!(%bound, "API listening");
    let stopping = background.stopping();
    let result = axum::serve(listener, app)
      .with_graceful_shutdown(async move {
        shutdown.await;
        stopping.cancel();
      })
      .await;
    background.stop().await;
    result?;
    tracing::info!("API stopped");
    Ok(())
  })
}

#[cfg(unix)]
fn shutdown_signal() -> std::io::Result<impl Future<Output = ()> + Send> {
  use tokio::signal::unix::{SignalKind, signal};

  let mut interrupt = signal(SignalKind::interrupt())?;
  let mut terminate = signal(SignalKind::terminate())?;
  Ok(async move {
    tokio::select! {
      _ = interrupt.recv() => {}
      _ = terminate.recv() => {}
    }
  })
}

#[cfg(windows)]
fn shutdown_signal() -> std::io::Result<impl Future<Output = ()> + Send> {
  use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_shutdown};

  let mut interrupt = ctrl_c()?;
  let mut interrupt_break = ctrl_break()?;
  let mut close = ctrl_close()?;
  let mut shutdown = ctrl_shutdown()?;
  Ok(async move {
    tokio::select! {
      _ = interrupt.recv() => {}
      _ = interrupt_break.recv() => {}
      _ = close.recv() => {}
      _ = shutdown.recv() => {}
    }
  })
}
