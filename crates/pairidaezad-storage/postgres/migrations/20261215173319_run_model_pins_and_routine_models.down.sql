ALTER TABLE routines DROP CONSTRAINT routines_thinking_level_check;
ALTER TABLE routines DROP CONSTRAINT routines_model_check;
ALTER TABLE routines DROP COLUMN thinking_level;
ALTER TABLE routines DROP COLUMN model_id;
ALTER TABLE routines DROP COLUMN model_provider;

ALTER TABLE runs DROP CONSTRAINT runs_model_pinned_check;
ALTER TABLE runs DROP COLUMN turn_saved;
ALTER TABLE runs DROP COLUMN model_backup;
ALTER TABLE runs DROP COLUMN model_connection_id;
ALTER TABLE runs DROP COLUMN model_pinned;
