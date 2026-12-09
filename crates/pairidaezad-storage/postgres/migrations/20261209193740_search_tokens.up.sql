-- A message's search tokens: the space keyring's beacons of every form of the words it says, which a query matches by overlap
-- without reading the sealed blocks. `analyzer_version` names the analyzer that computed them; NULL means not indexed yet, and a
-- row under another version is indexed again by the server's re-index job.
ALTER TABLE messages
  ADD COLUMN search_tokens BYTEA[] NOT NULL DEFAULT '{}',
  ADD COLUMN analyzer_version TEXT;

CREATE INDEX messages_search_tokens ON messages USING GIN (search_tokens);
