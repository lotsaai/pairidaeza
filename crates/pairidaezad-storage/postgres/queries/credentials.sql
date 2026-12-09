-- Credential queries reach a user's model credentials only through the caller's (issuer, subject), except the resealing pair, which
-- visits every row.

-- Stores the caller's sealed key for a connection, replacing any stored before. No row comes back when the caller has no user row.
-- name: UpsertModelCredential :one
INSERT INTO model_credentials (user_id, id, provider, base_url, api_key)
SELECT u.id, sqlc.arg(id), sqlc.arg(provider), sqlc.narg(base_url), sqlc.arg(api_key)::bytea
FROM users u
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ON CONFLICT (user_id, id) DO UPDATE
SET provider = EXCLUDED.provider, base_url = EXCLUDED.base_url, api_key = EXCLUDED.api_key, updated_at = now()
RETURNING user_id;

-- Deletes the caller's key for a connection, when stored.
-- name: DeleteModelCredential :many
DELETE FROM model_credentials c
USING users u
WHERE c.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
RETURNING c.id;

-- The caller's sealed key for a connection, and the user it is sealed for.
-- name: GetModelCredential :one
SELECT c.user_id, c.api_key FROM model_credentials c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id);

-- A page of every sealed key in (user, id) order, after the given pair when one is given, for sealing them again.
-- name: ListSealedModelCredentials :many
SELECT user_id, id, api_key FROM model_credentials
WHERE sqlc.narg(after_user_id)::text IS NULL OR (user_id, id) > (sqlc.narg(after_user_id)::text, sqlc.narg(after_id)::text)
ORDER BY user_id, id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a sealed key with the same key sealed again, unless it changed since it was read.
-- name: ResealModelCredential :one
UPDATE model_credentials SET api_key = sqlc.arg(api_key)::bytea
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id) AND api_key = sqlc.arg(previous)::bytea
RETURNING id;
