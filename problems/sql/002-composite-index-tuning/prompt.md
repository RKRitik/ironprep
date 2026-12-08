# Composite Index Column Ordering & Covering Indexes

The `orders` table contains 20,000 rows (enough to verify index selection cleanly).
Create a covering composite index so that querying `total_cents` by `customer_id` and `status` avoids scanning `orders` and uses a covering index.

Place your `CREATE INDEX` statement above `-- @QUERY` and your `SELECT` statement below `-- @QUERY`.
