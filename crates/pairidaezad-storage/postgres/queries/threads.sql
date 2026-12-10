-- Every thread query reaches threads only through the caller's space memberships; state and sections are the caller's own.

-- Starts a bot's own thread, whose identifier is the bot's, in the bot's space and that space's organization.
-- name: InsertBotThread :one
INSERT INTO threads (id, organization_id, space_id, bot_id)
SELECT sqlc.arg(id)::uuid, s.organization_id, s.id, sqlc.narg(bot_id)::uuid FROM spaces s WHERE s.id = sqlc.arg(space_id)
RETURNING id;

-- name: ListChats :many
SELECT t.id, t.space_id, t.bot_id, t.name, b.definition AS bot_definition,
  COALESCE(s.pinned, false) AS pinned, COALESCE(s.archived, false) AS archived, COALESCE(s.unread, false) AS unread,
  s.unread_marker, s.snoozed_until, s.section_id
FROM threads t
JOIN space_members m ON m.space_id = t.space_id
JOIN users u ON u.id = m.user_id
LEFT JOIN bots b ON b.id = t.bot_id
LEFT JOIN thread_states s ON s.thread_id = t.id AND s.user_id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY s.position IS NOT NULL, s.position, t.created_at DESC, t.id DESC;

-- name: ListGroupBots :many
SELECT g.thread_id, g.bot_id
FROM thread_bots g
JOIN space_members m ON m.space_id = g.space_id
JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY g.thread_id, g.position;

-- name: GetThread :one
SELECT t.id, t.organization_id, t.space_id, t.bot_id, t.name, u.id AS user_id, u.name AS user_name FROM threads t
JOIN space_members m ON m.space_id = t.space_id
JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND t.id = sqlc.arg(id);

-- name: InsertGroup :one
INSERT INTO threads (id, organization_id, space_id, name)
SELECT sqlc.arg(id), m.organization_id, m.space_id, sqlc.arg(name)
FROM space_members m JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id)
RETURNING id;

-- Adds the bots that are in the group's space, in the order given; fewer rows than bots means some bot is elsewhere.
-- name: InsertGroupBots :many
INSERT INTO thread_bots (thread_id, space_id, bot_id, position)
SELECT t.id, t.space_id, b.id, (o.position - 1)::int
FROM threads t
JOIN unnest(sqlc.arg(bot_ids)::uuid[]) WITH ORDINALITY AS o(bot_id, position) ON true
JOIN bots b ON b.id = o.bot_id AND b.space_id = t.space_id
WHERE t.id = sqlc.arg(thread_id)
RETURNING bot_id;

-- Locks a group the caller reaches, so concurrent joins cannot pass the size limit.
-- name: LockGroup :one
SELECT t.id, t.space_id FROM threads t
JOIN space_members m ON m.space_id = t.space_id
JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND t.id = sqlc.arg(id) AND t.name IS NOT NULL
FOR UPDATE OF t;

-- name: InsertGroupBot :one
INSERT INTO thread_bots (thread_id, space_id, bot_id, position)
SELECT t.id, t.space_id, b.id, (SELECT count(*) FROM thread_bots g WHERE g.thread_id = t.id)::int
FROM threads t JOIN bots b ON b.id = sqlc.arg(bot_id) AND b.space_id = t.space_id
WHERE t.id = sqlc.arg(thread_id)
RETURNING bot_id;

-- name: DeleteGroup :one
DELETE FROM threads t
USING space_members m JOIN users u ON u.id = m.user_id
WHERE m.space_id = t.space_id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
  AND t.id = sqlc.arg(id) AND t.name IS NOT NULL
RETURNING t.id;

-- Deletes the groups that hold a bot and fewer than three bots: the groups its leaving would leave with fewer than two.
-- name: DeleteGroupsLeftSmall :many
DELETE FROM threads t
WHERE t.name IS NOT NULL
  AND t.id IN (SELECT g.thread_id FROM thread_bots g WHERE g.bot_id = sqlc.arg(bot_id))
  AND (SELECT count(*) FROM thread_bots g WHERE g.thread_id = t.id) < 3
RETURNING t.id;

-- Changes only the supplied fields; a section must be the caller's own in the thread's space, and a marker a message of the thread.
-- name: UpsertThreadState :one
INSERT INTO thread_states (thread_id, user_id, space_id, pinned, archived, unread, unread_marker, snoozed_until, section_id)
SELECT t.id, m.user_id, t.space_id, COALESCE(sqlc.narg(pinned), false) AS pinned, COALESCE(sqlc.narg(archived), false) AS archived,
  COALESCE(sqlc.narg(unread), false) AS unread, sqlc.narg(unread_marker)::uuid, sqlc.narg(snoozed_until), sqlc.narg(section_id)::uuid
FROM threads t
JOIN space_members m ON m.space_id = t.space_id
JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND t.id = sqlc.arg(id)
  AND (sqlc.narg(section_id)::uuid IS NULL OR EXISTS (
    SELECT 1 FROM sections c WHERE c.id = sqlc.narg(section_id)::uuid AND c.space_id = t.space_id AND c.user_id = m.user_id))
  AND (sqlc.narg(unread_marker)::uuid IS NULL OR EXISTS (
    SELECT 1 FROM messages x WHERE x.id = sqlc.narg(unread_marker)::uuid AND x.thread_id = t.id))
ON CONFLICT (thread_id, user_id) DO UPDATE SET
  pinned = COALESCE(sqlc.narg(pinned), thread_states.pinned),
  archived = COALESCE(sqlc.narg(archived), thread_states.archived),
  unread = COALESCE(sqlc.narg(unread), thread_states.unread),
  unread_marker = CASE WHEN sqlc.arg(set_unread_marker)::boolean THEN EXCLUDED.unread_marker ELSE thread_states.unread_marker END,
  snoozed_until = CASE WHEN sqlc.arg(set_snoozed_until)::boolean THEN EXCLUDED.snoozed_until ELSE thread_states.snoozed_until END,
  section_id = CASE WHEN sqlc.arg(set_section_id)::boolean THEN EXCLUDED.section_id ELSE thread_states.section_id END
RETURNING thread_id;

-- Gives each listed thread the caller reaches the position of its place in the list; fewer rows than ids means some id is not theirs.
-- name: SetThreadPositions :many
INSERT INTO thread_states (thread_id, user_id, space_id, position)
SELECT t.id, m.user_id, t.space_id, o.position
FROM unnest(sqlc.arg(chat_ids)::uuid[]) WITH ORDINALITY AS o(chat_id, position)
JOIN threads t ON t.id = o.chat_id
JOIN space_members m ON m.space_id = t.space_id
JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ON CONFLICT (thread_id, user_id) DO UPDATE SET position = EXCLUDED.position
RETURNING thread_id;

-- name: ListSections :many
SELECT c.id, c.space_id, c.name FROM sections c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY c.created_at, c.id;

-- name: InsertSection :one
INSERT INTO sections (id, organization_id, space_id, user_id, name)
SELECT sqlc.arg(id), m.organization_id, m.space_id, m.user_id, sqlc.arg(name)
FROM space_members m JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id)
RETURNING id, space_id, name;

-- name: RenameSection :one
UPDATE sections c SET name = sqlc.arg(name)
FROM users u
WHERE u.id = c.user_id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
RETURNING c.id, c.space_id, c.name;

-- name: DeleteSection :one
DELETE FROM sections c
USING users u
WHERE u.id = c.user_id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
RETURNING c.id;
