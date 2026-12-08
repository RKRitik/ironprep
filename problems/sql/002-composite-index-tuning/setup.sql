CREATE TABLE orders (
    id INTEGER PRIMARY KEY,
    customer_id INTEGER NOT NULL,
    status TEXT NOT NULL,
    total_cents INTEGER NOT NULL
);

WITH RECURSIVE cnt(x) AS (
    SELECT 1
    UNION ALL
    SELECT x + 1 FROM cnt WHERE x < 20000
)
INSERT INTO orders (id, customer_id, status, total_cents)
SELECT
    x,
    (x % 500) + 1,
    CASE WHEN x % 3 = 0 THEN 'paid' WHEN x % 3 = 1 THEN 'pending' ELSE 'refunded' END,
    (x * 17) % 10000
FROM cnt;
