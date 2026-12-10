# Bot runtime: self-sufficient, with its data access injected

Status, 2026-12-12: the contract is written, the engine implements the host, the rules have moved into `bot-runtime-rig`, and the routes exist (steps 1 to 4 below). The client follows a chat's events and shows the bot's replies; it makes up no reply of its own. Of the cleanup (step 5), the parts that delete no test are done; the rest waits for a ruling.

## What the bot runtime is

The operator's definition:

- The bot runtime is what `pairidaezad-engine` does today for bot conversations, minus configuration.
- It is self-sufficient. It can be extracted, an unrelated project implements its traits, and that project gets everything needed to run bot-based conversations.
- It takes care of all queueing, management and persistence of conversations and runs. The engine may subscribe to it. The engine manages none of it.
- The engine provides application-level things: settings and their persistence, authentication and authorization.
- `bot-runtime` is the contract. `bot-runtime-rig` is the first runtime: a thin wrapper around Rig's primitives, plus what the chat needs. No Rig type leaves it.

## Where the behaviour is today

Three read-only agents classified every function of the engine's conversation and run code as rule, storage, authorization or configuration (`local://map-turns.md`, `local://map-runs.md`, `local://map-transcripts.md`).

| Today, in `pairidaezad-engine` | What it is | Where it goes |
|---|---|---|
| `turns.rs`, every `Engine` method: `send`, `group_targets`, `any_model`, `converse`, `react`, `stop_in`, `stop`, `clear`, `retry`, `answer`, `page`, `activity`, `space_events`, `events`, `start`, `work`, `work_once`, `turn`, `pass_on`, `finish`, with `Following` and `Watching` | Rules. No function there runs a query | Runtime |
| `runs.rs`, rules: `queue_message`, `busy`, the `settle` mapping, `settle_failure`, `continue_held`, `cancel_thread`, `Progress`, `run_update`, `ThreadEvent`, and every constant (lease, retries, cooldown, progress interval) | Rules | Runtime |
| `runs.rs`, storage: each query call, sealing of prompts and progress text, the `LISTEN` relay | Storage | Host, behind the runtime's store traits |
| `transcripts/messages.rs`, rules: resend and clock rules of `send`, `answer`, `only_reactions_after`, `said`, previews and quotes, what a reply write does | Rules | Runtime |
| `transcripts/messages.rs`, storage: each query call, sealing and opening blocks and tool history, search tokens | Storage | Host, behind the runtime's store traits |
| `transcripts/threads.rs`, the conversation: a bot's own thread, groups and their members, thread kind | Rules and storage | Rules to the runtime, storage to the host |
| `transcripts/threads.rs`, one person's sidebar: pins, archive, unread marker, snooze, sections, order | Configuration | Stays in the engine |
| `engine.rs`: sign-in, organizations, bot create and delete, `save_connection` | Configuration | Stays in the engine. A new bot's thread and introduction, and a deleted bot's threads, are runtime calls |
| `bots.rs` reader, `credentials.rs` `resolve` and `open_key`, `tenancy.rs` identity | Settings the runtime reads | Stay in the engine, behind the runtime's settings trait |
| Reach checks (`Transcripts::reach`, `reader_id`) | Authorization | Stay in the engine, behind the runtime's access trait |

## Target

| Crate | Owns |
|---|---|
| `bot-runtime` | The contract. Domain types, the run typestate, events, the tool contract, the traits a host implements, and the trait the application calls. No behaviour |
| `bot-runtime-rig` | The runtime. Every rule of bot conversations and runs, the worker, and the model turn on Rig's agent. Depends on `bot-runtime`, `protocol` and Rig only |
| `pairidaezad-engine` | Settings, authorization, and the implementation of the runtime's traits over PostgreSQL, the cipher and the search index. It builds the runtime with them and subscribes to it |
| `pairidaezad` | Selects the runtime, and maps HTTP to engine and runtime calls |

### The contract, in outline

Unit 1 writes this as code and stops for review. No behaviour moves before the contract is agreed.

- **What the application calls.** One async trait: send a message, answer a question, stop, clear, retry, read a page, follow a chat's events, follow a space's activity, start a bot's conversation, end a bot's conversations, start the workers.
- **What the host provides.** One host with a transaction type, because a rule often needs several writes to commit together under a thread's lock. Its methods come one for one from the storage, authorization and settings rows of the map:
  - **Access:** whether a person reaches a thread, and who a stored person is.
  - **Settings:** a bot's definition, a group's members with their names, a person's models for a bot with their keys.
  - **Threads:** lock, share lock, kind and members, a bot's own thread, groups.
  - **Messages:** insert once by id, read one, a page, those after one, update blocks, delete, clear, the newest spoken one.
  - **Runs:** queue a task and its run, claim a due run, renew a lease, record the model, settle, cancel, the waiting question, the counts and lists the rules read.
  - **Held messages:** hold, claim, assign, release, delete.
  - **Events:** append, delete a run's transient ones, read after a cursor, the cursor, and the signal that a thread gained events.
- **Sealing and search stay in the host.** The runtime hands over plain blocks and text. The host seals them and maintains the search index inside its store methods.
- **Rules that only SQL can hold stay in the host**, stated as the trait method's contract: claiming with `FOR UPDATE SKIP LOCKED`, the lock order, the event cursor.
- **The typestate becomes real at this boundary.** The runtime decides a run's transition (`complete`, `ask`, `fail`, `retry`, `cancel`) and the store method takes the run in its new state, so a write for a state the run cannot reach does not compile. The transitions SQL performs alone (`claim`, `take_over`, `renew`) are deleted from the typestate.
- **Tools belong to the host.** `ask_user`, with its name, schema, limits and the question it produces, returns to `bot-runtime` as a tool contract. The Rig crate bridges a host tool to a Rig tool.
- **Everything async.** Trait methods return futures, in the style the state traits already use.

## Confirmed 2026-12-10

1. **The SQL stays in the host.** The runtime decides every write and makes it through its store traits. The engine implements those traits with the existing queries.
2. **Threads and groups are conversation, so their rules move to the runtime.** A person's sidebar state stays engine configuration. When a reply marks a chat unread, the host's reply write does it.
3. **Search stays in the engine.** It reads stored messages through the index and ranks them. It starts no run.
4. **Tests never mock a model.** The runtime's model flows are recorded once from the real provider with `rig-cassette` and replayed, as Tin does with its provider fixtures; `mise run record:model-flows` records them. A failure that is only a status code is simulated. `ScriptedRuntime` is deleted when the rules move into the runtime.

## Order of work

Each unit ends with `mise verify` green before the next starts.

1. **Contract.** Written, waiting for review. It sits in `bot-runtime` beside the current contract, compiles, and changes no behaviour.
   - `crates/bot-runtime/src/host.rs`: `Host`, `Session`, `Work`, `Store`.
   - `crates/bot-runtime/src/host/`: `Access` (3 methods), `Settings` (4), `ThreadStore` (12), `MessageStore` (9), `RunStore` (23), `SteeringStore` (7), `EventStore` (4).
   - `crates/bot-runtime/src/operations.rs`: `Runtime`, the 17 operations the application calls.
   - `crates/bot-runtime/src/events.rs`: the thread event log's entries. `crates/bot-runtime/src/tools.rs`: the `Tool` contract.
   - Rulings made while reviewing it:
     - A new bot is introduced only when the host names who to introduce it to, so seeding a default space still introduces nobody.
     - A bot's conversations are ended before the host deletes the bot, in the same unit of work.
     - Workers wake on the host's signals, because queueing a run appends an event.
     - A missing row is `None` or `false` from the store, and the runtime raises its own refusal.
   - Two tests in `host.rs` only proved that work written against the contract can be spawned. They are deleted: the runtime over the engine's host proves it.
2. **Host.** Built. The engine's services implement the store, access and settings traits with their existing queries. The engine's operations keep working through the same methods.
   - `BotId`, `ThreadId`, `SpaceId` and `PersonId` wrap a UUID. Identifier columns are `uuid` (migration `ids_as_uuid`); the `protocol` wire types keep identifiers as text. Text that is no UUID where an identifier belongs answers 404, as an unknown identifier does.
3. **Runtime.** Built. `RigRuntime<H>` in `bot-runtime-rig` implements what the application calls, over the host traits, with the rules that were in `turns.rs`, `runs.rs` and `transcripts/`. The engine's copies and the `BotRuntime` trait are deleted; `Engine<R>` holds the runtime its entrypoint builds over `PostgresHost`. The tests of `turns.rs` are the verifications of the new `bot-runtime-testsupport` crate, which the engine runs on a database per test over model flows recorded from the real provider; `ScriptedRuntime` is deleted.
   - Where an assertion compared a reply with the script's words, it now checks the recorded reply's shape: a bot's text message, or a question.
   - A verification's chat starts idle because its bot is created before its person's model is set up, so no introduction runs. The introduction has its own verification.
   - `RigRuntime` has three public operations beside the contract, which the verifications use: `claim`, `run_due` and `finish`.
4. **Routes.** Built, with OpenAPI entries. The client calls the chat events route; the others have no caller yet.
   - `POST /chats/{id}/stop` and `POST /chats/{id}/runs/{run_id}/retry` (409 when the run cannot be retried).
   - `GET /spaces/{id}/activity`, and `GET /spaces/{id}/activity/events` as server-sent events. Both answer 404 for a space the caller is not a member of; the runtime checks it.
   - `GET /spaces/{id}/models` (`SpaceModelRoles`), `PUT /spaces/{id}/models` (`SpaceModels`: use the space's own choices, or follow the account again) and `PUT /spaces/{id}/models/{role}`.
5. **Cleanup.**
   - Done: `RunRequest`, `RunInput`, `Heard`, `RunEvent` and `RunStream` are private to `bot-runtime-rig`; `Reply` and `RunEnd` are its public items, for `RigRuntime::finish`. `ModelConnection` sits with the settings trait that answers it. ADR-001 records the Rig release, the transcript as the model's history, and how a question waits.
   - Done: `BotState`, `ConversationState`, `MessageState` with `BotReader` and `TranscriptReader` are deleted with the tests that read through them, and so are the typestate transitions SQL performs alone (`Run::claim`, `renew`, `take_over`, `answer`).
   - `Credentials::api_key` stays: the credential tests read a stored key through it.

## Done already, outside this plan

- No `#[expect]` or `#[allow]` remains outside generated code. `converse` and `react` take one `Posted`.
- The `reseal` command reseals task prompts as well.
- A model key is a `secrecy::SecretString`.

## Not decided here

- The failure text people read still lives in `bot-runtime` (`RunFailure::summary`).
- `RunStatus::WaitingTakeover` and `RunTrigger::Routine` are allowed by the schema and written by nothing.
- `bot-runtime` depends on `protocol` for `BotDefinition` and `MessageBlock`. An unrelated project would need that crate too.
