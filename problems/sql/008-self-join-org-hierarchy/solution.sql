SELECT e.name AS employee, COALESCE(m.name, 'None') AS manager
FROM employees e
LEFT JOIN employees m ON e.manager_id = m.id
ORDER BY e.id ASC;
