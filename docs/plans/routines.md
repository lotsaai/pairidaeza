# Routines

A bot repeats a task on a schedule. A person sets the instruction, one or more cron schedules and a timezone, turns the routine on or off, runs it now, and reads its history. Each fire is a run of the bot, and its reply lands in the chat the routine belongs to.

Today routines live in the mock `workspace` document. The editor takes the schedule as free text (`app/src/features/bots/pages/BotPanel.tsx:212-214`), and Run now only prepends "Just now" to a list of strings (`app/src/features/bots/state.ts:296-302`). `RunTrigger::Routine` exists (`crates/bot-runtime/src/runs.rs:400`) and `runs.routine_id` exists, but nothing writes either.

## Decisions

These follow the reference product's behaviour unless marked as a proposal. Proposals need the operator's ruling before R1 starts.

1. **Proposal: the runtime owns routines, definition included.** Firing a routine is queueing a run, and the runtime owns all queueing (`bot-runtime.md`). If the engine owned the definition and the runtime owned firing, both would write `next_run_at`. So `Runtime` gains the routine operations and the host gains a `RoutineStore`. The engine authorizes through the existing `Access` trait, as it does for chats.
2. **Proposal: the routine row is its own timer.** A worker claims a due routine with a compare-and-set on `next_run_at` (`FOR UPDATE SKIP LOCKED`), then queues its run and writes the next slot, all in one unit of work. The alternative, a queued run with a future `wake_at` per routine, is rejected. `busy` would count it, so messages sent to the bot would be steered into a routine that has not started. Activity would list runs that have not happened. And the task would hold a prompt copy to keep in step with every edit.
3. **One fire per slot.** `runs (routine_id, slot_at)` is unique. A second worker that reaches the same slot inserts nothing. A fire is skipped while the routine's previous run is still active.
4. **Missed slots fire once.** After downtime the overdue slot fires once and is shown as late. The next slot is computed from the later of that slot and now, so the slots in between are skipped.
5. **Timezones and DST.** Schedules are evaluated in the routine's IANA zone. A local time that does not exist (spring forward) fires at the first valid instant after it. A repeated local time (fall back) fires once. Changing the zone keeps the local time of the next fire.
6. **Failures.** A transient model error retries once after 12 minutes, unless the next slot is within 30 minutes. Five identical failures in a row pause the routine and post a message in its chat. Turning the routine on again clears the pause. Cancelled runs and server errors do not count.
7. **Whose run.** A fire runs as the person who created the routine, with that person's models and keys for the bot, resolved as a chat send resolves them. If that person has no model set up, the fire fails and counts toward the pause.
8. **Where output goes.** To the bot's own thread, or to the group the routine was made in. A routine run is not conversational. Messages sent while it runs wait for their own run and are not steered into it (`RunTrigger::is_conversational`).
9. **Run now** queues a run at once with `RunTrigger::Routine` and leaves `next_run_at` alone. It is idempotent on a client-sent UUIDv7, like `POST /chats/{id}/messages`.
10. **Pause and delete.** Pausing stops future fires and lets a running run finish. Deleting a routine cancels its active run through the runtime's cancel, then deletes the row. Its past runs keep their history, with `routine_id` set to null.
11. **Shared spaces.** Every member of the space sees and changes its routines (settled from the product). Turning a routine on is allowed only while its creator is still a member. Handing routines over when someone leaves belongs to `membership.md`.
12. **Limits.** At most 50 active routines per bot. Schedules have minute granularity.
13. **The instruction is sealed** under the space's keyring, bound to the routine's row, like `tasks.prompt`.

Not included, with reasons. **Notify:** there is no notification channel, and a reply already marks the chat unread. **A model per routine:** the person's models already follow them per bot. **End times:** nothing asks for one except one-shots, which arrive with R5.

## Approved 2026-12-12

- Decisions 1 and 2.
- **Cron crate.** `croner` at its latest stable release (5.0.2) with its `jiff` backend. The workspace moves to the latest stable jiff (1.x) with it, and `tokio-postgres` (0.7.19) switches from `with-jiff-0_2` to `with-jiff-1`. R1's first box makes that move and runs the DST cases.
- **Schedule input: presets only** (every N minutes or hours, daily at a time, weekdays at a time, weekly on days at a time, monthly on a day), each producing cron. A schedule that matches no preset shows read-only in the app. Raw cron entry is not offered.

## PRs in landing order

Operator review of R1 to R6, their deviations included: approved 2026-12-12. Still open: R2's perf box and its routine flow recording, and R4's Live box.

```mermaid
flowchart LR
  R1[R1 contract] --> R2[R2 store and scheduler]
  R2 --> R3[R3 routes]
  R3 --> R4[R4 client]
  R2 --> R5[R5 bot-made routines]
  R4 --> R6[R6 Activity on the server]
```

| PR | Depends on | Touches |
|---|---|---|
| R1 | the rulings above | `crates/bot-runtime/src/{routines.rs,host/routines.rs,operations.rs,lib.rs}` |
| R2 | R1 | `crates/pairidaezad-storage/postgres/{migrations,queries}/`, generated code, `crates/pairidaezad-engine/src/host/`, `crates/bot-runtime-rig/src/{routines.rs,worker.rs,runtime.rs}`, `crates/bot-runtime-testsupport/` and its `fixtures/flows` |
| R3 | R2 | `crates/protocol/src/routines.rs`, `crates/pairidaezad/src/` routes and OpenAPI, `crates/api-acceptance/src/scenarios/app.rs` |
| R4 | R3 | `crates/app/src/documents/workspace.rs` (`Routine` leaves `WorkspaceState`), `app/src/features/bots/`, the fixture's `routines`, the NSH tests |
| R5 | R2, a host tool contract beyond `ask_user` | `crates/bot-runtime/src/tools.rs`, `crates/bot-runtime-rig/` |
| R6 | R4 | `crates/protocol/src/events.rs`, a new runs list route in `crates/pairidaezad/src/runs.rs` and OpenAPI, `crates/bot-runtime{,-rig}/` activity, `crates/pairidaezad-engine/src/host/runs.rs`, `crates/pairidaezad-storage/postgres/` (query, index), `crates/app/src/documents/workspace.rs` (`Run` leaves), the fixture's `runs`, `app/src/features/conversations/`, `app/src/features/bots/pages/BotPanel.tsx`, the NSH tests and recordings |

## R1: contract

Status, 2026-12-12: written, waiting for review. jiff 1.1.1, croner 5.0.2 (`FixedTimeRule::All`, so every pattern follows Decision 5), `tokio-postgres` with `with-jiff-1`. The routine operations are their own trait, `Routines: Runtime`, and `RoutineStore` stays out of `Store` until R2 implements both, so nothing is stubbed. `mise verify` passes.

- [ ] **Depends on:** the rulings on Decisions 1 and 2 and on the two approvals.
- [ ] **Change:** `RoutineId`, `Schedule` (crons and timezone, parsed once when built), `Routine`, the fire's slot, and `RoutineStore` (insert, update under revision, delete, read, list per bot, claim due, record a fire, record a failure, pause, history page). `Runtime` gains create, update, delete, list, run now and history. The prototype of the cron crate choice is recorded here.
- [ ] **Result:** the contract compiles beside the runtime and changes no behaviour. It stops for review, as `bot-runtime.md` step 1 did.
- [ ] **Unit:** `Schedule` refuses an unknown zone, an empty cron list and a pattern with seconds. The DST cases of Decision 5 in `Europe/Berlin` and `America/New_York`.

## R2: store and scheduler

Status, 2026-12-12: written. `routines` table and `runs.routine_id` (uuid, `ON DELETE SET NULL`), `runs.slot_at`, unique `(routine_id, slot_at)`, and checks that a run with a routine or a slot has trigger `routine`. Differences from the list below: a routine counts a failure only when the same failure repeats (`last_failure`), so "five identical failures" is stored, not derived; a fire is skipped by `claim_due` while a run of the routine is active, so it fires late once that run ends; history marks a run late when it was queued more than a minute after its slot; routine instructions are resealed with task prompts. The recorded flow `a_due_routine_fires_and_its_reply_lands_in_its_chat` still needs `mise run record:model-flows`. The perf box is not done.

- [ ] **Depends on:** R1.
- [ ] **Change:**
  - A `routines` table: id, organization, space, bot, thread, creator, name, sealed instruction, crons, timezone, active, next and last run, failure count and the time it paused, revision, timestamps. It has composite foreign keys to the space, bot and thread, and an index on `(active, next_run_at)`. `runs.routine_id` becomes a `uuid` foreign key with `ON DELETE SET NULL`, plus `runs.slot_at` and the unique `(routine_id, slot_at)`.
  - `PostgresHost` implements `RoutineStore`. `RigRuntime` claims due routines in the worker loop that claims runs, and queues each fire through the path `start_bot` uses (`run_for` with a prompt).
  - Workers wake at the earliest `next_run_at` they know of, or at the 1 s poll, whichever comes first.
- [ ] **Result:** an active routine fires on schedule, and its reply appears in its chat.
- [ ] **Unit:** verifications in `bot-runtime-testsupport` over a recorded routine flow:
  - Two workers on one due slot produce one run.
  - Three missed slots produce one late run.
  - Five identical failures pause the routine and post the message; turning it on clears the pause.
  - Run now leaves `next_run_at` alone, and a resent request id makes no second run.
  - Deleting cancels the active run; pausing lets it finish.
  - A user message sent during a routine run waits for its own run.
  - The 51st active routine is refused.
- [ ] **Perf:** with 10,000 routines and none due, the due query's p95, against a baseline measured on this PR's first commit. Fail above 5 ms. Claim latency with 1,000 routines due at once.

## R3: routes

Status, 2026-12-12: written, waiting for review. Differences from the list below: `Routines` gains `routine` (read one), which `GET /routines/{id}` and the stale-revision answer need; a stale `PUT` answers 409 with the routine as it is now, as bots do; the routine limit and a creator who left the space answer 409 with a plain-text reason; a schedule the runtime refuses answers 400 with the runtime's message; `POST /routines/{id}/runs` answers 201 when it queued a run and 200 for a repeated id. The `api-acceptance` scenarios move with R4, because the app writes routines to the mock document until then. `mise verify` passes.

- [ ] **Depends on:** R2.
- [ ] **Change:** `GET` and `POST /bots/{id}/routines`, `GET`, revisioned `PUT` and `DELETE /routines/{id}`, `POST /routines/{id}/runs` (Run now), and `GET /routines/{id}/runs` (keyset pages, newest first; each run has its status, failure, lateness and the first message it posted). OpenAPI entries for each. `routine_lifecycle` and `routine_run` in `api-acceptance` call these routes in place of the document save.
- [ ] **Unit:** route tests for 400 (bad cron, unknown zone), 401, 404 for a non-member, and 409 on a stale revision.

## R4: client

Status, 2026-12-12: written, waiting for operator review. Differences from the list below: run times in history show in the reader's own time, not the routine's zone, because the app formats only zones `nsh.json` lists and a routine's zone can be any IANA zone; Run now is offered on a paused routine, as in the reference product; the bot panel lets a tap through while the phone's keyboard is up, so Create routine works on the first tap; the seeded and tested routine instructions need nothing from the chat, because a run asked to sum up an empty chat asks the person a question and waits instead of completing. Light and dark checked on desktop and phone sizes (`target/verification/routines/`). The Live box is not done. `mise verify` passes.

- [ ] **Depends on:** R3.
- [ ] **Change:** the routines store reads and writes through the routes, following the signals rule (`AGENTS.md`, Client State). The schedule editor offers the presets of "Needs approval". History is a paged list in which each entry opens the message its run posted. `Routine` and `routines` leave `WorkspaceState` and the fixture.
- [ ] **Unit:** NSH tests against the real API: create, edit, pause, run now and delete, each with its failure line. Web tests replay the R3 scenarios.
- [ ] **Live:** on desktop and web, create a routine every minute on a bot with the test model. Pass: two runs in history, each linking to a reply in the chat. Stop the API for three minutes, then start it. Pass: exactly one late run. Restart again. Pass: history and schedule unchanged.
- [ ] **Gate:** changes interactions, so it waits for operator review. Design Guides read in full first. Light and dark checked.

## R5: routines a bot makes

Status, 2026-12-12: built. A one-shot is stored as one dated pattern (`30 15 12 12 * 2026`) in the same `crons` column, so the schema is unchanged; a fired one-shot turns itself off. People cannot create a one-shot through the routes (400), but may edit or pause one. Conversational turns get the five tools; a routine's run and an introduction get none, as in the reference product. The tool verifications replay by request shape (`CassetteSpec::shape_matched`), because the tools answer identifiers and times that differ on every run. `mise verify` passes.

- [ ] **Depends on:** R2, and a host tool contract that lets the runtime expose tools other than `ask_user`.
- [ ] **Decided, following the reference product:**
  - Tools: `schedule_create`, `schedule_list`, `schedule_update` (edit, pause, resume), `schedule_cancel` (by id or exact name), and `create_child_routine` for another bot of the same space.
  - A routine a bot makes is created at once, with the person whose message the run answers as its creator. The chat shows the tool step; the bot panel lists the routine, where the person edits or deletes it.
  - One-shot routines: a single instant, created from chat only, never mixed with recurring schedules; the routine turns itself off after it fires.
  - The limit of 50 active routines per bot applies to bot-made routines too.
- [ ] **Change:** the tool contract in `bot-runtime` (`tools.rs`) grows from `ask_user` to host-registered tools; `bot-runtime-rig` bridges each to a Rig tool; the schedule tools call the `Routines` operations as the run's person, so authorization stays where it is.
- [ ] **Unit:** verifications over recorded flows: a bot creates a recurring routine from a request; a one-shot fires once and turns off; list, update and cancel act on the bot's routines only; `create_child_routine` refuses a bot of another space; the 51st is refused with the model told why.

## R6: Activity on the server, as the reference product has it

Status, 2026-12-12: built, waiting for operator review. `GET /spaces/{id}/runs` and the space change stream replace `ChatActivity` and `GET /spaces/{id}/activity`; Activity, the roster's work line and a chat's Stop read the server's runs; Run history has the reference's copy and its 5-then-20 paging. The composer's Stop follows the reference web composer (`composer-parts.tsx:346-355`, `use-composer-actions.ts:750-803`): a round outline button with a filled square after Send, the two in one row 8 px apart (`gap-2`, `composer-parts.tsx:326-329`), while any run of the chat works or waits, disabled while stopping, "Failed to stop" on failure, the runs dropped at once and read again on success; phones have none, as the native app (`thread-composer.tsx`). Deviations, not yet ruled on: Run history has no "Details" with the raw error, because our `RunError` carries no provider or server diagnostics; lateness counts from the run's queue time (its UUIDv7 id), because our history carries no `startedAt`; "another person's direct chats" is tested as a non-member's 404, because every member of a space reads every chat in it; wire statuses are camelCase (`waitingInput`) as on our other routes; the runs list reads while the chat list shows, not only in Activity, because the roster's work line reads it; on a phone Search leaves Activity for the chat search, because we have no search page; archived chats stay out of Activity on every target; "Try again keeps filters" has no test, because a failed read cannot be produced against the real API without a mock; the verification that checks the host's unread chats also checks the recent run row, because splitting it needs a new recorded model flow.

Evidence: the reference app at `apps/api/src/threads/runs.ts`, `packages/contracts/src/runs/runs.ts:108-157`, `packages/core/src/runs/{activity-sections,activity-filters,run-state,stuck-work}.ts`, `apps/web/src/pages/space/ActivityList.tsx`, `apps/web/src/pages/shell/sidebar/shell-sidebar.tsx`, `apps/mobile/components/inbox/inbox-activity.tsx`, `apps/web/src/pages/routines/RoutineRunHistory.tsx`, `packages/i18n/src/{activity,activity-preview,run-status}.ts`. Paths below without a crate are the reference's.

**The premise of the old R6 line was wrong.** The reference shows nothing routine-specific in Activity: no routine name, icon, lateness, pause or failure text, and no link to the routine (`runs.ts:127-152` has no routine field). A routine run is a row like any other, its preview the routine's prompt (`run-routines.ts:285-288`). Lateness, failure details and paging live only in the routine's Run history. So R6 is two things: Activity leaves the fixture for the server with the reference's behaviour, and R4's Run history takes the reference's copy and rules.

Today our Activity reads six hard-coded runs from `crates/pairidaezad/fixtures/workspace.json:135-190` (`app/src/features/bots/state.ts:33,76-81`). The server's `GET /spaces/{id}/activity` and `/activity/events` return chat-shaped `ChatActivity` with active runs only, and no client calls them.

- [ ] **Depends on:** R4.
- [ ] **Server, `GET /spaces/{id}/runs?filter=active|recent&status=`** (the reference's `runs.list`, `content.ts:295-304`):
  - `active`: queued, leased, running, waiting_input, waiting_takeover; `updated_at DESC, id DESC`, no limit. `recent`: completed, failed, cancelled; one latest finished run per chat (`DISTINCT ON` the chat), `completed_at DESC, updated_at DESC, id DESC`, at most 20 chats (`runs.ts:21,165-190`). A `status` outside the section answers an empty list (`:88-90`). Every trigger we have shows; the reference hides only triggers we lack (`tickets`, `helper`, `helper_result`).
  - Visible runs only: the caller's own chats and the space's groups, in the space, bot not deleted (`runs.ts:91-118`, narrowed to what our model has).
  - Row: `runId`, `botId`, `botName`, `groupId?`, `groupName?`, `threadId`, `status`, `trigger`, `promptSnippet`, `updatedAt` (`completed_at` for recent). `promptSnippet` is the run's prompt, the starting message or the routine's instruction, unsealed, on one line, at most 120 characters with `…`; empty for `created` (`runs.ts:29-72`). Not carried: `browserEgressRoute`, `agentMessage` and `notificationsEnabled`, for features we do not have.
  - An index for the recent query on `runs (space_id, completed_at DESC)` restricted to finished runs, as `20261026230000_recent_activity_idx_concurrent` does.
  - Live: the reference sends no rows live. It signals "runs changed" per space and the client reads both lists again (`space-changes.ts:22-36`, `events.ts:825`, web `space-changes.ts:51-56`). Ours: `/spaces/{id}/activity/events` becomes that signal, sent when any run of the space changes status. `ChatActivity`, `GET /spaces/{id}/activity` and their code are deleted.
- [ ] **Client** (signals rule; the list loads when Activity is shown and stops reading when it is hidden, as `use-space-activity.ts:55-59`):
  - Sections and rules from `activity-sections.ts:11-82`: one run per chat, chosen needs-attention active, then active, then recent; snoozed chats out until they wake; stuck means queued or waiting_takeover for 4 hours or more (`stuck-work.ts:6,43,76-83`; ours counts queued only); failed and unread is needs-attention. Sections Needs attention (open), Working (folded), Unread (folded; chat rows, groups first), Recent (open; detailed rows of settled runs whose chat is read). With a filter on, Recent lists every settled run and Unread hides. Each header shows a count.
  - Row: label `"{bot}[, {group}], {Status}"`; 28 px avatar with the working ring; line one the bot and the group muted; line two the preview. Detailed rows add the relative time and the status in its tone (failed destructive, cancelled muted, completed success, waiting warning). Time: "just now", "{n}m ago", "{n}h ago", "{n}d ago" up to 7 days, then short month and day, with the year if it differs (`activity.ts:9-21`, `time.ts:4-10`). Status labels as `run-status.ts:3-12`, which adds "Starting" for leased.
  - Tap opens the chat (the group or the bot's thread), as today.
  - Filters: status options in the order running, queued, leased, waiting_input, waiting_takeover, completed, failed, cancelled, sent to the server; From and To dates bound to each other, swapped when From is after To, on `updatedAt` by local day (`activity-filters.ts:3-12,58-91`); search over bot, group and rendered preview, NFC lowercased. Search is hidden until its button is pressed and Escape clears and closes it; the Filters dot counts status and dates, not the query; chips are labelled `"Clear filter {label}"`; leaving Activity mode resets search and filters (`shell-sidebar.tsx:236-272`, `use-sidebar-search.ts:33-42`). The mode is remembered across launches (`activity-mode.ts:4-10`).
  - States: "Loading activity…", "No runs match these filters.", "No runs yet", and "Could not load activity" with "Try again", which reads both lists again and keeps the filters (`ActivityList.tsx:149-235`).
  - `runs` and `Run` leave `WorkspaceState` and the fixture; the roster's work line (`roster.tsx:303-308`) reads the same server list.
- [x] **Phone: follows the native app (approved 2026-12-12).** As the reference's native app (`inbox-activity.tsx:55-100,249-259`): no search or filters, only chats in the inbox, rows take the inbox swipe actions, and detailed rows read `"{Status}: {preview}"` with the time top right.
- [ ] **Run history matches `RoutineRunHistory.tsx`:** "Started {n}m late" (also h and d, from `routine-runs.ts:29-38`) in place of "Ran late"; the status shows only when the run did not complete, and a completed run without a message reads "No reply"; a failed run shows its summary and a "Details" disclosure with the full error; first page 5, then 20 (`runs.ts:108-116`); "Load older runs"; "Could not load run history" with "Try again"; the run opens its message in the chat.
- [ ] **Unit:** Postgres tests after `runs.postgres.test.ts` and `runs-list.postgres.test.ts`: active and recent split; one run per chat; the chat limit applied after visibility; another space's and another person's direct chats not shown; `status=failed` finds an older failure; a routine run's preview is its instruction. NSH tests after `activity-sections.test.ts`, `activity-list-filters.test.ts` and `activity-list.spec.ts`, against the real API: fold defaults, compact rows without status text, Stop puts the run in Recent as "Cancelled", filter-empty copy, Try again keeps filters, "just now" against a dated label. The `api-acceptance` scenarios `app-activity` and `sidebar-activity-filters` replay over the new route.
- [ ] **Gate:** changes interactions; waits for operator review. Design Guides read in full first. Light and dark checked, desktop and phone.

## Unproven

- Whether `croner` evaluates DST transitions as Decision 5 states. R1's prototype answers this.
- Whether the worker's 1 s poll is fine for routines, or they need a timer per known slot. R2's perf box measures it.
