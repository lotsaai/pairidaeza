
-- name: ListKeyringsAfter :many
SELECT id FROM kms_keyrings
WHERE sqlc.narg(after)::text IS NULL OR id > sqlc.narg(after)::text
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: InsertMessage :one
INSERT INTO messages (id, organization_id, space_id, thread_id, role, blocks, block_kinds, bot_id, author_user_id, reply_to_message_id,
  created_at, search_tokens, analyzer_version, run_id, tool_history, partial)
SELECT sqlc.arg(id)::uuid, t.organization_id, t.space_id, t.id, sqlc.arg(role)::text, sqlc.arg(blocks)::bytea,
  sqlc.arg(block_kinds)::text[], sqlc.narg(bot_id)::uuid, sqlc.narg(author_user_id)::uuid, sqlc.narg(reply_to_message_id)::uuid,
  COALESCE(sqlc.narg(created_at)::timestamptz, now()), sqlc.arg(search_tokens)::bytea[], sqlc.arg(analyzer_version)::text,
  sqlc.narg(run_id)::uuid, sqlc.narg(tool_history)::bytea, sqlc.arg(partial)::boolean
FROM threads t
WHERE t.id = sqlc.arg(thread_id)
  AND (sqlc.narg(reply_to_message_id)::uuid IS NULL OR EXISTS (
    SELECT 1 FROM messages r WHERE r.id = sqlc.narg(reply_to_message_id)::uuid AND r.thread_id = t.id))
ON CONFLICT (id) DO NOTHING
RETURNING id;

-- name: CountIndexedMessages :one
SELECT count(*) AS indexed FROM messages
WHERE space_id = sqlc.arg(space_id) AND analyzer_version IS NOT NULL;

-- name: CountMatchingMessages :one
SELECT count(*) AS matching FROM messages
WHERE space_id = sqlc.arg(space_id) AND search_tokens && sqlc.arg(probes)::bytea[];

-- name: ListSearchCandidates :many
SELECT m.id, m.thread_id, m.blocks, m.created_at FROM messages m
WHERE m.space_id = sqlc.arg(space_id) AND m.search_tokens && sqlc.arg(rarest)::bytea[]
  AND (SELECT count(DISTINCT (sqlc.arg(terms)::int[])[i]) FROM generate_subscripts(sqlc.arg(probes)::bytea[], 1) AS i
    WHERE (sqlc.arg(probes)::bytea[])[i] = ANY(m.search_tokens)) = sqlc.arg(term_count)::bigint
ORDER BY m.id DESC
LIMIT sqlc.arg(page_limit)::bigint;

-- name: ListUnindexedMessages :many
SELECT id, thread_id, space_id, blocks FROM messages
WHERE analyzer_version IS DISTINCT FROM sqlc.arg(analyzer_version)::text
  AND (sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid)
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: UpdateMessageSearchTokens :one
UPDATE messages SET search_tokens = sqlc.arg(search_tokens)::bytea[], analyzer_version = sqlc.arg(analyzer_version)::text
WHERE id = sqlc.arg(id)::uuid AND blocks = sqlc.arg(previous)::bytea
RETURNING id;

-- name: UpdateMessageBlocks :one
UPDATE messages SET blocks = sqlc.arg(blocks)::bytea, tool_history = sqlc.narg(tool_history)::bytea
WHERE id = sqlc.arg(id)::uuid AND thread_id = sqlc.arg(thread_id)
RETURNING id;

-- name: ListSealedMessages :many
SELECT id, thread_id, space_id, blocks, tool_history FROM messages
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: ResealMessageBlocks :one
UPDATE messages SET blocks = sqlc.arg(blocks)::bytea, tool_history = sqlc.narg(tool_history)::bytea
WHERE id = sqlc.arg(id)::uuid AND blocks = sqlc.arg(previous)::bytea
  AND tool_history IS NOT DISTINCT FROM sqlc.narg(previous_tool_history)::bytea
RETURNING id;

-- name: GetThreadOwner :one
SELECT t.space_id, o.personal_user_id AS user_id
FROM threads t
JOIN organizations o ON o.id = t.organization_id
WHERE t.id = sqlc.arg(id) AND o.personal_user_id IS NOT NULL;

-- name: GetMessage :one
SELECT m.id, m.thread_id, m.space_id, m.role, m.blocks, m.bot_id, m.author_user_id, a.name AS author_name, m.reply_to_message_id,
  m.created_at, m.tool_history, m.partial, m.run_id, p.role AS reply_role, p.blocks AS reply_blocks, p.bot_id AS reply_bot_id,
  p.author_user_id AS reply_author_user_id, pa.name AS reply_author_name
FROM messages m
LEFT JOIN users a ON a.id = m.author_user_id
LEFT JOIN messages p ON p.id = m.reply_to_message_id AND p.thread_id = m.thread_id
LEFT JOIN users pa ON pa.id = p.author_user_id
WHERE m.id = sqlc.arg(id)::uuid;

-- name: ListMessages :many
SELECT m.id, m.thread_id, m.space_id, m.role, m.blocks, m.bot_id, m.author_user_id, a.name AS author_name, m.reply_to_message_id,
  m.created_at, m.tool_history, m.partial, m.run_id, p.role AS reply_role, p.blocks AS reply_blocks, p.bot_id AS reply_bot_id,
  p.author_user_id AS reply_author_user_id, pa.name AS reply_author_name
FROM messages m
LEFT JOIN users a ON a.id = m.author_user_id
LEFT JOIN messages p ON p.id = m.reply_to_message_id AND p.thread_id = m.thread_id
LEFT JOIN users pa ON pa.id = p.author_user_id
WHERE m.thread_id = sqlc.arg(thread_id) AND (sqlc.narg(before)::uuid IS NULL OR m.id < sqlc.narg(before)::uuid)
ORDER BY m.id DESC
LIMIT sqlc.arg(page_limit)::bigint;

-- name: DeleteMessage :one
DELETE FROM messages
WHERE id = sqlc.arg(id)::uuid AND thread_id = sqlc.arg(thread_id) AND (role <> 'user' OR author_user_id = sqlc.arg(user_id))
RETURNING id;

-- name: ClearMessages :one
WITH deleted AS (
  DELETE FROM messages
  WHERE thread_id = sqlc.arg(thread_id) AND (role <> 'user' OR author_user_id = sqlc.arg(user_id))
  RETURNING id
)
SELECT count(*) AS deleted FROM deleted;

-- name: ListLatestSpoken :many
SELECT l.thread_id, l.space_id, l.id, l.blocks, l.created_at
FROM unnest(sqlc.arg(thread_ids)::uuid[]) AS o(thread_id)
JOIN LATERAL (
  SELECT x.thread_id, x.space_id, x.id, x.blocks, x.created_at FROM messages x
  WHERE x.thread_id = o.thread_id AND x.block_kinds && ARRAY['text', 'ask']::text[]
  ORDER BY x.id DESC LIMIT 1
) l ON true;

-- name: ListMessagesAfter :many
SELECT m.id, m.space_id, m.thread_id, m.role, m.blocks, m.bot_id, m.author_user_id, m.reply_to_message_id, m.created_at, m.tool_history,
  m.partial
FROM messages m
WHERE m.thread_id = sqlc.arg(thread_id) AND m.id > sqlc.arg(after)::uuid
ORDER BY m.id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: MarkThreadUnread :many
INSERT INTO thread_states (thread_id, user_id, space_id, unread, unread_marker)
SELECT t.id, sm.user_id, t.space_id, true, sqlc.arg(marker)
FROM threads t
JOIN space_members sm ON sm.space_id = t.space_id
WHERE t.id = sqlc.arg(thread_id) AND sm.user_id IS DISTINCT FROM sqlc.narg(except_user_id)::uuid
ON CONFLICT (thread_id, user_id) DO UPDATE SET unread = true, unread_marker = COALESCE(
  CASE WHEN thread_states.unread THEN thread_states.unread_marker END, EXCLUDED.unread_marker)
RETURNING user_id;
