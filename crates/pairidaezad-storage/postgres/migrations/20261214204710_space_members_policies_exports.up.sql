-- The limits a space's owner sets for everyone in it (rakazo `SpacePolicy`); a space without a row has none of them.
CREATE TABLE space_policies (
  space_id UUID PRIMARY KEY REFERENCES spaces (id) ON DELETE CASCADE,
  model_provider TEXT,
  model_id TEXT,
  members_create_bots BOOLEAN NOT NULL,
  restrict_tools BOOLEAN NOT NULL,
  allowed_tools TEXT[] NOT NULL DEFAULT '{}',
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK ((model_provider IS NULL) = (model_id IS NULL))
);

-- A single-use link into one space (rakazo `SpaceInvite`). Only the token's SHA-256 is kept; whoever uses it from outside the
-- organization joins as a guest in this space alone.
CREATE TABLE space_invitations (
  id UUID PRIMARY KEY,
  space_id UUID NOT NULL REFERENCES spaces (id) ON DELETE CASCADE,
  inviter_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  token_hash BYTEA NOT NULL UNIQUE,
  expires_at TIMESTAMPTZ NOT NULL,
  accepted_at TIMESTAMPTZ,
  accepted_by UUID REFERENCES users (id) ON DELETE SET NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX space_invitations_space ON space_invitations (space_id);

-- One-time tokens that download a zip of some of a space's bots, for the person they were made for. Only the token's SHA-256 is kept.
CREATE TABLE bot_export_tokens (
  token_hash BYTEA PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  space_id UUID NOT NULL REFERENCES spaces (id) ON DELETE CASCADE,
  bot_ids UUID[] NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL
);
