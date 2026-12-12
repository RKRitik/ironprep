# Self-Join: Org Chart & Manager Lookup

Given the `employees` table (`id`, `name`, `manager_id`), return each employee's name as `employee` and their manager's name as `manager`.

If an employee has no manager (`manager_id IS NULL`), return `'None'` for `manager`. Order by `e.id ASC`.
