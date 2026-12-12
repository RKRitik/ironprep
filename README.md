# IronPrep — Native Rust All-in-One Backend Interview Platform

IronPrep is a native, GPU-accelerated desktop application written purely in **Rust + GPUI** for backend engineering interview preparation. It unifies **DSA (JavaScript & Java)**, **SQL & Database Index Tuning (SQLZoo-style + Query Plan Assertions)**, and **System Design (Scaling MCQs + Interactive 2D Architecture Whiteboard)** into a single binary backed entirely by Git-friendly flat files.

See also:
- [ARCHITECTURE.md](./ARCHITECTURE.md) — Data contracts, file schemas, execution sub-engines, and 2D whiteboard design.
- [AGENTS.md](./AGENTS.md) — Strict agent rules, dependency pinning guidance, and phased implementation milestones.

---

## Screenshots

> Add screenshots to `docs/screenshots/` and they will render here.

| Problem Browser & Workspace | SQL / DSA Workspace |
|---|---|
| ![IronPrep main workspace](docs/screenshots/workspace.png) | ![IronPrep SQL workspace](docs/screenshots/sql-workspace.png) |

---

## Where Things Are Stored (Single-EXE Friendly)

IronPrep works from a single executable — no repo checkout required.

| Data | Location |
|---|---|
| Progress, solution code, SQL, canvas, layout | `%LOCALAPPDATA%\IronPrep\user_workspace\` (platform data dir on Linux/macOS) |
| Built-in problem bank | Embedded in the binary, extracted to `%LOCALAPPDATA%\IronPrep\bundled-problems\<version>\` on first run |
| GitHub-synced problem bank | `%LOCALAPPDATA%\IronPrep\synced-problems\` (used automatically when present) |
| Local problem override | `IRONPREP_HOME\problems\` or a `problems/` folder next to the executable / cwd |

Resolution order: **local override → GitHub-synced pack → bundled pack**.

Click **Sync problems** in the sidebar to pull the latest `problems/` folder from the public GitHub repo without rebuilding the exe. User state always stays under the app-data `user_workspace/`, except in portable mode (if a `user_workspace/` folder exists next to the exe or cwd it is used instead).

---

## Workspace & Directory Layout

```text
ironprep/
├── Cargo.toml                      # Cargo workspace root
├── README.md
├── ARCHITECTURE.md
├── AGENTS.md
├── .gitignore                      # Ignores /target and /user_workspace
├── crates/
│   ├── prep-core/                  # Pure Rust engine (NO UI dependencies)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── model.rs            # Serde structs for meta.toml, tests, MCQs, Diagram JSON
│   │       ├── loader.rs           # Scans ./problems/* and builds in-memory index
│   │       ├── workspace.rs        # Manages ./user_workspace/* + `notify` file watcher
│   │       ├── runner_js.rs        # Embedded `boa_engine` + optional local `node` runner
│   │       ├── runner_java.rs      # `javac` compiler + single-JVM batch test harness
│   │       └── runner_sql.rs       # In-memory `rusqlite` diff grader + EXPLAIN QUERY PLAN analyzer
│   └── prep-app/                   # Native GPUI desktop application
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs             # GPUI Application bootstrap & global keybindings
│           ├── state.rs            # AppState entity, active problem, async task dispatch
│           └── views/
│               ├── shell.rs        # 3-pane resizable dock layout (Sidebar | Prompt | Workspace)
│               ├── sidebar.rs      # Searchable problem tree + category/difficulty filters
│               ├── prompt_pane.rs  # Markdown viewer + clickable `cx.open_url` reading chips
│               ├── dsa_pane.rs     # JS/Java code editor + test case tabs + latency/stdout panel
│               ├── sql_pane.rs     # Schema inspector + SQL editor + Result Diff Table + Plan tree
│               └── sysdesign/
│                   ├── mod.rs      # Split view: MCQ Quiz Cards + Architecture Whiteboard
│                   ├── mcq_view.rs # Interactive radio cards with instant trade-off explanations
│                   └── canvas.rs   # Custom GPUI 2D pan/zoom node-and-edge sketchboard
├── problems/                       # Community-contributed static problem bank
│   ├── dsa/
│   │   └── 001-two-sum/
│   │       ├── meta.toml
│   │       ├── prompt.md
│   │       ├── starter.js
│   │       ├── starter.java
│   │       └── tests.json
│   ├── sql/
│   │   ├── 001-nobel-aggregates/
│   │   │   ├── meta.toml
│   │   │   ├── prompt.md
│   │   │   ├── setup.sql           # DDL + seed rows (or recursive CTE bulk generator)
│   │   │   └── solution.sql        # Reference query used for automatic result-set diffing
│   │   └── 002-composite-index-tuning/
│   │       ├── meta.toml           # Includes [sql_config] assertions for EXPLAIN QUERY PLAN
│   │       ├── prompt.md
│   │       ├── setup.sql           # Generates 200k+ rows via recursive CTE in <100ms
│   │       └── solution.sql
│   └── system-design/
│       └── 001-distributed-rate-limiter/
│           ├── meta.toml           # Includes [[links]] and [[mcqs]]
│           ├── prompt.md
│           ├── starter.canvas.json
│           └── reference.canvas.json
└── user_workspace/                 # Git-ignored local user saves & scratchpad
    ├── progress.json               # Solved status, MCQ scores, timestamps
    ├── dsa/001-two-sum/
    │   ├── Solution.js
    │   └── Solution.java
    ├── sql/002-composite-index-tuning/
    │   └── query.sql
    └── system-design/001-distributed-rate-limiter/
        └── design.canvas.json
```

---

## Recommended Dependencies (`Cargo.toml` Reference)

> **Version Pinning Note:** `gpui-component` (`0.12.x`) pins a specific `gpui` revision. Inspect `cargo tree -p gpui-component` or import `gpui` via `gpui-component`'s dependency tree so both share the exact same `gpui` crate instance.

- **UI Layer (`crates/prep-app`):**
  - `gpui-component = "0.12"` (provides split panes, virtualized tables, tabs, buttons, markdown, and code inputs with Tree-sitter highlighting)
  - `gpui` (matched to `gpui-component`'s dependency version)
- **Core Engine (`crates/prep-core`):**
  - `tokio = { version = "1", features = ["full"] }` (async process spawning & timers)
  - `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `toml = "0.8"`
  - `rusqlite = { version = "0.43", features = ["bundled"] }` (compiles SQLite directly into binary; zero external DB setup)
  - `boa_engine = "0.22"` (pure-Rust embedded ECMAScript engine for zero-dependency JS execution, with fallback option to system `node`)
  - `notify = "7"` (cross-platform filesystem watcher for BYO-editor auto-run on save)
  - `anyhow = "1"`, `thiserror = "2"`, `tempfile = "3"`

---

## Roadmap Summary

1. **Milestone 1:** Workspace Bootstrap & `prep-core` Loader
2. **Milestone 2:** GPUI App Shell, Problem Browser & Reading Links
3. **Milestone 3:** SQLZoo + Index Query Plan Engine & UI
4. **Milestone 4:** JS & Java LeetCode Execution Engine & UI
5. **Milestone 5:** System Design MCQs & GPUI 2D Architecture Whiteboard
6. **Milestone 6:** Problem Scaffolding CLI & Polish

See [AGENTS.md](./AGENTS.md) for detailed milestone checklists.
