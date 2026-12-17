
-- name: GetVoiceUser :one
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- name: LockVoiceUser :one
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject) FOR UPDATE;

-- name: GetVoiceMember :one
SELECT user_id FROM space_members WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) FOR UPDATE;

-- name: GetVoiceOverride :one
SELECT EXISTS (
  SELECT 1 FROM space_setting_overrides WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND setting = 'voice'
) AS overridden;

-- name: InsertVoiceOverride :many
INSERT INTO space_setting_overrides (space_id, user_id, setting) VALUES (sqlc.arg(space_id), sqlc.arg(user_id), 'voice')
ON CONFLICT DO NOTHING
RETURNING space_id;

-- name: DeleteVoiceOverride :many
DELETE FROM space_setting_overrides o
WHERE o.space_id = sqlc.arg(space_id) AND o.user_id = sqlc.arg(user_id) AND o.setting = 'voice'
RETURNING o.space_id;

-- name: DeleteSpaceVoicePreferences :many
DELETE FROM voice_preferences p WHERE p.user_id = sqlc.arg(user_id) AND p.space_id = sqlc.arg(space_id)::uuid
RETURNING p.connection_id;

-- name: CopyAccountVoicePreferences :many
INSERT INTO voice_preferences (user_id, space_id, connection_id, voice_id, speech_model, is_default)
SELECT p.user_id, sqlc.arg(space_id)::uuid, p.connection_id, p.voice_id, p.speech_model, p.is_default FROM voice_preferences p
WHERE p.user_id = sqlc.arg(user_id) AND p.space_id IS NULL
RETURNING connection_id;

-- name: ListVoiceConnections :many
SELECT id, provider, secret FROM voice_connections WHERE user_id = sqlc.arg(user_id) ORDER BY created_at DESC, id DESC;

-- name: GetVoiceConnection :one
SELECT id, secret FROM voice_connections WHERE user_id = sqlc.arg(user_id) AND provider = sqlc.arg(provider);

-- name: InsertVoiceConnection :one
INSERT INTO voice_connections (id, user_id, provider, secret)
VALUES (sqlc.arg(id), sqlc.arg(user_id), sqlc.arg(provider), sqlc.arg(secret))
RETURNING id;

-- name: UpdateVoiceConnection :one
UPDATE voice_connections SET secret = sqlc.arg(secret), updated_at = now() WHERE id = sqlc.arg(id)
RETURNING id;

-- name: DeleteVoiceConnection :many
DELETE FROM voice_connections c WHERE c.user_id = sqlc.arg(user_id) AND c.provider = sqlc.arg(provider)
RETURNING c.id;

-- name: ListVoicePreferences :many
SELECT connection_id, voice_id, speech_model, is_default FROM voice_preferences
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid;

-- name: GetDefaultVoice :one
SELECT c.id, c.provider, c.secret, p.voice_id, p.speech_model FROM voice_preferences p
JOIN voice_connections c ON c.id = p.connection_id
WHERE p.user_id = sqlc.arg(user_id) AND p.space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND p.is_default;

-- name: GetVoicePreference :one
SELECT voice_id, speech_model, is_default FROM voice_preferences
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND connection_id = sqlc.arg(connection_id);

-- name: ClearVoiceDefault :many
UPDATE voice_preferences p SET is_default = false, updated_at = now()
WHERE p.user_id = sqlc.arg(user_id) AND p.space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND p.is_default
  AND p.connection_id <> sqlc.arg(connection_id)
RETURNING p.connection_id;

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

-- name: MoveStaleVoices :many
UPDATE voice_preferences p SET voice_id = sqlc.arg(voice_id), updated_at = now()
WHERE p.user_id = sqlc.arg(user_id) AND p.connection_id = sqlc.arg(connection_id)
  AND p.space_id IS DISTINCT FROM sqlc.narg(space_id)::uuid
  AND NOT (p.voice_id = ANY (sqlc.arg(voice_ids)::text[]))
  AND (p.space_id IS NULL OR EXISTS (
    SELECT 1 FROM space_setting_overrides o WHERE o.space_id = p.space_id AND o.user_id = p.user_id AND o.setting = 'voice'
  ))
RETURNING p.connection_id;

-- name: ListSealedVoiceConnections :many
SELECT id, user_id, secret FROM voice_connections
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: ResealVoiceConnection :one
UPDATE voice_connections SET secret = sqlc.arg(sealed)::bytea WHERE id = sqlc.arg(id)::uuid AND secret = sqlc.arg(previous)::bytea
RETURNING id;
