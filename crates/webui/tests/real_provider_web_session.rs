//! Signs the test user in through the run's browser server and the real identity provider, twice, and keeps the session cookies the
//! browser UI tests start their pages with (`.mise/lib/test-api.sh`, `app/testing/test-app.ts`): logging out destroys a session, so
//! the one test that logs out gets a session of its own and every other test shares the other.

use std::{fs, path::Path};

use eyre::{WrapErr, eyre};
use fantoccini::{Client, ClientBuilder, Locator};
use serde::{Deserialize, Serialize};
use url::Url;

/// The browser session cookie `tower-sessions` sets.
const SESSION_COOKIE: &str = "id";

/// The Chrome binary and its arguments (`goog:chromeOptions`).
#[derive(Serialize)]
struct ChromeOptions {
  binary: String,
  args: [&'static str; 1],
}

/// The part of the workspace load this journey checks.
#[derive(Deserialize)]
struct Bootstrap {
  user: BootstrapUser,
}

/// The signed-in user, as the workspace load answers.
#[derive(Deserialize)]
struct BootstrapUser {
  email: String,
}

async fn journey(client: &Client, origin: &Url, user: &str, email: &str, password: &str) -> eyre::Result<String> {
  client
    .goto(origin.join("/auth/begin")?.as_str())
    .await
    .wrap_err("open browser sign-in")?;
  client
    .wait()
    .for_element(Locator::Css("input[name='loginName']"))
    .await
    .wrap_err("find provider username")?
    .send_keys(user)
    .await
    .wrap_err("enter provider username")?;
  client
    .find(Locator::Css("button[type='submit']"))
    .await
    .wrap_err("find username submit")?
    .click()
    .await
    .wrap_err("submit username")?;
  client
    .wait()
    .for_element(Locator::Css("input[type='password']"))
    .await
    .wrap_err("find provider password")?
    .send_keys(password)
    .await
    .wrap_err("enter provider password")?;
  client
    .find(Locator::Css("button[type='submit']"))
    .await
    .wrap_err("find password submit")?
    .click()
    .await
    .wrap_err("submit password")?;
  // The callback signs the session in and returns to the origin's page.
  client
    .wait()
    .for_url(&origin.join("/")?)
    .await
    .wrap_err("return to the browser server after sign-in")?;
  let session = client
    .get_named_cookie(SESSION_COOKIE)
    .await
    .wrap_err("read the browser session cookie")?
    .value()
    .to_owned();
  let bootstrap: Bootstrap = reqwest::Client::new()
    .get(origin.join("/api/v1/data/bootstrap")?)
    .header(reqwest::header::COOKIE, format!("{SESSION_COOKIE}={session}"))
    .send()
    .await
    .wrap_err("request the workspace through the browser session")?
    .error_for_status()
    .wrap_err("the browser session's workspace load was rejected")?
    .json()
    .await
    .wrap_err("decode the workspace")?;
  if bootstrap.user.email != email {
    return Err(eyre!("the browser session is not the signed-in user's"));
  }
  Ok(session)
}

/// One sign-in in a browser of its own, so nothing the identity provider remembers carries over from the other sign-in.
async fn sign_in(chrome: &str, origin: &Url, user: &str, email: &str, password: &str) -> String {
  let mut caps = serde_json::Map::new();
  caps.insert(
    "goog:chromeOptions".into(),
    serde_json::to_value(ChromeOptions {
      binary: chrome.to_owned(),
      args: ["--headless=new"],
    })
    .expect("encode Chrome options"),
  );
  let client = ClientBuilder::rustls()
    .expect("WebDriver TLS setup failed")
    .capabilities(caps)
    .connect("http://127.0.0.1:17812")
    .await
    .expect("WebDriver session could not start");
  let result = journey(&client, origin, user, email, password).await;
  let closed = client.close().await;
  let session = result.expect("browser provider authentication journey failed");
  closed.expect("WebDriver session could not close");
  session
}

#[tokio::test]
#[ignore = "requires the real identity provider and managed browser"]
async fn real_provider_web_session() {
  let user = std::env::var("TEST_USER").expect("TEST_USER must be set");
  let email = std::env::var("TEST_USER_EMAIL").expect("TEST_USER_EMAIL must be set");
  let password = std::env::var("TEST_PASSWORD").expect("TEST_PASSWORD must be set");
  let chrome = std::env::var("PAIRIDAEZA_TEST_CHROME").expect("PAIRIDAEZA_TEST_CHROME must be set");
  let origin: Url = std::env::var("PAIRIDAEZA_WEB_ORIGIN")
    .expect("PAIRIDAEZA_WEB_ORIGIN must be set")
    .parse()
    .expect("PAIRIDAEZA_WEB_ORIGIN must be a URL");
  rustls::crypto::aws_lc_rs::default_provider()
    .install_default()
    .expect("install rustls crypto provider");
  let shared = sign_in(&chrome, &origin, &user, &email, &password).await;
  let signing_out = sign_in(&chrome, &origin, &user, &email, &password).await;
  let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-session");
  fs::create_dir_all(&dir).expect("create the test session directory");
  fs::write(dir.join("web-session"), shared).expect("write the shared browser session cookie");
  fs::write(dir.join("web-session-sign-out"), signing_out).expect("write the sign-out browser session cookie");
}
