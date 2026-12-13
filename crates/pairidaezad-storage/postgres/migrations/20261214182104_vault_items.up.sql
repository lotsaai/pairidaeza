-- A person's vault items (rakazo `VaultCredential`): the account's vault has no space; a space's own vault for one member names it.
-- `auth` is how the item authenticates, as the API spells it; `value` is the item's value sealed under the user's keyring for the
-- account's vault and the space's keyring for a space's. `all_bots` false limits the item to the bots in `vault_item_bots`.
CREATE TABLE vault_items (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  space_id UUID,
  name TEXT NOT NULL CHECK (name ~ '^[a-z][a-z0-9_-]{0,63}$'),
  origin TEXT NOT NULL,
  auth JSONB NOT NULL,
  title TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '',
  policy TEXT NOT NULL DEFAULT 'allow' CHECK (policy IN ('allow', 'ask', 'off')),
  all_bots BOOLEAN NOT NULL DEFAULT true,
  also_on TEXT[] NOT NULL DEFAULT '{}',
  value BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE NULLS NOT DISTINCT (user_id, space_id, name),
  FOREIGN KEY (space_id, user_id) REFERENCES space_members (space_id, user_id) ON DELETE CASCADE
);

-- The bots a limited item is chosen for (rakazo `VaultCredentialBot`).
CREATE TABLE vault_item_bots (
  item_id UUID NOT NULL REFERENCES vault_items (id) ON DELETE CASCADE,
  bot_id UUID NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
  PRIMARY KEY (item_id, bot_id)
);

-- A space can replace a member's vault with its own, as it can their models and approvals.
ALTER TABLE space_setting_overrides DROP CONSTRAINT space_setting_overrides_setting_check;
ALTER TABLE space_setting_overrides ADD CONSTRAINT space_setting_overrides_setting_check
  CHECK (setting IN ('models', 'confirmations', 'vault'));
