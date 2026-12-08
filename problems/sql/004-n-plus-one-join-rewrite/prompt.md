# Eliminating Full Scans on Filtered Joins

The `events` table stores 25,000 audit events joined to `tenants`. Querying recent `error` events for a specific `tenant_id` currently triggers a full `SCAN events`.

1. Above `-- @QUERY`, add an index on `events` tailored for filtering `(tenant_id, severity, created_at)`.
2. Below `-- @QUERY`, write a `JOIN` query returning `tenants.slug`, `events.id`, and `events.created_at` for `tenant_id = 42` and `severity = 'error'`, ordered by `events.created_at DESC` (`LIMIT 10`).
