CREATE TABLE bot_owners (
  issuer TEXT NOT NULL,
  subject TEXT NOT NULL,
  PRIMARY KEY (issuer, subject)
);

CREATE TABLE bots (
  issuer TEXT NOT NULL,
  subject TEXT NOT NULL,
  id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  parent_bot_id TEXT,
  revision BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  definition JSONB NOT NULL,
  PRIMARY KEY (issuer, subject, id),
  FOREIGN KEY (issuer, subject) REFERENCES bot_owners (issuer, subject),
  FOREIGN KEY (issuer, subject, parent_bot_id) REFERENCES bots (issuer, subject, id)
);
