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
