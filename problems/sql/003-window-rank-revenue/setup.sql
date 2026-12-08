CREATE TABLE employees (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    department TEXT NOT NULL,
    salary INTEGER NOT NULL
);

INSERT INTO employees (id, name, department, salary) VALUES
    (1, 'Alice', 'Platform', 195000),
    (2, 'Bob', 'Platform', 180000),
    (3, 'Charlie', 'Platform', 180000),
    (4, 'Diana', 'Platform', 155000),
    (5, 'Evan', 'Data', 175000),
    (6, 'Fiona', 'Data', 160000),
    (7, 'Grace', 'Data', 140000);
