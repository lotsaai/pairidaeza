-- A person's voice connection to one speech provider (rakazo `UserVoiceCredential`), account-wide: the account and every space that
-- has its own voice pick among them. `secret` is sealed under the user's keyring: the key, the model connection it uses instead, the
-- self-hosted server's settings, or nothing for a provider that needs no key.
CREATE TABLE voice_connections (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  provider TEXT NOT NULL CHECK (provider <> ''),
  secret BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (user_id, provider)
);

-- What one copy of a person's voice chose for a connection (rakazo `UserVoicePreference` and `SpaceVoicePreference`): the account's has
-- no space, a space's own is for one member. `is_default` marks the connection that copy speaks with; at most one per copy.
CREATE TABLE voice_preferences (
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  space_id UUID,
  connection_id UUID NOT NULL REFERENCES voice_connections (id) ON DELETE CASCADE,
  voice_id TEXT NOT NULL DEFAULT '',
  speech_model TEXT,
  is_default BOOLEAN NOT NULL DEFAULT false,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE NULLS NOT DISTINCT (user_id, space_id, connection_id),
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX voice_preferences_one_default ON voice_preferences (user_id, space_id) NULLS NOT DISTINCT WHERE is_default;

ALTER TABLE space_setting_overrides DROP CONSTRAINT space_setting_overrides_setting_check;
ALTER TABLE space_setting_overrides ADD CONSTRAINT space_setting_overrides_setting_check
  CHECK (setting IN ('models', 'confirmations', 'vault', 'voice'));

-- Calls transcribe without a language hint (rakazo `callAutoLanguagePreference`).
ALTER TABLE user_preferences ADD COLUMN call_auto_language BOOLEAN NOT NULL DEFAULT false;
