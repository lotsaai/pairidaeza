# AGENTS.md - Pairidaeza

Pairidaeza combines an NSH TSX interface with Rust native bindings, a browser server, and a bearer-token API. Authentication uses real Zitadel identities; application documents remain fixture-backed.

## Crate Roles & Boundaries

### Terminology

- **Face**: TSX UI and `app` native bindings present the application; `webui` and `pairidaezad` executables load configuration and serve their respective HTTP interfaces.
- **Browser gateway**: `webui` owns browser login, callbacks, sessions, server-held tokens, and authenticated API forwarding.
- **API**: `pairidaezad` owns bearer-token verification, application operations, and fixture-backed document state.
- **Contracts**: `protocol` owns shared API data types, serialization, schemas, and contract-level validation declarations.
- **Observability**: `telemetry` owns shared provider initialization and shutdown.

| Crate | Role | Dependencies Allowed |
|---|---|---|
| `app` | NSH native bindings and native authentication | NSH/platform and authentication libraries; no server implementation crates |
| `webui` | Browser HTTP server, OAuth, PostgreSQL sessions, asset serving, API forwarding | `protocol`, `telemetry`, HTTP/authentication/storage libraries |
| `pairidaezad` | API HTTP server, JWT validation, request parsing, response mapping, and at startup the infrastructure the engine is built from: the secrets source and key provider its configuration selects, the email transport, the identity provider's issuer (its discovery at startup is only for the JWKS that verifies bearer tokens; the engine discovers UserInfo itself) and the bot runtime the engine runs bots with. It only translates: each handler parses the transport input (JSON, path, query), authenticates the bearer token, calls one engine operation and maps its result or error to HTTP. It holds no product behaviour, state or settings: another interface (RPC, gRPC) wrapping the engine must behave the same. The mock document routes are the one exception, until their removal | `protocol`, `telemetry`, `pairidaezad-engine`, `bot-runtime-rig`, `pairidaeza-cipher`, `pairidaeza-secrets`, `pairidaeza-search`, `email-kit` (its transports), HTTP/authentication libraries |
| `pairidaezad-engine` | Application host of the bot runtime: authorization, persistence, credentials, settings, validation of each request it accepts and every other product operation, so each network interface only translates into it. Eleven services, each built once and owning its own rows: `Tenancy` (users, organizations, spaces, membership, and whose role manages an organization), `Bots` (a space's bot actors), `Transcripts` (each person's chat state and sections, message search, import, resealing and re-indexing), `Credentials` (model connections, sealed per user but for their identity, and the deployment's admins), `Runs` (resealing of task prompts and routine instructions), `KeyManagement` (checking, rotating and rewrapping keyrings), `Accounts` (each person's name, the rule that the name they chose wins over the identity provider's, preferences, trusted sites, API keys, MCP clients, paired computers and phones, and export tokens), `Approvals` (each person's approval mode and rules, in their account or a space's own copy, and their spending limit and payments), `Vault` (each person's vault items, in their account's vault sealed under their keyring or a space's own vault sealed under the space's, with the bots each is limited to, import and resealing) and `Memory` (each space's shared memory documents, sealed under the space's keyring and saved from the revision they were read at, with one-time download tokens and import in one unit of work, and each person's memory provider connection, in their account or a space's own copy, its secrets sealed like a vault value) and `Voice` (each person's connections to speech providers, sealed under their keyring, and each copy of their voice's choices; the engine reaches the providers to check a key, list voices and speech models, and speak) and `Usage` (each person's own model calls, which their runs record as each call ends, added up by space, bot, model, routine and day in their time zone). `Organizations` also emails each invitation through the `Mail` (a transport and sender) its entrypoint builds; `Organizations` and `Spaces` build invitation links on the web address the `Settings` name. No service calls another. `PostgresHost` implements the runtime's host traits over the same rows, sealed and indexed. `Engine<R>` holds the services, the runtime `R` its entrypoint builds over the host, and the deployment's `Settings` (admins, web address, whether computer settings show, the identity provider's issuer as a `UserInfo`). Building it contacts nothing: the first operation that needs UserInfo runs the issuer's OIDC discovery and keeps the endpoint; a failed discovery is that operation's typed error and is tried again at the next use, so key maintenance and imports never contact the identity provider. It asks UserInfo who a bearer token belongs to and turns the claims into a `User` (id `issuer|subject`, the preferred username when there is no name, an email unverified unless the provider says so); records a person on sign-in (`Engine::organizations`, `Engine::workspace`); answers the workspace a person opens with, recording the sign-in and reading everything in one `REPEATABLE READ` unit of work, run again when PostgreSQL refuses it with a serialization failure; holds the model sign-ins in flight in this process's memory (a device-code sign-in's task, a browser sign-in's state and PKCE verifier until the person pastes the redirect address back), stopping their tasks when it stops; on `Engine::start` proves the keys, adds beacon versions and runs the re-index and the run worker until it stops; and reseals, rotates, rewraps and imports memory for the maintenance commands. It runs, in one unit of work, every operation whose effects cross services, and passes bot conversations to the runtime. It holds no rule of conversations or runs | `bot-runtime`, `protocol`, `pairidaezad-storage`, `pairidaeza-cipher`, `pairidaeza-search`, `email-kit` (messages and the transport contract; the entrypoint picks the transport), `validator`, `reqwest` and `openidconnect` (as clients: OIDC discovery, UserInfo claims and provider requests); no HTTP server or JWT libraries; `bot-runtime-rig` and `bot-runtime-testsupport` in tests only |
| `pairidaezad-storage` | PostgreSQL pool, the kms-aead-keyring store on the `kms_keyrings` table, SQLx migrations, sqlc-generated queries | PostgreSQL libraries, `kms-aead-keyring`; no other workspace crates |
| `bot-runtime` | Bot domain and runtime contract (ADR-001): `Bot`, conversation, thread and message types, the run state machine, each thread's events, `Runtime` (what the application calls), and the traits a host implements to give a runtime its data, settings and access checks (`Host`, `Session`, `Work` and the store traits). Uses `protocol`'s type for every value `protocol` defines (run statuses, run triggers, message roles, blocks, definitions), never a copy, and holds a local type only for what the wire must not carry. Storage spellings live in the host. No behaviour, Rig or authorization | `protocol`; no other workspace crates |
| `bot-runtime-rig` | `RigRuntime<H>`: the runtime over a host `H`. Every rule of bot conversations and runs (what a message starts, questions and answers, reactions, stop, clear, retry, groups, a bot's introduction, routines with their schedule, limit and failure pause), the workers that fire due routines and claim and run due runs under a lease, the followers of a chat's events and a space's activity, the model turn on Rig's agent: a run's request as Rig's messages and system prompt, `ask_user` as a Rig tool, fallback to the next model, a failure read from Rig's error report, and sign-ins to subscription providers (ChatGPT and Copilot by device code through Rig's authenticators; ChatGPT and Claude Pro/Max by pasted redirect address, ported from oh-my-pi), whose signed-in models a run calls through Rig's `SignedInModel` over the sign-in the host keeps: Claude's through an HTTP client that rewrites Rig's Anthropic requests as Claude Code sends them, ChatGPT's with the Codex client version. No Rig type appears in its public items | `bot-runtime`, `protocol`, `rig-core`, `rig-agent`, `oauth2` (authorize pages and PKCE), `url`, `http`, `sha2` and `base64` (the billing suffix, JWT claims, the sign-in state), `xxhash-rust` (the billing checksum); no other workspace crates; `bot-runtime-testsupport` in tests only |
| `bot-runtime-testsupport` | Test support for hosts of the runtime: `Recorded` (a model flow recorded once from the configured provider with `rig-cassette`, replayed by every test run), `Workbench` (what a host's tests implement over isolated data) and `Verifications` (the checks a host runs to prove the runtime works over its data). Its recordings are in `fixtures/flows` | `bot-runtime`, `bot-runtime-rig`, `protocol`, `rig-cassette`; no other workspace crates |
| `pairidaeza-secrets` | `Secrets`: a `secret-vault` source of named secrets (`memory_secrets` for secrets the entrypoint holds, for development and tests; `vault_secrets` for Vault or OpenBao KV v2). `Keys`: the kms-aead provider that wraps and unwraps data keys (the local KMS under master key versions read from a secrets source, or OpenBao Transit). Reads no process environment or files | `kms-aead`, `secret-vault`; no other workspace crates |
| `pairidaeza-cipher` | `ContentCipher`: one kms-aead-keyring keyring per space and per user, created on its first sealed value, and the sealing of stored values with AES-256-GCM-SIV under the keyring's active key version, bound by authenticated data to field, row and owner. Computes beacons (64-bit HMAC-SHA256 blind-index tokens) under the keyring's beacon key version. Rotates, rewraps and reseals; deleting a keyring's record makes its values unreadable. Stores nothing itself; the caller passes the keyring store | `pairidaeza-secrets`, `kms-aead`, `kms-aead-keyring`; no other workspace crates |
| `pairidaeza-search` | `TextAnalyzer`: words, Snowball stems and Japanese and Korean base forms (charabia, plus lindera with its embedded IPADIC and ko-dic). `SearchIndex`: a space's search tokens as beacons in `messages.search_tokens`, candidate lookup by beacon probes, and BM25 ranking of the decrypted candidates | `pairidaeza-cipher`, `pairidaezad-storage`, `charabia`, `lindera`, `snowball_stemmers_rs`; no other workspace crates |
| `protocol` | Shared API contracts and schemas | Serialization, schema, and validation libraries; no other workspace crates |
| `telemetry` | Shared tracing, metrics, logs, and shutdown | Observability libraries; no other workspace crates |
| `api-acceptance` | Binary that sends the requests the app's journeys send to a running API (and the browser server's sign-out to `webui`) and checks the answers; `--record` writes the exchanges, event streams included, to `app/testing/recordings` for the browser UI tests to replay. Scenarios that need the test seed run only with `--seeded` | `protocol`, HTTP client libraries; no other workspace crates |

### Dependency Rules (STRICT)

1. **Faces use API contracts, not server internals.** TSX and `app` call HTTP/native interfaces; they must not depend on `webui` or `pairidaezad` implementations.
2. **Browser and API servers remain independent.** `webui` and `pairidaezad` must not depend on each other as Rust crates. Forward browser API requests over HTTP using shared `protocol` contracts.
3. **Contracts have no upward dependencies.** `protocol` must not import `app`, `webui`, `pairidaezad`, or `telemetry`, load configuration, connect to storage, or implement authentication flows.
4. **Observability has no upward dependencies.** `telemetry` must not import application contracts, UI, or server crates. Entrypoints initialize and shut down its providers.
5. **Browser sessions belong to `webui`.** Do not move browser cookies, token refresh, callback handling, or the PostgreSQL session store into `pairidaezad` or `protocol`.
6. **API authorization belongs to `pairidaezad`.** Browser authentication does not replace API bearer verification. Native clients must not need a browser-session record to call the API.
7. **Native authentication belongs to `app`.** Native clients use the system browser and platform callback handling; do not route native login through browser cookie sessions.
8. **Storage integrations remain distinct.** Application SQL belongs under `crates/pairidaezad-storage/postgres/`; browser-session persistence belongs to `webui`. Do not convert the session store to application sqlc queries.

Hakari integration is deferred. Do not add a workspace-hack crate or change mise tasks as part of documentation maintenance.

## Non-negotiable Rules

### No Optionality / No Fallbacks

- **Never introduce optionality to "make it pass/work".** Do not add silent defaults, degrade required behavior to `Option`, return early with `Ok(())`, swallow errors, or otherwise mask missing configuration/state.
- **Never weaken tests to go green.** Do not "skip" by returning success early, loosen assertions, add broad retries/timeouts, or ignore errors unless explicitly instructed.
- **Never add gating/ignores without explicit instruction.** No `#[ignore]`, feature flags, env-var gates, or conditional compilation to hide failing tests or behavior changes unless the user explicitly asks for it.

### No Panics in Production Code

- **A panic is a programmer error.** Forbidden in any non-test path: `panic!`, `unreachable!`, `todo!`, `unimplemented!`, `assert!*`, `.unwrap()`, `.expect()`, indexing/slicing that can go out of bounds or split a char boundary (use `get`/`get_mut`), arithmetic that can overflow or divide by zero (use `checked_*`/`saturating_*`).
- **Instead**: return `Result` with a typed error. The dangerous `.expect()` is the one justified by an invariant enforced somewhere else — a comment, not a guarantee. If an invariant is real, encode it in a type. If it cannot be encoded, handle the failure.
- **Narrow exceptions**: test code, benchmarks, build scripts, `examples/`; poisoned-lock recovery via `.unwrap_or_else(PoisonError::into_inner)`; `const` evaluation that fails at compile time. Anything else: ask first.

### Terminology

Use standard software engineering vocabulary. Architectural metaphors are banned: never write "load-bearing", "spine", "seam", "pillar", "streak", or similar. Say the technical thing directly: "X is required by Y", "Z depends on W", "the boundary between A and B", "integration point", "failure mode".

Banned domain vocabulary with required replacements: "birth"/"born" → "join"/"membership".

### Client State

- **Signals only.** Client state lives in signals and changes by setting them directly. A write sets the signals it changes and sends its typed request; what follows it is code after the `await` in the same function; retry calls the function again.
- **Forbidden**: reducers, `apply(state | event) => …` dispatchers, op ledgers or queues, replicas, follow-up registries keyed by kind strings, and rebuilding a whole collection to change one item.
- The server owns persistence and derived data through typed endpoints.
- **No import-time effects.** Loading a module does nothing: no top-level `effect(...)`, registrations, subscriptions or timers. Effects start from the component or function that needs them and stop with it.

### Code Exploration Tools

Use the codebase-memory MCP tools and `ast_grep` / `ast_edit` for every file type. Never use `grep`, `rg`, `ls`, `find`, `fd`, `glob`, `sed` or `cat`. Every subagent brief states this and the Client State rules at the top.

### Mise Environment

If a mise task fails because a required environment variable is missing, stop that task and report the variable name. Never read or open secret files, including fnox configuration, or look for secret values through mise, fnox, or another route. Tool declarations, task scripts, and lockfile failures can be investigated without accessing secrets.

### Linting & Code Quality

- **Fix, Don't Suppress**: address all lint errors and warnings by fixing the code.
- **No `allow` Attributes**: **NEVER** use `#![allow(...)]` or `#[allow(...)]` to suppress warnings.
- **Strict Mode**: the project compiles with `-D warnings`. If it doesn't compile cleanly, it's broken.
- **Read the Tool's Output, Not the Wrapper's Exit Code**: `mise format` runs a report pass then a `--fix` pass; the aggregate exit reflects the fix pass and can mask report-pass findings `--fix` cannot resolve. A zero exit does **not** mean clean — read each step.

### Project Constraints

- Prefer TSX/TS. Do not edit `Cargo.toml` or `src/lib.rs` unless asked.
- Use codebase-memory graph tools, `ast_grep` and `ast_edit` before `grep`, `find` or `ls`. Verify indexed evidence against current source when coverage is stale or incomplete.
- Keep real authentication and profiles separate from mocked application data. Do not replace fixtures with an empty production-data implementation or mock authentication to simplify UI work.
- Use standard OAuth/OIDC libraries, including `oauth2`, rather than hand-written protocol types or flows. Do not introduce Limes, SQLite storage, or UUID v4.
- Authentication failures shown to users use one generic message. Do not expose tokens, credentials, HTTP status codes, or failure-stage details in that message.
- Use current stable dependencies. Do not downgrade to copy a reference project's versions.
- Preserve user deletions. Do not restore rejected code or introduce compatibility aliases without instruction.

## NSH docs are required reading

Do not write NSH code from memory or by analogy with React, React Native or CSS.

- Index: https://nsh.dev/llms.txt
- Full docs: https://nsh.dev/llms-full.txt. Read the relevant sections before writing or changing UI, and whenever unsure an API, element or module exists.
- Design Guides: skill `nsh-design-guides` (`references/design-guides.md`). Read in full before any visible UI change.
- Coding Guides: `.agents/skills/nsh/references/coding-guides.md`.
- Exact APIs: `.nsh/types` (generated by the NSH check step in `mise check`).
- The site follows the latest release. Verify examples against `.nsh/types` for the installed `nsh` version.
- Do not edit generated `.nsh/` files. Build output belongs in `target/`.

## Data Flow & Validation Strategy

> **CRITICAL: Validate ONCE. Do not repeat validation logic across layers.**

### Faces and transport adapters

- **Responsibility**: parse HTTP payloads, callbacks, UI input, and configuration into typed values; render responses and safe errors.
- **Validation**: reject malformed transport input (JSON, path and query that do not parse). UI feedback is not a substitute for server-side authorization or semantic validation.
- **Normalization**: perform transport-specific conversion once at ingress; preserve identifiers and provider-issued claims.
- **Forbidden**: business validation copied into TSX, browser forwarding, native bindings, and API handlers independently. API handlers never call a `protocol` request's `validate()` or `normalize()`: the engine operation that accepts the request does.

### Authentication boundaries

- **Responsibility**: `webui` verifies browser OAuth transactions and manages sessions; `app` verifies native OAuth transactions; `pairidaezad` verifies API bearer tokens and authorizes application operations.
- **Validation**: retain PKCE, state, nonce, issuer, audience, signature, expiry, and identity checks required by each protocol boundary. Each independently exposed service authenticates its own incoming credentials.
- **Normalization**: carry verified identity as typed claims; qualify ownership by issuer and subject.
- **Forbidden**: treating an unverified decoded token, UI state, or browser session identifier as an authenticated API identity.

### Contracts and application operations

- **Responsibility**: `protocol` declares shared shapes and contract constraints; `pairidaezad-engine` enforces them and application semantics at the operation boundary, so every interface over the engine validates the same way.
- **Validation**: each engine operation that accepts a `protocol` request normalizes and validates it first (`normalize()`, then `validate()`; a failure is `Error::Invalid`, which `pairidaezad` answers as 400 "Invalid request"), then checks ownership, supported document namespace, and revision preconditions once before mutation. Shared types do not authorize a request by themselves.
- **Normalization**: construct the accepted typed operation once, then pass it downstream.
- **Forbidden**: repeating the same semantic checks in helpers or storage, or bypassing authorization because deserialization succeeded.

### Storage and fixtures

- **Responsibility**: persist browser sessions or application state and preserve data integrity.
- **Validation**: storage receives already validated operations; database constraints remain integrity safeguards, not a second business-validation implementation.
- **Normalization**: serialize and deserialize through established adapters only.
- **Forbidden**: authentication, environment loading, or duplicated business validation in query/session-store code. Never edit generated SQL bindings by hand.

## Configuration

- Entrypoints own file/environment loading and pass typed settings into their services. `pairidaezad::Config` loads API settings from `pairidaeza/backend.toml`; `webui` loads browser settings from `pairidaeza/webui.toml` in the user config directory, using the existing `confique` pattern and environment bindings.
- `protocol` and downstream operation/storage helpers must not read process environment or configuration files. `telemetry` may consume standard `OTEL_*` and logging environment settings through its observability libraries.
- Native authentication configuration is supplied through the existing mise build and NSH bindings. Never embed secrets into TSX or native application assets.
- Browser sign-in uses `PAIRIDAEZA_AUTH__CLIENT_ID` and the registered `PAIRIDAEZA_AUTH__REDIRECT_URI`. Native sign-in uses `PAIRIDAEZA_AUTH__NATIVE_CLIENT_ID` and `ai.lotsa.pairidaeza:/auth`. Both registrations must issue JWT access tokens from `PAIRIDAEZA_AUTH__ISSUER` for the project audience in `PAIRIDAEZA_AUTH__PROJECT_ID`.
- Stored message content is sealed under per-space data keys that a key provider wraps. `PAIRIDAEZA_SECRETS__PROVIDER` selects where `pairidaezad` reads secrets: `vault` (Vault or OpenBao KV v2, addressed by `BAO_ADDR` and `BAO_TOKEN`; a secret named `master-key` is `<PAIRIDAEZA_SECRETS__VAULT_PREFIX>/master-key` under `<PAIRIDAEZA_SECRETS__VAULT_MOUNT>`, an `oct` JSON Web Key with `kty` and `k`) or `env` (comma-separated `name:value` pairs in `PAIRIDAEZA_SECRETS__ENV_SECRETS`, a master key's value its 32 bytes as standard base64, for development and tests). The secrets provider has no default, and `pairidaezad` refuses to start without it. `PAIRIDAEZA_KEYS__PROVIDER` selects the key provider (default `local`): `local` wraps under the master key versions `PAIRIDAEZA_KEYS__MASTER_KEYS` lists as `version:secret` pairs (default `1:master-key`) with the KEK id `PAIRIDAEZA_KEYS__KEK_ID` (default `pairidaeza`), the highest version wrapping new data keys; `transit` uses the Transit key `PAIRIDAEZA_KEYS__TRANSIT_KEY` (default `pairidaeza-keys`) at `PAIRIDAEZA_KEYS__TRANSIT_MOUNT`. A space's keyring stays with the master key that wrapped it. `pairidaezad` refuses to start when a stored keyring is wrapped by another master key or its active data key does not unwrap.
- `pairidaezad` sends email (organization invitations) through email-rs's `email-kit`, on the transport `PAIRIDAEZA_EMAIL__TRANSPORT` names, which has no default: `smtp` (the server in `PAIRIDAEZA_EMAIL__SMTP_URL`, an `smtp://` or `smtps://` URL with its credentials and TLS mode) or `resend` (`PAIRIDAEZA_EMAIL__RESEND_API_KEY`). `PAIRIDAEZA_EMAIL__FROM` is the sender. `pairidaezad` refuses to start without them.
- Do not introduce a CLI parser just for consistency. If adding CLI options, parse with `clap` at the owning entrypoint and pass typed settings downstream. Add subcommands for related operations rather than proliferating binaries; the existing browser and API services remain separate processes.
- Reuse `.mise/tasks/` and existing daemon dependency declarations. Do not manually duplicate builds, asset packaging, or server instances.

## Coding Standards

- **Error Handling**:
  - Each crate that defines a local error boundary must expose exactly one `Error` type and one `Result<T>` alias at the crate root (`lib.rs` or the binary root).
  - Do **not** define module-local `Result` aliases or duplicate error enums in child modules.
  - Child modules must import the crate-root `Error` and `Result`.
  - Libraries use `thiserror`; `main`/faces use `eyre`/`color-eyre` at the edge only.
  - `#[from]` for transparent conversions, `#[source]` for contextual variants. Variants carry typed context from the boundary that knows the entity. No stringly wrappers (`Other(String)` and kin fail review); never `to_string()` a source.
  - Preserve `webui`'s typed generic session-store error and result parameters. Foreign-library errors and vendored JWT errors are distinct external boundaries, not permission to add parallel application error enums. Do not invent a local error type for infallible contract declarations.
- **Builders**: use `typed-builder` for non-trivial request/configuration types. No long constructor arg lists.
- **Simplicity**: boring over clever; deletion over addition.
- **Naming**: `UpperCamelCase` types and variants, `snake_case` fns/modules/variables, `SCREAMING_SNAKE_CASE` consts. Preserve registered callback URIs, protocol field names, and the exact package name in `nsh.json`; do not guess spellings.
- **Exports**: keep modules private and expose named public items through explicit re-exports. Do not add `pub mod` or glob re-exports. A crate's `lib.rs` holds only module declarations, re-exports and crate docs: no logic.
- **Newtypes**: identifier and text newtypes expose their inner value through `AsRef<Uuid>` / `AsRef<str>` (with `Display`), not ad hoc `as_uuid` / `as_str` methods.
- **State machines**: encode states so the compiler rejects illegal transitions (a type per state, transitions as methods that consume one state and return the next). No status enum checked against a runtime transition table.
- **Testing**: follow adjacent Rust unit-test modules and existing integration tests. Tests run against the real services the app uses: the database (isolated PostgreSQL `test-context` fixtures), the API, the secrets store and the model provider. Never stub, mock or fake the network, the database or a provider when the real one exists. The exception: no test or agent contacts a subscription provider (Claude, ChatGPT or Copilot sign-in and model endpoints); their sign-ins are tested only up to the point the server would call them. The browser session store retains its separate integration pattern. UI tests use the NSH harness, which owns windows and cleanup, against the real API. Do not add bespoke test tasks, ignored tests, or custom app launchers. Read the `write-tests` skill (`.agents/skills/write-tests/SKILL.md`) before writing, changing, running or diagnosing a test, and record every test correction there in the turn it is made.

These are change/review requirements, not a claim that every existing module already complies. Do not perform unrelated migrations while implementing a scoped request.

## Development Workflow (Mise)

**ALWAYS** use `mise` tasks for development. Only run direct toolchain commands if no `mise` wrapper exists.

Run `mise install` after changing the project's tool configuration.

**NEVER** run "targeted" tests, the cost is not the test it's the compilation of the modules.
**NEVER** run `cargo test`, it is not a win, it has the opposite outcome.

| Task | Description |
|---|---|
| `mise format` | Run HK's fix steps. Fixes some `mise check` failures, not all, and does not run every check. Never a substitute for `mise check`. |
| `mise verify` | Run HK checks and the host's verification suites through `check` and `test`. |
| `mise test` | Run Rust, desktop, browser, and Android verification on Linux; Rust, desktop, and iOS on macOS; Rust and desktop on Windows using native PowerShell. |
| `mise run test:mobile` | Run Android verification on Linux or iOS verification on macOS. |
| `mise run test:desktop` | Run host desktop UI and native sign-in checks, plus non-rendered model and binding tests. |
| `mise run test:web` | Run browser UI journeys and the real-provider native auth regression. |
| `mise run test:android` / `mise run test:ios` | Run native sign-in initiation, account, API, and touch UI checks on the selected mobile target. |
| `mise run test:rust` | Run workspace Rust tests with nextest. |
| `mise run --force test` | Force a fresh full test run (bypass cache). |
| `mise run record:model-flows` | Record the bot runtime's model flows again from the test model `mise.toml` names. It contacts the provider. Every other run replays `crates/bot-runtime-rig/fixtures/flows` and `crates/bot-runtime-testsupport/fixtures/flows` and needs no model key. |
| `mise run record:api` | Start a fresh test API and `webui`, sign in and seed them, then run every acceptance scenario against the test model and replace the committed recordings in `app/testing/recordings` with the new ones, the test user's identity replaced, once every scenario passed. Run it after changing what the recordings depend on; `mise check` names it when they are stale. |
| `mise check` | Run hk checks, including NSH checking. The gate: passing `mise format` does not imply passing `mise check`. |
| `mise build` | Run the tests, then build release `pairidaezad` and `webui` in `target/release/`. |
| `mise run dev:desktop` | Run the packaged desktop app in the foreground. |
| `mise run dev:ios` / `mise run dev:android` | Run the app on an iOS simulator or an Android device or emulator. |
| `mise run dev:web` | Run the app in the browser with hot reload on `http://127.0.0.1:17811/`: the `webui` daemon answers `/auth` and `/api` and sends every other path, the live-update WebSocket included, to the NSH dev server on 17815. |

### Run the app and services

- For a browser run, use `mise run dev:web`, then open `http://127.0.0.1:17811/`, the registered callback's origin. It starts or reuses the `webui` daemon there and runs the NSH dev server on 17815: `webui` answers `/auth`, forwards `/api` to the `api` daemon on 17810 (starting or reusing it) and sends every other path to the dev server (`PAIRIDAEZA_WEB_DEV_SERVER`, set only by `dev:webui`). Elsewhere `webui` serves the packaged app from `PAIRIDAEZA_WEB_DIST`. Both daemons expose `/healthz`. Inspect their logs with `mise daemons logs api webui`.
- The API and browser sessions need PostgreSQL. It runs as the `postgres` daemon, a TimescaleDB container on 5432 whose data lives in the `pairidaeza_pgdata` volume. Tasks set it up themselves: `database:prepare` starts the daemon, creates `PAIRIDAEZA_DATABASE_URL`'s database (`pairidaeza_dev` by default) and applies the migrations, and is safe to repeat. `dev:api` and `dev:webui` depend on it. Tests never use the development database: they connect through `PAIRIDAEZA_TEST_DATABASE_URL` (the server's `postgres` maintenance database) only to create and drop databases of their own; `test:rust` and the UI test tasks declare the daemon. Docker or Podman must be running. `webui` creates its session tables at startup. Fixture application data needs no seed.
- The secrets provider uses the `openbao` daemon: a dev-mode container on 8200, in memory, with `BAO_ADDR` and `BAO_TOKEN` set in `mise.toml`. `secrets:prepare` starts it, makes sure KV v2 is mounted at `secret/` and creates the development master key at `secret/pairidaeza/master-key`; it is safe to repeat. `dev:api` and `test:rust` depend on it.
- Email goes to the `mailpit` daemon in development and tests: SMTP on 1025, its web UI and API on 8025 (`PAIRIDAEZA_TEST_MAILPIT_URL`), the messages in memory. The `api` daemon, `test:rust`, `record:api` and the UI test tasks depend on it, and tests read what the API sent from its API.
- Desktop and mobile launch tasks start or reuse `api`. Desktop packages the app when its inputs change. Use `mise watch dev:desktop` to relaunch after edits, but finish any sign-in first: restarting loses the pending authentication transaction. Close other Pairidaeza instances before testing the shared native callback. The macOS launch task registers the packaged app with Launch Services. Linux requires `xdg-mime` on `PATH`.
- Start an iOS simulator before running an iOS task. Connect an Android target before running `mise run dev:android`. Both Android tasks set up `adb reverse` for a loopback API URL.
- On Linux, `mise test:android` starts or reuses the `android-emulator` daemon. The daemon boots a checkout-local API 35 virtual device and uses a dedicated ADB server so NSH does not select an attached phone. Run `mise install` to provision the SDK and image. The emulator requires KVM access. Stop it and its ADB server with `mise daemons stop android-emulator android-adb`.
- To deploy the browser server, run the release `webui` with `PAIRIDAEZA_WEB_DIST` set to the `dist:web` assets directory. Build for the deployment host. The API runs separately.
- For local telemetry collection, the mise defaults send OTLP over HTTP/protobuf to `http://127.0.0.1:4318`. Run a collector there or configure the endpoint and protocol with `OTEL_EXPORTER_OTLP_ENDPOINT` and `OTEL_EXPORTER_OTLP_PROTOCOL`.

### Verification prerequisites

- Keep `test` and `test:mobile` as platform-aware scripts, not dependency lists. Run selected suites sequentially because NSH targets share build output. Attempt every selected suite and return failure if any suite fails. Windows verification uses native PowerShell.
- On Linux, `test:desktop` runs the rendered suites under `xvfb-run` with `WAYLAND_DISPLAY` unset and `GDK_BACKEND=x11`, so test windows open on a virtual X display instead of the desktop session. Install Xvfb (`xvfb-run`) on the host.
- `test:web` uses the managed `webdriver` daemon. It needs the PostgreSQL setup above and the Chrome for Testing pair from `mise install` on Linux x64. NSH drives Chrome directly. The real-provider login test uses ChromeDriver on port 17812. The Zitadel test account must allow password sign-in without an interactive second factor. The task requests `TEST_USER`, `TEST_USER_EMAIL`, `TEST_PASSWORD` and the test model's key through mise. NSH arguments like `--trace` apply to UI journeys, not nextest.
- Check for a new stable Chrome release with `mise lock --bump --dry-run --json --platform linux-x64 http:chrome-for-testing http:chromedriver-for-testing`. Omit `--dry-run --json` to update both lock entries, then run `mise install` and restart any running `webdriver` daemon. HK's `chrome-lock` lint rejects missing or mismatched lock entries. Run it through `mise check`.
- The UI test tasks source `.mise/lib/test-api.sh` and start one stack per run: one `pairidaezad` on port 17820 with a fresh PostgreSQL database, removed on exit. No other server is started or used, and `PAIRIDAEZA_API_URL` points the app and the sign-in test at that API. Each run signs `TEST_USER` in twice through the native flow (`real_provider_native_finish_and_bootstrap`, so ChromeDriver must run): a refresh replaces the access token, so the refresh test gets an expired copy of its own sign-in and every other test shares the other. The sign-in's workspace load records the test user, then `.mise/lib/seed-test-api.sql` adds the workspace fixture's bots, with the fixture's ids, which tests only read, and one bot with fixed ids for each test that changes data, which no other test opens, and the test user's main model is saved through the API: the test model `mise.toml` names (`PAIRIDAEZA_TEST_MODEL_PROVIDER`, `PAIRIDAEZA_TEST_MODEL_BASE_URL`, `PAIRIDAEZA_TEST_MODEL`, with its key in the variable `PAIRIDAEZA_TEST_MODEL_KEY_VAR` names), so the bots answer with a real model. Test files read the tokens from `PAIRIDAEZA_TEST_TOKENS` and `PAIRIDAEZA_TEST_EXPIRED_TOKENS` (`app/testing/test-app.ts`). `test:web` also starts the run's own `webui` and signs `TEST_USER` in twice through it (`real_provider_web_session`). Its browser UI tests answer the app's requests from the committed recordings in `app/testing/recordings`, which only `mise run record:api` writes (`record_api`): every scenario sends the requests one browser UI test's app sends to a fresh API with the test model, and its sign-out goes to that run's `webui` on `PAIRIDAEZA_TEST_SIGN_OUT_WEB_SESSION` (logout destroys that session). Each test passes its scenario's `*.recording.json` to `open` (`app/testing/replay.ts`): writes must match the recording's in order (method, path and body, with the ids the app makes in place of the recorded ones), a GET the recording cannot answer fails, every recorded write must be sent by the end of the test file, and a missing recording fails the test file's bundle. `mise check` (`mise run recordings:check`) fails when the files the recordings depend on changed since they were recorded, or a recording is replayed by no UI test. A change to what a journey sends changes its scenario in `crates/api-acceptance/src/scenarios/`, then `record:api`.
- Native sign-in tests that record an outgoing URL prove initiation, not that the OS opened a browser or delivered a callback. Verify callback delivery separately in the packaged app. Non-rendered tests do not prove native layout or system navigation.
- CI provisions runner prerequisites and calls `mise verify`. Do not duplicate HK, builds, or suite selection in workflow YAML. Reuse the Compose database and SQLx rather than installing another PostgreSQL. Use unversioned hosted runner labels. Leave CI changes local for review until the user explicitly authorises publishing.

### Regenerate application SQL bindings

Keep queries in `crates/pairidaezad-storage/postgres/queries/` and SQLx migrations in `crates/pairidaezad-storage/postgres/migrations/`. Create migrations with `mise run migration:add <description>`. After changing either, run `mise run generate:sql:pairidaezad-storage`. `sqlc.json` configures the Rust generator for `deadpool-postgres`. Keep browser-session migrations and persistence separate.

**IMPORTANT**: After changes, run `mise verify`. It covers every check and test suite (`check` and `test`); do not run `mise check` or `mise run --force test` separately. If it fails on lint or formatting, `mise format` may auto-fix some of it; fix the rest by hand and rerun `mise verify`. A clean `mise format` is never verification.

For UI changes, complete the NSH check/build/test/run loop using the existing mise tasks, read build warnings, and inspect the actual rendered result. Do not invoke `nsh` directly or use `mise exec --` to bypass tasks. Never select Cargo packages with `-p`; retain workspace-wide feature resolution. Do not reconfigure desktop development as a daemon.

## Agent Guidelines

- Do not import server implementations into `app` or TSX.
- Do not make `webui` and `pairidaezad` depend on one another as Rust crates.
- Do not add application, server, storage, or environment dependencies to `protocol`.
- Do not make `telemetry` depend on application crates.
- Do not move browser sessions or browser token management into the API or contracts.
- Do not replace API bearer verification with browser-session trust.
- Do not make native login depend on browser cookies.
- Do not merge application SQL generation and browser-session storage.
- Read current source and required NSH docs before editing. Reuse existing patterns and report evidence, not assumed behavior.
- Keep changes scoped; migrate affected callers, contracts, tests, and documentation together.
- Preserve security checks, typed error sources, and user-visible accessibility.
- **When adding an API operation**: define its shared contract in `protocol`, authenticate and authorize at the API boundary, and update the OpenAPI description and affected clients.
- **When adding UI/native behavior**: prefer TSX; use `app` only for required platform bindings, verify generated declarations, and exercise the real surface through NSH tooling.
- **When adding SQL**: place application queries/migrations under `crates/pairidaezad-storage/postgres/`, regenerate using the existing `generate:sql:pairidaezad-storage` task, and retain isolated database tests.
- **When adding a crate or entrypoint**: establish its dependency direction and error boundary first, update this table, and reuse existing mise conventions. Do not add hakari integration without instruction.

## Code Review Rules

Review the diff and the callers needed to establish impact. Report introduced or newly reachable problems at the changed line. Name the affected caller or user, the condition that triggers the problem, and the smallest safe repair. Do not report unrelated debt, duplicate CI findings, or claim checks passed without evidence.

### Architecture

- Flag changes that give one module unrelated reasons to change or scatter one invariant across several owners. Keep feature logic in its owning feature. Import other features through their `index.ts`, not their internals. Shared code must have a clear owner and a current reason to exist. Do not replace direct calls with indirection that solves no present problem.
- Keep browser sessions and token handling in `webui`, native sign-in in `app`, and independent bearer verification in `pairidaezad`. `app` and TSX use contracts, not server implementations. Parse external data at ingress and enforce semantic rules in the owning operation. Independent authentication at each ingress is intentional.

### Correctness and integration

- Flag changes to registered callbacks, wire names, required fields, or response semantics when they break an existing consumer. Trace affected callers. Keep `protocol`, OpenAPI, generated native types, and affected clients in agreement. Regenerate bindings from the owning source. Do not edit `.nsh/` or generated SQL by hand.
- Flag production panic paths, lost typed error causes, detached work that outlives its owner, and silent success or optionality that hides required work. Apply documented exceptions. Distinguish real domain absence from hidden failure.
- Use concrete TypeScript contracts in place of duplicate wire shapes, unchecked assertions, or broad `any`, `unknown`, or generic JSON types. Use discriminated unions for distinct states and branded types where mixing validated identifiers would be a bug.
- NSH components run once. Flag one-time captures of live values, duplicate writable state, stale results, and recycled list cells holding item state. Check APIs against installed `.nsh/types`, not React or DOM conventions. Use styled app controls over semantic NSH elements. Preserve keyboard access, focus restoration, accessible names, touch operability, and readable states in both appearances. Use theme tokens for presentation. User-selected colours remain data.

### Tests and evidence

- For changed behaviour, check whether a test can fail on the user-visible regression. Flag weakened assertions, mocks that replace real authentication or API behaviour, or missing evidence for consequential error paths. Follow existing `mise` tasks. For visible NSH changes, headless tests do not establish appearance or platform focus behaviour.

### Data flow

- Trace changed data from source through filtering, paging, and transformations to its first actual owner. Flag required filtering after pagination when it changes results, unbounded buffering before that owner, and changes that discard cancellation or backpressure.
- Flag N+1 external I/O, repeated parsing or serialization, avoidable large copies, and contention when the workload makes the cost material. Bounded pages, intentional materialisation at the owner, and justified shared handles are valid. Do not demand streaming or a rewrite when it would not change correctness or resource use.

## Before Committing Checklist

- [ ] `mise verify` passes
- [ ] **No `allow` attributes**: all lint warnings fixed, not suppressed
- [ ] No `.unwrap()` or `.expect()` in production paths
- [ ] **Error boundary**: one `Error` + `Result` at root per boundary crate, children import from root, `eyre` only at the edge
- [ ] Dependency directions match the crate table; no server implementation imports in UI/contracts/telemetry
- [ ] Browser sessions, native authentication, and API bearer verification retain their separate responsibilities
- [ ] Semantic validation occurs once per operation boundary; ownership and revision checks remain enforced
- [ ] NSH docs and installed generated APIs checked for UI changes; actual rendered result inspected
- [ ] Generated SQL, affected contracts/callers, and documentation updated when relevant; no generated NSH files edited
- [ ] All public items have doc comments; no debug `println!` or `dbg!`
- [ ] No hardcoded credentials; no spec ids in code comments or error strings
- [ ] Banned vocabulary absent (`seam`, `spine`, `streak`, `pillar`, `load-bearing`, `birth`, `born`)
