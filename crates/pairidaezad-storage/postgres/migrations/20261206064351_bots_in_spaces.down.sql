CREATE TABLE bot_owners (
  issuer TEXT NOT NULL,
  subject TEXT NOT NULL,
  PRIMARY KEY (issuer, subject)
);

INSERT INTO bot_owners (issuer, subject)
SELECT DISTINCT u.issuer, u.subject FROM bots b JOIN users u ON u.id = b.created_by;

DROP INDEX bots_created_by;
DROP INDEX bots_one_default_per_space;
ALTER TABLE bots
  DROP CONSTRAINT bots_parent_fkey,
  DROP CONSTRAINT bots_created_by_fkey,
  DROP CONSTRAINT bots_space_fkey,
  DROP CONSTRAINT bots_id_space_id_key,
  DROP CONSTRAINT bots_pkey,
  ADD COLUMN issuer TEXT,
  ADD COLUMN subject TEXT;

-- Owner scope comes back from each bot's creator; one default bot per creator stays default.
UPDATE bots b SET issuer = u.issuer, subject = u.subject, space_id = 'personal'
FROM users u WHERE u.id = b.created_by;
UPDATE bots SET is_default = false
WHERE is_default AND id NOT IN (SELECT DISTINCT ON (created_by) id FROM bots WHERE is_default ORDER BY created_by, created_at, id);

ALTER TABLE bots
  DROP COLUMN organization_id,
  DROP COLUMN created_by,
  ALTER COLUMN issuer SET NOT NULL,
  ALTER COLUMN subject SET NOT NULL,
  ADD PRIMARY KEY (issuer, subject, id),
  ADD CONSTRAINT bots_issuer_subject_fkey FOREIGN KEY (issuer, subject) REFERENCES bot_owners (issuer, subject),
  ADD CONSTRAINT bots_issuer_subject_parent_bot_id_fkey
    FOREIGN KEY (issuer, subject, parent_bot_id) REFERENCES bots (issuer, subject, id) ON DELETE SET NULL (parent_bot_id);

CREATE UNIQUE INDEX bots_one_default_per_owner ON bots (issuer, subject) WHERE is_default;
