-- A thread is a bot's own 1:1 conversation (bot_id; its id is the bot's id) or a named group of bots (name).
CREATE TABLE threads (
  id TEXT PRIMARY KEY,
  organization_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  bot_id TEXT UNIQUE,
  name TEXT CHECK (name <> ''),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK ((bot_id IS NULL) <> (name IS NULL)),
  UNIQUE (id, space_id),
  FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE,
  FOREIGN KEY (bot_id, space_id) REFERENCES bots (id, space_id) ON DELETE CASCADE
);

CREATE INDEX threads_space_id ON threads (space_id);

-- The members of a group thread, in order; a 1:1 thread's bot is threads.bot_id.
CREATE TABLE thread_bots (
  thread_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  bot_id TEXT NOT NULL,
  position INT NOT NULL,
  PRIMARY KEY (thread_id, bot_id),
  FOREIGN KEY (thread_id, space_id) REFERENCES threads (id, space_id) ON DELETE CASCADE,
  FOREIGN KEY (bot_id, space_id) REFERENCES bots (id, space_id) ON DELETE CASCADE
);

CREATE INDEX thread_bots_bot_id ON thread_bots (bot_id);

-- A user's named group of chats in one space's part of their sidebar.
CREATE TABLE sections (
  id TEXT PRIMARY KEY,
  organization_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  name TEXT NOT NULL CHECK (name <> ''),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (id, space_id, user_id),
  FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE,
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE
);

CREATE INDEX sections_user_id ON sections (user_id);

-- What one user keeps about one thread. No row means every default; position NULL means never reordered.
CREATE TABLE thread_states (
  thread_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  pinned BOOLEAN NOT NULL DEFAULT false,
  archived BOOLEAN NOT NULL DEFAULT false,
  unread BOOLEAN NOT NULL DEFAULT false,
  -- The message the thread was marked unread from; it names a message once messages are stored.
  unread_marker TEXT,
  snoozed_until TIMESTAMPTZ,
  section_id TEXT,
  position BIGINT,
  PRIMARY KEY (thread_id, user_id),
  FOREIGN KEY (thread_id, space_id) REFERENCES threads (id, space_id) ON DELETE CASCADE,
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE,
  FOREIGN KEY (section_id, space_id, user_id) REFERENCES sections (id, space_id, user_id) ON DELETE SET NULL (section_id)
);

CREATE INDEX thread_states_user_id ON thread_states (user_id);

INSERT INTO threads (id, organization_id, space_id, bot_id, created_at)
SELECT id, organization_id, space_id, id, created_at FROM bots;
