ALTER TABLE thread_states DROP CONSTRAINT thread_states_unread_marker_fkey;
ALTER TABLE thread_states ALTER COLUMN unread_marker TYPE TEXT USING NULL::text;
DROP TABLE messages;
DROP TRIGGER shred_space_keyring ON spaces;
DROP FUNCTION shred_space_keyring();
DROP TABLE kms_keyrings;
