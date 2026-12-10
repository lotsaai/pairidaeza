-- Credential queries reach a user's model connections and model choices through the caller's (issuer, subject) or a user id the
-- engine has already resolved for a run, except the resealing pair, which visits every row.

-- Stores the caller's connection with its sealed key, replacing any stored before. No row comes back when the caller has no user row.
-- name: UpsertModelCredential :one
INSERT INTO model_credentials (user_id, id, provider, base_url, api_key, label, settings)
SELECT u.id, sqlc.arg(id), sqlc.arg(provider), sqlc.narg(base_url), sqlc.arg(api_key)::bytea, sqlc.arg(label), sqlc.arg(settings)::jsonb
FROM users u
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ON CONFLICT (user_id, id) DO UPDATE
SET provider = EXCLUDED.provider, base_url = EXCLUDED.base_url, api_key = EXCLUDED.api_key, label = EXCLUDED.label,
  settings = EXCLUDED.settings, updated_at = now()
RETURNING user_id;

-- Changes the settings of the caller's stored connection, keeping its key. No row comes back when it is not stored.
-- name: UpdateModelConnection :one
UPDATE model_credentials c SET provider = sqlc.arg(provider), base_url = sqlc.narg(base_url), label = sqlc.arg(label),
  settings = sqlc.arg(settings)::jsonb, updated_at = now()
FROM users u
WHERE c.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
RETURNING c.user_id;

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

-- The caller's connections, oldest first, without their keys.
-- name: ListModelConnections :many
SELECT c.id, c.provider, c.base_url, c.label, c.settings FROM model_credentials c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY c.created_at, c.id;

-- A user's connections of a provider, newest first, without their keys: where a run finds the connection that runs a model.
-- name: ListProviderConnections :many
SELECT id, base_url, settings FROM model_credentials
WHERE user_id = sqlc.arg(user_id) AND provider = sqlc.arg(provider)
ORDER BY updated_at DESC, id;

-- A user's connection with its sealed key, for the run that calls its model.
-- name: GetUserCredential :one
SELECT id, provider, base_url, settings, api_key FROM model_credentials
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id);

-- A page of every sealed key in (user, id) order, after the given pair when one is given, for sealing them again.
-- name: ListSealedModelCredentials :many
SELECT user_id, id, api_key FROM model_credentials
WHERE sqlc.narg(after_user_id)::uuid IS NULL OR (user_id, id) > (sqlc.narg(after_user_id)::uuid, sqlc.narg(after_id)::uuid)
ORDER BY user_id, id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a sealed key with the same key sealed again, unless it changed since it was read.
-- name: ResealModelCredential :one
UPDATE model_credentials SET api_key = sqlc.arg(api_key)::bytea
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id) AND api_key = sqlc.arg(previous)::bytea
RETURNING id;

-- A user's account-wide model choices, by role then position.
-- name: ListUserRoleChoices :many
SELECT role, position, provider, model_id, thinking_level, credential_id FROM model_role_choices
WHERE user_id = sqlc.arg(user_id)
ORDER BY role, position;

-- Forgets a user's account-wide choices for a role, before the new list is written.
-- name: DeleteUserRoleChoices :many
DELETE FROM model_role_choices WHERE user_id = sqlc.arg(user_id) AND role = sqlc.arg(role)
RETURNING position;

-- Records one of a user's account-wide choices for a role.
-- name: InsertUserRoleChoice :one
INSERT INTO model_role_choices (user_id, role, position, provider, model_id, thinking_level, credential_id)
VALUES (sqlc.arg(user_id), sqlc.arg(role), sqlc.arg(position)::int, sqlc.arg(provider), sqlc.arg(model_id), sqlc.narg(thinking_level),
  sqlc.narg(credential_id))
RETURNING position;

-- The caller's user id, when the caller belongs to the space.
-- name: GetSpaceMember :one
SELECT u.id AS user_id FROM users u
JOIN space_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id);

-- A member's choices for one space, by role then position.
-- name: ListSpaceRoleChoices :many
SELECT role, position, provider, model_id, thinking_level, credential_id FROM space_model_role_choices
WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id)
ORDER BY role, position;

-- Whether a member's space replaces their account's models with its own.
-- name: GetSpaceModelsOverride :one
SELECT EXISTS (
  SELECT 1 FROM space_setting_overrides WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND setting = 'models'
) AS overridden;

-- Makes a member's space replace their account's models with its own.
-- name: InsertSpaceModelsOverride :many
INSERT INTO space_setting_overrides (space_id, user_id, setting) VALUES (sqlc.arg(space_id), sqlc.arg(user_id), 'models')
ON CONFLICT DO NOTHING
RETURNING space_id;

-- Makes a member's space follow their account's models again; its own choices go with `DeleteSpaceChoices`.
-- name: DeleteSpaceModelsOverride :many
DELETE FROM space_setting_overrides o
WHERE o.space_id = sqlc.arg(space_id) AND o.user_id = sqlc.arg(user_id) AND o.setting = 'models'
RETURNING o.space_id;

-- Forgets every choice a member made for one space.
-- name: DeleteSpaceChoices :many
DELETE FROM space_model_role_choices c WHERE c.space_id = sqlc.arg(space_id) AND c.user_id = sqlc.arg(user_id)
RETURNING c.position;

-- Forgets a member's choices for a role in one space, before the new list is written.
-- name: DeleteSpaceRoleChoices :many
DELETE FROM space_model_role_choices WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND role = sqlc.arg(role)
RETURNING position;

-- Records one of a member's choices for a role in one space.
-- name: InsertSpaceRoleChoice :one
INSERT INTO space_model_role_choices (space_id, user_id, role, position, provider, model_id, thinking_level, credential_id)
VALUES (sqlc.arg(space_id), sqlc.arg(user_id), sqlc.arg(role), sqlc.arg(position)::int, sqlc.arg(provider), sqlc.arg(model_id),
  sqlc.narg(thinking_level), sqlc.narg(credential_id))
RETURNING position;
