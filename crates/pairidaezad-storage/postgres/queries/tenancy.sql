-- name: UpsertUser :one
INSERT INTO users (id, issuer, subject, name, email, email_verified, picture, username, given_name, family_name, locale)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
ON CONFLICT (issuer, subject) DO UPDATE SET
  name = EXCLUDED.name, email = EXCLUDED.email, email_verified = EXCLUDED.email_verified, picture = EXCLUDED.picture,
  username = EXCLUDED.username, given_name = EXCLUDED.given_name, family_name = EXCLUDED.family_name, locale = EXCLUDED.locale,
  updated_at = now()
RETURNING id;

-- name: InsertOrganization :one
INSERT INTO organizations (id, name, personal_user_id) VALUES ($1, $2, $3)
ON CONFLICT (personal_user_id) DO NOTHING RETURNING id;

-- name: InsertOrganizationMember :one
INSERT INTO organization_members (organization_id, user_id, role) VALUES ($1, $2, $3) RETURNING organization_id;

-- name: InsertSpace :one
INSERT INTO spaces (id, organization_id, name, is_default) VALUES ($1, $2, $3, $4) RETURNING id;

-- name: InsertSpaceMember :one
INSERT INTO space_members (space_id, organization_id, user_id, role) VALUES ($1, $2, $3, $4) RETURNING space_id;

-- name: ListOrganizations :many
SELECT o.id, o.name, o.personal_user_id, o.revision, m.role,
  (SELECT count(*) FROM organization_members c WHERE c.organization_id = o.id)::bigint AS member_count
FROM organization_members m JOIN organizations o ON o.id = m.organization_id
WHERE m.user_id = $1 ORDER BY o.created_at, o.id;

-- name: ListSpaces :many
SELECT s.id, s.organization_id, s.name, s.is_default, s.revision, m.role
FROM space_members m JOIN spaces s ON s.id = m.space_id
WHERE m.user_id = $1 ORDER BY s.created_at, s.id;

-- name: GetUserId :one
SELECT id FROM users WHERE issuer = $1 AND subject = $2;

-- name: GetOrganizationRole :one
SELECT role FROM organization_members WHERE organization_id = $1 AND user_id = $2;

-- name: GetSpaceRole :one
SELECT m.role FROM space_members m JOIN spaces s ON s.id = m.space_id
WHERE s.id = $1 AND s.organization_id = $2 AND m.user_id = $3;

-- name: RenameOrganization :one
UPDATE organizations SET name = $1, revision = revision + 1, updated_at = now()
WHERE id = $2 AND revision = $3 RETURNING id;

-- name: DeleteOrganization :one
DELETE FROM organizations WHERE id = $1 AND personal_user_id IS NULL RETURNING id;

-- name: RenameSpace :one
UPDATE spaces SET name = $1, revision = revision + 1, updated_at = now()
WHERE id = $2 AND organization_id = $3 AND revision = $4 RETURNING id;

-- name: DeleteSpace :one
DELETE FROM spaces WHERE id = $1 AND organization_id = $2 AND NOT is_default RETURNING id;

-- name: ListSpaceMembers :many
SELECT m.space_id, u.id, u.name, u.email, u.picture, m.role
FROM space_members mine
JOIN space_members m ON m.space_id = mine.space_id
JOIN users u ON u.id = m.user_id
WHERE mine.user_id = $1 ORDER BY m.joined_at, u.id;

-- The verified identity of a user, for work a run does on the user's behalf.
-- name: GetUserIdentity :one
SELECT issuer, subject FROM users WHERE id = sqlc.arg(id);
