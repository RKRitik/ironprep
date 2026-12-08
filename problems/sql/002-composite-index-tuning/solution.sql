CREATE INDEX idx_orders_cust_status_total ON orders (customer_id, status, total_cents);
-- @QUERY
SELECT total_cents
FROM orders
WHERE customer_id = 42 AND status = 'paid';
