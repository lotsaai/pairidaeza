-- One space's members, invite links, policy and bots export. The engine resolves the caller with `GetSpaceCaller` first.

-- The caller's user id, role in the space and in its organization, and the space's organization and name; held until the transaction
-- ends so membership changes to the space take turns.
-- name: GetSpaceCaller :one
SELECT u.id AS user_id, m.role, o.role AS organization_role, s.organization_id, s.name AS space_name, s.is_default
FROM users u
JOIN space_members m ON m.user_id = u.id
JOIN spaces s ON s.id = m.space_id
JOIN organization_members o ON o.organization_id = s.organization_id AND o.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND s.id = sqlc.arg(space_id)
FOR UPDATE OF m;

-- Everyone in a space, the owner first, then in the order they joined, with whether each is a guest of its organization.
-- name: ListSpaceMemberViews :many
SELECT u.id, COALESCE(u.display_name, u.name)::text AS name, u.email, u.picture, m.role, (o.role = 'guest')::boolean AS guest
FROM space_members m
JOIN users u ON u.id = m.user_id
JOIN organization_members o ON o.organization_id = m.organization_id AND o.user_id = m.user_id
WHERE m.space_id = sqlc.arg(space_id)
ORDER BY (m.role = 'owner') DESC, m.joined_at, u.id;

-- Full members of the space's organization who are not in the space, in the order they joined it.
-- name: ListAddableMembers :many
SELECT u.id, COALESCE(u.display_name, u.name)::text AS name, u.email, u.picture
FROM organization_members o JOIN users u ON u.id = o.user_id
WHERE o.organization_id = sqlc.arg(organization_id) AND o.role <> 'guest'
  AND NOT EXISTS (SELECT 1 FROM space_members m WHERE m.space_id = sqlc.arg(space_id) AND m.user_id = o.user_id)
ORDER BY o.joined_at, u.id;

-- name: GetOrganizationName :one
SELECT name FROM organizations WHERE id = sqlc.arg(id);

-- Adds a full member of the space's organization to it; no row for someone who is not one or already belongs.
-- name: AddSpaceMember :one
INSERT INTO space_members (space_id, organization_id, user_id, role)
SELECT sqlc.arg(space_id), o.organization_id, o.user_id, 'member' FROM organization_members o
WHERE o.organization_id = sqlc.arg(organization_id) AND o.user_id = sqlc.arg(user_id) AND o.role <> 'guest'
ON CONFLICT (space_id, user_id) DO NOTHING
RETURNING user_id;

-- Removes someone but the owner from a space.
-- name: RemoveSpaceMember :one
DELETE FROM space_members WHERE space_id = sqlc.arg(space_id) AND user_id = sqlc.arg(user_id) AND role <> 'owner'
RETURNING user_id;

-- A guest of an organization who belongs to none of its spaces any more stops being a guest of it.
-- name: DeleteIdleGuest :many
DELETE FROM organization_members o
WHERE o.organization_id = sqlc.arg(organization_id) AND o.user_id = sqlc.arg(user_id) AND o.role = 'guest'
  AND NOT EXISTS (SELECT 1 FROM space_members m WHERE m.organization_id = o.organization_id AND m.user_id = o.user_id)
RETURNING o.user_id;

-- The user's oldest space: their personal organization's default one first.
-- name: GetLandingSpace :one
SELECT s.id FROM space_members m JOIN spaces s ON s.id = m.space_id JOIN organizations g ON g.id = s.organization_id
WHERE m.user_id = sqlc.arg(user_id)
ORDER BY (g.personal_user_id = m.user_id) DESC NULLS LAST, s.is_default DESC, s.created_at, s.id
LIMIT 1;

-- How many links into a space are unused and unexpired.
-- name: CountOpenSpaceInvitations :one
SELECT count(*)::bigint AS open FROM space_invitations
WHERE space_id = sqlc.arg(space_id) AND accepted_at IS NULL AND expires_at > now();

-- name: InsertSpaceInvitation :one
INSERT INTO space_invitations (id, space_id, inviter_id, token_hash, expires_at)
VALUES (sqlc.arg(id), sqlc.arg(space_id), sqlc.arg(inviter_id), sqlc.arg(token_hash)::bytea, sqlc.arg(expires_at)::timestamptz)
RETURNING id;

-- Every unused link into a space stops working.
-- name: DeleteOpenSpaceInvitations :many
DELETE FROM space_invitations WHERE space_id = sqlc.arg(space_id) AND accepted_at IS NULL RETURNING id;

-- The link a token finds, with its space and who made it, and whether the caller already belongs. A used or expired link is found only
-- by whoever used it, while they still belong.
-- name: GetSpaceInvitation :one
SELECT i.id, i.space_id, s.organization_id, s.name AS space_name, COALESCE(w.display_name, w.name)::text AS inviter_name,
  c.id AS caller_id,
  EXISTS (SELECT 1 FROM space_members m WHERE m.space_id = i.space_id AND m.user_id = c.id) AS already_member,
  (i.accepted_at IS NULL AND i.expires_at > now()) AS open, i.accepted_by
FROM space_invitations i
JOIN spaces s ON s.id = i.space_id
JOIN users w ON w.id = i.inviter_id
JOIN users c ON c.issuer = sqlc.arg(issuer) AND c.subject = sqlc.arg(subject)
WHERE i.token_hash = sqlc.arg(token_hash)::bytea;

-- Uses a link: no row when another acceptance or a cancellation took it first.
-- name: ClaimSpaceInvitation :one
UPDATE space_invitations SET accepted_at = now(), accepted_by = sqlc.arg(user_id)
WHERE id = sqlc.arg(id) AND accepted_at IS NULL AND expires_at > now()
RETURNING id;

-- Makes someone outside the organization its guest; someone already in it keeps their role.
-- name: JoinOrganizationAsGuest :many
INSERT INTO organization_members (organization_id, user_id, role) VALUES (sqlc.arg(organization_id), sqlc.arg(user_id), 'guest')
ON CONFLICT (organization_id, user_id) DO NOTHING
RETURNING user_id;

-- name: JoinSpace :one
INSERT INTO space_members (space_id, organization_id, user_id, role)
VALUES (sqlc.arg(space_id), sqlc.arg(organization_id), sqlc.arg(user_id), 'member')
RETURNING user_id;

-- A space's policy; no row means none of its limits.
-- name: GetSpacePolicy :one
SELECT model_provider, model_id, members_create_bots, restrict_tools, allowed_tools FROM space_policies WHERE space_id = sqlc.arg(space_id);

-- name: UpsertSpacePolicy :one
INSERT INTO space_policies (space_id, model_provider, model_id, members_create_bots, restrict_tools, allowed_tools)
VALUES (sqlc.arg(space_id), sqlc.narg(model_provider), sqlc.narg(model_id), sqlc.arg(members_create_bots), sqlc.arg(restrict_tools),
  sqlc.arg(allowed_tools)::text[])
ON CONFLICT (space_id) DO UPDATE SET model_provider = EXCLUDED.model_provider, model_id = EXCLUDED.model_id,
  members_create_bots = EXCLUDED.members_create_bots, restrict_tools = EXCLUDED.restrict_tools, allowed_tools = EXCLUDED.allowed_tools,
  updated_at = now()
RETURNING space_id;

-- name: DeleteSpacePolicy :many
DELETE FROM space_policies WHERE space_id = sqlc.arg(space_id) RETURNING space_id;

-- Stores the hash of a one-time bots export token, after forgetting every token that expired.
-- name: InsertBotExportToken :one
WITH expired AS (DELETE FROM bot_export_tokens WHERE expires_at <= now())
INSERT INTO bot_export_tokens (token_hash, user_id, space_id, bot_ids, expires_at)
VALUES (sqlc.arg(token_hash)::bytea, sqlc.arg(user_id), sqlc.arg(space_id), sqlc.arg(bot_ids)::uuid[], sqlc.arg(expires_at)::timestamptz)
RETURNING user_id;

-- Uses a bots export token while the person it was made for still belongs to its space.
-- name: TakeBotExportToken :one
WITH taken AS (
  DELETE FROM bot_export_tokens WHERE token_hash = sqlc.arg(token_hash)::bytea AND expires_at > now()
  RETURNING user_id, space_id, bot_ids
)
SELECT t.user_id, t.space_id, t.bot_ids, u.issuer, u.subject FROM taken t
JOIN space_members m ON m.space_id = t.space_id AND m.user_id = t.user_id
JOIN users u ON u.id = t.user_id;

-- The bots of a space among `ids`.
-- name: ListSpaceBotsByIds :many
SELECT id, definition FROM bots WHERE space_id = sqlc.arg(space_id) AND id = ANY(sqlc.arg(ids)::uuid[]);
