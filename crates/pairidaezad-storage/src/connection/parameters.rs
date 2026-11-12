//! Parameter assignment copied from tokio-postgres 0.7.18 (src/config.rs).
//! See LICENSE.tokio-postgres for the original license.

use std::time::Duration;

use tokio_postgres::config::{ChannelBinding, LoadBalanceHosts, SslMode, SslNegotiation, TargetSessionAttrs};

use super::ConnectionConfig;
use crate::{Error, Result};

impl ConnectionConfig {
  pub(super) fn postgres_param(&mut self, key: &str, value: &str) -> Result<()> {
    match key {
      "user" => {
        self.postgres.user(value);
      }
      "password" => {
        self.postgres.password(value);
      }
      "dbname" => {
        self.postgres.dbname(value);
      }
      "options" => {
        self.postgres.options(value);
      }
      "application_name" => {
        self.postgres.application_name(value);
      }
      "sslmode" => {
        let mode = match value {
          "disable" => SslMode::Disable,
          "prefer" => SslMode::Prefer,
          "require" => SslMode::Require,
          _ => return Err(Error::InvalidOption("sslmode")),
        };
        self.postgres.ssl_mode(mode);
      }
      "sslnegotiation" => {
        let mode = match value {
          "postgres" => SslNegotiation::Postgres,
          "direct" => SslNegotiation::Direct,
          _ => {
            return Err(Error::InvalidOption("sslnegotiation"));
          }
        };
        self.postgres.ssl_negotiation(mode);
      }
      "host" => {
        for host in value.split(',') {
          self.postgres.host(host);
        }
      }
      "hostaddr" => {
        for hostaddr in value.split(',') {
          let addr = hostaddr.parse().map_err(Error::InvalidHostAddr)?;
          self.postgres.hostaddr(addr);
        }
      }
      "port" => {
        for port in value.split(',') {
          let port = if port.is_empty() {
            5432
          } else {
            port.parse().map_err(|source| Error::InvalidNumber { option: "port", source })?
          };
          self.postgres.port(port);
        }
      }
      "connect_timeout" => {
        let timeout = value.parse::<i64>().map_err(|source| Error::InvalidNumber {
          option: "connect_timeout",
          source,
        })?;
        if timeout > 0 {
          self.postgres.connect_timeout(Duration::from_secs(timeout as u64));
        }
      }
      "tcp_user_timeout" => {
        let timeout = value.parse::<i64>().map_err(|source| Error::InvalidNumber {
          option: "tcp_user_timeout",
          source,
        })?;
        if timeout > 0 {
          self.postgres.tcp_user_timeout(Duration::from_secs(timeout as u64));
        }
      }
      #[cfg(not(target_arch = "wasm32"))]
      "keepalives" => {
        let keepalives = value.parse::<u64>().map_err(|source| Error::InvalidNumber {
          option: "keepalives",
          source,
        })?;
        self.postgres.keepalives(keepalives != 0);
      }
      #[cfg(not(target_arch = "wasm32"))]
      "keepalives_idle" => {
        let keepalives_idle = value.parse::<i64>().map_err(|source| Error::InvalidNumber {
          option: "keepalives_idle",
          source,
        })?;
        if keepalives_idle > 0 {
          self.postgres.keepalives_idle(Duration::from_secs(keepalives_idle as u64));
        }
      }
      #[cfg(not(target_arch = "wasm32"))]
      "keepalives_interval" => {
        let keepalives_interval = value.parse::<i64>().map_err(|source| Error::InvalidNumber {
          option: "keepalives_interval",
          source,
        })?;
        if keepalives_interval > 0 {
          self.postgres.keepalives_interval(Duration::from_secs(keepalives_interval as u64));
        }
      }
      #[cfg(not(target_arch = "wasm32"))]
      "keepalives_retries" => {
        let keepalives_retries = value.parse::<u32>().map_err(|source| Error::InvalidNumber {
          option: "keepalives_retries",
          source,
        })?;
        self.postgres.keepalives_retries(keepalives_retries);
      }
      "target_session_attrs" => {
        let target_session_attrs = match value {
          "any" => TargetSessionAttrs::Any,
          "read-write" => TargetSessionAttrs::ReadWrite,
          "read-only" => TargetSessionAttrs::ReadOnly,
          _ => {
            return Err(Error::InvalidOption("target_session_attrs"));
          }
        };
        self.postgres.target_session_attrs(target_session_attrs);
      }
      "channel_binding" => {
        let channel_binding = match value {
          "disable" => ChannelBinding::Disable,
          "prefer" => ChannelBinding::Prefer,
          "require" => ChannelBinding::Require,
          _ => {
            return Err(Error::InvalidOption("channel_binding"));
          }
        };
        self.postgres.channel_binding(channel_binding);
      }
      "load_balance_hosts" => {
        let load_balance_hosts = match value {
          "disable" => LoadBalanceHosts::Disable,
          "random" => LoadBalanceHosts::Random,
          _ => {
            return Err(Error::InvalidOption("load_balance_hosts"));
          }
        };
        self.postgres.load_balance_hosts(load_balance_hosts);
      }
      key => return Err(Error::UnsupportedOption(key.to_owned())),
    }

    Ok(())
  }
}
