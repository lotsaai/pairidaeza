DELETE FROM space_setting_overrides WHERE setting = 'vault';
ALTER TABLE space_setting_overrides DROP CONSTRAINT space_setting_overrides_setting_check;
ALTER TABLE space_setting_overrides ADD CONSTRAINT space_setting_overrides_setting_check CHECK (setting IN ('models', 'confirmations'));
DROP TABLE vault_item_bots;
DROP TABLE vault_items;
