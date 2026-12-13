-- Computers and phones a person paired to their account (rakazo `UserDevice`): an Android phone pairs as a phone, every other
-- platform as a computer. Only the SHA-256 of the device's token is kept.
CREATE TABLE user_devices (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  name TEXT NOT NULL CHECK (name <> ''),
  platform TEXT NOT NULL CHECK (platform IN ('darwin', 'win32', 'linux', 'android')),
  token_hash BYTEA NOT NULL UNIQUE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX user_devices_user_id ON user_devices (user_id);
