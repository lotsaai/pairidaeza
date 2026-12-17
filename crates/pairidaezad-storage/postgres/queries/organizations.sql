
-- name: LockOrganization :one
SELECT allowed_domains FROM organizations WHERE id = sqlc.arg(id) FOR UPDATE;

-- name: GetAllowedDomains :one
SELECT allowed_domains FROM organizations WHERE id = sqlc.arg(id);

-- name: SetAllowedDomains :one
UPDATE organizations SET allowed_domains = sqlc.arg(allowed_domains)::text[], updated_at = now()
WHERE id = sqlc.arg(id) RETURNING id;

-- name: ListOrganizationMembers :many
SELECT u.id, COALESCE(u.display_name, u.name)::text AS name, u.email, u.picture, m.role
FROM organization_members m JOIN users u ON u.id = m.user_id
WHERE m.organization_id = sqlc.arg(organization_id) AND m.role <> 'guest'
ORDER BY CASE m.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END, m.joined_at, u.id;

-- name: GetMemberByEmail :one
SELECT m.user_id FROM organization_members m JOIN users u ON u.id = m.user_id
WHERE m.organization_id = sqlc.arg(organization_id) AND m.role <> 'guest' AND lower(u.email) = lower(sqlc.arg(email));

-- name: ListOrganizationInvitations :many
SELECT id, email, token, expires_at FROM organization_invitations
WHERE organization_id = sqlc.arg(organization_id) AND expires_at > now()
ORDER BY created_at, id;

-- name: CountOtherInvitations :one
SELECT count(*)::bigint AS open FROM organization_invitations
WHERE organization_id = sqlc.arg(organization_id) AND expires_at > now() AND email <> sqlc.arg(email);

-- name: UpsertOrganizationInvitation :one
WITH saved AS (
  INSERT INTO organization_invitations (id, organization_id, email, inviter_id, token_hash, token, expires_at)
  VALUES (sqlc.arg(id), sqlc.arg(organization_id), sqlc.arg(email), sqlc.arg(inviter_id), sqlc.arg(token_hash)::bytea,
    sqlc.arg(token)::bytea, sqlc.arg(expires_at)::timestamptz)
  ON CONFLICT (organization_id, email) DO UPDATE SET id = EXCLUDED.id, inviter_id = EXCLUDED.inviter_id, token_hash = EXCLUDED.token_hash,
    token = EXCLUDED.token, expires_at = EXCLUDED.expires_at, created_at = now()
  RETURNING id, organization_id, inviter_id
)
SELECT saved.id, o.name AS organization_name, COALESCE(s.display_name, s.name)::text AS inviter_name
FROM saved JOIN organizations o ON o.id = saved.organization_id JOIN users s ON s.id = saved.inviter_id;

-- name: DeleteOrganizationInvitation :many
DELETE FROM organization_invitations
WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id) AND expires_at > now()
RETURNING id;

-- name: DeleteInvitationsOfMember :many
DELETE FROM organization_invitations i
USING users u
WHERE i.organization_id = sqlc.arg(organization_id) AND u.id = sqlc.arg(user_id)
  AND (i.inviter_id = u.id OR (sqlc.arg(to_them)::boolean AND lower(i.email) = lower(u.email)))
RETURNING i.id;

-- name: GetInvitationByToken :one
SELECT i.id, i.organization_id, i.email, o.name AS organization_name, o.allowed_domains,
  COALESCE(s.display_name, s.name)::text AS inviter_name, c.id AS caller_id, c.email AS caller_email
FROM organization_invitations i
JOIN organizations o ON o.id = i.organization_id
JOIN users s ON s.id = i.inviter_id
JOIN users c ON c.issuer = sqlc.arg(issuer) AND c.subject = sqlc.arg(subject)
WHERE i.token_hash = sqlc.arg(token_hash)::bytea AND i.expires_at > now();

-- name: ClaimInvitation :one
DELETE FROM organization_invitations WHERE id = sqlc.arg(id) AND expires_at > now() RETURNING id;

-- name: JoinOrganization :one
INSERT INTO organization_members (organization_id, user_id, role) VALUES (sqlc.arg(organization_id), sqlc.arg(user_id), 'member')
ON CONFLICT (organization_id, user_id) DO UPDATE SET role = EXCLUDED.role WHERE organization_members.role = 'guest'
RETURNING user_id;

-- name: SetOrganizationMemberRole :one
UPDATE organization_members SET role = sqlc.arg(role)
WHERE organization_id = sqlc.arg(organization_id) AND user_id = sqlc.arg(user_id) AND role IN ('admin', 'member')
RETURNING user_id;

-- name: TransferOwnedSpaces :many
INSERT INTO space_members (space_id, organization_id, user_id, role)
SELECT m.space_id, m.organization_id, sqlc.arg(to_user_id)::uuid, 'owner' FROM space_members m
WHERE m.organization_id = sqlc.arg(organization_id) AND m.user_id = sqlc.arg(from_user_id) AND m.role = 'owner'
ON CONFLICT (space_id, user_id) DO UPDATE SET role = 'owner'
RETURNING space_id;

-- name: DeleteOrganizationMember :one
DELETE FROM organization_members
WHERE organization_id = sqlc.arg(organization_id) AND user_id = sqlc.arg(user_id) AND role <> 'owner'
RETURNING user_id;

-- name: InsertAuditEvent :one
INSERT INTO audit_events (id, organization_id, actor_id, action, target_type, target_id, target_label, metadata)
VALUES (sqlc.arg(id), sqlc.arg(organization_id), sqlc.narg(actor_id), sqlc.arg(action), sqlc.narg(target_type), sqlc.narg(target_id),
  sqlc.narg(target_label), sqlc.arg(metadata))
RETURNING id;

-- name: ListAuditEvents :many
SELECT e.id, e.actor_id, COALESCE(u.display_name, u.name, '')::text AS actor_label, e.action, e.target_type, e.target_id, e.target_label,
  e.metadata, e.created_at
FROM audit_events e LEFT JOIN users u ON u.id = e.actor_id
WHERE e.organization_id = sqlc.arg(organization_id)
  AND (sqlc.narg(actor_id)::uuid IS NULL OR e.actor_id = sqlc.narg(actor_id)::uuid)
  AND (sqlc.narg(before)::uuid IS NULL OR e.id < sqlc.narg(before)::uuid)
ORDER BY e.id DESC
LIMIT sqlc.arg(page_size)::bigint;

-- name: InsertAuditExportToken :one
WITH expired AS (DELETE FROM audit_export_tokens WHERE expires_at <= now())
INSERT INTO audit_export_tokens (token_hash, user_id, organization_id, expires_at)
VALUES (sqlc.arg(token_hash)::bytea, sqlc.arg(user_id), sqlc.arg(organization_id), sqlc.arg(expires_at)::timestamptz)
RETURNING user_id;

-- name: TakeAuditExportToken :one
WITH taken AS (
  DELETE FROM audit_export_tokens WHERE token_hash = sqlc.arg(token_hash)::bytea AND expires_at > now()
  RETURNING user_id, organization_id
)
SELECT t.user_id, t.organization_id, m.role FROM taken t
JOIN organization_members m ON m.organization_id = t.organization_id AND m.user_id = t.user_id AND m.role <> 'guest';

-- name: ListOrganizationLogins :many
SELECT l.id, l.name, l.origin, (l.session IS NOT NULL)::boolean AS has_session,
  ARRAY(SELECT g.bot_id FROM organization_login_grants g WHERE g.login_id = l.id ORDER BY g.bot_id)::uuid[] AS bot_ids
FROM organization_logins l
WHERE l.organization_id = sqlc.arg(organization_id)
ORDER BY l.name, l.id;

-- name: ListOrganizationBots :many
SELECT b.id, COALESCE(b.definition->>'name', '')::text AS name FROM bots b
WHERE b.organization_id = sqlc.arg(organization_id)
ORDER BY 2, b.id;

-- name: InsertOrganizationLogin :one
INSERT INTO organization_logins (id, organization_id, name, origin)
VALUES (sqlc.arg(id), sqlc.arg(organization_id), sqlc.arg(name), sqlc.arg(origin))
RETURNING id;

-- name: LockOrganizationLogin :one
SELECT id FROM organization_logins WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id) FOR UPDATE;

-- name: DeleteOrganizationLoginGrants :many
DELETE FROM organization_login_grants WHERE login_id = sqlc.arg(login_id) RETURNING bot_id;

-- name: InsertOrganizationLoginGrants :many
INSERT INTO organization_login_grants (login_id, bot_id)
SELECT sqlc.arg(login_id)::uuid, b.id FROM bots b
WHERE b.organization_id = sqlc.arg(organization_id) AND b.id = ANY(sqlc.arg(bot_ids)::uuid[])
RETURNING bot_id;

-- name: RevokeOrganizationLoginSession :one
UPDATE organization_logins SET session = NULL
WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id)
RETURNING id;

-- name: DeleteOrganizationLogin :one
DELETE FROM organization_logins WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id) RETURNING name;
