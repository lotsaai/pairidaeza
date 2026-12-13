-- Usage queries read one person's own model calls in the spaces they belong to, keyed by their user id; a space is named only after
-- the engine checked they belong to it.

-- The caller's user id and the time zone they picked, if any.
-- name: GetUsageUser :one
SELECT u.id, p.timezone FROM users u LEFT JOIN user_preferences p ON p.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject);

-- Whether the user belongs to the space.
-- name: GetUsageMember :one
SELECT user_id FROM space_members WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id);

-- The user's model calls in the spaces they belong to (or in `space_id`) from the local day `since` (YYYY-MM-DD) in `zone` on, folded
-- into one row per run, local day (YYYY-MM-DD), model and bot, with the bot's name while it exists ('' once deleted) and the routine
-- that started the run while it exists. A sum adds up the calls that reported the figure; it is complete only when every call did.
-- name: ListUsage :many
SELECT u.run_id, to_char(u.created_at AT TIME ZONE sqlc.arg(zone)::text, 'YYYY-MM-DD') AS day, u.provider, u.model, u.bot_id,
  (b.id IS NOT NULL)::boolean AS bot_exists, COALESCE(b.definition->>'name', '')::text AS bot_name, ro.id AS routine_id,
  ro.name AS routine_name, COALESCE(rb.definition->>'name', '')::text AS routine_bot_name,
  count(*) AS model_calls,
  COALESCE(sum(u.input_tokens), 0)::bigint AS input_tokens, bool_and(u.input_tokens IS NOT NULL)::boolean AS input_complete,
  COALESCE(sum(u.output_tokens), 0)::bigint AS output_tokens, bool_and(u.output_tokens IS NOT NULL)::boolean AS output_complete,
  COALESCE(sum(u.total_tokens), 0)::bigint AS total_tokens, bool_and(u.total_tokens IS NOT NULL)::boolean AS total_complete,
  bool_or(u.total_tokens IS NOT NULL)::boolean AS total_reported,
  COALESCE(sum(u.cost_usd), 0)::double precision AS cost_usd, bool_and(u.cost_usd IS NOT NULL)::boolean AS cost_complete,
  COALESCE(sum(u.cached_tokens), 0)::bigint AS cached_tokens, bool_and(u.cached_tokens IS NOT NULL)::boolean AS cached_complete
FROM run_usage u
JOIN space_members m ON m.space_id = u.space_id AND m.user_id = u.user_id
LEFT JOIN bots b ON b.id = u.bot_id AND b.space_id = u.space_id
LEFT JOIN routines ro ON ro.id = u.routine_id AND ro.space_id = u.space_id
LEFT JOIN bots rb ON rb.id = ro.bot_id AND rb.space_id = ro.space_id
WHERE u.user_id = sqlc.arg(user_id)
  AND (sqlc.narg(space_id)::uuid IS NULL OR u.space_id = sqlc.narg(space_id)::uuid)
  AND (sqlc.narg(since)::text IS NULL OR u.created_at >= (sqlc.narg(since)::text)::timestamp AT TIME ZONE sqlc.arg(zone)::text)
GROUP BY u.run_id, 2, u.provider, u.model, u.bot_id, b.id, b.definition, ro.id, ro.name, rb.definition
ORDER BY 2, u.run_id;
