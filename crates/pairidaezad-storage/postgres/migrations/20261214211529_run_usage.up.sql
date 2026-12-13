-- One model call of a run, as its provider counted it: a figure the provider did not report is NULL, and a cost only when the whole
-- charge is known. A call outlives its run, bot and routine, so usage still adds up after they are deleted; it goes with its space and
-- its person.
CREATE TABLE run_usage (
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  organization_id UUID NOT NULL,
  space_id UUID NOT NULL,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  bot_id UUID NOT NULL,
  run_id UUID NOT NULL,
  routine_id UUID,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  input_tokens BIGINT CHECK (input_tokens >= 0),
  output_tokens BIGINT CHECK (output_tokens >= 0),
  total_tokens BIGINT CHECK (total_tokens >= 0),
  cached_tokens BIGINT CHECK (cached_tokens >= 0),
  cost_usd DOUBLE PRECISION CHECK (cost_usd >= 0),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  FOREIGN KEY (space_id, organization_id) REFERENCES spaces (id, organization_id) ON DELETE CASCADE
);

CREATE INDEX run_usage_user_id_created_at ON run_usage (user_id, created_at);
