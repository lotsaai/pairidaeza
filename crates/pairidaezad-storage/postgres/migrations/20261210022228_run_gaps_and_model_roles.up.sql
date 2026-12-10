-- A model connection's name and its settings other than the key: the model it runs, its thinking level, the endpoint's protocol and
-- the models it enables with their settings. The key stays sealed in `api_key`.
ALTER TABLE model_credentials ADD COLUMN label TEXT NOT NULL DEFAULT '';
ALTER TABLE model_credentials ADD COLUMN settings JSONB NOT NULL DEFAULT '{}';

-- The models a person runs for each purpose across their account: position 0 runs, the rest take over in order. A choice names the
-- connection that runs it; disconnecting it takes the choice with it.
CREATE TABLE model_role_choices (
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('main', 'approval', 'computer')),
  position INT NOT NULL CHECK (position >= 0),
  provider TEXT NOT NULL CHECK (provider <> ''),
  model_id TEXT NOT NULL CHECK (model_id <> ''),
  thinking_level TEXT,
  credential_id TEXT,
  PRIMARY KEY (user_id, role, position),
  FOREIGN KEY (user_id, credential_id) REFERENCES model_credentials (user_id, id) ON DELETE CASCADE
);

-- A member's own models for one space, used instead of their account's while the space overrides `models`.
CREATE TABLE space_model_role_choices (
  space_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('main', 'approval', 'computer')),
  position INT NOT NULL CHECK (position >= 0),
  provider TEXT NOT NULL CHECK (provider <> ''),
  model_id TEXT NOT NULL CHECK (model_id <> ''),
  thinking_level TEXT,
  credential_id TEXT,
  PRIMARY KEY (space_id, user_id, role, position),
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE,
  FOREIGN KEY (user_id, credential_id) REFERENCES model_credentials (user_id, id) ON DELETE CASCADE
);

-- Which of a member's account-wide settings a space replaces with its own; without a row the space follows the account.
CREATE TABLE space_setting_overrides (
  space_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  setting TEXT NOT NULL CHECK (setting IN ('models')),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (space_id, user_id, setting),
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE
);

-- A task's own prompt, sealed under its space's keyring, for work no message of the thread asks for: a bot's introduction, the
-- continuation that answers held messages, a routine. A task without one answers the message that started its run.
ALTER TABLE tasks ADD COLUMN prompt BYTEA;

-- The model a run used, with its thinking level, and whether the run may end without a reply (a group member nobody named).
ALTER TABLE runs ADD COLUMN thinking_level TEXT;
ALTER TABLE runs ADD COLUMN reply_optional BOOLEAN NOT NULL DEFAULT false;

CREATE INDEX runs_thread_bot_status ON runs (thread_id, bot_id, status);

-- An attempt that ended in a failure worth trying again: its run waits, queued, for its next attempt.
ALTER TABLE run_attempts DROP CONSTRAINT run_attempts_status_check;
ALTER TABLE run_attempts ADD CONSTRAINT run_attempts_status_check
  CHECK (status IN ('running', 'waiting_input', 'completed', 'failed', 'cancelled', 'lost', 'retried'));

-- A bot message's tool calls and their results, sealed under the space's keyring: replayed to the model, never sent to clients. And
-- whether the reply was cut short by its run's failure.
ALTER TABLE messages ADD COLUMN tool_history BYTEA;
ALTER TABLE messages ADD COLUMN partial BOOLEAN NOT NULL DEFAULT false;

-- Transient events (a reply's progress, a bot thinking) belong to their run and go when it settles.
CREATE INDEX thread_events_run_id ON thread_events (run_id, type);
CREATE INDEX thread_events_space_id ON thread_events (space_id);
