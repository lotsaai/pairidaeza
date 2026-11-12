-- name: InitializeOwner :one
INSERT INTO bot_owners (issuer, subject) VALUES ($1, $2)
ON CONFLICT DO NOTHING RETURNING issuer;

-- name: ListBots :many
SELECT * FROM bots WHERE issuer = $1 AND subject = $2 ORDER BY created_at, id;

-- name: GetBot :one
SELECT * FROM bots WHERE issuer = $1 AND subject = $2 AND id = $3;

-- name: InsertBot :one
INSERT INTO bots (issuer, subject, id, space_id, parent_bot_id, definition)
VALUES ($1, $2, $3, $4, $5, $6) RETURNING *;

-- name: UpdateBot :one
UPDATE bots SET definition = $5, revision = revision + 1, updated_at = now()
WHERE issuer = $1 AND subject = $2 AND id = $3 AND revision = $4
RETURNING *;

-- name: InsertDefaultBot :one
INSERT INTO bots (issuer, subject, id, space_id, definition, is_default)
VALUES ($1, $2, $3, $4, $5, true)
ON CONFLICT (issuer, subject) WHERE is_default DO NOTHING RETURNING id;

-- name: DeleteBot :one
DELETE FROM bots WHERE issuer = $1 AND subject = $2 AND id = $3 AND NOT is_default RETURNING id;
