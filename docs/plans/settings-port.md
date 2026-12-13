# Settings: port the reference screens and their backend

The reference app (`rakazo`, `apps/web/src/pages/settings/**`, `pages/model-settings/**`, `components/settings/**`) is the spec: every screen, row, control, condition, state and line of copy comes from it, with its file:line. Nothing is invented, nothing it has is dropped. Each screen reads and writes real `pairidaezad` routes (contract in `protocol`, rows in PostgreSQL); the mock documents and every `needsServer` stub on it are deleted in the same PR. The gap inventory is `agent://SettingsGapReference` (2026-12-14).

Each PR: the screen ported with the reference's conditions, its backend, route tests, NSH tests and `api-acceptance` scenarios, `record:api`, `mise verify`.

## Status, 2026-12-14 (nothing committed)

Code for S1–S13 is in the tree. Verification, in the order `mise verify` runs it:

| Check | State |
|---|---|
| `mise check` | passes |
| `mise run test:rust` | passes, 516 of 516 |
| `mise run record:api` | every scenario passes; recordings are fresh |
| `mise run test:desktop` | passes, every file. Fixed on the way: `ollama` in the catalog; test model `deepseek-v4.1-flash`; an answered introduction reached the model with no user turn (fixed as the reference does, regression flow `an_answered_introduction_gets_a_reply`); unlabeled name and API-key inputs; Escape in rename fields (bound with `keymap`); Escape closing busy settings; export list pushing its buttons off screen (scrolls in `max-h-80` like the reference); a pending deployment-model save; stale or racing test steps |
| `mise run test:web` | passes, every file. Scenarios now read what the pages read (every Settings test opens at General: `settings_session`), wait for a new bot's introduction and reply, and pick the test model; `bot_reply` no longer takes an answered question's update for a reply. Once seen: "Stop puts the run in Recent" hung in `openChat` for 30 s, then passed on the rerun |
| `mise run test:mobile` (Android) | passes, every file |
| `mise verify` | passes: check, Rust, desktop, web and Android (2026-12-15) |

Fixed while verifying: the PostgreSQL daemon allows 400 connections (24 parallel Rust tests exhausted 100); `SelectField` dropped choices whose value is `""` (the admin page's Default provider); the phone settings journey follows the tab strip; the organization journeys name the Members row by its label and count and no longer depend on another test's log events; `spaces-page` reads each space override with its own contract; the `vault-import` scenario, which no browser test replays, is gone.

Open beyond this plan: the subscription sign-ins (`settings-models.md` M2, M2a, M2b) are unproven against real accounts and stay so, and the route tests that start real ChatGPT and Copilot device-code sign-ins are still in `crates/pairidaezad/src/server/tests.rs`.

| PR | Screen | Backend it needs |
|---|---|---|
| S1 | Shell: dialog size, sidebar, narrow tab strip with prev/next, header, busy lock, section availability and order, `Computers & phones` | none |
| S2 | Models (rest of `settings-models.md` M3): catalog, roles with approval-mode and computer-use conditions, media models, providers, provider and model pages, sign-in steps | catalog, media models, organization models, probe routes; `models` document deleted |
| S3 | Admin defaults page (`pages/auth/AdminPage.tsx`, `AdminDefaultsPage.tsx`) | deployment default model route, admin role |
| S4 | General: account name, appearance, bot style, app icon, density, language, timezone, chat, notifications, trusted sites, security, API keys, MCP clients, data | profile, preferences, API keys, MCP clients, export and import routes |
| S5 | Approvals: mode, spending limit, rules | approval mode, rules, spending limit routes |
| S6 | Vault: items, provider logins, credential providers, bot email addresses, identity confirmation | vault items sealed per space |
| S7 | Memory: shared memory per space with its page, memory provider | shared notes and memory provider routes |
| S8 | Voice | voice provider and voice routes, sample playback |
| S9 | Computers & phones: phone access, cloud computer, sizes, devices, unavailable hint | computer settings and devices routes |
| S10 | Organization: name, members with allowed domains, models, shared logins, activity log, delete | membership (`membership.md`), audit log, shared logins |
| S11 | Spaces: list, space page (name, members, policies, settings for this space, bots export, delete) | space policies, overrides (`/spaces/{id}/models` exists), members and invites |
| S12 | Usage: plan block, space filter, stats, chart, tables | usage queries |
| S13 | Wallet, Messaging, Billing, Labs, Updates (changelog link) | each one's routes |

## S3: admin defaults (implemented, uncommitted)

- Admins: accounts whose verified email `PAIRIDAEZA_ADMIN_EMAILS` names (rakazo `auth/admins.ts`); the test stack names `TEST_USER_EMAIL`.
- `GET`/`PUT /admin/deployment-model` (403 for anyone else): provider, model, key sealed under the `deployment` keyring, `keySaved`. A run whose person chose no main model (no bot model, no organization model) calls it; `GET /me/models` answers it as `deploymentPrimary`, which the main role's empty row names and `mainChoice` reads.
- `/admin` and `/admin/defaults` open from the browser's address (webui serves the app there); the pages leave for the app on 403.

UNPORTED:

- Desktop and mobile reach no admin page: the reference reaches them only by address, and these apps have none.
- `/admin`'s Free access, Plugin submissions and Shared bots links, release freshness notice and server update section: none of those features exist here.
- Server defaults' MCP default clients and Bot computers: no deployment MCP clients or computer settings routes yet (S9 for computers).
- The key check before saving (`verifyCatalogProviderApiKey`, `modelConnectionCheck`): organization models save unchecked too; one check for both is unwritten.
- Each provider offers only the catalog's recommended model: the catalog lists one per provider.
- `deploymentPrimary` of the approval and computer roles, `deploymentIncluded`, credits: those come from server-configured role defaults and billing, which do not exist.
- `hostCredentialProvider` ("Uses this server's own {source} credentials"): set in the reference only for a model configured in the server's environment running on host credentials (e.g. AWS IAM); every model here runs on a saved key or sign-in.

## S7: memory (implemented, uncommitted)

- Shared memory: `memory_documents`, one row per space and path, content sealed under the space's keyring, `revision` counted per save. `GET /spaces/{id}/memory`, `PUT /spaces/{id}/memory/{document}` (409 when `expectedRevision` is not the stored one: the conflict notice), `DELETE` (400 for `MEMORY.md`), `POST …/download-token` then `GET /memory/download?token=` (one-time, five minutes, while the person still belongs to the space). Members only; anyone else gets 404.
- Memory provider: `memory_providers`, one per person with no space (the account's) and one per person and space (a space's own), settings in JSONB, secrets sealed under the user's keyring or the space's. `GET /memory/providers` (the descriptors, `pairidaezad-engine/src/memory_providers.json`), `GET`/`PUT`/`PATCH`/`DELETE /me/memory/provider`, `PUT /me/memory/provider/scope`, and the same under `/spaces/{id}/memory/provider`. The server checks the settings as the form does (`provider-settings-form.ts`): only fields of the provider, shown ones kept, choices, required, lengths; an empty secret keeps the stored one while no `scopesSecrets` field changed.
- The `memory` mock document and `fixtures/memory.json` are deleted. The test seed's memory (`.mise/lib/seed-test-memory.json`) is written by `import_test_memory` as the Chief of Staff's memory tool writes it.

UNPORTED:

- A field's `checks` patterns are checked by the form only: they are JavaScript regular expressions with lookahead (`^(?!pairidaeza-shared$)(?!bot-)`), which the workspace's `regex` does not read, and adding another engine is a `Cargo.toml` change.
- The provider's connection probe, address classification and private-endpoint refusal (`prepareMemoryProviderConnection`, `classifyMemoryProviderSettings`): no memory provider client exists here to probe with.
- `expectedConnection` / `expectedEmpty` and `connectionVersion`: the reference's settings page never sends them.
- A space's own provider has routes but no page: the reference shows it inside a space's override row (`SpaceSettingOverrides`), which is S11.
- Bot memory, private member memory, the memory budget, suggestions, scratchpad and `exportMarkdown`: other screens (bot panel), not Settings > Memory. Nothing writes shared memory yet but the seed: the bots' memory tool is runtime work.
- The skeleton is a muted block (no `Skeleton` component here); Delete shows the app's `trash` icon (no `trash-2`).

## S8: voice (implemented, uncommitted)

- Connections: `voice_connections`, one per person and provider, account-wide; the secret (key, the model connection it uses, the self-hosted server's settings, or nothing for a keyless provider) sealed under the user's keyring. `voice_preferences`: each copy's choice per connection (the account's, or a space's own for a member): voice, speech model, which one it speaks with.
- Routes: `GET /voice/catalog` (the providers, with the caller's model connections for xAI and OpenRouter), `GET /me/voice/credentials`, `GET /me/voice/status`, `PUT /me/voice/voice`, `PUT`/`DELETE /me/voice/providers/{provider}` (the key is checked with the provider and a voice picked from its list), `GET …/{provider}/voices`, `GET …/{provider}/models`, `PUT …/{provider}/speech-model`, `POST /me/voice/speak` (audio, `x-voice-id` when the server used another voice); the same but disconnect under `/spaces/{id}/voice/…`. Members only; anyone else gets 404.
- Providers (`pairidaezad-engine/src/voice/providers.rs`): Server (Mac) `say`, ElevenLabs, OpenAI, Cartesia, Fish Audio, xAI, OpenRouter, Self-hosted (OpenAI-compatible). Route tests speak through a self-hosted server on a local port, as the model probe test does.
- Detect call language automatically: the `callAutoLanguage` preference. The `voice` mock document and `fixtures/voice.json` are deleted; the mock-transport tests (`api-test-app.tsx`) run on the language preference, trusted sites and `MEMORY.md`'s revision check.

UNPORTED:

- The sample in UI journeys and `api-acceptance`: the test stack has a key only for Ollama Cloud, which has no speech endpoints; the journey checks the refusal of an unreachable self-hosted server instead.
- Transcription, calls, dictation, `prepare`/utterances and spoken summaries: other screens; the providers' `transcribe` and the `languages` filter are not called here.
- A Models sign-in from Voice (`useModelOAuthSignIn`): neither xAI nor OpenRouter has a sign-in in this catalog, so `modelSignIn` is never set; the page offers model connections only.
- Deployment voice, speech allowance, speech cost and AI consent (`includedVoice`, `withSpeechCost`, `hasCredentialVoiceConsent`): no billing, deployment voice or consent records exist.
- The private-endpoint gate on Self-hosted (`MCP_ALLOW_PRIVATE_ENDPOINT`, public-host allowlist) and the model provider allowlist: no such configuration; model connections to OpenAI-compatible endpoints take any address too. Link-local and metadata hosts are refused, and a key needs HTTPS off private networks.
- The zero-data-retention refusal of a borrowed model connection: connections here carry no such flag.
- `FISH_TTS_MODEL` / `FISH_ASR_MODEL`: the engine reads no environment; Fish uses the connection's model, else `s2.1-pro`.
- The voice listing cache (`voiceCatalogCache`) and Fish's concurrent public pages: performance only; pages are read in turn.
- The call-in-progress guard on the sample (`useCallSession`): there are no calls.
- The Scripted provider: a test fixture, which tests here do not use.
- A space's own voice has routes but no page, and starting or ending the `voice` override: S11.

## S9: computers (implemented, uncommitted)

- `GET /me/computers`: the deployment's `sandboxProvider` (`none`: no sandbox provider runs computers here) and `computerSettingsEnabled` (`PAIRIDAEZA_COMPUTER_SETTINGS_ENABLED`, rakazo `COMPUTER_SETTINGS_ENABLED`; the test stack turns it on). The page and Check again read it (rakazo `Me`).
- Devices: `user_devices`, the computers and phones a person paired (an Android phone pairs as a phone), only the token's SHA-256 kept. `POST /me/devices` pairs one (201 with the token once; 409 at ten of a kind, rakazo `USER_DEVICE_LIMIT`, under a lock on the person's row), `GET /me/devices` lists them as `devices` and `phones`, `DELETE /me/devices/{id}` removes one. Another person's id is 404.
- The page (SettingsOverlay.tsx:476-495): the unavailable hint with Check again, its failure and recovered states and the four-second hold (ComputersUnavailableHint.tsx, SettingsOverlay.tsx:135-193), Your devices with its load failure, empty line, rows and Remove (ComputerDeviceSettings.tsx:77-225). The section is offered by SettingsOverlay.tsx:146-156. The `computer` mock document and `fixtures/computer.json` are deleted.

UNPORTED:

- Phone access and pairing (`PhonePairingSettings.tsx`), the `Computers & phones` label and its keywords (settings-nav.ts:70-79): they need the desktop app's local server and its `phoneAccess` bridge; these apps have none, so `phoneAccess` is always null, as in the reference's browser.
- This computer's switch and the plain-HTTP line (`useThisComputer`): the desktop bridge's `device` and `computer` APIs do not exist here.
- The cloud computer group: its provider form (`ComputerProviderSettings`) renders nothing without providers (ComputerProviderSettings.tsx:116) and no sandbox provider exists here; its Size row (`CloudComputerSizes`) reads null where a plan does not price sizes (billing.ts:692) and there is no billing. A space's size is S11.
- A device's connection, binding to bots, and token sign-in (`connect`, `self`, browser egress, session tying): no device hub or desktop client exists, so every device lists as Offline and nothing reads its token. The pairing key (`pairingKey`, its HMAC secret and `PAIRING_KEY_TAKEN`), the sign-in session check and the security event of a pairing: bearer tokens carry no server session here and there is no audit log yet (S10).
- Check again reads `/me/computers` without `rakazo`'s separate health check: the route's answer already says the server is up.

## S10: organization (implemented, uncommitted)

- Members: `GET /orgs/{org}/members` (owner, admins, members; open invitations and allowed domains for managers), `PUT …/members/{id}/role` (admin or member; the owner never changes; a demoted admin's invitations are cancelled), `DELETE …/members/{id}` (never the owner or oneself; spaces they own pass to the remover). Members get 403 on managing routes, outsiders 404.
- Invitations: `organization_invitations`, one per address, seven days. The link's random token is found by its SHA-256 and sealed under the organization keyring so Copy invite link works again. `POST /orgs/{org}/invitations` answers the link (`PAIRIDAEZA_WEB_URL/join/<token>`), `DELETE …/invitations/{id}` cancels, `GET /invitations/{token}` previews and `POST /invitations/{token}/accept` joins with a "Personal" space of one's own (only the invited address, on an allowed domain).
- Allowed domains: `organizations.allowed_domains`, `POST /orgs/{org}/allowed-domains`, `DELETE …/allowed-domains/{domain}` (rakazo `normalizeAllowedDomain`, at most 20).
- Activity log: `audit_events` (no foreign keys: it outlives people and the organization). Written in the change's transaction under rakazo's names: `organization.created`, `.renamed`, `.deleted`, `.member.joined`, `.member.role_changed`, `.member.removed`, `.invitation.created`, `.invitation.cancelled`, `.allowed_domains.updated`, `audit_log.exported`. `GET /orgs/{org}/audit-events?cursor&limit` (members read their own events), `POST …/audit-events/export-token`, `GET /audit-events/export?token=` (JSON Lines).
- Shared logins: `organization_logins` and their bot grants; `GET`/`POST /orgs/{org}/shared-logins`, `PUT …/{id}/agents` (409 when `expectedBotIds` is stale), `DELETE …/{id}/session`, `DELETE …/{id}`; owners and admins only.
- The Organization options menu sits in the dialog header on the main page (`SettingsSection.headerAction`); leaving the section resets its page. `/join/<token>` (rakazo `JoinOrganization.tsx`) opens from the browser's address; webui serves the app there.

UNPORTED:

- Invitation email, its daily limits and the verified-email requirement: nothing sends email here; the invite copies its link (the reference's unsent path).
- Desktop and mobile reach no join page: the reference reaches it only by address, and these apps have none.
- A UI journey through `/join`: accepting needs a second identity, which the recorded test stack does not have; route tests cover it.
- Shared login sign-in, saved sessions and therefore Add login: no protected browser runs here, so `signInAvailable` is false, as in the reference without one.
- On removal, bots, chats and routines changing hands and routines pausing (`membership.md` Leaving); events' space, run, thread, IP and user agent; non-success outcomes; metadata values are text.
- Server error words in the app: requests carry only the status, so the reference's fallbacks show.

## S11: spaces (implemented, uncommitted)

- Members: `GET /spaces/{id}/members` (members, open invite count, who in the organization could be added, for owners), `POST …/members` adds an organization member, `DELETE …/members/{user}` removes one (owners only; never the owner), `POST …/leave` answers the space the leaver lands in. Outsiders and other organizations' members get 404.
- Invites: `space_invites`, random token found by its SHA-256, at most 20 open (`SPACE_INVITES_OPEN_MAX`). `POST /spaces/{id}/invites` answers `PAIRIDAEZA_WEB_URL/invite/<token>`, `DELETE …/invites` cancels every open one, `GET /space-invites/{token}` previews, `POST …/accept` joins. `/invite/<token>` (rakazo `InviteSpace`) opens from the browser's address as `/join` does; webui serves the app there.
- Policy: `GET`/`PUT /spaces/{id}/policy` (rakazo `space-policy.ts`): same model for every bot, members can create bots, limit tools. The locked model is checked as rakazo `space-policy.ts:40-63` does, and a run in the space uses it ahead of the bot's and the person's (rakazo `run-model.ts:761-773,815-817`).
- Overrides: `GET`/`PUT /spaces/{id}/{models,voice,approvals,vault}` (`{ overridden }`) and the memory provider; each customized setting opens its account panel scoped to the space.
- Export: `POST /spaces/{id}/bots/export-token`, `GET /bots/export?token=` downloads a zip named by `bot_export_paths`.
- App: Settings > Spaces (list, New private space, Manage), the space page (name, Members, Policies, Settings for this Space, Bots export, Delete space), `?settings=spaces&space=<id>` deep link, the roster's Settings opens the space page. `SpaceSettings.tsx` and its fixture calls are gone.

UNPORTED:

- Computer size row: no computer sizes here (S9).
- Space media models: no route for them.
- Limit tools lists nothing: no tool connections exist yet.
- Invite by email: nothing sends email; the link is copied.
- On leave or removal, bots and runs changing hands (`membership.md` Leaving).
- Export of memory and files, and the size refusal (422): bots only.
- Voice disconnect inside a space: account only.
- The space Models page's approval mode uses the account's.
- A UI journey through `/invite`: accepting needs a second identity; route tests cover it.

## S12: usage (implemented, uncommitted)

- Recording: each model call a run makes is a row of `run_usage` (provider, model, input, output, total and cached tokens, cost when its whole charge is known; a figure the provider did not report stays null). Rig reports each finished call (`MultiTurnStreamItem::CompletionCall`); `bot-runtime-rig` passes it on as `RunEvent::Used`, the worker records it through the host's `RunStore::record_usage` under the run's fence, on the model `record_model` recorded (`InsertRunUsage`). Rows keep no foreign key to runs, bots or routines, so usage still adds up after they are deleted (rakazo `usage_records`).
- `GET /me/usage?range&spaceId&botId&provider&model` (rakazo `usage.breakdown`, `usage-breakdown.ts`): the caller's own calls in the spaces they belong to (another space is 404), days cut in their time zone (UTC when unset or unknown); totals, models, routines and each day, a month per point for an all-time history over two months; the bot and model lists cover the range whatever is selected. Engine service `Usage`.
- Page (UsageSettingsPanel.tsx:39-377): Space filter when more than one space with All Spaces, Bot, Model, Date range; a read per selection keeping the previous answer while the next loads; Loading usage…, Could not load usage., No usage for this selection.; Runs, Tokens (with `+` when partial), Cost; Usage over time bars and axis; the model table; the routine table with Chats and other work; model names from the catalog and media models with the Unlisted model / Model name unavailable / Loading model name… fallbacks; the panel takes the focus as the section opens (SettingsOverlay.tsx:199-201, 295-297). The `usage` mock document, `fixtures/usage.json` and the page's client-side filter are deleted.

UNPORTED:

- The plan block (PlanUsage.tsx): the included usage meter, credits and Images and video read billing status (`planUsage`, `modelCreditsUsd`, `media`), which does not exist; each subscription's allowance windows with refresh, Showing last reading and Allowance unavailable right now. read the subscription providers' usage endpoints (`usage.limits`), which this server does not call. With none of them, PlanUsage.tsx:226 renders nothing, so the page has no plan block. The account menu's usage hint (`useUsageHint`) goes with it.
- `unpricedCalls`: the reference page never shows it.
- Media calls (images and video on a person's key): nothing makes them here yet, so no row has a media operation kind.
- Delegated runs counted under the routine that started the chain (`delegatedFromRunId`): runs here are never delegated.
- The 30-second cache of each selection (`staleTime`): a selection read again is read from the server.
- A failed catalog read and a failed read of the person's model connections both show Model name unavailable: the models page reads them together.
- The panel is a keyboard stop (`focusable`): NSH has no focus target outside the Tab order like `tabIndex={-1}`.

## S13: labs, updates, messaging, wallet, billing (implemented, uncommitted)

- Labs: `user_preferences.labs`, the features a person turned on in Labs' order (rakazo `User.labs`, `LAB_FEATURES`). `GET /me/preferences` answers `labs`; `PATCH /me/preferences` takes `labToggle: { feature, enabled }` and changes that one feature (rakazo `preferences.update({ labToggle })`, `withLab`). The page (LabsSettingsPanel.tsx:23-59): Mail, Calendar, Tasks, CRM and Short texts with their lines; a switch shows at once, every switch waits for the save, a refused save goes back with Couldn't update Labs (shell-overlays.tsx:235-249). Nav after Usage (settings-nav.ts:109).
- Updates: desktop only (S1). UNPORTED: the Changelog link beside the version (DesktopUpdates.tsx:178-188) opens rakazo's own changelog site (`CHANGELOG_URL`); Pairidaeza has no changelog page to point it at.
- Fixed on the way: `ListRecentPayments` bound its limit as `int4` where PostgreSQL reads `LIMIT` as `int8`, so `GET /me/spending-limit/payments` failed (S5). Tests whose expectations predate a deliberate change were updated: `callAutoLanguage` (S8) and `labs` in the preference defaults, `deploymentPrimary` (S3) in `/me/models`, and the mock document test patches `defaultModel` now that `approvalMode` has its own routes (S5).

UNPORTED:

- Labs is hidden in rakazo when its deployment turns every feature on for everyone (`DEPLOYMENT_LABS`, `labsAvailable`, routes/shared.ts:63-67): this server has no deployment labs, so every feature is the person's choice and Labs always shows. What each feature turns on (mail, calendar, board, collections, short replies): none of those apps exist here; the switches only save the choice.
- Updates' `state.message` from the desktop bridge and the update toast and sidebar prompt (`DesktopUpdatesProvider`, `useSidebarUpdate`): NSH's updater reports no message, and those are shell, not Settings.
- Messaging (MessagingSettingsPanel.tsx, ExternalConversationSettings.tsx, PeerMessagesOverlay.tsx) and its nav entry: rakazo shows them only while a messaging surface is mounted (`messaging.status.enabled`, messaging-runtime.ts:74; SettingsOverlay.tsx:159,172,466; shell-overlays.tsx:82). Requests, chat-app groups, bot connections and outside conversations all arrive through chat-app platforms (Sendblue, Telegram, Slack and their installations); this server mounts none, so the section stays hidden as there and none of its routes exist.
- Wallet (PaymentWalletSettingsPanel.tsx) and its nav entry: shown only with a payment wallet provider (`paymentWalletProvider`, routes/shared.ts:125-127; SettingsOverlay.tsx:160,173,467). No payment provider exists here, so Wallet stays hidden; its connect, sign-in polling and disconnect need that provider.
- Billing (BillingSettingsPanel.tsx, `ModelCreditsSettings`) and its nav entry, the Spaces list's plan link and Usage's upgrade link: shown only on billing deployments (`billingEnabled`, routes/shared.ts:113; SettingsOverlay.tsx:162,171,449-452,490,503). No plan billing exists here, so Billing stays hidden; its status, portal and model credits need a billing provider.
