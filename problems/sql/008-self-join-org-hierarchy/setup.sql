CREATE TABLE employees (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    manager_id INTEGER
);

INSERT INTO employees (id, name, manager_id) VALUES
    (1, 'Ada', NULL),
    (2, 'Grace', 1),
    (3, 'Linus', 1),
    (4, 'Barbara', 2),
    (5, 'Ken', 2);
