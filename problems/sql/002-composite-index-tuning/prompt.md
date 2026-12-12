# Composite Index Column Ordering & Covering Indexes

The `orders` table contains 20,000 rows (enough to verify index selection cleanly).

The slow application query fetches the order totals for one specific customer, restricted to one order status:

```sql
SELECT total_cents
FROM orders
WHERE customer_id = 42 AND status = 'paid';
```

Create a covering composite index so that this exact query avoids scanning `orders` and is satisfied directly from the index (a *covering index*).

Column-ordering rules for a composite B-tree index:
- Equality-filtered columns go first.
- The selected column (`total_cents`) goes last, so the query can be answered from the index alone.

Place your `CREATE INDEX` statement above `-- @QUERY` and your `SELECT` statement below `-- @QUERY`.