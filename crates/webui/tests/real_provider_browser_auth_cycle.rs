//! Signs the test user in, out, in, out and in again through the browser app on the run's browser server and the real identity
//! provider, and checks at every step what the app shows and whether the browser session reaches the API.

use eyre::{WrapErr, eyre};
use fantoccini::{Client, ClientBuilder, Locator};
use serde_json::json;
use url::Url;

const SIGNED_OUT: &str = "#app [aria-label='Sign in to Pairidaeza']";
const SIGN_IN: &str = "#app [role='button'][aria-label='Sign in'], #app [role='button']:has([aria-label='Sign in'])";
const ACCOUNT: &str = "#app [aria-label='Account']";
const LOG_OUT: &str = "#app [aria-label='Log out']";
const WORKSPACE_BOT: &str = "#app [aria-label='Writer']";
const PROVIDER_USER: &str = "input[name='loginName']";

async fn shows(client: &Client, css: &str) -> eyre::Result<bool> {
  Ok(
    !client
      .find_all(Locator::Css(css))
      .await
      .wrap_err_with(|| format!("look for {css}"))?
      .is_empty(),
  )
}

async fn bootstrap_status(client: &Client) -> eyre::Result<serde_json::Value> {
  client
    .execute_async(
      "const done = arguments[arguments.length - 1]; fetch('/api/v1/data/bootstrap').then(r => done(r.status)).catch(() => done(0));",
      vec![],
    )
    .await
    .wrap_err("load the workspace through the browser session")
}

async fn expect_signed_out(client: &Client, step: &str) -> eyre::Result<()> {
  client
    .wait()
    .for_element(Locator::Css(SIGNED_OUT))
    .await
    .wrap_err_with(|| format!("{step}: the sign-in page"))?;
  for (css, what) in [(ACCOUNT, "the account menu"), (WORKSPACE_BOT, "the workspace")] {
    if shows(client, css).await? {
      return Err(eyre!("{step}: signed out, the app still shows {what}"));
    }
  }
  if !shows(client, SIGN_IN).await? {
    return Err(eyre!("{step}: signed out, the app shows no Sign in button"));
  }
  let status = bootstrap_status(client).await?;
  if status != json!(401) {
    return Err(eyre!("{step}: signed out, the workspace load answered {status}, not 401"));
  }
  Ok(())
}

async fn expect_signed_in(client: &Client, email: &str, step: &str) -> eyre::Result<()> {
  client
    .wait()
    .for_element(Locator::Css(ACCOUNT))
    .await
    .wrap_err_with(|| format!("{step}: the account menu"))?;
  client
    .wait()
    .for_element(Locator::Css(WORKSPACE_BOT))
    .await
    .wrap_err_with(|| format!("{step}: the workspace"))?;
  for (css, what) in [(SIGNED_OUT, "the sign-in page"), (SIGN_IN, "the Sign in button")] {
    if shows(client, css).await? {
      return Err(eyre!("{step}: signed in, the app still shows {what}"));
    }
  }
  let status = bootstrap_status(client).await?;
  if status != json!(200) {
    return Err(eyre!("{step}: signed in, the workspace load answered {status}"));
  }
  client
    .find(Locator::Css(ACCOUNT))
    .await?
    .click()
    .await
    .wrap_err_with(|| format!("{step}: open the account menu"))?;
  client
    .wait()
    .for_element(Locator::Css(LOG_OUT))
    .await
    .wrap_err_with(|| format!("{step}: Log out"))?;
  let named = client
    .execute(
      "return [...document.querySelectorAll('#app [aria-label]')].some(el => el.getAttribute('aria-label') === arguments[0])",
      vec![json!(email)],
    )
    .await
    .wrap_err_with(|| format!("{step}: read the account menu"))?;
  if named != json!(true) {
    return Err(eyre!("{step}: the account menu does not show the signed-in user's email"));
  }
  Ok(())
}

async fn sign_in(client: &Client, user: &str, password: &str, email: &str, step: &str) -> eyre::Result<()> {
  client
    .find(Locator::Css(SIGN_IN))
    .await?
    .click()
    .await
    .wrap_err_with(|| format!("{step}: press Sign in"))?;
  let landed = client
    .wait()
    .for_element(Locator::Css(&format!("{PROVIDER_USER}, {ACCOUNT}")))
    .await
    .wrap_err_with(|| format!("{step}: the provider's sign-in or the workspace"))?;
  if landed.attr("name").await?.as_deref() == Some("loginName") {
    landed
      .send_keys(user)
      .await
      .wrap_err_with(|| format!("{step}: enter the username"))?;
    client.find(Locator::Css("button[type='submit']")).await?.click().await?;
    client
      .wait()
      .for_element(Locator::Css("input[type='password']"))
      .await
      .wrap_err_with(|| format!("{step}: the password field"))?
      .send_keys(password)
      .await?;
    client.find(Locator::Css("button[type='submit']")).await?.click().await?;
  }
  expect_signed_in(client, email, step).await
}

async fn sign_out(client: &Client, step: &str) -> eyre::Result<()> {
  client
    .find(Locator::Css(LOG_OUT))
    .await?
    .click()
    .await
    .wrap_err_with(|| format!("{step}: press Log out"))?;
  expect_signed_out(client, step).await
}

async fn cycle(client: &Client, origin: &Url, user: &str, password: &str, email: &str) -> eyre::Result<()> {
  client.goto(origin.as_str()).await.wrap_err("open the app")?;
  expect_signed_out(client, "before signing in").await?;
  sign_in(client, user, password, email, "first sign-in").await?;
  sign_out(client, "first sign-out").await?;
  sign_in(client, user, password, email, "second sign-in").await?;
  sign_out(client, "second sign-out").await?;
  sign_in(client, user, password, email, "third sign-in").await?;
  client.refresh().await.wrap_err("reload the app")?;
  expect_signed_in(client, email, "after reloading").await
}

#[tokio::test]
#[ignore = "requires the real identity provider and managed browser"]
async fn real_provider_browser_auth_cycle() {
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
  let mut caps = serde_json::Map::new();
  caps.insert(
    "goog:chromeOptions".into(),
    json!({"binary": chrome, "args": ["--headless=new", "--window-size=1280,800"]}),
  );
  let client = ClientBuilder::rustls()
    .expect("WebDriver TLS setup failed")
    .capabilities(caps)
    .connect("http://127.0.0.1:17812")
    .await
    .expect("WebDriver session could not start");
  let result = cycle(&client, &origin, &user, &password, &email).await;
  if result.is_err() {
    let screenshot = client.screenshot().await.expect("capture the failed sign-in cycle");
    std::fs::write(
      concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/browser-auth-cycle-failure.png"),
      screenshot,
    )
    .expect("write the failed sign-in cycle's screenshot");
  }
  let closed = client.close().await;
  result.expect("the browser sign-in cycle failed");
  closed.expect("WebDriver session could not close");
}
