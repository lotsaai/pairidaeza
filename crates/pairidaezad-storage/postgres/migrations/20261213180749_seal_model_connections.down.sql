DELETE FROM model_credentials;
ALTER TABLE model_credentials DROP COLUMN secret;
ALTER TABLE model_credentials ADD COLUMN api_key BYTEA NOT NULL;
ALTER TABLE model_credentials ADD COLUMN settings JSONB NOT NULL DEFAULT '{}';
