CREATE TABLE tenants (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL
);

CREATE TABLE events (
    id INTEGER PRIMARY KEY,
    tenant_id INTEGER NOT NULL,
    severity TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

WITH RECURSIVE seq(n) AS (
    SELECT 1
    UNION ALL
    SELECT n + 1 FROM seq WHERE n < 100
)
INSERT INTO tenants (id, slug)
SELECT n, 'tenant-' || n FROM seq;

WITH RECURSIVE seq(n) AS (
    SELECT 1
    UNION ALL
    SELECT n + 1 FROM seq WHERE n < 25000
)
INSERT INTO events (id, tenant_id, severity, created_at)
SELECT
    n,
    (n % 100) + 1,
    CASE WHEN (n / 100) % 4 = 0 THEN 'error' ELSE 'info' END,
    1700000000 + n
FROM seq;
