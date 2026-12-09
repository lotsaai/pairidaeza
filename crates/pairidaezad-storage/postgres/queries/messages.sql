-- Message queries take a thread or space that the engine has already shown the caller reaches.

-- A page of keyring identifiers in order, after `after` when given, for re-encrypting every keyring's data keys.
-- name: ListKeyringsAfter :many
SELECT id FROM kms_keyrings
WHERE sqlc.narg(after)::text IS NULL OR id > sqlc.narg(after)::text
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- Adds a message to a thread. No row comes back when the id is already taken, or when the reply names no message of the thread.
-- `created_at` is the time of writing unless given (a transcript imported with its times). `search_tokens` are the beacons of the
-- message's words, computed by the analyzer `analyzer_version`.
-- name: InsertMessage :one
INSERT INTO messages (id, organization_id, space_id, thread_id, role, blocks, block_kinds, bot_id, author_user_id, reply_to_message_id,
  created_at, search_tokens, analyzer_version)
SELECT sqlc.arg(id)::uuid, t.organization_id, t.space_id, t.id, sqlc.arg(role)::text, sqlc.arg(blocks)::bytea,
  sqlc.arg(block_kinds)::text[], sqlc.narg(bot_id)::text, sqlc.narg(author_user_id)::text, sqlc.narg(reply_to_message_id)::uuid,
  COALESCE(sqlc.narg(created_at)::timestamptz, now()), sqlc.arg(search_tokens)::bytea[], sqlc.arg(analyzer_version)::text
FROM threads t
WHERE t.id = sqlc.arg(thread_id)
  AND (sqlc.narg(reply_to_message_id)::uuid IS NULL OR EXISTS (
    SELECT 1 FROM messages r WHERE r.id = sqlc.narg(reply_to_message_id)::uuid AND r.thread_id = t.id))
ON CONFLICT (id) DO NOTHING
RETURNING id;

-- How many messages of a space are indexed, for ranking.
-- name: CountIndexedMessages :one
SELECT count(*) AS indexed FROM messages
WHERE space_id = sqlc.arg(space_id) AND analyzer_version IS NOT NULL;

-- How many messages of a space hold any of the probes: the document frequency of one query term.
-- name: CountMatchingMessages :one
SELECT count(*) AS matching FROM messages
WHERE space_id = sqlc.arg(space_id) AND search_tokens && sqlc.arg(probes)::bytea[];

-- The newest messages of a space that hold a probe of the rarest term, which the GIN index serves, and a probe of every term:
-- `terms` names the term of each probe, and a row matches when the distinct terms of its probes number `term_count`.
-- name: ListSearchCandidates :many
SELECT m.id, m.thread_id, m.blocks, m.created_at FROM messages m
WHERE m.space_id = sqlc.arg(space_id) AND m.search_tokens && sqlc.arg(rarest)::bytea[]
  AND (SELECT count(DISTINCT (sqlc.arg(terms)::int[])[i]) FROM generate_subscripts(sqlc.arg(probes)::bytea[], 1) AS i
    WHERE (sqlc.arg(probes)::bytea[])[i] = ANY(m.search_tokens)) = sqlc.arg(term_count)::bigint
ORDER BY m.id DESC
LIMIT sqlc.arg(page_limit)::bigint;

-- A page of the messages not indexed by the analyzer `analyzer_version`, in identifier order, after `after` when given.
-- name: ListUnindexedMessages :many
SELECT id, thread_id, space_id, blocks FROM messages
WHERE analyzer_version IS DISTINCT FROM sqlc.arg(analyzer_version)::text
  AND (sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid)
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a message's search tokens, unless its blocks changed since they were read.
-- name: UpdateMessageSearchTokens :one
UPDATE messages SET search_tokens = sqlc.arg(search_tokens)::bytea[], analyzer_version = sqlc.arg(analyzer_version)::text
WHERE id = sqlc.arg(id)::uuid AND blocks = sqlc.arg(previous)::bytea
RETURNING id;

-- Replaces a message's sealed blocks, keeping their kinds, when the message is in the thread.
-- name: UpdateMessageBlocks :one
UPDATE messages SET blocks = sqlc.arg(blocks)::bytea
WHERE id = sqlc.arg(id)::uuid AND thread_id = sqlc.arg(thread_id)
RETURNING id;

-- A page of every message's sealed blocks in identifier order, after `after` when given, for sealing them again.
-- name: ListSealedMessages :many
SELECT id, thread_id, space_id, blocks FROM messages
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a message's sealed blocks with the same blocks sealed again, unless they changed since they were read.
-- name: ResealMessageBlocks :one
UPDATE messages SET blocks = sqlc.arg(blocks)::bytea
WHERE id = sqlc.arg(id)::uuid AND blocks = sqlc.arg(previous)::bytea
RETURNING id;

-- A thread's space and the user whose personal organization holds it, for importing a transcript into it.
-- name: GetThreadOwner :one
SELECT t.space_id, o.personal_user_id AS user_id
FROM threads t
JOIN organizations o ON o.id = t.organization_id
WHERE t.id = sqlc.arg(id) AND o.personal_user_id IS NOT NULL;

-- A message with its author's name and the message it answers, for the transcript.
-- name: GetMessage :one
SELECT m.id, m.thread_id, m.space_id, m.role, m.blocks, m.bot_id, m.author_user_id, a.name AS author_name, m.reply_to_message_id,
  m.created_at, p.role AS reply_role, p.blocks AS reply_blocks, p.bot_id AS reply_bot_id, p.author_user_id AS reply_author_user_id,
  pa.name AS reply_author_name
FROM messages m
LEFT JOIN users a ON a.id = m.author_user_id
LEFT JOIN messages p ON p.id = m.reply_to_message_id AND p.thread_id = m.thread_id
LEFT JOIN users pa ON pa.id = p.author_user_id
WHERE m.id = sqlc.arg(id)::uuid;

-- A page of a thread's transcript, newest first: the messages older than `before`, or the newest when it is absent.
-- name: ListMessages :many
SELECT m.id, m.thread_id, m.space_id, m.role, m.blocks, m.bot_id, m.author_user_id, a.name AS author_name, m.reply_to_message_id,
  m.created_at, p.role AS reply_role, p.blocks AS reply_blocks, p.bot_id AS reply_bot_id, p.author_user_id AS reply_author_user_id,
  pa.name AS reply_author_name
FROM messages m
LEFT JOIN users a ON a.id = m.author_user_id
LEFT JOIN messages p ON p.id = m.reply_to_message_id AND p.thread_id = m.thread_id
LEFT JOIN users pa ON pa.id = p.author_user_id
WHERE m.thread_id = sqlc.arg(thread_id) AND (sqlc.narg(before)::uuid IS NULL OR m.id < sqlc.narg(before)::uuid)
ORDER BY m.id DESC
LIMIT sqlc.arg(page_limit)::bigint;

-- Deletes a message: a bot's or the application's by anyone who reaches the thread, a person's only by its author.
-- name: DeleteMessage :one
DELETE FROM messages
WHERE id = sqlc.arg(id)::uuid AND thread_id = sqlc.arg(thread_id) AND (role <> 'user' OR author_user_id = sqlc.arg(user_id))
RETURNING id;

-- Deletes, in one statement, every message of a thread the delete rule above allows: the caller's own and every bot's or the application's.
-- Answers how many it deleted.
-- name: ClearMessages :one
WITH deleted AS (
  DELETE FROM messages
  WHERE thread_id = sqlc.arg(thread_id) AND (role <> 'user' OR author_user_id = sqlc.arg(user_id))
  RETURNING id
)
SELECT count(*) AS deleted FROM deleted;

-- The newest message with words (text or a question) of each listed thread that has one, for the chat list's preview.
-- name: ListLatestSpoken :many
SELECT l.thread_id, l.space_id, l.id, l.blocks, l.created_at
FROM unnest(sqlc.arg(thread_ids)::text[]) AS o(thread_id)
JOIN LATERAL (
  SELECT x.thread_id, x.space_id, x.id, x.blocks, x.created_at FROM messages x
  WHERE x.thread_id = o.thread_id AND x.block_kinds && ARRAY['text', 'ask']::text[]
  ORDER BY x.id DESC LIMIT 1
) l ON true;
