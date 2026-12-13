-- Voice queries reach one person's voice connections, account-wide, and what one copy of their voice chose for each: the account's (no
-- space) or a space's own for them. The caller is resolved to their user id first; every later query is keyed by it.

-- The caller's user id.
-- name: GetVoiceUser :one
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- The caller's user id, held until the transaction ends so two writes to their connections take turns.
-- name: LockVoiceUser :one
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject) FOR UPDATE;

-- Whether the user belongs to the space; a write holds their place in it until the transaction ends.
-- name: GetVoiceMember :one
SELECT user_id FROM space_members WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) FOR UPDATE;

-- Whether the space replaces the member's voice with its own.
-- name: GetVoiceOverride :one
SELECT EXISTS (
  SELECT 1 FROM space_setting_overrides WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND setting = 'voice'
) AS overridden;

-- Makes the space replace the member's voice with its own.
-- name: InsertVoiceOverride :many
INSERT INTO space_setting_overrides (space_id, user_id, setting) VALUES (sqlc.arg(space_id), sqlc.arg(user_id), 'voice')
ON CONFLICT DO NOTHING
RETURNING space_id;

-- Makes the space use the member's account voice again.
-- name: DeleteVoiceOverride :many
DELETE FROM space_setting_overrides o
WHERE o.space_id = sqlc.arg(space_id) AND o.user_id = sqlc.arg(user_id) AND o.setting = 'voice'
RETURNING o.space_id;

-- Forgets the space's own choices for the member.
-- name: DeleteSpaceVoicePreferences :many
DELETE FROM voice_preferences p WHERE p.user_id = sqlc.arg(user_id) AND p.space_id = sqlc.arg(space_id)::uuid
RETURNING p.connection_id;

-- Starts the space's own choices from the account's.
-- name: CopyAccountVoicePreferences :many
INSERT INTO voice_preferences (user_id, space_id, connection_id, voice_id, speech_model, is_default)
SELECT p.user_id, sqlc.arg(space_id)::uuid, p.connection_id, p.voice_id, p.speech_model, p.is_default FROM voice_preferences p
WHERE p.user_id = sqlc.arg(user_id) AND p.space_id IS NULL
RETURNING connection_id;

-- The user's voice connections, newest first.
-- name: ListVoiceConnections :many
SELECT id, provider, secret FROM voice_connections WHERE user_id = sqlc.arg(user_id) ORDER BY created_at DESC, id DESC;

-- The user's connection to one provider.
-- name: GetVoiceConnection :one
SELECT id, secret FROM voice_connections WHERE user_id = sqlc.arg(user_id) AND provider = sqlc.arg(provider);

-- Saves a new connection.
-- name: InsertVoiceConnection :one
INSERT INTO voice_connections (id, user_id, provider, secret)
VALUES (sqlc.arg(id), sqlc.arg(user_id), sqlc.arg(provider), sqlc.arg(secret))
RETURNING id;

-- Replaces a connection's secret.
-- name: UpdateVoiceConnection :one
UPDATE voice_connections SET secret = sqlc.arg(secret), updated_at = now() WHERE id = sqlc.arg(id)
RETURNING id;

-- Disconnects the user's provider, with what every copy chose for it.
-- name: DeleteVoiceConnection :many
DELETE FROM voice_connections c WHERE c.user_id = sqlc.arg(user_id) AND c.provider = sqlc.arg(provider)
RETURNING c.id;

-- What one copy chose for each of the user's connections.
-- name: ListVoicePreferences :many
SELECT connection_id, voice_id, speech_model, is_default FROM voice_preferences
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid;

-- The connection one copy speaks with, and its choice there.
-- name: GetDefaultVoice :one
SELECT c.id, c.provider, c.secret, p.voice_id, p.speech_model FROM voice_preferences p
JOIN voice_connections c ON c.id = p.connection_id
WHERE p.user_id = sqlc.arg(user_id) AND p.space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND p.is_default;

-- What one copy chose for one connection.
-- name: GetVoicePreference :one
SELECT voice_id, speech_model, is_default FROM voice_preferences
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND connection_id = sqlc.arg(connection_id);

-- Stops one copy speaking with any connection but one.
-- name: ClearVoiceDefault :many
UPDATE voice_preferences p SET is_default = false, updated_at = now()
WHERE p.user_id = sqlc.arg(user_id) AND p.space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND p.is_default
  AND p.connection_id <> sqlc.arg(connection_id)
RETURNING p.connection_id;

-- Saves one copy's choice for a connection: the voice and the default when given, the speech model when `set_speech_model`; the rest
-- stays as saved.
-- name: SaveVoicePreference :one
INSERT INTO voice_preferences (user_id, space_id, connection_id, voice_id, speech_model, is_default)
VALUES (sqlc.arg(user_id), sqlc.narg(space_id)::uuid, sqlc.arg(connection_id), COALESCE(sqlc.narg(voice_id)::text, ''),
  sqlc.narg(speech_model)::text, COALESCE(sqlc.narg(is_default)::boolean, false))
ON CONFLICT (user_id, space_id, connection_id) DO UPDATE SET
  voice_id = COALESCE(sqlc.narg(voice_id)::text, voice_preferences.voice_id),
  speech_model = CASE WHEN sqlc.arg(set_speech_model)::boolean THEN sqlc.narg(speech_model)::text ELSE voice_preferences.speech_model END,
  is_default = COALESCE(sqlc.narg(is_default)::boolean, voice_preferences.is_default),
  updated_at = now()
RETURNING voice_id, speech_model, is_default;

-- Moves every other copy of the user's choice for a connection whose voice its new server or model lacks onto `voice_id`: the account's,
-- and each space's that has its own voice, but the copy that saved it.
-- name: MoveStaleVoices :many
UPDATE voice_preferences p SET voice_id = sqlc.arg(voice_id), updated_at = now()
WHERE p.user_id = sqlc.arg(user_id) AND p.connection_id = sqlc.arg(connection_id)
  AND p.space_id IS DISTINCT FROM sqlc.narg(space_id)::uuid
  AND NOT (p.voice_id = ANY (sqlc.arg(voice_ids)::text[]))
  AND (p.space_id IS NULL OR EXISTS (
    SELECT 1 FROM space_setting_overrides o WHERE o.space_id = p.space_id AND o.user_id = p.user_id AND o.setting = 'voice'
  ))
RETURNING p.connection_id;

-- A page of every voice connection's secret in identifier order, after `after` when given, for sealing them again.
-- name: ListSealedVoiceConnections :many
SELECT id, user_id, secret FROM voice_connections
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a connection's sealed secret with the same sealed again, unless it changed since it was read.
-- name: ResealVoiceConnection :one
UPDATE voice_connections SET secret = sqlc.arg(sealed)::bytea WHERE id = sqlc.arg(id)::uuid AND secret = sqlc.arg(previous)::bytea
RETURNING id;
