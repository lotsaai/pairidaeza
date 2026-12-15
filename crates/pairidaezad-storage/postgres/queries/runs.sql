-- Run queries take a thread, message or user that the engine has already shown the caller reaches, except the worker's, which
-- visit every run and name the fence they claimed under. Statuses and triggers come from the run state machine as parameters.

-- Locks a thread for the writes that order its runs and events, and answers the bot whose own thread it is.
-- name: LockThread :one
SELECT id, organization_id, space_id, bot_id FROM threads WHERE id = sqlc.arg(thread_id) FOR UPDATE;

-- Holds a thread still while a reader takes its messages, runs and cursor together: writers wait until the read ends.
-- name: ShareThread :one
SELECT id FROM threads WHERE id = sqlc.arg(thread_id) FOR SHARE;

-- Locks, in a stable order, the threads a bot's deletion removes or changes: its own and the groups it is in. A deletion takes them
-- before the runs it cascades to, in the order every writer of a thread takes its locks.
-- name: LockBotThreads :many
SELECT t.id FROM threads t
WHERE t.bot_id = sqlc.arg(bot_id) OR t.id IN (SELECT tb.thread_id FROM thread_bots tb WHERE tb.bot_id = sqlc.arg(bot_id))
ORDER BY t.id
FOR UPDATE OF t;

-- The members of a group thread with their names, in order.
-- name: ListThreadMembers :many
SELECT b.id, (b.definition->>'name')::text AS name FROM thread_bots tb
JOIN bots b ON b.id = tb.bot_id AND b.space_id = tb.space_id
WHERE tb.thread_id = sqlc.arg(thread_id)
ORDER BY tb.position;

-- The newest run of a bot in a thread whose status holds the thread's queue for that bot: a message then steers it or waits for it.
-- name: GetBusyRun :one
SELECT id, user_id, trigger, status FROM runs
WHERE thread_id = sqlc.arg(thread_id) AND bot_id = sqlc.arg(bot_id) AND status = ANY(sqlc.arg(statuses)::text[])
ORDER BY created_at DESC
LIMIT 1;

-- Opens a task for a bot in a thread, with its own sealed prompt when no message is its prompt.
-- name: InsertTask :one
INSERT INTO tasks (id, organization_id, space_id, thread_id, bot_id, user_id, status, prompt)
VALUES (sqlc.arg(id)::uuid, sqlc.arg(organization_id), sqlc.arg(space_id), sqlc.arg(thread_id), sqlc.arg(bot_id), sqlc.arg(user_id),
  'open', sqlc.narg(prompt)::bytea)
RETURNING id;

-- Queues a run of a task, on the model it is pinned to when it has one. No row comes back when its source message already started a
-- run, the run it retries was retried, or a run already fires its routine's slot.
-- name: InsertRun :one
INSERT INTO runs (id, organization_id, space_id, thread_id, bot_id, task_id, user_id, status, trigger, source_message_id, reply_optional,
  retry_of_run_id, routine_id, slot_at, model_provider, model_id, thinking_level, model_pinned)
VALUES (sqlc.arg(id)::uuid, sqlc.arg(organization_id), sqlc.arg(space_id), sqlc.arg(thread_id), sqlc.arg(bot_id), sqlc.arg(task_id)::uuid,
  sqlc.arg(user_id), 'queued', sqlc.arg(trigger), sqlc.narg(source_message_id)::uuid, sqlc.arg(reply_optional)::boolean,
  sqlc.narg(retry_of_run_id)::uuid, sqlc.narg(routine_id)::uuid, sqlc.narg(slot_at)::timestamptz, sqlc.narg(model_provider)::text,
  sqlc.narg(model_id)::text, sqlc.narg(thinking_level)::text, sqlc.narg(model_provider)::text IS NOT NULL)
ON CONFLICT DO NOTHING
RETURNING id;

-- Holds a person's message for the busy run of the thread's bot, or for the run that follows it.
-- name: InsertSteering :one
INSERT INTO steering_messages (message_id, thread_id, bot_id, user_id)
VALUES (sqlc.arg(message_id)::uuid, sqlc.arg(thread_id), sqlc.arg(bot_id), sqlc.arg(user_id))
ON CONFLICT (message_id) DO NOTHING
RETURNING message_id;

-- Gives a run, under a new fence, to the worker `owner` until the lease expires: of the runs that are queued and due, wait on a person
-- with a due wake, or whose lease expired, one a person's message started first, then the oldest. A run or thread another transaction
-- holds is skipped, not waited for: writers of a thread lock the thread before its runs, and a claim that waited on either could
-- deadlock with them.
-- name: ClaimRun :one
UPDATE runs r SET status = 'leased', lease_owner = sqlc.arg(owner), lease_fence = r.lease_fence + 1,
  lease_expires_at = now() + make_interval(secs => sqlc.arg(lease_seconds)::double precision), error = NULL, error_kind = NULL,
  wake_at = NULL, updated_at = now()
WHERE r.id = (
  SELECT c.id FROM runs c
  JOIN threads t ON t.id = c.thread_id
  WHERE (c.status = 'queued' AND (c.wake_at IS NULL OR c.wake_at <= now()))
    OR (c.status = ANY(sqlc.arg(waiting)::text[]) AND c.wake_at <= now())
    OR (c.status = ANY(sqlc.arg(claimed)::text[]) AND c.lease_expires_at <= now())
  ORDER BY (c.trigger = ANY(sqlc.arg(person_triggers)::text[])) DESC, c.created_at
  LIMIT 1
  FOR UPDATE OF t, c SKIP LOCKED
)
RETURNING r.id, r.organization_id, r.space_id, r.thread_id, r.bot_id, r.task_id, r.user_id, r.trigger, r.lease_fence, r.source_message_id,
  r.reply_optional, r.routine_id, r.model_provider, r.model_id, r.thinking_level, r.model_pinned, r.model_connection_id, r.model_backup,
  r.turn_saved;

-- Records a claim's attempt, and marks the attempts of earlier fences that never finished as lost.
-- name: InsertAttempt :one
WITH lost AS (
  UPDATE run_attempts SET status = 'lost', finished_at = now()
  WHERE run_id = sqlc.arg(run_id)::uuid AND status = 'running' AND fence < sqlc.arg(fence)::bigint
)
INSERT INTO run_attempts (run_id, fence, worker, status) VALUES (sqlc.arg(run_id)::uuid, sqlc.arg(fence)::bigint, sqlc.arg(owner), 'running')
RETURNING fence;

-- How many earlier attempts of a run failed in a way worth trying again, for the wait before the next.
-- name: CountRetriedAttempts :one
SELECT count(*) AS retried FROM run_attempts WHERE run_id = sqlc.arg(run_id)::uuid AND status = 'retried';

-- Starts a leased run, when the lease is still the worker's under its fence.
-- name: StartRun :one
UPDATE runs SET status = 'running', started_at = COALESCE(started_at, now()), updated_at = now()
WHERE id = sqlc.arg(id)::uuid AND status = 'leased' AND lease_owner = sqlc.arg(owner) AND lease_fence = sqlc.arg(fence)::bigint
RETURNING id;

-- Extends a running run's lease, when it is still the worker's under its fence. Every write of a run's turn takes this first, and a
-- heartbeat takes it while the model works, so a worker that lost its lease, or whose run was stopped, writes nothing.
-- name: RenewLease :one
UPDATE runs SET lease_expires_at = now() + make_interval(secs => sqlc.arg(lease_seconds)::double precision), updated_at = now()
WHERE id = sqlc.arg(id)::uuid AND status = 'running' AND lease_owner = sqlc.arg(owner) AND lease_fence = sqlc.arg(fence)::bigint
RETURNING id;

-- Records the model a running run calls, under its fence, the connection it calls it on and whether it moved to it from the model it
-- started on; a pinned run keeps the model it was pinned to.
-- name: RecordRunModel :one
UPDATE runs SET model_provider = CASE WHEN model_pinned THEN model_provider ELSE sqlc.arg(provider) END,
  model_id = CASE WHEN model_pinned THEN model_id ELSE sqlc.arg(model_id) END,
  thinking_level = CASE WHEN model_pinned THEN thinking_level ELSE sqlc.narg(thinking_level) END,
  model_connection_id = sqlc.narg(connection_id)::uuid, model_backup = sqlc.arg(backup)::boolean, updated_at = now()
WHERE id = sqlc.arg(id)::uuid AND status = 'running' AND lease_owner = sqlc.arg(owner) AND lease_fence = sqlc.arg(fence)::bigint
RETURNING id;

-- Records one call of the model a running run recorded last, under its fence, with the run's space, person, bot and routine.
-- name: InsertRunUsage :one
INSERT INTO run_usage (organization_id, space_id, user_id, bot_id, run_id, routine_id, provider, model, input_tokens, output_tokens,
  total_tokens, cached_tokens, cost_usd)
SELECT r.organization_id, r.space_id, r.user_id, r.bot_id, r.id, r.routine_id, r.model_provider, r.model_id, sqlc.narg(input_tokens)::bigint,
  sqlc.narg(output_tokens)::bigint, sqlc.narg(total_tokens)::bigint, sqlc.narg(cached_tokens)::bigint, sqlc.narg(cost_usd)::double precision
FROM runs r
WHERE r.id = sqlc.arg(id)::uuid AND r.status = 'running' AND r.lease_owner = sqlc.arg(owner) AND r.lease_fence = sqlc.arg(fence)::bigint
  AND r.model_provider IS NOT NULL AND r.model_id IS NOT NULL
RETURNING id;

-- Ends a running run as `status`, when it is still the worker's under its fence, and its attempt with it. A run waiting on a person
-- releases its lease and keeps its task open; a run queued again waits until `wake_at`.
-- name: SettleRun :one
WITH settled AS (
  UPDATE runs SET status = sqlc.arg(status), error = sqlc.narg(error), error_kind = sqlc.narg(error_kind),
    completed_at = CASE WHEN sqlc.arg(task_status)::text IS NULL THEN NULL ELSE now() END, wake_at = sqlc.narg(wake_at)::timestamptz,
    lease_owner = NULL, lease_expires_at = NULL, updated_at = now()
  WHERE id = sqlc.arg(id)::uuid AND status = 'running' AND lease_owner = sqlc.arg(owner)
    AND lease_fence = sqlc.arg(fence)::bigint
  RETURNING id, task_id
), attempt AS (
  UPDATE run_attempts SET status = sqlc.arg(attempt_status), error = sqlc.narg(error), finished_at = now()
  WHERE run_id = (SELECT id FROM settled) AND fence = sqlc.arg(fence)::bigint
), task AS (
  UPDATE tasks SET status = sqlc.narg(task_status)::text, updated_at = now()
  WHERE id = (SELECT task_id FROM settled) AND sqlc.narg(task_status)::text IS NOT NULL
)
SELECT id FROM settled;

-- Stops every run of a thread in one of `statuses`, with its task and running attempt, and answers what it stopped.
-- name: CancelThreadRuns :many
WITH cancelled AS (
  UPDATE runs r SET status = 'cancelled', completed_at = now(), lease_owner = NULL, lease_expires_at = NULL, wake_at = NULL,
    updated_at = now()
  WHERE r.thread_id = sqlc.arg(thread_id) AND r.status = ANY(sqlc.arg(statuses)::text[])
  RETURNING r.id, r.bot_id, r.task_id
), attempts AS (
  UPDATE run_attempts SET status = 'cancelled', finished_at = now()
  WHERE run_id IN (SELECT id FROM cancelled) AND status = 'running'
), tasks AS (
  UPDATE tasks SET status = 'cancelled', updated_at = now() WHERE id IN (SELECT task_id FROM cancelled)
)
SELECT id, bot_id FROM cancelled;

-- Stops one run whose person can no longer reach its thread, before its turn starts.
-- name: CancelRun :one
WITH cancelled AS (
  UPDATE runs SET status = 'cancelled', completed_at = now(), lease_owner = NULL, lease_expires_at = NULL, updated_at = now()
  WHERE id = sqlc.arg(id)::uuid AND status = 'running' AND lease_owner = sqlc.arg(owner) AND lease_fence = sqlc.arg(fence)::bigint
  RETURNING id, task_id
), attempts AS (
  UPDATE run_attempts SET status = 'cancelled', finished_at = now()
  WHERE run_id = (SELECT id FROM cancelled) AND fence = sqlc.arg(fence)::bigint
), tasks AS (
  UPDATE tasks SET status = 'cancelled', updated_at = now() WHERE id = (SELECT task_id FROM cancelled)
)
SELECT id FROM cancelled;

-- Forgets the messages held for a thread's bots, when its runs are stopped.
-- name: DeleteThreadSteering :many
DELETE FROM steering_messages WHERE thread_id = sqlc.arg(thread_id)
RETURNING message_id;

-- A run's task, and the task's own prompt, sealed, when it has one.
-- name: GetTaskPrompt :one
SELECT t.id, t.prompt FROM runs r JOIN tasks t ON t.id = r.task_id WHERE r.id = sqlc.arg(run_id)::uuid;

-- Takes, for a running run, the steering its person sent the thread's bot that no run took yet.
-- name: ClaimSteering :many
UPDATE steering_messages s SET run_id = r.id, claimed_at = now()
FROM runs r
WHERE r.id = sqlc.arg(run_id)::uuid AND r.status = 'running' AND r.lease_owner = sqlc.arg(owner) AND r.lease_fence = sqlc.arg(fence)::bigint
  AND s.thread_id = r.thread_id AND s.bot_id = r.bot_id AND s.user_id = r.user_id AND s.claimed_at IS NULL
RETURNING s.message_id;

-- The oldest message held for a thread's bot that no run took, to start the run that answers its sender's held messages.
-- name: GetPendingSteering :one
SELECT message_id, user_id FROM steering_messages
WHERE thread_id = sqlc.arg(thread_id) AND bot_id = sqlc.arg(bot_id) AND claimed_at IS NULL
ORDER BY message_id
LIMIT 1;

-- Hands every unclaimed steering message of a person for a thread's bot to a run.
-- name: AssignSteering :many
UPDATE steering_messages SET run_id = sqlc.arg(run_id)::uuid, claimed_at = now()
WHERE thread_id = sqlc.arg(thread_id) AND bot_id = sqlc.arg(bot_id) AND user_id = sqlc.arg(user_id) AND claimed_at IS NULL
RETURNING message_id;

-- Gives back the steering a failed run took after its source message, so the run that follows answers it.
-- name: ReleaseSteering :many
UPDATE steering_messages SET run_id = NULL, claimed_at = NULL
WHERE run_id = sqlc.arg(run_id)::uuid AND (sqlc.narg(source_message_id)::uuid IS NULL OR message_id > sqlc.narg(source_message_id)::uuid)
RETURNING message_id;

-- Forgets the steering a completed run answered.
-- name: DeleteAnsweredSteering :many
DELETE FROM steering_messages WHERE run_id = sqlc.arg(run_id)::uuid
RETURNING message_id;

-- The run that wrote a message, with its person and status: who may answer the message's question.
-- name: GetMessageRun :one
SELECT r.id, r.user_id, r.status, r.bot_id FROM messages m JOIN runs r ON r.id = m.run_id
WHERE m.id = sqlc.arg(message_id)::uuid AND m.thread_id = sqlc.arg(thread_id);

-- The question a person's run waits on in a thread, and the run: the newest message of the run that waits for this person.
-- name: GetWaitingAsk :one
SELECT r.id AS run_id, r.bot_id, m.id AS message_id FROM runs r
JOIN messages m ON m.run_id = r.id AND m.thread_id = r.thread_id
WHERE r.thread_id = sqlc.arg(thread_id) AND r.user_id = sqlc.arg(user_id) AND r.status = 'waiting_input'
ORDER BY m.id DESC
LIMIT 1;

-- Queues again the run waiting on the answer to the question in message `message_id`, when `user_id` is the person it waits on; its
-- turn resumes on the backup it had moved to, else on the model its settings select then. A bot's introduction becomes its person's
-- conversation once answered.
-- name: ResumeAnsweredRun :one
UPDATE runs SET status = 'queued', wake_at = NULL, trigger = CASE WHEN trigger = 'created' THEN 'user' ELSE trigger END,
  turn_saved = true, updated_at = now()
WHERE id = (SELECT m.run_id FROM messages m WHERE m.id = sqlc.arg(message_id)::uuid AND m.thread_id = sqlc.arg(thread_id))
  AND status = 'waiting_input' AND user_id = sqlc.arg(user_id)
RETURNING id, bot_id;

-- Whether a bot answered a reaction in a thread within the cooldown, so another reaction starts no turn.
-- name: GetRecentReactionRun :one
SELECT EXISTS (
  SELECT 1 FROM runs WHERE thread_id = sqlc.arg(thread_id) AND bot_id = sqlc.arg(bot_id) AND trigger = 'reaction'
    AND status <> 'cancelled' AND created_at >= now() - make_interval(secs => sqlc.arg(cooldown_seconds)::double precision)
) AS recent;

-- A thread's runs in one of `statuses`, oldest first: what its chat shows working or waiting.
-- name: ListThreadRuns :many
SELECT id, bot_id, status, error, error_kind, trigger, user_id FROM runs
WHERE thread_id = sqlc.arg(thread_id) AND status = ANY(sqlc.arg(statuses)::text[])
ORDER BY created_at;

-- A thread's newest run, which the chat shows as a failure when it failed.
-- name: GetNewestRun :one
SELECT id, bot_id, status, error, error_kind, trigger, user_id FROM runs
WHERE thread_id = sqlc.arg(thread_id)
ORDER BY created_at DESC
LIMIT 1;

-- A run of a thread, for retrying it, with the model it is pinned to, and whether a person wrote in the thread since it started.
-- name: GetRun :one
SELECT r.id, r.bot_id, r.status, r.trigger, r.user_id, r.source_message_id, r.retry_of_run_id, r.model_pinned, r.model_provider,
  r.model_id, r.thinking_level,
  EXISTS (SELECT 1 FROM messages m WHERE m.thread_id = r.thread_id AND m.role = 'user' AND m.created_at > r.created_at) AS answered
FROM runs r
WHERE r.id = sqlc.arg(id)::uuid AND r.thread_id = sqlc.arg(thread_id);

-- The runs of a space's threads in one of `statuses`: what its chat list shows working or waiting.
-- name: ListSpaceRuns :many
SELECT thread_id, id, bot_id, status, error, error_kind, trigger, user_id FROM runs
WHERE space_id = sqlc.arg(space_id) AND status = ANY(sqlc.arg(statuses)::text[])
ORDER BY created_at;

-- When a space's latest run in one of `statuses` settled: a run that started and settled between two reads of the space's runs that
-- work or wait still moves it.
-- name: GetSpaceLastSettled :one
SELECT completed_at FROM runs
WHERE space_id = sqlc.arg(space_id) AND status = ANY(sqlc.arg(statuses)::text[])
ORDER BY completed_at DESC NULLS LAST
LIMIT 1;

-- A space's runs in one of `statuses`, newest change first, as Activity lists them: each with its bot's name, its group's name in a
-- group thread, a routine's sealed instruction for a routine's run, and the sealed words of the message it answers (a retry's, the
-- message the run it tries again answered).
-- name: ListActiveSpaceRuns :many
SELECT r.id, r.space_id, r.thread_id, r.bot_id, (b.definition->>'name')::text AS bot_name, t.name AS group_name, r.status, r.trigger,
  r.updated_at AS changed_at, r.task_id, k.prompt, m.id AS message_id, m.blocks AS message_blocks
FROM runs r
JOIN threads t ON t.id = r.thread_id
JOIN bots b ON b.id = r.bot_id
LEFT JOIN tasks k ON k.id = r.task_id AND r.trigger = 'routine'
LEFT JOIN messages m ON m.thread_id = r.thread_id
  AND m.id = COALESCE(r.source_message_id, (SELECT o.source_message_id FROM runs o WHERE o.id = r.retry_of_run_id))
WHERE r.space_id = sqlc.arg(space_id) AND r.status = ANY(sqlc.arg(statuses)::text[])
ORDER BY r.updated_at DESC, r.id DESC;

-- Each thread's latest run of a space in one of `statuses`, latest settled first, for the `chat_limit` threads that settled last, as
-- Activity lists them (the columns of ListActiveSpaceRuns, the time it settled as its change).
-- name: ListRecentSpaceRuns :many
WITH latest AS (
  SELECT DISTINCT ON (x.thread_id) x.id, x.space_id, x.thread_id, x.bot_id, x.task_id, x.status, x.trigger, x.source_message_id,
    x.retry_of_run_id, COALESCE(x.completed_at, x.updated_at) AS changed_at, x.updated_at
  FROM runs x
  WHERE x.space_id = sqlc.arg(space_id) AND x.status = ANY(sqlc.arg(statuses)::text[])
  ORDER BY x.thread_id, COALESCE(x.completed_at, x.updated_at) DESC, x.updated_at DESC, x.id DESC
)
SELECT r.id, r.space_id, r.thread_id, r.bot_id, (b.definition->>'name')::text AS bot_name, t.name AS group_name, r.status, r.trigger,
  r.changed_at, r.task_id, k.prompt, m.id AS message_id, m.blocks AS message_blocks
FROM latest r
JOIN threads t ON t.id = r.thread_id
JOIN bots b ON b.id = r.bot_id
LEFT JOIN tasks k ON k.id = r.task_id AND r.trigger = 'routine'
LEFT JOIN messages m ON m.thread_id = r.thread_id
  AND m.id = COALESCE(r.source_message_id, (SELECT o.source_message_id FROM runs o WHERE o.id = r.retry_of_run_id))
ORDER BY r.changed_at DESC, r.updated_at DESC, r.id DESC
LIMIT sqlc.arg(chat_limit)::bigint;

-- The space a thread belongs to.
-- name: GetThreadSpace :one
SELECT space_id FROM threads WHERE id = sqlc.arg(thread_id);

-- Appends an event to a thread's log under the thread's next cursor, and signals listeners when the transaction commits.
-- name: AppendEvent :one
WITH next AS (
  UPDATE threads SET next_event_seq = next_event_seq + 1 WHERE id = sqlc.arg(thread_id) RETURNING id, space_id, next_event_seq - 1 AS seq
), inserted AS (
  INSERT INTO thread_events (thread_id, seq, space_id, run_id, type, payload)
  SELECT id, seq, space_id, sqlc.narg(run_id)::uuid, sqlc.arg(event_type), sqlc.arg(payload)::jsonb FROM next
  RETURNING thread_id, seq
)
SELECT i.seq, pg_notify('thread_events', i.thread_id::text)::text AS signalled FROM inserted i;

-- Forgets a settled run's transient events: the progress of its reply and its thinking.
-- name: DeleteRunEvents :many
DELETE FROM thread_events WHERE run_id = sqlc.arg(run_id)::uuid AND type = ANY(sqlc.arg(event_types)::text[])
RETURNING seq;

-- A thread's events after a cursor, in cursor order.
-- name: ListEventsAfter :many
SELECT seq, run_id, type AS event_type, payload FROM thread_events
WHERE thread_id = sqlc.arg(thread_id) AND seq > sqlc.arg(after)::bigint
ORDER BY seq
LIMIT sqlc.arg(page_limit)::bigint;

-- A thread's newest event cursor: 0 before its first event.
-- name: GetEventCursor :one
SELECT (next_event_seq - 1)::bigint AS seq FROM threads WHERE id = sqlc.arg(thread_id);

-- A page of every task's sealed prompt in identifier order, after `after` when given, for sealing them again.
-- name: ListSealedTaskPrompts :many
SELECT id, space_id, thread_id, prompt FROM tasks
WHERE prompt IS NOT NULL AND (sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid)
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a task's sealed prompt with the same prompt sealed again, unless it changed since it was read.
-- name: ResealTaskPrompt :one
UPDATE tasks SET prompt = sqlc.arg(prompt)::bytea WHERE id = sqlc.arg(id)::uuid AND prompt = sqlc.arg(previous)::bytea
RETURNING id;
