-- A user's API key for one model connection, sealed under the user's keyring `user.<user id>`. The id is the client's connection id,
-- scoped to the user.
CREATE TABLE model_credentials (
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  id TEXT NOT NULL,
  provider TEXT NOT NULL CHECK (provider <> ''),
  base_url TEXT,
  api_key BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, id)
);

-- Deleting a user deletes their keyring in the same transaction, which makes any copy of their sealed values left elsewhere
-- unreadable. The notification, sent at commit on the channel the store listens to, makes running servers drop the user's keys.
CREATE FUNCTION shred_user_keyring() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  DELETE FROM kms_keyrings WHERE id = 'user.' || OLD.id;
  PERFORM pg_notify('kms_keyrings', 'user.' || OLD.id);
  RETURN OLD;
END
$$;

CREATE TRIGGER shred_user_keyring AFTER DELETE ON users FOR EACH ROW EXECUTE FUNCTION shred_user_keyring();
