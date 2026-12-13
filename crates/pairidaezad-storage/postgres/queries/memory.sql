-- Memory queries reach a space's shared memory documents, for its members, and one person's memory provider connection, in their
-- account (no space) or a space's own for them. The caller is resolved to their user id first; every later query is keyed by it.

-- The caller's user id.
-- name: GetMemoryUser :one
SELECT id FROM users WHERE issuer = sqlc.arg(issuer) AND subject = sqlc.arg(subject);

-- The caller's user id and the space's organization, when they belong to the space.
-- name: GetMemoryMember :one
SELECT u.id AS user_id, m.organization_id FROM users u
JOIN space_members m ON m.user_id = u.id
WHERE u.issuer = sqlc.arg(issuer) AND u.subject = sqlc.arg(subject) AND m.space_id = sqlc.arg(space_id);

-- The space and organization of a bot, whose memory tool writes the space's shared memory.
-- name: GetMemoryBotSpace :one
SELECT space_id, organization_id FROM bots WHERE id = sqlc.arg(id);

-- A space's shared memory documents, by path.
-- name: ListMemoryDocuments :many
SELECT id, path, content, revision, updated_at FROM memory_documents WHERE space_id = sqlc.arg(space_id) ORDER BY path;

-- One of a space's shared memory documents, held until the transaction ends so two saves never both pass the revision check.
-- name: LockMemoryDocument :one
SELECT id, path, content, revision, updated_at FROM memory_documents
WHERE space_id = sqlc.arg(space_id) AND id = sqlc.arg(id)
FOR UPDATE;

-- The document of a space at a path.
-- name: GetMemoryDocumentAt :one
SELECT id, revision FROM memory_documents WHERE space_id = sqlc.arg(space_id) AND path = sqlc.arg(path) FOR UPDATE;

-- Saves a new document.
-- name: InsertMemoryDocument :one
INSERT INTO memory_documents (id, organization_id, space_id, path, content)
VALUES (sqlc.arg(id), sqlc.arg(organization_id), sqlc.arg(space_id), sqlc.arg(path), sqlc.arg(content))
RETURNING id;

-- Replaces a document's content, one revision on.
-- name: UpdateMemoryDocument :one
UPDATE memory_documents SET content = sqlc.arg(content), revision = revision + 1, updated_at = now()
WHERE id = sqlc.arg(id)
RETURNING revision, updated_at;

-- Removes a document.
-- name: DeleteMemoryDocument :many
DELETE FROM memory_documents d WHERE d.id = sqlc.arg(id) RETURNING d.id;

-- Stores the hash of a one-time download token for a document, after forgetting every token that expired.
-- name: InsertMemoryDownloadToken :one
WITH expired AS (DELETE FROM memory_download_tokens WHERE expires_at <= now())
INSERT INTO memory_download_tokens (token_hash, user_id, document_id, expires_at)
VALUES (sqlc.arg(token_hash)::bytea, sqlc.arg(user_id), sqlc.arg(document_id), sqlc.arg(expires_at)::timestamptz)
RETURNING document_id;

-- Uses a one-time download token: answers the document it names, while its user still belongs to the document's space, unless it
-- expired or was used.
-- name: TakeMemoryDownloadToken :one
WITH taken AS (
  DELETE FROM memory_download_tokens WHERE token_hash = sqlc.arg(token_hash)::bytea AND expires_at > now()
  RETURNING user_id, document_id
)
SELECT d.id, d.space_id, d.path, d.content FROM taken t
JOIN memory_documents d ON d.id = t.document_id
JOIN space_members m ON m.space_id = d.space_id AND m.user_id = t.user_id;

-- The memory provider connection of one copy.
-- name: GetMemoryProvider :one
SELECT id, provider, settings, credentials, default_scope, updated_at FROM memory_providers
WHERE user_id = sqlc.arg(user_id) AND space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid
FOR UPDATE;

-- Connects a provider in one copy, replacing the connection it had.
-- name: UpsertMemoryProvider :one
INSERT INTO memory_providers (id, user_id, space_id, provider, settings, credentials, default_scope)
VALUES (sqlc.arg(id), sqlc.arg(user_id), sqlc.narg(space_id)::uuid, sqlc.arg(provider), sqlc.arg(settings), sqlc.arg(credentials),
  sqlc.arg(default_scope))
ON CONFLICT (user_id, space_id) DO UPDATE SET
  id = EXCLUDED.id,
  provider = EXCLUDED.provider,
  settings = EXCLUDED.settings,
  credentials = EXCLUDED.credentials,
  default_scope = EXCLUDED.default_scope,
  updated_at = now()
RETURNING updated_at;

-- Changes a connection's default memory scope.
-- name: SetMemoryProviderScope :one
UPDATE memory_providers SET default_scope = sqlc.arg(default_scope), updated_at = now() WHERE id = sqlc.arg(id)
RETURNING updated_at;

-- Disconnects the provider of one copy.
-- name: DeleteMemoryProvider :many
DELETE FROM memory_providers p
WHERE p.user_id = sqlc.arg(user_id) AND p.space_id IS NOT DISTINCT FROM sqlc.narg(space_id)::uuid
RETURNING p.id;

-- A page of every shared memory document's content in identifier order, after `after` when given, for sealing them again.
-- name: ListSealedMemoryDocuments :many
SELECT id, space_id, content FROM memory_documents
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a document's sealed content with the same content sealed again, unless it changed since it was read.
-- name: ResealMemoryDocument :one
UPDATE memory_documents SET content = sqlc.arg(sealed)::bytea WHERE id = sqlc.arg(id)::uuid AND content = sqlc.arg(previous)::bytea
RETURNING id;

-- A page of every memory provider's credentials in identifier order, after `after` when given, with what each is sealed to.
-- name: ListSealedMemoryProviders :many
SELECT id, user_id, space_id, credentials FROM memory_providers
WHERE sqlc.narg(after)::uuid IS NULL OR id > sqlc.narg(after)::uuid
ORDER BY id
LIMIT sqlc.arg(page_limit)::bigint;

-- Replaces a connection's sealed credentials with the same sealed again, unless they changed since they were read.
-- name: ResealMemoryProvider :one
UPDATE memory_providers SET credentials = sqlc.arg(sealed)::bytea
WHERE id = sqlc.arg(id)::uuid AND credentials = sqlc.arg(previous)::bytea
RETURNING id;
