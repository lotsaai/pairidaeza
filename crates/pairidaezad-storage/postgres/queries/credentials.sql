-- Credential queries reach a user's model connections and model choices through the caller's (issuer, subject) or a user id the
-- engine has already resolved for a run, except the resealing pair, which visits every row.

-- Stores the caller's connection with its sealed secret, replacing any stored before. No row comes back when the caller has no user
-- row.
-- name: UpsertModelCredential :one
INSERT INTO model_credentials (user_id, id, provider, base_url, label, secret)
SELECT u.id, sqlc.arg(id), sqlc.arg(provider), sqlc.narg(base_url), sqlc.arg(label), sqlc.arg(secret)::bytea
FROM users u
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ON CONFLICT (user_id, id) DO UPDATE
SET provider = EXCLUDED.provider, base_url = EXCLUDED.base_url, label = EXCLUDED.label, secret = EXCLUDED.secret, updated_at = now()
RETURNING user_id;

-- The caller's sealed secret for a connection and the user it is sealed for, locked until the transaction ends: where a save without
-- a key reads the secret it seals again with the new settings.
-- name: LockModelCredential :one
SELECT c.user_id, c.secret FROM model_credentials c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
FOR UPDATE OF c;

-- Changes what a user's stored connection reaches and its sealed secret.
-- name: UpdateModelConnection :one
UPDATE model_credentials SET provider = sqlc.arg(provider), base_url = sqlc.narg(base_url), label = sqlc.arg(label),
  secret = sqlc.arg(secret)::bytea, updated_at = now()
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id)
RETURNING id;

-- Deletes the caller's connection, when stored.
-- name: DeleteModelCredential :many
DELETE FROM model_credentials c
USING users u
WHERE c.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
RETURNING c.id;

-- The caller's connection with its sealed secret, and the user it is sealed for.
-- name: GetModelCredential :one
SELECT c.user_id, c.provider, c.base_url, c.secret FROM model_credentials c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id);

-- The caller's connections with their sealed secrets, oldest first.
-- name: ListModelConnections :many
SELECT c.user_id, c.id, c.provider, c.base_url, c.label, c.secret FROM model_credentials c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY c.created_at, c.id;

-- A user's connections of a provider with their sealed secrets, newest first: where a run finds the connection that runs a model.
-- name: ListProviderConnections :many
SELECT id, base_url, secret FROM model_credentials
WHERE user_id = sqlc.arg(user_id) AND provider = sqlc.arg(provider)
ORDER BY updated_at DESC, id;

-- A user's connection with its sealed secret, for the run that calls its model.
-- name: GetUserCredential :one
SELECT id, provider, base_url, secret FROM model_credentials
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id);

-- A user's connection with its sealed secret, locked until the transaction ends: where a run reads a sign-in it may refresh, so one
-- refresh runs at a time and each reads what the last one sealed.
-- name: LockUserCredential :one
SELECT provider, base_url, label, secret FROM model_credentials
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id)
FOR UPDATE;

-- A page of every sealed secret in (user, id) order, after the given pair when one is given, for sealing them again.
-- name: ListSealedModelCredentials :many
SELECT user_id, id, secret FROM model_credentials
WHERE sqlc.narg(after_user_id)::uuid IS NULL OR (user_id, id) > (sqlc.narg(after_user_id)::uuid, sqlc.narg(after_id)::uuid)
ORDER BY user_id, id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a sealed secret with the same secret sealed again, unless it changed since it was read.
-- name: ResealModelCredential :one
UPDATE model_credentials SET secret = sqlc.arg(secret)::bytea
WHERE user_id = sqlc.arg(user_id) AND id = sqlc.arg(id) AND secret = sqlc.arg(previous)::bytea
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

-- Copies a member's account-wide choices into one space, so the space starts its own models where the account is.
-- name: CopyAccountChoicesToSpace :many
INSERT INTO space_model_role_choices (space_id, user_id, role, position, provider, model_id, thinking_level, credential_id)
SELECT sqlc.arg(space_id), a.user_id, a.role, a.position, a.provider, a.model_id, a.thinking_level, a.credential_id
FROM model_role_choices a WHERE a.user_id = sqlc.arg(user_id)
RETURNING position;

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

-- The role and position of each of a user's choices, in their account and in every space, that a connection of `provider` runs: those
-- naming it, and, when it is the provider's last connection, those naming no connection.
-- name: ListConnectionChoices :many
SELECT a.role, a.position FROM model_role_choices a
WHERE a.user_id = sqlc.arg(user_id) AND a.provider = sqlc.arg(provider)
  AND (a.credential_id = sqlc.arg(credential_id)::uuid OR (sqlc.arg(last)::boolean AND a.credential_id IS NULL))
UNION ALL
SELECT s.role, s.position FROM space_model_role_choices s
WHERE s.user_id = sqlc.arg(user_id) AND s.provider = sqlc.arg(provider)
  AND (s.credential_id = sqlc.arg(credential_id)::uuid OR (sqlc.arg(last)::boolean AND s.credential_id IS NULL));

-- Forgets a user's account-wide choices of `provider` that name no connection: they ran on the provider's last connection, which is
-- being disconnected. Choices naming a connection go with it.
-- name: DeleteUnnamedAccountChoices :many
DELETE FROM model_role_choices a WHERE a.user_id = sqlc.arg(user_id) AND a.provider = sqlc.arg(provider) AND a.credential_id IS NULL
RETURNING a.position;

-- Forgets a user's choices of `provider` that name no connection in every space, as `DeleteUnnamedAccountChoices` does for the account.
-- name: DeleteUnnamedSpaceChoices :many
DELETE FROM space_model_role_choices s WHERE s.user_id = sqlc.arg(user_id) AND s.provider = sqlc.arg(provider) AND s.credential_id IS NULL
RETURNING s.position;

-- The names of the first three bots a user created that run their own model of `provider`, in spaces they still belong to, and how many
-- there are.
-- name: ListProviderBots :many
SELECT (b.definition->>'name')::text AS name, count(*) OVER () AS total FROM bots b
JOIN space_members m ON m.space_id = b.space_id AND m.user_id = b.created_by
WHERE b.created_by = sqlc.arg(user_id) AND b.definition->'model'->>'provider' = sqlc.arg(provider)::text
ORDER BY name
LIMIT 3;

-- The names of the first three active routines a user created that run on a model of `provider`, in spaces they still belong to, and
-- how many there are.
-- name: ListProviderRoutines :many
SELECT r.name, count(*) OVER () AS total FROM routines r
JOIN space_members m ON m.space_id = r.space_id AND m.user_id = r.created_by
WHERE r.created_by = sqlc.arg(user_id) AND r.active AND r.model_provider = sqlc.arg(provider)::text
ORDER BY r.name
LIMIT 3;
