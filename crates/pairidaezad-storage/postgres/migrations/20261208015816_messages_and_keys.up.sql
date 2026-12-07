-- Each space's data keys, as one kms-aead-keyring record under the id `space.<space id>`. The library reads and writes this table
-- through its PostgreSQL store and runs no migrations of its own; the columns are the ones that store expects.
CREATE TABLE kms_keyrings (
  id TEXT PRIMARY KEY,
  record JSONB NOT NULL,
  revision BIGINT NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Deleting a space deletes its keyring in the same transaction, which makes any copy of its content left elsewhere unreadable. The
-- notification, which PostgreSQL sends at commit on the channel the store listens to, makes running servers drop the space's keys.
CREATE FUNCTION shred_space_keyring() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  DELETE FROM kms_keyrings WHERE id = 'space.' || OLD.id;
  PERFORM pg_notify('kms_keyrings', 'space.' || OLD.id);
  RETURN OLD;
END
$$;

CREATE TRIGGER shred_space_keyring AFTER DELETE ON spaces FOR EACH ROW EXECUTE FUNCTION shred_space_keyring();

-- A thread's transcript. The id is a UUIDv7, so id order is the order the messages were written: there is no sequence column.
-- `blocks` is the sealed JSON array of typed blocks, which names the key that sealed it; `block_kinds` repeats their kinds in plain
-- text for filters.
CREATE TABLE messages (
  id UUID PRIMARY KEY,
  organization_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  thread_id TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('user', 'bot', 'system')),
  blocks BYTEA NOT NULL,
  block_kinds TEXT[] NOT NULL,
  bot_id TEXT,
  -- No foreign key: a transcript keeps its shape after its author leaves.
  author_user_id TEXT,
  reply_to_message_id UUID,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (id, thread_id),
  FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE,
  FOREIGN KEY (thread_id, space_id) REFERENCES threads (id, space_id) ON DELETE CASCADE,
  FOREIGN KEY (bot_id, space_id) REFERENCES bots (id, space_id) ON DELETE SET NULL (bot_id),
  -- A reply can only answer a message of its own thread; deleting the message answered leaves the reply.
  FOREIGN KEY (reply_to_message_id, thread_id) REFERENCES messages (id, thread_id) ON DELETE SET NULL (reply_to_message_id)
);

CREATE INDEX messages_thread_id_id ON messages (thread_id, id DESC);

-- No message existed until now, so every stored marker named nothing. A marker is now a message of the same thread.
UPDATE thread_states SET unread_marker = NULL;
ALTER TABLE thread_states ALTER COLUMN unread_marker TYPE UUID USING NULL::uuid;
ALTER TABLE thread_states
  ADD CONSTRAINT thread_states_unread_marker_fkey FOREIGN KEY (unread_marker, thread_id)
  REFERENCES messages (id, thread_id) ON DELETE SET NULL (unread_marker);
