-- The model members without a model of their own run on, set by an admin (rakazo `DeploymentSettings`): one row, its provider
-- and model readable, the key sealed in `secret` under the deployment's keyring `deployment`.
CREATE TABLE deployment_model (
  id TEXT PRIMARY KEY DEFAULT 'default' CHECK (id = 'default'),
  provider TEXT NOT NULL CHECK (provider <> ''),
  model_id TEXT NOT NULL CHECK (model_id <> ''),
  secret BYTEA NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
