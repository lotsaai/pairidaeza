-- Everything about a model connection but its identity (user, id, provider, label, base URL, timestamps) is sealed in `secret`
-- under the user's keyring: the key or sign-in with the connection's settings. Connections stored before held their settings in
-- plain text, so they are deleted; the role choices that name them go with them.
DELETE FROM model_credentials;
ALTER TABLE model_credentials DROP COLUMN api_key;
ALTER TABLE model_credentials DROP COLUMN settings;
ALTER TABLE model_credentials ADD COLUMN secret BYTEA NOT NULL;
