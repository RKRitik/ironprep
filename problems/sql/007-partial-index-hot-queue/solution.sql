CREATE INDEX idx_jobs_pending ON jobs (priority DESC, id ASC) WHERE status = 'pending';
-- @QUERY
SELECT id, priority, payload
FROM jobs
WHERE status = 'pending'
ORDER BY priority DESC, id ASC
LIMIT 5;
