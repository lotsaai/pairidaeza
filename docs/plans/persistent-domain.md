# Persistent domain model for pairidaezad

## Goal

Replace the fixture `workspace` document with a persistent domain model, then delete the mock document API (`crates/pairidaezad/src/mock_api.rs`, `PATCH /data/documents/{namespace}`, `app/src/lib/fixtures.ts`). The fixture document is a UI snapshot, not a model. Nothing below is derived from its keys.

## Done

- **Contract order for every following PR (messages, runs, tools).** Define the domain contract in `bot-runtime` first (types plus the state-access trait the run needs), then implement it in the matching `pairidaezad-engine` service (`Tenancy`, `Bots`, `Transcripts`, `Credentials` or `KeyManagement`), which maps to and from the `protocol` wire types. `protocol` keeps only the HTTP contract. No service calls another; operations whose effects cross services are `Engine` methods.
- **T1, T2, T3, T4: implemented.** **T5 units 1, 2, 3, 4, 5: implemented.**
- **Differences from the original plan:**
  - T2 kept all existing bot ids, because every stored id was already a UUIDv7.
  - Only an organization's default space gets the default bot; spaces created later start empty.
  - Organization management covers create, rename and delete. The client offers only rename, delete and switching, because no screen creates organizations yet.
  - The active organization is a per-user client setting, saved under `pairidaeza.activeOrganization`.
  - T4 has no `chat_groups` table: a group is a thread with a name (`threads.bot_id` XOR `threads.name`), and a bot's own thread has the bot's id. Per-user state is one `thread_states` row (pinned, archived, unread, unread marker, snooze, section, position) instead of `thread_reads` plus a section assignment table; sections are `sections`, per user per space. `preview` and `time` stay empty until T5. Sidebar order is the caller's `position`, with never-reordered chats first, newest first.
  - T5 unit 3 stores model keys in `model_credentials`, one row per user per model connection (the client's connection id), not per provider, with the provider and, for OpenAI-compatible connections, the base URL. The key is sealed under the user's keyring `user.<user id>`, which a trigger deletes with the user. `PUT` and `DELETE /me/credentials/{id}` write it; nothing reads it back over HTTP. The Models page sends a typed key there before saving its connection, and deletes it on Disconnect; the connection records themselves stay in the mock `models` document. The `reseal-messages` command is now `reseal`, covering messages and keys.
  - T5 units 4 and 5 follow `docs/plans/bot-runtime.md`: the run rules and the worker live in `bot-runtime-rig`, and `pairidaezad-engine` hosts them. The client follows a chat's events over SSE (`GET /chats/{id}/events`, through `webui` in the browser), shows a reply as it is written, and shows a failed run with a retry; the stand-in replies are deleted. Run tests replay model flows recorded once from the real provider (`mise run record:model-flows`); UI tests run against the real test model, and the browser UI tests replay recordings `api-acceptance` makes from the real API in the same run.
- **Still mock-backed until `membership.md` lands:** space invites, removing a member and leaving a space. These still write the `spaces` field of the mock document. The real API refuses those writes, so the actions show a failure.

## Remaining work

Each remaining piece is its own plan, sized by the design it needs rather than by the tables it adds. The mock document is deleted last, once nothing reads it.

| Plan | Scope | Design it must settle | Depends on |
|---|---|---|---|
| `routines.md` | A bot repeats a task on a schedule: Run now, pause and resume, history | Who owns scheduling (the runtime owns all queueing), cron and timezone, missed slots after downtime, one fire per slot, the failure pause, where a routine's output goes, whether a bot can schedule its own routines | `bot-runtime.md` steps 1 to 4 |
| Activity: done as `routines.md` R6 | `GET /spaces/{id}/runs`, the space change stream and the Activity view | Settled in R6 | `routines.md` |
| `client-state.md` | The client on signals only (was T6) | No recorded status; its first step is an audit | T1 |
| `user-settings.md` | Preferences and appearance per user (was T7) | None beyond the shape | T1 |
| `membership.md` | Invites, guests, removal and leaving (was T8) | Email delivery, which nothing sends today; handing a leaver's bots, chats and routines to the owner | T3, `routines.md` |
| Settings backends: models (`settings-models.md`) | Model connections, roles, catalog, probe and OAuth sign-in leave the `models` document | Decisions recorded in the plan | none |
| Organization models (not written) | Org-wide model connections an admin adds for every member (`organization` in the `models` document); the reference's `OrganizationModelConnection` | Who may add one; how a member's run picks it against their own connections; sealing under the organization's keyring | `settings-models.md` |
| Deployment model (S3, implemented) | The deployment's own default model and key, `deployment_model`, the key sealed under the `deployment` keyring; the reference's `DeploymentSettings` | Admins are the verified emails `PAIRIDAEZA_ADMIN_EMAILS` names (rakazo `RAKAZO_ADMIN_EMAILS`) | `settings-port.md` |
| Media models (not written) | Image and video model choice (`media` in the `models` document) | Which providers Rig reaches for images and video; what runs them, since no tool generates media today | `settings-models.md` |
| Other settings backends (not written) | Voice and integrations, still in the mock; catalogs become server data | One plan per page; each decides its tables and which settings follow the person into a space | none |
| Delete the mock | `mock_api.rs`, the document patch route, `fixtures/workspace.json`, `app/src/lib/fixtures.ts`, `WorkspaceState`, `WorkspaceDecoder`. Pages stay until a plan moves them | None: by then it is deletion only | every plan above |

```mermaid
flowchart LR
  R[routines] --> A[activity]
  R --> M[membership]
  A --> D[delete the mock]
  M --> D
  C[client state] --> D
  U[user settings] --> D
  S[settings backends] --> D
```

Every plan follows the existing boundaries: `pairidaezad` owns HTTP, JWT and OpenAPI; `pairidaezad-engine` owns settings, authorization and the runtime's host; `bot-runtime-rig` owns conversation and run rules; `pairidaezad-storage` owns migrations and generated queries; `protocol` owns contracts. Every PR ends with `mise verify`.

## Verification still owed by the finished work

Each plan's PRs carry unit, live and perf boxes. These are owed by T1 to T5 and are not recorded as run:

- **Live:** restart persistence of tenancy ids, bots, spaces and sidebar state; send messages and a reply, restart, reopen (same order, same quote, preview updated); search an inflected word; a real model reply that streams and survives a restart.
- **Perf**, each against a trunk baseline measured first: `GET /api/v1/data/bootstrap` median over 20 warm requests; `GET /chats` p95 with 200 threads (fail above 50 ms); first page of a 10,000-message thread (fail above 30 ms p95); search over 10,000 messages in one space; claim latency with 1,000 queued runs.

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
  users ||--|| user_settings : has
```

- **Identity.** `users` maps a verified `(issuer, subject)` to a server UUIDv7 `id`. Every other table references `users.id`. Name and email are refreshed from verified userinfo, so other members can be shown.
- **Tenancy.** The organization is the tenant. Every tenant-owned row carries `organization_id`. Child tables reference their parent with a composite foreign key, for example `space_members (space_id, organization_id) → spaces (id, organization_id)` and `bots (space_id, organization_id) → spaces (id, organization_id)`, so the database rejects a row that crosses organizations. Spaces are privacy subdivisions inside one organization, never across organizations. Each user gets a personal organization and a default space on first bootstrap.
- **Authorization.** There are two checks, each made once in the engine. First, the caller has an `organization_members` row for the request's organization (roles `owner`, `admin`, `member`, `guest`). Second, the caller has a `space_members` row for the resource's space (roles `owner`, `member`). A `guest` is someone from outside the organization invited into one space; they have no seat and see only the spaces they belong to. `space_members (organization_id, user_id)` references `organization_members`, so removing someone from the organization removes their space memberships by cascade. Every query is scoped by `organization_id` first.
- **Bots** belong to a space and record the user who created them. Their ids are global, not owner-scoped.
- **Threads.** A thread is either a bot's own thread or a group (CHECK: `bot_id` XOR `name`). A bot's own thread has the bot's id.
- **Per-user state.** Pin, archive, unread and its marker, snooze, section and sidebar position belong to one user for one thread, in one `thread_states` row. Sections are per user per space, because a shared bot can sit in different sections for different users.
- **Messages** are append-only rows ordered by UUIDv7 id, with no sequence column. `blocks` holds the typed message body, with optional `bot_id`, `run_id` and `reply_to_message_id`. Date dividers are presentation and are never stored.
- **Read model.** The client's `Chat` (`crates/app/src/documents/workspace.rs:18-51`) is computed by the server from the thread, the group, the caller's read state and the latest message. `title`, `preview` and `time` are never stored.
- **Settings.** Preferences and appearance are per user (`user_settings`), not per space. The active organization is client session state.

## Settled from the product's existing behaviour

- **Shared space contents.** Every member of a space sees and can change its bots, chats, memory and routines. Each person keeps their own models, connected accounts, vault and approval rules. A bot uses the accounts of whoever messaged it.
- **Bot sections** are per user per space.
- **Leaving a space.** Bots, chats and routines made by the person who leaves pass to the space owner, and their routines are paused.

## Settled

- **How a request names its organization:** in the path (`/orgs/{id}/…`).

## Unproven

- None of the perf baselines have been measured.
- Desktop decoding of the new id formats is only proven by each PR's live check.
