
-- name: GetVaultUser :one
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- name: GetVaultMember :one
SELECT u.id FROM users u
JOIN space_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id);

-- name: LockVaultUser :one
SELECT id FROM users WHERE id = sqlc.arg(user_id) FOR UPDATE;

-- name: GetVaultOverride :one
SELECT EXISTS (
  SELECT 1 FROM space_setting_overrides
  WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND setting = 'vault'
) AS overridden;

-- name: InsertVaultOverride :many
INSERT INTO space_setting_overrides (space_id, user_id, setting) VALUES (sqlc.arg(space_id), sqlc.arg(user_id), 'vault')
ON CONFLICT DO NOTHING
RETURNING space_id;

-- name: DeleteVaultOverride :many
DELETE FROM space_setting_overrides o
WHERE o.space_id = sqlc.arg(space_id) AND o.user_id = sqlc.arg(user_id) AND o.setting = 'vault'
RETURNING o.space_id;

-- name: DeleteSpaceVaultItems :many
DELETE FROM vault_items v WHERE v.space_id = sqlc.arg(space_id)::uuid AND v.user_id = sqlc.arg(user_id)
RETURNING v.id;

-- name: ListVaultItems :many
SELECT id, name, origin, auth, title, note, policy, all_bots, also_on, value, created_at, updated_at FROM vault_items
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid
ORDER BY name;

-- name: GetVaultItem :one
SELECT id, name, origin, auth, title, note, policy, all_bots, also_on, value, created_at, updated_at FROM vault_items
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND name = sqlc.arg(name);

-- name: ListVaultItemBots :many
SELECT item_id, bot_id FROM vault_item_bots WHERE item_id = ANY(sqlc.arg(item_ids)::uuid[]) ORDER BY item_id, bot_id;

-- name: ListVaultNames :many
SELECT name, auth FROM vault_items
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid;

-- name: InsertVaultItem :one
INSERT INTO vault_items (id, user_id, space_id, name, origin, auth, title, note, policy, all_bots, also_on, value)
VALUES (sqlc.arg(id), sqlc.arg(user_id), sqlc.narg(space_id)::uuid, sqlc.arg(name), sqlc.arg(origin), sqlc.arg(auth), sqlc.arg(title),
  sqlc.arg(note), sqlc.arg(policy), sqlc.arg(all_bots), sqlc.arg(also_on)::text[], sqlc.arg(value))
RETURNING id;

-- name: UpdateVaultItem :one
UPDATE vault_items SET
  origin = sqlc.arg(origin),
  value = sqlc.arg(value),
  title = sqlc.arg(title),
  note = sqlc.arg(note),
  policy = sqlc.arg(policy),
  all_bots = sqlc.arg(all_bots),
  also_on = sqlc.arg(also_on)::text[],
  updated_at = now()
WHERE id = sqlc.arg(id)
RETURNING id;

-- name: DeleteVaultItemBots :many
DELETE FROM vault_item_bots b WHERE b.item_id = sqlc.arg(item_id) RETURNING b.bot_id;

-- name: InsertVaultItemBots :many
INSERT INTO vault_item_bots (item_id, bot_id) SELECT sqlc.arg(item_id), unnest(sqlc.arg(bot_ids)::uuid[])
RETURNING bot_id;

-- name: DeleteVaultItem :many
DELETE FROM vault_items v
WHERE v.user_id = sqlc.arg(user_id) AND v.space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND v.name = sqlc.arg(name)
RETURNING v.id;

-- name: ListChoosableVaultBots :many
SELECT b.id FROM bots b
JOIN space_members m ON m.space_id = b.space_id AND m.user_id = sqlc.arg(user_id)
WHERE b.id = ANY(sqlc.arg(bot_ids)::uuid[])
  AND (CASE
    WHEN sqlc.narg(space_id)::uuid IS NOT NULL THEN b.space_id = sqlc.narg(space_id)::uuid
    ELSE NOT EXISTS (
      SELECT 1 FROM space_setting_overrides o WHERE o.space_id = b.space_id AND o.user_id = sqlc.arg(user_id) AND o.setting = 'vault'
    )
  END);

-- name: ListSealedVaultItems :many
SELECT id, user_id, space_id, value FROM vault_items
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- name: ResealVaultItem :one
UPDATE vault_items SET value = sqlc.arg(sealed)::bytea WHERE id = sqlc.arg(id)::uuid AND value = sqlc.arg(previous)::bytea
RETURNING id;
