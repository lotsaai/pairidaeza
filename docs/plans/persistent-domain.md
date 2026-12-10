# Persistent domain model for pairidaezad

## Goal

Replace the fixture `workspace` document with a persistent domain model, then delete the mock document API (`crates/pairidaezad/src/mock_api.rs`, `PATCH /data/documents/{namespace}`, `app/src/lib/fixtures.ts`). The fixture document is a UI snapshot, not a model. Nothing below is derived from its keys.

## Status

- **Contract order for every following PR (messages, runs, tools).** Define the domain contract in `bot-runtime` first (types plus the state-access trait the run needs), then implement it in the matching `pairidaezad-engine` service (`Tenancy`, `Bots`, `Transcripts`, `Credentials` or `KeyManagement`), which maps to and from the `protocol` wire types. `protocol` keeps only the HTTP contract. No service calls another; operations whose effects cross services are `Engine` methods.
- **T1, T2, T3, T4: implemented.** **T5 units 1, 2, 3: implemented.**
- **Differences from the sections below:**
  - T2 kept all existing bot ids, because every stored id was already a UUIDv7.
  - Only an organization's default space gets the default bot; spaces created later start empty.
  - Organization management covers create, rename and delete. The client offers only rename, delete and switching, because no screen creates organizations yet.
  - The active organization is a per-user client setting, saved under `pairidaeza.activeOrganization`.
  - T4 has no `chat_groups` table: a group is a thread with a name (`threads.bot_id` XOR `threads.name`), and a bot's own thread has the bot's id. Per-user state is one `thread_states` row (pinned, archived, unread, unread marker, snooze, section, position) instead of `thread_reads` plus a section assignment table; sections are `sections`, per user per space. `preview` and `time` stay empty until T5. Sidebar order is the caller's `position`, with never-reordered chats first, newest first.
  - T5 unit 3 stores model keys in `model_credentials`, one row per user per model connection (the client's connection id), not per provider, with the provider and, for OpenAI-compatible connections, the base URL. The key is sealed under the user's keyring `user.<user id>`, which a trigger deletes with the user. `PUT` and `DELETE /me/credentials/{id}` write it; nothing reads it back over HTTP. The Models page sends a typed key there before saving its connection, and deletes it on Disconnect; the connection records themselves stay in the mock `models` document. The `reseal-messages` command is now `reseal`, covering messages and keys.
- **Still mock-backed until T8:** space invites, removing a member and leaving a space. These still write the `spaces` field of the mock document. The real API refuses those writes, so the actions show a failure.

## Domain model

```mermaid
erDiagram
  users ||--o{ organization_members : joins
  organizations ||--o{ organization_members : has
  organizations ||--o{ spaces : contains
  spaces ||--o{ space_members : has
  organization_members ||--o{ space_members : "is, within the organization"
  spaces ||--o{ bots : contains
  spaces ||--o{ chat_groups : contains
  chat_groups ||--o{ chat_group_members : lists
  bots ||--o{ chat_group_members : "is in"
  spaces ||--o{ threads : contains
  threads }o--|| bots : "1:1 thread"
  threads |o--|| chat_groups : "group thread"
  threads ||--o{ messages : holds
  threads ||--o{ thread_reads : "read by user"
  spaces ||--o{ bot_sections : "per user"
  bot_sections ||--o{ bots : groups
  threads ||--o{ tasks : asks
  tasks ||--o{ runs : executes
  bots ||--o{ routines : schedules
  users ||--|| user_settings : has
```

- **Identity.** `users` maps a verified `(issuer, subject)` to a server UUIDv7 `id`. Every other table references `users.id`. Name and email are refreshed from verified userinfo, so other members can be shown.
- **Tenancy.** The organization is the tenant. Every tenant-owned row carries `organization_id`. Child tables reference their parent with a composite foreign key, for example `space_members (space_id, organization_id) → spaces (id, organization_id)` and `bots (space_id, organization_id) → spaces (id, organization_id)`, so the database rejects a row that crosses organizations. Spaces are privacy subdivisions inside one organization, never across organizations. Each user gets a personal organization and a default space on first bootstrap.
- **Authorization.** There are two checks, each made once in the engine. First, the caller has an `organization_members` row for the request's organization (roles `owner`, `admin`, `member`, `guest`). Second, the caller has a `space_members` row for the resource's space (roles `owner`, `member`). A `guest` is someone from outside the organization invited into one space; they have no seat and see only the spaces they belong to. `space_members (organization_id, user_id)` references `organization_members`, so removing someone from the organization removes their space memberships by cascade. Every query is scoped by `organization_id` first.
- **Bots** belong to a space and record the user who created them. Their ids are global, not owner-scoped.
- **Threads.** A thread is either a 1:1 bot thread or a group thread (CHECK: `bot_id` XOR `group_id`). Group membership lives in `chat_group_members`.
- **Per-user state.** Pin, archive, snooze and the unread marker belong to one user for one thread (`thread_reads`, plus the flags next to it). Bot sections are per user per space and group bots (`bots.section_id` is replaced by a per-user assignment, because a shared bot can sit in different sections for different users).
- **Messages** are append-only rows ordered by UUIDv7 id, with no sequence column. `blocks` holds the typed message body, with optional `bot_id`, `run_id` and `reply_to_message_id`. Date dividers are presentation and are never stored.
- **Read model.** The client's `Chat` (`crates/app/src/documents/workspace.rs:18-51`) is computed by the server from the thread, the group, the caller's read state and the latest message. `title`, `preview` and `time` are never stored.
- **Settings.** Preferences and appearance are per user (`user_settings`), not per space. The active organization is client session state.

## What this replaces

| Today | Replacement |
|---|---|
| `bot_owners (issuer, subject)` | `users` |
| `bots` keyed `(issuer, subject, id)`, `space_id` a bare label | `bots (id, space_id → spaces, created_by → users)` |
| Fixture `spaces`, `organizations`, `activeOrganizationId` | `organizations`, `organization_members`, `spaces`, `space_members`, plus session state |
| Fixture `chats`, `sections`, `unreadMarkers`, and the chat synthesis in bootstrap (`crates/pairidaezad/src/workspace.rs:88-131`) | `threads`, `chat_groups`, `chat_group_members`, `bot_sections`, `thread_reads`, and the server-computed `Chat` |
| Fixture `messages` map | `messages` |
| Fixture `runs` | `tasks`, `runs` |
| Fixture `routines` | `routines` |
| Fixture `preferences`, `appearance` | `user_settings` |

## Landing order

```mermaid
flowchart LR
  T1[T1 identity + tenancy] --> T2[T2 re-scope bots]
  T1 --> T7[T7 user settings]
  T2 --> T3[T3 org + space routes]
  T2 --> T4[T4 threads, groups, sections, reads]
  T4 --> T5[T5 conversations and runs]
  T3 --> T8[T8 invites + shared spaces]
  T5 --> T9[T9 delete mock documents]
  T7 --> T9
  T8 --> T9
```

| PR | Depends on | Independent of |
|---|---|---|
| T1 | trunk | none |
| T2 | T1 | T7 |
| T3 | T2 | T4, T7 |
| T4 | T2 | T3, T7 |
| T5 | T4, plus `bot-runtime-rig` from ADR-001 | T3, T7, T8 |
| T7 | T1 | everything after T1 |
| T8 | T3 | T4, T5, T7 |
| T9 | all | none |

Every PR follows the existing boundaries. `pairidaezad` owns HTTP, JWT and OpenAPI. `pairidaezad-engine` owns orchestration and authorization. `pairidaezad-storage` owns migrations (`mise run migration:add`), queries and generated code (`mise run generate:sql:pairidaezad-storage`). `protocol` owns contracts. Client state is one signal per collection, written through typed endpoints. Every PR ends with `mise verify`.

---

## T1: identity and tenancy

- [ ] **Depends on:** nothing.
- [ ] **Files:** a new migration pair under `crates/pairidaezad-storage/postgres/migrations/`, `queries/{users,tenancy}.sql`, generated code and `lib.rs` re-exports, `crates/pairidaezad-engine/src/{lib.rs,error.rs,tenancy.rs}`, `crates/pairidaezad/src/{api.rs,workspace.rs}`, and `AGENTS.md` (crate table rows for `pairidaezad-engine`, `pairidaezad-storage` and `bot-runtime`, and the corrected SQL path).
- [ ] **Change:**
  - Add tables `users`, `organizations`, `organization_members`, `spaces` and `space_members`. Constraints: one personal organization per user, and one default space per organization.
  - No backfill: `bot_owners` holds no name or email, and an organization needs a name. Each identity is provisioned at its next sign-in. `bot_owners` stays until T2 drops it.
  - Add `TenancyService::ensure_user(owner, verified profile)`, one idempotent transaction that returns the user id, and `TenancyService::organizations(user_id)`. Bootstrap calls `ensure_user`. `GET /api/v1/orgs` returns the caller's organizations with their spaces. The fixture-derived `Workspace` stays until T2, because bots still validate against it.
- [ ] **Result:** every signed-in identity has a durable user, a personal organization and a default space, whatever restarts happen.
- [ ] **Unit:** tests in the engine's `test-context` database (pattern at `crates/pairidaezad-engine/src/bots.rs:221-267`):
  - Concurrent `ensure_user` for the same identity creates one of each.
  - Two identities get disjoint tenancy.
  - The migration runs up, down, then up cleanly.
- [ ] **Live:**
  - Start `mise daemons start webui`, sign in, stop the `api` and `webui` daemons and start them again, then reload.
  - Pass: `GET /api/v1/orgs` returns the same organization and default space ids both times, and both ids are UUIDv7.
- [ ] **Perf:**
  - Metric: median latency of `GET /api/v1/data/bootstrap` over 20 warm requests, read from the `pairidaezad` HTTP span. Measure trunk first.
  - Fail: more than 5 ms above the trunk baseline.

## T2: re-scope bots onto spaces

- [ ] **Depends on:** T1.
- [ ] **Files:** a new migration pair, `queries/bots.sql`, generated code, `crates/pairidaezad-engine/src/bots.rs`, `crates/pairidaezad/src/{bots.rs,workspace.rs}`, `crates/protocol/src/bots.rs`, and client callers in `app/src/features/bots/state.ts` that assume a bot's chat id equals its bot id.
- [ ] **Change:**
  - Migrate to `bots (id UUIDv7 PK, space_id → spaces ON DELETE CASCADE, created_by → users, parent_bot_id → bots ON DELETE SET NULL, is_default, revision, definition, timestamps)`, with one default bot per space.
  - The migration gives fixture-string ids (`chief` and similar) new UUIDv7 ids, rewrites `parent_bot_id` to match, then drops `bot_owners`.
  - Every `BotService` query authorizes through `space_members`. The `spaces: &[String]` parameter, `current_spaces` and the fixture spaces list are deleted.
  - `StoredBot` keeps its wire shape. Only the id format changes.
- [ ] **Result:** bots belong to spaces. Deleting a space deletes its bots. A space member can reach the space's bots, and nobody else can.
- [ ] **Unit:**
  - A non-member receives 404 on get, save and delete.
  - Deleting a space cascades to its bots.
  - Re-keying keeps parent links.
  - Revision conflicts still return 409 with the current bot.
- [ ] **Live:**
  - On web, then desktop: create a bot, edit its instructions, restart the daemons, reload.
  - Pass: the bot keeps its id, its edits and its chat entry.
- [ ] **Perf:** the T1 bootstrap probe, compared against T1's number.

## T3: organization and space routes

- [ ] **Depends on:** T2.
- [ ] **Files:** `crates/protocol/src/{organizations.rs,spaces.rs}`, `crates/pairidaezad/src/{organizations.rs,spaces.rs}`, `crates/pairidaezad-engine/src/tenancy.rs`, queries, `crates/app/src/documents/workspace.rs` (types and decoders, following the `BotDecoder` precedent at lines 730-744), `app/src/features/{spaces,account}/`, and the TSX tests.
- [ ] **Change:**
  - Add create, rename (revisioned) and delete routes for spaces and organizations. Only owners can rename or delete. A personal organization and a default space cannot be deleted.
  - The client's `spaces` and `organizations` signals read from bootstrap and write through these routes.
  - The active organization becomes client session state.
  - `spaces`, `organizations` and `activeOrganizationId` leave `WorkspaceState` and `fixtures.ts`.
- [ ] **Result:** organization and space management survives restarts on every surface.
- [ ] **Unit:** route tests in `crates/pairidaezad/src/server/tests.rs` covering 400, 401, 404, 409 and the refusals. Also NSH harness tests for create, rename and delete, including the failure note.
- [ ] **Live:**
  - Create space "Lab", create a bot in it, rename the space, restart the daemons. Pass: the space has its new name and still contains the bot.
  - Delete the space. Pass: neither the space nor the bot comes back.
  - **Gate:** this PR changes interactions, so it waits for operator review before merge.
- [ ] **Perf:** the bootstrap probe.

## T4: threads, groups, bot sections, read state

- [ ] **Depends on:** T2.
- [ ] **Files:** migration and queries, `crates/pairidaezad-engine/src/threads.rs`, `crates/pairidaezad/src/threads.rs`, `crates/protocol/src/threads.rs`, `crates/app/src/documents/workspace.rs` (`Chat` becomes the server read model; `Section` becomes a bot section), and `app/src/features/conversations/`, `bots/` and `sidebar` consumers.
- [ ] **Change:**
  - Add tables `threads`, `chat_groups`, `chat_group_members`, `bot_sections`, a per-user bot-section assignment, and `thread_reads` (read marker, pinned, archived, snoozed until).
  - Creating a bot creates its 1:1 thread in the same transaction. Deleting a bot removes its thread. A group that falls below 2 members is dissolved in the same transaction. This replaces the client's `bot.delete.cleanup` commit (`app/src/features/bots/state.ts:176-211`) and the bootstrap chat synthesis.
  - A `GET /chats` read model is computed per caller.
- [ ] **Result:** the sidebar comes entirely from durable state. Pin, archive, snooze, unread, sections and groups survive restarts, and are per user in shared spaces.
- [ ] **Unit:**
  - Group dissolution.
  - Per-user flags are isolated between two members of one space.
  - The thread's bot-XOR-group constraint.
  - A user can only assign sections in their own spaces.
- [ ] **Live:**
  - Pin a chat, create a group of 3 bots, move a bot into a section, snooze a chat, restart. Pass: all four states persist.
  - Delete one bot of the group. Pass: the group remains with 2 bots.
  - Delete a second bot. Pass: the group is gone.
  - **Gate:** this PR changes interactions, so it waits for operator review before merge.
- [ ] **Perf:** p50 and p95 latency of `GET /chats` with 200 threads, against the bootstrap baseline. Fail: p95 above 50 ms locally.

## T5: conversations and runs (the former T5 and T6, one runtime-first sequence)

Messages, tasks, runs and routines are designed together because a run writes most of a transcript: replies, asks, tool steps and progress. Splitting them would mean a temporary story for asks, tool lines, the stand-in reply and routine reports, built in one PR and removed in the next. T5 lands as ordered units. Each unit is one reviewable change with its own unit, live and perf checks.

### Shapes

- **Messages.** `messages (id UUIDv7, organization_id, space_id, thread_id, role user|bot|system, blocks, bot_id, author_user_id, reply_to_message_id, run_id, created_at)`.
  - Order is id order; there is no sequence column.
  - `author_user_id` has no foreign key, so a transcript keeps its shape after its author leaves.
  - The reply foreign key is composite `(reply_to_message_id, thread_id)`, so a reply can only target its own thread.
  - `thread_states.unread_marker` becomes a foreign key into the thread's messages.
  - The client sends a UUIDv7 id, and `POST` is idempotent on it. The server refuses an id more than 5 minutes off its clock.
- **Blocks** (typed in `protocol`): `text`, `ask` (status, answer, the answering message, actions, detail, instruction update), `steps` (tool labels, counts, outcomes), `progress`, `meta`. Other kinds arrive with their features.
- **Tool history.** The calls and results of a bot reply are stored beside the message for the bot's later turns. Clients never receive them.
- **Reactions** are user messages whose only block is one of six emoji and which reply to the target. Clients fold them under their parent. There is no reaction table.
- **Runs.**
  - `tasks` (bot, thread, user, prompt, status) own `runs`.
  - A run records:
    - status: `queued`, `leased`, `running`, `waiting_input`, `waiting_takeover`, `completed`, `failed` or `cancelled`
    - trigger: `user`, `routine`, `resume`, `reaction` or `created`
    - the model used, an error and its kind
    - a lease: owner, fence and expiry
    - a checkpoint
    - the source message, routine and retried run
    - when it may wake, and its timestamps
  - `attempts` keep one row per fence.
  - `events` hold the run's event log.
  - Steering messages hold user messages sent while a run is busy.
- **Routines.** Bot, thread, user, name, prompt, cron schedules, timezone, active, notify, whether it runs in its chat, model, last and next run, end time, and a pause after repeated failures.
- **Model credentials.** One `secrets` row per user and provider, holding the API key sealed under the user's key (below). Runs use the caller's credential. Tests and the live check use the `ollama-cloud` provider with `deepseek-v4-flash:1017`. The test user's key comes from the environment through mise and is added through the settings route, as a user would add it.

### Crates

`pairidaezad-engine` composes the crates below and implements none of their behaviour.

| Crate | Owns | Depends on |
|---|---|---|
| `pairidaeza-secrets` | `Secrets`, a `secret-vault` source of named server secrets (`memory_secrets` for development and tests, `vault_secrets` for OpenBao KV v2), and `Keys`, the kms-aead provider that wraps and unwraps data keys (the local KMS under master key versions from `Secrets`, or OpenBao Transit) | `kms-aead`, `secret-vault`; no other workspace crate |
| `pairidaeza-cipher` | `ContentCipher`: one kms-aead-keyring keyring per space, sealing and opening values, rotating, rewrapping and resealing, and computing beacons, the space's blind-index tokens | `pairidaeza-secrets`, `kms-aead`, `kms-aead-keyring` |
| `pairidaeza-search` | `TextAnalyzer` and `SearchIndex` | `pairidaeza-cipher`, `pairidaezad-storage`, `charabia`, `lindera`, `snowball_stemmers_rs` |
| `bot-runtime-rig` | `Model` implemented with Rig | `bot-runtime` |

Each crate gets its row in the AGENTS.md crate table, its own `Error` and `Result`, and no dependency on `pairidaezad-engine`. The engine's own services (`Tenancy`, `Bots`, `Transcripts`, `KeyManagement`) stay in `pairidaezad-engine`. New behaviour lands in its own crate from the start.

### Content encryption

- Each space has one kms-aead-keyring keyring, the record `space.<space id>` in `kms_keyrings`, created the first time the space seals a value, just before the transaction that writes it. A trigger on `spaces` deletes the record in the same transaction as the space and notifies running servers, which drop its keys; anything sealed under it is unreadable from then on. User keyrings (`user.<user id>`) arrive with unit 3, deleted with the user the same way.
- Values are sealed with AES-256-GCM-SIV under the space's active key version (CNSA 2.0: AES-256; no FIPS module). With random nonces one key seals 2^64 values of up to 128 KiB (RFC 8452, section 9), so no per-key counter is kept. The authenticated data binds the field, the row and its owner (thread or user), and the keyring binds the space, so a copied value or a moved row fails to open. The keyring's data keys are wrapped by the configured key provider: the local KMS under master key versions from the secrets source, or a Transit key that never leaves OpenBao.
- Key maintenance runs beside a live server, as in the reference app, through `pairidaezad` subcommands: `rotate-keys` (`KeyManagement::rotate`) gives every keyring a new active key version, `reseal` (`Transcripts::reseal` and `Credentials::reseal`) moves messages and model credentials onto their keyring's active version, and `rewrap-keys` (`KeyManagement::rewrap`) wraps every data key again under the newest master key version so an old one can be retired. The server refuses to start when a stored keyring is wrapped by another master key or its active data key does not unwrap (`KeyManagement::check`); the check uses the keyring library's own calls.
- A sealed block keeps its `kind` in plain text for filters.
- Callers go through `ContentCipher` and never call the cipher primitives directly.
- `memory_secrets` serves master keys the entrypoint read from `PAIRIDAEZA_SECRETS__…` variables, for development and tests. `vault_secrets` reads them from OpenBao's KV v2 store as `oct` JSON Web Keys. Their tests run against the dev-mode `openbao` mise daemon (a container on `127.0.0.1:8200`, root token `pairidaeza-dev-root`), which the test task declares in `daemons`. No secret is embedded in the binary or in config files.

### Search

Two services, in `pairidaeza-search`, each owning its own state.

- **`TextAnalyzer`** turns text into terms. It holds no per-space state and loads its dictionaries once.
  1. `charabia` detects script and language, splits text into words, and normalizes it, for every script except Japanese and Korean. Whatever charabia can do, it does. It marks stop words only from a list the caller gives it and ships none, so stop words are indexed: a query needs every word, and BM25 gives frequent words little weight.
  2. Japanese and Korean spans, as charabia's script and language detection marks them, are tokenized by `lindera` 7 with the IPADIC (Japanese) and ko-dic (Korean) dictionaries it embeds (`embed-ipadic`, `embed-ko-dic`). Charabia's own Japanese and Korean features stay off, because they pull an older lindera. Without them charabia cannot split those scripts into words, so lindera does that, and its filters reduce each token: `japanese_base_form`, `japanese_stop_tags`, `japanese_katakana_stem` and `korean_stop_tags`.
  3. Each charabia token gets one term stage, chosen by its detected language:
     - `snowball_stemmers_rs` (Snowball 3.2.0, 39 algorithms generated from the upstream compiler) for every language Snowball covers.
     - The normalized form for Chinese, Thai, Khmer and anything without a stemmer.
  4. Each token emits its normalized form, and its stem or base form when that differs.
- **Dictionaries.** Lindera embeds them at build time, so there is no download, path or setting.
- **`SearchIndex`**, per space.
  - Each term is a kms-aead-keyring beacon: HMAC-SHA256 under the beacon key version of the space's keyring, cut to 64 bits. A beacon's bytes name its key version, and they are stored in `messages.search_tokens bytea[]`, with a GIN index. New keyrings get a beacon key; `pairidaezad` gives one at startup to keyrings created before search.
  - Each row records the `analyzer_version` (charabia, Snowball and lindera versions). A new version starts a re-index job, because a Snowball release can change stems.
- **Query.**
  - The same analyzer, and the beacon probes of every readable beacon version, so rows indexed before a beacon key rotation still match.
  - Candidates contain one variant of every query term.
  - Candidates are decrypted and ranked with BM25. Document frequency comes from the index; term frequency and length come from the decrypted text, so ranking stores nothing extra.
- **What a database reader learns:** which messages share a term, and how often a term occurs in a space.
- **Not in T5:** typo tolerance, matching inside words, vector search (embeddings reveal content), reranking.

### Units

1. **Secrets, cipher, messages.**
   - `pairidaeza-secrets` with `memory_secrets`, `vault_secrets` and `Keys`.
   - `pairidaeza-cipher` with a keyring per space in `kms_keyrings`.
   - `bot-runtime`: `MessageId`, `Role`, `Message`, and `MessageState::history` as a stream.
   - `protocol`: blocks, the wire message with its reply preview, and the send request.
   - Storage: the `messages` migration.
   - Routes: paged `GET`, idempotent `POST` and `DELETE /chats/{id}/messages`.
   - The chat preview and time come from the latest message.
   - Client: transcripts per thread, paging, date dividers computed when drawn, folded reactions.
   - The stand-in reply stays until unit 4.
2. **Search.** `pairidaeza-search` with `TextAnalyzer` and `SearchIndex`, the dictionary mise task and config, the search columns, `GET /spaces/{id}/search`, and the re-index job. Client: the mod+k palette lists the current space's matching messages, and choosing one opens its chat.
3. **Model credentials.** The `secrets` table, sealed per user, and a settings route to add a key.
4. **Tasks, runs and the worker.**
   - `RunState` and `Model` in `bot-runtime`.
   - A message queues its run in `coordination`, in the same transaction as the message.
   - The worker claims runs with `FOR UPDATE SKIP LOCKED`, a fence and an expiry.
   - An ask waits in `waiting_input`, and the answering message resumes the run.
   - Steering covers messages sent while a run is busy.
   - Events reach the client over SSE through `webui`.
   - The stand-in reply is deleted. Tests use a test-only `Model`.
5. **`bot-runtime-rig`.** Implements `Model` with Rig against `ollama-cloud`, using the caller's credential. Tool history is stored beside the reply.
6. **Routines.** The scheduler computes the next run from cron and timezone; Run now, pause and resume, and paged routine history.
7. **Activity and cleanup.**
   - `GET /runs` feeds the Activity view.
   - `messages`, `runs`, `routines` and the ask flows leave the fixture.
   - Pages stay in the fixture until a later PR.

- [ ] **Unit:**
  - Messages:
    - page order and cursor stability
    - a reply into another thread is refused
    - another space's thread returns 404
    - a resent id creates no duplicate
    - a sealed value moved to another row fails to open
  - Search:
    - a query in another word form matches
    - other spaces never match
    - results follow BM25 order
    - re-indexing converges after an analyzer version change
    - Japanese and Korean spans in mixed-script text reach lindera, and an inflected Japanese verb matches its dictionary form
    - startup fails with a clear error when a dictionary directory is missing
  - Runs:
    - an expired lease is reclaimed under a new fence
    - a stale fence cannot write
    - an answered ask resumes its run
- [ ] **Live:**
  - Send messages and a reply, restart, reopen. Pass: same order, same quote, sidebar preview updated.
  - Search an inflected word. Pass: the message is found.
  - Send to a bot with a real key. Pass: a model reply arrives as it streams and survives a restart.
  - Run a routine now. Pass: its run appears in Activity and its report in the chat.
  - **Gate:** units 1, 4 and 6 change interactions, so each waits for operator review before merge.
- [ ] **Perf:**
  - First page of a 10,000-message thread: p95 at most 30 ms.
  - Search over 10,000 messages in one space: p95 recorded against that baseline.
  - Claim latency with 1,000 queued runs.
- [ ] **Open:**
  - Vault means HashiCorp Vault (or OpenBao), KV v2 for master keys. Confirm, and say whether wrapping should use Transit so the master key never leaves Vault.
  - Check that Rig's Ollama client can reach Ollama Cloud with an API key.
  - New dependencies need Cargo.toml approval:
    - `rig-core`
    - `futures-*`
    - `charabia` (Japanese and Korean features off)
    - `lindera` (no `embed-*`)
    - `snowball_stemmers_rs`
    - `aes-gcm`, `hmac`, `sha2`
    - a Vault client
  - The four new crates need their workspace entries.

## T6: client state on signals

**Rule**

- `mockDocument` serializes PATCHes because the mock API revisions the whole document and overlapping writes from one device would conflict. Delete this queue with the mock documents in T9.
- Concurrent chat state PATCHes preserve different fields, but updates to the same field use server arrival order; an older choice can persist if requests arrive out of order. Chat reordering has the same limit because it PUTs the whole order. Replace that endpoint later with a move-one-chat route positioning it relative to a neighbour.

## T7: user settings

- [ ] **Depends on:** T1.
- [ ] **Change:**
  - Add `user_settings (user_id PK, revision, preferences JSONB with a typed protocol shape, appearance)`.
  - Add `GET` and revisioned `PUT /me/settings`.
  - `preferences` and `appearance` leave the fixture.
- [ ] **Unit:** 409 on a stale revision. Unknown fields are rejected.
- [ ] **Live:** toggle "send with Enter" and switch to dark appearance, restart, reload. Pass: both persist on web and desktop.

## T8: organization invites and shared spaces

- [ ] **Depends on:** T3.
- [ ] **Change:**
  - Organization invites go by email from an owner or admin. Accepting one creates an `organization_members` row with the invited role, and gives the new member a private space of their own. Invites are stored as hashed tokens with an expiry.
  - Space invites go to an organization member directly, or to an outsider by email or link. A link works once and expires after 7 days, and the owner can cancel all open links. An outsider who accepts gets a `guest` organization membership: they get no seat and no other spaces, and only their `space_members` row for that one space. A guest who later accepts an organization invite becomes a full member and keeps their spaces.
  - Add routes to remove a member from an organization or a space and to leave either. Owners can neither be removed nor leave. Removal from the organization cascades to every space membership.
  - `openInvites` comes from the database.
- [ ] **Live:**
  - Use two real test identities. A invites B to A's organization, B accepts, and A adds B to a space.
  - Pass: B sees that space's bots and threads with B's own read state, and does not see A's other spaces.
  - A removes B from the organization. Pass: B gets 404 on the space and its bots.

## T9: delete the mock

- [ ] **Depends on:** all of the above.
- [ ] **Change:**
  - Catalog namespaces (`templates`, provider lists in `models`, `voice`, `integrations`) become static server data.
  - User-owned settings in those namespaces get their own tables in separate PRs, planned when each settings page gets a backend.
  - Delete `mock_api.rs`, the document patch route, `fixtures/workspace.json`, `app/src/lib/fixtures.ts`, `WorkspaceState` and `WorkspaceDecoder`.
- [ ] **Result:** `rg fixtures app/src` and the OpenAPI document show no mock routes.

## Settled from the product's existing behaviour

- **Shared space contents.** Every member of a space sees and can change its bots, chats, memory and routines. Each person keeps their own models, connected accounts, vault and approval rules. A bot uses the accounts of whoever messaged it.
- **Bot sections** are per user per space.
- **Leaving a space.** Bots, chats and routines made by the person who leaves pass to the space owner, and their routines are paused.

## Open decision

- **How a request names its organization.** Either in the path (`/orgs/{id}/…`) or in a header. This must be settled in T1.

## Unproven

- None of the perf baselines have been measured.
- Desktop decoding of the new id formats is only proven by each PR's live check.
