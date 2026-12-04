//! Browser authentication and bot persistence against the real identity provider.

use eyre::eyre;
use fantoccini::{Client, ClientBuilder, Locator};
use serde_json::json;

#[tokio::test]
#[ignore = "requires the real identity provider and managed browser"]
async fn real_provider_browser_auth() {
  let user = std::env::var("TEST_USER").expect("TEST_USER must be set");
  let email = std::env::var("TEST_USER_EMAIL").expect("TEST_USER_EMAIL must be set");
  let password = std::env::var("TEST_PASSWORD").expect("TEST_PASSWORD must be set");
  rustls::crypto::aws_lc_rs::default_provider()
    .install_default()
    .expect("install rustls crypto provider");
  let mut caps = serde_json::Map::new();
  let chrome = std::env::var("PAIRIDAEZA_TEST_CHROME").expect("PAIRIDAEZA_TEST_CHROME must be set");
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
  let result = journey(&client, &user, &email, &password).await;
  if result.is_err() {
    let diagnostic = client
      .execute(
        r##"return {
          root: !!document.querySelector("#app .nsh-root"),
          views: document.querySelectorAll("#app .nsh-v").length,
          rootHidden: !!document.querySelector("#app .nsh-root.nsh-hidden"),
          loading: !!document.querySelector("#status:not([hidden]):not(.failed)"),
          failed: !!document.querySelector("#status.failed"),
          iframes: document.querySelectorAll("iframe").length,
          hiddenIframes: document.querySelectorAll("iframe[hidden]").length,
          signIn: !!document.querySelector("#app [aria-label='Sign in']"),
          signInButton: !!document.querySelector("#app [role='button']:has([aria-label='Sign in'])"),
          signedOut: !!document.querySelector("#app [aria-label='Sign in to Pairidaeza']"),
          account: !!document.querySelector("#app [aria-label='Account']"),
          logout: !!document.querySelector("#app [aria-label='Log out']"),
          workspaceLoading: !!document.querySelector("#app [aria-label='Loading workspace']"),
          retry: !!document.querySelector("#app [aria-label='Retry']"),
          providerUser: !!document.querySelector("input[name='loginName']"),
          providerPassword: !!document.querySelector("input[type='password']")
        }"##,
        vec![],
      )
      .await;
    match diagnostic {
      Ok(value) => eprintln!("browser surface diagnostics: {value}"),
      Err(_) => eprintln!("browser surface diagnostics unavailable"),
    }
    let status = client
      .execute_async(
        "const done = arguments[arguments.length - 1]; if (location.origin !== 'http://127.0.0.1:17811') { done(-1); return; } fetch('/api/v1/data/bootstrap').then(r => done(r.status)).catch(() => done(0));",
        vec![],
      )
      .await;
    match status {
      Ok(value) => eprintln!("browser bootstrap diagnostic status: {value}"),
      Err(_) => eprintln!("browser bootstrap diagnostic unavailable"),
    }
  }
  if result.is_err() {
    let screenshot = client.screenshot().await.expect("capture failed browser journey");
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/bot-ui-failure.png"), screenshot)
      .expect("write failed browser screenshot");
  }
  let closed = client.close().await;
  result.expect("browser authentication journey failed");
  closed.expect("WebDriver session could not close");
}

async fn journey(client: &Client, user: &str, email: &str, password: &str) -> eyre::Result<()> {
  client
    .goto("http://127.0.0.1:17811/")
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("open app"))?;
  client
    .wait()
    .for_element(Locator::Css("#app .nsh-root"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for browser runtime"))?;
  client
    .wait()
    .for_element(Locator::Css("#app .nsh-root [aria-label='Sign in']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find sign-in button"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("click sign-in"))?;
  client
    .wait()
    .for_element(Locator::Css("input[name='loginName']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find provider username"))?
    .send_keys(user)
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("enter provider username"))?;
  client
    .find(Locator::Css("button[type='submit']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find username submit"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("submit username"))?;
  client
    .wait()
    .for_element(Locator::Css("input[type='password']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find provider password"))?
    .send_keys(password)
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("enter provider password"))?;
  client
    .find(Locator::Css("button[type='submit']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find password submit"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("submit password"))?;
  client
    .wait()
    .for_element(Locator::Css("[aria-label='Account']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for authenticated workspace"))?;
  let bot_name = format!("Browser bot {}", uuid::Uuid::now_v7());
  let edited_name = format!("{bot_name} edited");
  let instructions = "  Preserve this instruction's surrounding whitespace.  ";
  client
    .wait()
    .for_element(Locator::Css("[aria-label='Create']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find create menu"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("open create menu"))?;
  client
    .wait()
    .for_element(Locator::Css(
      "input[aria-label='Create or open a bot'], [aria-label='Create or open a bot'] input",
    ))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find create menu search"))?
    .send_keys("New bot\u{e007}")
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("choose new bot"))?;
  client
    .wait()
    .for_element(Locator::Css("input[aria-label='Bot name'], [aria-label='Bot name'] input"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find new bot name"))?
    .send_keys(&bot_name)
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("enter new bot name"))?;
  client
    .wait()
    .for_element(Locator::Css(
      "[role='button']:has([aria-label='Create bot']), [role='button'][aria-label='Create bot']",
    ))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find create bot button"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("create bot"))?;
  let details = format!("[role='button']:has([aria-label='{bot_name} details']), [role='button'][aria-label='{bot_name} details']");
  client
    .wait()
    .for_element(Locator::Css(&details))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for created bot chat"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("open created bot details"))?;
  client
    .wait()
    .for_element(Locator::Css("input[aria-label='Bot name'], [aria-label='Bot name'] input"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find bot settings name"))?
    .send_keys(" edited")
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("edit bot name"))?;
  client
    .wait()
    .for_element(Locator::Css(
      "textarea[aria-label='Bot instructions'], [aria-label='Bot instructions'] textarea",
    ))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find bot instructions"))?
    .send_keys(instructions)
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("edit bot instructions"))?;
  let saved = client
    .execute_async(
      "const name = arguments[0], instructions = arguments[1], done = arguments[arguments.length - 1], deadline = Date.now() + 20000; async function check() { try { const r = await fetch('/api/v1/data/bootstrap'); const b = await r.json(); if (r.ok && b.documents.workspace.state.bots.some(bot => bot.name === name && bot.instructions === instructions)) { done(true); return; } } catch (_) {} if (Date.now() >= deadline) { done(false); return; } setTimeout(check, 200); } check();",
      vec![json!(edited_name), json!(instructions)],
    )
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for saved bot bootstrap"))?;
  if saved != json!(true) {
    return Err(eyre!("bot name and exact instructions must be saved"));
  }
  client
    .wait()
    .for_element(Locator::Css("[aria-label='Account']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for callback and bootstrap"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("open account"))?;
  client
    .wait()
    .for_element(Locator::Css("[aria-label='Log out']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for account menu"))?;
  let profile = client
    .execute(
      "return [...document.querySelectorAll('[aria-label]')].some(el => el.getAttribute('aria-label') === arguments[0])",
      vec![json!(email)],
    )
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("read account"))?;
  if profile != json!(true) {
    return Err(eyre!("account must show provider email"));
  }
  let bootstrap = client.execute_async("const done = arguments[arguments.length - 1]; fetch('/api/v1/data/bootstrap').then(async r => { const b = await r.json(); done(r.ok && b.user.email === arguments[0] && b.documents.models.state.providers.some(p => p.id === 'openai-codex' && p.name === 'OpenAI Codex' && p.model === 'gpt-5.6-luna')); }).catch(() => done(false));", vec![json!(email)]).await.map_err(|error| eyre::Report::new(error).wrap_err("read bootstrap"))?;
  if bootstrap != json!(true) {
    return Err(eyre!("authenticated fixture bootstrap must succeed"));
  }
  client
    .refresh()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("reload app"))?;
  client
    .wait()
    .for_element(Locator::Css("#app .nsh-root"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for reloaded runtime"))?;
  client
    .execute(
      "window.botJourneyPending = 0; window.botJourneyLastResponse = Date.now(); for (const host of [window, ...[...document.querySelectorAll('iframe')].map(frame => frame.contentWindow)]) { const send = host.fetch; host.fetch = async (...args) => { window.botJourneyPending++; try { return await send.apply(host, args); } finally { window.botJourneyPending--; window.botJourneyLastResponse = Date.now(); } }; }",
      vec![],
    )
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("observe reloaded UI requests"))?;
  let bot_row = format!("[role='button']:has([aria-label='{edited_name}']), [role='button'][aria-label='{edited_name}']");
  client
    .wait()
    .for_element(Locator::Css(&bot_row))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find reloaded bot"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("open reloaded bot"))?;
  let details = format!("[role='button']:has([aria-label='{edited_name} details']), [role='button'][aria-label='{edited_name} details']");
  client
    .wait()
    .for_element(Locator::Css(&details))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find reloaded bot details"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("open reloaded bot details"))?;
  let name = client
    .wait()
    .for_element(Locator::Css("input[aria-label='Bot name'], [aria-label='Bot name'] input"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find reloaded bot name"))?
    .prop("value")
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("read reloaded bot name"))?;
  if name.as_deref() != Some(edited_name.as_str()) {
    return Err(eyre!("edited bot name must persist across reload"));
  }
  let prompt = client
    .wait()
    .for_element(Locator::Css(
      "textarea[aria-label='Bot instructions'], [aria-label='Bot instructions'] textarea",
    ))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find reloaded bot instructions"))?
    .prop("value")
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("read reloaded bot instructions"))?;
  if prompt.as_deref() != Some(instructions) {
    return Err(eyre!("bot instructions and whitespace must persist across reload"));
  }
  let screenshot = client
    .screenshot()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("capture persisted bot screenshot"))?;
  std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/bot-ui-proof.png"), screenshot)
    .map_err(|error| eyre::Report::new(error).wrap_err("write persisted bot screenshot"))?;
  client
    .find(Locator::Css(
      "[role='button'][aria-label='Close'], [role='button']:has([aria-label='Close'])",
    ))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find bot details close"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("close bot details"))?;
  client
    .wait()
    .for_element(Locator::Css("[aria-label='Account']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for reloaded account"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("open reloaded account"))?;
  client
    .wait()
    .for_element(Locator::Css("[aria-label='Log out']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for reloaded account menu"))?;
  let profile = client
    .execute(
      "return [...document.querySelectorAll('[aria-label]')].some(el => el.getAttribute('aria-label') === arguments[0])",
      vec![json!(email)],
    )
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("read reloaded account"))?;
  if profile != json!(true) {
    return Err(eyre!("provider account must persist across reload"));
  }
  let idle = client
    .execute_async(
      "const done = arguments[arguments.length - 1], deadline = Date.now() + 5000; function check() { if (window.botJourneyPending === 0 && Date.now() - window.botJourneyLastResponse >= 500) { done(true); return; } if (Date.now() >= deadline) { done(false); return; } requestAnimationFrame(check); } check();",
      vec![],
    )
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for UI requests before logout"))?;
  if idle != json!(true) {
    return Err(eyre!("UI requests must finish before logout"));
  }
  // The menu slides in: click once the item's centre hit-tests to it, not while an animation still moves it.
  let settled = client
    .execute_async(
      "const done = arguments[arguments.length - 1], deadline = Date.now() + 5000; function check() { const el = document.querySelector(\"[aria-label='Log out']\"); if (el) { const r = el.getBoundingClientRect(), hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); if (hit && (hit === el || el.contains(hit))) { done(true); return; } } if (Date.now() >= deadline) { done(false); return; } requestAnimationFrame(check); } check();",
      vec![],
    )
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for logout to settle"))?;
  if settled != json!(true) {
    return Err(eyre!("Log out must be clickable within 5 seconds"));
  }
  client
    .wait()
    .for_element(Locator::Css("[aria-label='Log out']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("find logout"))?
    .click()
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("click logout"))?;
  client
    .wait()
    .for_element(Locator::Css("[aria-label='Sign in to Pairidaeza']"))
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("wait for signed-out screen"))?;
  let status = client
    .execute_async(
      "const done = arguments[arguments.length - 1]; fetch('/api/v1/data/bootstrap').then(r => done(r.status)).catch(() => done(0));",
      vec![],
    )
    .await
    .map_err(|error| eyre::Report::new(error).wrap_err("read signed-out bootstrap"))?;
  if status != json!(401) {
    return Err(eyre!("logged-out bootstrap must be unauthorized"));
  }
  Ok(())
}
