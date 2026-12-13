-- Every bot query reaches bots only through the caller's space memberships.

-- name: ListBots :many
SELECT b.* FROM bots b
JOIN space_members m ON m.space_id = b.space_id
JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY b.created_at, b.id;

-- name: GetBot :one
SELECT b.* FROM bots b
JOIN space_members m ON m.space_id = b.space_id
JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND b.id = sqlc.arg(id);

-- A member who does not own the space creates bots only while its policy lets members.
-- name: InsertBot :one
INSERT INTO bots (id, organization_id, space_id, created_by, parent_bot_id, definition)
SELECT sqlc.arg(id), m.organization_id, m.space_id, u.id, sqlc.narg(parent_bot_id), sqlc.arg(definition)
FROM space_members m JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id)
  AND (m.role = 'owner' OR NOT EXISTS (SELECT 1 FROM space_policies p WHERE p.space_id = m.space_id AND NOT p.members_create_bots))
RETURNING *;

-- Whether the caller belongs to the space, and whether its policy stops them creating bots.
-- name: GetBotCreationLock :one
SELECT (m.role <> 'owner' AND EXISTS (SELECT 1 FROM space_policies p WHERE p.space_id = m.space_id AND NOT p.members_create_bots))::boolean
  AS locked
FROM space_members m JOIN users u ON u.id = m.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id);

-- The model a space's policy runs every bot on, when it sets one.
-- name: GetSpacePolicyModel :one
SELECT model_provider::text AS provider, model_id::text AS model_id FROM space_policies
WHERE space_id = sqlc.arg(space_id) AND model_provider IS NOT NULL;

-- name: UpdateBot :one
UPDATE bots b SET definition = sqlc.arg(definition), revision = b.revision + 1, updated_at = now()
FROM space_members m JOIN users u ON u.id = m.user_id
WHERE m.space_id = b.space_id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
  AND b.id = sqlc.arg(id) AND b.revision = sqlc.arg(revision)
RETURNING b.*;

-- name: InsertDefaultBot :one
INSERT INTO bots (id, organization_id, space_id, created_by, definition, is_default)
VALUES (sqlc.arg(id), sqlc.arg(organization_id), sqlc.arg(space_id), sqlc.arg(created_by), sqlc.arg(definition), true)
ON CONFLICT (space_id) WHERE is_default DO NOTHING RETURNING id;

-- name: DeleteBot :one
DELETE FROM bots b
USING space_members m JOIN users u ON u.id = m.user_id
WHERE m.space_id = b.space_id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
  AND b.id = sqlc.arg(id) AND NOT b.is_default
RETURNING b.id, b.space_id;
