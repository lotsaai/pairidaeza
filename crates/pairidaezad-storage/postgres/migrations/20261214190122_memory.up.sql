-- A space's shared memory (rakazo `MemoryDocument` of scope "user"): the notes every bot in the space reads and keeps up to date, one
-- per path. `content` is sealed under the space's keyring; `revision` counts saves, so a save made from an older read is refused.
CREATE TABLE memory_documents (
  id UUID PRIMARY KEY,
  organization_id UUID NOT NULL,
  space_id UUID NOT NULL,
  path TEXT NOT NULL CHECK (path <> ''),
  content BYTEA NOT NULL,
  revision BIGINT NOT NULL DEFAULT 1 CHECK (revision >= 1),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (space_id, path),
  FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE
);

-- A person's memory provider connection (rakazo's account copy and `SpaceMemoryConfig`): the account's has no space, which every space
-- they belong to uses unless it has its own for them. `settings` holds what the form shows; `credentials` the secrets, sealed under the
-- user's keyring for the account's and the space's for a space's.
CREATE TABLE memory_providers (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  space_id UUID,
  provider TEXT NOT NULL CHECK (provider <> ''),
  settings JSONB NOT NULL,
  credentials BYTEA NOT NULL,
  default_scope TEXT NOT NULL CHECK (default_scope IN ('isolated', 'shared')),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE NULLS NOT DISTINCT (user_id, space_id),
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE
);

-- A one-time token for the download of one shared memory document, which a browser fetches without the bearer token: only its SHA-256
-- is kept, until it is used or expires.
CREATE TABLE memory_download_tokens (
  token_hash BYTEA PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  document_id UUID NOT NULL REFERENCES memory_documents (id) ON DELETE CASCADE,
  expires_at TIMESTAMPTZ NOT NULL
);
