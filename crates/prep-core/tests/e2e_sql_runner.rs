use prep_core::loader::ProblemRegistry;
use prep_core::model::{Category, ProblemContent};
use prep_core::runner_sql::{PlanAssertionKind, SqlCell, inspect_schema, run_sql_problem};
use prep_core::workspace::{UserWorkspace, WorkspaceWatcher};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tempfile::TempDir;

fn repo_problems_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("problems")
}

fn load_sql_problem(id: &str) -> prep_core::model::ProblemBundle {
    let problems = ProblemRegistry::with_defaults()
        .load_all(&repo_problems_dir())
        .into_result()
        .unwrap();
    problems
        .into_iter()
        .find(|p| p.meta.id == id && p.meta.category == Category::Sql)
        .unwrap_or_else(|| panic!("missing SQL problem {id}"))
}

// ============================================================================
// FAILURE-FIRST TESTS: All the ways SQL execution, diffing, and plans fail
// ============================================================================

#[test]
fn inspect_schema_fails_cleanly_on_invalid_setup_sql() {
    let err = inspect_schema("CREATE TABLE broken (id INTEGER").unwrap_err();
    assert!(
        err.to_string().contains("SQL") || !err.to_string().is_empty(),
        "expected structured error on bad DDL, got: {err:?}"
    );
}

#[test]
fn sql_runner_fails_cleanly_on_empty_or_syntax_error_query() {
    let problem = load_sql_problem("sql-001");

    let empty_report = run_sql_problem(&problem, "   \n -- only comment\n");
    assert!(!empty_report.passed);
    assert!(
        empty_report.error.is_some(),
        "empty query must report structured error"
    );

    let syntax_report = run_sql_problem(&problem, "SELECT * FORM nobel;");
    assert!(!syntax_report.passed);
    let err = syntax_report.error.as_deref().unwrap_or("");
    assert!(
        err.to_lowercase().contains("syntax") || err.to_lowercase().contains("near"),
        "expected SQLite syntax error message, got: {err}"
    );
}

#[test]
fn sql_runner_fails_when_ddl_marker_is_missing_on_allow_ddl_problem() {
    let problem = load_sql_problem("sql-002");
    let no_marker_sql =
        "SELECT total_cents FROM orders WHERE customer_id = 42 AND status = 'paid';";
    let report = run_sql_problem(&problem, no_marker_sql);

    assert!(!report.passed);
    let err = report.error.as_deref().unwrap_or("");
    assert!(
        err.contains("-- @QUERY"),
        "expected missing target_query_marker error, got: {err}"
    );
}

#[test]
fn sql_runner_detects_missing_and_extra_rows_and_column_mismatch() {
    let problem = load_sql_problem("sql-001");

    // Wrong column alias + restrictive WHERE filter (produces missing rows)
    let wrong_sql =
        "SELECT subject AS topic, COUNT(*) AS n FROM nobel WHERE yr = 1960 GROUP BY subject;";
    let report = run_sql_problem(&problem, wrong_sql);

    assert!(!report.passed);
    assert!(report.error.is_none());
    assert!(!report.diff.columns_match);
    assert!(
        !report.diff.extra_rows.is_empty() || !report.diff.missing_rows.is_empty(),
        "expected row diff when WHERE yr = 1960 filters out rows"
    );
}

#[test]
fn sql_runner_enforces_row_order_when_configured() {
    let problem = load_sql_problem("sql-001");
    // Reverse ORDER BY so the multiset of rows matches, but ordering differs
    let reversed_sql = r#"
        SELECT subject, COUNT(*) AS prize_count
        FROM nobel
        GROUP BY subject
        ORDER BY prize_count ASC, subject DESC;
    "#;
    let report = run_sql_problem(&problem, reversed_sql);

    assert!(!report.passed);
    assert!(report.diff.columns_match);
    assert!(report.diff.missing_rows.is_empty());
    assert!(report.diff.extra_rows.is_empty());
    assert!(
        !report.diff.row_order_matches,
        "expected row_order_matches = false when check_row_order = true"
    );
}

#[test]
fn sql_runner_fails_query_plan_check_when_covering_index_is_missing() {
    let problem = load_sql_problem("sql-002");
    // Correct SELECT rows, but NO CREATE INDEX above -- @QUERY -> full table SCAN orders!
    let unindexed_sql = r#"
        -- No index created!
        -- @QUERY
        SELECT total_cents
        FROM orders
        WHERE customer_id = 42 AND status = 'paid';
    "#;
    let report = run_sql_problem(&problem, unindexed_sql);

    assert!(
        !report.passed,
        "must fail when EXPLAIN QUERY PLAN contains SCAN orders and lacks USING COVERING INDEX"
    );
    assert!(report.error.is_none());
    assert!(report.diff.columns_match);
    assert!(report.diff.missing_rows.is_empty());
    assert!(report.diff.extra_rows.is_empty());
    assert!(
        report
            .plan_assertions
            .iter()
            .any(|a| a.kind == PlanAssertionKind::ForbidSubstring && !a.passed),
        "expected forbid_plan_substrings ('SCAN orders') to fail: {:?}",
        report.plan_assertions
    );
    assert!(
        report
            .plan_assertions
            .iter()
            .any(|a| a.kind == PlanAssertionKind::RequireSubstring && !a.passed),
        "expected require_plan_substrings ('USING COVERING INDEX') to fail: {:?}",
        report.plan_assertions
    );
}

#[test]
fn sql_cell_normalizes_floating_point_rounding() {
    assert_eq!(SqlCell::from_real(12.34567), SqlCell::from_real(12.3457));
    assert_eq!(SqlCell::from_real(-0.0), SqlCell::from_real(0.0));
}

// ============================================================================
// E2E TESTS: Schema inspection, reference SQL solutions, notify watcher
// ============================================================================

#[test]
fn e2e_sql_runner_passes_all_seed_problems_and_emits_artifact() {
    let sql_ids = ["sql-001", "sql-002", "sql-003", "sql-004"];
    let mut reports_summary = Vec::new();

    for id in sql_ids {
        let bundle = load_sql_problem(id);
        let (setup_sql, solution_sql) = match &bundle.content {
            ProblemContent::Sql {
                setup_sql,
                solution_sql,
            } => (setup_sql, solution_sql),
            _ => unreachable!(),
        };

        let schema = inspect_schema(setup_sql).expect("schema inspection should succeed");
        assert!(
            !schema.is_empty(),
            "expected at least one table in schema for {id}"
        );

        let report = run_sql_problem(&bundle, solution_sql);
        assert!(
            report.passed,
            "reference solution for {id} failed: error={:?}, diff={:?}, plan={:?}, assertions={:?}",
            report.error, report.diff, report.plan_nodes, report.plan_assertions
        );

        reports_summary.push(serde_json::json!({
            "id": id,
            "tables": schema.iter().map(|t| &t.name).collect::<Vec<_>>(),
            "row_count": report.user_rows.len(),
            "execution_ms": report.execution_ms,
            "plan_nodes": report.plan_nodes.iter().map(|n| &n.detail).collect::<Vec<_>>(),
            "passed": report.passed,
        }));
    }

    // E2E verify notify watcher picks up external query.sql save and triggers passing run
    let tmp = TempDir::new().unwrap();
    let ws = UserWorkspace::new(tmp.path()).unwrap();
    let bundle = load_sql_problem("sql-002");
    let problem_ws = ws.ensure_starter_files(&bundle).unwrap();
    let query_path = problem_ws.join("query.sql");
    assert!(query_path.exists());

    let watcher = WorkspaceWatcher::watch(&problem_ws).unwrap();
    let solution_sql = match &bundle.content {
        ProblemContent::Sql { solution_sql, .. } => solution_sql.clone(),
        _ => unreachable!(),
    };
    fs::write(&query_path, &solution_sql).unwrap();

    let changed = watcher
        .recv_timeout(Duration::from_secs(3))
        .expect("notify watcher must detect external write to query.sql");
    assert_eq!(
        changed.file_name().and_then(|n| n.to_str()),
        Some("query.sql")
    );

    let disk_sql = fs::read_to_string(&query_path).unwrap();
    let live_report = run_sql_problem(&bundle, &disk_sql);
    assert!(live_report.passed);

    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_sql_runner_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let artifact = serde_json::json!({
        "status": "PASS",
        "problems": reports_summary,
        "watcher_detected_file": changed.file_name().and_then(|n| n.to_str()),
        "live_run_passed": live_report.passed,
    });
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&artifact).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}

// ============================================================================
// E2E: MySQL `SHOW INDEX FROM t` auto-translates to SQLite PRAGMA index_list(t)
// ============================================================================

fn report_user_rows_contain(report: &prep_core::runner_sql::SqlRunReport, needle: &str) -> bool {
    report.user_rows.iter().any(|row| {
        row.iter()
            .any(|cell| matches!(cell, SqlCell::Text(t) if t == needle))
    })
}

#[test]
fn e2e_show_index_from_auto_translates_to_pragma_index_list() {
    let problem = load_sql_problem("sql-002");
    let ddl = "CREATE INDEX idx_orders_cust_status_total ON orders (customer_id, status, total_cents);\n-- @QUERY\n";

    // Canonical MySQL form, with the index created above the marker.
    let report = run_sql_problem(&problem, &format!("{ddl}SHOW INDEX FROM orders;"));
    assert!(
        report.error.is_none(),
        "SHOW INDEX must run via PRAGMA translation, got: {:?}",
        report.error
    );
    assert!(
        report.user_columns.iter().any(|c| c == "name"),
        "PRAGMA index_list columns expected, got: {:?}",
        report.user_columns
    );
    assert!(
        report_user_rows_contain(&report, "idx_orders_cust_status_total"),
        "created index must appear in translated SHOW INDEX output: {:?}",
        report.user_rows
    );
    // An inspection is not a gradable answer: it must not silently "pass".
    assert!(
        !report.passed,
        "SHOW INDEX inspection must not pass against the SELECT expected output"
    );

    // Casing, plural, quoting, and schema-qualified variants translate too.
    for variant in [
        "show indexes from `orders`;",
        "SHOW INDEX FROM \"orders\";",
        "Show Index From main.orders;",
        "show index from [orders]",
    ] {
        let variant_report = run_sql_problem(&problem, &format!("{ddl}{variant}"));
        assert!(
            variant_report.error.is_none(),
            "variant {variant:?} must translate, got: {:?}",
            variant_report.error
        );
        assert!(
            report_user_rows_contain(&variant_report, "idx_orders_cust_status_total"),
            "variant {variant:?} must list the created index: {:?}",
            variant_report.user_rows
        );
    }

    // Works on non-DDL problems too (pragma is a read-only inspection).
    let nobel = load_sql_problem("sql-001");
    let pragma_report = run_sql_problem(&nobel, "SHOW INDEX FROM nobel;");
    assert!(
        pragma_report.error.is_none(),
        "SHOW INDEX on a no-DDL problem must not be rejected, got: {:?}",
        pragma_report.error
    );
    assert!(pragma_report.user_columns.iter().any(|c| c == "name"));

    // Malformed / compound SHOW statements stay untranslated and fail cleanly.
    for bad in [
        "SHOW INDEX FROM;",
        "SHOW INDEX FROM orders WHERE Key_name = 'idx';",
        "SHOW TABLES;",
    ] {
        let bad_report = run_sql_problem(&problem, &format!("{ddl}{bad}"));
        assert!(!bad_report.passed, "{bad:?} must not pass");
        let err = bad_report.error.as_deref().unwrap_or("");
        assert!(
            err.to_lowercase().contains("near") || err.to_lowercase().contains("syntax"),
            "{bad:?} must surface the SQLite syntax error, got: {err}"
        );
    }

    // Otherwise unchanged: the reference SELECT solution still passes.
    let (_, solution_sql) = match &problem.content {
        ProblemContent::Sql {
            setup_sql: _,
            solution_sql,
        } => ((), solution_sql.clone()),
        _ => unreachable!(),
    };
    let reference_report = run_sql_problem(&problem, &solution_sql);
    assert!(
        reference_report.passed,
        "non-SHOW queries must be unaffected: {:?}",
        reference_report.error
    );

    // Verifiable artifact, mirroring e2e_sql_runner_passes_all_seed_problems.
    let artifact = serde_json::json!({
        "status": "PASS",
        "translated": "SHOW INDEX FROM orders -> PRAGMA index_list(\"orders\")",
        "index_listed": true,
        "malformed_show_index_rejected": true,
        "reference_solution_still_passes": reference_report.passed,
    });
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_show_index_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&artifact).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}

// ============================================================================
// E2E: user-typed `EXPLAIN [QUERY PLAN|ANALYZE]` is stripped; the runner's
// own EXPLAIN QUERY PLAN then grades and plan-checks the underlying SELECT.
// ============================================================================

#[test]
fn e2e_explain_prefix_is_stripped_and_underlying_query_is_graded() {
    let problem = load_sql_problem("sql-002");
    let ddl = "CREATE INDEX idx_orders_cust_status_total ON orders (customer_id, status, total_cents);\n-- @QUERY\n";
    let select = "SELECT total_cents FROM orders WHERE customer_id = 42 AND status = 'paid';";

    // Canonical forms a user would type to inspect the plan.
    for prefix in [
        "EXPLAIN",
        "explain query plan",
        "EXPLAIN ANALYZE",
        "-- check plan\nEXPLAIN",
    ] {
        let report = run_sql_problem(&problem, &format!("{ddl}{prefix} {select}"));
        assert!(
            report.passed,
            "{prefix:?} SELECT with covering index must pass, got error={:?}, plan={:?}, assertions={:?}",
            report.error, report.plan_nodes, report.plan_assertions
        );
        assert!(report.error.is_none());
        assert!(
            !report.user_rows.is_empty(),
            "{prefix:?} must return the SELECT rows, not bytecode/plan rows"
        );
        assert!(
            report
                .plan_nodes
                .iter()
                .any(|n| n.detail.contains("USING COVERING INDEX")),
            "{prefix:?} must still populate the plan tab: {:?}",
            report.plan_nodes
        );
    }

    // Stripping must not bypass plan grading: correct rows, no index -> fail.
    let unindexed = run_sql_problem(&problem, &format!("-- @QUERY\nEXPLAIN {select}"));
    assert!(unindexed.error.is_none());
    assert!(unindexed.diff.missing_rows.is_empty() && unindexed.diff.extra_rows.is_empty());
    assert!(
        !unindexed.passed,
        "EXPLAIN without the covering index must fail plan assertions"
    );
    assert!(
        unindexed
            .plan_assertions
            .iter()
            .any(|a| a.kind == PlanAssertionKind::ForbidSubstring && !a.passed),
        "expected SCAN orders forbid assertion to fail: {:?}",
        unindexed.plan_assertions
    );

    // Works on non-DDL problems too: EXPLAIN + reference SELECT passes.
    let nobel = load_sql_problem("sql-001");
    let (_, solution_sql) = match &nobel.content {
        ProblemContent::Sql {
            setup_sql: _,
            solution_sql,
        } => ((), solution_sql.clone()),
        _ => unreachable!(),
    };
    let explained = run_sql_problem(&nobel, &format!("EXPLAIN {solution_sql}"));
    assert!(
        explained.passed,
        "EXPLAIN reference SELECT on sql-001 must pass, got: {:?}",
        explained.error
    );

    // Word-boundary and bare EXPLAIN are not stripped into a pass.
    for bad in ["EXPLAINS SELECT 1;", "EXPLAIN;"] {
        let bad_report = run_sql_problem(&nobel, bad);
        assert!(!bad_report.passed, "{bad:?} must not pass");
        assert!(
            bad_report.error.is_some(),
            "{bad:?} must surface a structured error"
        );
    }

    // Verifiable artifact, mirroring e2e_show_index_from_auto_translates_*.
    let artifact = serde_json::json!({
        "status": "PASS",
        "translated": "EXPLAIN [QUERY PLAN|ANALYZE] SELECT ... -> SELECT ... (runner adds EXPLAIN QUERY PLAN)",
        "plan_nodes_populated": true,
        "unindexed_explain_select_still_fails_plan_assertions": !unindexed.passed,
        "reference_solution_still_passes": explained.passed,
    });
    let artifact_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/e2e_explain_report.json");
    if let Some(parent) = artifact_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &artifact_path,
        serde_json::to_string_pretty(&artifact).unwrap(),
    )
    .unwrap();
    assert!(artifact_path.exists());
}
