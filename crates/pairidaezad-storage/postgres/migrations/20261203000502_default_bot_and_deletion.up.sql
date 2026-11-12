ALTER TABLE bots ADD COLUMN is_default BOOLEAN NOT NULL DEFAULT false;

CREATE UNIQUE INDEX bots_one_default_per_owner ON bots (issuer, subject) WHERE is_default;

ALTER TABLE bots DROP CONSTRAINT bots_issuer_subject_parent_bot_id_fkey;
ALTER TABLE bots ADD CONSTRAINT bots_issuer_subject_parent_bot_id_fkey
  FOREIGN KEY (issuer, subject, parent_bot_id) REFERENCES bots (issuer, subject, id)
  ON DELETE SET NULL (parent_bot_id);
