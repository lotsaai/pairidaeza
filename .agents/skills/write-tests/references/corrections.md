# Test corrections ledger

Source: user messages in this project's session transcripts (44 sessions, 2026-11-18 to 2026-12-11) and the Hindsight memory bank. Session ids are prefixes; open one with `session://<id>` or `archive.transcript("<id>")`. Each correction is restated as the requirement it sets, in neutral wording. It is not a quotation. Append new rows at the end, written the same way.

| Date | Session | What was done | Correction | Rule |
|---|---|---|---|---|
| 2026-11-12 | memory | Tests placed apart from their code; a database test called an acceptance test; `#[sqlx::test]`; ignored tests | Tests belong in `mod tests` in the file they test. Using a database does not make a test an acceptance test. Use `test-context`, not `#[sqlx::test]`. Ignored tests are not accepted | Shape; Never weaken |
| 2026-11-12 | memory | `cargo test` | Rust tests run with `nextest` through the mise tasks | Shape |
| 2026-11-12 | memory | Verification tasks named after mechanisms (`test:ui`, `*-auth`) | Verification entry points follow product surfaces. Headless is a mechanism, not a surface | Never weaken |
| 2026-11-18 | 01a1efeb | Changed the user's live system so tests could run | Tests must not require changes to the developer's machine. Such changes make later installation problems harder to debug | Isolation: never change the user's machine |
| 2026-11-18 | 01a1f097 | Shell script started the emulator in the background | A background service that tests need is a mise daemon. A shell script that backgrounds a process has race conditions and needs manual cleanup | Shape: shared services are mise daemons |
| 2026-11-18 | 01a1f097 | Pinned Chrome in several files | A pinned version must be able to follow upstream releases, and a lint must reject a commit in which the copies of the version disagree | Shape: pin gets an hk step |
| 2026-11-18 | 01a1f097 | Browser tests ran on the development database | Tests must not depend on the development database. Each uses an isolated database | Isolation |
| 2026-11-19 | 01a1f097 | Shortened a failing UI journey to get green | The goal is passing tests that verify the application in full. Changing a test to avoid its failure does not meet it | Never weaken |
| 2026-11-19 | 01a1f097 | Stacked fixes on tests that had passed before the session's changes | The tests passed before the session's changes. A long series of fixes points at those changes as the cause | Never weaken: your change is wrong |
| 2026-11-19 | 01a1f097 | Diagnosed UI failures without opening a screenshot | Diagnose a UI failure from its screenshot and screen dump, not from assumption | Diagnose |
| 2026-11-19 | 01a1f097 | Three days lost to `nsh` crate versions behind the `nsh` CLI | The `nsh` dependencies must match the version of the `nsh` command | Diagnose |
| 2026-11-19 | 01a1f57d | Shipped a UI fix without a test | A fix comes with a test that covers it | Shape: bug fix starts with a failing test |
| 2026-11-20 | 01a1f57d | Pushed one-line CI fixes one at a time; wrote scripts without running them | Verify locally before pushing; most single-line follow-up fixes are preventable. A script that has not been run is not finished | Shape: run the task; Run and report |
| 2026-11-21 | 01a1f57d | Intermittent desktop failures treated one test at a time; more memory tried | Intermittent tests are not acceptable. When the failing test changes between runs the cause is shared, so fixing tests one at a time does not converge. More memory did not help | No time: shared cause |
| 2026-11-21 | 01a1f57d | Reported parts of the run as passing | Only a full verification run counts as evidence | Run and report |
| 2026-11-25 | 01a20786 | Said tests passed when the run did not complete | Code that has not been tested is not delivered | Run and report |
| 2026-11-26 | 01a21664 | Reported success while `mise verify` failed | Do not report success for work that has not been run | Run and report |
| 2026-11-27 | 01a21c1d, 01a21e72 | Launched the app and exercised it by hand for evidence | Evidence comes from automated tests and the mise tasks, screenshots included. Manual exercising of the running app is not verification | Run and report: no manual verification |
| 2026-11-27 | memory | `if (!app.shows(…)) await app.hover(…)` in `mobile.test.tsx` | Review finding: the test adapts to a regression instead of failing on it | Never weaken: conditional assertion |
| 2026-11-29 | 01a21e72 | Stopped with tests still failing | Work is not finished while tests fail | Run and report: red means not done |
| 2026-11-29 | 01a22930 | Ran `check`, `format` and `test` separately before commit | `mise verify` is the single verification command. It covers the checks and the suites, so nothing else is run separately | Run and report |
| 2026-11-30 | 01a22930 | Android test raced a stub's response delay; proposed tuning the delay | Timing-dependent test code is a defect. The one exception is a generous upper bound on a UI wait. Hold responses with gates, not delays | No time |
| 2026-11-30 | 01a22930 | Same | Add a lint that detects delays used in place of gates | No time: `no-test-delays` in `hk.pkl` |
| 2026-12-04 | 01a2499b | Replaced the UI library without running verification | Follow the documented verification workflow in every session, and verify a change of this size before reporting it | Run and report |
| 2026-12-05 | 01a2499b | Put test helpers and UI primitives under feature folders | Testing support and UI primitives are not features and do not live in feature folders | Shape: `app/testing/` |
| 2026-12-05 | 01a2499b, 01a22930, 01a25d3b | Ran `format` before `check` | Run `check` first. `check` finds more than `format` can fix, and `format` does not fail on everything `check` rejects | Run and report |
| 2026-12-06 | 01a24c21 | Kept a mock API server for UI tests; proposed a second stand-in server | Tests use the real API. A second server implementation doubles the debugging and gives no assurance about the real one. Use per-run test databases holding the data the tests need | Real services |
| 2026-12-06 | 01a24c21 | Claimed tests could not get a token | Every platform already has a test that performs a real sign-in, so tokens are available to tests | Isolation: real sign-in in run setup |
| 2026-12-06 | 01a24c21 | Only some platforms ran against the real API | Every platform runs every test against the real API | Real services |
| 2026-12-06 | 01a24c21 | Put the refresh check in the shared sign-in, adding 8 s to app start in tests | Test token refresh separately instead of adding its cost to every test | Isolation: a consuming test gets its own sign-in |
| 2026-12-06 | 01a24c21 | Used the development `webui` daemon for tests; branched code on "in tests" | Tests do not use the development `webui` daemon. Code does not distinguish test from non-test operation: there is one configurable API server | Real services: no test path; Isolation |
| 2026-12-06 | 01a24c21 | Proposed driving Chrome by hand for UI sign-in | The test framework already automates the browser, and browser sign-in tests exist. Reuse them | Shape: `real_provider_*` is the exception |
| 2026-12-06 | 01a24c21 | Started and stopped the whole stack per test file; a 30 minute run | Start the stack once per run and test the UI against it. No web server per test | Isolation: stack once per run |
| 2026-12-06 | 01a24c21 | UI tests relied on data earlier tests had changed | A UI test must not depend on state left by other tests | Isolation: `unique()` and `createBot()` |
| 2026-12-06 | 01a24c21 | Ran single suites | Individual test tasks are not run on their own | Run and report |
| 2026-12-06 | 01a24c21 | Did not seed the test database as instructed | The test script seeds the test database, and tests use that data. Everything in the database is data the API produces | Isolation: seed step, API-supported data |
| 2026-12-06 | 01a24c21 | Collected each test file's exit status in a variable and exited with it at the end | A non-zero exit fails the suite directly. Statuses are not collected for later | Shape: failing file ends the task |
| 2026-12-06 | 01a24c21 | Edited every test script and only checked syntax | A changed test script is verified by running it, not by a syntax check | Shape: run the task |
| 2026-12-06 | 01a24c21 | Moved tests between headless and target runs | Real sign-in must be exercised, and its tests are the exception for the one flow a browser completes. Coverage must not go down, and what can run headless runs headless | Never weaken; Shape |
| 2026-12-06 | 01a24c21 | Widened CORS on the API and added an `auth.ts` switch for web tests | Do not widen CORS in a production path for tests. Remove the CORS layer and the `auth.ts` switch | Real services: no test path |
| 2026-12-07 | 01a24e94 | Added a test route function; several `webui` servers and Chrome instances per run | No test route functions and no redundant servers. Mock API servers drift from the real one and are not accepted | Real services; Isolation |
| 2026-12-07 | 01a24f9d | Moved on while `mise verify` failed | Work does not move forward until `mise verify` passes | Run and report |
| 2026-12-07 | 01a25408 | Services needed manual start before tests | Daemons are task dependencies, so `mise verify` passes on a clean checkout of a machine that only has mise installed | Shape: daemons declared on the task |
| 2026-12-07 | 01a25408 | Ran linters and suites piece by piece | Piecemeal verification gives false confidence. Run the full gate | Run and report |
| 2026-12-09 | 01a25408 | Added custom environment variables read by code and tests | Remove environment variables that were invented for the change. Use the established ones | Isolation: no new test configuration |
| 2026-12-09 | 01a25408 | Tests read `PAIRIDAEZA_DATABASE_URL` | The test database must not be the live database | Isolation: `PAIRIDAEZA_TEST_DATABASE_URL` |
| 2026-12-09 | 01a25408 | Ran full verify while one suite was known broken | While the Android suite is being repaired, run that suite alone, because the full run takes about five times longer. A session-scoped exception granted by the user | Run and report: the user names the exception |
| 2026-12-09 | 01a25ce8 | Proposed a manual `dev:web` check after `mise verify` passed | `dev:web` is not used for verification. The automated tests must satisfy all verification, and manual checks are not accepted | Run and report |
| 2026-12-10 | 01a25d3b | Followed a guide's advice to stub the app's network | The network is not stubbed. Stubbing the network is equivalent to mocking a database that exists | Real services |
| 2026-12-10 | 01a25d3b | Test and development shared a connection string | Tests use a different database connection string from development | Isolation |
| 2026-12-10 | 01a25d3b | Planned a scripted model server for run tests | Tests use the real Ollama Cloud model, not a scripted server | Real services |
| 2026-12-10 | 01a25d3b | Wrote run tests on a scripted runtime, then offered mocks as a choice | The requirement for real models and no mocks was already stated and is not an open question. Do not present it as a choice | Real services: never offer a mock |
| 2026-12-10 | 01a25d3b | UI suites shared one database per run | Tests use isolated databases. This was already a stated requirement | Isolation; Open decision 1 |
| 2026-12-10 | 01a25d3b | Scripted runtime never checked against a real run | A scripted runtime that was never recorded from real runs has no evidence that it matches real behaviour | Real services: record once |
| 2026-12-10 | 01a25d3b | Proposed dropping the tests that needed the mock | Coverage is not reduced. Follow the Tin approach: record each test flow once from the real provider and write assertions against the recordings | Real services; Open decision 2 |
| 2026-12-10 | 01a25d3b | Runtime test doubles lived in the engine | The bot runtime's tests are not mocked, and the engine is only the data access the runtime is given. Shared runtime test setup and verifications belong in a `bot-runtime-testsupport` crate | Open decision 3 |
| 2026-12-12 | RoutinesR2 | Pressed a message's actions by rail index (`role:button[React] >> nth=<count before send>`) in a chat where a bot's introduction from the real model arrives at any time and sorts by its own id | A rail index across messages that arrive from a real model races: the count and the order change while the test runs. Select the message itself and look inside it for its actions | Isolation: select the message, not an index |
