
-- name: GetOrganizationMember :one
SELECT u.id AS user_id, m.role FROM users u
JOIN organization_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.organization_id = sqlc.arg(organization_id);

-- name: ListOrganizationModelConnections :many
SELECT id, label FROM organization_model_connections
WHERE organization_id = sqlc.arg(organization_id)
ORDER BY created_at, id;

-- name: InsertOrganizationModelConnection :one
INSERT INTO organization_model_connections (organization_id, id, provider, model_id, label, base_url, secret)
VALUES (sqlc.arg(organization_id), sqlc.arg(id), sqlc.arg(provider), sqlc.arg(model_id), sqlc.arg(label), sqlc.narg(base_url),
  sqlc.arg(secret)::bytea)
RETURNING id;

-- name: DeleteOrganizationModelConnection :many
DELETE FROM organization_model_connections WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id)
RETURNING id;

-- name: GetOrganizationModelChoice :one
SELECT connection_id FROM organization_model_choices
WHERE organization_id = sqlc.arg(organization_id) AND user_id = sqlc.arg(user_id);

-- name: UpsertOrganizationModelChoice :one
INSERT INTO organization_model_choices (organization_id, user_id, connection_id)
VALUES (sqlc.arg(organization_id), sqlc.arg(user_id), sqlc.arg(connection_id))
ON CONFLICT (organization_id, user_id) DO UPDATE SET connection_id = EXCLUDED.connection_id
RETURNING connection_id;

-- name: DeleteOrganizationModelChoice :many
DELETE FROM organization_model_choices WHERE organization_id = sqlc.arg(organization_id) AND user_id = sqlc.arg(user_id)
RETURNING connection_id;

-- name: DeleteSpaceOrganizationModelChoice :many
DELETE FROM organization_model_choices ch
USING spaces s
WHERE s.id = sqlc.arg(space_id) AND ch.organization_id = s.organization_id AND ch.user_id = sqlc.arg(user_id)
RETURNING ch.connection_id;

-- name: GetSpaceOrganizationModel :one
SELECT c.organization_id, c.id, c.provider, c.model_id, c.base_url, c.secret FROM organization_model_choices ch
JOIN organization_model_connections c ON c.organization_id = ch.organization_id AND c.id = ch.connection_id
JOIN spaces s ON s.organization_id = ch.organization_id
WHERE s.id = sqlc.arg(space_id) AND ch.user_id = sqlc.arg(user_id);

-- name: ListMediaModelChoices :many
SELECT kind, credential_id, model_id FROM media_model_choices WHERE user_id = sqlc.arg(user_id) ORDER BY kind;

-- name: UpsertMediaModelChoice :one
INSERT INTO media_model_choices (user_id, kind, credential_id, model_id)
VALUES (sqlc.arg(user_id), sqlc.arg(kind), sqlc.arg(credential_id), sqlc.arg(model_id))
ON CONFLICT (user_id, kind) DO UPDATE SET credential_id = EXCLUDED.credential_id, model_id = EXCLUDED.model_id
RETURNING kind;

-- name: GetUserEmail :one
SELECT email, email_verified FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- name: GetDeploymentModel :one
SELECT provider, model_id, secret FROM deployment_model WHERE id = 'default';

-- name: UpsertDeploymentModel :one
INSERT INTO deployment_model (id, provider, model_id, secret) VALUES ('default', sqlc.arg(provider), sqlc.arg(model_id), sqlc.arg(secret)::bytea)
ON CONFLICT (id) DO UPDATE SET provider = EXCLUDED.provider, model_id = EXCLUDED.model_id, secret = EXCLUDED.secret, updated_at = now()
RETURNING provider;

-- name: DeleteDeploymentModel :many
DELETE FROM deployment_model WHERE id = 'default' RETURNING provider;
