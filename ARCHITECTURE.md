# IronPrep Architecture

This document defines the data contracts, file schemas, execution sub-engines (`crates/prep-core`), and custom GPUI 2D whiteboard (`crates/prep-app`) for IronPrep.

---

## 1. Crate Boundaries

- **`crates/prep-core`:** Pure Rust engine with **zero GPUI or UI dependencies**. Owns TOML/JSON/Markdown problem loading, `./user_workspace/` file management and `notify` watching, and execution/grading for JS, Java, and SQL.
- **`crates/prep-app`:** Native GPUI + `gpui-component` desktop application. Owns windowing, 3-pane dock layout, editors, diff tables, MCQ cards, 2D canvas rendering, and dispatches work to `prep-core` asynchronously.

---

## 2. Data Contracts & File Schemas

### 2.1 Universal `meta.toml` Schema

Every problem folder under `./problems/<category>/<slug>/` MUST contain a `meta.toml`:

```toml
id = "sql-002"
title = "Composite Index Column Ordering & Covering Indexes"
category = "sql" # Enum: "dsa" | "sql" | "system-design"
difficulty = "medium" # Enum: "easy" | "medium" | "hard"
tags = ["b-tree", "indexing", "query-planner"]

# Clickable in-app deep-dive links (opened via OS browser using GPUI open_url)
[[links]]
title = "Use The Index, Luke — Concatenated Indexes"
url = "https://use-the-index-luke.com/sql/where-clause/the-equals-operator/concatenated-keys"

[[links]]
title = "SQLite Query Planner & Covering Indexes"
url = "https://www.sqlite.org/queryplanner.html"

# --- Category-Specific Optional Blocks ---

[dsa_config]
entry_function = "twoSum"
java_method_signature = "public int[] twoSum(int[] nums, int target)"
timeout_ms = 2000

[sql_config]
check_column_names = true
check_row_order = false              # Sort both user and reference rows before diffing unless ORDER BY is tested
allow_ddl = true                     # True for index creation challenges (user writes CREATE INDEX + SELECT)
target_query_marker = "-- @QUERY"    # Separates user's CREATE INDEX statements from the benchmarked SELECT
require_plan_substrings = ["SEARCH", "USING COVERING INDEX"]
forbid_plan_substrings = ["SCAN orders"]
max_execution_ms = 25

# Used primarily in system-design (optional in SQL/DSA for concept checks)
[[mcqs]]
id = "q1"
question = "At 100,000 requests/sec across 40 API gateway nodes, why does naive per-node in-memory rate limiting fail, and how is Redis hotspot contention avoided?"
options = [
  "Use sticky sessions at DNS level so users always hit one gateway node",
  "Execute atomic Lua token-bucket scripts in Redis Cluster sharded by user/API key, optionally batching local quota leases for ultra-hot keys",
  "Store counters in Postgres Serializable transactions with row-level SELECT FOR UPDATE"
]
answer_index = 1
explanation = "DNS sticky sessions do not guarantee even distribution or strict limits behind NATs, and Postgres row locks serialize throughput. Atomic Redis Lua scripts avoid race conditions while hash-slot sharding distributes load."
```

### 2.2 DSA `tests.json` Schema

```json
[
  {
    "name": "Basic pair match",
    "args": [[2, 7, 11, 15], 9],
    "expected": [0, 1]
  },
  {
    "name": "Duplicate values",
    "args": [[3, 3], 6],
    "expected": [0, 1]
  }
]
```

### 2.3 System Design Whiteboard Schema (`*.canvas.json`)

```json
{
  "version": 1,
  "viewport": { "pan_x": 0.0, "pan_y": 0.0, "zoom": 1.0 },
  "nodes": [
    {
      "id": "n1",
      "kind": "LoadBalancer",
      "label": "L7 API Gateway",
      "x": 120.0,
      "y": 200.0,
      "width": 160.0,
      "height": 72.0,
      "notes": "Terminates TLS, runs local token cache"
    },
    {
      "id": "n2",
      "kind": "Cache",
      "label": "Redis Cluster",
      "x": 420.0,
      "y": 200.0,
      "width": 160.0,
      "height": 72.0,
      "notes": "Atomic Lua sliding window"
    }
  ],
  "edges": [
    {
      "id": "e1",
      "from_node": "n1",
      "to_node": "n2",
      "label": "EVALSHA (p99 < 2ms)",
      "style": "solid"
    }
  ]
}
```

Supported `ArchNodeKind` variants (each rendered with a distinct color accent & geometric badge in GPUI):
`Client`, `CDN`, `LoadBalancer`, `Service`, `SQLDatabase`, `NoSQLDatabase`, `Cache`, `Queue`, `ObjectStorage`, `TextNote`.

---

## 3. Execution Sub-Engines (`crates/prep-core`)

### 3.1 JavaScript Runner (`runner_js.rs`)

- **Primary Mode (Zero-Install):** Execute user JS + generated JSON test harness inside **`boa_engine::Context`**. Loop over all test cases in a single context, serializing outputs via `JSON.stringify` back to Rust `serde_json::Value` for structural comparison and per-case microsecond timing.
- **Fallback Mode (Node.js):** If `node` is detected on `PATH` and selected in settings, spawn `node` via `tokio::process::Command` with a temporary wrapper script feeding `tests.json` over `stdin` and reading structured JSON test results over `stdout`, guarded by `tokio::time::timeout`.

### 3.2 Java Runner (`runner_java.rs`)

- **Single-JVM Batch Execution (Critical for Speed):** Never spawn a separate `java` process per test case (avoids 500ms+ JVM cold starts per test).
- **Workflow:**
  1. Copy user's `Solution.java` into an ephemeral `tempfile::TempDir`.
  2. Auto-generate `Harness.java` in the same temp dir. `Harness.java` parses `tests.json` (or generated literal invocations via reflection on `entry_function`), runs each test inside `System.nanoTime()`, catches exceptions per test case, and prints a single JSON result array to `stdout`.
  3. Run `javac Solution.java Harness.java` once; capture and parse compiler errors with line numbers if compilation fails.
  4. Run `java -Xmx256m Harness` once with `tokio::time::timeout(timeout_ms)`.

### 3.3 SQL & Index Internals Grader (`runner_sql.rs`)

- **Ephemeral In-Memory Engine:** Every run creates a fresh `rusqlite::Connection::open_in_memory()` and executes `setup.sql`. Using SQLite `WITH RECURSIVE cnt(x) AS (...)` in `setup.sql` generates 200,000+ rows for index benchmarks in ~40–80ms with zero huge files stored in Git.
- **Two-Stage Grading Pipeline:**
  1. **Result-Set Diffing (SQLZoo Mode):**
     - Open two isolated in-memory connections (`conn_user` and `conn_ref`).
     - Execute user SQL (including any `CREATE INDEX` statements if `allow_ddl = true`) on `conn_user` and `solution.sql` on `conn_ref`.
     - Convert every cell (`Null`, `Integer`, `Real`, `Text`, `Blob`) into a normalized `SqlCell` enum (rounding floats to 4 decimal places).
     - If `check_row_order == false`, sort both `Vec<Vec<SqlCell>>` deterministically before diffing. Return exact missing/extra rows for the GPUI diff table.
  2. **Query Plan & Index Verification (Internals Mode):**
     - Run `EXPLAIN QUERY PLAN <user_select_query>` on `conn_user`.
     - Collect the `detail` column strings from SQLite's query planner tree.
     - Assert all `require_plan_substrings` match (e.g., `USING COVERING INDEX`) and no `forbid_plan_substrings` appear (e.g., `SCAN`). Return the full visual query plan tree and elapsed execution time to the UI.

---

## 4. Custom GPUI System Design Whiteboard (`views/sysdesign/canvas.rs`)

Implement as a Stateful GPUI `View` wrapping an interactive `canvas(...)` element:

- **Coordinate Transform:** Maintain `pan: Point<Pixels>` and `zoom: f32` (`0.25..=3.0`). Convert screen mouse events via `world_pos = (screen_pos - canvas_origin - pan) / zoom`.
- **Interactions:**
  - **Toolbar Palette:** Top floating bar to spawn node primitives (`Service`, `DB`, `Redis`, `Kafka`, `LB`, `CDN`, `Note`), toggle `Connect Edge` tool, `Save (Cmd+S)`, and toggle `View Reference Architecture` overlay.
  - **Pan & Zoom:** Middle-mouse drag or `Space + Left Drag` pans; scroll wheel zooms toward cursor anchor.
  - **Node Drag & Inline Rename:** Left-click selects/drags node (with optional 16px grid snapping); double-click focuses an inline GPUI `Input` to edit the node or edge label.
  - **Edge Routing:** Clicking an output port on Node A and dragging to Node B creates a directed `ArchEdge` rendered via `gpui::PathBuilder` cubic Bezier or orthogonal segments with an arrowhead polygon at the target boundary.
