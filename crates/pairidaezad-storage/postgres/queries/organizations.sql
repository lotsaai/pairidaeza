-- An organization's members, invitations, allowed domains, activity log and shared logins. Every query names the organization; the
-- engine checks the caller's membership first with `GetOrganizationMember`.

-- Locks an organization's row for a change to its members, invitations or allowed domains, so each check holds until it commits;
-- answers its allowed domains.
-- name: LockOrganization :one
SELECT allowed_domains FROM organizations WHERE id = sqlc.arg(id) FOR UPDATE;

-- The domains an organization limits new members to.
-- name: GetAllowedDomains :one
SELECT allowed_domains FROM organizations WHERE id = sqlc.arg(id);

-- name: SetAllowedDomains :one
UPDATE organizations SET allowed_domains = sqlc.arg(allowed_domains)::text[], updated_at = now()
WHERE id = sqlc.arg(id) RETURNING id;

-- Everyone in an organization but guests, owner first, then admins, then members, each in the order they joined.
-- name: ListOrganizationMembers :many
SELECT u.id, COALESCE(u.display_name, u.name)::text AS name, u.email, u.picture, m.role
FROM organization_members m JOIN users u ON u.id = m.user_id
WHERE m.organization_id = sqlc.arg(organization_id) AND m.role <> 'guest'
ORDER BY CASE m.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END, m.joined_at, u.id;

-- A member of an organization, but a guest, whose address is `email` in any letter case.
-- name: GetMemberByEmail :one
SELECT m.user_id FROM organization_members m JOIN users u ON u.id = m.user_id
WHERE m.organization_id = sqlc.arg(organization_id) AND m.role <> 'guest' AND lower(u.email) = lower(sqlc.arg(email));

-- An organization's invitations that have not expired, oldest first, with their sealed tokens.
-- name: ListOrganizationInvitations :many
SELECT id, email, token, expires_at FROM organization_invitations
WHERE organization_id = sqlc.arg(organization_id) AND expires_at > now()
ORDER BY created_at, id;

-- How many invitations of an organization have not expired, the one to `email` aside.
-- name: CountOtherInvitations :one
SELECT count(*)::bigint AS open FROM organization_invitations
WHERE organization_id = sqlc.arg(organization_id) AND expires_at > now() AND email <> sqlc.arg(email);

-- Invites `email`, replacing any earlier invitation to it: the earlier link stops working.
-- name: UpsertOrganizationInvitation :one
INSERT INTO organization_invitations (id, organization_id, email, inviter_id, token_hash, token, expires_at)
VALUES (sqlc.arg(id), sqlc.arg(organization_id), sqlc.arg(email), sqlc.arg(inviter_id), sqlc.arg(token_hash)::bytea,
  sqlc.arg(token)::bytea, sqlc.arg(expires_at)::timestamptz)
ON CONFLICT (organization_id, email) DO UPDATE SET id = EXCLUDED.id, inviter_id = EXCLUDED.inviter_id, token_hash = EXCLUDED.token_hash,
  token = EXCLUDED.token, expires_at = EXCLUDED.expires_at, created_at = now()
RETURNING id;

-- Cancels one of an organization's invitations that has not expired.
-- name: DeleteOrganizationInvitation :many
DELETE FROM organization_invitations
WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id) AND expires_at > now()
RETURNING id;

-- Cancels the invitations someone sent, once they can no longer invite, and those sent to their address.
-- name: DeleteInvitationsOfMember :many
DELETE FROM organization_invitations i
USING users u
WHERE i.organization_id = sqlc.arg(organization_id) AND u.id = sqlc.arg(user_id)
  AND (i.inviter_id = u.id OR (sqlc.arg(to_them)::boolean AND lower(i.email) = lower(u.email)))
RETURNING i.id;

-- The invitation a link's token finds while it has not expired, with its organization, who sent it, and the caller's address.
-- name: GetInvitationByToken :one
SELECT i.id, i.organization_id, i.email, o.name AS organization_name, o.allowed_domains,
  COALESCE(s.display_name, s.name)::text AS inviter_name, c.id AS caller_id, c.email AS caller_email
FROM organization_invitations i
JOIN organizations o ON o.id = i.organization_id
JOIN users s ON s.id = i.inviter_id
JOIN users c ON c.issuer = sqlc.arg(issuer) AND c.subject = sqlc.arg(subject)
WHERE i.token_hash = sqlc.arg(token_hash)::bytea AND i.expires_at > now();

-- Uses an invitation: no row comes back when another acceptance or a cancellation took it first.
-- name: ClaimInvitation :one
DELETE FROM organization_invitations WHERE id = sqlc.arg(id) AND expires_at > now() RETURNING id;

-- Makes the user a member; a guest becomes one and keeps their spaces. No row comes back for someone who already is a member.
-- name: JoinOrganization :one
INSERT INTO organization_members (organization_id, user_id, role) VALUES (sqlc.arg(organization_id), sqlc.arg(user_id), 'member')
ON CONFLICT (organization_id, user_id) DO UPDATE SET role = EXCLUDED.role WHERE organization_members.role = 'guest'
RETURNING user_id;

-- Makes an admin a member or a member an admin; the owner's role never changes.
-- name: SetOrganizationMemberRole :one
UPDATE organization_members SET role = sqlc.arg(role)
WHERE organization_id = sqlc.arg(organization_id) AND user_id = sqlc.arg(user_id) AND role IN ('admin', 'member')
RETURNING user_id;

-- Gives the spaces someone owns in an organization to another member, who owns them from now on.
-- name: TransferOwnedSpaces :many
INSERT INTO space_members (space_id, organization_id, user_id, role)
SELECT m.space_id, m.organization_id, sqlc.arg(to_user_id)::uuid, 'owner' FROM space_members m
WHERE m.organization_id = sqlc.arg(organization_id) AND m.user_id = sqlc.arg(from_user_id) AND m.role = 'owner'
ON CONFLICT (space_id, user_id) DO UPDATE SET role = 'owner'
RETURNING space_id;

-- Removes someone but the owner from an organization, with their space memberships.
-- name: DeleteOrganizationMember :one
DELETE FROM organization_members
WHERE organization_id = sqlc.arg(organization_id) AND user_id = sqlc.arg(user_id) AND role <> 'owner'
RETURNING user_id;

-- Records what someone did to an organization.
-- name: InsertAuditEvent :one
INSERT INTO audit_events (id, organization_id, actor_id, action, target_type, target_id, target_label, metadata)
VALUES (sqlc.arg(id), sqlc.arg(organization_id), sqlc.narg(actor_id), sqlc.arg(action), sqlc.narg(target_type), sqlc.narg(target_id),
  sqlc.narg(target_label), sqlc.arg(metadata))
RETURNING id;

-- One page of an organization's activity log, newest first: every event, or only those `actor_id` did, before `before` when given.
-- name: ListAuditEvents :many
SELECT e.id, e.actor_id, COALESCE(u.display_name, u.name, '')::text AS actor_label, e.action, e.target_type, e.target_id, e.target_label,
  e.metadata, e.created_at
FROM audit_events e LEFT JOIN users u ON u.id = e.actor_id
WHERE e.organization_id = sqlc.arg(organization_id)
  AND (sqlc.narg(actor_id)::uuid IS NULL OR e.actor_id = sqlc.narg(actor_id)::uuid)
  AND (sqlc.narg(before)::uuid IS NULL OR e.id < sqlc.narg(before)::uuid)
ORDER BY e.id DESC
LIMIT sqlc.arg(page_size)::bigint;

-- Stores the hash of a one-time activity log download token, after forgetting every token that expired.
-- name: InsertAuditExportToken :one
WITH expired AS (DELETE FROM audit_export_tokens WHERE expires_at <= now())
INSERT INTO audit_export_tokens (token_hash, user_id, organization_id, expires_at)
VALUES (sqlc.arg(token_hash)::bytea, sqlc.arg(user_id), sqlc.arg(organization_id), sqlc.arg(expires_at)::timestamptz)
RETURNING user_id;

-- Uses a download token while the person it was made for still belongs to its organization, but as a guest: answers them, their role
-- and the organization.
-- name: TakeAuditExportToken :one
WITH taken AS (
  DELETE FROM audit_export_tokens WHERE token_hash = sqlc.arg(token_hash)::bytea AND expires_at > now()
  RETURNING user_id, organization_id
)
SELECT t.user_id, t.organization_id, m.role FROM taken t
JOIN organization_members m ON m.organization_id = t.organization_id AND m.user_id = t.user_id AND m.role <> 'guest';

-- An organization's shared logins by name, with whether a session is saved and the bots allowed to use each.
-- name: ListOrganizationLogins :many
SELECT l.id, l.name, l.origin, (l.session IS NOT NULL)::boolean AS has_session,
  ARRAY(SELECT g.bot_id FROM organization_login_grants g WHERE g.login_id = l.id ORDER BY g.bot_id)::uuid[] AS bot_ids
FROM organization_logins l
WHERE l.organization_id = sqlc.arg(organization_id)
ORDER BY l.name, l.id;

-- The bots of every space of an organization, by name.
-- name: ListOrganizationBots :many
SELECT b.id, COALESCE(b.definition->>'name', '')::text AS name FROM bots b
WHERE b.organization_id = sqlc.arg(organization_id)
ORDER BY 2, b.id;

-- name: InsertOrganizationLogin :one
INSERT INTO organization_logins (id, organization_id, name, origin)
VALUES (sqlc.arg(id), sqlc.arg(organization_id), sqlc.arg(name), sqlc.arg(origin))
RETURNING id;

-- Locks one of an organization's shared logins while its bots change.
-- name: LockOrganizationLogin :one
SELECT id FROM organization_logins WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id) FOR UPDATE;

-- name: DeleteOrganizationLoginGrants :many
DELETE FROM organization_login_grants WHERE login_id = sqlc.arg(login_id) RETURNING bot_id;

-- Allows the bots given that belong to the organization to use a shared login; answers those allowed.
-- name: InsertOrganizationLoginGrants :many
INSERT INTO organization_login_grants (login_id, bot_id)
SELECT sqlc.arg(login_id)::uuid, b.id FROM bots b
WHERE b.organization_id = sqlc.arg(organization_id) AND b.id = ANY(sqlc.arg(bot_ids)::uuid[])
RETURNING bot_id;

-- Forgets a shared login's saved session.
-- name: RevokeOrganizationLoginSession :one
UPDATE organization_logins SET session = NULL
WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id)
RETURNING id;

-- name: DeleteOrganizationLogin :one
DELETE FROM organization_logins WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id) RETURNING name;
