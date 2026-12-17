
-- name: UpsertModelCredential :one
INSERT INTO model_credentials (user_id, id, provider, base_url, label, secret)
SELECT u.id, sqlc.arg(id), sqlc.arg(provider), sqlc.narg(base_url), sqlc.arg(label), sqlc.arg(secret)::bytea
FROM users u
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ON CONFLICT (user_id, id) DO UPDATE
SET provider = EXCLUDED.provider, base_url = EXCLUDED.base_url, label = EXCLUDED.label, secret = EXCLUDED.secret, updated_at = now()
RETURNING user_id;

-- name: LockModelCredential :one
SELECT c.user_id, c.secret FROM model_credentials c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
FOR UPDATE OF c;

-- name: UpdateModelConnection :one
UPDATE model_credentials SET provider = sqlc.arg(provider), base_url = sqlc.narg(base_url), label = sqlc.arg(label),
  secret = sqlc.arg(secret)::bytea, updated_at = now()
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id)
RETURNING id;

-- name: DeleteModelCredential :many
DELETE FROM model_credentials c
USING users u
WHERE c.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
RETURNING c.id;

-- name: GetModelCredential :one
SELECT c.user_id, c.provider, c.base_url, c.secret FROM model_credentials c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id);

-- name: ListModelConnections :many
SELECT c.user_id, c.id, c.provider, c.base_url, c.label, c.secret FROM model_credentials c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY c.created_at, c.id;

-- name: ListProviderConnections :many
SELECT id, base_url, secret FROM model_credentials
WHERE user_id = sqlc.arg(user_id) AND provider = sqlc.arg(provider)
ORDER BY updated_at DESC, id;

-- name: GetUserCredential :one
SELECT id, provider, base_url, secret FROM model_credentials
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id);

-- name: LockUserCredential :one
SELECT provider, base_url, label, secret FROM model_credentials
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id)
FOR UPDATE;

-- name: ListSealedModelCredentials :many
SELECT user_id, id, secret FROM model_credentials
WHERE sqlc.narg(after_user_id)::uuid IS NULL OR (user_id, id) > (sqlc.narg(after_user_id)::uuid, sqlc.narg(after_id)::uuid)
ORDER BY user_id, id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: ResealModelCredential :one
UPDATE model_credentials SET secret = sqlc.arg(secret)::bytea
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id) AND secret = sqlc.arg(previous)::bytea
RETURNING id;

-- name: ListUserRoleChoices :many
SELECT role, position, provider, model_id, thinking_level, credential_id FROM model_role_choices
WHERE user_id = sqlc.arg(user_id)
ORDER BY role, position;

-- name: DeleteUserRoleChoices :many
DELETE FROM model_role_choices WHERE user_id = sqlc.arg(user_id) AND role = sqlc.arg(role)
RETURNING position;

-- name: InsertUserRoleChoice :one
INSERT INTO model_role_choices (user_id, role, position, provider, model_id, thinking_level, credential_id)
VALUES (sqlc.arg(user_id), sqlc.arg(role), sqlc.arg(position)::int, sqlc.arg(provider), sqlc.arg(model_id), sqlc.narg(thinking_level),
  sqlc.narg(credential_id))
RETURNING position;

-- name: GetSpaceMember :one
SELECT u.id AS user_id FROM users u
JOIN space_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id);

-- name: ListSpaceRoleChoices :many
SELECT role, position, provider, model_id, thinking_level, credential_id FROM space_model_role_choices
WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id)
ORDER BY role, position;

-- name: GetSpaceModelsOverride :one
SELECT EXISTS (
  SELECT 1 FROM space_setting_overrides WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND setting = 'models'
) AS overridden;

-- name: InsertSpaceModelsOverride :many
INSERT INTO space_setting_overrides (space_id, user_id, setting) VALUES (sqlc.arg(space_id), sqlc.arg(user_id), 'models')
ON CONFLICT DO NOTHING
RETURNING space_id;

-- name: DeleteSpaceModelsOverride :many
DELETE FROM space_setting_overrides o
WHERE o.space_id = sqlc.arg(space_id) AND o.user_id = sqlc.arg(user_id) AND o.setting = 'models'
RETURNING o.space_id;

-- name: DeleteSpaceChoices :many
DELETE FROM space_model_role_choices c WHERE c.space_id = sqlc.arg(space_id) AND c.user_id = sqlc.arg(user_id)
RETURNING c.position;

-- name: CopyAccountChoicesToSpace :many
INSERT INTO space_model_role_choices (space_id, user_id, role, position, provider, model_id, thinking_level, credential_id)
SELECT sqlc.arg(space_id), a.user_id, a.role, a.position, a.provider, a.model_id, a.thinking_level, a.credential_id
FROM model_role_choices a WHERE a.user_id = sqlc.arg(user_id)
RETURNING position;

-- name: DeleteSpaceRoleChoices :many
DELETE FROM space_model_role_choices WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND role = sqlc.arg(role)
RETURNING position;

-- name: InsertSpaceRoleChoice :one
INSERT INTO space_model_role_choices (space_id, user_id, role, position, provider, model_id, thinking_level, credential_id)
VALUES (sqlc.arg(space_id), sqlc.arg(user_id), sqlc.arg(role), sqlc.arg(position)::int, sqlc.arg(provider), sqlc.arg(model_id),
  sqlc.narg(thinking_level), sqlc.narg(credential_id))
RETURNING position;

-- name: ListConnectionChoices :many
SELECT a.role, a.position FROM model_role_choices a
WHERE a.user_id = sqlc.arg(user_id) AND a.provider = sqlc.arg(provider)
  AND (a.credential_id = sqlc.arg(credential_id)::uuid OR (sqlc.arg(last)::boolean AND a.credential_id IS NULL))
UNION ALL
SELECT s.role, s.position FROM space_model_role_choices s
WHERE s.user_id = sqlc.arg(user_id) AND s.provider = sqlc.arg(provider)
  AND (s.credential_id = sqlc.arg(credential_id)::uuid OR (sqlc.arg(last)::boolean AND s.credential_id IS NULL));

-- name: DeleteUnnamedAccountChoices :many
DELETE FROM model_role_choices a WHERE a.user_id = sqlc.arg(user_id) AND a.provider = sqlc.arg(provider) AND a.credential_id IS NULL
RETURNING a.position;

-- name: DeleteUnnamedSpaceChoices :many
DELETE FROM space_model_role_choices s WHERE s.user_id = sqlc.arg(user_id) AND s.provider = sqlc.arg(provider) AND s.credential_id IS NULL
RETURNING s.position;

-- name: ListProviderBots :many
SELECT (b.definition->>'name')::text AS name, count(*) OVER () AS total FROM bots b
JOIN space_members m ON m.space_id = b.space_id AND m.user_id = b.created_by
WHERE b.created_by = sqlc.arg(user_id) AND b.definition->'model'->>'provider' = sqlc.arg(provider)::text
ORDER BY name
LIMIT 3;

-- name: ListProviderRoutines :many
SELECT r.name, count(*) OVER () AS total FROM routines r
JOIN space_members m ON m.space_id = r.space_id AND m.user_id = r.created_by
WHERE r.created_by = sqlc.arg(user_id) AND r.active AND r.model_provider = sqlc.arg(provider)::text
ORDER BY r.name
LIMIT 3;
