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

```mermaid
flowchart LR
  R1[R1 contract] --> R2[R2 store and scheduler]
  R2 --> R3[R3 routes]
  R3 --> R4[R4 client]
  R2 --> R5[R5 bot-made routines]
  R4 --> R6[R6 history in Activity]
```

| PR | Depends on | Touches |
|---|---|---|
| R1 | the rulings above | `crates/bot-runtime/src/{routines.rs,host/routines.rs,operations.rs,lib.rs}` |
| R2 | R1 | `crates/pairidaezad-storage/postgres/{migrations,queries}/`, generated code, `crates/pairidaezad-engine/src/host/`, `crates/bot-runtime-rig/src/{routines.rs,worker.rs,runtime.rs}`, `crates/bot-runtime-testsupport/` and its `fixtures/flows` |
| R3 | R2 | `crates/protocol/src/routines.rs`, `crates/pairidaezad/src/` routes and OpenAPI, `crates/api-acceptance/src/scenarios/app.rs` |
| R4 | R3 | `crates/app/src/documents/workspace.rs` (`Routine` leaves `WorkspaceState`), `app/src/features/bots/`, the fixture's `routines`, the NSH tests |
| R5 | R2, a host tool contract beyond `ask_user` | `crates/bot-runtime/src/tools.rs`, `crates/bot-runtime-rig/` |
| R6 | R4, the Activity plan | the Activity view |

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

## R6: history in Activity

- [ ] **Depends on:** R4 and the Activity plan. Routine runs appear in the Activity view with their late and failed states.

## Unproven

- Whether `croner` evaluates DST transitions as Decision 5 states. R1's prototype answers this.
- Whether the worker's 1 s poll is fine for routines, or they need a timer per known slot. R2's perf box measures it.
