CREATE INDEX idx_events_tenant_severity_created
ON events (tenant_id, severity, created_at DESC);

-- @QUERY
SELECT t.slug, e.id, e.created_at
FROM events e
JOIN tenants t ON t.id = e.tenant_id
WHERE e.tenant_id = 42 AND e.severity = 'error'
ORDER BY e.created_at DESC
LIMIT 10;
