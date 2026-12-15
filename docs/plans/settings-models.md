# Settings backends: models

The Models page reads the mock `models` document (`crates/pairidaezad/fixtures/models.json`). Part of it is already real: the bootstrap overlays the caller's stored connections and role choices onto the document (`overlay_models`, `crates/pairidaezad/src/workspace.rs:105-127`). This plan moves the rest to the server and deletes the `models` document.

Status, 2026-12-14: decisions below; M1, M2 (device code), M2a (Claude Pro/Max) and M2b (ChatGPT by pasted redirect URL) implemented, uncommitted; M2a and M2b wait for the operator's live checks.

## How the reference stores model connections

From `packages/db/prisma/schema.prisma` and `apps/api/src/models/model-credentials.ts`:

- **A connection is a person's, not a space's.** `UserModelCredential` (`schema.prisma:1241-1260`): user, provider, label, `supportsImages`, and a `secretId` pointing at a `Secret` row holding the ciphertext. Labels are unique per user (`nextConnectionLabel`); a new key or sign-in keeps the label (`model-credentials.ts:294-301`).
- **Everything about the connection except its identity is inside the sealed secret** (`packages/adapters/src/models/model-secret.ts:73-114`): a tagged union of `api_key` (key, max tokens, account/gateway/project/region ids, per-model settings), `oauth` (the OAuth credential, or `reconnectRequired`), `openai_compatible` (base URL, API protocol, headers, optional key, enabled and vision model ids, context window, the server's listed model details) and `cli`.
- **Which model runs is separate from the connection.** `UserModelRoleChoice` (`schema.prisma:3715-3732`): per user, role and position (0 runs, the rest are backups in order), provider, model, thinking level, credential. `UserModelPreference` (`:3734-3746`) remembers each connection's own last model and thinking level.
- **A space can replace the account's models.** `SpaceSettingOverride` (`:3701-3713`, setting `models`) plus `SpaceModelRoleChoice` and `SpaceModelPreference`, both per space member, with the credential still the member's own.
- **A bot may prefer a connection** (`Bot.modelCredentialId`, `:1384-1386`), used only when the member running it owns that connection.
- **Organization and deployment connections are separate tables**: `OrganizationModelConnection` (`:755-769`, an org-wide key with its model) and `DeploymentSettings` (`:1158-1179`, the deployment's default and its own sealed credential).

## What we already store

| Reference | Ours | Gap |
|---|---|---|
| `UserModelCredential` + `Secret` | `model_credentials` (`20261209223844`, `20261210022228`): user, id, provider, base URL, sealed `api_key`, label, `settings` JSONB | Settings other than the key are plaintext JSONB, not sealed; no OAuth kind |
| `UserModelRoleChoice` | `model_role_choices` | none |
| `SpaceModelRoleChoice`, `SpaceSettingOverride` | `space_model_role_choices`, `space_setting_overrides` | none |
| `UserModelPreference`, `SpaceModelPreference` | the connection's `settings.modelId` | per-space preference absent |
| `Bot.modelCredentialId` | `BotDefinition.model` | to check in M1 |
| `OrganizationModelConnection`, `DeploymentSettings` | none | whole feature |

## What the `models` document still serves

| Field | What the page does with it | Proposed owner |
|---|---|---|
| `providers`, `models`, `presets` | provider and model catalog, OpenAI-compatible presets | providers Rig serves; each connection's models listed live from its provider (decision 2) |
| `connections`, `roles` | overlaid from the tables already | routes of their own (`GET /me/models`) |
| `roles.*.seesImages` | whether the main model sees images | the connection's `supportsImages`, as the reference |
| `me` (`needsModel`, `isAdmin`, host credential) | first-run prompt and admin sections | derived on the server |
| `probeModels`, `probeAnswer` | listing an OpenAI-compatible endpoint's models | a real probe route (`POST /models/probe`) |
| `signInAnswers` | OAuth device-code and auth-URL sign-in for subscription providers | real sign-in (decision 3) |
| `media` | image and video model choice | stays in the document; `persistent-domain.md` row "Media models" |
| `organization` | org-wide connections | stays in the document; `persistent-domain.md` row "Organization models" |
| `deployment` | the deployment's default model | stays in the document; `persistent-domain.md` row "Deployment model" |
| `botsWithOwnModel` | "N bots use their own model" | derived from bots |

## Decisions, 2026-12-13

1. **Approved: seal the connection settings with the key**, as the reference keeps them in the secret. `settings` moves into the sealed value, so only id, provider, label, base URL and timestamps stay readable. `reseal` covers it.
2. **The models a connection offers come from its provider, listed live; only models we can call are listed.** models.dev does not list every model a provider serves, so neither Rig's built-in catalog (`Catalog::builtin()`, a models.dev snapshot compiled into rig-core) nor a fresh models.dev read is the list. Rig lists a provider's models through `operation::listing::ModelListing` and each dialect's listing wire (`providers::ollama::model_listing`, `providers::gemini::model_listing`, the OpenAI wire's `ModelsDecoder`); `GET /me/models/{connection}/models` asks the connection's provider with its key, and an OpenAI-compatible or Ollama endpoint is asked the same way. Rig's catalog only adds what it knows of a listed model (limits, input modalities, reasoning levels), and a model it does not know is still offered. Providers are those `Providers::serves` accepts. M1 checks which of those providers Rig can list, and how a provider without listing is handled.
3. **OAuth sign-in is in scope.** Rig signs in to ChatGPT (`providers::chatgpt::auth`, device code) and Copilot (`providers::copilot::auth`), and serves a signed-in model through `client::signed_in::SignedInModel`. It reads and refreshes credentials only through a `TokenStore` (`providers::auth::store::TokenStore`), which the engine implements over the person's sealed connection, so a refreshed token is resealed in place under the store's lock. The sealed value becomes a tagged union like the reference's (`model-secret.ts:73-114`): an API key, or an OAuth credential, or one that needs signing in again. Rig 0.47.2 has no Anthropic sign-in and no paste-back sign-in for any provider; decision 5 covers both.
4. **Organization connections, the deployment model and media models each have a row in `persistent-domain.md`.** Until those plans land, their sections keep reading the fields of the `models` document; everything else leaves it, and the document is deleted with the mock.
5. **Subscription sign-in by pasted redirect URL, and Claude Pro/Max, are our own provider in `bot-runtime-rig`, ported from oh-my-pi (OMP) `0ddb7599e4` (2026-12-14).** The person opens the provider's sign-in page, and pastes back the URL the browser was sent to (or the code the page shows); the server checks the state and exchanges the code. Claude requests go through Rig's Anthropic client with a request rewrite (a rig-core `DynHttpClient`) that adds what a subscription token needs. Rejected: `rig-claude-cloak` 0.47.0 (a rig-harness plugin built on Bevy, one credentials file, loopback-only sign-in, Claude Code 2.1.307 with no handling of the server's minimum version) and `rig-bridge` (runs each vendor's program under one machine sign-in). OMP's Claude path is what the reference app ships (`the reference app` `pi-anthropic-oauth.ts` over pi-ai). No claim is made that the providers permit third-party clients; the operator accepted that.

## PRs in landing order

| PR | Change |
|---|---|
| M1 | Sealed settings as a tagged union (decisions 1 and 3), `GET /me/models` (connections, account roles) beside `GET /spaces/{id}/models` (the space override), `GET /me/models/{connection}/models` listed live from the provider, the providers Rig serves; OpenAPI; route tests |
| M2 | OAuth sign-in by device code (ChatGPT, Copilot): start, poll and cancel routes; the engine's sealed sign-in store; runs of a signed-in connection through `SignedInModel`. Implemented |
| M2a | Claude Pro/Max: our Anthropic subscription provider (request rewrite, sign-in by pasted redirect URL, refresh), the `finish` route that takes the pasted value. Depends on M2 |
| M2b | ChatGPT sign-in by pasted redirect URL through the same `finish` route; the Codex `version` header Rig does not send. Depends on M2a (the route and the PKCE start/finish) |
| M3 | The Models page reads and writes those routes (signals rule); connections, roles, catalog, probe and sign-in leave the `models` document; NSH tests and `api-acceptance` scenarios move; `record:api` |

Each PR ends with `mise verify`. M3 changes interactions and waits for operator review.

## M2: OAuth sign-in

Depends on M1 (sealed settings, `GET /me/models`). Device code only: the server has no browser and listens for no loopback callback.

### Data shapes

- [ ] **Sealed secret** (`crates/pairidaezad-engine/src/credentials.rs`, `Secret`, tag `kind`): `api_key` `{ key, settings }`, `oauth` `{ credential, settings }` where `credential` is the sign-in's record as the runtime keeps it (opaque to the engine), and `reconnect_required` `{ settings }`. `reseal` reads every kind.
- [ ] **Run credential** (`bot-runtime`, `Credential` on `ModelConnection.credential`, replacing `api_key`): `ApiKey(SecretString)`, `SignIn(ConnectionId)` (the runtime reads and refreshes it through the host), `ReconnectRequired`. New id type `ConnectionId`.
- [ ] **Host sign-in store** (`bot-runtime`, on `Settings`): `sign_in(person, connection) -> Option<SecretString>` (the record, the row held until the unit of work ends; `None` when the connection is gone or must be signed in again), `keep_sign_in(person, connection, record)` (reseal in place), `lose_sign_in(person, connection)` (the connection becomes `reconnect_required`).
- [ ] **Sign-in start** (`bot-runtime`, `Runtime::sign_in(SignInProvider) -> DeviceSignIn { verification_uri, user_code, signed_in }`): `signed_in` is the rest of the device flow, ending with the record once the person entered the code.
- [ ] **Run failure** `RunFailure::SignIn` (`sign_in`): "sign in again", recovery `connection`, not transient.
- [ ] **Wire** (`protocol`): `SignInProvider` (`chatgpt` | `copilot`), `StartModelSignIn { provider, credentialId, label }`, `ModelSignIn { id, provider, verificationUri, userCode, expiresInSeconds }`, `ModelSignInState` (`{ status: "pending" }` | `{ status: "ready" }` | `{ status: "error", error }`, one generic error text), `SignInPath { id }`. `ModelConnectionView` reports `authKind` (`api_key`, `oauth`) and `reconnectRequired`; `hasKey` is true only for a key.

### Routes

| Route | Answers |
|---|---|
| `POST /me/model-sign-ins` (`StartModelSignIn`) | 201 `ModelSignIn`; 400 for an unknown provider or a malformed id; 401; 502 when the provider gives no device code |
| `GET /me/model-sign-ins/{id}` | 200 `ModelSignInState`; 400 malformed id; 401; 404 for an unknown sign-in or another user's |
| `DELETE /me/model-sign-ins/{id}` | 204; 400; 401; 404 as above |

A finished sign-in creates or replaces the caller's connection `credentialId` (provider, label, the `oauth` secret, the stored settings kept). Listing the models of a signed-in connection (`GET /me/models/{id}/models`) answers 409: the listing reads a key, and M3 decides how a signed-in connection lists its models.

### Files

- [ ] `crates/protocol/src/credentials.rs`, `crates/protocol/src/lib.rs`: the wire types.
- [ ] `crates/bot-runtime/src/{ids,host/settings,host,operations,runs,error,lib}.rs`: `ConnectionId`, `Credential`, the host sign-in store, `Runtime::sign_in`, `DeviceSignIn`, `RunFailure::SignIn`, `Error::SignIn`.
- [ ] `crates/bot-runtime-rig/src/sign_in.rs` (new): the device flow for each provider through Rig's authenticators over a `MemoryTokenStore`; `SignedIn<H>`, the `CredentialSource` a run's `SignedInModel` reads, which per call opens a unit of work, takes the row with `sign_in`, hands Rig a `TokenStore` over that record, reseals what Rig saved with `keep_sign_in`, and calls `lose_sign_in` when Rig can give no credential without the person (a spent refresh token, a rejected GitHub token).
- [ ] `crates/bot-runtime-rig/src/{run,provider,worker,runtime,error,lib}.rs`: `Connect` answers the agent builder; a key connection as before, a signed-in one over a handler table holding `SignedInModel`; `ReconnectRequired` fails the run as `sign_in`.
- [ ] `crates/pairidaezad-storage/postgres/queries/credentials.sql`: `LockUserCredential` (a user's connection by id, `FOR UPDATE`); regenerated bindings.
- [ ] `crates/pairidaezad-engine/src/{credentials,engine,error,host/settings}.rs`: the union, `save_sign_in`, the host sign-in store, the view's auth kind, `Engine::start_sign_in`.
- [ ] `crates/pairidaezad/src/{sign_ins,credentials,api,server,error,lib}.rs`: the registry of sign-ins in flight held by the API state (at most one per caller: a new start ends the caller's previous sign-in before the provider is asked for a code; the task that finishes a sign-in is owned by its entry and aborted when the entry goes; 15 minutes to finish, kept 5 more to be read, then pruned), the three routes with OpenAPI entries.

### Result

People sign in to ChatGPT or Copilot with a device code; the connection is sealed per user like a key, a refreshed token is resealed in place under the row's lock, a spent one makes the connection `reconnect_required`, and runs on a signed-in connection call the model through Rig's `SignedInModel`. A run whose call finds the sign-in lost or gone fails as `sign_in`, and one whose call hits a host failure reading the sign-in as `internal`, not as the provider error Rig reports for both.

### Verification

- [ ] Unit, isolated PostgreSQL: a sign-in saved for a connection opens for its user and lists as `oauth` without a key; the host store's round trip (read, keep, read) under a unit of work; losing it lists it `reconnectRequired` and resolves runs to `ReconnectRequired`; a run on a ChatGPT sign-in whose access token expired with no refresh token loses it (`reconnectRequired`) and that same run fails as `sign_in`; reseal after a rotation keeps the record.
- [ ] Unit, Rig: a live ChatGPT record answers its token with nothing saved; a ChatGPT record with an expired token and no refresh token, or a Copilot record without its GitHub token, is lost; a run on a `ReconnectRequired` connection fails as `sign_in`.
- [ ] Route, live against the real providers: starting a ChatGPT and a Copilot sign-in answers a code and an HTTPS URL; reading it says pending; another user's id is 404; cancelling ends it (404 after); a second start by the same caller ends the first (404 after); an unknown provider is 400; the OpenAPI document lists the three routes.
- [ ] Unproven without the operator's account: completing a sign-in, a refresh on a real token, a signed-in run. To prove them: start a sign-in (`POST /api/v1/me/model-sign-ins`), enter the code at the answered URL, read the sign-in until `ready`, choose the connection for the main role, send a message; then wait past the access token's expiry (Copilot: about 30 minutes) and send again.
- [ ] No `api-acceptance` scenario or `app/testing/recordings` change: no UI and no scenario request changes; the recordings' input hash moves because the crates changed, so `record:api` runs at the join.

## M2a: Claude Pro/Max subscription

Depends on M2 (sealed `oauth` kind, sign-in registry, host sign-in store, `RunFailure::SignIn`). Source: OMP `0ddb7599e4`; line numbers below are OMP's unless named. Classes: **required** (OMP shows the request is refused without it), **always sent** (OMP and rig-claude-cloak both always send it; no source shows a refusal without it, so it is ported and live check 2 decides), **optional** (not ported in M2a).

### Data shapes

- [x] **Sealed record** (`oauth` kind, `provider = anthropic`): `{ access, refresh, expires_at, account_id?, email?, organization_id?, organization_name?, scope? }`, the fields OMP maps from the token response (`rules/auth/anthropic.kdl:22-34`); organization fields set at sign-in only, never on refresh. Done in `bot-runtime-rig/src/claude/sign_in.rs` (`Record`); the engine keeps the record opaque, so `credentials.rs` needed no change. The wire names the provider `claude`; the connection it saves is `anthropic`.
- [x] **Pending sign-in** (registry entry, M2's `SignIns`): `{ provider, state, verifier, redirect_uri, connection id, label }`, kept in memory for 15 minutes, one per caller (M2's rule). Not stored durably: a restart ends sign-ins in flight, as in M2. Done as `bot_runtime::PendingSignIn` plus the `StartModelSignIn` in the entry's `Flow::Browser`.
- [x] **Sign-in start** (`bot-runtime`): `Runtime::sign_in` gains a browser form, answering `BrowserSignIn { authorize_url }` beside M2's `DeviceSignIn`; `Runtime::finish_sign_in(pending, pasted) -> record`. Done as `Runtime::sign_in(provider, mode) -> SignIn::{Device, Browser}`; `BrowserSignIn` also carries its `PendingSignIn`. New runtime errors `NoSignInCode` (400) and `SignInState` (409).
- [x] **Wire** (`protocol`): `SignInProvider` gains `claude`; `ModelSignIn` becomes a tagged union `{ mode: "device_code", verificationUri, userCode, expiresInSeconds }` | `{ mode: "redirect_url", authorizeUrl, expiresInSeconds }`; `FinishModelSignIn { pasted }`. Both variants also keep `id` and `provider`. Added `SignInMode` and an optional `StartModelSignIn.mode` (the provider's default when absent, refused with 400 when the provider does not offer it), which M2b needs to choose ChatGPT's form.
- [x] **Conversation identity** for the billing suffix: the first human message's text. Deviation: read from the request body's `messages` as OMP reads its wire messages (`anthropic.ts:3610-3625`), so no plumbing from the transcript was needed; the request is built from the transcript, so it is the same message.

### Routes

| Route | Answers |
|---|---|
| `POST /me/model-sign-ins` with `provider: "claude"` | 201 `ModelSignIn` `redirect_url` mode |
| `POST /me/model-sign-ins/{id}/finish` (`FinishModelSignIn`) | 204 once the code is exchanged and the connection saved; 400 for a value with no code; 409 for a state that is not this sign-in's (the person pastes again); 404 for an unknown or another user's sign-in, a device-code sign-in, or one past its 15 minutes; 502 when the provider refuses the exchange, or the page sent back an `error` with this sign-in's state (both end the sign-in, which then reads `error`) |

### What is ported

Sign-in and refresh (`rules/auth/anthropic.kdl`, `registry/engine/oauth-code.ts`, `registry/oauth/callback-server.ts`, `registry/engine/common.ts`, `registry/engine/refresh.ts`, `auth/refresh.ts`):

- [x] Authorize URL `https://claude.ai/oauth/authorize` with client id `9d1c250a-e61b-44d9-88ed-5944d1962f5e`, `response_type=code`, `redirect_uri=http://localhost:54545/callback`, the login scopes (`anthropic.kdl:13-15`), S256 PKCE (verifier from 96 random bytes, base64url), a 32-hex state, `code=true` (`oauth-code.ts:151-190`). Required. Built with `oauth2` (AGENTS.md: standard OAuth libraries), whose generator also draws the state's 16 bytes.
- [x] Pasted value parsing (`callback-server.ts:755-779`): an absolute URL's `code`, `state`, `error`; a query with `code=` or `error=`; else `code#state`; else a bare code. An `error` with this state ends the sign-in; no code or another state is refused (the person pastes again). Required.
- [x] Code exchange: `POST https://api.anthropic.com/v1/oauth/token`, JSON `grant_type, client_id, code, redirect_uri, code_verifier, state` (`oauth-code.ts:191-250`). Required. Hand-written: `oauth2` sends a form, and this endpoint takes JSON.
- [x] Refresh: `POST https://platform.claude.com/v1/oauth/token` with `Accept: application/json, text/plain, */*`, `User-Agent: axios/1.15.2`, JSON `grant_type=refresh_token, refresh_token, client_id, scope` (refresh scopes, `anthropic.kdl:50-51`), once more without `scope` on `invalid_scope`; within 5 minutes of expiry; a missing refresh token keeps the previous one. Required; live check 3. A record with no refresh token is used until it expires, then lost; a refresh failure that is not a dead grant keeps the token while it lasts.
- [x] Dead sign-in: only HTTP 400 or 401 with `invalid_grant` and a description other than `account_on_hold` (`common.ts:236-246`) makes the connection `reconnect_required`; any other failure keeps the token. Required.

Requests (`providers/anthropic.ts`, `anthropic-headers.ts`, `claude-code-fingerprint.ts`, `anthropic-identity.ts`), applied by the rewrite to Rig's Anthropic client:

- [x] `POST https://api.anthropic.com/v1/messages?beta=true`, `Authorization: Bearer`, no `x-api-key`. Required (`anthropic-headers.ts:230-290`).
- [x] `anthropic-beta` always holding `oauth-2025-04-20`, and `claude-code-20250219` on requests with tools or thinking; never `context-1m-2025-08-07` (OAuth answers it with a hard 429, `anthropic-headers.ts:127-131`). Required. The rest of the 2.1.336 beta list (`:124-156`) is always sent. Deviation: the four betas OMP sends only for models whose catalog entry supports them (`per-turn-control`, `mid-conversation-tool-changes`, `mid-conversation-system-clear-at`, `thinking-binding-controls`) are not sent, since Rig's catalog carries no such facts and an unsupported beta can be refused; Rig's own betas (thinking binding, fine-grained tool streaming) follow Claude Code's, and `extended-cache-ttl` rides on a request with a one-hour breakpoint.
- [x] `User-Agent: claude-cli/2.1.336 (external, cli)`, `x-app: cli`. Required.
- [x] Minimum version: a refusal naming `claude_code_version_too_old` with a newer required version is retried once with that version, before any reply streamed; the adopted version is kept for the process (`claude-code-fingerprint.ts:56-67`, `anthropic.ts:2752-2768`). Required.
- [x] Billing block as the first system block, `x-anthropic-billing-header: cc_version={version}.{suffix}; cc_entrypoint=cli; cch=00000;`, the suffix from the first human message's UTF-16 units 4, 7 and 20 (`anthropic.ts:467-475,3610-3626`). Always sent.
- [x] `cch`: XXH64 (seed `0x4d659218e32a3268`) of the body, its low 20 bits as 5 hex digits written over `00000` (`anthropic.ts:477-515`), after serialization and before compression. Always sent; live check 1 decides the hashed bytes. Ported as OMP hashes it: the whole body with the placeholder in place.
- [x] The system block `You are Claude Code, Anthropic's official CLI for Claude.` after the billing block. Always sent.
- [x] `_` before every tool name in `tools`, `tool_choice` and replayed `tool_use`, except `web_search`, `code_execution`, `text_editor`, `computer`; one leading `_` removed from tool names in replies (`anthropic-identity.ts:156-170`, `anthropic.ts:2455-2461`). Always sent. Replies are rewritten whole or line by line as their events stream.
- [x] Body fields in OMP's order with `system` first among the system-shaped fields, so the `cch` marker is found (`anthropic.ts:4258-4281`). Required by the checksum. Fields OMP's literal does not name (`tool_choice`, `temperature`, …) follow, as OMP appends them.

Not ported in M2a: Stainless headers, per-request attribution (`claude-code-turn.ts`: `x-claude-code-*`, `cc_*` fields, `diagnostics`), `metadata.user_id` and the device id, the 1-hour cache default and keep-alive, gzip, the `/api/claude_cli/bootstrap` identity fallback, beta-rejection retry. Live check 2 moves any of them into M2a if a request is refused without it.

### Files

- [x] `crates/protocol/src/credentials.rs`, `lib.rs`: the wire types above.
- [x] `crates/bot-runtime/src/{operations,error,lib}.rs`: the browser form of `Runtime::sign_in`, `finish_sign_in`.
- [x] `crates/bot-runtime-rig/src/claude/` (new): `sign_in.rs` (authorize URL, PKCE, pasted value, exchange, refresh, dead-grant rule), `request.rs` (the `DynHttpClient` rewrite: endpoint, headers, betas, billing block, identity block, tool prefix, field order, `cch`), `reply.rs` (tool prefix removal), `version.rs` (minimum-version adoption); wired into `provider.rs` and `run.rs` as a third credential beside a key and Rig's `SignedInModel`. Deviations: the authorize URL, PKCE and pasted-value parsing live in `sign_in.rs`, shared with M2b; the rewrite is an `HttpClientExt` (`claude::Claude`) under a `DynHttpClient`, since a middleware cannot change the URI or send again; and a Claude connection runs through Rig's `SignedInModel` like M2's, over that client (`SignedIn::agent`), so `provider.rs` and `run.rs` needed no change.
- [x] `Cargo.toml` (workspace) and `crates/bot-runtime-rig/Cargo.toml`: `xxhash-rust` (`xxh64`); `sha2`, `base64`, `rand`, `url` from the workspace where present. Needs the operator's approval; `AGENTS.md`'s `bot-runtime-rig` row names them. Approved: `xxhash-rust`, `sha2` and `base64` added to the workspace; `oauth2`, `url` and `http` from it; no `rand` (`oauth2` draws the randomness).
- [x] `crates/pairidaezad-engine/src/credentials.rs`: the Anthropic record in the `oauth` kind; `crates/pairidaezad/src/{sign_ins,credentials}.rs`: the `finish` route, the browser mode in the registry. The engine gained `Engine::finish_sign_in` and the `NoSignInCode`/`SignInState` errors; the record needed no engine change.

### Result

A person starts a Claude sign-in, opens the page, pastes back the redirect URL or code; the connection is saved sealed as `oauth`; runs on it call Claude with the subscription, refreshed under the row lock, and a dead grant makes the connection `reconnect_required` and fails the run as `sign_in`.

### Verification

- [x] Unit (no network): the authorize URL's parameters; every pasted form parses, another state is refused, an `error` ends it; the exchange and refresh bodies; the dead-grant rule on each status and description; the rewrite's headers, betas (no `context-1m`), billing block and suffix (fixtures from OMP's `anthropic-alignment.test.ts`), `cch` over a known body, tool prefix both ways, field order; version adoption retries once and never moves back. The suffix and `cch` fixtures were computed with OMP's algorithm under Bun, since `anthropic-alignment.test.ts` asserts only their shape.
- [x] Unit, isolated PostgreSQL: a finished Claude sign-in saves the record sealed and lists as `oauth`; a refresh reseals in place; a dead grant lists `reconnectRequired` and fails the run as `sign_in`. Done without the network: a Claude sign-in saves an `anthropic` `oauth` connection, and one expired without a refresh token is lost during its run, listing `reconnectRequired` and failing the run as `sign_in`; resealing in place is M2's provider-independent host test. A refresh and a dead grant answered by the real server are live check 3.
- [x] Route, live against `claude.ai`: starting answers an HTTPS authorize URL; finishing with another state is 409; another user's id is 404. Not live: starting builds the page without a request, so the route tests run locally (also 400 for a value with no code, 404 for an unknown id, and a 400 for a way the provider does not offer).
- [ ] **Live checks with the operator's account, each run only with the operator's go:** (1) one request with `cch` over the whole body, one with cloak's exclusions (`model`, `fallbacks`, `max_tokens`, `fallback_credit_token`); keep the one the server accepts, or both if it does not check. (2) Drop each always-sent item in turn (billing block, identity block, tool prefix) and keep the ones without which a request is refused. (3) A refresh at `platform.claude.com` with OMP's headers, and a run after it. Then a signed-in run with tools and thinking through the bot runtime.
- [ ] `mise verify`; `record:api` at the join.

## M2b: ChatGPT by pasted redirect URL

Depends on M2a (the `finish` route, the browser form of `Runtime::sign_in`). Rig's ChatGPT dialect already shapes the requests (checked in the Rig checkout, `providers/chatgpt/mod.rs:25-74`, `openai/wire/auth.rs:125-143`, `openai/responses_api/mod.rs:419-473`; to confirm against rig-core 0.47.2): `https://chatgpt.com/backend-api/codex`, Bearer, `ChatGPT-Account-Id`, `originator`, `User-Agent`, `session-id`, always an event stream, `store=false`, reasoning ciphertext in `include`, and no `max_output_tokens`, `temperature` or structured output. It does not send the Codex client `version` header (OMP: the backend gates model availability on it, `wire/codex.ts:25-35`), nor the residency header region-pinned workspaces need, nor repair orphaned tool calls and outputs.

### What is ported

- [x] Authorize URL `https://auth.openai.com/oauth/authorize`, client `app_EMoamEEZ73f0CkXaXp7hrann`, `redirect_uri=http://localhost:1455/auth/callback`, scope `openid profile email offline_access api.connectors.read api.connectors.invoke`, S256 PKCE, state, `id_token_add_organizations=true`, `codex_cli_simplified_flow=true`, `originator` (`rules/auth/openai-codex.kdl:5-18`). Required. `originator=rig`, the originator Rig's ChatGPT dialect sends its requests with (OMP names itself).
- [x] Exchange `POST https://auth.openai.com/oauth/token`, form `grant_type, client_id, code, redirect_uri, code_verifier`; the account id from the access token's `https://api.openai.com/auth` claim `chatgpt_account_id`, else the id token's (`registry/oauth/openai-codex.ts`). The record is written in the shape Rig's ChatGPT authenticator reads, so Rig keeps refreshing it as in M2. Required. `expires_at` is the access token's `exp` claim, as Rig writes it, else the answer's `expires_in`.
- [x] The Codex `version` header on requests (OMP default `0.172.0`), added by a request rewrite as in M2a. Required. A `DynHttpClient` middleware (`chatgpt::CodexVersion`) on requests to `chatgpt.com`, device-code ChatGPT connections included.
- [x] Not ported: the residency header (enterprise workspaces), tool call and output repair (the transcript keeps pairs; ported if a live run is refused), instructions moved into a developer message, zstd.

### Files

- [x] `crates/protocol/src/credentials.rs`: `ModelSignIn` `redirect_url` mode for `chatgpt` (device code stays the default form).
- [x] `crates/bot-runtime-rig/src/chatgpt/` (new): `sign_in.rs` (authorize URL, exchange, record in Rig's shape), `request.rs` (`version` header).

### Verification

- [x] Unit: authorize URL, exchange body, the account id read from a token's claims, the record read back by Rig's authenticator (a test that it answers the token without a request).
- [x] Route, live against `auth.openai.com`: starting answers an HTTPS authorize URL; a foreign state is 409. Not live, as in M2a: starting makes no request.
- [ ] Live, with the operator's account and go: a pasted sign-in, a run, a refresh.
- [ ] `mise verify`; `record:api` at the join.
