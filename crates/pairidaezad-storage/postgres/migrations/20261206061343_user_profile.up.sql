ALTER TABLE users
  ADD COLUMN email_verified BOOLEAN NOT NULL DEFAULT false,
  ADD COLUMN picture TEXT,
  ADD COLUMN username TEXT,
  ADD COLUMN given_name TEXT,
  ADD COLUMN family_name TEXT,
  ADD COLUMN locale TEXT;
