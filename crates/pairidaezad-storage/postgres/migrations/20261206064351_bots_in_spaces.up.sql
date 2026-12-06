DO $$
BEGIN
  IF EXISTS (
    SELECT 1 FROM bots b
    WHERE NOT EXISTS (
      SELECT 1 FROM users u
      JOIN organizations o ON o.personal_user_id = u.id
      JOIN spaces s ON s.organization_id = o.id AND s.is_default
      WHERE u.issuer = b.issuer AND u.subject = b.subject
    )
  ) THEN
    RAISE EXCEPTION 'bots belong to identities without a personal organization; they must sign in once before this migration';
  END IF;
END $$;

ALTER TABLE bots ADD COLUMN organization_id TEXT, ADD COLUMN created_by TEXT;

-- Every bot so far belongs to its owner's only space: the default space of their personal organization.
UPDATE bots b SET organization_id = o.id, space_id = s.id, created_by = u.id
FROM users u
JOIN organizations o ON o.personal_user_id = u.id
JOIN spaces s ON s.organization_id = o.id AND s.is_default
WHERE u.issuer = b.issuer AND u.subject = b.subject;

ALTER TABLE bots DROP CONSTRAINT bots_issuer_subject_parent_bot_id_fkey;
ALTER TABLE bots DROP CONSTRAINT bots_issuer_subject_fkey;
ALTER TABLE bots DROP CONSTRAINT bots_pkey;
DROP INDEX bots_one_default_per_owner;
ALTER TABLE bots DROP COLUMN issuer, DROP COLUMN subject;
DROP TABLE bot_owners;

ALTER TABLE bots
  ALTER COLUMN organization_id SET NOT NULL,
  ALTER COLUMN created_by SET NOT NULL,
  ADD PRIMARY KEY (id),
  ADD CONSTRAINT bots_id_space_id_key UNIQUE (id, space_id),
  ADD CONSTRAINT bots_space_fkey FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE,
  ADD CONSTRAINT bots_created_by_fkey FOREIGN KEY (created_by) REFERENCES users (id),
  ADD CONSTRAINT bots_parent_fkey FOREIGN KEY (parent_bot_id, space_id) REFERENCES bots (id, space_id) ON DELETE SET NULL (parent_bot_id);

CREATE UNIQUE INDEX bots_one_default_per_space ON bots (space_id) WHERE is_default;
CREATE INDEX bots_created_by ON bots (created_by);
