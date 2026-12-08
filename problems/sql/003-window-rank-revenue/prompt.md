# Top-N Per Department with Window Functions

Given the `employees` table (`id`, `name`, `department`, `salary`), return the **top 2 highest-paid salaries** per department (including ties via `DENSE_RANK()`).

## Output Columns

- `department`
- `name`
- `salary`
- `salary_rank`

Order results by `department ASC`, `salary DESC`, `name ASC`.
