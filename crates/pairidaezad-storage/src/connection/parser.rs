//! Copied from tokio-postgres 0.7.18 (src/config.rs and tests/test/parse.rs).
//! See LICENSE.tokio-postgres for the original license.

use std::borrow::Cow;
#[cfg(unix)]
use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
use std::{iter, mem, str};

use super::ConnectionConfig;
use crate::{Error, Result};

pub(super) fn parse(s: &str) -> Result<ConnectionConfig> {
  if s.contains('\0') {
    return Err(Error::Syntax);
  }
  match UrlParser::parse(s)? {
    Some(config) => Ok(config),
    None => Parser::parse(s),
  }
}

struct Parser<'a> {
  s: &'a str,
  it: iter::Peekable<str::CharIndices<'a>>,
}

impl<'a> Parser<'a> {
  fn parse(s: &'a str) -> Result<ConnectionConfig> {
    let mut parser = Parser {
      s,
      it: s.char_indices().peekable(),
    };

    let mut config = ConnectionConfig::default();

    while let Some((key, value)) = parser.parameter()? {
      config.param(key, &value)?;
    }

    Ok(config)
  }

  fn skip_ws(&mut self) -> Result<()> {
    self.take_while(char::is_whitespace)?;
    Ok(())
  }

  fn take_while<F>(&mut self, f: F) -> Result<&'a str>
  where
    F: Fn(char) -> bool,
  {
    let start = match self.it.peek() {
      Some(&(i, _)) => i,
      None => return Ok(""),
    };

    loop {
      match self.it.peek() {
        Some(&(_, c)) if f(c) => {
          self.it.next();
        }
        Some(&(i, _)) => return self.s.get(start..i).ok_or(Error::Syntax),
        None => return self.s.get(start..).ok_or(Error::Syntax),
      }
    }
  }

  fn eat(&mut self, target: char) -> Result<()> {
    match self.it.next() {
      Some((_, c)) if c == target => Ok(()),
      _ => Err(Error::Syntax),
    }
  }

  fn eat_if(&mut self, target: char) -> bool {
    match self.it.peek() {
      Some(&(_, c)) if c == target => {
        self.it.next();
        true
      }
      _ => false,
    }
  }

  fn keyword(&mut self) -> Result<Option<&'a str>> {
    let s = self.take_while(|c| !c.is_whitespace() && c != '=')?;
    if s.is_empty() && self.it.peek().is_some() {
      return Err(Error::Syntax);
    }
    Ok((!s.is_empty()).then_some(s))
  }

  fn value(&mut self) -> Result<String> {
    let value = if self.eat_if('\'') {
      let value = self.quoted_value()?;
      self.eat('\'')?;
      value
    } else {
      self.simple_value()?
    };

    Ok(value)
  }

  fn simple_value(&mut self) -> Result<String> {
    let mut value = String::new();

    while let Some(&(_, c)) = self.it.peek() {
      if c.is_whitespace() {
        break;
      }

      self.it.next();
      if c == '\\' {
        let (_, escaped) = self.it.next().ok_or(Error::Syntax)?;
        value.push(escaped);
      } else {
        value.push(c);
      }
    }

    if value.is_empty() {
      return Err(Error::Syntax);
    }

    Ok(value)
  }

  fn quoted_value(&mut self) -> Result<String> {
    let mut value = String::new();

    while let Some(&(_, c)) = self.it.peek() {
      if c == '\'' {
        return Ok(value);
      }

      self.it.next();
      if c == '\\' {
        if let Some((_, c2)) = self.it.next() {
          value.push(c2);
        }
      } else {
        value.push(c);
      }
    }

    Err(Error::Syntax)
  }

  fn parameter(&mut self) -> Result<Option<(&'a str, String)>> {
    self.skip_ws()?;
    let Some(keyword) = self.keyword()? else {
      return Ok(None);
    };
    self.skip_ws()?;
    self.eat('=')?;
    self.skip_ws()?;
    let value = self.value()?;
    Ok(Some((keyword, value)))
  }
}

// PostgreSQL URIs may have multiple hosts and percent-encoded Unix socket paths.
struct UrlParser<'a> {
  s: &'a str,
  config: ConnectionConfig,
}

impl<'a> UrlParser<'a> {
  fn parse(s: &'a str) -> Result<Option<ConnectionConfig>> {
    let s = match Self::remove_url_prefix(s) {
      Some(s) => s,
      None => return Ok(None),
    };

    let mut parser = UrlParser {
      s,
      config: ConnectionConfig::default(),
    };

    parser.parse_credentials()?;
    parser.parse_host()?;
    parser.parse_path()?;
    parser.parse_params()?;

    Ok(Some(parser.config))
  }

  fn remove_url_prefix(s: &str) -> Option<&str> {
    for prefix in &["postgres://", "postgresql://"] {
      if let Some(stripped) = s.strip_prefix(prefix) {
        return Some(stripped);
      }
    }

    None
  }

  fn take_until(&mut self, end: &[char]) -> Option<&'a str> {
    match self.s.find(end) {
      Some(pos) => {
        let head = self.s.get(..pos)?;
        self.s = self.s.get(pos..)?;
        Some(head)
      }
      None => None,
    }
  }

  fn take_all(&mut self) -> &'a str {
    mem::take(&mut self.s)
  }

  fn parse_credentials(&mut self) -> Result<()> {
    let authority = self.s.split_once(['/', '?']).map_or(self.s, |(authority, _)| authority);
    if let Some((creds, _)) = authority.split_once('@') {
      self.s = self.s.get(creds.len()..).and_then(|s| s.strip_prefix('@')).ok_or(Error::Syntax)?;
      if let Some((user, password)) = creds.split_once(':') {
        self.config.postgres.user(self.decode(user)?);
        self.config.postgres.password(percent_decode(password)?);
      } else {
        self.config.postgres.user(self.decode(creds)?);
      }
    }

    Ok(())
  }

  fn parse_host(&mut self) -> Result<()> {
    let host = match self.take_until(&['/', '?']) {
      Some(host) => host,
      None => self.take_all(),
    };

    if host.is_empty() {
      return Ok(());
    }

    for chunk in host.split(',') {
      let (host, port) = if let Some(chunk) = chunk.strip_prefix('[') {
        let (host, remaining) = chunk.split_once(']').ok_or(Error::InvalidOption("host"))?;
        let port = if let Some(port) = remaining.strip_prefix(':') {
          Some(port)
        } else if remaining.is_empty() {
          None
        } else {
          return Err(Error::InvalidOption("host"));
        };
        (host, port)
      } else if let Some((host, port)) = chunk.split_once(':') {
        (host, Some(port))
      } else {
        (chunk, None)
      };

      self.host_param(host)?;
      let port = self.decode(port.unwrap_or("5432"))?;
      self.config.param("port", &port)?;
    }

    Ok(())
  }

  fn parse_path(&mut self) -> Result<()> {
    let Some(path) = self.s.strip_prefix('/') else {
      return Ok(());
    };
    self.s = path;

    let dbname = match self.take_until(&['?']) {
      Some(dbname) => dbname,
      None => self.take_all(),
    };

    if !dbname.is_empty() {
      self.config.postgres.dbname(self.decode(dbname)?);
    }

    Ok(())
  }

  fn parse_params(&mut self) -> Result<()> {
    let Some(params) = self.s.strip_prefix('?') else {
      return Ok(());
    };
    for parameter in params.split_terminator('&') {
      let (key, value) = parameter.split_once('=').ok_or(Error::Syntax)?;
      let key = self.decode(key)?;
      if key == "host" {
        for host in value.split(',') {
          self.host_param(host)?;
        }
      } else {
        let value = self.decode(value)?;
        self.config.param(&key, &value)?;
      }
    }

    Ok(())
  }

  #[cfg(unix)]
  fn host_param(&mut self, s: &str) -> Result<()> {
    let decoded = percent_decode(s)?;
    if decoded.first() == Some(&b'/') {
      self.config.postgres.host_path(OsStr::from_bytes(&decoded));
    } else {
      self.config.postgres.host(str::from_utf8(&decoded)?);
    }

    Ok(())
  }

  #[cfg(not(unix))]
  fn host_param(&mut self, s: &str) -> Result<()> {
    let s = self.decode(s)?;
    self.config.param("host", &s)
  }

  fn decode(&self, s: &'a str) -> Result<Cow<'a, str>> {
    match percent_decode(s)? {
      Cow::Borrowed(bytes) => Ok(Cow::Borrowed(str::from_utf8(bytes)?)),
      Cow::Owned(bytes) => String::from_utf8(bytes)
        .map(Cow::Owned)
        .map_err(|error| Error::Utf8(error.utf8_error())),
    }
  }
}

fn percent_decode(s: &str) -> Result<Cow<'_, [u8]>> {
  let bytes = Cow::from(percent_encoding::percent_decode(s.as_bytes()));
  if bytes.contains(&0) {
    return Err(Error::Syntax);
  }
  Ok(bytes)
}

#[cfg(test)]
mod tests {
  use std::net::IpAddr;

  use super::parse;
  use tokio_postgres::config::Host;

  #[test]
  fn test_simple_parsing() {
    let s = "user=pass_user dbname=postgres host=host1,host2 hostaddr=127.0.0.1,127.0.0.2 port=26257";
    let config = parse(s).unwrap().postgres;
    assert_eq!(Some("pass_user"), config.get_user());
    assert_eq!(Some("postgres"), config.get_dbname());
    assert_eq!([Host::Tcp("host1".to_string()), Host::Tcp("host2".to_string())], config.get_hosts(),);

    assert_eq!(
      ["127.0.0.1".parse::<IpAddr>().unwrap(), "127.0.0.2".parse::<IpAddr>().unwrap()],
      config.get_hostaddrs(),
    );

    assert_eq!([26257], config.get_ports());
  }

  #[test]
  fn test_invalid_hostaddr_parsing() {
    let s = "user=pass_user dbname=postgres host=host1 hostaddr=127.0.0 port=26257";
    assert!(parse(s).is_err());
  }

  use std::time::Duration;
  use tokio_postgres::config::{Config, SslNegotiation, TargetSessionAttrs};

  fn check(s: &str, config: &Config) {
    assert_eq!(parse(s).expect(s).postgres, *config, "`{s}`");
  }

  #[test]
  fn pairs_ok() {
    check(
      r"user=foo password=' fizz \'buzz\\ ' application_name = ''",
      Config::new().user("foo").password(r" fizz 'buzz\ ").application_name(""),
    );
  }

  #[test]
  fn pairs_ws() {
    check(
      " user\t=\r\n\x0bfoo \t password = hunter2 ",
      Config::new().user("foo").password("hunter2"),
    );
  }

  #[test]
  fn settings() {
    check(
      "connect_timeout=3 keepalives=0 keepalives_idle=30 target_session_attrs=read-write",
      Config::new()
        .connect_timeout(Duration::from_secs(3))
        .keepalives(false)
        .keepalives_idle(Duration::from_secs(30))
        .target_session_attrs(TargetSessionAttrs::ReadWrite),
    );
    check(
      "connect_timeout=3 keepalives=0 keepalives_idle=30 target_session_attrs=read-only",
      Config::new()
        .connect_timeout(Duration::from_secs(3))
        .keepalives(false)
        .keepalives_idle(Duration::from_secs(30))
        .target_session_attrs(TargetSessionAttrs::ReadOnly),
    );
    check("sslnegotiation=direct", Config::new().ssl_negotiation(SslNegotiation::Direct));
  }

  #[test]
  fn keepalive_settings() {
    check(
      "keepalives=1 keepalives_idle=15 keepalives_interval=5 keepalives_retries=9",
      Config::new()
        .keepalives(true)
        .keepalives_idle(Duration::from_secs(15))
        .keepalives_interval(Duration::from_secs(5))
        .keepalives_retries(9),
    );
  }

  #[test]
  fn url() {
    check("postgresql://", &Config::new());
    check("postgresql://localhost", Config::new().host("localhost").port(5432));
    check("postgresql://localhost:5433", Config::new().host("localhost").port(5433));
    check(
      "postgresql://localhost/mydb",
      Config::new().host("localhost").port(5432).dbname("mydb"),
    );
    check(
      "postgresql://user@localhost",
      Config::new().user("user").host("localhost").port(5432),
    );
    check(
      &format!("postgresql://user:{}@localhost", "s%65cret"),
      Config::new().user("user").password("secret").host("localhost").port(5432),
    );
    check(
      "postgresql://other@localhost/otherdb?connect_timeout=10&application_name=myapp",
      Config::new()
        .user("other")
        .host("localhost")
        .port(5432)
        .dbname("otherdb")
        .connect_timeout(Duration::from_secs(10))
        .application_name("myapp"),
    );
    check(
      "postgresql://host1:123,host2:456/somedb?target_session_attrs=any&application_name=myapp",
      Config::new()
        .host("host1")
        .port(123)
        .host("host2")
        .port(456)
        .dbname("somedb")
        .target_session_attrs(TargetSessionAttrs::Any)
        .application_name("myapp"),
    );
    check(
      "postgresql:///mydb?host=localhost&port=5433",
      Config::new().dbname("mydb").host("localhost").port(5433),
    );
    check(
      "postgresql://[2001:db8::1234]/database",
      Config::new().host("2001:db8::1234").port(5432).dbname("database"),
    );
    check(
      "postgresql://[2001:db8::1234]:5433/database",
      Config::new().host("2001:db8::1234").port(5433).dbname("database"),
    );
    #[cfg(unix)]
    check(
      "postgresql:///dbname?host=/var/lib/postgresql",
      Config::new().dbname("dbname").host_path("/var/lib/postgresql"),
    );
    #[cfg(unix)]
    check(
      "postgresql://%2Fvar%2Flib%2Fpostgresql/dbname",
      Config::new().host_path("/var/lib/postgresql").port(5432).dbname("dbname"),
    )
  }
}
