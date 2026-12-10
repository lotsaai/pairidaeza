DROP TABLE thread_events;
ALTER TABLE threads DROP COLUMN next_event_seq;
DROP TABLE steering_messages;
ALTER TABLE messages DROP COLUMN run_id;
DROP TABLE run_attempts;
DROP TABLE runs;
DROP TABLE tasks;
