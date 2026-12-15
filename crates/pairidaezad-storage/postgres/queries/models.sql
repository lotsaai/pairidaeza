-- Organization model connections, the one a member runs as their main model, and the models a user makes media with.

-- The caller's user id and role in an organization, when they belong to it.
-- name: GetOrganizationMember :one
SELECT u.id AS user_id, m.role FROM users u
JOIN organization_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.organization_id = sqlc.arg(organization_id);

-- An organization's shared connections, oldest first, without their secrets.
-- name: ListOrganizationModelConnections :many
SELECT id, label FROM organization_model_connections
WHERE organization_id = sqlc.arg(organization_id)
ORDER BY created_at, id;

-- Shares a connection with an organization's members.
-- name: InsertOrganizationModelConnection :one
INSERT INTO organization_model_connections (organization_id, id, provider, model_id, label, base_url, secret)
VALUES (sqlc.arg(organization_id), sqlc.arg(id), sqlc.arg(provider), sqlc.arg(model_id), sqlc.arg(label), sqlc.narg(base_url),
  sqlc.arg(secret)::bytea)
RETURNING id;

-- Stops sharing a connection; the members who ran it go back to their own main model.
-- name: DeleteOrganizationModelConnection :many
DELETE FROM organization_model_connections WHERE organization_id = sqlc.arg(organization_id) AND id = sqlc.arg(id)
RETURNING id;

-- The organization connection a member runs as their main model there, when they chose one.
-- name: GetOrganizationModelChoice :one
SELECT connection_id FROM organization_model_choices
WHERE organization_id = sqlc.arg(organization_id) AND user_id = sqlc.arg(user_id);

-- Makes a member run an organization connection as their main model there.
-- name: UpsertOrganizationModelChoice :one
INSERT INTO organization_model_choices (organization_id, user_id, connection_id)
VALUES (sqlc.arg(organization_id), sqlc.arg(user_id), sqlc.arg(connection_id))
ON CONFLICT (organization_id, user_id) DO UPDATE SET connection_id = EXCLUDED.connection_id
RETURNING connection_id;

-- Makes a member run their own main model again in an organization.
-- name: DeleteOrganizationModelChoice :many
DELETE FROM organization_model_choices WHERE organization_id = sqlc.arg(organization_id) AND user_id = sqlc.arg(user_id)
RETURNING connection_id;

-- Makes a member run their own main model again in the organization of a space.
-- name: DeleteSpaceOrganizationModelChoice :many
DELETE FROM organization_model_choices ch
USING spaces s
WHERE s.id = sqlc.arg(space_id) AND ch.organization_id = s.organization_id AND ch.user_id = sqlc.arg(user_id)
RETURNING ch.connection_id;

-- The organization connection a member chose as their main model in the organization a space belongs to, with its sealed secret:
-- what a run in that space calls in place of the member's own main model.
-- name: GetSpaceOrganizationModel :one
SELECT c.organization_id, c.id, c.provider, c.model_id, c.base_url, c.secret FROM organization_model_choices ch
JOIN organization_model_connections c ON c.organization_id = ch.organization_id AND c.id = ch.connection_id
JOIN spaces s ON s.organization_id = ch.organization_id
WHERE s.id = sqlc.arg(space_id) AND ch.user_id = sqlc.arg(user_id);

-- The models a user chose to make each kind of media with.
-- name: ListMediaModelChoices :many
SELECT kind, credential_id, model_id FROM media_model_choices WHERE user_id = sqlc.arg(user_id) ORDER BY kind;

-- Chooses the model a user makes one kind of media with.
-- name: UpsertMediaModelChoice :one
INSERT INTO media_model_choices (user_id, kind, credential_id, model_id)
VALUES (sqlc.arg(user_id), sqlc.arg(kind), sqlc.arg(credential_id), sqlc.arg(model_id))
ON CONFLICT (user_id, kind) DO UPDATE SET credential_id = EXCLUDED.credential_id, model_id = EXCLUDED.model_id
RETURNING kind;

-- The email a user signed in with and whether their identity provider verified it: what the admin check reads.
-- name: GetUserEmail :one
SELECT email, email_verified FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- The deployment's default model with its sealed key, when an admin set one.
-- name: GetDeploymentModel :one
SELECT provider, model_id, secret FROM deployment_model WHERE id = 'default';

-- Sets the deployment's default model and its sealed key.
-- name: UpsertDeploymentModel :one
INSERT INTO deployment_model (id, provider, model_id, secret) VALUES ('default', sqlc.arg(provider), sqlc.arg(model_id), sqlc.arg(secret)::bytea)
ON CONFLICT (id) DO UPDATE SET provider = EXCLUDED.provider, model_id = EXCLUDED.model_id, secret = EXCLUDED.secret, updated_at = now()
RETURNING provider;

-- Removes the deployment's default model and its key.
-- name: DeleteDeploymentModel :many
DELETE FROM deployment_model WHERE id = 'default' RETURNING provider;
