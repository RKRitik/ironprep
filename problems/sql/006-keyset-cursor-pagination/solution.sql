CREATE INDEX idx_events_created_id ON events (created_at DESC, id DESC);
-- @QUERY
SELECT id, created_at, kind
FROM events
WHERE (created_at, id) < (19500, 19500)
ORDER BY created_at DESC, id DESC
LIMIT 5;
