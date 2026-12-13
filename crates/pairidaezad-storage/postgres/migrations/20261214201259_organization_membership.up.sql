-- Email domains an organization limits new members to (rakazo `Organization.allowedDomains`); empty lets anyone in.
ALTER TABLE organizations ADD COLUMN allowed_domains TEXT[] NOT NULL DEFAULT '{}';

-- A pending invitation to join an organization as a member (rakazo `Invitation`). The link carries a random token: only its SHA-256
-- finds the invitation, and the token itself is sealed under the organization's keyring so its managers can copy the link again.
-- Accepting or cancelling an invitation deletes it; an expired one is never found.
CREATE TABLE organization_invitations (
  id UUID PRIMARY KEY,
  organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  email TEXT NOT NULL CHECK (email <> ''),
  inviter_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  token_hash BYTEA NOT NULL UNIQUE,
  token BYTEA NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (organization_id, email)
);

-- What people did to an organization (rakazo `AuditEvent`), newest first by id. No foreign keys: the log outlives the people in it
-- and the organization's own deletion.
CREATE TABLE audit_events (
  id UUID PRIMARY KEY,
  organization_id UUID NOT NULL,
  actor_id UUID,
  action TEXT NOT NULL CHECK (action <> ''),
  target_type TEXT,
  target_id TEXT,
  target_label TEXT,
  metadata JSONB NOT NULL DEFAULT '{}',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX audit_events_organization ON audit_events (organization_id, id DESC);

-- One-time tokens that download an organization's activity log once, within minutes, for the person they were made for: a browser
-- fetches that address without the bearer token. Only the token's SHA-256 is kept.
CREATE TABLE audit_export_tokens (
  token_hash BYTEA PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  expires_at TIMESTAMPTZ NOT NULL
);

-- A site an organization's bots sign in to with one shared session (rakazo `OrganizationLogin`). `session` holds the saved session
-- sealed under the organization's keyring; nothing saves one here yet.
CREATE TABLE organization_logins (
  id UUID PRIMARY KEY,
  organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name TEXT NOT NULL CHECK (name <> ''),
  origin TEXT NOT NULL CHECK (origin <> ''),
  session BYTEA,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX organization_logins_organization ON organization_logins (organization_id);

-- The bots allowed to use a shared login (rakazo `OrganizationLoginGrant`).
CREATE TABLE organization_login_grants (
  login_id UUID NOT NULL REFERENCES organization_logins (id) ON DELETE CASCADE,
  bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
  PRIMARY KEY (login_id, bot_id)
);
