-- The identifier columns go back to text, each holding its UUID's text. The foreign keys are dropped first and added back as they
-- were, as in the up migration.
DO $$
DECLARE
  target record;
BEGIN
  CREATE TEMP TABLE id_foreign_keys ON COMMIT DROP AS
  SELECT r.relname AS table_name, c.conname AS name, pg_get_constraintdef(c.oid) AS definition
  FROM pg_constraint c
  JOIN pg_class r ON r.oid = c.conrelid
  WHERE c.contype = 'f' AND c.connamespace = 'public'::regnamespace AND r.relname IN (
    'organizations', 'organization_members', 'spaces', 'space_members', 'bots', 'threads', 'thread_bots', 'sections',
    'thread_states', 'messages', 'model_credentials', 'tasks', 'runs', 'run_attempts', 'steering_messages', 'thread_events',
    'model_role_choices', 'space_model_role_choices', 'space_setting_overrides'
  );
  FOR target IN SELECT * FROM id_foreign_keys LOOP
    EXECUTE format('ALTER TABLE %I DROP CONSTRAINT %I', target.table_name, target.name);
  END LOOP;
END
$$;

ALTER TABLE users
  ALTER COLUMN id TYPE text USING id::text;

ALTER TABLE organizations
  ALTER COLUMN id TYPE text USING id::text,
  ALTER COLUMN personal_user_id TYPE text USING personal_user_id::text;

ALTER TABLE organization_members
  ALTER COLUMN organization_id TYPE text USING organization_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text;

ALTER TABLE spaces
  ALTER COLUMN id TYPE text USING id::text,
  ALTER COLUMN organization_id TYPE text USING organization_id::text;

ALTER TABLE space_members
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN organization_id TYPE text USING organization_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text;

ALTER TABLE bots
  ALTER COLUMN id TYPE text USING id::text,
  ALTER COLUMN organization_id TYPE text USING organization_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN parent_bot_id TYPE text USING parent_bot_id::text,
  ALTER COLUMN created_by TYPE text USING created_by::text;

ALTER TABLE threads
  ALTER COLUMN id TYPE text USING id::text,
  ALTER COLUMN organization_id TYPE text USING organization_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN bot_id TYPE text USING bot_id::text;

ALTER TABLE thread_bots
  ALTER COLUMN thread_id TYPE text USING thread_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN bot_id TYPE text USING bot_id::text;

ALTER TABLE sections
  ALTER COLUMN id TYPE text USING id::text,
  ALTER COLUMN organization_id TYPE text USING organization_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text;

ALTER TABLE thread_states
  ALTER COLUMN thread_id TYPE text USING thread_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN section_id TYPE text USING section_id::text;

ALTER TABLE messages
  ALTER COLUMN organization_id TYPE text USING organization_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN thread_id TYPE text USING thread_id::text,
  ALTER COLUMN bot_id TYPE text USING bot_id::text,
  ALTER COLUMN author_user_id TYPE text USING author_user_id::text;

ALTER TABLE model_credentials
  ALTER COLUMN user_id TYPE text USING user_id::text,
  ALTER COLUMN id TYPE text USING id::text;

ALTER TABLE tasks
  ALTER COLUMN organization_id TYPE text USING organization_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN thread_id TYPE text USING thread_id::text,
  ALTER COLUMN bot_id TYPE text USING bot_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text;

ALTER TABLE runs
  ALTER COLUMN organization_id TYPE text USING organization_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN thread_id TYPE text USING thread_id::text,
  ALTER COLUMN bot_id TYPE text USING bot_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text,
  ALTER COLUMN lease_owner TYPE text USING lease_owner::text;

ALTER TABLE run_attempts
  ALTER COLUMN worker TYPE text USING worker::text;

ALTER TABLE steering_messages
  ALTER COLUMN thread_id TYPE text USING thread_id::text,
  ALTER COLUMN bot_id TYPE text USING bot_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text;

ALTER TABLE thread_events
  ALTER COLUMN thread_id TYPE text USING thread_id::text,
  ALTER COLUMN space_id TYPE text USING space_id::text;

ALTER TABLE model_role_choices
  ALTER COLUMN user_id TYPE text USING user_id::text,
  ALTER COLUMN credential_id TYPE text USING credential_id::text;

ALTER TABLE space_model_role_choices
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text,
  ALTER COLUMN credential_id TYPE text USING credential_id::text;

ALTER TABLE space_setting_overrides
  ALTER COLUMN space_id TYPE text USING space_id::text,
  ALTER COLUMN user_id TYPE text USING user_id::text;

DO $$
DECLARE
  target record;
BEGIN
  FOR target IN SELECT * FROM id_foreign_keys LOOP
    EXECUTE format('ALTER TABLE %I ADD CONSTRAINT %I %s', target.table_name, target.name, target.definition);
  END LOOP;
END
$$;
