-- The work a person gives a bot in a thread. Its prompt is the message that started it, sealed with the transcript; a task keeps no
-- copy of it.
CREATE TABLE tasks (
  id UUID PRIMARY KEY,
  organization_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  thread_id TEXT NOT NULL,
  bot_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('open', 'completed', 'failed', 'cancelled')),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (id, thread_id),
  FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE,
  FOREIGN KEY (thread_id, space_id) REFERENCES threads (id, space_id) ON DELETE CASCADE,
  FOREIGN KEY (bot_id, space_id) REFERENCES bots (id, space_id) ON DELETE CASCADE
);

CREATE INDEX tasks_thread_id ON tasks (thread_id);

-- One turn of a task. A worker owns a run while it holds its lease: the owner, a fence that grows with every claim, and an expiry
-- after which another worker may claim it. Every write a worker makes names the fence it claimed under, so a worker whose lease was
-- taken over writes nothing.
CREATE TABLE runs (
  id UUID PRIMARY KEY,
  organization_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  thread_id TEXT NOT NULL,
  bot_id TEXT NOT NULL,
  task_id UUID NOT NULL,
  user_id TEXT NOT NULL,
  status TEXT NOT NULL CHECK (
    status IN ('queued', 'leased', 'running', 'waiting_input', 'waiting_takeover', 'completed', 'failed', 'cancelled')
  ),
  trigger TEXT NOT NULL CHECK (trigger IN ('user', 'routine', 'resume', 'reaction', 'created')),
  model_provider TEXT,
  model_id TEXT,
  error TEXT,
  error_kind TEXT,
  lease_owner TEXT,
  lease_fence BIGINT NOT NULL DEFAULT 0,
  lease_expires_at TIMESTAMPTZ,
  checkpoint JSONB,
  source_message_id UUID UNIQUE,
  routine_id TEXT,
  retry_of_run_id UUID UNIQUE REFERENCES runs (id) ON DELETE SET NULL,
  wake_at TIMESTAMPTZ,
  started_at TIMESTAMPTZ,
  completed_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE,
  FOREIGN KEY (thread_id, space_id) REFERENCES threads (id, space_id) ON DELETE CASCADE,
  FOREIGN KEY (bot_id, space_id) REFERENCES bots (id, space_id) ON DELETE CASCADE,
  FOREIGN KEY (task_id, thread_id) REFERENCES tasks (id, thread_id) ON DELETE CASCADE,
  FOREIGN KEY (source_message_id, thread_id) REFERENCES messages (id, thread_id) ON DELETE SET NULL (source_message_id)
);

CREATE INDEX runs_status_wake_at ON runs (status, wake_at);
CREATE INDEX runs_status_lease_expires_at ON runs (status, lease_expires_at);
CREATE INDEX runs_thread_id_status ON runs (thread_id, status, created_at);
CREATE INDEX runs_task_id ON runs (task_id);

-- The run that wrote a bot's message.
ALTER TABLE messages ADD COLUMN run_id UUID REFERENCES runs (id) ON DELETE SET NULL;
CREATE INDEX messages_run_id ON messages (run_id);

-- One row per claim of a run: the fence it was claimed under and how that attempt ended.
CREATE TABLE run_attempts (
  run_id UUID NOT NULL REFERENCES runs (id) ON DELETE CASCADE,
  fence BIGINT NOT NULL,
  worker TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('running', 'waiting_input', 'completed', 'failed', 'cancelled', 'lost')),
  error TEXT,
  started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  finished_at TIMESTAMPTZ,
  PRIMARY KEY (run_id, fence)
);

-- A person's message sent while a run of the thread's bot was busy. The run takes it before its next model turn.
CREATE TABLE steering_messages (
  message_id UUID PRIMARY KEY,
  thread_id TEXT NOT NULL,
  bot_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  run_id UUID REFERENCES runs (id) ON DELETE SET NULL,
  claimed_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  FOREIGN KEY (message_id, thread_id) REFERENCES messages (id, thread_id) ON DELETE CASCADE
);

CREATE INDEX steering_messages_run_id ON steering_messages (run_id);
CREATE INDEX steering_messages_thread_id ON steering_messages (thread_id, bot_id) WHERE claimed_at IS NULL;

-- A thread's event log, in the order of a per-thread cursor. Events name messages and runs; they hold no content, which stays sealed
-- in the transcript. The cursor's next value lives on the thread row, so taking it also orders writers of one thread.
ALTER TABLE threads ADD COLUMN next_event_seq BIGINT NOT NULL DEFAULT 1;

CREATE TABLE thread_events (
  thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
  seq BIGINT NOT NULL,
  space_id TEXT NOT NULL,
  run_id UUID,
  type TEXT NOT NULL,
  payload JSONB NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (thread_id, seq)
);
