-- The Labs features a person turned on (rakazo `User.labs`), in the order the app lists them.
ALTER TABLE user_preferences ADD COLUMN labs TEXT[] NOT NULL DEFAULT '{}'
  CHECK (labs <@ ARRAY['mail', 'calendar', 'board', 'collections', 'brief_updates']);
