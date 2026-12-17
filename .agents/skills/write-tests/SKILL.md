---
name: write-tests
description: "Use when writing, changing, fixing, reviewing or diagnosing tests in Pairidaeza: Rust nextest tests, NSH UI tests under app/, the test tasks and test stack under .mise/, a failing or intermittent test, or a claim that something is verified. Also use when the user corrects how a test was written or run, to record the correction here."
---

# Write and run Pairidaeza tests

Every rule here comes from a correction the project owner made. `references/corrections.md` lists them with dates and sessions. `AGENTS.md` wins on conflict; fix this file when that happens.

Read first: `AGENTS.md` → "Coding Standards → Testing", "No Optionality / No Fallbacks", "Verification prerequisites". For UI tests also `.agents/skills/nsh/SKILL.md` and its testing references. Then the tests next to the code you change.

## Real services, nothing invented

- A test runs against the real database, API, secrets store, identity provider and model provider. No mock, stub, fake, scripted model, scripted runtime, in-memory server or intercepted route stands in for a service that exists. Stubbing the network counts the same as mocking the database.
- A test backend a library ships and tests itself behind the same contract as its real backends (an email library's in-memory or file transport) is allowed, configured as any backend is. A stand-in the project writes itself is not.
- Model runs use the real model `mise.toml` names (`PAIRIDAEZA_TEST_MODEL_*`), with its key from the variable `PAIRIDAEZA_TEST_MODEL_KEY_VAR` names. The key and the main model are saved through the API, as a person saves them (`seed_test_api` in `.mise/lib/test-api.sh`). Check the provider's current model list before changing the model; never pick an old one.
- Provider behaviour you cannot produce on demand is recorded once from the real provider, and the test asserts against the recording. Never hand-write a provider response.
- A runtime rule that needs the model to misbehave on purpose (an empty reply, a call that breaks a tool's limit, a refused call repeated) is scripted with `MockStreamEvent`, marked `// Scripted: the test model will not …, however it is asked.` The test model is current and refuses such prompts; never tune a prompt until one model obeys.
- No test or agent contacts a subscription provider: Claude, ChatGPT or Copilot sign-in and model endpoints, device-code starts included. A sign-in test covers only what the server answers without calling them (authorize pages built locally, refused bodies, wrong state, wrong caller).
- Every test run checks live sign-in on every surface through the app itself, against the real identity provider: sign in, sign out, sign in, sign out, sign in, checking at each step what the app shows and what it must not (the sign-in page, the workspace, the account menu, stored tokens or the session's workspace load). Native: `auth-cycle.headless.test.tsx` (the browser part through ChromeDriver from `app/testing/live-sign-in-app.tsx`, the callback through `openWithUrl`). The desktop's own part, the callback from the browser to the running packaged app, is `.mise/lib/desktop-link-handoff.sh` in `test:desktop`: the packaged app in an X display, D-Bus session and XDG directories of its own, `xdg-open` on a desktop xdg-utils has no support for (niri). Browser: `real_provider_browser_auth_cycle` in `test:web`. Never replace one with a sign-in that skips the app, and never delete one.
- A UI test that picks a model picks the configured test model (`PAIRIDAEZA_TEST_MODEL`), or another current model the test provider lists when the test needs a second one. Never a model named from memory.
- A headless test's own code has no network (`fetch` fails: "this host has no network stack"); only the app reaches the API. Bytes a headless test hands the app (`app.onPick`) that only the API makes are recorded once from the real API and committed (`app/testing/export-archive.ts`).
- A step that hovers or opens a menu on a transcript waits first for the bot's runs it started (a new bot's introduction, the reply to what the test sent: `id:bot-reply` and its `count`). A reply arriving re-renders the transcript and ends the hover, so the step passes or fails with the model's speed.
- Escape inside a focused input never reaches a `View`'s `captureKeys`/`onKeyDown` (focused native inputs keep their keys). A field that Escape cancels binds it with `keymap.bind("escape", …, { when: "always" })` in an `effect` while it edits (`ChatList.tsx`, `General.tsx`); a test of Escape is the check.
- The browser UI tests (`test:web`) answer the app's API requests from committed recordings of the real API (decided 2026-12-12): only `mise run record:api` writes them (`record_api`, one whole run of every `api-acceptance` scenario against the test model, the test user's identity replaced), and the test passes its scenario's `*.recording.json` to `open` (`app/testing/replay.ts`). Writes match the recording exactly, in order (method, path, body; ids the app makes are mapped to the recorded ones), every recorded write must be sent by the end of the file, and a missing recording fails the bundle. `mise check` fails when what the recordings depend on changed since they were recorded (`mise run recordings:check`); re-record, never edit a recording by hand. A change to what a journey sends changes its scenario in `crates/api-acceptance/src/scenarios/`; never loosen the matching. The desktop, headless and mobile suites stay live.
- A journey whose writes depend on key timing (a field that saves while you type) holds the first save with `hold(app)` and releases it after typing, so the rest of the text rides one second save on every target (`bots.test.tsx`, `async-ui.test.tsx`).
- Never offer a mock as an option or a question. It is already answered.
- Production code has no test path: no test routes, no "in tests" branch, no CORS or auth switch that exists for tests. There is one configurable API server and tests configure it like a deployment. `app/testing/answer-gate.ts` is the one test-only request hook, and only test entries import it.
- Removing a mock never removes the tests that used it. Coverage does not go down.
- Debt, not precedent: `Scripted` (`crates/bot-runtime-rig/src/run.rs`), `crates/pairidaezad/src/mock_api.rs`. Add no callers. Their removal belongs to the plans in `docs/plans/`.

## Isolation

- Rust: each test creates, migrates and drops its own database through the `test-context` fixture (`crates/pairidaezad-engine/src/test_database.rs`). Never `#[sqlx::test]`.
- Tests connect through `PAIRIDAEZA_TEST_DATABASE_URL`, only to create and drop their own databases. They never read `PAIRIDAEZA_DATABASE_URL`, the development database, or the development `api` and `webui` daemons.
- Add no environment variable or configuration surface for tests. Use what `mise.toml` and the test tasks already declare.
- UI: one seeded database per run, never one per test (decided 2026-12-10). The seed is the set of well-known data: a test reads and acts on records the seed gives it, with ids known in advance, and assumes nothing about what the UI happens to show. Every test uses ids of its own, so no test reads or changes another test's records, and it depends on no other test's state or order.
  - `.mise/lib/seed-test-api.sql` holds the workspace's bots (ids `…0000000000NN`), which tests only read, and one bot per test that changes data (ids `…0000000001NN`), listed with the test that owns it. Their messages are in `.mise/lib/seed-test-transcripts.json` (ids `…00000001NNMM`).
  - A test that changes data opens its own bot with `openChat(app, name)` (`app/testing/test-app.ts`). A new such test adds a bot to the seed; it never borrows another test's bot or a workspace bot.
  - The chat list draws only the rows near the ones in view (about 35), and a run's list is longer. `openChat`, `showChat` and `showInChats` scroll down to a row; never press, right-click or wait for a row far down without them. A press or right-click on a row out of view scrolls the list to it, so the top of the list is no longer drawn: call `showChatsTop` before checking where a row is listed (pinned, in a section, above another).
  - A test creates through the UI only what it is a test of creating (a bot, a group, a section, a space), under a fixed name no other test uses. No generated or time-based names.
  - No name is part of another name, and no seeded message repeats another's words: a selector must match one thing.
  - Every id that reaches the API or the database is a UUID: no slugs such as `test-model` or `openai-1`. A record the test knows has a fixed UUID (the seed's, or a constant in the test); a record it makes up is a fresh UUIDv7. A Rust test that binds an id in SQL of its own binds a `Uuid` (`test_database::uuid` reads one from the text the API answered). Tests of pure functions that only compare ids (`resolveDrop`, `rowAt`) keep their one-letter placeholders.
  - A bot's reply comes from the real test model through the chat's events: wait for `id:bot-reply` (a stored bot message) with a 30 s timeout and give the test a longer timeout of its own. Never wait for a reply's words; the model chooses them. The app has no reply it makes up itself.
  - Act on a message through the message itself: `role:group[/^<its words>/] >> role:button[React]` (each message row is a `group` named by its words). Never by an index over rails or rows counted before a send: a reply or introduction from the real model can land above or below the message at any moment.
  - Every row a test checks the order of, or acts on, is shown with `showChat` first, even when it is near the top in today's recordings: what a recorded run leaves above it changes with the model's answers. A popup's text (a calendar day such as `text:15`) can also match a count in the list behind it on the web, where the popup is not a window of its own: take the popup's, drawn last (`>> nth=${app.count(selector) - 1}`; `nth` takes no negative index).
  - Not covered: the mock documents (`crates/pairidaezad/src/mock_api.rs`: connected apps, skills, artifacts) are one per user and held in memory, so the seed cannot give a test its own. Tests of those still share them. Routines are real: a routine test's bot starts with its routines from `seed_routine` (`.mise/lib/test-api.sh`), made through the API.
- Test data enters the database through the API or the run's seed step, and only data the API supports. Fixture JSON is never the source of a schema or a shape.
- The stack starts once per run. Never start a server per test or per file, and never add a server `.mise/lib/test-api.sh` does not already start.
- Sign-in is real and happens in run setup. Tests read the tokens and sessions it leaves. A test that consumes a sign-in (refresh, logout) gets one of its own. Do not add sign-in time to every test.
- Never change the user's machine, development database, development daemons or tool installs to make a test run.

## No time

- Timing-dependent test code is a bug. No sleep, delay, `setTimeout`, timed hold, retry loop or race, in TypeScript or Rust.
- Order concurrent events with a gate: `hold(app)` and `release(app, method?)`. Delays over gates is never the right call.
- The only time in a test is the harness's `waitFor` upper bound, kept generous. Never tune a timeout to get green.
- `no-test-delays` in `hk.pkl` rejects the known patterns in `*.test.ts(x)` and `test-app.ts`. Found a new timing pattern? Extend that step in the same change.
- A test that fails sometimes is broken. Find the cause. When the failing test changes from run to run, the cause is shared: stop patching individual tests. Rerunning until green, retries and more memory are not fixes.

## Never weaken

- Do not change a test to make it pass: no shorter journey, smaller data, loosened or removed assertion, conditional assertion (`if (!app.shows(x)) …`), skip, early return, filter or dropped platform.
- A test that passed before your change and fails after it means your change is wrong. Undo or repair the change. Do not adapt the tests or the application to the breakage.
- Add no `#[ignore]`. The existing ones mark the real-provider sign-in and seed steps that `.mise/lib/test-api.sh` runs by name. Do not copy them.
- What can run headless runs headless, and platform coverage stays the same. Headless is a way to run a test, not a replacement for a product surface.
- A new test file must be picked up by the task's glob. No hard-coded file lists.

## Shape

- Rust: `#[cfg(test)] mod tests` in the file under test. Using a database does not make a test an integration test. `nextest` through the task, never `cargo test`.
- UI: the NSH harness through `open` or `start` in `app/testing/test-app.ts`, which sets the manual clock, `network: "live"` on the desktop and mobile targets, and the test's recording on the web. `*.headless.test.tsx` and `*.native.test.tsx` run headless. Every other test file runs on the platform target.
- Test helpers live in `app/testing/`. Testing is not a feature folder.
- The `real_provider_*` tests are the exception for the one flow a browser must complete. Route nothing else through ChromeDriver. The harness already automates the browser for UI tests.
- A bug fix starts with a test that fails on the bug. A behaviour change ships with its test.
- A changed test task or script is verified by running it. A syntax check proves nothing.
- A shared long-lived service (database, emulator, webdriver) is a mise daemon the task declares, so `mise verify` works on a clean checkout. No hand-rolled background scripts.
- Inside a suite task a failing test file ends the task. Do not collect statuses to report later.
- A version pinned for tests gets an hk step that fails on drift, as `chrome-lock` does.

## Run and report

- `mise verify`, run bare, is the only gate. No single suite, no `cargo`, no `nsh`, no `mise exec --`. The user can name an exception for the session (one suite while it is being repaired). You cannot.
- `mise check` first. `mise format` only after it reports something fixable. Never the other order.
- Report a pass only for a run you watched pass after your last edit, with its exact result. Never report success on parts.
- Red means not done. Do not stop, summarise or start the next unit while `mise verify` fails.
- No manual verification: no `dev:web`, no `dev:desktop`, no exercising the running app by hand. Whatever needs proof gets an automated test. Screenshots come from test runs.

## Diagnose

- Read the failure's screen dump and screenshot before naming a cause. A cause needs evidence.
- Passed before, fails now: read your own diff first, tool and dependency versions included. The `nsh` CLI and the `nsh` crates must be the same version.
- Passes on one platform and fails on another: find the difference. Do not special-case the test.

## Open decisions

Ask. Do not choose.

1. **Provider failures that cannot be recorded on request.** A failure that is only a status code (402, 429, 503, 504) is simulated; that is settled. A refusal, a failure mid-reply and a tool call with text beside it are still scripted in `crates/bot-runtime-rig/src/run.rs`.

Settled, do not reopen: flows are recorded with `rig-cassette`; `bot-runtime-testsupport` exists and holds the verifications a host runs; no database per UI test.

## Keep this skill current

In the same turn the user corrects test work, or settles a test decision:

1. Append a row to `references/corrections.md`: date, session, what was done, the correction, the rule. Restate the correction as the requirement it sets, in neutral wording. Never quote the message, and leave out tone, emphasis and anything about the person.
2. Add or replace the rule above. No history here; the ledger keeps it.
3. If a machine can check the rule, add or extend an hk step and name it in the rule.
4. When an open decision is settled, move it into the rules and delete it from the list.
5. When a debt item is removed from the code, delete its line.
