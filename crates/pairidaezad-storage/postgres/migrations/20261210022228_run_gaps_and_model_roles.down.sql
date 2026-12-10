ALTER TABLE run_attempts DROP CONSTRAINT run_attempts_status_check;
ALTER TABLE run_attempts ADD CONSTRAINT run_attempts_status_check
  CHECK (status IN ('running', 'waiting_input', 'completed', 'failed', 'cancelled', 'lost'));
DROP INDEX thread_events_space_id;
DROP INDEX thread_events_run_id;
ALTER TABLE messages DROP COLUMN partial;
ALTER TABLE messages DROP COLUMN tool_history;
DROP INDEX runs_thread_bot_status;
ALTER TABLE runs DROP COLUMN reply_optional;
ALTER TABLE runs DROP COLUMN thinking_level;
ALTER TABLE tasks DROP COLUMN prompt;
DROP TABLE space_setting_overrides;
DROP TABLE space_model_role_choices;
DROP TABLE model_role_choices;
ALTER TABLE model_credentials DROP COLUMN settings;
ALTER TABLE model_credentials DROP COLUMN label;
