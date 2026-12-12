-- A bot's routine: an instruction it runs on a schedule, as the person who created it, replying in one thread of its space. The row is
-- its own timer: a worker claims an active routine whose `next_run_at` passed, queues its run and writes the next slot in one
-- transaction. The instruction is sealed under the space's keyring, bound to the row.
CREATE TABLE routines (
  id UUID PRIMARY KEY,
  organization_id UUID NOT NULL,
  space_id UUID NOT NULL,
  bot_id UUID NOT NULL,
  thread_id UUID NOT NULL,
  created_by UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  instruction BYTEA NOT NULL,
  crons TEXT[] NOT NULL CHECK (cardinality(crons) > 0),
  timezone TEXT NOT NULL,
  active BOOLEAN NOT NULL,
  next_run_at TIMESTAMPTZ,
  last_run_at TIMESTAMPTZ,
  failures INT NOT NULL DEFAULT 0 CHECK (failures >= 0),
  last_failure TEXT,
  paused_at TIMESTAMPTZ,
  revision BIGINT NOT NULL CHECK (revision >= 0),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CHECK (active = (next_run_at IS NOT NULL)),
  FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE,
  FOREIGN KEY (thread_id, space_id) REFERENCES threads (id, space_id) ON DELETE CASCADE,
  FOREIGN KEY (bot_id, space_id) REFERENCES bots (id, space_id) ON DELETE CASCADE
);

CREATE INDEX routines_active_next_run_at ON routines (active, next_run_at);
CREATE INDEX routines_bot_id ON routines (bot_id, created_at);

-- The routine a run fires, and the slot it fires for. At most one run fires a routine's slot; a run started by hand has no slot. A
-- deleted routine's runs keep their history, and their slot, without it. A run with a routine is always a routine's run; a routine's
-- run may have lost its routine.
ALTER TABLE runs ALTER COLUMN routine_id TYPE uuid USING routine_id::uuid;
ALTER TABLE runs ADD CONSTRAINT runs_routine_id_fkey FOREIGN KEY (routine_id) REFERENCES routines (id) ON DELETE SET NULL;
ALTER TABLE runs ADD COLUMN slot_at TIMESTAMPTZ;
ALTER TABLE runs ADD CONSTRAINT runs_routine_id_trigger_check CHECK (routine_id IS NULL OR trigger = 'routine');
ALTER TABLE runs ADD CONSTRAINT runs_slot_at_trigger_check CHECK (slot_at IS NULL OR trigger = 'routine');
ALTER TABLE runs ADD CONSTRAINT runs_routine_id_slot_at_key UNIQUE (routine_id, slot_at);
CREATE INDEX runs_routine_id ON runs (routine_id, id);
