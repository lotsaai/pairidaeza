-- Account queries reach a person's own profile, preferences, trusted sites, API keys, MCP clients and export tokens through the
-- caller's (issuer, subject), except the export download, which reaches the user its one-time token names.

-- The caller's name, the one they chose over the identity provider's, and email.
-- name: GetProfile :one
SELECT COALESCE(display_name, name)::text AS name, email FROM users
WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- Sets the name the caller chose; no row comes back when the caller has no user row.
-- name: SetDisplayName :one
UPDATE users SET display_name = sqlc.arg(display_name), updated_at = now()
WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject)
RETURNING display_name::text AS name, email;

-- The caller's preferences, made with their defaults when the caller has none yet.
-- name: GetPreferences :one
INSERT INTO user_preferences (user_id)
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject)
ON CONFLICT (user_id) DO UPDATE SET user_id = EXCLUDED.user_id
RETURNING appearance, bot_avatar_set, sidebar_density, language, timezone, send_with_enter, composer_model_picker, stream_replies,
  show_tool_activity, load_web_images, notification_sounds, call_auto_language, labs;

-- Changes the preferences given, leaving the rest; the row exists once `GetPreferences` read it. `lab` turns one Labs feature on or
-- off as `lab_enabled` says, keeping the others and the order the app lists them in.
-- name: UpdatePreferences :one
UPDATE user_preferences p SET
  appearance = COALESCE(sqlc.narg(appearance)::text, p.appearance),
  bot_avatar_set = COALESCE(sqlc.narg(bot_avatar_set)::text, p.bot_avatar_set),
  sidebar_density = COALESCE(sqlc.narg(sidebar_density)::text, p.sidebar_density),
  language = COALESCE(sqlc.narg(language)::text, p.language),
  timezone = COALESCE(sqlc.narg(timezone)::text, p.timezone),
  send_with_enter = COALESCE(sqlc.narg(send_with_enter)::boolean, p.send_with_enter),
  composer_model_picker = COALESCE(sqlc.narg(composer_model_picker)::boolean, p.composer_model_picker),
  stream_replies = COALESCE(sqlc.narg(stream_replies)::boolean, p.stream_replies),
  show_tool_activity = COALESCE(sqlc.narg(show_tool_activity)::boolean, p.show_tool_activity),
  load_web_images = COALESCE(sqlc.narg(load_web_images)::boolean, p.load_web_images),
  notification_sounds = COALESCE(sqlc.narg(notification_sounds)::boolean, p.notification_sounds),
  call_auto_language = COALESCE(sqlc.narg(call_auto_language)::boolean, p.call_auto_language),
  labs = CASE WHEN sqlc.narg(lab)::text IS NULL THEN p.labs ELSE ARRAY(
    SELECT l.feature FROM unnest(ARRAY['mail', 'calendar', 'board', 'collections', 'brief_updates']) WITH ORDINALITY AS l(feature, n)
    WHERE CASE WHEN l.feature = sqlc.narg(lab)::text THEN sqlc.narg(lab_enabled)::boolean ELSE l.feature = ANY(p.labs) END
    ORDER BY l.n) END
FROM users u
WHERE p.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
RETURNING p.appearance, p.bot_avatar_set, p.sidebar_density, p.language, p.timezone, p.send_with_enter, p.composer_model_picker,
  p.stream_replies, p.show_tool_activity, p.load_web_images, p.notification_sounds, p.call_auto_language, p.labs;

-- The caller's trusted sites, in the order they were trusted.
-- name: ListTrustedSites :many
SELECT t.site FROM trusted_link_sites t
JOIN users u ON u.id = t.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY t.created_at, t.site;

-- Trusts a site for the caller; trusting it again changes nothing.
-- name: InsertTrustedSite :many
INSERT INTO trusted_link_sites (user_id, site)
SELECT id, sqlc.arg(site) FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject)
ON CONFLICT (user_id, site) DO NOTHING
RETURNING site;

-- Stops trusting a site, when the caller trusts it.
-- name: DeleteTrustedSite :many
DELETE FROM trusted_link_sites t
USING users u
WHERE t.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND t.site = sqlc.arg(site)
RETURNING t.site;

-- The caller's API keys, oldest first, without their hashes.
-- name: ListApiKeys :many
SELECT k.id, k.name, k.start, k.last_used_at, k.created_at FROM api_keys k
JOIN users u ON u.id = k.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY k.created_at, k.id;

-- Stores a new key of the caller's by its hash; no row comes back when the caller has no user row.
-- name: InsertApiKey :one
INSERT INTO api_keys (id, user_id, name, start, key_hash)
SELECT sqlc.arg(id), u.id, sqlc.arg(name), sqlc.arg(start), sqlc.arg(key_hash)::bytea FROM users u
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
RETURNING created_at;

-- Revokes one of the caller's keys.
-- name: DeleteApiKey :many
DELETE FROM api_keys k
USING users u
WHERE k.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND k.id = sqlc.arg(id)
RETURNING k.id;

-- The MCP clients that act for the caller, oldest first.
-- name: ListMcpClients :many
SELECT c.id, c.label FROM mcp_clients c
JOIN users u ON u.id = c.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY c.created_at, c.id;

-- Disconnects one of the caller's MCP clients.
-- name: DeleteMcpClient :many
DELETE FROM mcp_clients c
USING users u
WHERE c.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND c.id = sqlc.arg(id)
RETURNING c.id;

-- Stores the hash of a one-time export token for the caller, after forgetting every token that expired.
-- name: InsertExportToken :one
WITH expired AS (DELETE FROM account_export_tokens WHERE expires_at <= now())
INSERT INTO account_export_tokens (token_hash, user_id, expires_at)
SELECT sqlc.arg(token_hash)::bytea, u.id, sqlc.arg(expires_at)::timestamptz FROM users u
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
RETURNING user_id;

-- Uses a one-time export token: answers the user it names, unless it expired or was used.
-- name: TakeExportToken :one
DELETE FROM account_export_tokens
WHERE token_hash = sqlc.arg(token_hash)::bytea AND expires_at > now()
RETURNING user_id;

-- Locks the caller's user row for a pairing, so pairings that race cannot each see the device limit as still open. Answers the
-- user's id.
-- name: LockDeviceOwner :one
SELECT u.id FROM users u
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
FOR UPDATE;

-- Pairs a device to the user while they have fewer than `device_limit` devices of its kind (phones, or computers); no row comes back
-- at the limit.
-- name: InsertUserDevice :one
INSERT INTO user_devices (id, user_id, name, platform, token_hash)
SELECT sqlc.arg(id)::uuid, sqlc.arg(user_id)::uuid, sqlc.arg(name)::text, sqlc.arg(platform)::text, sqlc.arg(token_hash)::bytea
WHERE (
  SELECT count(*) FROM user_devices d
  WHERE d.user_id = sqlc.arg(user_id)::uuid AND (d.platform = 'android') = (sqlc.arg(platform)::text = 'android')
) < sqlc.arg(device_limit)::bigint
RETURNING id;

-- The caller's paired devices, oldest first, without their token hashes.
-- name: ListUserDevices :many
SELECT d.id, d.name, d.platform FROM user_devices d
JOIN users u ON u.id = d.user_id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject)
ORDER BY d.created_at, d.id;

-- Removes one of the caller's devices: its token stops working.
-- name: DeleteUserDevice :many
DELETE FROM user_devices d
USING users u
WHERE d.user_id = u.id AND u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND d.id = sqlc.arg(id)
RETURNING d.id;
