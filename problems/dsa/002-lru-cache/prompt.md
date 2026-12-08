# LRU Cache

Design a data structure that follows the constraints of a **Least Recently Used (LRU) cache** in `O(1)` average time complexity for both `get` and `put`.

- `get(key)`: Return the value of `key` if it exists in the cache, otherwise return `-1`.
- `put(key, value)`: Update the value of `key` if present; otherwise insert `(key, value)`. If inserting exceeds `capacity`, evict the least recently used key first.

## Harness Input

`runLruOps(capacity, ops, args)` executes a sequence of `"get"` and `"put"` operations and returns an array of outputs (`-1` or value for `get`, `null` / `-999` placeholder or `int[]` per test spec).
