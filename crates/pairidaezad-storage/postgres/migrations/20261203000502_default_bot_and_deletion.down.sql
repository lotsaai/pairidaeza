ALTER TABLE bots DROP CONSTRAINT bots_issuer_subject_parent_bot_id_fkey;
ALTER TABLE bots ADD CONSTRAINT bots_issuer_subject_parent_bot_id_fkey
  FOREIGN KEY (issuer, subject, parent_bot_id) REFERENCES bots (issuer, subject, id);

DROP INDEX bots_one_default_per_owner;

ALTER TABLE bots DROP COLUMN is_default;
