-- Every identifier the application makes is a UUIDv7, and the columns that hold them become `uuid`: users, organizations, spaces, bots,
-- threads, sections, model credentials and the workers that claim runs, with every column that refers to one. A stored identifier
-- that is not a UUID fails the migration.

-- A column's type cannot change while a foreign key compares it with a column of the other type: the foreign keys are dropped here
-- and added back, as they were, at the end.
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
  ALTER COLUMN id TYPE uuid USING id::uuid;

ALTER TABLE organizations
  ALTER COLUMN id TYPE uuid USING id::uuid,
  ALTER COLUMN personal_user_id TYPE uuid USING personal_user_id::uuid;

ALTER TABLE organization_members
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid;

ALTER TABLE spaces
  ALTER COLUMN id TYPE uuid USING id::uuid,
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid;

ALTER TABLE space_members
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid;

ALTER TABLE bots
  ALTER COLUMN id TYPE uuid USING id::uuid,
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN parent_bot_id TYPE uuid USING parent_bot_id::uuid,
  ALTER COLUMN created_by TYPE uuid USING created_by::uuid;

ALTER TABLE threads
  ALTER COLUMN id TYPE uuid USING id::uuid,
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN bot_id TYPE uuid USING bot_id::uuid;

ALTER TABLE thread_bots
  ALTER COLUMN thread_id TYPE uuid USING thread_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN bot_id TYPE uuid USING bot_id::uuid;

ALTER TABLE sections
  ALTER COLUMN id TYPE uuid USING id::uuid,
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid;

ALTER TABLE thread_states
  ALTER COLUMN thread_id TYPE uuid USING thread_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN section_id TYPE uuid USING section_id::uuid;

ALTER TABLE messages
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN thread_id TYPE uuid USING thread_id::uuid,
  ALTER COLUMN bot_id TYPE uuid USING bot_id::uuid,
  ALTER COLUMN author_user_id TYPE uuid USING author_user_id::uuid;

ALTER TABLE model_credentials
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid,
  ALTER COLUMN id TYPE uuid USING id::uuid;

ALTER TABLE tasks
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN thread_id TYPE uuid USING thread_id::uuid,
  ALTER COLUMN bot_id TYPE uuid USING bot_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid;

ALTER TABLE runs
  ALTER COLUMN organization_id TYPE uuid USING organization_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN thread_id TYPE uuid USING thread_id::uuid,
  ALTER COLUMN bot_id TYPE uuid USING bot_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid,
  ALTER COLUMN lease_owner TYPE uuid USING lease_owner::uuid;

ALTER TABLE run_attempts
  ALTER COLUMN worker TYPE uuid USING worker::uuid;

ALTER TABLE steering_messages
  ALTER COLUMN thread_id TYPE uuid USING thread_id::uuid,
  ALTER COLUMN bot_id TYPE uuid USING bot_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid;

ALTER TABLE thread_events
  ALTER COLUMN thread_id TYPE uuid USING thread_id::uuid,
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid;

ALTER TABLE model_role_choices
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid,
  ALTER COLUMN credential_id TYPE uuid USING credential_id::uuid;

ALTER TABLE space_model_role_choices
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid,
  ALTER COLUMN credential_id TYPE uuid USING credential_id::uuid;

ALTER TABLE space_setting_overrides
  ALTER COLUMN space_id TYPE uuid USING space_id::uuid,
  ALTER COLUMN user_id TYPE uuid USING user_id::uuid;

DO $$
DECLARE
  target record;
BEGIN
  FOR target IN SELECT * FROM id_foreign_keys LOOP
    EXECUTE format('ALTER TABLE %I ADD CONSTRAINT %I %s', target.table_name, target.name, target.definition);
  END LOOP;
END
$$;
