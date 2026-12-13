DROP TABLE payments;
DROP TABLE spending_limits;
DELETE FROM space_setting_overrides WHERE setting = 'confirmations';
ALTER TABLE space_setting_overrides DROP CONSTRAINT space_setting_overrides_setting_check;
ALTER TABLE space_setting_overrides ADD CONSTRAINT space_setting_overrides_setting_check CHECK (setting IN ('models'));
DROP TABLE approval_rules;
DROP TABLE approval_modes;
