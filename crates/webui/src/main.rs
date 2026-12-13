//! Browser server executable: serves the UI assets, OAuth login, browser sessions, and API forwarding.

mod browser;
mod dev_server;
mod oauth_http;
mod security;
mod session_auth;
mod session_data;

use std::fs::File;

use axum::{Router, routing::get};
use confique::Config as _;
use pairidaezad_storage::postgres_pool;
use secrecy::ExposeSecret;
use telemetry::{HttpTelemetry, Service, Telemetry};
use tower_http::services::{ServeDir, ServeFile};
use webui::Config;

fn main() -> eyre::Result<()> {
  if rustls::crypto::aws_lc_rs::default_provider().install_default().is_err() {
    return Err(eyre::eyre!("a Rustls crypto provider is already installed"));
  }

  let telemetry = Telemetry::init(&Service {
    name: env!("CARGO_PKG_NAME"),
    version: env!("CARGO_PKG_VERSION"),
  })?;
  let outcome = run();
  if let Err(error) = &outcome {
    tracing::error!(%error, "web UI exited with an error");
  }
  telemetry.shutdown();
  outcome
}

fn run() -> eyre::Result<()> {
  let mut builder = Config::builder().env();
  if let Some(dir) = dirs::config_dir() {
    builder = builder.file(dir.join("pairidaeza").join("webui.toml"));
  }
  let config = builder.load()?;
  tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(async {
    let shutdown = shutdown_signal()?;
    let pool = postgres_pool(config.database_url.expose_secret())?;
    let routes = browser::router(&config, pool).await?;
    // The packaged application, or in development the dev server's pages with live updates.
    let pages = match &config.dev_server {
      Some(server) => dev_server::pages(server)?,
      None => {
        let index = config.web_dist.join("index.html");
        File::open(&index)?;
        // The admin, join and invite pages are reached by their address; the application reads it once loaded.
        Router::new()
          .route_service("/admin", ServeFile::new(&index))
          .route_service("/admin/defaults", ServeFile::new(&index))
          .route_service("/join/{token}", ServeFile::new(&index))
          .route_service("/invite/{token}", ServeFile::new(&index))
          .fallback_service(ServeDir::new(&config.web_dist))
      }
    };
    let listener = tokio::net::TcpListener::bind(config.listen).await?;
    let bound = listener.local_addr()?;
    let app = Router::new().route("/healthz", get(|| async { "ok" })).merge(routes).merge(pages);
    tracing::info!(%bound, "web UI listening");
    axum::serve(listener, HttpTelemetry::router(app))
      .with_graceful_shutdown(shutdown)
      .await?;
    tracing::info!("web UI stopped");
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
