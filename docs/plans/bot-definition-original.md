# Shared implementation contract

User approved authenticated PostgreSQL persistence plus migrating existing bot create/edit UI, preserving reference durable bot configuration. No execution, provisioning, new conversations subsystem or scheduling. Other app data stays mock. Use /Users/ivan/.omp/plugins/node_modules/@casualjim/pi-pstack/skills/poteto-mode/SKILL.md. Task preset is openai-codex/gpt-6.1-terra:auto, poteto-agent mapped @task; explicit per-call override rejected by host, so use configured mapping.

## Chosen data shape

bot-runtime contains BotDefinition with camelCase serde and owns bot-specific rules. It will also own Rig integration and history management; implementing execution remains outside this task. Definition fields:
- name String, trimmed nonempty max80 UTF16 code units; description String default empty max4000; instructions String default empty max20000. Do not trim instructions during save, preserve user's prompt bytes.
- color String required, reference avatar encoding hex3/hex6, hex::shape_N, or supported base64 png/jpeg/webp/gif data URL max200000. avatarSet optional enum organic/pairidaeza (local name replaces reference brand; do not add the reference project's name to code/copy). Persist encoded avatar data without degrading it.
- notifyOnFinish bool true; computerMode enum team/dedicated, default team. Replace mock private/off choices; no automatic semantic aliases.
- model Option<ModelSelection> default null, object {provider:String,id:String}, both trimmed nonempty max80/max200. null means account default. No fast/balanced/deep placeholder roles.
- thinkingLevel nullable enum off/minimal/low/medium/high/xhigh/max.
- memoryScope nullable enum isolated/shared.
- voiceId nullable string max120; autoSpeak bool false.
- teamChatAmbientEnabled bool false; teamChatRules String empty max4000.
- crossSpaceCommunication bool true; dailyCheckIns bool true; fleetManagement bool true.
- replyMode enum chat/messages default chat.
- disabledBuiltinTools string[] default [], deduplicate trimmed nonempty names <=64, preserve logical tool identifiers (no vendor tool framework types). Do not copy reference's huge tool inventory as if local implementations exist; these are stored policy identifiers, not proof tools execute.

StoredBot HTTP shape FLAT {id:string,spaceId:string,revision:number,createdAt:string,updatedAt:string,parentBotId:string|null,...BotDefinition}. Rust may use serde flatten. New ids generated server UUIDv7. Fixture ids remain existing strings (chief etc), scoped per issuer/subject; no new UUIDv4. Host persists parentBotId as relationship only, does not implement inheritance.

## HTTP contract

GET /api/bots returns StoredBot[] for authenticated owner, across their mock spaces. POST /api/bots input {spaceId:string,definition:BotDefinition,parentBotId?:string|null}, returns StoredBot status201. GET /api/bots/{id} returns StoredBot or404. PUT /api/bots/{id} input {revision:number,definition:BotDefinition}, returns StoredBot; stale revision409 with current StoredBot. No overwrite of identity/owner/space/revision from definition. Unknown field input rejected. 400 invalid,401 unauthenticated,404 absent/other owner,409 stale,500 persistence error with generic public body, preserve internal error source/log no tokens. Browser proxy supports corresponding methods with existing CSRF/origin enforcement.

Host auth uses current verified JWT iss/sub on every DB access, never request owner. Existing spaces are mock and scoped to each account's fixture docs; do not introduce or claim real shared-space membership. Validate create spaceId against owner's current mock workspace spaces. Parent must exist under same authenticated owner and same space if provided. PostgreSQL via deadpool-postgres/tokio-postgres, reuse PAIRIDAEZA_DATABASE_URL. Use existing sqlc generation configuration/task for SQL sources; no SQLc conversion of web sessions. Do not run production migrations against a shared DB without need; test in isolated database. Prefer migration at app startup consistent with sessions. No delete API beyond requested create/save/load.

## Mock-data cutover

Initialize reference-independent seed bots from existing workspace fixture once per authenticated owner, with defaults for missing definition fields and space derived from their existing 1-bot chat. Keep fixture ids stable, no destructive migration. Seed atomically on first use (owner initialization record or equivalent) so restart does not overwrite edits. Bootstrap overlays workspace.bots with StoredBot[] and reconstructs missing mock 1-bot chats for saved bots, so a newly created bot remains reachable after restart. Do not insert real bot definitions through generic workspace document patches; reject bots field there. Keep mock chats/messages independent, no generic writes can clobber bot definitions. Rename display for mock one-bot chat from durable bot name on bootstrap. Do not persist all mock documents as an extra feature.

## Frontend contract

app/src/*/state.ts Bot becomes StoredBot with flat fields. Replace apiSignal writer for bots with hydrated state that does not PATCH workspace.bots. Central typed parsing for unknown HTTP bot data; no unchecked casts at network boundary. API bootstrap hydration may register a parser for bots field or a minimal read-only API state helper. All loaded bot fields must survive edit/save. Existing settings switches/inputs save to typed API, per-bot requests serialized with expected revision and pending edits not lost. Show failures with existing apiError flow or inline error, never claim saved before ack. Conflicts not blindly overwrite another client's record. createBot becomes async; server owns ID; callers await before opening existing mock chat. Update every call via LSP. Template creation must submit instructions in initial definition, not create then fire-and-forget update. Retain existing mock chats/messages after acknowledged create. Reconstruct reachability via bootstrap server side.

Replace placeholder model choices with actual configured provider/model pairs (or direct paired fields if necessary) plus Account default. No partial pair. Computer settings now team/dedicated; preserve existing Shared/Private labels if meanings match, remove Off control. Existing fixtures all team/default, so migration is lossless for seed data. No new complete settings UI for currently unexposed policies; preserve them through existing editor. Image avatar values should render as Image, not CSS backgroundColor. Existing hex rendering remains. Do not silently corrupt shape encodings when deriving bubble/name colors.

## Crate boundaries

Accepted architecture, not a claim that these dependencies are already implemented:

- `pairidaezad` owns HTTP transport, authentication, request parsing, response mapping, and startup configuration. It calls `pairidaezad-engine`, not storage directly.
- `pairidaezad-engine` owns application orchestration and authorization. It coordinates storage and delegates bot behavior to `bot-runtime` rather than duplicating bot rules.
- `bot-runtime` owns bot behavior, configuration rules, Rig integration, and history management. History semantics belong here; PostgreSQL persistence mechanics belong in storage. Its persistence interface is not yet decided.
- `pairidaezad-storage` owns the PostgreSQL pool, migrations, sqlc-generated queries, transactions, and atomic revision checks. SQL inputs belong in `postgres/{migrations,queries}` and generated access code in `src/pgdb`, all within this crate.

The application dependency chain is `pairidaezad -> pairidaezad-engine -> pairidaezad-storage`; engine also depends on `bot-runtime`. Keep HTTP and JWT concerns out of engine and runtime. Keep PostgreSQL clients and generated query types inside storage.

These crates separate responsibilities and dependencies, not individual network operations. Do not add forwarding layers or duplicate rules merely to fill a crate.

Create migrations through `mise run migration:add <description>`, which invokes SQLx with `--reversible`. Follow `.agents/skills/database-migrations/SKILL.md`. Generate access code through `mise run generate:sql:pairidaezad-storage`. Database tests use `test-context` with isolated databases and asynchronous teardown, not `#[sqlx::test]`.

The `webui` session store remains separate. This task implements durable bot definitions, not Rig execution, history management, provisioning, or scheduling.

## File ownership

Backend owner: crates/bot-runtime/**, crates/pairidaezad-engine/**, crates/pairidaezad-storage/**, crates/pairidaezad/**, crates/protocol/**, crates/webui/src/browser.rs, Cargo.toml dependencies. PostgreSQL migrations, queries, generated code, and repository tests belong in pairidaezad-storage; application orchestration belongs in pairidaezad-engine. No UI/README/task config edits. Do not edit Cargo.lock manually.
Frontend owner: app/src/*/state.ts, app/src/lib/api.ts, new app/src/features/bots/definition.ts (or one equivalent module), app/src/features/bots/pages/NewBot.tsx, app/src/features/bots/pages/BotPanel.tsx, every TSX create/update caller, app/components/ui.tsx/colors.ts as needed, app/testing/test-app.ts and affected TSX tests. No Rust/backend fixture/task config edits. Read nsh docs/guides before UI changes and use exact .nsh/types APIs. Keep visible changes limited to async save/error feedback and removing placeholder model/mode settings.
Parent owns integration, docs, task config if needed, verification commands, Cargo.lock generation. All workers MUST SKIP builds/lint/tests/formatters mid-flight. Report exact files changed and unverified concerns. No commits, PRs, pushes, deployments.

## Acceptance

Actual PostgreSQL create and full-definition reload after reconstructing repository/app, edits retain id, stale saves409, isolation by issuer/subject, no invalid definition reaches storage, no fixture reseed overwrites edits. Existing UI create/edit and template create use typed endpoints; failure retains draft and user can retry; reload retains bot/name/instructions/config. HTTP handlers reach application persistence only through pairidaezad-engine. Engine delegates bot rules to bot-runtime; neither owns HTTP/JWT concerns or generated PostgreSQL queries. Parent runs mise tasks after both slices complete, and drives real running UI. Runtime execution is not a pass criterion.
