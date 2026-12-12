CREATE TABLE jobs (
    id INTEGER PRIMARY KEY,
    status TEXT NOT NULL,
    priority INTEGER NOT NULL,
    payload TEXT NOT NULL
);

WITH RECURSIVE cnt(x) AS (
    SELECT 1
    UNION ALL
    SELECT x + 1 FROM cnt WHERE x < 20000
)
INSERT INTO jobs (id, status, priority, payload)
SELECT
    x,
    CASE WHEN x % 100 = 0 THEN 'pending' ELSE 'done' END,
    x % 10,
    'job-' || x
FROM cnt;
