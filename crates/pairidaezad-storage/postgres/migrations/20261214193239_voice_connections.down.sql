ALTER TABLE user_preferences DROP COLUMN call_auto_language;
DELETE FROM space_setting_overrides WHERE setting = 'voice';
ALTER TABLE space_setting_overrides DROP CONSTRAINT space_setting_overrides_setting_check;
ALTER TABLE space_setting_overrides ADD CONSTRAINT space_setting_overrides_setting_check
  CHECK (setting IN ('models', 'confirmations', 'vault'));
DROP TABLE voice_preferences;
DROP TABLE voice_connections;
