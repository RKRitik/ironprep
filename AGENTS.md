# IronPrep Agent Guide & Milestones

## 1. Core Architectural Constraints (STRICT AGENT RULES)

1. **Zero Web Stack:** Do NOT introduce TypeScript, React, Electron, Tauri, HTML/CSS, or WebViews. All UI rendering must use native **GPUI** and **`gpui-component`** (`gpui-kit`).
2. **Git-Native Problem Registry:** Do NOT use a database to store problems. Every problem lives in `./problems/<category>/<slug>/` as human-readable `.toml`, `.md`, `.sql`, and `.json` files so contributors can add content via standard Git Pull Requests without recompiling Rust.
3. **Strict User State Separation:** User code, SQL queries, MCQ progress, and saved whiteboard `.canvas.json` files must be written exclusively to `./user_workspace/` (which is `.gitignore`d). Never mutate files inside `./problems/`.
4. **Decoupled Core & UI:** Keep execution, grading, file watching, and TOML parsing inside `crates/prep-core` with zero GPUI dependencies. `crates/prep-app` owns GPUI rendering and calls `prep-core` asynchronously.
5. **External Editor Compatibility ("BYO-Editor"):** Every coding/SQL workspace file in `./user_workspace/` must be watched via the `notify` crate so users can edit solutions either inside the built-in GPUI code editor OR externally in Zed, Neovim, IntelliJ, or VS Code with instant auto-run on save.
6. **File Size & Modularity Cap:** Keep every Rust source file focused and under **400 lines** (aim for 150–350 lines). Split large views or engines into cohesive submodules (e.g., `views/sql/{mod.rs, table.rs, schema.rs, results.rs}`) instead of letting any file exceed 400 lines.

### Dependency Pinning Note

`gpui-component` (`0.12.x`) pins a specific `gpui` revision. Inspect `cargo tree -p gpui-component` or import `gpui` via `gpui-component`'s dependency tree so `crates/prep-app` and `gpui-component` share the exact same `gpui` crate instance without version mismatches.

---

## 2. Testing (Agents)

- **NEVER** write unit tests after you write code.
- Highly prefer **E2E tests** as the sole testing mechanism. Use them to verify complex features work. At the end of E2E tests, produce a verifiable and repeatable artifact.
- If you must test a system in isolation, **FIRST** write all the ways it could fail, **THEN** write the code.

---

## 2b. Releases & Problem-Only Changes

- **Problem changes must never trigger a binary release.** Installed apps receive new problems via problem-bank sync from `main`, independent of app versions.
- The structural guards already enforce this: the release workflow triggers only on `crates/**` (and root manifests), and release-please packages are scoped to `crates/prep-core` / `crates/prep-app` paths — `problems/**` belongs to no package.
- Keep commits separated so the guards can work: a commit that adds/changes problems must contain **only** `problems/**` files (use `feat(problems):` / `fix(problems):`). Never mix `problems/**` with `crates/**` in one commit.
- E2E tests verifying new problems go in a **separate** `test:` commit (non-releasing type), not bundled into the problems commit.

---

## 3. Phased Implementation Milestones (Agent Execution Plan)

Execute these milestones sequentially. Ensure `cargo check --workspace` and `cargo test --workspace` pass cleanly at the end of every milestone before starting the next.

> **Tip:** Start with **Milestone 1 + Milestone 2** in the first session to resolve the `gpui` / `gpui-component` Cargo dependency tree cleanly and render a live native window before writing the runners and canvas logic.

### Milestone 1: Workspace Bootstrap & `prep-core` Loader

- [x] Initialize Cargo workspace with `crates/prep-core` and `crates/prep-app`.
- [x] Implement `model.rs` and `loader.rs` to scan `./problems/` and parse `meta.toml`, `prompt.md`, `tests.json`, and `.canvas.json`.
- [x] Seed 1 sample problem per category (`001-two-sum`, `001-nobel-aggregates`, `002-composite-index-tuning`, `001-distributed-rate-limiter`) so every feature has real test fixtures immediately.
- [x] Write unit tests verifying problem discovery and schema validation.

### Milestone 2: GPUI App Shell, Problem Browser & Reading Links

- [x] Bootstrap GPUI window in `prep-app` using `gpui-component` theme and resizable 3-pane dock (`Sidebar` | `Prompt & Links` | `Active Workspace`).
- [x] Build searchable sidebar grouped by category (`DSA`, `SQL & Indexes`, `System Design`) with difficulty badges and completion checkmarks from `user_workspace/progress.json`.
- [x] Render `prompt.md` in the middle pane alongside clickable reference link badges wired to `cx.open_url(&link.url)`.

### Milestone 3: SQLZoo + Index Query Plan Engine & UI

- [x] Implement `runner_sql.rs` in `prep-core` with `rusqlite` in-memory setup, normalized result-set diffing, and `EXPLAIN QUERY PLAN` substring assertions.
- [x] Build `sql_pane.rs` featuring:
  - Collapsible database schema/table column inspector (`PRAGMA table_info`).
  - SQL code editor with `Cmd+Enter` to Run.
  - Bottom tabbed results view: **Your Output Table**, **Expected Diff**, and **EXPLAIN QUERY PLAN Tree + Execution Time**.
- [x] Wire `notify` watcher on `user_workspace/sql/<slug>/query.sql` + `"Open Folder in External Editor"` button.

### Milestone 4: JS & Java LeetCode Execution Engine & UI

- [x] Implement `runner_js.rs` (`boa_engine` + optional `node`) and `runner_java.rs` (`javac` + single-JVM batch `Harness.java`).
- [x] Build `dsa_pane.rs` with language switcher (`JavaScript` / `Java`), Tree-sitter highlighted editor, `"Reset to Starter"` button, and test case result tabs showing Input, Expected, Actual, Stdout, and runtime ms.
- [x] Wire `notify` watcher so saving `Solution.js` or `Solution.java` in an external IDE triggers live test execution inside the GPUI window.

### Milestone 5: System Design MCQs & GPUI 2D Architecture Whiteboard

- [ ] Build `mcq_view.rs`: interactive multiple-choice scaling cards with immediate Pass/Retry feedback and collapsible architectural trade-off explanations.
- [ ] Build `canvas.rs`: custom 120fps GPUI 2D infinite whiteboard supporting pan/zoom, draggable typed infra nodes, directed labeled edges, `Cmd+S` auto-serialization to `user_workspace/system-design/<slug>/design.canvas.json`, and a toggleable read-only tab for `reference.canvas.json`.

### Milestone 6: Problem Scaffolding CLI & Polish

- [ ] Add subcommand support (`cargo run -- new sql my-new-problem`) that scaffolds a compliant folder template under `./problems/` so you and open-source contributors can author new questions in seconds.
- [ ] Add global keyboard shortcuts (`Cmd+K` problem quick-switcher, `Cmd+Enter` run tests/query, `Cmd+S` save workspace/canvas).

### Milestone 7: Multi-PC User State Sync & Auto-Update

- [ ] Add sync foundations in `crates/prep-core/src/sync/`: stable device ID, file hashes, sync manifest, dirty-file queue, atomic writes, retry/backoff, and offline-safe state.
- [ ] Keep synced user state separate from the Git-native `./problems/` registry; sync only `user_workspace/` data.
- [ ] Merge `progress.json` by problem ID instead of whole-file last-write-wins: solved state, review count, solved timestamp, and last-reviewed timestamp must converge across devices.
- [ ] Add optimistic revision-based conflict detection for SQL, JavaScript, Java, and canvas files; preserve conflicts as recoverable copies under `user_workspace/sync/conflicts/`.
- [ ] Add an authenticated sync backend/client with encrypted transport, OS credential-store token handling, upload/download manifests, and account/device status.
- [ ] Add GPUI sync controls and states: sign in/out, sync now, last synced, offline, syncing, failure, retry, and conflict notifications.
- [ ] Add E2E tests that simulate two PCs editing progress and workspace files concurrently, including offline replay and conflict recovery.
- [ ] Harden problem-bank auto-update: check on startup and periodically, stage into `incoming/`, validate before activation, atomically swap `current/`, retain `previous/` for rollback, and never overwrite an external local `problems/` directory.
- [ ] Add application binary update flow from GitHub Releases: version check, user approval, SHA-256/signature verification, platform updater, restart install, rollback metadata, and preservation of `user_workspace/`.
- [ ] Add update preferences with problem-bank updates enabled by default and binary installation requiring explicit user approval by default.
