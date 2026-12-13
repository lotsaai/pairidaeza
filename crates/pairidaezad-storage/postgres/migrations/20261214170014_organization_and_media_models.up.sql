-- A model connection an organization's admins share with its members (rakazo `OrganizationModelConnection`): a provider, the one
-- model it runs and a name readable; the key sealed in `secret` under the organization's keyring `organization.<organization id>`.
CREATE TABLE organization_model_connections (
  organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  id UUID NOT NULL,
  provider TEXT NOT NULL CHECK (provider <> ''),
  model_id TEXT NOT NULL CHECK (model_id <> ''),
  label TEXT NOT NULL CHECK (label <> ''),
  base_url TEXT,
  secret BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (organization_id, id)
);

-- The organization connection a member runs as their main model in the organization's spaces, in place of their own main model,
-- which stays saved behind it. It goes when the connection goes, or the member leaves.
CREATE TABLE organization_model_choices (
  organization_id UUID NOT NULL,
  user_id UUID NOT NULL,
  connection_id UUID NOT NULL,
  PRIMARY KEY (organization_id, user_id),
  FOREIGN KEY (organization_id, connection_id) REFERENCES organization_model_connections (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, user_id) REFERENCES organization_members (organization_id, user_id) ON DELETE CASCADE
);

-- The model a user makes each kind of media with (rakazo `UserMediaModelChoice`), on one of their own connections.
CREATE TABLE media_model_choices (
  user_id UUID NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('image', 'video')),
  credential_id UUID NOT NULL,
  model_id TEXT NOT NULL CHECK (model_id <> ''),
  PRIMARY KEY (user_id, kind),
  FOREIGN KEY (user_id, credential_id) REFERENCES model_credentials (user_id, id) ON DELETE CASCADE
);

-- Deleting an organization deletes its keyring in the same transaction, as a space's and a user's are.
CREATE FUNCTION shred_organization_keyring() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  DELETE FROM kms_keyrings WHERE id = 'organization.' || OLD.id;
  PERFORM pg_notify('kms_keyrings', 'organization.' || OLD.id);
  RETURN OLD;
END
$$;

CREATE TRIGGER shred_organization_keyring AFTER DELETE ON organizations FOR EACH ROW EXECUTE FUNCTION shred_organization_keyring();
