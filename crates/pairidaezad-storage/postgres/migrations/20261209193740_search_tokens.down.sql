DROP INDEX messages_search_tokens;
ALTER TABLE messages DROP COLUMN analyzer_version, DROP COLUMN search_tokens;
