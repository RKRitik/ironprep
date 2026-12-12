CREATE TABLE events (
    id INTEGER PRIMARY KEY,
    created_at INTEGER NOT NULL,
    kind TEXT NOT NULL
);

WITH RECURSIVE cnt(x) AS (
    SELECT 1
    UNION ALL
    SELECT x + 1 FROM cnt WHERE x < 20000
)
INSERT INTO events (id, created_at, kind)
SELECT
    x,
    x,
    CASE WHEN x % 2 = 0 THEN 'click' ELSE 'view' END
FROM cnt;
