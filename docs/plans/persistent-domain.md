# Persistent domain model for pairidaezad

## Goal

Replace the fixture `workspace` document with a persistent domain model, then delete the mock document API (`crates/pairidaezad/src/mock_api.rs`, `PATCH /data/documents/{namespace}`, `app/src/lib/fixtures.ts`). The fixture document is a UI snapshot, not a model. Nothing below is derived from its keys.

## Done

- **Contract order for every following PR (messages, runs, tools).** Define the domain contract in `bot-runtime` first (types plus the state-access trait the run needs), then implement it in the matching `pairidaezad-engine` service (`Tenancy`, `Bots`, `Transcripts`, `Credentials` or `KeyManagement`), which maps to and from the `protocol` wire types. `protocol` keeps only the HTTP contract. No service calls another; operations whose effects cross services are `Engine` methods.
- **T1, T2, T3, T4: implemented.** **T5 units 1, 2, 3, 4, 5: implemented.**
- **Later plans, implemented:**
  - `routines.md` R1 to R6: routines, their schedule and history, and the Activity view.
  - `settings-port.md` S1 to S13, `settings-models.md` M1 to M2b and `models-port.md`: model connections and roles (account, organization, media and deployment), approvals, vault, memory, voice, computers and phones, usage, labs, organization members, invitations, allowed domains, activity log and shared logins, and each space's members, invites, policy and overrides. The `models`, `voice`, `memory`, `vault`, `computer`, `approvals` and `usage` mock documents are deleted.
  - `user-settings.md` (T7) is superseded: preferences and appearance are `user_preferences`, read and written through `GET` and `PATCH /me/preferences`.
  - `membership.md` (T8) except Leaving: organization invitations are emailed through the configured transport; space invites are links.
- **Differences from the original plan:**
  - T2 kept all existing bot ids, because every stored id was already a UUIDv7.
  - Only an organization's default space gets the default bot; spaces created later start empty.
  - Organization management covers create, rename and delete. The client offers only rename, delete and switching, because no screen creates organizations yet.
  - The active organization is a per-user client setting, saved under `pairidaeza.activeOrganization`.
  - T4 has no `chat_groups` table: a group is a thread with a name (`threads.bot_id` XOR `threads.name`), and a bot's own thread has the bot's id. Per-user state is one `thread_states` row (pinned, archived, unread, unread marker, snooze, section, position) instead of `thread_reads` plus a section assignment table; sections are `sections`, per user per space. `preview` and `time` stay empty until T5. Sidebar order is the caller's `position`, with never-reordered chats first, newest first.
  - T5 unit 3 stores model keys in `model_credentials`, one row per user per model connection (the client's connection id), not per provider, with the provider and, for OpenAI-compatible connections, the base URL. The key is sealed under the user's keyring `user.<user id>`, which a trigger deletes with the user. `PUT` and `DELETE /me/credentials/{id}` write it; nothing reads it back over HTTP. The connection records left the mock `models` document with `settings-models.md` M1. The `reseal-messages` command is now `reseal`, covering messages and keys.
  - T5 units 4 and 5 follow `docs/plans/bot-runtime.md`: the run rules and the worker live in `bot-runtime-rig`, and `pairidaezad-engine` hosts them. The client follows a chat's events over SSE (`GET /chats/{id}/events`, through `webui` in the browser), shows a reply as it is written, and shows a failed run with a retry; the stand-in replies are deleted. Run tests replay model flows recorded once from the real provider (`mise run record:model-flows`); UI tests run against the real test model, and the browser UI tests replay recordings `api-acceptance` makes from the real API in the same run.

## What the mock still serves (audit, 2026-12-17)

`MockDocuments::fixtures` (`crates/pairidaezad/src/mock_api.rs:82-93`) loads three documents. `GET /data/bootstrap` (`crates/pairidaezad/src/workspace.rs:81-97`) overlays the real account, bots, spaces, organizations, chats and sections onto `workspace` and returns all three; `PATCH /data/documents/{namespace}` writes them.

| Document key | Client owner | Writes |
|---|---|---|
| `workspace.skills` | `app/src/features/skills/state.ts` | create, edit, delete: the whole list each time |
| `workspace.pages` | `app/src/features/bots/state.ts:73-84` (bot panel) | dropped with their bot (`state.ts:206-207`) |
| `workspace.artifacts` | `app/src/features/artifacts/state.ts` | delete; dropped with their bot |
| `templates.templates` (18) | `app/src/features/integrations/templates-data.ts` | none |
| `integrations.apps`, `plugins`, `presets`, `mcpDirectory`, `previewFixture` | `app/src/features/integrations/catalog.ts` | none: catalogs |
| `integrations.connectedIds`, `accounts` | same | connect, add, rename and remove an app account |
| `integrations.installs`, `previews` | same | turn a plugin's parts on and off, sign in to its servers, preview a plugin by URL (only the fixture's URL works) |
| `integrations.servers`, `sources`, `assigned` | same | add an MCP server, add and remove a tool source, let a bot use a server |
| `workspace.defaultModel`; the fixture's `account`, `bots`, `spaces`, `organizations` | none | dead, or replaced by the overlay |

Outside the documents, the composer sends attachments as `📎 <file name>` lines of text (`app/src/features/conversations/composer-state.ts:23`); nothing uploads a file. The runtime's only tools are `ask_user` and `schedule_*` (`crates/bot-runtime-rig/src/schedule.rs`), so no bot writes a page, a file, a skill or shared memory, and no bot calls an app or an MCP server.

## Remaining work

Each row is its own plan, written and landed one at a time. The reference app's models are in its `packages/db/prisma/schema.prisma`. The mock document is deleted last, once nothing reads it.

| Plan (not written) | Scope | Reference | Design it must settle | Depends on |
|---|---|---|---|---|
| `bot-tools.md` | Tools the host gives a run beyond `ask_user` and `schedule_*`: write a page, write a file, write shared memory, call an app or an MCP server | `packages/adapters/src/runs/turn/**` | The `bot-runtime` contract for a host's tools; which tools each bot gets (`disabledBuiltinTools`, a space's Limit tools); approvals before a tool acts | none |
| `skills.md` | Settings > Skills: a person's skills, read-only plugin skills, and runs that use them | `AgentSkill` | Owner (person, space or organization) and which spaces see a skill; builtin skills; how a run loads them | `bot-tools.md` for runs; `plugins.md` for plugin skills |
| `files.md` | The Artifacts view, composer uploads and files bots make | `Artifact`: version families, size, hash, `storageKey`; an upload is an artifact | Where the bytes live (the stack has PostgreSQL, OpenBao and Mailpit, no blob store); sealing under the space's keyring; a size limit; how a message block names a file | `bot-tools.md` for files bots make |
| `pages.md` | A bot's pages in the bot panel | `Page`, `PageVersion`, `PageGrant`, `PageComment`, share links | Which of versions, sharing, grants and comments to port; a page's fate when its bot is deleted (the reference keeps it) | `bot-tools.md` |
| `catalogs.md` | The bot template directory and the integrations catalogs (apps, plugins, MCP presets and directory), served by the server; plugin preview by URL | Its template directory; `BotTemplateShare` | Shipped JSON like `pairidaezad-engine/src/catalog.json`, or rows; whether shared templates with admin approval are in scope; what a preview fetches | none |
| `app-connections.md` | Connected app accounts (Gmail, Slack, …): connect, add, rename, remove | `Connection` | Which connector service signs accounts in; sealing per person or space; who in a space a connection serves | `catalogs.md`; `bot-tools.md` for runs |
| `plugins.md` | Installed plugins, their parts and their server sign-ins | `CapabilityInstall` | Install scope (person, space, organization); what a part installs; versions and digests | `catalogs.md`, `mcp-servers.md` |
| `mcp-servers.md` | MCP servers, tool sources and which bot may use which server | `McpServer`, `McpOAuthSession`, `BotMcpServer`, `McpServerSpace` | Transports; OAuth sign-in and its sealed sessions; allowed tools per bot; what a tool source is next to a server | `bot-tools.md` |
| `membership.md` (Leaving) | A leaver's bots, chats and routines pass to the space owner and their routines pause, on leaving or removal; space invites by email | — | Settled in the plan. Today `Spaces::depart` (`crates/pairidaezad-engine/src/spaces.rs:184-199`) deletes only the membership | none |
| `client-state.md` | The client on signals only (was T6) | — | 2026-12-18: no `nsh/base` import under `app/src/features/` (the `ui` controls are in `app/src/components/`); per-feature tests for rollback, pending, retry and late answers written, `mise verify` passes. Open: the mutation proof of the 2026-12-18 tests, operator review. `mockDocument`'s queue goes with the mock | none |
| Delete the mock | `mock_api.rs`, the document routes, `fixtures/*.json`, `app/src/lib/fixtures.ts`, `WorkspaceState`, `WorkspaceDecoder`; the bootstrap answers typed data with no `documents` or `overlay`; `api-acceptance`'s `save_document` and the recordings that patch documents; the test seed's fixture bot ids; `API-INVENTORY.md` | — | None: deletion only | every plan above |

```mermaid
flowchart LR
  T[bot-tools] --> K[skills]
  T --> F[files]
  T --> P[pages]
  T --> X[mcp-servers]
  T --> A
  C[catalogs] --> A[app-connections]
  C --> G[plugins]
  X --> G
  G --> K
  K --> D[delete the mock]
  F --> D
  P --> D
  A --> D
  G --> D
  M[membership: leaving] --> D
  S[client state] --> D
```

Skills, files and pages can land their storage, routes and screens before `bot-tools.md`; only the bot's side of each waits for it.

Every plan follows the existing boundaries: `pairidaezad` owns HTTP, JWT and OpenAPI; `pairidaezad-engine` owns settings, authorization and the runtime's host; `bot-runtime-rig` owns conversation and run rules; `pairidaezad-storage` owns migrations and generated queries; `protocol` owns contracts. Every PR ends with `mise verify`.

## Domain model

```mermaid
erDiagram
  users ||--o{ organization_members : joins
  organizations ||--o{ organization_members : has
  organizations ||--o{ spaces : contains
  spaces ||--o{ space_members : has
  organization_members ||--o{ space_members : "is, within the organization"
  spaces ||--o{ bots : contains
  spaces ||--o{ sections : "per user"
  spaces ||--o{ threads : contains
  threads }o--|| bots : "bot's own thread"
  threads ||--o{ messages : holds
  threads ||--o{ thread_states : "per user: pin, archive, unread, snooze, section, position"
  threads ||--o{ tasks : asks
  tasks ||--o{ runs : executes
  bots ||--o{ routines : schedules
  users ||--|| user_preferences : has
  spaces ||--o{ skills : "planned"
  spaces ||--o{ files : "planned: uploads and bot files"
  bots ||--o{ pages : "planned"
  users ||--o{ app_connections : "planned"
  spaces ||--o{ mcp_servers : "planned"
  bots }o--o{ mcp_servers : "planned: may use"
```

- **Identity.** `users` maps a verified `(issuer, subject)` to a server UUIDv7 `id`. Every other table references `users.id`. Name and email are refreshed from verified userinfo, so other members can be shown.
- **Tenancy.** The organization is the tenant. Every tenant-owned row carries `organization_id`. Child tables reference their parent with a composite foreign key, for example `space_members (space_id, organization_id) → spaces (id, organization_id)` and `bots (space_id, organization_id) → spaces (id, organization_id)`, so the database rejects a row that crosses organizations. Spaces are privacy subdivisions inside one organization, never across organizations. Each user gets a personal organization and a default space on first bootstrap.
- **Authorization.** There are two checks, each made once in the engine. First, the caller has an `organization_members` row for the request's organization (roles `owner`, `admin`, `member`, `guest`). Second, the caller has a `space_members` row for the resource's space (roles `owner`, `member`). A `guest` is someone from outside the organization invited into one space; they have no seat and see only the spaces they belong to. `space_members (organization_id, user_id)` references `organization_members`, so removing someone from the organization removes their space memberships by cascade. Every query is scoped by `organization_id` first.
- **Bots** belong to a space and record the user who created them. Their ids are global, not owner-scoped.
- **Threads.** A thread is either a bot's own thread or a group (CHECK: `bot_id` XOR `name`). A bot's own thread has the bot's id.
- **Per-user state.** Pin, archive, unread and its marker, snooze, section and sidebar position belong to one user for one thread, in one `thread_states` row. Sections are per user per space, because a shared bot can sit in different sections for different users.
- **Messages** are append-only rows ordered by UUIDv7 id, with no sequence column. `blocks` holds the typed message body, with optional `bot_id`, `run_id` and `reply_to_message_id`. Date dividers are presentation and are never stored.
- **Read model.** The client's `Chat` (`crates/app/src/documents/workspace.rs:18-51`) is computed by the server from the thread, the group, the caller's read state and the latest message. `title`, `preview` and `time` are never stored.
- **Settings.** Preferences and appearance are per user (`user_preferences`), not per space. The active organization is client session state.

## Settled from the product's existing behaviour

- **Shared space contents.** Every member of a space sees and can change its bots, chats, memory and routines. Each person keeps their own models, connected accounts, vault and approval rules. A bot uses the accounts of whoever messaged it.
- **Bot sections** are per user per space.
- **Leaving a space.** Bots, chats and routines made by the person who leaves pass to the space owner, and their routines are paused.

## Settled

- **How a request names its organization:** in the path (`/orgs/{id}/…`).

