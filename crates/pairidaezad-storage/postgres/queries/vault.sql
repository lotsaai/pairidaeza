-- Vault queries reach one person's vault items, in their account's vault (no space) or a space's own vault for them. The caller is
-- resolved to their user id first; every later query is keyed by it.

-- The caller's user id.
-- name: GetVaultUser :one
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- The caller's user id, when they belong to the space.
-- name: GetVaultMember :one
SELECT u.id FROM users u
JOIN space_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id);

-- Holds the caller's vaults until the transaction ends, so two saves never take one name or the last place in a full vault.
-- name: LockVaultUser :one
SELECT id FROM users WHERE id = sqlc.arg(user_id) FOR UPDATE;

-- Whether the space replaces the member's vault with its own.
-- name: GetVaultOverride :one
SELECT EXISTS (
  SELECT 1 FROM space_setting_overrides
  WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND setting = 'vault'
) AS overridden;

-- Makes the space replace the member's vault with its own.
-- name: InsertVaultOverride :many
INSERT INTO space_setting_overrides (space_id, user_id, setting) VALUES (sqlc.arg(space_id), sqlc.arg(user_id), 'vault')
ON CONFLICT DO NOTHING
RETURNING space_id;

-- Makes the space use the member's account vault again.
-- name: DeleteVaultOverride :many
DELETE FROM space_setting_overrides o
WHERE o.space_id = sqlc.arg(space_id) AND o.user_id = sqlc.arg(user_id) AND o.setting = 'vault'
RETURNING o.space_id;

-- Forgets the space's own vault items for the member.
-- name: DeleteSpaceVaultItems :many
DELETE FROM vault_items v WHERE v.space_id = sqlc.arg(space_id)::uuid AND v.user_id = sqlc.arg(user_id)
RETURNING v.id;

-- The items of one vault, by name.
-- name: ListVaultItems :many
SELECT id, name, origin, auth, title, note, policy, all_bots, also_on, value, created_at, updated_at FROM vault_items
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid
ORDER BY name;

-- One item of a vault.
-- name: GetVaultItem :one
SELECT id, name, origin, auth, title, note, policy, all_bots, also_on, value, created_at, updated_at FROM vault_items
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND name = sqlc.arg(name);

-- The bots each of the items is chosen for.
-- name: ListVaultItemBots :many
SELECT item_id, bot_id FROM vault_item_bots WHERE item_id = ANY(sqlc.arg(item_ids)::uuid[]) ORDER BY item_id, bot_id;

-- The names and kinds of a vault's items, for a new item's free name and a command variable's.
-- name: ListVaultNames :many
SELECT name, auth FROM vault_items
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid;

-- Saves a new item.
-- name: InsertVaultItem :one
INSERT INTO vault_items (id, user_id, space_id, name, origin, auth, title, note, policy, all_bots, also_on, value)
VALUES (sqlc.arg(id), sqlc.arg(user_id), sqlc.narg(space_id)::uuid, sqlc.arg(name), sqlc.arg(origin), sqlc.arg(auth), sqlc.arg(title),
  sqlc.arg(note), sqlc.arg(policy), sqlc.arg(all_bots), sqlc.arg(also_on)::text[], sqlc.arg(value))
RETURNING id;

-- Changes a saved item.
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

-- Forgets the bots an item was chosen for.
-- name: DeleteVaultItemBots :many
DELETE FROM vault_item_bots b WHERE b.item_id = sqlc.arg(item_id) RETURNING b.bot_id;

-- Chooses bots for an item.
-- name: InsertVaultItemBots :many
INSERT INTO vault_item_bots (item_id, bot_id) SELECT sqlc.arg(item_id), unnest(sqlc.arg(bot_ids)::uuid[])
RETURNING bot_id;

-- Removes one item of a vault.
-- name: DeleteVaultItem :many
DELETE FROM vault_items v
WHERE v.user_id = sqlc.arg(user_id) AND v.space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid AND v.name = sqlc.arg(name)
RETURNING v.id;

-- Of the bots given, those a vault's items can be chosen for: in a space's vault, the space's bots; in the account's vault, the bots of
-- every space the person belongs to that uses it.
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

-- A page of every vault value in identifier order, after `after` when given, with what each is sealed to, for sealing them again.
-- name: ListSealedVaultItems :many
SELECT id, user_id, space_id, value FROM vault_items
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces an item's sealed value with the same value sealed again, unless it changed since it was read.
-- name: ResealVaultItem :one
UPDATE vault_items SET value = sqlc.arg(sealed)::bytea WHERE id = sqlc.arg(id)::uuid AND value = sqlc.arg(previous)::bytea
RETURNING id;
