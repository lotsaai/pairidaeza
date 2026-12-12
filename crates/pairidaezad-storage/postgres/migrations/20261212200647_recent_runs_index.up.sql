-- Activity's settled runs of a space, latest settled first (ListRecentSpaceRuns).
CREATE INDEX runs_space_id_completed_at ON runs (space_id, completed_at DESC)
WHERE status IN ('completed', 'failed', 'cancelled');
