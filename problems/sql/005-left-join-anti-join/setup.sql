CREATE TABLE customers (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);

CREATE TABLE orders (
    id INTEGER PRIMARY KEY,
    customer_id INTEGER NOT NULL,
    status TEXT NOT NULL,
    total_cents INTEGER NOT NULL
);

INSERT INTO customers (id, name) VALUES
    (1, 'Alice'),
    (2, 'Bob'),
    (3, 'Charlie'),
    (4, 'Diana');

INSERT INTO orders (id, customer_id, status, total_cents) VALUES
    (10, 1, 'paid', 4500),
    (11, 2, 'pending', 1200),
    (12, 2, 'refunded', 3000),
    (13, 4, 'paid', 9900);
