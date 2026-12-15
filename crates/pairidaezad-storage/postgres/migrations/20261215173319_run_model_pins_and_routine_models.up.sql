-- A run queued on a model of its own (a routine's model, or a retry of such a run) keeps it: `model_pinned` makes the run's model
-- columns its choice instead of a record of what its attempt used. The connection a turn ran on and whether its run had moved to a
-- backup, and whether the run resumes a turn that paused on a question: such a turn resumes on the backup it had moved to.
ALTER TABLE runs ADD COLUMN model_pinned BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE runs ADD COLUMN model_connection_id UUID;
ALTER TABLE runs ADD COLUMN model_backup BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE runs ADD COLUMN turn_saved BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE runs ADD CONSTRAINT runs_model_pinned_check CHECK (NOT model_pinned OR (model_provider IS NOT NULL AND model_id IS NOT NULL));

-- The model a routine's runs use instead of their bot's, with its thinking level; none follows the bot.
ALTER TABLE routines ADD COLUMN model_provider TEXT;
ALTER TABLE routines ADD COLUMN model_id TEXT;
ALTER TABLE routines ADD COLUMN thinking_level TEXT;
ALTER TABLE routines ADD CONSTRAINT routines_model_check CHECK ((model_provider IS NULL) = (model_id IS NULL));
ALTER TABLE routines ADD CONSTRAINT routines_thinking_level_check CHECK (thinking_level IS NULL OR model_id IS NOT NULL);
