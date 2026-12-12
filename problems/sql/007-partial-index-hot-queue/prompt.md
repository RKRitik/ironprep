# Partial Index for Hot Job Queue Polling

The `jobs` table has 20,000 rows where 99% of jobs have `status = 'done'` and only ~1% have `status = 'pending'`.

Create a **partial index** named `idx_jobs_pending` above `-- @QUERY` so worker polling (`WHERE status = 'pending' ORDER BY priority DESC, id ASC LIMIT 5`) only indexes pending rows and avoids a temp B-tree sort.
