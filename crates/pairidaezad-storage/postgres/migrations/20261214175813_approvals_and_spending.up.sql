-- How much a person's bots ask before acting (rakazo `UserActionAutoReviewPreference` and `ActionAutoReviewPreference`): the account's
-- copy has no space; a space's own copy for one member names it. Without a row the copy is Auto.
CREATE TABLE approval_modes (
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  space_id UUID,
  mode TEXT NOT NULL CHECK (mode IN ('never', 'auto', 'ask')),
  UNIQUE NULLS NOT DISTINCT (user_id, space_id),
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE
);

-- A person's standing rules for what their bots may do (rakazo `UserActionApprovalRule` and `ActionApprovalRule`), in the account's
-- copy or a space's own. One rule per match: `match_key` is what a rule matches within its kind, the value lowercased, or a connection
-- tool's connection and path as they are.
CREATE TABLE approval_rules (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  space_id UUID,
  effect TEXT NOT NULL CHECK (effect IN ('always_allow', 'require_approval', 'deny')),
  match_kind TEXT NOT NULL CHECK (match_kind IN ('tool', 'connector', 'site', 'connection_tool')),
  match_value TEXT NOT NULL CHECK (match_value <> ''),
  match_key TEXT NOT NULL CHECK (match_key <> ''),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE NULLS NOT DISTINCT (user_id, space_id, match_kind, match_key),
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE
);

-- A space can replace a member's approvals with its own, as it can their models.
ALTER TABLE space_setting_overrides DROP CONSTRAINT space_setting_overrides_setting_check;
ALTER TABLE space_setting_overrides ADD CONSTRAINT space_setting_overrides_setting_check CHECK (setting IN ('models', 'confirmations'));

-- The most a person's bots may spend in a period, across every bot and space (rakazo `SpendingLimit`), in minor units. `starts_at` is
-- when a limit that never resets started counting.
CREATE TABLE spending_limits (
  user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
  amount BIGINT NOT NULL CHECK (amount > 0 AND amount <= 100000000),
  currency TEXT NOT NULL CHECK (currency IN ('usd', 'eur', 'gbp', 'ils')),
  period TEXT NOT NULL CHECK (period IN ('day', 'week', 'month', 'none')),
  starts_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A payment a person's bot made with their approval (rakazo `Payment`), in minor units. A released payment did not go through and no
-- longer counts. The bot's name shows while the bot is in a space the person belongs to.
CREATE TABLE payments (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  bot_id UUID NOT NULL,
  site TEXT NOT NULL CHECK (site <> ''),
  amount BIGINT NOT NULL CHECK (amount > 0),
  currency TEXT NOT NULL CHECK (currency <> ''),
  released_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX payments_counted ON payments (user_id, created_at DESC, id DESC) WHERE released_at IS NULL;
