
-- name: InsertRoutine :one
INSERT INTO routines (id, organization_id, space_id, bot_id, thread_id, created_by, name, instruction, crons, timezone, active,
  next_run_at, last_run_at, failures, paused_at, revision, model_provider, model_id, thinking_level)
SELECT sqlc.arg(id)::uuid, s.organization_id, s.id, sqlc.arg(bot_id)::uuid, sqlc.arg(thread_id)::uuid, sqlc.arg(created_by)::uuid,
  sqlc.arg(name), sqlc.arg(instruction)::bytea, sqlc.arg(crons)::text[], sqlc.arg(timezone), sqlc.arg(active)::boolean,
  sqlc.narg(next_run_at)::timestamptz, sqlc.narg(last_run_at)::timestamptz, sqlc.arg(failures)::int, sqlc.narg(paused_at)::timestamptz,
  sqlc.arg(revision)::bigint, sqlc.narg(model_provider)::text, sqlc.narg(model_id)::text, sqlc.narg(thinking_level)::text
FROM spaces s
WHERE s.id = sqlc.arg(space_id)::uuid
RETURNING id;

-- name: UpdateRoutine :one
UPDATE routines SET name = sqlc.arg(name), instruction = sqlc.arg(instruction)::bytea, crons = sqlc.arg(crons)::text[],
  timezone = sqlc.arg(timezone), active = sqlc.arg(active)::boolean, next_run_at = sqlc.narg(next_run_at)::timestamptz,
  failures = sqlc.arg(failures)::int, last_failure = CASE WHEN sqlc.arg(failures)::int = 0 THEN NULL ELSE last_failure END,
  paused_at = sqlc.narg(paused_at)::timestamptz, model_provider = sqlc.narg(model_provider)::text, model_id = sqlc.narg(model_id)::text,
  thinking_level = sqlc.narg(thinking_level)::text, revision = revision + 1, updated_at = now()
WHERE id = sqlc.arg(id)::uuid AND revision = sqlc.arg(revision)::bigint
RETURNING revision;

-- name: DeleteRoutine :one
DELETE FROM routines WHERE id = sqlc.arg(id)::uuid
RETURNING id;

-- name: GetRoutine :one
SELECT id, space_id, bot_id, thread_id, created_by, name, instruction, crons, timezone, active, next_run_at, last_run_at, failures,
  paused_at, revision, model_provider, model_id, thinking_level
FROM routines
WHERE id = sqlc.arg(id)::uuid;

-- name: ListBotRoutines :many
SELECT id, space_id, bot_id, thread_id, created_by, name, instruction, crons, timezone, active, next_run_at, last_run_at, failures,
  paused_at, revision, model_provider, model_id, thinking_level
FROM routines
WHERE bot_id = sqlc.arg(bot_id)::uuid
ORDER BY created_at, id;

-- name: ClaimDueRoutine :one
SELECT r.id, r.space_id, r.bot_id, r.thread_id, r.created_by, r.name, r.instruction, r.crons, r.timezone, r.active, r.next_run_at,
  r.last_run_at, r.failures, r.paused_at, r.revision, r.model_provider, r.model_id, r.thinking_level
FROM routines r
JOIN threads t ON t.id = r.thread_id
WHERE r.active AND r.next_run_at <= sqlc.arg(now)::timestamptz
  AND NOT EXISTS (SELECT 1 FROM runs x WHERE x.routine_id = r.id AND x.status = ANY(sqlc.arg(statuses)::text[]))
ORDER BY r.next_run_at
LIMIT 1
FOR UPDATE OF r, t SKIP LOCKED;

-- name: RecordRoutineFire :one
UPDATE routines SET last_run_at = sqlc.arg(slot)::timestamptz, next_run_at = sqlc.narg(next_run_at)::timestamptz,
  active = sqlc.narg(next_run_at)::timestamptz IS NOT NULL, updated_at = now()
WHERE id = sqlc.arg(id)::uuid AND active AND next_run_at = sqlc.arg(slot)::timestamptz
RETURNING id;

-- name: RecordRoutineFailure :one
UPDATE routines SET failures = CASE WHEN last_failure = sqlc.arg(failure) THEN failures + 1 ELSE 1 END, last_failure = sqlc.arg(failure),
  updated_at = now()
WHERE id = sqlc.arg(id)::uuid
RETURNING failures;

-- name: ResetRoutineFailures :one
UPDATE routines SET failures = 0, last_failure = NULL, paused_at = NULL, updated_at = now()
WHERE id = sqlc.arg(id)::uuid
RETURNING id;

-- name: PauseRoutine :one
UPDATE routines SET active = false, next_run_at = NULL, paused_at = sqlc.arg(paused_at)::timestamptz, updated_at = now()
WHERE id = sqlc.arg(id)::uuid
RETURNING id;

-- name: CancelRoutineRuns :many
WITH cancelled AS (
  UPDATE runs r SET status = 'cancelled', completed_at = now(), lease_owner = NULL, lease_expires_at = NULL, wake_at = NULL,
    updated_at = now()
  WHERE r.routine_id = sqlc.arg(routine_id)::uuid AND r.status = ANY(sqlc.arg(statuses)::text[])
  RETURNING r.id, r.bot_id, r.task_id
), attempts AS (
  UPDATE run_attempts SET status = 'cancelled', finished_at = now()
  WHERE run_id IN (SELECT id FROM cancelled) AND status = 'running'
), tasks AS (
  UPDATE tasks SET status = 'cancelled', updated_at = now() WHERE id IN (SELECT task_id FROM cancelled)
)
SELECT id, bot_id FROM cancelled;

-- name: ListRoutineRuns :many
SELECT DISTINCT ON (r.id) r.id, r.status, r.error_kind, r.slot_at,
  (r.slot_at IS NOT NULL AND r.created_at > r.slot_at + interval '1 minute')::boolean AS late, m.id AS first_message_id
FROM runs r
LEFT JOIN messages m ON m.run_id = r.id
WHERE r.routine_id = sqlc.arg(routine_id)::uuid AND (sqlc.narg(before)::uuid IS NULL OR r.id < sqlc.narg(before)::uuid)
ORDER BY r.id DESC, m.id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: ListSealedRoutineInstructions :many
SELECT id, space_id, thread_id, instruction FROM routines
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: ResealRoutineInstruction :one
UPDATE routines SET instruction = sqlc.arg(instruction)::bytea WHERE id = sqlc.arg(id)::uuid AND instruction = sqlc.arg(previous)::bytea
RETURNING id;
