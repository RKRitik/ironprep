# Keyset Cursor Pagination & Sort Elimination

The `events` table holds 20,000 rows. Fetch the next 5 events strictly before cursor `(created_at = 19500, id = 19500)` ordered by `created_at DESC, id DESC`.

Create an index above `-- @QUERY` so SQLite **searches** `events` using an index and **eliminates** `USE TEMP B-TREE FOR ORDER BY`.
