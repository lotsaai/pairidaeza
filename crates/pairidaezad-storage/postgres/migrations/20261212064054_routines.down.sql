ALTER TABLE runs DROP CONSTRAINT runs_slot_at_trigger_check;
ALTER TABLE runs DROP CONSTRAINT runs_routine_id_trigger_check;
DROP INDEX runs_routine_id;
ALTER TABLE runs DROP CONSTRAINT runs_routine_id_slot_at_key;
ALTER TABLE runs DROP COLUMN slot_at;
ALTER TABLE runs DROP CONSTRAINT runs_routine_id_fkey;
ALTER TABLE runs ALTER COLUMN routine_id TYPE text USING routine_id::text;

DROP TABLE routines;
