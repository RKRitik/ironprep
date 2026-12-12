# Anti-Join: Customers With Zero Paid Orders

Return the `id` and `name` of every customer who has **no** `'paid'` orders (customers with only `'pending'` or `'refunded'` orders, or no orders at all, should be included).

Order the result by `c.id ASC`.
