-- The name a person gave themselves in Settings (rakazo `User.name` after `updateUser`); the identity provider's `name` stays in
-- `name` and is shown while this is null.
ALTER TABLE users ADD COLUMN display_name TEXT CHECK (display_name <> '');

-- A person's preferences (rakazo `User` preference columns and the device preferences its General settings keep), one row per user,
-- made with its defaults on first read.
CREATE TABLE user_preferences (
  user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
  appearance TEXT NOT NULL DEFAULT 'system' CHECK (appearance IN ('system', 'light', 'dark')),
  bot_avatar_set TEXT NOT NULL DEFAULT 'organic' CHECK (bot_avatar_set IN ('organic', 'pairidaeza')),
  sidebar_density TEXT NOT NULL DEFAULT 'comfortable' CHECK (sidebar_density IN ('comfortable', 'compact')),
  language TEXT NOT NULL DEFAULT 'en',
  -- An IANA time zone; null until the person picks one.
  timezone TEXT CHECK (timezone <> ''),
  send_with_enter BOOLEAN NOT NULL DEFAULT true,
  composer_model_picker BOOLEAN NOT NULL DEFAULT false,
  stream_replies BOOLEAN NOT NULL DEFAULT false,
  show_tool_activity BOOLEAN NOT NULL DEFAULT false,
  load_web_images BOOLEAN NOT NULL DEFAULT false,
  notification_sounds BOOLEAN NOT NULL DEFAULT false
);

-- Sites a person chose to always open from chat links (rakazo `TrustedLinkSite`).
CREATE TABLE trusted_link_sites (
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  site TEXT NOT NULL CHECK (site <> ''),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, site)
);

-- Keys that let scripts and other agents act as a person (rakazo `ApiKey`): only the SHA-256 of the key is kept, with its first
-- characters to tell keys apart.
CREATE TABLE api_keys (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  name TEXT NOT NULL CHECK (name <> ''),
  start TEXT NOT NULL CHECK (start <> ''),
  key_hash BYTEA NOT NULL UNIQUE,
  last_used_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX api_keys_user_id ON api_keys (user_id);

-- MCP clients a person let act for them (rakazo `OauthClient` with the person's consent); the label is what the client calls itself.
CREATE TABLE mcp_clients (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  label TEXT CHECK (label <> ''),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX mcp_clients_user_id ON mcp_clients (user_id);

-- A one-time token for the download of a person's data export, which a browser fetches without the bearer token (rakazo
-- `export.accountToken`): only its SHA-256 is kept, until it is used or expires.
CREATE TABLE account_export_tokens (
  token_hash BYTEA PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  expires_at TIMESTAMPTZ NOT NULL
);
